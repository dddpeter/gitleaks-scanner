use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{classify_severity, Database};

/// One row parsed from the false-positive Excel import (per-team detail sheets).
/// Used as the match key + metadata to write back into `findings`.
#[derive(Clone, Serialize, Deserialize)]
pub struct FpImportRow {
    pub project_name: String,
    /// Excel「Git仓库地址」, exact-matched against projects.git_url as a guard
    /// against same-named files across repos.
    #[serde(default)]
    pub git_url: String,
    pub rule_id: String,
    pub file_path: String,
    pub start_line: i64,
    /// 判定分类 raw value, e.g. "误报" / "无需处理" / "已下线（泄露已失效）"
    pub category: String,
    /// 判定依据 / 备注, written into findings.fp_rule
    pub reason: String,
    /// When the row could not be applied (parse failure / no DB match), set by the caller
    #[serde(default)]
    pub miss_reason: String,
}

impl Database {
    // ========== Findings ==========

    pub fn insert_findings(
        &self,
        batch_id: i64,
        task_id: i64,
        project_id: i64,
        findings: &[Value],
        fp_rules: &[Value],
    ) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut inserted = 0i64;

        let history: std::collections::HashMap<(String, String, i64), (i64, String, i64)> = {
            let mut h = std::collections::HashMap::new();
            let mut hist_stmt = conn.prepare(
                "SELECT rule_id, file_path, start_line, is_false_positive, fp_rule, reviewed \
                 FROM findings WHERE project_id=?1 AND (is_false_positive=1 OR reviewed=1) ORDER BY id DESC"
            ).map_err(|e| e.to_string())?;
            let rows = hist_stmt
                .query_map(params![project_id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, i64>(5)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                let (rule_id, file_path, start_line, is_fp, fp_rule, reviewed) =
                    r.map_err(|e| e.to_string())?;
                h.entry((rule_id, file_path, start_line))
                    .or_insert((is_fp, fp_rule, reviewed));
            }
            h
        };

        let mut stmt = conn.prepare(
            "INSERT INTO findings (task_id, project_id, batch_id, rule_id, severity, file_path, start_line, end_line, secret, author, commit_sha, commit_date, commit_msg, entropy, is_false_positive, fp_rule, reviewed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
        ).map_err(|e| e.to_string())?;

        // Pre-compile enabled FP rule regexes
        let mut compiled_rules: Vec<(String, regex::Regex)> = Vec::new();
        for rule in fp_rules {
            if rule["is_enabled"].as_i64() == Some(1) {
                if let Some(pat) = rule["pattern"].as_str() {
                    if let Ok(re) = regex::Regex::new(pat) {
                        compiled_rules.push((rule["name"].as_str().unwrap_or("").to_string(), re));
                    }
                }
            }
        }

        for f in findings {
            let rule_id = f["RuleID"].as_str().unwrap_or("unknown");
            let severity = classify_severity(rule_id);
            let file_path = f["File"].as_str().unwrap_or("");
            let secret = f["Secret"].as_str().unwrap_or("");
            let commit_msg = f["Message"].as_str().unwrap_or("");
            let start_line = f["StartLine"].as_i64().unwrap_or(0);

            // Apply FP rules via regex
            let mut is_fp = 0i64;
            let mut fp_rule_name = "";
            for (name, ref re) in &compiled_rules {
                let haystack = format!("{} {} {} {}", file_path, secret, rule_id, commit_msg);
                if re.is_match(&haystack) {
                    is_fp = 1;
                    fp_rule_name = name;
                    break;
                }
            }

            let mut reviewed = 0i64;
            if let Some(&(h_is_fp, _, h_reviewed)) =
                history.get(&(rule_id.to_string(), file_path.to_string(), start_line))
            {
                if h_is_fp == 1 {
                    continue;
                }
                if h_reviewed == 1 {
                    reviewed = 1;
                }
            }

            stmt.execute(params![
                task_id,
                project_id,
                batch_id,
                rule_id,
                severity,
                file_path,
                start_line,
                f["EndLine"].as_i64().unwrap_or(0),
                secret,
                f["Author"].as_str().unwrap_or(""),
                f["Commit"].as_str().unwrap_or(""),
                f["Date"].as_str().unwrap_or(""),
                commit_msg,
                f["Entropy"].as_f64().unwrap_or(0.0),
                is_fp,
                fp_rule_name,
                reviewed,
            ])
            .map_err(|e| e.to_string())?;
            inserted += 1;
        }
        // valid_count = inserted - FP count
        Ok(inserted)
    }

