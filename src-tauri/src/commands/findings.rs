use crate::AppState;
use serde_json::{json, Value};
use tauri::State;

#[tauri::command]
pub async fn get_findings(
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
pub async fn get_rule_options(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let rules = state.db.get_rule_options()?;
    Ok(json!(rules))
}

#[tauri::command]
pub async fn update_finding_status(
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
pub async fn batch_mark_fp(
    state: tauri::State<'_, AppState>,
    ids: Vec<i64>,
    status: String,
    fp_rule: Option<String>,
) -> Result<(), String> {
    state.db.batch_mark_fp(ids, &status, fp_rule.as_deref())
}

#[tauri::command]
pub async fn batch_mark_confirmed(
    state: tauri::State<'_, AppState>,
    ids: Vec<i64>,
) -> Result<(), String> {
    state.db.batch_mark_confirmed(ids)
}

#[tauri::command]
pub async fn update_finding_team(
    state: tauri::State<'_, AppState>,
    id: i64,
    team_name: String,
) -> Result<(), String> {
    state.db.update_finding_team(id, &team_name)
}
