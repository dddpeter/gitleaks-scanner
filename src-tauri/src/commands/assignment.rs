use crate::AppState;
use rusqlite::params;
use serde_json::{json, Value};

#[tauri::command]
pub async fn get_scan_batches(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_scan_batches().map(|v| json!(v))
}

#[tauri::command]
pub async fn list_team_members_with_email(
    state: tauri::State<'_, AppState>,
) -> Result<Value, String> {
    let list = state.db.list_team_members_with_email()?;
    Ok(json!(list))
}

#[tauri::command]
pub async fn add_team_member(
    state: tauri::State<'_, AppState>,
    user_name: String,
    nick_name: String,
    dept_name: String,
    email: Option<String>,
) -> Result<i64, String> {
    state
        .db
        .add_team_member(&user_name, &nick_name, &dept_name, email.as_deref())
}

#[tauri::command]
pub async fn update_team_member(
    state: tauri::State<'_, AppState>,
    id: i64,
    user_name: String,
    nick_name: String,
    dept_name: String,
    email: Option<String>,
) -> Result<(), String> {
    state.db.update_team_member(
        id,
        &user_name,
        &nick_name,
        &dept_name,
        email.as_deref(),
    )
}

#[tauri::command]
pub async fn delete_team_member(
    state: tauri::State<'_, AppState>,
    id: i64,
) -> Result<(), String> {
    state.db.delete_team_member(id)
}

#[tauri::command]
pub async fn assign_finding_cmd(
    state: tauri::State<'_, AppState>,
    finding_id: i64,
    assignee_id: i64,
    note: Option<String>,
    assigned_by: Option<String>,
) -> Result<(), String> {
    let by = assigned_by.unwrap_or_default();
    state
        .db
        .assign_finding(finding_id, assignee_id, note.as_deref(), &by)
}

#[tauri::command]
pub async fn batch_assign_findings_cmd(
    state: tauri::State<'_, AppState>,
    finding_ids: Vec<i64>,
    assignee_id: i64,
    note: Option<String>,
    assigned_by: Option<String>,
    mode: String,
) -> Result<usize, String> {
    let by = assigned_by.unwrap_or_default();
    state
        .db
        .batch_assign_findings(finding_ids, assignee_id, note.as_deref(), &by, &mode)
}

#[tauri::command]
pub async fn unassign_finding_cmd(
    state: tauri::State<'_, AppState>,
    finding_id: i64,
) -> Result<(), String> {
    state.db.unassign_finding(finding_id)
}

#[tauri::command]
pub async fn get_assignment_cmd(
    state: tauri::State<'_, AppState>,
    finding_id: i64,
) -> Result<Value, String> {
    let result = state.db.get_assignment_for_finding(finding_id)?;
    Ok(json!(result))
}

#[tauri::command]
pub async fn list_team_defaults(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let rows = state.db.list_team_defaults()?;
    Ok(json!(rows))
}

#[tauri::command]
pub async fn get_team_default(
    state: tauri::State<'_, AppState>,
    team_name: String,
) -> Result<Value, String> {
    let rows = state.db.list_team_defaults()?;
    let matched = rows
        .into_iter()
        .find(|r| r["team_name"].as_str() == Some(&team_name));
    Ok(json!(matched))
}

#[tauri::command]
pub async fn upsert_team_default(
    state: tauri::State<'_, AppState>,
    team_name: String,
    assignee_id: i64,
    note: Option<String>,
) -> Result<(), String> {
    state
        .db
        .upsert_team_default(&team_name, assignee_id, note.as_deref())
}

#[tauri::command]
pub async fn delete_team_default(
    state: tauri::State<'_, AppState>,
    team_name: String,
) -> Result<(), String> {
    state.db.delete_team_default(&team_name)
}

#[tauri::command]
pub async fn batch_auto_assign(
    state: tauri::State<'_, AppState>,
    batch_id: i64,
    overwrite: bool,
) -> Result<Value, String> {
    let count = state.db.batch_auto_assign(batch_id, overwrite)?;
    Ok(json!({ "assigned": count }))
}