    /// Parameterized query — no SQL injection
    pub fn get_findings(
        &self,
        page: i64,
        page_size: i64,
        severity: Option<Vec<String>>,
        project_id: Option<i64>,
        rule_id: Option<&str>,
        status: Option<&str>,
        keyword: Option<&str>,
        batch_id: Option<i64>,
    ) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut sql = String::from(
            "SELECT f.id, f.task_id, f.project_id, f.batch_id, f.rule_id, f.severity, f.file_path, \
             f.start_line, f.end_line, f.secret, f.author, f.commit_sha, f.commit_date, f.commit_msg, \
             f.entropy, f.is_false_positive, f.fp_rule, f.reviewed, f.created_at, f.manual_team_name, \
             p.sv_name as project_name, p.git_url as git_url, \
             COALESCE(p.team_name, (SELECT tm.dept_name FROM team_members tm WHERE tm.user_name=f.author OR tm.nick_name=f.author LIMIT 1)) as team_name, \
             a.assignee_id as assignee_id, tm_assignee.nick_name as assignee_name, COALESCE(tm_assignee.email,'') as assignee_email, \
             COALESCE(a.assigned_at,'') as assigned_at, COALESCE(a.note,'') as assignment_note, \
             f.fp_predicted, COALESCE(f.fp_reason,'') as fp_reason, f.assignee_predicted, COALESCE(f.ai_confidence,'') as ai_confidence \
             FROM findings f LEFT JOIN projects p ON f.project_id=p.id \
             LEFT JOIN assignments a ON f.id=a.finding_id \
             LEFT JOIN team_members tm_assignee ON a.assignee_id=tm_assignee.id WHERE 1=1"
        );
        let mut count_sql = String::from("SELECT COUNT(*) FROM findings f WHERE 1=1");
        let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        // Severity filter (parameterized IN clause)
        if let Some(ref sevs) = severity {
            if !sevs.is_empty() {
                let placeholders: Vec<String> = sevs.iter().map(|_| "?".to_string()).collect();
                let clause = format!(" AND f.severity IN ({})", placeholders.join(","));
                sql.push_str(&clause);
                count_sql.push_str(&clause);
                for s in sevs {
                    param_values.push(Box::new(s.clone()));
                }
            }
        }

        // project_id — parameterized
        if let Some(pid) = project_id {
            sql.push_str(" AND f.project_id=?");
            count_sql.push_str(" AND f.project_id=?");
            param_values.push(Box::new(pid));
        }

        // rule_id — parameterized
        if let Some(rid) = rule_id {
            sql.push_str(" AND f.rule_id=?");
            count_sql.push_str(" AND f.rule_id=?");
            param_values.push(Box::new(rid.to_string()));
        }

        // status — no user input, safe
        if let Some(st) = status {
            if st == "false_positive" {
                sql.push_str(" AND f.is_false_positive=1");
                count_sql.push_str(" AND f.is_false_positive=1");
            } else if st == "confirmed" {
                sql.push_str(" AND f.reviewed=1 AND f.is_false_positive=0");
                count_sql.push_str(" AND f.reviewed=1 AND f.is_false_positive=0");
            } else if st == "pending" {
                sql.push_str(" AND f.reviewed=0");
                count_sql.push_str(" AND f.reviewed=0");
            }
        }

        // keyword — parameterized LIKE with wildcards added by us
        if let Some(kw) = keyword {
            let pattern = format!("%{}%", kw);
            sql.push_str(" AND (f.file_path LIKE ? OR f.secret LIKE ? OR f.rule_id LIKE ? OR f.author LIKE ? OR f.commit_sha LIKE ?)");
            count_sql.push_str(" AND (f.file_path LIKE ? OR f.secret LIKE ? OR f.rule_id LIKE ? OR f.author LIKE ? OR f.commit_sha LIKE ?)");
            for _ in 0..5 {
                param_values.push(Box::new(pattern.clone()));
            }
        }

