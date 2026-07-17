use rusqlite::params;
use serde_json::{json, Value};

use super::Database;

impl Database {
    // ========== Assignments ==========

    pub fn list_team_members_with_email(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, user_name, nick_name, dept_name, COALESCE(email, '') as email \
             FROM team_members ORDER BY dept_name, id",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "user_name": row.get::<_, String>(1)?,
                    "nick_name": row.get::<_, String>(2)?,
                    "dept_name": row.get::<_, String>(3)?,
                    "email": row.get::<_, String>(4)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn assign_finding(
        &self,
        finding_id: i64,
        assignee_id: i64,
        note: Option<&str>,
        assigned_by: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        // UPSERT: 重复分配则更新
        let note_trimmed = note.unwrap_or("").chars().take(500).collect::<String>();
        conn.execute(
            "INSERT INTO assignments (finding_id, assignee_id, assigned_by, note) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(finding_id) DO UPDATE SET \
             assignee_id=excluded.assignee_id, \
             assigned_by=excluded.assigned_by, \
             assigned_at=CURRENT_TIMESTAMP, \
             note=excluded.note",
            params![finding_id, assignee_id, assigned_by, note_trimmed],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn batch_assign_findings(
        &self,
        finding_ids: Vec<i64>,
        assignee_id: i64,
        note: Option<&str>,
        assigned_by: &str,
        mode: &str,
    ) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut count = 0usize;
        let note_trimmed = note.unwrap_or("").chars().take(500).collect::<String>();
        for fid in finding_ids {
            // mode: "overwrite" 覆盖; "skip" 跳过已分配; "unassigned" 仅处理未分配
            if mode == "unassigned" {
                let exists: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM assignments WHERE finding_id=?1)",
                        params![fid],
                        |r| r.get(0),
                    )
                    .unwrap_or(false);
                if exists {
                    continue;
                }
            }
            // skip 模式不覆盖已有
            if mode == "skip" {
                let exists: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM assignments WHERE finding_id=?1)",
                        params![fid],
                        |r| r.get(0),
                    )
                    .unwrap_or(false);
                if exists {
                    continue;
                }
            }
            // overwrite 模式（默认）：直接 UPSERT
            conn.execute(
                "INSERT INTO assignments (finding_id, assignee_id, assigned_by, note) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(finding_id) DO UPDATE SET \
                 assignee_id=excluded.assignee_id, \
                 assigned_by=excluded.assigned_by, \
                 assigned_at=CURRENT_TIMESTAMP, \
                 note=excluded.note",
                params![fid, assignee_id, assigned_by, note_trimmed],
            )
            .map_err(|e| e.to_string())?;
            count += 1;
        }
        Ok(count)
    }

    pub fn unassign_finding(&self, finding_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM assignments WHERE finding_id=?1",
            params![finding_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_assignment_for_finding(&self, finding_id: i64) -> Result<Option<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT a.assignee_id, tm.nick_name, COALESCE(tm.email, '') as email, \
             a.assigned_by, a.assigned_at, COALESCE(a.note, '') as note \
             FROM assignments a LEFT JOIN team_members tm ON a.assignee_id=tm.id \
             WHERE a.finding_id=?1",
            )
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map(params![finding_id], |row| {
                Ok(json!({
                    "assignee_id": row.get::<_, i64>(0)?,
                    "assignee_name": row.get::<_, String>(1)?,
                    "assignee_email": row.get::<_, String>(2)?,
                    "assigned_by": row.get::<_, String>(3)?,
                    "assigned_at": row.get::<_, String>(4)?,
                    "note": row.get::<_, String>(5)?,
                }))
            })
            .map_err(|e| e.to_string())?;
        match rows.next() {
            Some(r) => Ok(Some(r.map_err(|e| e.to_string())?)),
            None => Ok(None),
        }
    }

    // ========== Team Default Assignees ==========
    // maintainer 2026-06-30 立：每个团队配一个默认分配人，
    // 导出 xlsx 时未分配的条目自动落到这个默认成员头上，标记为"自动分配"。

    pub fn list_team_defaults(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT tda.id, tda.team_name, tda.assignee_id, \
             tm.nick_name, COALESCE(tm.email, '') as email, tm.dept_name, \
             COALESCE(tda.note, '') as note, tda.updated_at \
             FROM team_default_assignees tda \
             LEFT JOIN team_members tm ON tda.assignee_id=tm.id \
             ORDER BY tda.team_name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "team_name": row.get::<_, String>(1)?,
                    "assignee_id": row.get::<_, i64>(2)?,
                    "assignee_name": row.get::<_, Option<String>>(3)?,
                    "assignee_email": row.get::<_, Option<String>>(4)?,
                    "dept_name": row.get::<_, Option<String>>(5)?,
                    "note": row.get::<_, String>(6)?,
                    "updated_at": row.get::<_, Option<String>>(7)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn upsert_team_default(
        &self,
        team_name: &str,
        assignee_id: i64,
        note: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        // 验证 assignee_id 必须存在于 team_members
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM team_members WHERE id=?1)",
                params![assignee_id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if !exists {
            return Err(format!(
                "assignee_id {} 不在 team_members 表中",
                assignee_id
            ));
        }
        conn.execute(
            "INSERT INTO team_default_assignees (team_name, assignee_id, note) \
             VALUES (?1, ?2, ?3) \
             ON CONFLICT(team_name) DO UPDATE SET \
             assignee_id=excluded.assignee_id, \
             note=excluded.note, \
             updated_at=CURRENT_TIMESTAMP",
            params![team_name, assignee_id, note.unwrap_or("")],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_team_default(&self, team_name: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let affected = conn
            .execute(
                "DELETE FROM team_default_assignees WHERE team_name=?1",
                params![team_name],
            )
            .map_err(|e| e.to_string())?;
        if affected == 0 {
            return Err(format!("团队 '{}' 没有配置默认成员", team_name));
        }
        Ok(())
    }

    pub fn batch_auto_assign(&self, batch_id: i64, overwrite: bool) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        if overwrite {
            conn.execute(
                "DELETE FROM assignments WHERE finding_id IN \
                 (SELECT f.id FROM findings f WHERE f.batch_id = ?1 AND f.is_false_positive = 0)",
                params![batch_id],
            )
            .map_err(|e| e.to_string())?;
        }

        // 1. 优先按作者匹配 team_members
        let a = conn
            .execute(
                "INSERT OR IGNORE INTO assignments (finding_id, assignee_id, assigned_by, note) \
             SELECT f.id, tm.id, 'auto', '' \
             FROM findings f \
             JOIN team_members tm ON tm.user_name = f.author OR tm.nick_name = f.author \
             WHERE f.batch_id = ?1 AND f.is_false_positive = 0",
                params![batch_id],
            )
            .map_err(|e| e.to_string())?;

        // 2. 仍未分配的按团队默认指定人兜底
        let b = conn
            .execute(
                "INSERT OR IGNORE INTO assignments (finding_id, assignee_id, assigned_by, note) \
             SELECT f.id, tda.assignee_id, 'auto', '' \
             FROM findings f \
             JOIN team_default_assignees tda ON tda.team_name = COALESCE(f.manual_team_name, \
                 (SELECT p.team_name FROM projects p WHERE p.id = f.project_id)) \
             LEFT JOIN assignments a2 ON f.id = a2.finding_id \
             WHERE f.batch_id = ?1 AND f.is_false_positive = 0 AND a2.id IS NULL \
             AND tda.assignee_id IS NOT NULL",
                params![batch_id],
            )
            .map_err(|e| e.to_string())?;

        Ok((a + b) as i64)
    }
}
