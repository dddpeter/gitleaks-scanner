use rusqlite::Connection;
use serde_json::Value;

/// Resolve the app data directory under the user's home (~/.gitleaks-scanner).
pub fn app_home() -> String {
    dirs::home_dir()
        .map(|h| h.join(".gitleaks-scanner").to_string_lossy().to_string())
        .unwrap_or_else(|| {
            std::env::temp_dir()
                .join("gitleaks-scanner")
                .to_string_lossy()
                .to_string()
        })
}

/// Default settings with fallback values
pub struct AppConfig {
    pub scan_workspace: String,
    pub report_dir: String,
    pub sonar_scanner: String,
    pub gitleaks_path: String,
    pub concurrency: i64,
    pub default_mode: String,
    pub env_path: String,
    pub db_path: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        let home = app_home();
        Self {
            scan_workspace: format!("{}/workspace", home),
            report_dir: format!("{}/reports", home),
            sonar_scanner: "sonar-scanner".to_string(),
            gitleaks_path: "gitleaks".to_string(),
            concurrency: 4,
            default_mode: "full".to_string(),
            env_path: format!("{}/.env", home),
            db_path: format!("{}/scanner_app.db", home),
        }
    }
}

impl AppConfig {
    /// Load config from settings table, falling back to defaults for missing keys.
    pub fn load_from_db(conn: &Connection) -> Self {
        let mut cfg = Self::default();
        let stmt = conn.prepare("SELECT key, value FROM settings").ok();
        if let Some(mut s) = stmt {
            let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
            if let Ok(rows) = rows {
                for row in rows.flatten() {
                    let (k, v) = row;
                    match k.as_str() {
                        "scan_workspace" => cfg.scan_workspace = v,
                        "report_dir" => cfg.report_dir = v,
                        "sonar_scanner" => cfg.sonar_scanner = v,
                        "gitleaks_path" => cfg.gitleaks_path = v,
                        "concurrency" => cfg.concurrency = v.parse().unwrap_or(4),
                        "default_mode" => cfg.default_mode = v,
                        "env_path" => cfg.env_path = v,
                        _ => {}
                    }
                }
            }
        }
        cfg
    }

    /// Reload from DB at runtime (for scan engine)
    pub fn reload(&mut self, conn: &Connection) {
        let fresh = Self::load_from_db(conn);
        *self = fresh;
    }
}

/// Simple .env file reader/writer
pub fn read_env_file(path: &str) -> Result<Value, String> {
    let mut map = serde_json::Map::new();
    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.insert(
                key.trim().to_string(),
                Value::String(value.trim().to_string()),
            );
        }
    }
    Ok(Value::Object(map))
}

pub fn save_env_var(path: &str, key: &str, value: &str) -> Result<(), String> {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let mut found = false;
    let mut new_lines = Vec::new();
    for line in content.lines() {
        if line.trim().starts_with(&format!("{}=", key)) {
            new_lines.push(format!("{}={}", key, value));
            found = true;
        } else {
            new_lines.push(line.to_string());
        }
    }
    if !found {
        new_lines.push(format!("{}={}", key, value));
    }
    std::fs::write(path, new_lines.join("\n")).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_env_var(path: &str, key: &str) -> Result<(), String> {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let new_lines: Vec<String> = content
        .lines()
        .filter(|line| !line.trim().starts_with(&format!("{}=", key)))
        .map(|s| s.to_string())
        .collect();
    std::fs::write(path, new_lines.join("\n")).map_err(|e| e.to_string())?;
    Ok(())
}