        // batch_id — parameterized
        if let Some(bid) = batch_id {
            sql.push_str(" AND f.batch_id=?");
            count_sql.push_str(" AND f.batch_id=?");
            param_values.push(Box::new(bid));
        }

        // Count query
        let param_refs_count: Vec<&dyn rusqlite::types::ToSql> =
            param_values.iter().map(|p| p.as_ref()).collect();
        let total: i64 = conn
            .query_row(&count_sql, param_refs_count.as_slice(), |r| r.get(0))
            .unwrap_or(0);

        // Data query
        let offset = (page - 1) * page_size;
        sql.push_str(&format!(
            " ORDER BY CASE WHEN f.severity='high' THEN 0 WHEN f.severity='medium' THEN 1 ELSE 2 END, f.id DESC LIMIT {} OFFSET {}",
            page_size, offset
        ));

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            param_values.iter().map(|p| p.as_ref()).collect();

        let rows = stmt
            .query_map(param_refs.as_slice(), |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "task_id": row.get::<_, i64>(1)?,
                    "project_id": row.get::<_, i64>(2)?,
                    "batch_id": row.get::<_, i64>(3)?,
                    "rule_id": row.get::<_, String>(4)?,
                    "severity": row.get::<_, String>(5)?,
                    "file_path": row.get::<_, String>(6)?,
                    "start_line": row.get::<_, i64>(7)?,
                    "end_line": row.get::<_, i64>(8)?,
                    "secret": row.get::<_, String>(9)?,
                    "author": row.get::<_, String>(10)?,
                    "commit_sha": row.get::<_, String>(11)?,
                    "commit_date": row.get::<_, String>(12)?,
                    "commit_msg": row.get::<_, String>(13)?,
                    "entropy": row.get::<_, f64>(14)?,
                    "is_false_positive": row.get::<_, i64>(15)?,
                    "fp_rule": row.get::<_, String>(16)?,
                    "reviewed": row.get::<_, i64>(17)?,
                    "created_at": row.get::<_, String>(18)?,
                    "manual_team_name": row.get::<_, Option<String>>(19)?,
                    "project_name": row.get::<_, Option<String>>(20)?,
                    "git_url": row.get::<_, Option<String>>(21)?,
                    "team_name": row.get::<_, Option<String>>(22)?,
                    "assignee_id": row.get::<_, Option<i64>>(23)?,
                    "assignee_name": row.get::<_, Option<String>>(24)?,
                    "assignee_email": row.get::<_, Option<String>>(25)?,
                    "assigned_at": row.get::<_, Option<String>>(26)?,
                    "assignment_note": row.get::<_, Option<String>>(27)?,
                    "fp_predicted": row.get::<_, Option<i64>>(28)?,
                    "fp_reason": row.get::<_, String>(29)?,
                    "assignee_predicted": row.get::<_, Option<i64>>(30)?,
                    "ai_confidence": row.get::<_, String>(31)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(json!({ "data": rows, "total": total }))
    }

