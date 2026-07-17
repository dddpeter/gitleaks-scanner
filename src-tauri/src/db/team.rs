use rusqlite::params;
use serde_json::{json, Value};

use super::Database;

impl Database {
    pub fn seed_team_members(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM team_members", [], |r| r.get(0))
            .unwrap_or(0);
        if count > 0 {
            return Ok(());
        }

        // Demo seed data only — real teams should be imported via the UI.
        // Each tuple: (user_name, nick_name, dept_name).
        let members: &[(&str, &str, &str)] = &[
            ("alice", "Alice Chen", "Engineering"),
            ("bob", "Bob Wang", "Engineering"),
            ("carol", "Carol Liu", "Security"),
            ("dave", "Dave Zhao", "Security"),
            ("erin", "Erin Sun", "Operations"),
        ];
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for (user_name, nick_name, dept_name) in members {
            tx.execute(
                "INSERT OR IGNORE INTO team_members (user_name, nick_name, dept_name) VALUES (?1, ?2, ?3)",
                params![user_name, nick_name, dept_name],
            ).map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_team_by_author(&self, author: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        let query =
            "SELECT dept_name FROM team_members WHERE user_name = ?1 OR nick_name = ?1 LIMIT 1";
        conn.query_row(query, params![author], |r| r.get::<_, String>(0))
            .ok()
    }

    pub fn get_all_teams(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT dept_name, COUNT(*) as cnt FROM team_members GROUP BY dept_name ORDER BY cnt DESC"
        ).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(json!({
                    "dept_name": r.get::<_, String>(0)?,
                    "count": r.get::<_, i64>(1)?,
                }))
            })
            .map_err(|e| e.to_string())?;
        let teams: Vec<Value> = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(json!(teams))
    }
    pub fn cleanup_no_author(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

        let deleted_findings: i64 = tx
            .execute(
                "DELETE FROM findings WHERE author IS NULL OR author = ''",
                [],
            )
            .map_err(|e| e.to_string())? as i64;

        let deleted_tasks: i64 = tx.execute(
            "DELETE FROM scan_tasks WHERE id NOT IN (SELECT DISTINCT task_id FROM findings WHERE task_id IS NOT NULL)", []
        ).map_err(|e| e.to_string())? as i64;

        let deleted_batches: i64 = tx.execute(
            "DELETE FROM scan_batches WHERE id NOT IN (SELECT DISTINCT batch_id FROM findings WHERE batch_id IS NOT NULL)", []
        ).map_err(|e| e.to_string())? as i64;

        tx.commit().map_err(|e| e.to_string())?;
        Ok(
            json!({ "deleted_findings": deleted_findings, "deleted_tasks": deleted_tasks, "deleted_batches": deleted_batches }),
        )
    }

    /// 批量写入 AI 分析结果（单事务，要么全成要么全回滚）。
    /// items: (finding_id, is_fp, fp_reason, assignee_id, confidence)
    /// assignee_id <= 0 表示不推荐分配人，仅写误报判定。
    pub fn apply_ai_analyses(
        &self,
        items: &[(i64, bool, String, i64, String)],
    ) -> Result<(), String> {
        if items.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for (finding_id, is_fp, fp_reason, assignee_id, confidence) in items {
            let fp_val = if *is_fp { 1 } else { 2 };
            tx.execute(
                "UPDATE findings SET fp_predicted=?1, fp_reason=?2 WHERE id=?3",
                params![fp_val, fp_reason, finding_id],
            )
            .map_err(|e| e.to_string())?;
            if *assignee_id > 0 {
                tx.execute(
                    "UPDATE findings SET assignee_predicted=?1, ai_confidence=?2 WHERE id=?3",
                    params![assignee_id, confidence, finding_id],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }
}
