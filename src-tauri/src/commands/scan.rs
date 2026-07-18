use super::ai_analysis::run_llm_analysis;
use crate::config;
use crate::db::Database;
use crate::AppState;
use rusqlite::params;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn start_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: String,
    project_key: Option<String>,
    concurrency: Option<i64>,
    batch_name: Option<String>,
) -> Result<Value, String> {
    state.scan_cancel.store(false, Ordering::Relaxed);

    let batch_name = batch_name.unwrap_or_else(|| {
        format!(
            "{} scan {}",
            mode,
            chrono::Local::now().format("%Y-%m-%d %H:%M")
        )
    });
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

    let fp_rules = state.db.get_fp_rules()?;

    if let Some(ref pk) = project_key {
        let keys: Vec<&str> = pk
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let target: Vec<Value> = enabled_projects
            .iter()
            .filter(|p| {
                let sv = p["sv_name"].as_str().unwrap_or("");
                let url = p["git_url"].as_str().unwrap_or("");
                keys.iter().any(|k| sv == *k || url.contains(k))
            })
            .cloned()
            .collect();

        if target.is_empty() {
            state.db.finish_batch(batch_id, "done")?;
            return Err(format!("No projects matched key: {}", pk));
        }

        let task_count = target.len() as i64;
        let max_concurrent = concurrency.unwrap_or(4).clamp(1, 16) as usize;
        let mut handles = Vec::new();
        let scan_mode = mode.clone();

        for p in target {
            let task_id = state.db.create_task(
                batch_id,
                p["id"].as_i64().unwrap_or(0),
                p["git_url"].as_str().unwrap_or(""),
                &scan_mode,
            )?;

            let _ = app.emit(
                "scan-progress",
                json!({
                    "task_id": task_id,
                    "project": p["sv_name"],
                    "status": "pending",
                    "message": "queued",
                    "count": 0,
                }),
            );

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
                let _ = app_clone.emit(
                    "scan-progress",
                    json!({
                        "task_id": task_id,
                        "project": p["sv_name"],
                        "status": "running",
                        "message": "waiting for slot",
                        "count": 0,
                    }),
                );
                if let Err(e) = run_single_scan(
                    app_clone,
                    db_clone,
                    cancel_clone,
                    batch_id,
                    task_id,
                    p,
                    &mode_owned,
                    &fp_rules_clone,
                )
                .await
                {
                    log::error!("Scan task error: {:?}", e);
                }
            }));

            while handles.len() >= max_concurrent {
                if !handles.is_empty() {
                    let h = handles.remove(0);
                    let _ = h.await;
                }
            }
        }

        for h in handles {
            let _ = h.await;
        }

        let batch_status = if state.scan_cancel.load(Ordering::Relaxed) {
            "cancelled"
        } else {
            "done"
        };
        state.db.finish_batch(batch_id, batch_status)?;
        let _ = app.emit(
            "scan-done",
            json!({ "batch_id": batch_id, "status": batch_status }),
        );

        let batch_id_auto = batch_id;
        let app_auto = app.clone();
        let db_auto = state.db.clone();
        tokio::spawn(async move {
            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
            match db_auto.batch_auto_assign(batch_id_auto, false) {
                Err(e) => {
                    log::error!("batch_auto_assign failed: {}", e);
                    let _ = app_auto.emit(
                        "ai-analysis-done",
                        json!({
                            "batch_id": batch_id_auto, "step": "assign", "error": e
                        }),
                    );
                }
                Ok(count) => {
                    log::info!("batch_auto_assign done: {} assigned", count);
                    let findings = match db_auto.list_findings_for_analysis(batch_id_auto, false) {
                        Ok(f) => f,
                        Err(e) => {
                            log::error!("list_findings_for_analysis failed: {}", e);
                            let _ = app_auto.emit(
                                "ai-analysis-done",
                                json!({
                                    "batch_id": batch_id_auto, "step": "ai", "error": e
                                }),
                            );
                            return;
                        }
                    };
                    match run_llm_analysis(&db_auto, findings).await {
                        Err(e) => {
                            log::error!("run_llm_analysis failed: {}", e);
                            let _ = app_auto.emit(
                                "ai-analysis-done",
                                json!({
                                    "batch_id": batch_id_auto, "step": "ai", "error": e
                                }),
                            );
                        }
                        Ok(result) => {
                            log::info!("run_llm_analysis done: {:?}", result);
                            let _ = app_auto.emit(
                                "ai-analysis-done",
                                json!({
                                    "batch_id": batch_id_auto,
                                    "analyzed": result["analyzed"],
                                    "fp_count": result["fp_count"],
                                    "assigned_count": result["assigned_count"],
                                    "missing": result["missing"],
                                }),
                            );
                        }
                    }
                }
            }
        });

        return Ok(json!({ "batch_id": batch_id, "task_count": task_count }));
    }

    let task_count = enabled_projects.len() as i64;
    let max_concurrent = concurrency.unwrap_or(4).clamp(1, 16) as usize;
    let mut handles = Vec::new();
    let scan_mode = mode.clone();

    for p in enabled_projects {
        let task_id = state.db.create_task(
            batch_id,
            p["id"].as_i64().unwrap_or(0),
            p["git_url"].as_str().unwrap_or(""),
            &scan_mode,
        )?;

        let _ = app.emit(
            "scan-progress",
            json!({
                "task_id": task_id,
                "project": p["sv_name"],
                "status": "pending",
                "message": "queued",
                "count": 0,
            }),
        );

        state.db.start_task(task_id)?;

        let app_h = app.clone();
        let db_c = state.db.clone();
        let cancel = state.scan_cancel.clone();
        let mode_clone = scan_mode.clone();
        let fp_rules_clone = fp_rules.clone();
        handles.push(tokio::spawn(async move {
            run_single_scan(
                app_h,
                db_c,
                cancel,
                batch_id,
                task_id,
                p,
                &mode_clone,
                &fp_rules_clone,
            )
            .await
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

    let batch_status = if state.scan_cancel.load(Ordering::Relaxed) {
        "cancelled"
    } else {
        "done"
    };
    state.db.finish_batch(batch_id, batch_status)?;
    let _ = app.emit(
        "scan-done",
        json!({ "batch_id": batch_id, "status": batch_status }),
    );
    Ok(json!({ "batch_id": batch_id, "task_count": task_count }))
}

#[tauri::command]
pub async fn cancel_scan(state: State<'_, AppState>) -> Result<(), String> {
    state.scan_cancel.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub fn get_batch_tasks(state: State<'_, AppState>, batch_id: i64) -> Result<Value, String> {
    state.db.get_batch_tasks(batch_id).map(|v| json!(v))
}

#[tauri::command]
pub async fn retry_scan_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    batch_id: i64,
    concurrency: Option<i64>,
) -> Result<Value, String> {
    let tasks = state.db.get_batch_tasks(batch_id)?;
    let retry_tasks: Vec<Value> = tasks
        .into_iter()
        .filter(|t| {
            let s = t["status"].as_str().unwrap_or("");
            s == "failed" || s == "pending" || s == "cancelled"
        })
        .collect();

    if retry_tasks.is_empty() {
        return Err("No failed/pending tasks to retry".to_string());
    }

    let retry_count = retry_tasks.len() as i64;
    let max_concurrent = concurrency.unwrap_or(4).clamp(1, 16) as usize;

    let original_batch: Value = {
        let conn = state.db.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT batch_name, scan_mode FROM scan_batches WHERE id=?1")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String)> = stmt
            .query_map(params![batch_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        match rows.first() {
            Some((name, mode)) => json!({"name": name, "mode": mode}),
            None => return Err("Batch not found".to_string()),
        }
    };

    let retry_name = format!(
        "重试: {}",
        original_batch["name"].as_str().unwrap_or("unknown")
    );
    let mode = original_batch["mode"].as_str().unwrap_or("no-git");
    let new_batch_id = state.db.create_batch(&retry_name, mode)?;

    let fp_rules = state.db.get_fp_rules()?;
    let mut handles = Vec::new();
    let mut spawned = 0i64;

    for task in retry_tasks {
        let project_id = task["project_id"].as_i64().unwrap_or(0);
        let git_url = task["git_url"].as_str().unwrap_or("").to_string();

        let task_id = state
            .db
            .create_task(new_batch_id, project_id, &git_url, mode)?;

        let app_clone = app.clone();
        let db_clone = state.db.clone();
        let cancel_clone = state.scan_cancel.clone();
        let mode_owned = mode.to_string();
        let fp_rules_clone = fp_rules.clone();

        let project_val = json!({"id": project_id, "git_url": git_url, "sv_name": task["project_id"].as_i64().unwrap_or(0)});

        handles.push(tokio::spawn(async move {
            if let Err(e) = run_single_scan(
                app_clone,
                db_clone,
                cancel_clone,
                new_batch_id,
                task_id,
                project_val,
                &mode_owned,
                &fp_rules_clone,
            )
            .await
            {
                log::error!("Retry task error: {:?}", e);
            }
        }));

        spawned += 1;
        if spawned as usize >= max_concurrent {
            if let Some(h) = handles.pop() {
                let _ = h.await;
            }
        }
    }

    for h in handles {
        let _ = h.await;
    }

    state.db.finish_batch(new_batch_id, "done")?;
    let _ = app.emit(
        "scan-done",
        json!({ "batch_id": new_batch_id, "status": "done" }),
    );
    Ok(json!({ "batch_id": new_batch_id, "task_count": retry_count }))
}

async fn prune_workspace(max_keep: usize, workspace: &str) {
    let workspace = std::path::Path::new(workspace);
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
    app: AppHandle,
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

    let _ = app.emit(
        "scan-progress",
        json!({
            "task_id": task_id,
            "project": &project_name,
            "status": "running",
            "message": "running gitleaks...",
            "count": 0,
        }),
    );

    let source_path =
        if mode == "no-git" {
            let cfg = db.get_config();
            let safe_name =
                project_name.replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "_");
            let workspace_dir = cfg.scan_workspace.trim_end_matches('/');
            let local_dir = format!("{}/{}", workspace_dir, safe_name);
            let _ = tokio::fs::create_dir_all(workspace_dir).await;

            let _ = app.emit(
                "scan-progress",
                json!({
                    "task_id": task_id,
                    "project": &project_name,
                    "status": "running",
                    "message": "cloning repository...",
                    "count": 0,
                }),
            );

            let env_vars = config::read_env_file(&cfg.env_path)
                .unwrap_or_else(|_| serde_json::Value::Object(serde_json::Map::new()));
            let all_creds = config::read_all_credentials(&env_vars);
            let (platform, creds) = match config::resolve_creds_for_repo(&git_url, &all_creds) {
                Some(resolved) => resolved,
                None => {
                    let host = config::url_host(&git_url);
                    let msg = if host.is_empty() {
                        format!(
                            "未匹配到代码平台凭据（仓库 URL 非 http/https，无法自动匹配）：{}",
                            git_url
                        )
                    } else {
                        format!(
                            "未为仓库主机 {} 配置凭据，请在「设置 → 代码平台凭据」中填写对应平台",
                            host
                        )
                    };
                    let _ = db.update_task(task_id, "failed", 0, 0, &msg);
                    let _ = app.emit(
                        "scan-progress",
                        json!({
                            "task_id": task_id, "project": &project_name,
                            "status": "failed", "message": msg, "count": 0,
                        }),
                    );
                    return Ok(());
                }
            };
            let user = creds.user.as_str();
            let token = creds.token.as_str();

            let auth_url = if git_url.starts_with("http") {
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
            log::info!(
                "clone {}: matched platform '{}' for host '{}'",
                project_name,
                platform,
                config::url_host(&git_url)
            );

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
            )
            .await
            {
                Ok(r) => r,
                Err(_) => {
                    let _ = db.update_task(task_id, "failed", 0, 0, "clone timeout (120s)");
                    let _ = app.emit(
                        "scan-progress",
                        json!({
                            "task_id": task_id, "project": &project_name,
                            "status": "failed", "message": "clone timeout (120s)", "count": 0,
                        }),
                    );
                    return Ok(());
                }
            };

            match clone_result {
                Ok(o) if o.status.success() => local_dir,
                Ok(o) => {
                    let stderr = String::from_utf8_lossy(&o.stderr);
                    let _ = db.update_task(
                        task_id,
                        "failed",
                        0,
                        0,
                        &format!("clone failed: {}", stderr),
                    );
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
                Ok(content) if !content.trim().is_empty() => {
                    serde_json::from_str(&content).unwrap_or_default()
                }
                _ => {
                    if !stderr.is_empty() {
                        log::warn!("gitleaks stderr for {}: {}", project_name, stderr);
                    }
                    vec![]
                }
            };

            let _ = std::fs::remove_file(&report_path);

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
                            lines.first().unwrap_or(&"").to_string(),
                            lines.get(1).unwrap_or(&"").to_string(),
                            lines.get(2).unwrap_or(&"").to_string(),
                            lines.get(3).unwrap_or(&"").to_string(),
                        )
                    }
                    _ => Default::default(),
                };
                findings
                    .into_iter()
                    .map(|mut f| {
                        if f.get("Author")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .is_empty()
                        {
                            if let Value::Object(ref mut map) = f {
                                map.insert("Author".into(), Value::String(author.clone()));
                                map.insert("Date".into(), Value::String(date.clone()));
                                map.insert("Commit".into(), Value::String(sha.clone()));
                                map.insert("Message".into(), Value::String(msg.clone()));
                            }
                        }
                        f
                    })
                    .collect::<Vec<_>>()
            } else {
                findings
            };

            let raw_count = enriched.len() as i64;
            let inserted =
                db.insert_findings(batch_id, task_id, project_id, &enriched, fp_rules)?;
            let _ = db.update_task(task_id, "done", raw_count, inserted, "");

            let _ = app.emit(
                "scan-progress",
                json!({
                    "task_id": task_id,
                    "project": &project_name,
                    "status": "done",
                    "message": format!("found {} leaks ({} valid)", raw_count, inserted),
                    "count": inserted,
                }),
            );
        }
        Err(e) => {
            let _ = db.update_task(task_id, "failed", 0, 0, &e.to_string());
            let _ = app.emit(
                "scan-progress",
                json!({
                    "task_id": task_id,
                    "project": &project_name,
                    "status": "failed",
                    "message": e.to_string(),
                    "count": 0,
                }),
            );
        }
    }
    let scan_cfg = db.get_config();
    prune_workspace(10, &scan_cfg.scan_workspace).await;
    Ok(())
}