    /// Get distinct rule_ids for filter dropdown
    pub fn get_rule_options(&self) -> Result<Vec<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT DISTINCT rule_id FROM findings ORDER BY rule_id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn batch_mark_fp(
        &self,
        ids: Vec<i64>,
        status: &str,
        fp_rule: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let is_fp = if status == "false_positive" { 1 } else { 0 };
        let reviewed = 1;
        for id in &ids {
            conn.execute(
                "UPDATE findings SET is_false_positive=?1, reviewed=?2, fp_rule=COALESCE(?3, fp_rule) WHERE id=?4",
                params![is_fp, reviewed, fp_rule.unwrap_or(""), id],
            ).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn batch_mark_confirmed(&self, ids: Vec<i64>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("UPDATE findings SET is_false_positive=0, reviewed=1 WHERE id=?1")
            .map_err(|e| e.to_string())?;
        for id in &ids {
            stmt.execute(params![id]).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn update_finding_reviewed(&self, id: i64, reviewed: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let is_fp = if reviewed == 1 { 0 } else { 0 };
        conn.execute(
            "UPDATE findings SET reviewed=?1, is_false_positive=?2 WHERE id=?3",
            params![reviewed, is_fp, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_finding_team(&self, finding_id: i64, team_name: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let project_id: i64 = conn
            .query_row(
                "SELECT project_id FROM findings WHERE id=?1",
                params![finding_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if team_name.is_empty() {
            conn.execute(
                "UPDATE projects SET team_name=NULL WHERE id=?1",
                params![project_id],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "UPDATE projects SET team_name=?1 WHERE id=?2",
                params![team_name, project_id],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Apply parsed Excel false-positive rows by matching each row's
    /// `(git_url, rule_id, start_line)` exactly plus `file_path` as a **suffix**
    /// of the stored finding path.
    ///
    /// - `git_url` pins the repo (guards against same-named files in different
    ///   repos once file_path loses its repo prefix).
    /// - `rule_id` + `start_line` pin the leak location precisely.
    /// - `file_path` suffix match absorbs the workspace/clone-root prefix that
    ///   differs between the Excel (repo-relative path) and the DB (absolute
    ///   path under scan_workspace).
    ///
    /// Returns `(updated_finding_count, unmatched_rows)`. One Excel row may
    /// match multiple findings (the same leak recurs across team sheets), so
    /// `updated` can exceed the unique-row count. Duplicate keys are applied
    /// once (first occurrence wins for the `fp_rule` note).
    ///
    /// Runs in one transaction so a mid-loop error leaves the DB untouched.
    pub fn apply_false_positives(
        &self,
        rows: &[FpImportRow],
    ) -> Result<(i64, Vec<FpImportRow>), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        // SQLite UPDATE has no JOIN syntax, so git_url is enforced via an
        // `IN (SELECT id FROM projects WHERE git_url=?)` subquery.
        // file_path uses a suffix LIKE so the workspace prefix is ignored;
        // ESCAPE '\' neutralises any literal %/_ in the path.
        let mut stmt = tx
            .prepare(
                "UPDATE findings SET is_false_positive=1, reviewed=1, fp_rule=?1 \
                 WHERE rule_id=?2 AND start_line=?3 \
                 AND file_path LIKE '%' || ?4 ESCAPE '\\' \
                 AND project_id IN (SELECT id FROM projects WHERE git_url=?5)",
            )
            .map_err(|e| e.to_string())?;

        let mut updated: i64 = 0;
        let mut unmatched: Vec<FpImportRow> = Vec::new();
        let mut seen: std::collections::HashSet<(String, String, String, i64)> =
            std::collections::HashSet::new();

        for mut row in rows.iter().cloned() {
            // Skip keys already applied — the workbook repeats the same leak
            // across team detail sheets (e.g. 187 of 757 rows). Re-running the
            // UPDATE would re-count those findings and let later duplicates
            // overwrite the fp_rule note non-deterministically.
            let key = (
                row.git_url.clone(),
                row.rule_id.clone(),
                row.file_path.clone(),
                row.start_line,
            );
            if !seen.insert(key) {
                continue;
            }

            // Escape LIKE wildcards in the Excel path so they match literally.
            let escaped_path = row
                .file_path
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");

            // Build a readable fp_rule note, e.g. "Excel导入: 系统已下线"
            let note = format!(
                "Excel导入: {}",
                if row.reason.is_empty() {
                    row.category.clone()
                } else {
                    row.reason.clone()
                }
            );
            let changed = stmt
                .execute(params![
                    note,
                    row.rule_id,
                    row.start_line,
                    escaped_path,
                    row.git_url
                ])
                .map_err(|e| e.to_string())?;
            if changed == 0 {
                row.miss_reason = "数据库未找到匹配 finding".to_string();
                unmatched.push(row);
            } else {
                updated += changed as i64;
            }
        }

        drop(stmt);
        tx.commit().map_err(|e| e.to_string())?;
        Ok((updated, unmatched))
    }
}
