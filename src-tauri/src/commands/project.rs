use crate::AppState;
use serde_json::{json, Value};

#[tauri::command]
pub async fn get_projects(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_projects().map(|v| json!(v))
}

#[tauri::command]
pub async fn add_project(
    state: tauri::State<'_, AppState>,
    sys_name: String,
    sv_name: String,
    git_url: String,
    team_name: Option<String>,
) -> Result<i64, String> {
    state
        .db
        .add_project(&sys_name, &sv_name, &git_url, team_name.as_deref())
}

#[tauri::command]
pub async fn update_project_team(
    state: tauri::State<'_, AppState>,
    id: i64,
    team_name: Option<String>,
) -> Result<(), String> {
    state.db.update_project_team(id, team_name.as_deref())
}

#[tauri::command]
pub async fn import_projects_csv(
    state: tauri::State<'_, AppState>,
    csv_content: String,
) -> Result<i64, String> {
    state.db.import_projects_csv(&csv_content)
}

#[tauri::command]
pub async fn import_projects_db(
    state: tauri::State<'_, AppState>,
    db_path: String,
) -> Result<i64, String> {
    state.db.import_projects_db(&db_path)
}

#[tauri::command]
pub async fn toggle_project(
    state: tauri::State<'_, AppState>,
    id: i64,
    enabled: i64,
) -> Result<(), String> {
    state.db.toggle_project(id, enabled)
}
