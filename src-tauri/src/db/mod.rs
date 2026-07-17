use rusqlite::{params, Connection};
use std::sync::Mutex;

pub mod analysis;
pub mod assignment;
pub mod batch;
pub mod demo;
pub mod findings;
pub mod fp_rules;
pub mod project;
pub mod settings;
pub mod stats;
pub mod team;

/// 将泄露内容脱敏：只显示前4后4字符，中间***
pub(crate) fn mask_secret(secret: String) -> String {
    if secret.len() <= 8 {
        return "***".to_string();
    }
    format!("{}...{}", &secret[..4], &secret[secret.len() - 4..])
}

pub struct Database {
    pub conn: Mutex<Connection>,
}

impl Database {
    pub fn new(db_path: &str) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(|e| e.to_string())?;
        let db = Self {
            conn: Mutex::new(conn),
        };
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
            CREATE INDEX IF NOT EXISTS idx_team_default_team ON team_default_assignees(team_name);",
        )
        .map_err(|e| e.to_string())?;

        // Migrations: add columns introduced after initial schema.
        let migrations: Vec<(&str, &str, &str)> = vec![
            (
                "findings",
                "manual_team_name",
                "ALTER TABLE findings ADD COLUMN manual_team_name TEXT",
            ),
            (
                "projects",
                "team_name",
                "ALTER TABLE projects ADD COLUMN team_name TEXT",
            ),
            (
                "team_members",
                "email",
                "ALTER TABLE team_members ADD COLUMN email TEXT",
            ),
            (
                "findings",
                "ai_confidence",
                "ALTER TABLE findings ADD COLUMN ai_confidence TEXT",
            ),
            (
                "findings",
                "assignee_predicted",
                "ALTER TABLE findings ADD COLUMN assignee_predicted INTEGER",
            ),
            (
                "findings",
                "fp_predicted",
                "ALTER TABLE findings ADD COLUMN fp_predicted INTEGER DEFAULT 0",
            ),
            (
                "findings",
                "fp_reason",
                "ALTER TABLE findings ADD COLUMN fp_reason TEXT",
            ),
        ];
        for (table, col, sql) in migrations {
            let exists: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM pragma_table_info('{}') WHERE name='{}'",
                        table, col
                    ),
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
            .query_row(
                "SELECT COUNT(*) FROM fp_rules WHERE is_builtin=1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if count == 0 {
            let builtin_rules = [
                (
                    "django_session_hash",
                    "Django session PBKDF2 hash",
                    r#"_auth_user_hash"#,
                    "ignore",
                ),
                (
                    "build_artifact",
                    "Build artifacts (dist/, target/, stats.html)",
                    r#"(?:dist/|target/|stats\.html|chunk-|\.bundle\.)"#,
                    "ignore",
                ),
                (
                    "placeholder_token",
                    "Placeholder tokens",
                    r#"YOUR_TOKEN|sk-ant-\.\.\.|test-secret-key|placeholder"#,
                    "ignore",
                ),
                (
                    "example_doc",
                    "API doc examples",
                    r#"localhost.*(?:Bearer|X-Api-Key)"#,
                    "info",
                ),
                (
                    "masked_secret",
                    "Masked values",
                    r#"Secret["\s:]+["']?\*{3,}"#,
                    "ignore",
                ),
                (
                    "jsencrypt_template",
                    "jsencrypt RSA template",
                    r#"BEGIN RSA PRIVATE KEY.*wordwrap|getPrivateBaseKeyB64"#,
                    "ignore",
                ),
                (
                    "chunk_hash",
                    "Build chunk hash",
                    r#"\b[0-9a-f]{8}-[0-9a-f]{4}\b"#,
                    "ignore",
                ),
            ];
            let mut stmt = conn.prepare("INSERT INTO fp_rules (name, description, pattern, severity, is_builtin, is_enabled) VALUES (?1, ?2, ?3, ?4, 1, 1)").map_err(|e| e.to_string())?;
            for (name, desc, pattern, sev) in builtin_rules {
                stmt.execute(params![name, desc, pattern, sev]).ok();
            }
        }

        Ok(())
    }
}

pub(crate) fn classify_severity(rule_id: &str) -> String {
    let high = [
        "generic-api-key",
        "private-key",
        "aws-access-token",
        "aws-secret-key",
        "github-token",
        "gitlab-token",
        "slack-token",
        "stripe-api-key",
    ];
    let medium = ["generic-secret", "password", "jdbc-url", "jwt", "ssh-key"];

    if high.contains(&rule_id) {
        return "high".to_string();
    }
    if medium.contains(&rule_id) {
        return "medium".to_string();
    }
    "low".to_string()
}

#[cfg(test)]
mod tests {
    use super::mask_secret;

    #[test]
    fn mask_secret_short_value_fully_hidden() {
        // Values up to 8 chars are fully masked — never reveal partial secret.
        assert_eq!(mask_secret("abc".to_string()), "***");
        assert_eq!(mask_secret("12345678".to_string()), "***");
        assert_eq!(mask_secret("".to_string()), "***");
    }

    #[test]
    fn mask_secret_long_value_shows_head_and_tail() {
        // Shows first 4 and last 4, middle replaced with ellipsis.
        assert_eq!(
            mask_secret("AKIAIOSFODNN7EXAMPLE".to_string()),
            "AKIA...MPLE"
        );
    }

    #[test]
    fn mask_secret_boundary_nine_chars() {
        // Exactly 9 chars: first 4 + last 4, one char elided in the middle.
        assert_eq!(mask_secret("123456789".to_string()), "1234...6789");
    }
}
