use rusqlite::Connection;
use serde_json::{json, Value};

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

/// Write the .env file with permissions tightened to 0600 (owner-only) on unix.
/// Sensitive credentials (tokens) live in this file, so we never leave it world-readable.
#[cfg(unix)]
fn write_env_secure(path: &str, contents: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, contents).map_err(|e| e.to_string())?;
    // Always (re)assert 0600 so a previously world-readable file is tightened.
    std::fs::set_permissions(path, PermissionsExt::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(unix))]
fn write_env_secure(path: &str, contents: &str) -> Result<(), String> {
    std::fs::write(path, contents).map_err(|e| e.to_string())
}

/// Match a `KEY=` assignment in an env line, tolerant of surrounding whitespace
/// (`KEY = value`), so reads and writes agree (fixes the asymmetry that produced
/// duplicate rows).
fn line_matches_key(line: &str, key: &str) -> bool {
    let trimmed = line.trim();
    match trimmed.split_once('=') {
        Some((k, _)) => k.trim() == key,
        None => false,
    }
}

pub fn save_env_var(path: &str, key: &str, value: &str) -> Result<(), String> {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let mut found = false;
    let mut new_lines = Vec::new();
    for line in content.lines() {
        if line_matches_key(line, key) {
            new_lines.push(format!("{}={}", key, value));
            found = true;
        } else {
            new_lines.push(line.to_string());
        }
    }
    if !found {
        new_lines.push(format!("{}={}", key, value));
    }
    write_env_secure(path, &new_lines.join("\n"))
}

pub fn delete_env_var(path: &str, key: &str) -> Result<(), String> {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let new_lines: Vec<String> = content
        .lines()
        .filter(|line| !line_matches_key(line, key))
        .map(|s| s.to_string())
        .collect();
    write_env_secure(path, &new_lines.join("\n"))
}

// ==================== Git platform credentials ====================
//
// Each platform keeps its own independent user/token/url triple, stored in the
// .env file with a per-platform key prefix. This removes the old "switching
// platform overwrites the previous credentials" trap.
//
// Known platforms use fixed env keys:
//   GITLAB_USER / GITLAB_TOKEN / GITLAB_URL
//   GITHUB_USER / GITHUB_TOKEN / GITHUB_URL
//   GITEE_USER  / GITEE_TOKEN  / GITEE_URL
//   BITBUCKET_USER / BITBUCKET_TOKEN / BITBUCKET_URL
//
// The "other" platform additionally stores a free-form host to match against
// repository URLs:
//   OTHER_USER / OTHER_TOKEN / OTHER_URL  (URL is required for "other")
//
// Legacy single-slot keys (GIT_USER / GIT_TOKEN / GIT_URL / GIT_PLATFORM) are
// migrated on first read.

/// Upper-cased env-key prefix for a known platform id.
pub fn platform_env_prefix(platform: &str) -> &'static str {
    match platform {
        "gitlab" => "GITLAB",
        "github" => "GITHUB",
        "gitee" => "GITEE",
        "bitbucket" => "BITBUCKET",
        "other" => "OTHER",
        _ => "OTHER",
    }
}

/// All platform ids we recognize (used to enumerate/list configured credentials).
pub const KNOWN_PLATFORMS: &[&str] = &["gitlab", "github", "gitee", "bitbucket", "other"];

/// Default public base URL for a known platform. Empty for "other" (it must be
/// provided by the user).
pub fn platform_default_url(platform: &str) -> &'static str {
    match platform {
        "gitlab" => "https://gitlab.com",
        "github" => "https://github.com",
        "gitee" => "https://gitee.com",
        "bitbucket" => "https://bitbucket.org",
        _ => "",
    }
}

/// A single platform's credentials.
#[derive(Clone, Debug, Default)]
pub struct PlatformCreds {
    pub user: String,
    pub token: String,
    /// Explicit base URL configured by the user; empty means "use default".
    pub url: String,
}

impl PlatformCreds {
    pub fn is_set(&self) -> bool {
        !self.user.is_empty() && !self.token.is_empty()
    }

    /// Effective base URL: configured value, else the platform default, else "".
    pub fn effective_url(&self, platform: &str) -> String {
        if !self.url.is_empty() {
            self.url.clone()
        } else {
            platform_default_url(platform).to_string()
        }
    }
}

/// Read all platform credentials from the env map.
///
/// Performs one-time migration from the legacy single-slot model
/// (GIT_USER/GIT_TOKEN/GIT_URL/GIT_PLATFORM): if any platform-specific keys are
/// absent but the legacy keys are present, the legacy triple is attributed to
/// its platform and the legacy keys are ignored thereafter.
pub fn read_all_credentials(env: &Value) -> serde_json::Map<String, Value> {
    let get = |k: &str| env.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut out = serde_json::Map::new();

    let legacy_platform = get("GIT_PLATFORM");
    let legacy_user = get("GIT_USER");
    let legacy_token = get("GIT_TOKEN");
    let legacy_url = get("GIT_URL");
    let has_legacy = !legacy_user.is_empty() || !legacy_token.is_empty();

    for &plat in KNOWN_PLATFORMS {
        let prefix = platform_env_prefix(plat);
        let mut creds = PlatformCreds {
            user: get(&format!("{}_USER", prefix)),
            token: get(&format!("{}_TOKEN", prefix)),
            url: get(&format!("{}_URL", prefix)),
        };

        // One-time migration: fold legacy single-slot creds into their platform.
        if has_legacy
            && creds.user.is_empty()
            && creds.token.is_empty()
            && (legacy_platform == plat
                || (legacy_platform.is_empty() && plat == "gitlab"))
        {
            creds = PlatformCreds {
                user: legacy_user.clone(),
                token: legacy_token.clone(),
                url: legacy_url.clone(),
            };
        }

        out.insert(
            plat.to_string(),
            json!({
                "user": creds.user,
                "token": creds.token,
                "url": creds.url,
            }),
        );
    }
    out
}

