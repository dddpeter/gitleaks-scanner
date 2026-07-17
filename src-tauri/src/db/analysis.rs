use rusqlite::params;
use serde_json::{json, Value};

use super::{mask_secret, Database};

impl Database {
    // ========== AI 预分析 ==========

    /// 更新单条 finding 的误报预测结果
    pub fn update_fp_prediction(
        &self,
        finding_id: i64,
        fp_predicted: i64,
        fp_reason: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE findings SET fp_predicted=?1, fp_reason=?2 WHERE id=?3",
            params![fp_predicted, fp_reason, finding_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 更新单条 finding 的 AI 推荐分配人
    pub fn update_assignee_prediction(
        &self,
        finding_id: i64,
        assignee_id: i64,
        confidence: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE findings SET assignee_predicted=?1, ai_confidence=?2 WHERE id=?3",
            params![assignee_id, confidence, finding_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 查某批次 findings（供 AI 分析调用）。unanalyzed_only=true 时只返回 ai_confidence 为空的
    pub fn list_findings_for_analysis(
        &self,
        batch_id: i64,
        unanalyzed_only: bool,
    ) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let extra = if unanalyzed_only {
            " AND (f.ai_confidence IS NULL OR f.ai_confidence='') AND (f.fp_predicted IS NULL OR f.fp_predicted=0)"
        } else {
            ""
        };
        let sql = format!(
            "SELECT f.id, f.rule_id, f.severity, f.file_path, f.commit_msg, f.secret, \
             COALESCE(f.author,''), f.batch_id, \
             COALESCE(f.manual_team_name, p.team_name) as team_name \
             FROM findings f \
             LEFT JOIN projects p ON f.project_id=p.id \
             WHERE f.batch_id=?1 AND f.is_false_positive=0 AND f.severity IN ('high', 'medium'){} \
             ORDER BY CASE f.severity WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END",
            extra
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![batch_id], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "rule_id": row.get::<_, String>(1)?,
                    "severity": row.get::<_, String>(2)?,
                    "file_path": row.get::<_, String>(3)?,
                    "commit_msg": row.get::<_, String>(4)?,
                    "secret_masked": mask_secret(row.get::<_, String>(5)?),
                    "author": row.get::<_, String>(6)?,
                    "batch_id": row.get::<_, i64>(7)?,
                    "team_name": row.get::<_, String>(8)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    /// 查单条 finding（供 AI 单条重试，不限 severity / 误报状态，强制重跑）
    pub fn list_single_finding_for_analysis(&self, finding_id: i64) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT f.id, f.rule_id, f.severity, f.file_path, f.commit_msg, f.secret, \
             COALESCE(f.author,''), f.batch_id, \
             COALESCE(f.manual_team_name, p.team_name) as team_name \
             FROM findings f \
             LEFT JOIN projects p ON f.project_id=p.id \
             WHERE f.id=?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![finding_id], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "rule_id": row.get::<_, String>(1)?,
                    "severity": row.get::<_, String>(2)?,
                    "file_path": row.get::<_, String>(3)?,
                    "commit_msg": row.get::<_, String>(4)?,
                    "secret_masked": mask_secret(row.get::<_, String>(5)?),
                    "author": row.get::<_, String>(6)?,
                    "batch_id": row.get::<_, i64>(7)?,
                    "team_name": row.get::<_, String>(8)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    /// 查所有团队成员（供 Rig Agent 推荐 assignee）
    pub fn list_members_for_agent(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, nick_name, user_name, dept_name FROM team_members ORDER BY dept_name, id"
        ).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "nick_name": row.get::<_, String>(1)?,
                    "user_name": row.get::<_, String>(2)?,
                    "dept_name": row.get::<_, String>(3)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }
}
