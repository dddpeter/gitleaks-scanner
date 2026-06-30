mod config;
mod db;
mod scanner;

use db::Database;
use rusqlite::params;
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
async fn add_project(state: tauri::State<'_, AppState>, sys_name: String, sv_name: String, git_url: String, team_name: Option<String>) -> Result<Value, String> {
    let id = state.db.add_project(&sys_name, &sv_name, &git_url, team_name.as_deref())?;
    Ok(json!({ "id": id }))
}

#[tauri::command]
async fn update_project_team(state: tauri::State<'_, AppState>, id: i64, team_name: Option<String>) -> Result<(), String> {
    state.db.update_project_team(id, team_name.as_deref())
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
        let keys: Vec<&str> = pk.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        let target: Vec<Value> = enabled_projects.iter().filter(|p| {
            let sv = p["sv_name"].as_str().unwrap_or("");
            let url = p["git_url"].as_str().unwrap_or("");
            keys.iter().any(|k| sv == *k || url.contains(k))
        }).cloned().collect();

        if target.is_empty() {
            state.db.finish_batch(batch_id, "done")?;
            return Err(format!("No projects matched key: {}", pk));
        }

        let task_count = target.len() as i64;
        let max_concurrent = concurrency.unwrap_or(4).max(1).min(16) as usize;
        let mut handles = Vec::new();
        let scan_mode = mode.clone();

        for p in target {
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

            let app_clone = app.clone();
            let db_clone = state.db.clone();
            let cancel_clone = state.scan_cancel.clone();
            let mode_owned = scan_mode.clone();
            let fp_rules_clone = fp_rules.clone();

            handles.push(tokio::spawn(async move {
                if cancel_clone.load(Ordering::Relaxed) {
                    let _ = db_clone.update_task(task_id, "cancelled", 0, 0, "");
                    return;
                }
                let _ = app_clone.emit("scan-progress", json!({
                    "task_id": task_id,
                    "project": p["sv_name"],
                    "status": "running",
                    "message": "waiting for slot",
                    "count": 0,
                }));
                if let Err(e) = run_single_scan(app_clone, db_clone, cancel_clone, batch_id, task_id, p, &mode_owned, &fp_rules_clone).await {
                    log::error!("Scan task error: {:?}", e);
                }
            }));

            while handles.len() >= max_concurrent {
                if handles.len() > 0 { let h = handles.remove(0); let _ = h.await; }
            }
        }

        for h in handles { let _ = h.await; }

        let batch_status = if state.scan_cancel.load(Ordering::Relaxed) { "cancelled" } else { "done" };
        state.db.finish_batch(batch_id, batch_status)?;
        let _ = app.emit("scan-done", json!({ "batch_id": batch_id, "status": batch_status }));
        return Ok(json!({ "batch_id": batch_id, "task_count": task_count }));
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

#[tauri::command]
fn get_batch_tasks(state: tauri::State<'_, AppState>, batch_id: i64) -> Result<Value, String> {
    state.db.get_batch_tasks(batch_id).map(|v| json!(v))
}

#[tauri::command]
async fn retry_scan_batch(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    batch_id: i64,
    concurrency: Option<i64>,
) -> Result<Value, String> {
    let tasks = state.db.get_batch_tasks(batch_id)?;
    let retry_tasks: Vec<Value> = tasks.into_iter().filter(|t| {
        let s = t["status"].as_str().unwrap_or("");
        s == "failed" || s == "pending" || s == "cancelled"
    }).collect();

    if retry_tasks.is_empty() {
        return Err("No failed/pending tasks to retry".to_string());
    }

    let retry_count = retry_tasks.len() as i64;
    let max_concurrent = concurrency.unwrap_or(4).max(1).min(16) as usize;

    let original_batch: Value = {
        let conn = state.db.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT batch_name, scan_mode FROM scan_batches WHERE id=?1").map_err(|e| e.to_string())?;
        let rows: Vec<(String, String)> = stmt.query_map(params![batch_id], |row| Ok((row.get(0)?, row.get(1)?))).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
        match rows.first() {
            Some((name, mode)) => json!({"name": name, "mode": mode}),
            None => return Err("Batch not found".to_string()),
        }
    };

    let retry_name = format!("重试: {}", original_batch["name"].as_str().unwrap_or("unknown"));
    let mode = original_batch["mode"].as_str().unwrap_or("no-git");
    let new_batch_id = state.db.create_batch(&retry_name, mode)?;

    let fp_rules = state.db.get_fp_rules()?;
    let mut handles = Vec::new();
    let mut spawned = 0i64;

    for task in retry_tasks {
        let project_id = task["project_id"].as_i64().unwrap_or(0);
        let git_url = task["git_url"].as_str().unwrap_or("").to_string();

        let task_id = state.db.create_task(new_batch_id, project_id, &git_url, mode)?;

        let app_clone = app.clone();
        let db_clone = state.db.clone();
        let cancel_clone = state.scan_cancel.clone();
        let mode_owned = mode.to_string();
        let fp_rules_clone = fp_rules.clone();

        let project_val = json!({"id": project_id, "git_url": git_url, "sv_name": task["project_id"].as_i64().unwrap_or(0)});

        handles.push(tokio::spawn(async move {
            if let Err(e) = run_single_scan(app_clone, db_clone, cancel_clone, new_batch_id, task_id, project_val, &mode_owned, &fp_rules_clone).await {
                log::error!("Retry task error: {:?}", e);
            }
        }));

        spawned += 1;
        if spawned as usize >= max_concurrent {
            if let Some(h) = handles.pop() { let _ = h.await; }
        }
    }

    for h in handles { let _ = h.await; }

    state.db.finish_batch(new_batch_id, "done")?;
    let _ = app.emit("scan-done", json!({ "batch_id": new_batch_id, "status": "done" }));
    Ok(json!({ "batch_id": new_batch_id, "task_count": retry_count }))
}

async fn prune_workspace(max_keep: usize) {
    let workspace = std::path::Path::new("/works/scan_workspace");
    let mut entries = match tokio::fs::read_dir(workspace).await {
        Ok(rd) => rd,
        Err(_) => return,
    };
    let mut dirs: Vec<(std::path::PathBuf, std::time::SystemTime)> = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Ok(meta) = tokio::fs::metadata(&path).await {
            if let Ok(mtime) = meta.modified() {
                dirs.push((path, mtime));
            }
        }
    }
    dirs.sort_by(|a, b| b.1.cmp(&a.1));
    for (path, _) in dirs.into_iter().skip(max_keep) {
        let _ = tokio::fs::remove_dir_all(&path).await;
    }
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

        if token.is_empty() || user.is_empty() {
            let msg = "未配置 GitLab 凭据 (GITLAB_USER/GITLAB_TOKEN)，请在设置页填写";
            let _ = db.update_task(task_id, "failed", 0, 0, msg);
            let _ = app.emit("scan-progress", json!({
                "task_id": task_id, "project": &project_name,
                "status": "failed", "message": msg, "count": 0,
            }));
            return Ok(());
        }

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
    prune_workspace(10).await;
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

#[tauri::command]
async fn update_finding_team(
    state: tauri::State<'_, AppState>,
    id: i64,
    team_name: String,
) -> Result<(), String> {
    state.db.update_finding_team(id, &team_name)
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
async fn get_leak_trend(state: tauri::State<'_, AppState>, range: String) -> Result<Vec<Value>, String> {
    state.db.get_leak_trend(&range)
}

#[tauri::command]
async fn check_environment(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let git_ok = tokio::process::Command::new("git").arg("--version").output().await
        .map(|o| o.status.success()).unwrap_or(false);
    let gitleaks_ok = tokio::process::Command::new("gitleaks").arg("version").output().await
        .map(|o| o.status.success()).unwrap_or(false);
    let cfg = state.db.get_config();
    let token_set = config::read_env_file(&cfg.env_path).ok()
        .map(|v| {
            let t = v["GITLAB_TOKEN"].as_str().unwrap_or("");
            let u = v["GITLAB_USER"].as_str().unwrap_or("");
            !t.is_empty() && !u.is_empty()
        })
        .unwrap_or(false);
    Ok(json!({ "git": git_ok, "gitleaks": gitleaks_ok, "token_set": token_set, "config_dir": config::app_home() }))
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

// ========== Team Members ==========

#[tauri::command]
async fn get_all_teams(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_all_teams()
}

#[tauri::command]
async fn get_team_by_author(state: tauri::State<'_, AppState>, author: String) -> Result<Value, String> {
    let team = state.db.get_team_by_author(&author);
    Ok(json!({ "team": team }))
}

#[tauri::command]
async fn cleanup_no_author(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.cleanup_no_author()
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

        // Batch info
        let batches = state.db.get_scan_batches()?;
        let batch = batches.iter().find(|b| b["id"].as_i64() == Some(batch_id));
        let batch_name = batch.and_then(|b| b["batch_name"].as_str()).unwrap_or("Unknown");
        let scan_mode = batch.and_then(|b| b["scan_mode"].as_str()).unwrap_or("-");
        let started_at = batch.and_then(|b| b["started_at"].as_str()).unwrap_or("-");
        let finished_at = batch.and_then(|b| b["finished_at"].as_str()).unwrap_or("-");

        // Severity counts
        let mut high_count = 0i64;
        let mut medium_count = 0i64;
        let mut low_count = 0i64;
        let mut info_count = 0i64;
        let mut fp_count = 0i64;
        let mut confirmed_count = 0i64;

        // Project counts
        let mut project_counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();

        // Table rows
        let mut rows = String::new();
        for (i, f) in findings.iter().enumerate() {
            let sev = f["severity"].as_str().unwrap_or("low");
            match sev {
                "high" => high_count += 1,
                "medium" => medium_count += 1,
                "low" => low_count += 1,
                _ => info_count += 1,
            }

            let is_fp = f["is_false_positive"].as_i64() == Some(1);
            let reviewed = f["reviewed"].as_i64() == Some(1);
            if is_fp { fp_count += 1; }
            else if reviewed { confirmed_count += 1; }

            let proj = f["project_name"].as_str().unwrap_or("Unknown");
            *project_counts.entry(proj.to_string()).or_insert(0) += 1;

            let sev_badge = match sev {
                "high" => "<span class=\"badge badge-high\">HIGH</span>",
                "medium" => "<span class=\"badge badge-medium\">MEDIUM</span>",
                "low" => "<span class=\"badge badge-low\">LOW</span>",
                _ => "<span class=\"badge badge-info\">INFO</span>",
            };

            let secret = f["secret"].as_str().unwrap_or("");
            let masked = if secret.len() > 12 {
                format!("{}****{}", &secret[..4], &secret[secret.len()-4..])
            } else {
                secret.to_string()
            };

            let status = if is_fp {
                "<span class=\"badge badge-fp\">误报</span>"
            } else if reviewed {
                "<span class=\"badge badge-confirmed\">已确认</span>"
            } else {
                "<span class=\"badge badge-pending\">待审核</span>"
            };

            let row_class = if is_fp { "row-fp" } else if i % 2 == 1 { "row-alt" } else { "" };
            let author = f["author"].as_str().unwrap_or("-");
            let commit_date = f["commit_date"].as_str().unwrap_or("-");

            rows.push_str(&format!(
                "<tr class=\"{}\"><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"center\">{}</td><td class=\"mono\">{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                row_class,
                proj,
                f["rule_id"].as_str().unwrap_or(""),
                sev_badge,
                f["file_path"].as_str().unwrap_or(""),
                f["start_line"],
                masked,
                author,
                commit_date,
                status,
            ));
        }

        let total = findings.len() as i64;
        let valid = total - fp_count;

        // Project breakdown rows
        let mut project_rows = String::new();
        let mut projects: Vec<_> = project_counts.into_iter().collect();
        projects.sort_by(|a, b| b.1.cmp(&a.1));
        for (i, (name, count)) in projects.iter().enumerate() {
            let bar_pct = if total > 0 { count * 100 / total } else { 0 };
            let cls = if i % 2 == 1 { "row-alt" } else { "" };
            project_rows.push_str(&format!(
                "<tr class=\"{}\"><td>{}</td><td class=\"center\">{}</td><td><div class=\"bar-track\"><div class=\"bar-fill\" style=\"width:{}%\"></div></div></td></tr>",
                cls, name, count, bar_pct,
            ));
        }

        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

        let html = format!(r##"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<title>Gitleaks Scanner - 扫描报告 #{batch_id}</title>
<style>
  * {{ margin: 0; padding: 0; box-sizing: border-box; }}
  body {{
    font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei', sans-serif;
    background: #f0f2f5;
    color: #1a1a2e;
    line-height: 1.6;
    padding: 0;
  }}
  .container {{ max-width: 1200px; margin: 0 auto; padding: 32px 24px; }}

  /* Header */
  .report-header {{
    background: linear-gradient(135deg, #1E3A8A 0%, #1E40AF 100%);  /* 藏青→宝蓝品牌色 */
    color: #fff;
    padding: 32px 36px;
    border-radius: 16px;
    margin-bottom: 24px;
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    flex-wrap: wrap;
    gap: 16px;
  }}
  .report-header h1 {{
    font-size: 24px;
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 10px;
  }}
  .report-header h1 .icon {{ font-size: 28px; }}
  .report-meta {{ font-size: 13px; opacity: 0.75; margin-top: 6px; }}
  .report-meta span {{ margin-right: 20px; }}
  .report-time {{ text-align: right; font-size: 12px; opacity: 0.6; }}

  /* Stats Cards */
  .stats-grid {{
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 16px;
    margin-bottom: 24px;
  }}
  .stat-card {{
    background: #fff;
    border-radius: 12px;
    padding: 20px;
    text-align: center;
    box-shadow: 0 1px 3px rgba(0,0,0,0.06);
  }}
  .stat-card .stat-value {{ font-size: 32px; font-weight: 800; }}
  .stat-card .stat-label {{ font-size: 13px; color: #888; margin-top: 4px; }}
  .stat-high .stat-value {{ color: #DC2626; }}     /* red-600 最高警示 */
  .stat-medium .stat-value {{ color: #F59E0B; }}   /* amber-500 高警示 */
  .stat-low .stat-value {{ color: #CA8A04; }}      /* yellow-600 */
  .stat-info .stat-value {{ color: #475569; }}     /* slate-600 银灰 */
  .stat-total .stat-value {{ color: #1E3A8A; }}    /* 品牌藏青 */
  .stat-fp .stat-value {{ color: #78909c; }}

  /* Section */
  .section {{
    background: #fff;
    border-radius: 12px;
    padding: 24px;
    margin-bottom: 24px;
    box-shadow: 0 1px 3px rgba(0,0,0,0.06);
  }}
  .section-title {{
    font-size: 16px;
    font-weight: 600;
    margin-bottom: 16px;
    padding-bottom: 12px;
    border-bottom: 2px solid #f0f2f5;
    display: flex;
    align-items: center;
    gap: 8px;
  }}

  /* Table */
  table {{ width: 100%; border-collapse: collapse; font-size: 13px; }}
  th {{
    background: #1E3A8A;  /* 品牌藏青 */
    color: #fff;
    padding: 10px 12px;
    text-align: left;
    font-weight: 600;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }}
  th:first-child {{ border-radius: 8px 0 0 0; }}
  th:last-child {{ border-radius: 0 8px 0 0; }}
  td {{ padding: 10px 12px; border-bottom: 1px solid #f0f2f5; }}
  tr.row-alt {{ background: #fafbfc; }}
  tr.row-fp {{ opacity: 0.5; }}
  tr:hover {{ background: #e8f0fe; }}
  .center {{ text-align: center; }}
  .mono {{ font-family: 'SF Mono', 'Fira Code', 'Cascadia Code', monospace; font-size: 12px; color: #DC2626; word-break: break-all; }}

  /* Badges */
  .badge {{
    display: inline-block;
    padding: 2px 10px;
    border-radius: 10px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.3px;
  }}
  .badge-high {{ background: #FEE2E2; color: #B91C1C; }}     /* red-100/red-700 */
  .badge-medium {{ background: #FEF3C7; color: #B45309; }}  /* amber-100/amber-700 */
  .badge-low {{ background: #FEF9C3; color: #A16207; }}      /* yellow-100/yellow-700 */
  .badge-info {{ background: #E2E8F0; color: #475569; }}     /* slate-200/slate-600 银灰 */
  .badge-fp {{ background: #eceff1; color: #607d8b; }}
  .badge-confirmed {{ background: #e8f5e9; color: #2e7d32; }}
  .badge-pending {{ background: #FEF3C7; color: #B45309; }}  /* amber-100/amber-700 */

  /* Bar chart */
  .bar-track {{
    background: #f0f2f5;
    border-radius: 4px;
    height: 20px;
    overflow: hidden;
  }}
  .bar-fill {{
    background: linear-gradient(90deg, #5c6bc0, #7c4dff);
    height: 100%;
    border-radius: 4px;
    transition: width 0.3s;
  }}

  /* Severity bars */
  .severity-bars {{
    display: flex;
    gap: 8px;
    height: 8px;
    border-radius: 4px;
    overflow: hidden;
    margin: 16px 0;
  }}
  .severity-bars .seg {{ height: 100%; }}

  /* Footer */
  .report-footer {{
    text-align: center;
    font-size: 12px;
    color: #aaa;
    padding: 16px 0;
  }}

  @media print {{
    body {{ background: #fff; }}
    .container {{ padding: 0; }}
    .report-header {{ border-radius: 0; }}
    .section {{ box-shadow: none; border: 1px solid #eee; }}
  }}
</style>
</head>
<body>
<div class="container">

  <div class="report-header">
    <div>
      <h1><span class="icon">🛡️</span> Gitleaks Scanner</h1>
      <div class="report-meta">
        <span>📋 {batch_name}</span>
        <span>🔍 {scan_mode}</span>
        <span>⏱ 开始: {started_at}</span>
        <span>✅ 结束: {finished_at}</span>
      </div>
    </div>
    <div class="report-time">报告生成时间: {now}</div>
  </div>

  <div class="stats-grid">
    <div class="stat-card stat-total">
      <div class="stat-value">{total}</div>
      <div class="stat-label">总发现</div>
    </div>
    <div class="stat-card stat-high">
      <div class="stat-value">{high_count}</div>
      <div class="stat-label">高危</div>
    </div>
    <div class="stat-card stat-medium">
      <div class="stat-value">{medium_count}</div>
      <div class="stat-label">中危</div>
    </div>
    <div class="stat-card stat-low">
      <div class="stat-value">{low_count}</div>
      <div class="stat-label">低危</div>
    </div>
    <div class="stat-card stat-fp">
      <div class="stat-value">{fp_count}</div>
      <div class="stat-label">误报</div>
    </div>
    <div class="stat-card stat-info">
      <div class="stat-value">{confirmed_count}</div>
      <div class="stat-label">已确认</div>
    </div>
  </div>

  <div class="section">
    <div class="section-title">📊 项目分布 (共 {projects_len} 个项目)</div>
    <table>
      <thead><tr><th>项目名称</th><th class="center">泄露数量</th><th>占比</th></tr></thead>
      <tbody>{project_rows}</tbody>
    </table>
  </div>

  <div class="section">
    <div class="section-title">🔍 泄露详情 (共 {valid} 条有效，{fp_count} 条误报)</div>
    <div style="overflow-x:auto">
    <table>
      <thead><tr>
        <th>项目</th><th>规则</th><th>严重性</th><th>文件</th><th>行号</th><th>Secret</th><th>作者</th><th>日期</th><th>状态</th>
      </tr></thead>
      <tbody>{rows}</tbody>
    </table>
    </div>
  </div>

  <div class="report-footer">
     Generated by Gitleaks Scanner · {now} · INFO: {info_count}
  </div>

</div>
</body></html>"##,
            batch_id = batch_id,
            batch_name = batch_name,
            scan_mode = scan_mode,
            started_at = started_at,
            finished_at = finished_at,
            now = now,
            total = total,
            high_count = high_count,
            medium_count = medium_count,
            low_count = low_count,
             info_count = info_count,
            fp_count = fp_count,
            confirmed_count = confirmed_count,
            valid = valid,
            projects_len = projects.len(),
            project_rows = project_rows,
            rows = rows,
        );

        // Save HTML to report dir
        std::fs::create_dir_all(&cfg.report_dir).ok();
        let path = format!("{}/batch_{}_report.html", cfg.report_dir, batch_id);
        std::fs::write(&path, &html).map_err(|e| e.to_string())?;

        Ok(html)
    }
}

// ========== Assignments & xlsx Export ==========

#[tauri::command]
async fn list_team_members_with_email(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let list = state.db.list_team_members_with_email()?;
    Ok(json!(list))
}

#[tauri::command]
async fn assign_finding_cmd(
    state: tauri::State<'_, AppState>,
    finding_id: i64,
    assignee_id: i64,
    note: Option<String>,
    assigned_by: Option<String>,
) -> Result<(), String> {
    let by = assigned_by.unwrap_or_default();
    state.db.assign_finding(finding_id, assignee_id, note.as_deref(), &by)
}

#[tauri::command]
async fn batch_assign_findings_cmd(
    state: tauri::State<'_, AppState>,
    finding_ids: Vec<i64>,
    assignee_id: i64,
    note: Option<String>,
    assigned_by: Option<String>,
    mode: String,
) -> Result<usize, String> {
    let by = assigned_by.unwrap_or_default();
    state.db.batch_assign_findings(finding_ids, assignee_id, note.as_deref(), &by, &mode)
}

#[tauri::command]
async fn unassign_finding_cmd(
    state: tauri::State<'_, AppState>,
    finding_id: i64,
) -> Result<(), String> {
    state.db.unassign_finding(finding_id)
}

#[tauri::command]
async fn get_assignment_cmd(
    state: tauri::State<'_, AppState>,
    finding_id: i64,
) -> Result<Value, String> {
    let result = state.db.get_assignment_for_finding(finding_id)?;
    Ok(json!(result))
}

// ========== Team Default Assignees ==========
// maintainer 2026-06-30 拍板：每个团队配一个默认分配人，
// 导出 xlsx 时未分配的条目自动落到该团队默认成员头上，标记为"自动分配"。

#[tauri::command]
async fn list_team_defaults(
    state: tauri::State<'_, AppState>,
) -> Result<Value, String> {
    let rows = state.db.list_team_defaults()?;
    Ok(json!(rows))
}

#[tauri::command]
async fn get_team_default(
    state: tauri::State<'_, AppState>,
    team_name: String,
) -> Result<Value, String> {
    let rows = state.db.list_team_defaults()?;
    let matched = rows.into_iter().find(|r| r["team_name"].as_str() == Some(&team_name));
    Ok(json!(matched))
}

#[tauri::command]
async fn upsert_team_default(
    state: tauri::State<'_, AppState>,
    team_name: String,
    assignee_id: i64,
    note: Option<String>,
) -> Result<(), String> {
    state.db.upsert_team_default(&team_name, assignee_id, note.as_deref())
}

#[tauri::command]
async fn delete_team_default(
    state: tauri::State<'_, AppState>,
    team_name: String,
) -> Result<(), String> {
    state.db.delete_team_default(&team_name)
}

#[tauri::command]
async fn batch_auto_assign(
    state: tauri::State<'_, AppState>,
    batch_id: i64,
    overwrite: bool,
) -> Result<Value, String> {
    let count = state.db.batch_auto_assign(batch_id, overwrite)?;
    Ok(json!({ "assigned": count }))
}

/// 导出分配报告：按 batch_id × team_name 笛卡尔积拆 xlsx
/// 1. 查该 batch 下所有 findings，按 COALESCE(manual_team_name, p.team_name) 确定团队
/// 2. 责任人=提交者，解决人=提交者或指定人，是否解决留空，误报不导出
/// 3. 19 列 xlsx，文件名 batch-{id}-{team}_{date}.xlsx
#[tauri::command]
async fn export_assignments_xlsx(
    state: tauri::State<'_, AppState>,
    save_dir: String,
    batch_id: i64,
) -> Result<Value, String> {
    use rust_xlsxwriter::{Workbook, Format, FormatAlign, FormatBorder};
    use std::collections::BTreeMap;

    let date_str = chrono::Local::now().format("%Y%m%d").to_string();
    let _ = state.db.batch_auto_assign(batch_id, false);
    let conn = state.db.conn.lock().map_err(|e| e.to_string())?;

    let team_defaults: BTreeMap<String, String> = {
        let mut s = conn.prepare(
            "SELECT tda.team_name, tm.nick_name \
             FROM team_default_assignees tda \
             JOIN team_members tm ON tda.assignee_id = tm.id"
        ).map_err(|e| e.to_string())?;
        let x = s.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        }).map_err(|e| e.to_string())?
          .collect::<Result<BTreeMap<_, _>, _>>()
          .map_err(|e| e.to_string())?;
        x
    };

    #[derive(Clone)]
    struct Row {
        sv_name: String, sys_name: String, git_url: String,
        rule_id: String, severity: String, file_path: String, start_line: i64,
        commit_sha: String, commit_date: String, commit_msg: String,
        secret: String, note: String,
        team_name: String,
        author: String,
        author_email: String,
    }

    let rows: Vec<Row> = {
        let mut s = conn.prepare(
            "SELECT f.id, p.sv_name, p.sys_name, p.git_url, f.rule_id, f.severity, \
             f.file_path, f.start_line, f.commit_sha, f.commit_date, f.commit_msg, \
             f.secret, COALESCE(a.note,''), \
             COALESCE(f.manual_team_name, p.team_name) as team_name, \
             COALESCE(f.author,'') as author, \
             (SELECT COALESCE(tm_auth.email,'') FROM team_members tm_auth \
              WHERE tm_auth.user_name=f.author OR tm_auth.nick_name=f.author LIMIT 1) as author_email \
             FROM findings f \
             LEFT JOIN projects p ON f.project_id = p.id \
             LEFT JOIN assignments a ON f.id = a.finding_id \
             LEFT JOIN team_members tm_assignee ON a.assignee_id = tm_assignee.id \
             WHERE f.batch_id = ?1 AND f.is_false_positive = 0"
        ).map_err(|e| e.to_string())?;
        let result = s.query_map(params![batch_id], |row| {
            Ok(Row {
                sv_name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                sys_name: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                git_url: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                rule_id: row.get::<_, String>(4)?,
                severity: row.get::<_, String>(5)?,
                file_path: row.get::<_, String>(6)?,
                start_line: row.get::<_, i64>(7)?,
                commit_sha: row.get::<_, String>(8)?,
                commit_date: row.get::<_, String>(9)?,
                commit_msg: row.get::<_, String>(10)?,
                secret: row.get::<_, String>(11)?,
                note: row.get::<_, String>(12)?,
                team_name: row.get::<_, Option<String>>(13)?.unwrap_or_default(),
                author: row.get::<_, String>(14)?,
                author_email: row.get::<_, Option<String>>(15)?.unwrap_or_default(),
            })
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        result
    };
    drop(conn);

    if rows.is_empty() {
        return Ok(json!([]));
    }

    let mut grouped: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    for r in rows {
        grouped.entry(r.team_name.clone()).or_default().push(r);
    }

    let headers = [
        "序号", "项目名", "系统名称", "Git 仓库地址", "泄露数量", "规则", "严重级别",
        "文件路径", "行号", "责任人", "责任人邮箱", "Commit", "日期", "匹配内容",
        "泄露密文", "是否解决", "解决人", "备注", "所属团队",
    ];

    let mut output_paths: Vec<String> = Vec::new();
    std::fs::create_dir_all(&save_dir).ok();

    let col_widths = [6.0, 24.0, 16.0, 50.0, 8.0, 18.0, 10.0, 40.0, 6.0, 12.0, 22.0, 10.0, 20.0, 30.0, 30.0, 8.0, 12.0, 20.0, 20.0];

    for (team_name, team_rows) in &grouped {
        if team_name.is_empty() { continue; }
        let mut wb = Workbook::new();
        let sheet = wb.add_worksheet();
        sheet.set_name("泄露详情明细").map_err(|e| e.to_string())?;

        let header_fmt = Format::new()
            .set_bold()
            .set_background_color("#D6E6FF")
            .set_align(FormatAlign::Center)
            .set_border(FormatBorder::Thin);

        for (i, h) in headers.iter().enumerate() {
            sheet.write_string_with_format(0, i as u16, *h, &header_fmt).map_err(|e| e.to_string())?;
        }
        for (i, w) in col_widths.iter().enumerate() {
            sheet.set_column_width(i as u16, *w).map_err(|e| e.to_string())?;
        }

        let cell_fmt = Format::new().set_border(FormatBorder::Thin).set_text_wrap();
        let mut row_idx: u32 = 1;
        let mut seq: u32 = 1;

        for r in team_rows {
            let resolver = team_defaults.get(team_name)
                .cloned()
                .unwrap_or_else(|| r.author.clone());

            sheet.write_string_with_format(row_idx, 0, &seq.to_string(), &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 1, &r.sv_name, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 2, &r.sys_name, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 3, &r.git_url, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 4, "1", &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 5, &r.rule_id, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 6, &r.severity.to_uppercase(), &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 7, &r.file_path, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_number_with_format(row_idx, 8, r.start_line as f64, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 9, &r.author, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 10, &r.author_email, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 11, &r.commit_sha, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 12, &r.commit_date, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 13, &r.commit_msg, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 14, &r.secret, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 15, "", &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 16, &resolver, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 17, &r.note, &cell_fmt).map_err(|e| e.to_string())?;
            sheet.write_string_with_format(row_idx, 18, team_name, &cell_fmt).map_err(|e| e.to_string())?;
            row_idx += 1;
            seq += 1;
        }

        let filename = format!("batch-{}-{}_{}.xlsx", batch_id, team_name, date_str);
        let full_path = format!("{}/{}", save_dir, filename);
        wb.save(&full_path).map_err(|e| e.to_string())?;
        output_paths.push(full_path);
    }

    Ok(json!(output_paths))
}

pub fn run() {
    let home = config::app_home();
    let _ = std::fs::create_dir_all(&home);
    let _ = std::fs::create_dir_all(format!("{}/workspace", home));
    let _ = std::fs::create_dir_all(format!("{}/reports", home));

    let new_db = format!("{}/scanner_app.db", home);
    let old_db = "/works/scan_workspace/scanner_app.db";
    if !std::path::Path::new(&new_db).exists() && std::path::Path::new(old_db).exists() {
        let _ = std::fs::copy(old_db, &new_db);
    }
    let new_env = format!("{}/.env", home);
    let old_env = "/works/scan_workspace/.env";
    if !std::path::Path::new(&new_env).exists() {
        if std::path::Path::new(old_env).exists() {
            let _ = std::fs::copy(old_env, &new_env);
        } else {
            let _ = std::fs::write(&new_env, "# GitLab 凭据\n# GITLAB_USER=your_user\n# GITLAB_TOKEN=your_token\n");
        }
    }

    let cfg = config::AppConfig::default();
    let db = Database::new(&cfg.db_path).expect("Failed to open database");
    db.seed_team_members().expect("Failed to seed team members");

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
            get_projects, add_project, import_projects_csv, import_projects_db, toggle_project, update_project_team,
            // Scan
            start_scan, cancel_scan, get_scan_batches, get_batch_tasks, retry_scan_batch,
            // Findings
            get_findings, get_rule_options, batch_mark_fp, batch_mark_confirmed,
            update_finding_status, update_finding_team,
            // FP Rules
            get_fp_rules, add_fp_rule, delete_fp_rule, toggle_fp_rule, test_fp_rule, reapply_fp_rules,
            // Dashboard & History
            get_dashboard_stats, get_leak_trend, get_history_comparison, get_history_drilldown,
            // Settings
            check_environment,
            get_settings, save_settings, load_env_file, save_env_var, delete_env_var,
            // Team Members
            get_all_teams, get_team_by_author, cleanup_no_author,
            // Assignments
            list_team_members_with_email, assign_finding_cmd, batch_assign_findings_cmd,
            unassign_finding_cmd, get_assignment_cmd, export_assignments_xlsx,
            // Team Default Assignees
            list_team_defaults, get_team_default, upsert_team_default, delete_team_default,
            batch_auto_assign,
            // Reports
            generate_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
