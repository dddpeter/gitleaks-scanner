use crate::scanner;
use crate::AppState;
use serde_json::{json, Value};

#[tauri::command]
pub async fn get_fp_rules(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_fp_rules().map(|v| json!(v))
}

#[tauri::command]
pub async fn add_fp_rule(
    state: tauri::State<'_, AppState>,
    name: String,
    description: String,
    pattern: String,
    severity: String,
    is_builtin: i64,
) -> Result<(), String> {
    if is_builtin == 1 {
        let rules = state.db.get_fp_rules()?;
        if let Some(rule) = rules
            .iter()
            .find(|r| r["name"].as_str() == Some(&name) && r["is_builtin"].as_i64() == Some(1))
        {
            let id = rule["id"].as_i64().unwrap_or(0);
            state
                .db
                .update_fp_rule(id, &description, &pattern, &severity)
        } else {
            Err("Built-in rule not found".to_string())
        }
    } else {
        state
            .db
            .add_fp_rule(&name, &description, &pattern, &severity)
    }
}

#[tauri::command]
pub async fn delete_fp_rule(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    state.db.delete_fp_rule(id)
}

#[tauri::command]
pub async fn toggle_fp_rule(
    state: tauri::State<'_, AppState>,
    id: i64,
    enabled: i64,
) -> Result<(), String> {
    state.db.toggle_fp_rule(id, enabled)
}

#[tauri::command]
pub async fn test_fp_rule(pattern: String, test_input: String) -> Result<bool, String> {
    scanner::test_regex_pattern(&pattern, &test_input)
}

#[tauri::command]
pub async fn reapply_fp_rules(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let count = state.db.reapply_fp_rules()?;
    Ok(json!({ "count": count }))
}
