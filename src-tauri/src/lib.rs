mod config;
mod db;
mod scanner;

use db::Database;
use serde_json::{json, Value};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

pub struct AppState {
    pub db: Arc<Database>,
    pub scan_cancel: Arc<AtomicBool>,
}

// ========== Projects ==========

#[tauri::command]
async fn get_projects(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_projects().map(|v| json!(v))
}

#[tauri::command]
async fn add_project(state: tauri::State<'_, AppState>, sys_name: String, sv_name: String, git_url: String) -> Result<Value, String> {
    let id = state.db.add_project(&sys_name, &sv_name, &git_url)?;
    Ok(json!({ "id": id }))
}

#[tauri::command]
async fn import_projects_csv(state: tauri::State<'_, AppState>, csv_content: String) -> Result<Value, String> {
    let imported = state.db.import_projects_csv(&csv_content)?;
    Ok(json!({ "imported": imported }))
}

#[tauri::command]
async fn import_projects_db(state: tauri::State<'_, AppState>, db_path: String) -> Result<Value, String> {
    let imported = state.db.import_projects_db(&db_path)?;
    Ok(json!({ "imported": imported }))
}

#[tauri::command]
async fn toggle_project(state: tauri::State<'_, AppState>, id: i64, enabled: i64) -> Result<(), String> {
    state.db.toggle_project(id, enabled)
}

// ========== Scan Engine ==========

#[tauri::command]
async fn start_scan(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    mode: String,
    project_key: Option<String>,
    concurrency: Option<i64>,
    batch_name: Option<String>,
) -> Result<Value, String> {
    state.scan_cancel.store(false, Ordering::Relaxed);

    let batch_name = batch_name.unwrap_or_else(|| format!(
        "{} scan {}",
        mode,
        chrono::Local::now().format("%Y-%m-%d %H:%M")
    ));
    let batch_id = state.db.create_batch(&batch_name, &mode)?;

    let projects = state.db.get_projects()?;
    let enabled_projects: Vec<Value> = projects
        .into_iter()
        .filter(|p| p["is_enabled"].as_i64() == Some(1))
        .collect();

    if enabled_projects.is_empty() {
        state.db.finish_batch(batch_id, "done")?;
        return Err("No enabled projects to scan".to_string());
    }

    // Load FP rules for real-time filtering during scan
    let fp_rules = state.db.get_fp_rules()?;

    if let Some(ref pk) = project_key {
        let target: Vec<&Value> = enabled_projects.iter().filter(|p| {
            p["git_url"].as_str().unwrap_or("").contains(pk)
                || p["sv_name"].as_str().unwrap_or("") == pk
        }).collect();
        if let Some(p) = target.first() {
            let task_id = state.db.create_task(
                batch_id, p["id"].as_i64().unwrap_or(0),
                p["git_url"].as_str().unwrap_or(""), &mode,
            )?;
            state.db.start_task(task_id)?;
            run_single_scan(app.clone(), state.db.clone(), state.scan_cancel.clone(), batch_id, task_id, (*p).clone(), &mode, &fp_rules).await?;
        }
        state.db.finish_batch(batch_id, "done")?;
        let _ = app.emit("scan-done", json!({ "batch_id": batch_id, "status": "done" }));
        return Ok(json!({ "batch_id": batch_id, "task_count": 1 }));
    }

    let task_count = enabled_projects.len() as i64;
    let max_concurrent = concurrency.unwrap_or(4).max(1).min(16) as usize;
    let mut handles = Vec::new();
    let scan_mode = mode.clone();

    for p in enabled_projects {
        let task_id = state.db.create_task(
            batch_id, p["id"].as_i64().unwrap_or(0),
            p["git_url"].as_str().unwrap_or(""), &scan_mode,
        )?;

        let _ = app.emit("scan-progress", json!({
            "task_id": task_id,
            "project": p["sv_name"],
            "status": "pending",
            "message": "queued",
            "count": 0,
        }));

        state.db.start_task(task_id)?;

        let app_h = app.clone();
        let db_c = state.db.clone();
        let cancel = state.scan_cancel.clone();
        let mode_clone = scan_mode.clone();
        let fp_rules_clone = fp_rules.clone();
        handles.push(tokio::spawn(async move {
            run_single_scan(app_h, db_c, cancel, batch_id, task_id, p, &mode_clone, &fp_rules_clone).await
        }));

        if handles.len() >= max_concurrent {
            if let Some(h) = handles.pop() {
                if let Err(e) = h.await {
                    log::error!("Scan task error: {:?}", e);
                }
            }
        }
    }

    for h in handles {
        let _ = h.await;
    }

    let batch_status = if state.scan_cancel.load(Ordering::Relaxed) { "cancelled" } else { "done" };
    state.db.finish_batch(batch_id, batch_status)?;
    let _ = app.emit("scan-done", json!({ "batch_id": batch_id, "status": batch_status }));
    Ok(json!({ "batch_id": batch_id, "task_count": task_count }))
}

