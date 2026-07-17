use rusqlite::{params, Connection};
use serde_json::{json, Value};

use super::Database;

impl Database {
    // ========== Projects ==========

    pub fn get_projects(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, sys_name, sv_name, git_url, is_enabled, team_name FROM projects ORDER BY id").map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "sys_name": row.get::<_, String>(1)?,
                    "sv_name": row.get::<_, String>(2)?,
                    "git_url": row.get::<_, String>(3)?,
                    "is_enabled": row.get::<_, i64>(4)?,
                    "team_name": row.get::<_, Option<String>>(5)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn add_project(
        &self,
        sys_name: &str,
        sv_name: &str,
        git_url: &str,
        team_name: Option<&str>,
    ) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("INSERT OR IGNORE INTO projects (sys_name, sv_name, git_url, team_name) VALUES (?1, ?2, ?3, ?4)",
            params![sys_name, sv_name, git_url, team_name]).map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_project_team(&self, id: i64, team_name: Option<&str>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE projects SET team_name=?1 WHERE id=?2",
            params![team_name, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn import_projects_csv(&self, csv_content: &str) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut imported = 0i64;
        let mut stmt = conn
            .prepare(
                "INSERT OR IGNORE INTO projects (sys_name, sv_name, git_url) VALUES (?1, ?2, ?3)",
            )
            .map_err(|e| e.to_string())?;
        for line in csv_content.lines().skip(1) {
            let parts: Vec<&str> = line.splitn(3, ',').collect();
            if parts.len() >= 3 {
                let sys_name = parts[0].trim().trim_matches('"').to_string();
                let sv_name = parts[1].trim().trim_matches('"').to_string();
                let git_url = parts[2].trim().trim_matches('"').to_string();
                if !git_url.is_empty() {
                    let affected = stmt
                        .execute(params![sys_name, sv_name, git_url])
                        .map_err(|e| e.to_string())?;
                    imported += affected as i64;
                }
            }
        }
        Ok(imported)
    }

    pub fn import_projects_db(&self, db_path: &str) -> Result<i64, String> {
        let src = Connection::open(db_path).map_err(|e| e.to_string())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut imported = 0i64;
        let mut src_stmt = src
            .prepare("SELECT sys_name, sv_name, git_url FROM repos_unique")
            .map_err(|e| e.to_string())?;
        let mut dst_stmt = conn
            .prepare(
                "INSERT OR IGNORE INTO projects (sys_name, sv_name, git_url) VALUES (?1, ?2, ?3)",
            )
            .map_err(|e| e.to_string())?;
        let rows = src_stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (sys, sv, url) = row.map_err(|e| e.to_string())?;
            imported += dst_stmt
                .execute(params![sys, sv, url])
                .map_err(|e| e.to_string())? as i64;
        }
        Ok(imported)
    }

    pub fn toggle_project(&self, id: i64, enabled: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE projects SET is_enabled=?1 WHERE id=?2",
            params![enabled, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}
