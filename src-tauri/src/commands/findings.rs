use crate::db::findings::FpImportRow;
use crate::AppState;
use calamine::{open_workbook_auto, Data, Reader};
use serde_json::{json, Value};
use std::collections::HashMap;

/// Parse the false-positive workbook into import rows.
///
/// The workbook contains multiple sheets; only the per-team detail sheets
/// (header row contains the `判定分类` column) are processed. Summary sheets
/// like `汇总` / `按项目汇总` are auto-skipped. Columns are located by header
/// name (not by index) so column-order changes don't break parsing.
fn parse_fp_workbook(path: &str) -> Result<Vec<FpImportRow>, String> {
    let mut workbook =
        open_workbook_auto(path).map_err(|e| format!("无法打开 Excel 文件: {}", e))?;

    let mut rows: Vec<FpImportRow> = Vec::new();

    for sheet_name in workbook.sheet_names().clone() {
        let range = match workbook.worksheet_range(&sheet_name) {
            Ok(r) => r,
            Err(_) => continue, // skip sheets we can't read
        };

        let cells: Vec<Vec<&Data>> = range.rows().map(|r| r.iter().collect()).collect();
        if cells.is_empty() {
            continue;
        }

        // Build header → column-index map. Only process detail sheets that have 判定分类.
        let header_map: HashMap<String, usize> = cells[0]
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let s = data_to_string(c);
                if s.is_empty() {
                    None
                } else {
                    Some((s, i))
                }
            })
            .collect();

        if !header_map.contains_key("判定分类") {
            // Summary / stats sheet — skip
            continue;
        }

        let col = |name: &str| -> Option<usize> { header_map.get(name).copied() };
        let c_proj = col("项目名");
        let c_git = col("Git仓库地址");
        let c_rule = col("规则");
        let c_file = col("文件路径");
        let c_line = col("行号");
        let c_cat = col("判定分类");
        let c_reason = col("判定依据");

        // Required columns must exist; skip sheet if any missing.
        // git_url is required so we can pin the repo during matching.
        if c_git.is_none()
            || c_rule.is_none()
            || c_file.is_none()
            || c_line.is_none()
            || c_cat.is_none()
        {
            continue;
        }

        for row_cells in cells.iter().skip(1) {
            let get = |idx: Option<usize>| -> String {
                idx.and_then(|i| row_cells.get(i))
                    .map(|c| data_to_string(c))
                    .unwrap_or_default()
            };

            let category = get(c_cat).trim().to_string();
            if category.is_empty() {
                continue; // blank row
            }

            let rule_id = get(c_rule).trim().to_string();
            let file_path = get(c_file).trim().to_string();
            let line_raw = get(c_line).trim().to_string();
            let project_name = get(c_proj).trim().to_string();
            let git_url = get(c_git).trim().to_string();
            let reason = get(c_reason).trim().to_string();

            // Parse line number (Excel stores it as a string like "86")
            let start_line: i64 = match line_raw.parse::<i64>() {
                Ok(n) if n > 0 => n,
                _ => {
                    rows.push(FpImportRow {
                        project_name,
                        git_url,
                        rule_id,
                        file_path,
                        start_line: 0,
                        category,
                        reason,
                        miss_reason: format!("行号格式错误: '{}'", line_raw),
                    });
                    continue;
                }
            };

            if rule_id.is_empty() || file_path.is_empty() {
                rows.push(FpImportRow {
                    project_name,
                    git_url,
                    rule_id,
                    file_path,
                    start_line,
                    category,
                    reason,
                    miss_reason: "规则或文件路径为空".to_string(),
                });
                continue;
            }

            rows.push(FpImportRow {
                project_name,
                git_url,
                rule_id,
                file_path,
                start_line,
                category,
                reason,
                miss_reason: String::new(),
            });
        }
    }

    Ok(rows)
}

/// Convert a calamine cell to a trimmed string, regardless of its data type.
fn data_to_string(d: &&Data) -> String {
    match *d {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::DateTime(dt) => {
            let (y, mo, da, h, mi, s, _) = dt.to_ymd_hms_milli();
            format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, mo, da, h, mi, s)
        }
        Data::Int(n) => n.to_string(),
        Data::Float(n) => n.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DurationIso(s) | Data::DateTimeIso(s) => s.clone(),
        Data::Error(e) => format!("{:?}", e),
    }
}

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
    state.db.get_findings(
        page,
        page_size,
        severity,
        project_id,
        rule_id.as_deref(),
        status.as_deref(),
        keyword.as_deref(),
        batch_id,
    )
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
        "false_positive" => state
            .db
            .batch_mark_fp(vec![id], "false_positive", fp_rule.as_deref()),
        "confirmed" => state.db.update_finding_reviewed(id, 1),
        "ignored" => state.db.update_finding_reviewed(id, 2),
        "open" => state.db.update_finding_reviewed(id, 0),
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

/// Import a false-positive Excel workbook and apply it against existing findings.
///
/// Returns `{ parsed, updated, unmatched }`:
/// - `parsed`: rows extracted from detail sheets (incl. duplicates & bad rows)
/// - `updated`: distinct findings actually updated. Duplicate triples across
///   team sheets are applied once, but one triple can still match multiple
///   findings, so this may differ from the unique-triple count.
/// - `unmatched`: rows that failed to match any finding (DB miss / parse error)
#[tauri::command]
pub async fn import_false_positives_xlsx(
    state: tauri::State<'_, AppState>,
    file_path: String,
) -> Result<Value, String> {
    // Split rows whose miss_reason was already set during parsing (e.g. bad line
    // number) from the ones we actually try to apply.
    let parsed = parse_fp_workbook(&file_path)?;
    let parsed_total = parsed.len() as i64;

    let to_apply: Vec<FpImportRow> = parsed
        .iter()
        .filter(|r| r.miss_reason.is_empty())
        .cloned()
        .collect();
    let mut parse_failures: Vec<FpImportRow> = parsed
        .iter()
        .filter(|r| !r.miss_reason.is_empty())
        .cloned()
        .collect();

    let (updated, mut unmatched) = state.db.apply_false_positives(&to_apply)?;
    unmatched.append(&mut parse_failures);

    Ok(json!({
        "parsed": parsed_total,
        "updated": updated,
        "unmatched": unmatched,
    }))
}
