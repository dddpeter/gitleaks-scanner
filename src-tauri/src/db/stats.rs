use rusqlite::params;
use serde_json::{json, Value};

use super::Database;

impl Database {
    // ========== Dashboard Stats ==========

    pub fn get_dashboard_stats(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let total_projects: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM projects WHERE is_enabled=1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let valid_leaks: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM findings WHERE is_false_positive=0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let high_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM findings WHERE severity='high' AND is_false_positive=0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let fp_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM findings WHERE is_false_positive=1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let total_batches: i64 = conn
            .query_row("SELECT COUNT(*) FROM scan_batches", [], |r| r.get(0))
            .unwrap_or(0);

        let projects_with_leaks: i64 = conn
            .query_row(
                "SELECT COUNT(DISTINCT project_id) FROM findings WHERE is_false_positive=0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let clean_projects = total_projects - projects_with_leaks;

        // Rule distribution
        let mut rule_stmt = conn.prepare(
            "SELECT rule_id, COUNT(*) as count FROM findings WHERE is_false_positive=0 GROUP BY rule_id ORDER BY count DESC LIMIT 10"
        ).map_err(|e| e.to_string())?;
        let rule_dist: Vec<Value> = rule_stmt
            .query_map([], |row| {
                Ok(json!({ "rule_id": row.get::<_, String>(0)?, "count": row.get::<_, i64>(1)? }))
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();

        // Severity distribution
        let mut sev_stmt = conn.prepare(
            "SELECT severity, COUNT(*) as count FROM findings WHERE is_false_positive=0 GROUP BY severity"
        ).map_err(|e| e.to_string())?;
        let sev_dist: serde_json::Map<String, Value> = sev_stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|(k, v)| (k, json!(v)))
            .collect();

        // System distribution
        let mut sys_stmt = conn.prepare(
            "SELECT p.sys_name, COUNT(f.id) as count FROM findings f LEFT JOIN projects p ON f.project_id=p.id WHERE f.is_false_positive=0 GROUP BY p.sys_name ORDER BY count DESC LIMIT 15"
        ).map_err(|e| e.to_string())?;
        let sys_dist: Vec<Value> = sys_stmt.query_map([], |row| {
            Ok(json!({ "sys_name": row.get::<_, Option<String>>(0)?.unwrap_or_default(), "count": row.get::<_, i64>(1)? }))
        }).map_err(|e| e.to_string())?.flatten().collect();

        Ok(json!({
            "total_projects": total_projects,
            "valid_leaks": valid_leaks,
            "high_count": high_count,
            "fp_count": fp_count,
            "clean_projects": clean_projects,
            "total_batches": total_batches,
            "rule_distribution": rule_dist,
            "severity_distribution": sev_dist,
            "system_distribution": sys_dist,
        }))
    }

    // ========== Leak Trend ==========

    pub fn get_leak_trend(&self, range: &str) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let offset = match range {
            "7d" => "-7 days",
            "1y" => "-1 year",
            _ => "-30 days",
        };
        let mut stmt = conn.prepare(
            "WITH RECURSIVE dates(d) AS ( \
                SELECT date('now', ?1) UNION ALL \
                SELECT date(d, '+1 day') FROM dates WHERE d < date('now') \
             ), daily AS ( \
                SELECT date(created_at) as dd, \
                 SUM(CASE WHEN is_false_positive=0 THEN 1 ELSE 0 END) as inc_leaked, \
                 SUM(CASE WHEN is_false_positive=0 AND reviewed=1 THEN 1 ELSE 0 END) as inc_resolved, \
                 SUM(CASE WHEN is_false_positive=0 AND reviewed=0 THEN 1 ELSE 0 END) as inc_unresolved, \
                 SUM(CASE WHEN is_false_positive=1 THEN 1 ELSE 0 END) as inc_fp \
             FROM findings GROUP BY date(created_at) \
             ) \
             SELECT dates.d as date, \
              COALESCE(SUM(daily.inc_leaked) OVER (ORDER BY dates.d), 0) as leaked, \
              COALESCE(SUM(daily.inc_resolved) OVER (ORDER BY dates.d), 0) as resolved, \
              COALESCE(SUM(daily.inc_unresolved) OVER (ORDER BY dates.d), 0) as unresolved, \
              COALESCE(SUM(daily.inc_fp) OVER (ORDER BY dates.d), 0) as fp \
             FROM dates LEFT JOIN daily ON daily.dd = dates.d ORDER BY dates.d"
        ).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![offset], |row| {
                Ok(json!({
                    "date": row.get::<_, String>(0)?,
                    "leaked": row.get::<_, i64>(1)?,
                    "resolved": row.get::<_, i64>(2)?,
                    "unresolved": row.get::<_, i64>(3)?,
                    "fp": row.get::<_, i64>(4)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        Ok(rows)
    }

    // ========== History Comparison ==========

    pub fn get_history_comparison(&self, batch_a: i64, batch_b: i64) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT p.sv_name as project, f.project_id, \
             SUM(CASE WHEN f.batch_id=?1 THEN 1 ELSE 0 END) as count_a, \
             SUM(CASE WHEN f.batch_id=?2 THEN 1 ELSE 0 END) as count_b \
             FROM findings f LEFT JOIN projects p ON f.project_id=p.id \
             WHERE f.batch_id IN (?1, ?2) AND f.is_false_positive=0 \
             GROUP BY f.project_id ORDER BY ABS(count_b - count_a) DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![batch_a, batch_b], |row| {
                let count_a: i64 = row.get(2)?;
                let count_b: i64 = row.get(3)?;
                Ok(json!({
                    "project": row.get::<_, String>(0)?,
                    "project_id": row.get::<_, i64>(1)?,
                    "count_a": count_a,
                    "count_b": count_b,
                    "delta": count_b - count_a,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    /// Drill-down: get specific findings for a project across two batches
    pub fn get_history_drilldown(
        &self,
        batch_a: i64,
        batch_b: i64,
        project_id: i64,
    ) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        // Findings in A but not in B (resolved)
        let mut stmt_a = conn.prepare(
            "SELECT f.id, f.rule_id, f.file_path, f.start_line, f.secret, f.severity, f.commit_sha, f.author \
             FROM findings f \
             WHERE f.batch_id=?1 AND f.project_id=?2 AND f.is_false_positive=0 \
             AND NOT EXISTS (SELECT 1 FROM findings f2 WHERE f2.batch_id=?3 AND f2.project_id=?2 AND f2.is_false_positive=0 AND f2.file_path=f.file_path AND f2.start_line=f.start_line AND f2.rule_id=f.rule_id)"
        ).map_err(|e| e.to_string())?;
        let resolved: Vec<Value> = stmt_a
            .query_map(params![batch_a, project_id, batch_b], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "rule_id": row.get::<_, String>(1)?,
                    "file_path": row.get::<_, String>(2)?,
                    "start_line": row.get::<_, i64>(3)?,
                    "secret": row.get::<_, String>(4)?,
                    "severity": row.get::<_, String>(5)?,
                    "commit_sha": row.get::<_, String>(6)?,
                    "author": row.get::<_, String>(7)?,
                    "change": "resolved",
                }))
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();

        // Findings in B but not in A (new)
        let mut stmt_b = conn.prepare(
            "SELECT f.id, f.rule_id, f.file_path, f.start_line, f.secret, f.severity, f.commit_sha, f.author \
             FROM findings f \
             WHERE f.batch_id=?1 AND f.project_id=?2 AND f.is_false_positive=0 \
             AND NOT EXISTS (SELECT 1 FROM findings f2 WHERE f2.batch_id=?3 AND f2.project_id=?2 AND f2.is_false_positive=0 AND f2.file_path=f.file_path AND f2.start_line=f.start_line AND f2.rule_id=f.rule_id)"
        ).map_err(|e| e.to_string())?;
        let new_leaks: Vec<Value> = stmt_b
            .query_map(params![batch_b, project_id, batch_a], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "rule_id": row.get::<_, String>(1)?,
                    "file_path": row.get::<_, String>(2)?,
                    "start_line": row.get::<_, i64>(3)?,
                    "secret": row.get::<_, String>(4)?,
                    "severity": row.get::<_, String>(5)?,
                    "commit_sha": row.get::<_, String>(6)?,
                    "author": row.get::<_, String>(7)?,
                    "change": "new",
                }))
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();

        Ok(json!({
            "resolved": resolved,
            "new": new_leaks,
        }))
    }
}