#[tauri::command]
async fn cancel_scan(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.scan_cancel.store(true, Ordering::Relaxed);
    Ok(())
}

async fn run_single_scan(
    app: tauri::AppHandle,
    db: Arc<Database>,
    cancel: Arc<AtomicBool>,
    batch_id: i64,
    task_id: i64,
    project: Value,
    mode: &str,
    fp_rules: &[Value],
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        let _ = db.update_task(task_id, "cancelled", 0, 0, "");
        return Ok(());
    }

    let git_url = project["git_url"].as_str().unwrap_or("").to_string();
    let project_name = project["sv_name"].as_str().unwrap_or("").to_string();
    let project_id = project["id"].as_i64().unwrap_or(0);

    let _ = app.emit("scan-progress", json!({
        "task_id": task_id,
        "project": &project_name,
        "status": "running",
        "message": "running gitleaks...",
        "count": 0,
    }));

    let source_path = if mode == "no-git" {
        let safe_name = project_name.replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "_");
        let local_dir = format!("/works/scan_workspace/{}", safe_name);
        let _ = tokio::fs::create_dir_all("/works/scan_workspace").await;

        let _ = app.emit("scan-progress", json!({
            "task_id": task_id,
            "project": &project_name,
            "status": "running",
            "message": "cloning repository...",
            "count": 0,
        }));

        let cfg = db.get_config();
        let env_vars = config::read_env_file(&cfg.env_path).unwrap_or_else(|_| serde_json::Value::Object(serde_json::Map::new()));
        let token = env_vars["GITLAB_TOKEN"].as_str().unwrap_or("");
        let user = env_vars["GITLAB_USER"].as_str().unwrap_or("");

        let auth_url = if !token.is_empty() && !user.is_empty() && git_url.starts_with("http") {
            if let Some(rest) = git_url.strip_prefix("http://") {
                format!("http://{}:{}@{}", user, token, rest)
            } else if let Some(rest) = git_url.strip_prefix("https://") {
                format!("https://{}:{}@{}", user, token, rest)
            } else {
                git_url.clone()
            }
        } else {
            git_url.clone()
        };

        if tokio::fs::metadata(&local_dir).await.is_ok() {
            let _ = tokio::fs::remove_dir_all(&local_dir).await;
        }

        let clone_output = tokio::process::Command::new("git")
            .arg("clone")
            .arg("--depth")
            .arg("1")
            .arg("--quiet")
            .arg(&auth_url)
            .arg(&local_dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .await;

        let clone_result = match tokio::time::timeout(
            tokio::time::Duration::from_secs(120),
            std::future::ready(clone_output),
        ).await {
            Ok(r) => r,
            Err(_) => {
                let _ = db.update_task(task_id, "failed", 0, 0, "clone timeout (120s)");
                let _ = app.emit("scan-progress", json!({
                    "task_id": task_id, "project": &project_name,
                    "status": "failed", "message": "clone timeout (120s)", "count": 0,
                }));
                return Ok(());
            }
        };

        match clone_result {
            Ok(o) if o.status.success() => local_dir,
            Ok(o) => {
                let stderr = String::from_utf8_lossy(&o.stderr);
                let _ = db.update_task(task_id, "failed", 0, 0, &format!("clone failed: {}", stderr));
                let _ = app.emit("scan-progress", json!({
                    "task_id": task_id, "project": &project_name,
                    "status": "failed", "message": format!("clone failed: {}", stderr), "count": 0,
                }));
                return Ok(());
            }
            Err(e) => {
                let _ = db.update_task(task_id, "failed", 0, 0, &format!("clone error: {}", e));
                let _ = app.emit("scan-progress", json!({
                    "task_id": task_id, "project": &project_name,
                    "status": "failed", "message": format!("clone error: {}", e), "count": 0,
                }));
                return Ok(());
            }
        }
    } else {
        git_url.clone()
    };

    let report_path = format!("/tmp/gitleaks_report_{}.json", task_id);
    let mut cmd = tokio::process::Command::new("gitleaks");
    cmd.arg("detect")
        .arg("--source")
        .arg(&source_path)
        .arg("--report-format")
        .arg("json")
        .arg("--report-path")
        .arg(&report_path)
        .arg("--no-banner")
        .arg("--exit-code")
        .arg("1");

    if mode == "no-git" {
        cmd.arg("--no-git");
    }

    let result = cmd.output().await;

    match result {
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let _exit_code = output.status.code().unwrap_or(-1);

            let findings: Vec<Value> = match std::fs::read_to_string(&report_path) {
                Ok(content) if !content.trim().is_empty() => serde_json::from_str(&content).unwrap_or_default(),
                _ => {
                    if !stderr.is_empty() {
                        log::warn!("gitleaks stderr for {}: {}", project_name, stderr);
                    }
                    vec![]
                }
            };

            let _ = std::fs::remove_file(&report_path);

            // In --no-git mode, gitleaks returns empty Author/Date/Commit.
            // Enrich findings from git log of the cloned repo.
            let enriched = if mode == "no-git" {
                let last_commit = tokio::process::Command::new("git")
                    .args(["log", "-1", "--format=%H%n%an%n%aI%n%s"])
                    .current_dir(&source_path)
                    .output()
                    .await;
                let (sha, author, date, msg) = match last_commit {
                    Ok(o) if o.status.success() => {
                        let s = String::from_utf8_lossy(&o.stdout);
                        let lines: Vec<&str> = s.lines().collect();
                        (
                            lines.get(0).unwrap_or(&"").to_string(),
                            lines.get(1).unwrap_or(&"").to_string(),
                            lines.get(2).unwrap_or(&"").to_string(),
                            lines.get(3).unwrap_or(&"").to_string(),
                        )
                    }
                    _ => Default::default(),
                };
                findings.into_iter().map(|mut f| {
                    if f.get("Author").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                        if let Value::Object(ref mut map) = f {
                            map.insert("Author".into(), Value::String(author.clone()));
                            map.insert("Date".into(), Value::String(date.clone()));
                            map.insert("Commit".into(), Value::String(sha.clone()));
                            map.insert("Message".into(), Value::String(msg.clone()));
                        }
                    }
                    f
                }).collect::<Vec<_>>()
            } else {
                findings
            };

            let raw_count = enriched.len() as i64;
            let inserted = db.insert_findings(batch_id, task_id, project_id, &enriched, fp_rules)?;
            let _ = db.update_task(task_id, "done", raw_count, inserted, "");

            let _ = app.emit("scan-progress", json!({
                "task_id": task_id,
                "project": &project_name,
                "status": "done",
                "message": format!("found {} leaks ({} valid)", raw_count, inserted),
                "count": inserted,
            }));
        }
        Err(e) => {
            let _ = db.update_task(task_id, "failed", 0, 0, &e.to_string());
            let _ = app.emit("scan-progress", json!({
                "task_id": task_id,
                "project": &project_name,
                "status": "failed",
                "message": e.to_string(),
                "count": 0,
            }));
        }
    }
    Ok(())
}

