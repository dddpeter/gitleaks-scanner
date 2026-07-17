use crate::db::mask_secret;
use crate::AppState;
use serde_json::Value;
use tauri::State;

/// Escape a CSV field to prevent injection and structural breakage.
/// Wraps fields containing commas, quotes, newlines, or formula-triggering
/// prefixes (=, +, -, @) in double quotes per RFC 4180.
fn escape_csv(field: &str) -> String {
    if field.contains(',')
        || field.contains('"')
        || field.contains('\n')
        || field.starts_with(['=', '+', '-', '@'])
    {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Collect per-finding statistics and rendered rows for a batch.
struct ReportData {
    findings: Vec<Value>,
    // Stats
    high_count: i64,
    medium_count: i64,
    low_count: i64,
    info_count: i64,
    fp_count: i64,
    confirmed_count: i64,
    // Project distribution
    project_counts: Vec<(String, i64)>,
    // Rendered HTML table rows
    html_rows: String,
}

fn collect_report_data(findings: Vec<Value>) -> ReportData {
    let mut high_count = 0i64;
    let mut medium_count = 0i64;
    let mut low_count = 0i64;
    let mut info_count = 0i64;
    let mut fp_count = 0i64;
    let mut confirmed_count = 0i64;

    let mut project_map: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    let mut html_rows = String::new();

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
        if is_fp {
            fp_count += 1;
        } else if reviewed {
            confirmed_count += 1;
        }

        let proj = f["project_name"].as_str().unwrap_or("Unknown");
        *project_map.entry(proj.to_string()).or_insert(0) += 1;

        // HTML rendering
        let sev_badge = match sev {
            "high" => "<span class=\"badge badge-high\">HIGH</span>",
            "medium" => "<span class=\"badge badge-medium\">MEDIUM</span>",
            "low" => "<span class=\"badge badge-low\">LOW</span>",
            _ => "<span class=\"badge badge-info\">INFO</span>",
        };

        let masked = mask_secret(f["secret"].as_str().unwrap_or("").to_string());

        let status = if is_fp {
            "<span class=\"badge badge-fp\">误报</span>"
        } else if reviewed {
            "<span class=\"badge badge-confirmed\">已确认</span>"
        } else {
            "<span class=\"badge badge-pending\">待审核</span>"
        };

        let row_class = if is_fp {
            "row-fp"
        } else if i % 2 == 1 {
            "row-alt"
        } else {
            ""
        };
        let author = f["author"].as_str().unwrap_or("-");
        let commit_date = f["commit_date"].as_str().unwrap_or("-");

        html_rows.push_str(&format!(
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

    let mut project_counts: Vec<_> = project_map.into_iter().collect();
    project_counts.sort_by(|a, b| b.1.cmp(&a.1));

    ReportData {
        findings,
        high_count,
        medium_count,
        low_count,
        info_count,
        fp_count,
        confirmed_count,
        project_counts,
        html_rows,
    }
}

#[tauri::command]
pub async fn generate_report(
    state: State<'_, AppState>,
    batch_id: i64,
    format: String,
) -> Result<String, String> {
    let cfg = state.db.get_config();

    // Fetch batch metadata once (single-row query, not full table scan)
    let batch = state
        .db
        .get_batch_by_id(batch_id)?
        .ok_or_else(|| format!("Batch {} not found", batch_id))?;
    let batch_name = batch["batch_name"].as_str().unwrap_or("Unknown");
    let scan_mode = batch["scan_mode"].as_str().unwrap_or("-");
    let started_at = batch["started_at"].as_str().unwrap_or("-");
    let finished_at = batch["finished_at"].as_str().unwrap_or("-");

    // Fetch all findings for this batch once (shared by CSV & HTML)
    let findings_result =
        state
            .db
            .get_findings(1, 100000, None, None, None, None, None, Some(batch_id))?;
    let findings = findings_result["data"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    // Ensure output directory exists — fail early with clear error
    std::fs::create_dir_all(&cfg.report_dir)
        .map_err(|e| format!("Failed to create report dir '{}': {}", cfg.report_dir, e))?;

    if format == "csv" {
        generate_csv(&cfg.report_dir, batch_id, &findings)
    } else {
        let data = collect_report_data(findings);
        generate_html(
            &cfg.report_dir,
            batch_id,
            batch_name,
            scan_mode,
            started_at,
            finished_at,
            &data,
        )
    }
}

fn generate_csv(report_dir: &str, batch_id: i64, findings: &[Value]) -> Result<String, String> {
    let mut csv = "Project,RuleID,Severity,File,Line,Secret,Author,Status\n".to_string();
    for f in findings {
        let status = if f["is_false_positive"].as_i64() == Some(1) {
            "FP"
        } else if f["reviewed"].as_i64() == Some(1) {
            "Confirmed"
        } else {
            "Pending"
        };
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            escape_csv(f["project_name"].as_str().unwrap_or("")),
            escape_csv(f["rule_id"].as_str().unwrap_or("")),
            escape_csv(f["severity"].as_str().unwrap_or("")),
            escape_csv(f["file_path"].as_str().unwrap_or("")),
            f["start_line"],
            escape_csv(&mask_secret(f["secret"].as_str().unwrap_or("").to_string())),
            escape_csv(f["author"].as_str().unwrap_or("")),
            status,
        ));
    }
    let path = format!("{}/batch_{}_report.csv", report_dir, batch_id);
    std::fs::write(&path, &csv).map_err(|e| e.to_string())?;
    Ok(path)
}

fn generate_html(
    report_dir: &str,
    batch_id: i64,
    batch_name: &str,
    scan_mode: &str,
    started_at: &str,
    finished_at: &str,
    data: &ReportData,
) -> Result<String, String> {
    let total = data.findings.len() as i64;
    let valid = total - data.fp_count;

    // Build project distribution rows
    let mut project_rows = String::new();
    for (i, (name, count)) in data.project_counts.iter().enumerate() {
        let bar_pct = if total > 0 { count * 100 / total } else { 0 };
        let cls = if i % 2 == 1 { "row-alt" } else { "" };
        project_rows.push_str(&format!(
            "<tr class=\"{}\"><td>{}</td><td class=\"center\">{}</td><td><div class=\"bar-track\"><div class=\"bar-fill\" style=\"width:{}%\"></div></div></td></tr>",
            cls, name, count, bar_pct,
        ));
    }

    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    // Load template from file at compile time
    let template = include_str!("report_template.html");

    let html = template
        .replace("{batch_id}", &batch_id.to_string())
        .replace("{batch_name}", batch_name)
        .replace("{scan_mode}", scan_mode)
        .replace("{started_at}", started_at)
        .replace("{finished_at}", finished_at)
        .replace("{now}", &now)
        .replace("{total}", &total.to_string())
        .replace("{high_count}", &data.high_count.to_string())
        .replace("{medium_count}", &data.medium_count.to_string())
        .replace("{low_count}", &data.low_count.to_string())
        .replace("{info_count}", &data.info_count.to_string())
        .replace("{fp_count}", &data.fp_count.to_string())
        .replace("{confirmed_count}", &data.confirmed_count.to_string())
        .replace("{valid}", &valid.to_string())
        .replace("{projects_len}", &data.project_counts.len().to_string())
        .replace("{project_rows}", &project_rows)
        .replace("{rows}", &data.html_rows);

    let path = format!("{}/batch_{}_report.html", report_dir, batch_id);
    std::fs::write(&path, &html).map_err(|e| e.to_string())?;

    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_csv_plain_field_unchanged() {
        assert_eq!(escape_csv("hello"), "hello");
        assert_eq!(escape_csv("AKIAEXAMPLE1234"), "AKIAEXAMPLE1234");
    }

    #[test]
    fn escape_csv_comma_triggers_quoting() {
        assert_eq!(escape_csv("a,b"), "\"a,b\"");
    }

    #[test]
    fn escape_csv_quote_doubled_and_wrapped() {
        // Embedded quotes must be doubled per RFC 4180.
        assert_eq!(escape_csv("she said \"hi\""), "\"she said \"\"hi\"\"\"");
    }

    #[test]
    fn escape_csv_newline_triggers_quoting() {
        assert_eq!(escape_csv("line1\nline2"), "\"line1\nline2\"");
    }

    #[test]
    fn escape_csv_formula_injection_prefixes_quoted() {
        // CSV/formula injection: =, +, -, @ must be neutralised.
        assert_eq!(escape_csv("=CMD|' /C calc'!A1"), "\"=CMD|' /C calc'!A1\"");
        assert_eq!(escape_csv("+1+1"), "\"+1+1\"");
        assert_eq!(escape_csv("-1-1"), "\"-1-1\"");
        assert_eq!(escape_csv("@SUM(A1)"), "\"@SUM(A1)\"");
    }

    #[test]
    fn escape_csv_empty_field_unchanged() {
        assert_eq!(escape_csv(""), "");
    }
}