/// 导出分配报告：按 batch_id × team_name 笛卡尔积拆 xlsx
#[tauri::command]
pub async fn export_assignments_xlsx(
    state: tauri::State<'_, AppState>,
    save_dir: String,
    batch_id: i64,
) -> Result<Value, String> {
    use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook};
    use std::collections::BTreeMap;

    let date_str = chrono::Local::now().format("%Y%m%d").to_string();
    let _ = state.db.batch_auto_assign(batch_id, false);
    let conn = state.db.conn.lock().map_err(|e| e.to_string())?;

    let team_defaults: BTreeMap<String, String> = {
        let mut s = conn
            .prepare(
                "SELECT tda.team_name, tm.nick_name \
             FROM team_default_assignees tda \
             JOIN team_members tm ON tda.assignee_id = tm.id",
            )
            .map_err(|e| e.to_string())?;
        let x = s
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(|e| e.to_string())?;
        x
    };

    #[derive(Clone)]
    struct Row {
        sv_name: String,
        sys_name: String,
        git_url: String,
        rule_id: String,
        severity: String,
        file_path: String,
        start_line: i64,
        commit_sha: String,
        commit_date: String,
        commit_msg: String,
        secret: String,
        note: String,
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
        let result = s
            .query_map(params![batch_id], |row| {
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
            })
            .map_err(|e| e.to_string())?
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
        "序号",
        "项目名",
        "系统名称",
        "Git 仓库地址",
        "泄露数量",
        "规则",
        "严重级别",
        "文件路径",
        "行号",
        "责任人",
        "责任人邮箱",
        "Commit",
        "日期",
        "匹配内容",
        "泄露密文",
        "是否解决",
        "解决人",
        "备注",
        "所属团队",
    ];

    let mut output_paths: Vec<String> = Vec::new();
    std::fs::create_dir_all(&save_dir).ok();

    let col_widths = [
        6.0, 24.0, 16.0, 50.0, 8.0, 18.0, 10.0, 40.0, 6.0, 12.0, 22.0, 10.0, 20.0, 30.0, 30.0, 8.0,
        12.0, 20.0, 20.0,
    ];

    for (team_name, team_rows) in &grouped {
        if team_name.is_empty() {
            continue;
        }
        let mut wb = Workbook::new();
        let sheet = wb.add_worksheet();
        sheet.set_name("泄露详情明细").map_err(|e| e.to_string())?;

        let header_fmt = Format::new()
            .set_bold()
            .set_background_color("#D6E6FF")
            .set_align(FormatAlign::Center)
            .set_border(FormatBorder::Thin);

        for (i, h) in headers.iter().enumerate() {
            sheet
                .write_string_with_format(0, i as u16, *h, &header_fmt)
                .map_err(|e| e.to_string())?;
        }
        for (i, w) in col_widths.iter().enumerate() {
            sheet
                .set_column_width(i as u16, *w)
                .map_err(|e| e.to_string())?;
        }

        let cell_fmt = Format::new().set_border(FormatBorder::Thin).set_text_wrap();
        let mut row_idx: u32 = 1;
        let mut seq: u32 = 1;

        for r in team_rows {
            let resolver = team_defaults
                .get(team_name)
                .cloned()
                .unwrap_or_else(|| r.author.clone());

            sheet
                .write_string_with_format(row_idx, 0, seq.to_string(), &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 1, &r.sv_name, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 2, &r.sys_name, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 3, &r.git_url, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 4, "1", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 5, &r.rule_id, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 6, r.severity.to_uppercase(), &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 7, &r.file_path, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(row_idx, 8, r.start_line as f64, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 9, &r.author, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 10, &r.author_email, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 11, &r.commit_sha, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 12, &r.commit_date, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 13, &r.commit_msg, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 14, &r.secret, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 15, "", &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 16, &resolver, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 17, &r.note, &cell_fmt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row_idx, 18, team_name, &cell_fmt)
                .map_err(|e| e.to_string())?;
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
