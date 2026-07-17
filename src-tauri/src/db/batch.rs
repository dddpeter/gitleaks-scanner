use rusqlite::params;
use serde_json::{json, Value};

use super::Database;

impl Database {
    // ========== Scan Batches & Tasks ==========

    pub fn create_batch(&self, name: &str, mode: &str) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        conn.execute("INSERT INTO scan_batches (batch_name, scan_mode, status, started_at) VALUES (?1, ?2, 'running', ?3)", params![name, mode, now]).map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn finish_batch(&self, batch_id: i64, status: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        conn.execute(
            "UPDATE scan_batches SET status=?1, finished_at=?2 WHERE id=?3",
            params![status, now, batch_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_batch_by_id(&self, batch_id: i64) -> Result<Option<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, batch_name, scan_mode, status, started_at, finished_at, created_at FROM scan_batches WHERE id=?1"
        ).map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map(params![batch_id], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "batch_name": row.get::<_, String>(1)?,
                    "scan_mode": row.get::<_, String>(2)?,
                    "status": row.get::<_, String>(3)?,
                    "started_at": row.get::<_, Option<String>>(4)?,
                    "finished_at": row.get::<_, Option<String>>(5)?,
                    "created_at": row.get::<_, Option<String>>(6)?,
                }))
            })
            .map_err(|e| e.to_string())?;
        rows.next().transpose().map_err(|e| e.to_string())
    }

    pub fn get_scan_batches(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, batch_name, scan_mode, status, started_at, finished_at, created_at FROM scan_batches ORDER BY id DESC").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "batch_name": row.get::<_, String>(1)?,
                    "scan_mode": row.get::<_, String>(2)?,
                    "status": row.get::<_, String>(3)?,
                    "started_at": row.get::<_, Option<String>>(4)?,
                    "finished_at": row.get::<_, Option<String>>(5)?,
                    "created_at": row.get::<_, Option<String>>(6)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn create_task(
        &self,
        batch_id: i64,
        project_id: i64,
        git_url: &str,
        mode: &str,
    ) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO scan_tasks (batch_id, project_id, git_url, scan_mode, status) VALUES (?1, ?2, ?3, ?4, 'pending')", params![batch_id, project_id, git_url, mode]).map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_task(
        &self,
        task_id: i64,
        status: &str,
        raw: i64,
        valid: i64,
        error: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        conn.execute(
            "UPDATE scan_tasks SET status=?1, raw_count=?2, valid_count=?3, error_msg=?4, finished_at=?5 WHERE id=?6",
            params![status, raw, valid, error, now, task_id],
        ).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn start_task(&self, task_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        conn.execute(
            "UPDATE scan_tasks SET status='running', started_at=?1 WHERE id=?2",
            params![now, task_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_batch_tasks(&self, batch_id: i64) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, git_url, scan_mode, status, raw_count, valid_count, error_msg FROM scan_tasks WHERE batch_id=?1"
        ).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![batch_id], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "project_id": row.get::<_, i64>(1)?,
                    "git_url": row.get::<_, String>(2)?,
                    "scan_mode": row.get::<_, String>(3)?,
                    "status": row.get::<_, String>(4)?,
                    "raw_count": row.get::<_, i64>(5)?,
                    "valid_count": row.get::<_, i64>(6)?,
                    "error_msg": row.get::<_, Option<String>>(7)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }
}