// ========== Scan Batches ==========

#[tauri::command]
async fn get_scan_batches(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_scan_batches().map(|v| json!(v))
}

// ========== Findings ==========

#[tauri::command]
async fn get_findings(
    state: tauri::State<'_, AppState>,
    page: i64,
    page_size: i64,
    severity: Option<Vec<String>>,
    project_id: Option<i64>,
    rule_id: Option<String>,
    status: Option<String>,
    keyword: Option<String>,
    batch_id: Option<i64>,
) -> Result<Value, String> {
    state.db.get_findings(page, page_size, severity, project_id, rule_id.as_deref(), status.as_deref(), keyword.as_deref(), batch_id)
}

#[tauri::command]
async fn get_rule_options(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let rules = state.db.get_rule_options()?;
    Ok(json!(rules))
}

#[tauri::command]
async fn update_finding_status(
    state: tauri::State<'_, AppState>,
    id: i64,
    status: String,
    fp_rule: Option<String>,
) -> Result<(), String> {
    match status.as_str() {
        "false_positive" => {
            state.db.batch_mark_fp(vec![id], "false_positive", fp_rule.as_deref())
        }
        "confirmed" => {
            state.db.update_finding_reviewed(id, 1)
        }
        "ignored" => {
            state.db.update_finding_reviewed(id, 2)
        }
        "open" => {
            state.db.update_finding_reviewed(id, 0)
        }
        _ => Err(format!("Unknown status: {}", status)),
    }
}

