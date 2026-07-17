use rusqlite::params;
use serde_json::{json, Value};

use super::{classify_severity, Database};

impl Database {
    // ========== FP Rules ==========

    pub fn get_fp_rules(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, name, description, pattern, severity, is_builtin, is_enabled FROM fp_rules ORDER BY is_builtin DESC, id").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "name": row.get::<_, String>(1)?,
                    "description": row.get::<_, String>(2)?,
                    "pattern": row.get::<_, String>(3)?,
                    "severity": row.get::<_, String>(4)?,
                    "is_builtin": row.get::<_, i64>(5)?,
                    "is_enabled": row.get::<_, i64>(6)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn add_fp_rule(
        &self,
        name: &str,
        description: &str,
        pattern: &str,
        severity: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("INSERT OR IGNORE INTO fp_rules (name, description, pattern, severity, is_builtin, is_enabled) VALUES (?1, ?2, ?3, ?4, 0, 1)", params![name, description, pattern, severity]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_fp_rule(
        &self,
        id: i64,
        description: &str,
        pattern: &str,
        severity: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE fp_rules SET description=?1, pattern=?2, severity=?3 WHERE id=?4 AND is_builtin=0",
            params![description, pattern, severity, id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_fp_rule(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM fp_rules WHERE id=?1 AND is_builtin=0",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn toggle_fp_rule(&self, id: i64, enabled: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE fp_rules SET is_enabled=?1 WHERE id=?2",
            params![enabled, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Reapply FP rules using regex matching (not SQL LIKE)
    pub fn reapply_fp_rules(&self) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let rules = self.get_fp_rules()?;

        // Pre-compile enabled FP rule regexes
        let mut compiled_rules: Vec<(String, regex::Regex)> = Vec::new();
        for rule in &rules {
            if rule["is_enabled"].as_i64() == Some(1) {
                if let Some(pat) = rule["pattern"].as_str() {
                    if let Ok(re) = regex::Regex::new(pat) {
                        compiled_rules.push((rule["name"].as_str().unwrap_or("").to_string(), re));
                    }
                }
            }
        }

        // Reset all findings FP status
        conn.execute(
            "UPDATE findings SET is_false_positive=0, fp_rule=NULL, reviewed=0 WHERE 1=1",
            [],
        )
        .ok();

        // Load all findings and apply regex rules
        let mut stmt = conn
            .prepare(
                "SELECT id, file_path, secret, rule_id, COALESCE(commit_msg, '') FROM findings",
            )
            .map_err(|e| e.to_string())?;

        let mut count = 0i64;
        let mut update_stmt = conn
            .prepare("UPDATE findings SET is_false_positive=1, fp_rule=?1, reviewed=1 WHERE id=?2")
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;

        for row in rows {
            let (id, file_path, secret, rule_id, commit_msg) = row.map_err(|e| e.to_string())?;
            for (name, ref re) in &compiled_rules {
                let haystack = format!("{} {} {} {}", file_path, secret, rule_id, commit_msg);
                if re.is_match(&haystack) {
                    update_stmt.execute(params![name, id]).ok();
                    count += 1;
                    break;
                }
            }
        }

        // Also re-classify severity
        let mut findings: Vec<(i64, String)> = Vec::new();
        let mut f_stmt = conn
            .prepare("SELECT id, rule_id FROM findings")
            .map_err(|e| e.to_string())?;
        for row in f_stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?
            .flatten()
        {
            findings.push(row);
        }
        let mut u_stmt = conn
            .prepare("UPDATE findings SET severity=?1 WHERE id=?2")
            .map_err(|e| e.to_string())?;
        for (id, rule_id) in findings {
            let sev = classify_severity(&rule_id);
            u_stmt.execute(params![sev, id]).ok();
        }

        Ok(count)
    }
}
