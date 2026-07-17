use rusqlite::params;
use serde_json::Value;

use crate::config;

use super::Database;

impl Database {
    // ========== Settings ==========

    pub fn get_settings(&self) -> Result<Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM settings")
            .map_err(|e| e.to_string())?;
        let mut map = serde_json::Map::new();
        for row in stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?
            .flatten()
        {
            map.insert(row.0, Value::String(row.1));
        }
        Ok(Value::Object(map))
    }

    pub fn save_settings(&self, settings: Value) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if let Some(obj) = settings.as_object() {
            let mut stmt = conn
                .prepare("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)")
                .map_err(|e| e.to_string())?;
            for (k, v) in obj {
                stmt.execute(params![k, v.to_string().trim_matches('"')])
                    .ok();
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
}