#[tauri::command]
async fn batch_mark_fp(
    state: tauri::State<'_, AppState>,
    ids: Vec<i64>,
    status: String,
    fp_rule: Option<String>,
) -> Result<(), String> {
    state.db.batch_mark_fp(ids, &status, fp_rule.as_deref())
}

#[tauri::command]
async fn batch_mark_confirmed(
    state: tauri::State<'_, AppState>,
    ids: Vec<i64>,
) -> Result<(), String> {
    state.db.batch_mark_confirmed(ids)
}

// ========== FP Rules ==========

#[tauri::command]
async fn get_fp_rules(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_fp_rules().map(|v| json!(v))
}

#[tauri::command]
async fn add_fp_rule(
    state: tauri::State<'_, AppState>,
    name: String,
    description: String,
    pattern: String,
    severity: String,
    is_builtin: i64,
) -> Result<(), String> {
    if is_builtin == 1 {
        // Editing a builtin rule — use update instead
        // Find the builtin rule id first
        let rules = state.db.get_fp_rules()?;
        if let Some(rule) = rules.iter().find(|r| r["name"].as_str() == Some(&name) && r["is_builtin"].as_i64() == Some(1)) {
            let id = rule["id"].as_i64().unwrap_or(0);
            state.db.update_fp_rule(id, &description, &pattern, &severity)
        } else {
            Err("Built-in rule not found".to_string())
        }
    } else {
        state.db.add_fp_rule(&name, &description, &pattern, &severity)
    }
}

#[tauri::command]
async fn delete_fp_rule(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    state.db.delete_fp_rule(id)
}

#[tauri::command]
async fn toggle_fp_rule(state: tauri::State<'_, AppState>, id: i64, enabled: i64) -> Result<(), String> {
    state.db.toggle_fp_rule(id, enabled)
}

#[tauri::command]
async fn test_fp_rule(pattern: String, test_input: String) -> Result<bool, String> {
    scanner::test_regex_pattern(&pattern, &test_input)
}

#[tauri::command]
async fn reapply_fp_rules(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let count = state.db.reapply_fp_rules()?;
    Ok(json!({ "count": count }))
}

// ========== Dashboard & History ==========

#[tauri::command]
async fn get_dashboard_stats(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_dashboard_stats()
}

#[tauri::command]
async fn get_history_comparison(
    state: tauri::State<'_, AppState>,
    batch_id_a: i64,
    batch_id_b: i64,
) -> Result<Value, String> {
    state.db.get_history_comparison(batch_id_a, batch_id_b).map(|v| json!(v))
}

#[tauri::command]
async fn get_history_drilldown(
    state: tauri::State<'_, AppState>,
    batch_id_a: i64,
    batch_id_b: i64,
    project_id: i64,
) -> Result<Value, String> {
    state.db.get_history_drilldown(batch_id_a, batch_id_b, project_id)
}

// ========== Settings & Env ==========

#[tauri::command]
async fn get_settings(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_settings()
}

#[tauri::command]
async fn save_settings(state: tauri::State<'_, AppState>, settings: Value) -> Result<(), String> {
    state.db.save_settings(settings)
}

#[tauri::command]
async fn load_env_file(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let cfg = state.db.get_config();
    config::read_env_file(&cfg.env_path)
}

#[tauri::command]
async fn save_env_var(state: tauri::State<'_, AppState>, key: String, value: String) -> Result<(), String> {
    let cfg = state.db.get_config();
    config::save_env_var(&cfg.env_path, &key, &value)
}

#[tauri::command]
async fn delete_env_var(state: tauri::State<'_, AppState>, key: String) -> Result<(), String> {
    let cfg = state.db.get_config();
    config::delete_env_var(&cfg.env_path, &key)
}

// ========== Reports ==========