/// Save one platform's credentials. Empty fields are written as empty strings
/// (which clears them) so the UI can clear a slot by saving blanks.
pub fn save_platform_credentials(
    env_path: &str,
    platform: &str,
    creds: &PlatformCreds,
) -> Result<(), String> {
    let prefix = platform_env_prefix(platform);
    save_env_var(env_path, &format!("{}_USER", prefix), &creds.user)?;
    save_env_var(env_path, &format!("{}_TOKEN", prefix), &creds.token)?;
    save_env_var(env_path, &format!("{}_URL", prefix), &creds.url)?;

    // Once any platform-specific credential has been written, the legacy
    // single-slot keys are stale and would only confuse readers. Drop them.
    for legacy in ["GIT_USER", "GIT_TOKEN", "GIT_URL", "GIT_PLATFORM", "GIT_PLATFORM_NAME"] {
        let _ = delete_env_var(env_path, legacy);
    }
    Ok(())
}

/// Clear one platform's credentials entirely.
pub fn clear_platform_credentials(env_path: &str, platform: &str) -> Result<(), String> {
    let prefix = platform_env_prefix(platform);
    let _ = delete_env_var(env_path, &format!("{}_USER", prefix));
    let _ = delete_env_var(env_path, &format!("{}_TOKEN", prefix));
    let _ = delete_env_var(env_path, &format!("{}_URL", prefix));
    Ok(())
}

/// Extract the host part of an HTTP(S) git URL, lowercased without scheme or
/// path. Returns "" for non-http URLs (e.g. ssh/git@).
pub fn url_host(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or("");
    if rest.is_empty() {
        return String::new();
    }
    // Drop user@, port, and path/query/fragment.
    let after_auth = rest.split('@').last().unwrap_or(rest);
    let host = after_auth.split('/').next().unwrap_or(after_auth);
    let host = host.split(':').next().unwrap_or(host);
    host.to_lowercase()
}

/// Given a repository URL and the full set of credentials, pick the matching
/// platform + creds. Used by the scan engine so a multi-platform project list
/// can be scanned in one batch.
///
/// Matching order:
///   1. Exact host match against any configured `_URL`.
///   2. Known public hosts (gitlab.com / github.com / gitee.com / bitbucket.org).
///   3. The "other" platform, if it has creds and a URL whose host matches.
///   4. The "other" platform as a fallback, if it has creds but no URL match.
///   5. Nothing found — caller should report "no credentials for this host".
pub fn resolve_creds_for_repo(
    repo_url: &str,
    all: &serde_json::Map<String, Value>,
) -> Option<(&'static str, PlatformCreds)> {
    let host = url_host(repo_url);
    if host.is_empty() {
        // Non-http URL — can only try "other" if it's configured.
        return creds_for_platform(all, "other").map(|c| ("other", c));
    }

    // 1. Any platform whose configured URL host matches exactly.
    for &plat in KNOWN_PLATFORMS {
        if let Some(c) = creds_for_platform(all, plat) {
            if !c.url.is_empty() && url_host(&c.url) == host {
                return Some((plat, c));
            }
        }
    }

    // 2. Known public hosts.
    let by_host: &[(&str, &str)] = &[
        ("gitlab.com", "gitlab"),
        ("github.com", "github"),
        ("gitee.com", "gitee"),
        ("bitbucket.org", "bitbucket"),
    ];
    if let Some((_, plat)) = by_host.iter().find(|(h, _)| *h == host) {
        if let Some(c) = creds_for_platform(all, plat) {
            return Some((plat, c));
        }
    }

    // 3. "other" platform host match.
    if let Some(c) = creds_for_platform(all, "other") {
        return Some(("other", c));
    }

    None
}

fn creds_for_platform(
    all: &serde_json::Map<String, Value>,
    platform: &str,
) -> Option<PlatformCreds> {
    let entry = all.get(platform)?;
    let user = entry.get("user").and_then(|v| v.as_str()).unwrap_or("");
    let token = entry.get("token").and_then(|v| v.as_str()).unwrap_or("");
    let url = entry.get("url").and_then(|v| v.as_str()).unwrap_or("");
    let creds = PlatformCreds {
        user: user.to_string(),
        token: token.to_string(),
        url: url.to_string(),
    };
    if !creds.is_set() {
        return None;
    }
    Some(creds)
}

/// Env keys that hold git credentials and should NOT be exposed through the
/// generic `.env` editor card (which would duplicate the credentials UI and
/// risk confusion).
pub const GIT_CREDENTIAL_ENV_KEYS: &[&str] = &[
    "GIT_USER",
    "GIT_TOKEN",
    "GIT_URL",
    "GIT_PLATFORM",
    "GIT_PLATFORM_NAME",
    "GITLAB_USER",
    "GITLAB_TOKEN",
    "GITLAB_URL",
    "GITHUB_USER",
    "GITHUB_TOKEN",
    "GITHUB_URL",
    "GITEE_USER",
    "GITEE_TOKEN",
    "GITEE_URL",
    "BITBUCKET_USER",
    "BITBUCKET_TOKEN",
    "BITBUCKET_URL",
    "OTHER_USER",
    "OTHER_TOKEN",
    "OTHER_URL",
];

/// True if an env key is a git-credential key (kept out of the generic editor).
pub fn is_git_credential_key(key: &str) -> bool {
    GIT_CREDENTIAL_ENV_KEYS.contains(&key)
}
