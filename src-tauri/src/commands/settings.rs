use crate::{config, AppState};
use serde_json::{json, Value};

#[tauri::command]
pub async fn get_dashboard_stats(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_dashboard_stats()
}

#[tauri::command]
pub async fn get_leak_trend(
    state: tauri::State<'_, AppState>,
    range: String,
) -> Result<Vec<Value>, String> {
    state.db.get_leak_trend(&range)
}

#[tauri::command]
pub async fn check_environment(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let git_ok = tokio::process::Command::new("git")
        .arg("--version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    let gitleaks_ok = tokio::process::Command::new("gitleaks")
        .arg("version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    let cfg = state.db.get_config();
    let token_set = config::read_env_file(&cfg.env_path)
        .ok()
        .map(|v| {
            let t = v["GITLAB_TOKEN"].as_str().unwrap_or("");
            let u = v["GITLAB_USER"].as_str().unwrap_or("");
            !t.is_empty() && !u.is_empty()
        })
        .unwrap_or(false);
    Ok(
        json!({ "git": git_ok, "gitleaks": gitleaks_ok, "token_set": token_set, "config_dir": config::app_home() }),
    )
}

#[tauri::command]
pub async fn get_history_comparison(
    state: tauri::State<'_, AppState>,
    batch_id_a: i64,
    batch_id_b: i64,
) -> Result<Value, String> {
    state
        .db
        .get_history_comparison(batch_id_a, batch_id_b)
        .map(|v| json!(v))
}

#[tauri::command]
pub async fn get_history_drilldown(
    state: tauri::State<'_, AppState>,
    batch_id_a: i64,
    batch_id_b: i64,
    project_id: i64,
) -> Result<Value, String> {
    state
        .db
        .get_history_drilldown(batch_id_a, batch_id_b, project_id)
}

#[tauri::command]
pub async fn get_settings(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_settings()
}

#[tauri::command]
pub async fn save_settings(
    state: tauri::State<'_, AppState>,
    settings: Value,
) -> Result<(), String> {
    state.db.save_settings(settings)
}

#[tauri::command]
pub async fn load_env_file(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let cfg = state.db.get_config();
    config::read_env_file(&cfg.env_path)
}

#[tauri::command]
pub async fn save_env_var(
    state: tauri::State<'_, AppState>,
    key: String,
    value: String,
) -> Result<(), String> {
    let cfg = state.db.get_config();
    config::save_env_var(&cfg.env_path, &key, &value)
}

#[tauri::command]
pub async fn delete_env_var(state: tauri::State<'_, AppState>, key: String) -> Result<(), String> {
    let cfg = state.db.get_config();
    config::delete_env_var(&cfg.env_path, &key)
}

#[tauri::command]
pub async fn get_all_teams(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_all_teams()
}

#[tauri::command]
pub async fn get_team_by_author(
    state: tauri::State<'_, AppState>,
    author: String,
) -> Result<Value, String> {
    let team = state.db.get_team_by_author(&author);
    Ok(json!({ "team": team }))
}

#[tauri::command]
pub async fn cleanup_no_author(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.cleanup_no_author()
}

/// Load curated demo data into an empty database so users can explore the app
/// without running a real gitleaks scan. No-op (returns an error) if findings
/// already exist — never clobbers real data.
#[tauri::command]
pub async fn load_demo_data(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.seed_demo_data()
}
