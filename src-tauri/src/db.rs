use crate::config;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::sync::Mutex;

pub struct Database {
    pub conn: Mutex<Connection>,
}

impl Database {
    pub fn new(db_path: &str) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(|e| e.to_string())?;
        let db = Self { conn: Mutex::new(conn) };
        db.init_tables()?;
        Ok(db)
    }

    fn init_tables(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "            CREATE TABLE IF NOT EXISTS projects (
                id INTEGER PRIMARY KEY,
                sys_name TEXT NOT NULL,
                sv_name TEXT NOT NULL,
                git_url TEXT NOT NULL UNIQUE,
                is_enabled INTEGER DEFAULT 1,
                team_name TEXT
            );
            CREATE TABLE IF NOT EXISTS scan_batches (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                batch_name TEXT NOT NULL,
                scan_mode TEXT DEFAULT 'full',
                status TEXT DEFAULT 'pending',
                started_at TEXT,
                finished_at TEXT,
                created_at TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS scan_tasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                batch_id INTEGER REFERENCES scan_batches(id),
                project_id INTEGER REFERENCES projects(id),
                git_url TEXT NOT NULL,
                scan_mode TEXT DEFAULT 'full',
                status TEXT DEFAULT 'pending',
                sonar_exit INTEGER,
                gitleaks_exit INTEGER,
                raw_count INTEGER DEFAULT 0,
                valid_count INTEGER DEFAULT 0,
                error_msg TEXT,
                started_at TEXT,
                finished_at TEXT
            );
            CREATE TABLE IF NOT EXISTS findings (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id INTEGER REFERENCES scan_tasks(id),
                project_id INTEGER REFERENCES projects(id),
                batch_id INTEGER REFERENCES scan_batches(id),
                rule_id TEXT NOT NULL,
                severity TEXT DEFAULT 'low',
                file_path TEXT NOT NULL,
                start_line INTEGER,
                end_line INTEGER,
                secret TEXT,
                author TEXT,
                commit_sha TEXT,
                commit_date TEXT,
                commit_msg TEXT,
                entropy REAL,
                is_false_positive INTEGER DEFAULT 0,
                fp_rule TEXT,
                reviewed INTEGER DEFAULT 0,
                created_at TEXT DEFAULT (datetime('now')),
                manual_team_name TEXT
            );
            CREATE TABLE IF NOT EXISTS fp_rules (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                description TEXT,
                pattern TEXT NOT NULL,
                severity TEXT DEFAULT 'ignore',
                is_builtin INTEGER DEFAULT 0,
                is_enabled INTEGER DEFAULT 1,
                created_at TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_findings_severity ON findings(severity);
            CREATE INDEX IF NOT EXISTS idx_findings_batch ON findings(batch_id);
            CREATE INDEX IF NOT EXISTS idx_findings_project ON findings(project_id);
            CREATE INDEX IF NOT EXISTS idx_findings_rule ON findings(rule_id);
            CREATE TABLE IF NOT EXISTS team_members (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_name TEXT NOT NULL,
                nick_name TEXT NOT NULL,
                dept_name TEXT NOT NULL,
                email TEXT
            );
            CREATE TABLE IF NOT EXISTS assignments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                finding_id INTEGER NOT NULL UNIQUE,
                assignee_id INTEGER NOT NULL,
                assigned_by TEXT NOT NULL DEFAULT '',
                assigned_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                note TEXT,
                FOREIGN KEY (finding_id) REFERENCES findings(id) ON DELETE CASCADE,
                FOREIGN KEY (assignee_id) REFERENCES team_members(id)
            );
            CREATE INDEX IF NOT EXISTS idx_assignments_assignee ON assignments(assignee_id);
            CREATE TABLE IF NOT EXISTS team_default_assignees (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                team_name TEXT NOT NULL UNIQUE,
                assignee_id INTEGER NOT NULL,
                note TEXT,
                updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
                FOREIGN KEY (assignee_id) REFERENCES team_members(id)
            );
            CREATE INDEX IF NOT EXISTS idx_team_default_team ON team_default_assignees(team_name);"
        ).map_err(|e| e.to_string())?;

        // Migrations: add columns introduced after initial schema.
        let migrations: Vec<(&str, &str, &str)> = vec![
            ("findings", "manual_team_name", "ALTER TABLE findings ADD COLUMN manual_team_name TEXT"),
            ("projects", "team_name", "ALTER TABLE projects ADD COLUMN team_name TEXT"),
            ("team_members", "email", "ALTER TABLE team_members ADD COLUMN email TEXT"),
        ];
        for (table, col, sql) in migrations {
            let exists: i64 = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM pragma_table_info('{}') WHERE name='{}'", table, col),
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if exists == 0 {
                conn.execute(sql, []).map_err(|e| e.to_string())?;
            }
        }

        // Seed built-in FP rules
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM fp_rules WHERE is_builtin=1", [], |r| r.get(0))
            .unwrap_or(0);
        if count == 0 {
            let builtin_rules = [
                ("django_session_hash", "Django session PBKDF2 hash", r#"_auth_user_hash"#, "ignore"),
                ("build_artifact", "Build artifacts (dist/, target/, stats.html)", r#"(?:dist/|target/|stats\.html|chunk-|\.bundle\.)"#, "ignore"),
                ("placeholder_token", "Placeholder tokens", r#"YOUR_TOKEN|sk-ant-\.\.\.|test-secret-key|placeholder"#, "ignore"),
                ("example_doc", "API doc examples", r#"localhost.*(?:Bearer|X-Api-Key)"#, "info"),
                ("masked_secret", "Masked values", r#"Secret["\s:]+["']?\*{3,}"#, "ignore"),
                ("jsencrypt_template", "jsencrypt RSA template", r#"BEGIN RSA PRIVATE KEY.*wordwrap|getPrivateBaseKeyB64"#, "ignore"),
                ("chunk_hash", "Build chunk hash", r#"\b[0-9a-f]{8}-[0-9a-f]{4}\b"#, "ignore"),
            ];
            let mut stmt = conn.prepare("INSERT INTO fp_rules (name, description, pattern, severity, is_builtin, is_enabled) VALUES (?1, ?2, ?3, ?4, 1, 1)").map_err(|e| e.to_string())?;
            for (name, desc, pattern, sev) in builtin_rules {
                stmt.execute(params![name, desc, pattern, sev]).ok();
            }
        }

        Ok(())
    }

    // ========== Projects ==========

    pub fn get_projects(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, sys_name, sv_name, git_url, is_enabled, team_name FROM projects ORDER BY id").map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "sys_name": row.get::<_, String>(1)?,
                "sv_name": row.get::<_, String>(2)?,
                "git_url": row.get::<_, String>(3)?,
                "is_enabled": row.get::<_, i64>(4)?,
                "team_name": row.get::<_, Option<String>>(5)?,
            }))
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn add_project(&self, sys_name: &str, sv_name: &str, git_url: &str, team_name: Option<&str>) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("INSERT OR IGNORE INTO projects (sys_name, sv_name, git_url, team_name) VALUES (?1, ?2, ?3, ?4)",
            params![sys_name, sv_name, git_url, team_name]).map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_project_team(&self, id: i64, team_name: Option<&str>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE projects SET team_name=?1 WHERE id=?2", params![team_name, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn import_projects_csv(&self, csv_content: &str) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut imported = 0i64;
        let mut stmt = conn.prepare("INSERT OR IGNORE INTO projects (sys_name, sv_name, git_url) VALUES (?1, ?2, ?3)").map_err(|e| e.to_string())?;
        for line in csv_content.lines().skip(1) {
            let parts: Vec<&str> = line.splitn(3, ',').collect();
            if parts.len() >= 3 {
                let sys_name = parts[0].trim().trim_matches('"').to_string();
                let sv_name = parts[1].trim().trim_matches('"').to_string();
                let git_url = parts[2].trim().trim_matches('"').to_string();
                if !git_url.is_empty() {
                    let affected = stmt.execute(params![sys_name, sv_name, git_url]).map_err(|e| e.to_string())?;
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
        let mut src_stmt = src.prepare("SELECT sys_name, sv_name, git_url FROM repos_unique").map_err(|e| e.to_string())?;
        let mut dst_stmt = conn.prepare("INSERT OR IGNORE INTO projects (sys_name, sv_name, git_url) VALUES (?1, ?2, ?3)").map_err(|e| e.to_string())?;
        let rows = src_stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
        }).map_err(|e| e.to_string())?;
        for row in rows {
            let (sys, sv, url) = row.map_err(|e| e.to_string())?;
            imported += dst_stmt.execute(params![sys, sv, url]).map_err(|e| e.to_string())? as i64;
        }
        Ok(imported)
    }

    pub fn toggle_project(&self, id: i64, enabled: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE projects SET is_enabled=?1 WHERE id=?2", params![enabled, id]).map_err(|e| e.to_string())?;
        Ok(())
    }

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
        conn.execute("UPDATE scan_batches SET status=?1, finished_at=?2 WHERE id=?3", params![status, now, batch_id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_scan_batches(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, batch_name, scan_mode, status, started_at, finished_at, created_at FROM scan_batches ORDER BY id DESC").map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "batch_name": row.get::<_, String>(1)?,
                "scan_mode": row.get::<_, String>(2)?,
                "status": row.get::<_, String>(3)?,
                "started_at": row.get::<_, Option<String>>(4)?,
                "finished_at": row.get::<_, Option<String>>(5)?,
                "created_at": row.get::<_, Option<String>>(6)?,
            }))
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn create_task(&self, batch_id: i64, project_id: i64, git_url: &str, mode: &str) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO scan_tasks (batch_id, project_id, git_url, scan_mode, status) VALUES (?1, ?2, ?3, ?4, 'pending')", params![batch_id, project_id, git_url, mode]).map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_task(&self, task_id: i64, status: &str, raw: i64, valid: i64, error: &str) -> Result<(), String> {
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
        conn.execute("UPDATE scan_tasks SET status='running', started_at=?1 WHERE id=?2", params![now, task_id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_batch_tasks(&self, batch_id: i64) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, git_url, scan_mode, status, raw_count, valid_count, error_msg FROM scan_tasks WHERE batch_id=?1"
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map(params![batch_id], |row| {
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
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    // ========== Findings ==========

    pub fn insert_findings(&self, batch_id: i64, task_id: i64, project_id: i64, findings: &[Value], fp_rules: &[Value]) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut inserted = 0i64;

        let history: std::collections::HashMap<(String, String, i64), (i64, String, i64)> = {
            let mut h = std::collections::HashMap::new();
            let mut hist_stmt = conn.prepare(
                "SELECT rule_id, file_path, start_line, is_false_positive, fp_rule, reviewed \
                 FROM findings WHERE project_id=?1 AND (is_false_positive=1 OR reviewed=1) ORDER BY id DESC"
            ).map_err(|e| e.to_string())?;
            let rows = hist_stmt.query_map(params![project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                ))
            }).map_err(|e| e.to_string())?;
            for r in rows {
                let (rule_id, file_path, start_line, is_fp, fp_rule, reviewed) = r.map_err(|e| e.to_string())?;
                h.entry((rule_id, file_path, start_line)).or_insert((is_fp, fp_rule, reviewed));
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
            if let Some(&(h_is_fp, _, h_reviewed)) = history.get(&(rule_id.to_string(), file_path.to_string(), start_line)) {
                if h_is_fp == 1 {
                    continue;
                }
                if h_reviewed == 1 {
                    reviewed = 1;
                }
            }

            stmt.execute(params![
                task_id, project_id, batch_id,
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
            ]).map_err(|e| e.to_string())?;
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
            "SELECT f.*, p.sv_name as project_name, p.git_url as git_url, \
             COALESCE(p.team_name, (SELECT tm.dept_name FROM team_members tm WHERE tm.user_name=f.author OR tm.nick_name=f.author LIMIT 1)) as team_name, \
             a.assignee_id as assignee_id, tm_assignee.nick_name as assignee_name, COALESCE(tm_assignee.email,'') as assignee_email, \
             COALESCE(a.assigned_at,'') as assigned_at, COALESCE(a.note,'') as assignment_note \
             FROM findings f LEFT JOIN projects p ON f.project_id=p.id \
             LEFT JOIN assignments a ON f.id=a.finding_id \
             LEFT JOIN team_members tm_assignee ON a.assignee_id=tm_assignee.id WHERE 1=1"
        );
        let mut count_sql = String::from(
            "SELECT COUNT(*) FROM findings f WHERE 1=1"
        );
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
        let param_refs_count: Vec<&dyn rusqlite::types::ToSql> = param_values.iter().map(|p| p.as_ref()).collect();
        let total: i64 = conn.query_row(&count_sql, param_refs_count.as_slice(), |r| r.get(0)).unwrap_or(0);

        // Data query
        let offset = (page - 1) * page_size;
        sql.push_str(&format!(
            " ORDER BY CASE WHEN f.severity='high' THEN 0 WHEN f.severity='medium' THEN 1 ELSE 2 END, f.id DESC LIMIT {} OFFSET {}",
            page_size, offset
        ));

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let param_refs: Vec<&dyn rusqlite::types::ToSql> = param_values.iter().map(|p| p.as_ref()).collect();

        let rows = stmt.query_map(param_refs.as_slice(), |row| {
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
            }))
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;

        Ok(json!({ "data": rows, "total": total }))
    }

    /// Get distinct rule_ids for filter dropdown
    pub fn get_rule_options(&self) -> Result<Vec<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT DISTINCT rule_id FROM findings ORDER BY rule_id").map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn batch_mark_fp(&self, ids: Vec<i64>, status: &str, fp_rule: Option<&str>) -> Result<(), String> {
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
        let mut stmt = conn.prepare("UPDATE findings SET is_false_positive=0, reviewed=1 WHERE id=?1").map_err(|e| e.to_string())?;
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
        ).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_finding_team(&self, finding_id: i64, team_name: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let project_id: i64 = conn
            .query_row("SELECT project_id FROM findings WHERE id=?1", params![finding_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if team_name.is_empty() {
            conn.execute("UPDATE projects SET team_name=NULL WHERE id=?1", params![project_id])
                .map_err(|e| e.to_string())?;
        } else {
            conn.execute("UPDATE projects SET team_name=?1 WHERE id=?2", params![team_name, project_id])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    // ========== FP Rules ==========

    pub fn get_fp_rules(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT id, name, description, pattern, severity, is_builtin, is_enabled FROM fp_rules ORDER BY is_builtin DESC, id").map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "name": row.get::<_, String>(1)?,
                "description": row.get::<_, String>(2)?,
                "pattern": row.get::<_, String>(3)?,
                "severity": row.get::<_, String>(4)?,
                "is_builtin": row.get::<_, i64>(5)?,
                "is_enabled": row.get::<_, i64>(6)?,
            }))
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn add_fp_rule(&self, name: &str, description: &str, pattern: &str, severity: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("INSERT OR IGNORE INTO fp_rules (name, description, pattern, severity, is_builtin, is_enabled) VALUES (?1, ?2, ?3, ?4, 0, 1)", params![name, description, pattern, severity]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_fp_rule(&self, id: i64, description: &str, pattern: &str, severity: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE fp_rules SET description=?1, pattern=?2, severity=?3 WHERE id=?4 AND is_builtin=0",
            params![description, pattern, severity, id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_fp_rule(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM fp_rules WHERE id=?1 AND is_builtin=0", params![id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn toggle_fp_rule(&self, id: i64, enabled: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE fp_rules SET is_enabled=?1 WHERE id=?2", params![enabled, id]).map_err(|e| e.to_string())?;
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
        conn.execute("UPDATE findings SET is_false_positive=0, fp_rule=NULL, reviewed=0 WHERE 1=1", []).ok();

        // Load all findings and apply regex rules
        let mut stmt = conn.prepare(
            "SELECT id, file_path, secret, rule_id, COALESCE(commit_msg, '') FROM findings"
        ).map_err(|e| e.to_string())?;

        let mut count = 0i64;
        let mut update_stmt = conn.prepare(
            "UPDATE findings SET is_false_positive=1, fp_rule=?1, reviewed=1 WHERE id=?2"
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        }).map_err(|e| e.to_string())?;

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
        let mut f_stmt = conn.prepare("SELECT id, rule_id FROM findings").map_err(|e| e.to_string())?;
        for row in f_stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?.flatten() {
            findings.push(row);
        }
        let mut u_stmt = conn.prepare("UPDATE findings SET severity=?1 WHERE id=?2").map_err(|e| e.to_string())?;
        for (id, rule_id) in findings {
            let sev = classify_severity(&rule_id);
            u_stmt.execute(params![sev, id]).ok();
        }

        Ok(count)
    }

    // ========== Assignments ==========

    pub fn list_team_members_with_email(&self) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT id, user_name, nick_name, dept_name, COALESCE(email, '') as email \
             FROM team_members ORDER BY dept_name, id"
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "user_name": row.get::<_, String>(1)?,
                "nick_name": row.get::<_, String>(2)?,
                "dept_name": row.get::<_, String>(3)?,
                "email": row.get::<_, String>(4)?,
            }))
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn assign_finding(&self, finding_id: i64, assignee_id: i64, note: Option<&str>, assigned_by: &str) -> Result<(), String> {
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
        ).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn batch_assign_findings(&self, finding_ids: Vec<i64>, assignee_id: i64, note: Option<&str>, assigned_by: &str, mode: &str) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut count = 0usize;
        let note_trimmed = note.unwrap_or("").chars().take(500).collect::<String>();
        for fid in finding_ids {
            // mode: "overwrite" 覆盖; "skip" 跳过已分配; "unassigned" 仅处理未分配
            if mode == "unassigned" {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM assignments WHERE finding_id=?1)",
                    params![fid], |r| r.get(0)
                ).unwrap_or(false);
                if exists { continue; }
            }
            // skip 模式不覆盖已有
            if mode == "skip" {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM assignments WHERE finding_id=?1)",
                    params![fid], |r| r.get(0)
                ).unwrap_or(false);
                if exists { continue; }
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
            ).map_err(|e| e.to_string())?;
            count += 1;
        }
        Ok(count)
    }

    pub fn unassign_finding(&self, finding_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM assignments WHERE finding_id=?1", params![finding_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_assignment_for_finding(&self, finding_id: i64) -> Result<Option<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT a.assignee_id, tm.nick_name, COALESCE(tm.email, '') as email, \
             a.assigned_by, a.assigned_at, COALESCE(a.note, '') as note \
             FROM assignments a LEFT JOIN team_members tm ON a.assignee_id=tm.id \
             WHERE a.finding_id=?1"
        ).map_err(|e| e.to_string())?;
        let mut rows = stmt.query_map(params![finding_id], |row| {
            Ok(json!({
                "assignee_id": row.get::<_, i64>(0)?,
                "assignee_name": row.get::<_, String>(1)?,
                "assignee_email": row.get::<_, String>(2)?,
                "assigned_by": row.get::<_, String>(3)?,
                "assigned_at": row.get::<_, String>(4)?,
                "note": row.get::<_, String>(5)?,
            }))
        }).map_err(|e| e.to_string())?;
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
        let mut stmt = conn.prepare(
            "SELECT tda.id, tda.team_name, tda.assignee_id, \
             tm.nick_name, COALESCE(tm.email, '') as email, tm.dept_name, \
             COALESCE(tda.note, '') as note, tda.updated_at \
             FROM team_default_assignees tda \
             LEFT JOIN team_members tm ON tda.assignee_id=tm.id \
             ORDER BY tda.team_name"
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |row| {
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
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn upsert_team_default(&self, team_name: &str, assignee_id: i64, note: Option<&str>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        // 验证 assignee_id 必须存在于 team_members
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM team_members WHERE id=?1)",
            params![assignee_id], |r| r.get(0)
        ).unwrap_or(false);
        if !exists {
            return Err(format!("assignee_id {} 不在 team_members 表中", assignee_id));
        }
        conn.execute(
            "INSERT INTO team_default_assignees (team_name, assignee_id, note) \
             VALUES (?1, ?2, ?3) \
             ON CONFLICT(team_name) DO UPDATE SET \
             assignee_id=excluded.assignee_id, \
             note=excluded.note, \
             updated_at=CURRENT_TIMESTAMP",
            params![team_name, assignee_id, note.unwrap_or("")],
        ).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_team_default(&self, team_name: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let affected = conn.execute(
            "DELETE FROM team_default_assignees WHERE team_name=?1",
            params![team_name],
        ).map_err(|e| e.to_string())?;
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
            ).map_err(|e| e.to_string())?;
        }

        // 1. 优先按作者匹配 team_members
        let a = conn.execute(
            "INSERT OR IGNORE INTO assignments (finding_id, assignee_id, assigned_by, note) \
             SELECT f.id, tm.id, 'auto', '' \
             FROM findings f \
             JOIN team_members tm ON tm.user_name = f.author OR tm.nick_name = f.author \
             WHERE f.batch_id = ?1 AND f.is_false_positive = 0",
            params![batch_id],
        ).map_err(|e| e.to_string())?;

        // 2. 仍未分配的按团队默认指定人兜底
        let b = conn.execute(
            "INSERT OR IGNORE INTO assignments (finding_id, assignee_id, assigned_by, note) \
             SELECT f.id, tda.assignee_id, 'auto', '' \
             FROM findings f \
             JOIN team_default_assignees tda ON tda.team_name = COALESCE(f.manual_team_name, \
                 (SELECT p.team_name FROM projects p WHERE p.id = f.project_id)) \
             LEFT JOIN assignments a2 ON f.id = a2.finding_id \
             WHERE f.batch_id = ?1 AND f.is_false_positive = 0 AND a2.id IS NULL \
             AND tda.assignee_id IS NOT NULL",
            params![batch_id],
        ).map_err(|e| e.to_string())?;

        Ok((a + b) as i64)
    }

    // ========== Settings ==========

    pub fn get_settings(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare("SELECT key, value FROM settings").map_err(|e| e.to_string())?;
        let mut map = serde_json::Map::new();
        for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?.flatten() {
            map.insert(row.0, Value::String(row.1));
        }
        Ok(Value::Object(map))
    }

    pub fn save_settings(&self, settings: Value) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if let Some(obj) = settings.as_object() {
            let mut stmt = conn.prepare("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)").map_err(|e| e.to_string())?;
            for (k, v) in obj {
                stmt.execute(params![k, v.to_string().trim_matches('"')]).ok();
            }
        }
        Ok(())
    }

    pub fn get_config(&self) -> config::AppConfig {
        let conn = self.conn.lock().map_err(|e| e.to_string()).ok();
        if let Some(c) = conn {
            config::AppConfig::load_from_db(&c)
        } else {
            config::AppConfig::default()
        }
    }

    // ========== Dashboard Stats ==========

    pub fn get_dashboard_stats(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let total_projects: i64 = conn.query_row("SELECT COUNT(*) FROM projects WHERE is_enabled=1", [], |r| r.get(0)).unwrap_or(0);
        let valid_leaks: i64 = conn.query_row("SELECT COUNT(*) FROM findings WHERE is_false_positive=0", [], |r| r.get(0)).unwrap_or(0);
        let high_count: i64 = conn.query_row("SELECT COUNT(*) FROM findings WHERE severity='high' AND is_false_positive=0", [], |r| r.get(0)).unwrap_or(0);
        let fp_count: i64 = conn.query_row("SELECT COUNT(*) FROM findings WHERE is_false_positive=1", [], |r| r.get(0)).unwrap_or(0);
        let total_batches: i64 = conn.query_row("SELECT COUNT(*) FROM scan_batches", [], |r| r.get(0)).unwrap_or(0);

        let projects_with_leaks: i64 = conn.query_row(
            "SELECT COUNT(DISTINCT project_id) FROM findings WHERE is_false_positive=0", [], |r| r.get(0)
        ).unwrap_or(0);
        let clean_projects = total_projects - projects_with_leaks;

        // Rule distribution
        let mut rule_stmt = conn.prepare(
            "SELECT rule_id, COUNT(*) as count FROM findings WHERE is_false_positive=0 GROUP BY rule_id ORDER BY count DESC LIMIT 10"
        ).map_err(|e| e.to_string())?;
        let rule_dist: Vec<Value> = rule_stmt.query_map([], |row| {
            Ok(json!({ "rule_id": row.get::<_, String>(0)?, "count": row.get::<_, i64>(1)? }))
        }).map_err(|e| e.to_string())?.flatten().collect();

        // Severity distribution
        let mut sev_stmt = conn.prepare(
            "SELECT severity, COUNT(*) as count FROM findings WHERE is_false_positive=0 GROUP BY severity"
        ).map_err(|e| e.to_string())?;
        let sev_dist: serde_json::Map<String, Value> = sev_stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        }).map_err(|e| e.to_string())?.flatten().map(|(k, v)| (k, json!(v))).collect();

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
        let rows = stmt.query_map(params![offset], |row| {
            Ok(json!({
                "date": row.get::<_, String>(0)?,
                "leaked": row.get::<_, i64>(1)?,
                "resolved": row.get::<_, i64>(2)?,
                "unresolved": row.get::<_, i64>(3)?,
                "fp": row.get::<_, i64>(4)?,
            }))
        }).map_err(|e| e.to_string())?.flatten().collect();
        Ok(rows)
    }

    // ========== History Comparison ==========

    pub fn get_history_comparison(&self, batch_a: i64, batch_b: i64) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT p.sv_name as project, f.project_id, \
             SUM(CASE WHEN f.batch_id=?1 THEN 1 ELSE 0 END) as count_a, \
             SUM(CASE WHEN f.batch_id=?2 THEN 1 ELSE 0 END) as count_b \
             FROM findings f LEFT JOIN projects p ON f.project_id=p.id \
             WHERE f.batch_id IN (?1, ?2) AND f.is_false_positive=0 \
             GROUP BY f.project_id ORDER BY ABS(count_b - count_a) DESC"
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map(params![batch_a, batch_b], |row| {
            let count_a: i64 = row.get(2)?;
            let count_b: i64 = row.get(3)?;
            Ok(json!({
                "project": row.get::<_, String>(0)?,
                "project_id": row.get::<_, i64>(1)?,
                "count_a": count_a,
                "count_b": count_b,
                "delta": count_b - count_a,
            }))
        }).map_err(|e| e.to_string())?
          .collect::<Result<Vec<_>, _>>()
          .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    /// Drill-down: get specific findings for a project across two batches
    pub fn get_history_drilldown(&self, batch_a: i64, batch_b: i64, project_id: i64) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        // Findings in A but not in B (resolved)
        let mut stmt_a = conn.prepare(
            "SELECT f.id, f.rule_id, f.file_path, f.start_line, f.secret, f.severity, f.commit_sha, f.author \
             FROM findings f \
             WHERE f.batch_id=?1 AND f.project_id=?2 AND f.is_false_positive=0 \
             AND NOT EXISTS (SELECT 1 FROM findings f2 WHERE f2.batch_id=?3 AND f2.project_id=?2 AND f2.is_false_positive=0 AND f2.file_path=f.file_path AND f2.start_line=f.start_line AND f2.rule_id=f.rule_id)"
        ).map_err(|e| e.to_string())?;
        let resolved: Vec<Value> = stmt_a.query_map(params![batch_a, project_id, batch_b], |row| {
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
        }).map_err(|e| e.to_string())?.flatten().collect();

        // Findings in B but not in A (new)
        let mut stmt_b = conn.prepare(
            "SELECT f.id, f.rule_id, f.file_path, f.start_line, f.secret, f.severity, f.commit_sha, f.author \
             FROM findings f \
             WHERE f.batch_id=?1 AND f.project_id=?2 AND f.is_false_positive=0 \
             AND NOT EXISTS (SELECT 1 FROM findings f2 WHERE f2.batch_id=?3 AND f2.project_id=?2 AND f2.is_false_positive=0 AND f2.file_path=f.file_path AND f2.start_line=f.start_line AND f2.rule_id=f.rule_id)"
        ).map_err(|e| e.to_string())?;
        let new_leaks: Vec<Value> = stmt_b.query_map(params![batch_b, project_id, batch_a], |row| {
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
        }).map_err(|e| e.to_string())?.flatten().collect();

        Ok(json!({
            "resolved": resolved,
            "new": new_leaks,
        }))
    }

    pub fn seed_team_members(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM team_members", [], |r| r.get(0))
            .unwrap_or(0);
        if count > 0 { return Ok(()); }

        let members: &[(&str, &str, &str)] = &[
            ("ydwf_renxiaonan","Demo Member","Engineering"),("ydwf-renyanwen","Demo Member","Engineering"),
            ("print01","Demo Member","Engineering"),("houshan","Demo Member","Engineering"),
            ("houyongqi","Demo Member","Engineering"),("lenghongyang","Demo Member","Engineering"),
            ("liuwanzhen","Demo Member","Engineering"),("liuzheng","Demo Member","Engineering"),
            ("ydwf_liuzhiyuan","Demo Member","Engineering"),("liuwenbin","Demo Member","Engineering"),
            ("liuyang","Demo Member","Engineering"),("ydwf_liuhang","Demo Member","Engineering"),
            ("liuchao","Demo Member","Engineering"),("ydwf_liuxiongwei","Demo Member","Engineering"),
            ("liuqingyu","Demo Member","Engineering"),("shiweina","Demo Member","Engineering"),
            ("zkr_yeningning","Demo Member","Engineering"),("zkr-lvhao","Demo Member","Engineering"),
            ("wutianyue","Demo Member","Engineering"),("ydwf_wuwenli","Demo Member","Engineering"),
            ("ydwf_zhoujiaheng","Demo Member","Engineering"),("tangxinxin","Demo Member","Engineering"),
            ("jiangkuinan","Demo Member","Engineering"),("zkr-sunjiaqi","Demo Member","Engineering"),
            ("sunpengfei","Demo Member","Engineering"),("cuijun","Demo Member","Engineering"),
            ("zkr-changjinqiao","Demo Member","Engineering"),("kangjunfeng","Demo Member","Engineering"),
            ("zhangweiping","Demo Member","Engineering"),("zhangjiqing","Demo Member","Engineering"),
            ("zhangzhiqiang","Demo Member","Engineering"),("zhangxiaodi","Demo Member","Engineering"),
            ("zhangqiyao","Demo Member","Engineering"),("zhanghonglei","Demo Member","Engineering"),
            ("zhangruoyi","Demo Member","Engineering"),("ydwf_zhangziang","Demo Member","Engineering"),
            ("xuchao","Demo Member","Engineering"),("gelupu","Demo Member","Engineering"),
            ("zanshuhan","Demo Member","Engineering"),("libinghui","Demo Member","Engineering"),
            ("lizijian","Demo Member","Engineering"),("lixuelin","Demo Member","Engineering"),
            ("lijianfeng","Demo Member","Engineering"),("ydwf_lidongyan","Demo Member","Engineering"),
            ("lijinde","Demo Member","Engineering"),("liyang01","Demo Member","Engineering"),
            ("zkr_duxiongfei","Demo Member","Engineering"),("yangceyu","Demo Member","Engineering"),
            ("chaihua","Demo Member","Engineering"),("liangjie","Demo Member","Engineering"),
            ("duandongjun","Demo Member","Engineering"),("duanhuijun","Demo Member","Engineering"),
            ("zkhc_duanyan","Demo Member","Engineering"),("wangcan","Demo Member","Engineering"),
            ("wenqiangqiang","Demo Member","Engineering"),("wenmingwang","Demo Member","Engineering"),
            ("ydwf_tengtailiu","Demo Member","Engineering"),("tengwenxiao","Demo Member","Engineering"),
            ("ydwf_wangjiawen","Demo Member","Engineering"),("wangyu","Demo Member","Engineering"),
            ("zkr-wangxianzun","Demo Member","Engineering"),("wangxiaolei","Demo Member","Engineering"),
            ("wangjing","Demo Member","Engineering"),("wangze","Demo Member","Engineering"),
            ("wangmeisu","Demo Member","Engineering"),("zkr_wangyuchao","Demo Member","Engineering"),
            ("tianwenqiang","Demo Member","Engineering"),("baihaitang","Demo Member","Engineering"),
            ("shixueyuan","Demo Member","Engineering"),("zhule","Demo Member","Engineering"),
            ("xiaoweiwei","Demo Member","Engineering"),("zkr-xiaowenyuan","Demo Member","Engineering"),
            ("huhesong","Demo Member","Engineering"),("hujunran","Demo Member","Engineering"),
            ("zkhc_aikaili","Demo Member","Engineering"),("aihongwei","Demo Member","Engineering"),
            ("ydwf_rongweizhou","Demo Member","Engineering"),("dongxiaochu","Demo Member","Engineering"),
            ("zkr-dongchao","Demo Member","Engineering"),("dongjingtao","Demo Member","Engineering"),
            ("xuehong","Demo Member","Engineering"),("guanhao","Demo Member","Engineering"),
            ("ydwf_xuhongwei","Demo Member","Engineering"),("xuweijie","Demo Member","Engineering"),
            ("xiejiying","Demo Member","Engineering"),("zkr_jialifu","Demo Member","Engineering"),
            ("zhaoxinyang","Demo Member","Engineering"),("admin","Demo Member","Engineering"),
            ("luping","Demo Member","Engineering"),("xinyizhe","Demo Member","Engineering"),
            ("zhengdejuan","Demo Member","Engineering"),("zkr_haozihao","Demo Member","Engineering"),
            ("fuqiang","Demo Member","Engineering"),("guomeng","Demo Member","Engineering"),
            ("ydwf_guofeifei","Demo Member","Engineering"),("zkr_yanhao","Demo Member","Engineering"),
            ("chenchuanyi","Demo Member","Engineering"),("chenbojia","Demo Member","Engineering"),
            ("zkr_chenxiaoqiang","Demo Member","Engineering"),("chenlei","Demo Member","Engineering"),
            ("suichunxia","Demo Member","Engineering"),("leiqing","Demo Member","Engineering"),
            ("member_n","Member N","Engineering"),("member_o","Member O","Engineering"),
            ("ydwf-maxiaohu","Demo Member","Engineering"),("gaoyifan","Demo Member","Engineering"),
            ("ydwf_gaoweixing","Demo Member","Engineering"),("gaoweihang","Demo Member","Engineering"),
            ("weibingbing","Demo Member","Engineering"),("huangyupeng","Demo Member","Engineering"),
            ("huangzijun","Demo Member","Engineering"),("qisheng","Demo Member","Engineering"),
            ("ydwf_gongguoqing","Demo Member","Engineering"),
            ("tengtailiu","Demo Member","Engineering"),("xzq","xzq","Engineering"),
            ("liyang","Demo Member","Engineering"),("duanhj","duanhj","Engineering"),
            ("肖泽泉","肖泽泉","Engineering"),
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
        let query = "SELECT dept_name FROM team_members WHERE user_name = ?1 OR nick_name = ?1 LIMIT 1";
        conn.query_row(query, params![author], |r| r.get::<_, String>(0)).ok()
    }

    pub fn get_all_teams(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn.prepare(
            "SELECT dept_name, COUNT(*) as cnt FROM team_members GROUP BY dept_name ORDER BY cnt DESC"
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |r| {
            Ok(json!({
                "dept_name": r.get::<_, String>(0)?,
                "count": r.get::<_, i64>(1)?,
            }))
        }).map_err(|e| e.to_string())?;
        let teams: Vec<Value> = rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        Ok(json!(teams))
    }
    pub fn cleanup_no_author(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

        let deleted_findings: i64 = tx.execute(
            "DELETE FROM findings WHERE author IS NULL OR author = ''", []
        ).map_err(|e| e.to_string())? as i64;

        let deleted_tasks: i64 = tx.execute(
            "DELETE FROM scan_tasks WHERE id NOT IN (SELECT DISTINCT task_id FROM findings WHERE task_id IS NOT NULL)", []
        ).map_err(|e| e.to_string())? as i64;

        let deleted_batches: i64 = tx.execute(
            "DELETE FROM scan_batches WHERE id NOT IN (SELECT DISTINCT batch_id FROM findings WHERE batch_id IS NOT NULL)", []
        ).map_err(|e| e.to_string())? as i64;

        tx.commit().map_err(|e| e.to_string())?;
        Ok(json!({ "deleted_findings": deleted_findings, "deleted_tasks": deleted_tasks, "deleted_batches": deleted_batches }))
    }
}

fn classify_severity(rule_id: &str) -> String {
    let high = ["generic-api-key", "private-key", "aws-access-token", "aws-secret-key",
        "github-token", "gitlab-token", "slack-token", "stripe-api-key"];
    let medium = ["generic-secret", "password", "jdbc-url", "jwt", "ssh-key"];

    if high.contains(&rule_id) { return "high".to_string(); }
    if medium.contains(&rule_id) { return "medium".to_string(); }
    "low".to_string()
}