#[tauri::command]
async fn generate_report(
    state: tauri::State<'_, AppState>,
    batch_id: i64,
    format: String,
) -> Result<String, String> {
    let cfg = state.db.get_config();

    if format == "csv" {
        let findings_result = state.db.get_findings(1, 100000, None, None, None, None, None, Some(batch_id))?;
        let findings = findings_result["data"].as_array().cloned().unwrap_or_default();
        let mut csv = "Project,RuleID,Severity,File,Line,Secret,Author,Status\n".to_string();
        for f in &findings {
            let status = if f["is_false_positive"].as_i64() == Some(1) { "FP" } else if f["reviewed"].as_i64() == Some(1) { "Confirmed" } else { "Pending" };
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                f["project_name"].as_str().unwrap_or(""),
                f["rule_id"].as_str().unwrap_or(""),
                f["severity"].as_str().unwrap_or(""),
                f["file_path"].as_str().unwrap_or(""),
                f["start_line"],
                f["secret"].as_str().unwrap_or(""),
                f["author"].as_str().unwrap_or(""),
                status,
            ));
        }
        std::fs::create_dir_all(&cfg.report_dir).ok();
        let path = format!("{}/batch_{}_report.csv", cfg.report_dir, batch_id);
        std::fs::write(&path, csv).map_err(|e| e.to_string())?;
        Ok(path)
    } else {
        let _stats = state.db.get_dashboard_stats()?;
        let findings_result = state.db.get_findings(1, 100000, None, None, None, None, None, Some(batch_id))?;
        let findings = findings_result["data"].as_array().cloned().unwrap_or_default();
        let mut rows = String::new();
        for f in &findings {
            let sev_color = match f["severity"].as_str().unwrap_or("low") {
                "high" => "#d32f2f",
                "medium" => "#ed6c02",
                "low" => "#666",
                _ => "#1976d2",
            };
            let status = if f["is_false_positive"].as_i64() == Some(1) { "误报" } else if f["reviewed"].as_i64() == Some(1) { "已确认" } else { "待审核" };
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td style=\"color:{}\"><b>{}</b></td><td>{}</td><td>{}</td><td style=\"font-family:monospace;color:#d32f2f\">{}</td><td>{}</td><td>{}</td></tr>",
                f["project_name"].as_str().unwrap_or(""),
                f["rule_id"].as_str().unwrap_or(""),
                sev_color,
                f["severity"].as_str().unwrap_or("").to_uppercase(),
                f["file_path"].as_str().unwrap_or(""),
                f["start_line"],
                &f["secret"].as_str().unwrap_or("")[..std::cmp::min(40, f["secret"].as_str().unwrap_or("").len())],
                f["author"].as_str().unwrap_or(""),
                status,
            ));
        }
        let html = format!(
            "<html><head><meta charset='utf-8'><title>Scan Report</title><style>body{{font-family:sans-serif;padding:20px}}table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #ddd;padding:8px;text-align:left;font-size:13px}}th{{background:#1a1a2e;color:white}}tr:nth-child(even){{background:#f9f9f9}}</style></head><body><h1>🛡️ Scan Report (Batch #{})</h1><p>Findings: {}</p><table><tr><th>Project</th><th>Rule</th><th>Severity</th><th>File</th><th>Line</th><th>Secret</th><th>Author</th><th>Status</th></tr>{}</table></body></html>",
            batch_id, findings.len(), rows
        );

        // Save HTML to report dir
        std::fs::create_dir_all(&cfg.report_dir).ok();
        let path = format!("{}/batch_{}_report.html", cfg.report_dir, batch_id);
        std::fs::write(&path, &html).map_err(|e| e.to_string())?;

        Ok(html)
    }
}

pub fn run() {
    let cfg = config::AppConfig::default();
    let db = Database::new(&cfg.db_path).expect("Failed to open database");

    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState {
            db: Arc::new(db),
            scan_cancel: Arc::new(AtomicBool::new(false)),
        })
        .invoke_handler(tauri::generate_handler![
            // Projects
            get_projects, add_project, import_projects_csv, import_projects_db, toggle_project,
            // Scan
            start_scan, cancel_scan, get_scan_batches,
            // Findings
            get_findings, get_rule_options, batch_mark_fp, batch_mark_confirmed,
            update_finding_status,
            // FP Rules
            get_fp_rules, add_fp_rule, delete_fp_rule, toggle_fp_rule, test_fp_rule, reapply_fp_rules,
            // Dashboard & History
            get_dashboard_stats, get_history_comparison, get_history_drilldown,
            // Settings
            get_settings, save_settings, load_env_file, save_env_var, delete_env_var,
            // Reports
            generate_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
