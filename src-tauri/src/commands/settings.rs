use crate::{config, AppState};
use reqwest::Client;
use serde_json::{json, Value};

#[tauri::command]
pub async fn get_dashboard_stats(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_dashboard_stats()
}

#[tauri::command]
pub async fn get_leak_trend(
    state: tauri::State<'_, AppState>,
    range: String,
) -> Result<Vec<Value>, String> {
    state.db.get_leak_trend(&range)
}

#[tauri::command]
pub async fn check_environment(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let git_ok = tokio::process::Command::new("git")
        .arg("--version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    let gitleaks_ok = tokio::process::Command::new("gitleaks")
        .arg("version")
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    let cfg = state.db.get_config();
    let token_set = config::read_env_file(&cfg.env_path)
        .ok()
        .map(|v| {
            // Any platform with both user and token counts as configured.
            let all = config::read_all_credentials(&v);
            all.values().any(|c| {
                let user = c.get("user").and_then(|x| x.as_str()).unwrap_or("");
                let token = c.get("token").and_then(|x| x.as_str()).unwrap_or("");
                !user.is_empty() && !token.is_empty()
            })
        })
        .unwrap_or(false);
    Ok(
        json!({ "git": git_ok, "gitleaks": gitleaks_ok, "token_set": token_set, "config_dir": config::app_home() }),
    )
}

#[tauri::command]
pub async fn get_history_comparison(
    state: tauri::State<'_, AppState>,
    batch_id_a: i64,
    batch_id_b: i64,
) -> Result<Value, String> {
    state
        .db
        .get_history_comparison(batch_id_a, batch_id_b)
        .map(|v| json!(v))
}

#[tauri::command]
pub async fn get_history_drilldown(
    state: tauri::State<'_, AppState>,
    batch_id_a: i64,
    batch_id_b: i64,
    project_id: i64,
) -> Result<Value, String> {
    state
        .db
        .get_history_drilldown(batch_id_a, batch_id_b, project_id)
}

#[tauri::command]
pub async fn get_settings(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_settings()
}

#[tauri::command]
pub async fn save_settings(
    state: tauri::State<'_, AppState>,
    settings: Value,
) -> Result<(), String> {
    state.db.save_settings(settings)
}

#[tauri::command]
pub async fn load_env_file(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let cfg = state.db.get_config();
    config::read_env_file(&cfg.env_path)
}

#[tauri::command]
pub async fn save_env_var(
    state: tauri::State<'_, AppState>,
    key: String,
    value: String,
) -> Result<(), String> {
    // Git-credential keys are owned by the credentials card; route writes there
    // so the generic .env editor can't desynchronize the per-platform model.
    if config::is_git_credential_key(&key) {
        return Err(format!(
            "凭据键 {} 请通过「代码平台凭据配置」维护",
            key
        ));
    }
    let cfg = state.db.get_config();
    config::save_env_var(&cfg.env_path, &key, &value)
}

#[tauri::command]
pub async fn delete_env_var(state: tauri::State<'_, AppState>, key: String) -> Result<(), String> {
    let cfg = state.db.get_config();
    config::delete_env_var(&cfg.env_path, &key)
}

#[tauri::command]
pub async fn get_all_teams(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.get_all_teams()
}

#[tauri::command]
pub async fn get_team_by_author(
    state: tauri::State<'_, AppState>,
    author: String,
) -> Result<Value, String> {
    let team = state.db.get_team_by_author(&author);
    Ok(json!({ "team": team }))
}

#[tauri::command]
pub async fn cleanup_no_author(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.cleanup_no_author()
}

/// Load curated demo data into an empty database so users can explore the app
/// without running a real gitleaks scan. No-op (returns an error) if findings
/// already exist — never clobbers real data.
#[tauri::command]
pub async fn load_demo_data(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    state.db.seed_demo_data()
}

/// Return credentials for ALL platforms, keyed by platform id. Each value is
/// `{ user, token, url }`. This is the shape the settings UI binds to.
#[tauri::command]
pub async fn get_git_credentials(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let cfg = state.db.get_config();
    let env_data =
        config::read_env_file(&cfg.env_path).unwrap_or(Value::Object(serde_json::Map::new()));
    let all = config::read_all_credentials(&env_data);
    Ok(Value::Object(all))
}

/// Persist one platform's credentials. The `platform` field selects the slot;
/// `user`/`token`/`url` are written for that platform only (other platforms are
/// untouched). Saving clears the legacy single-slot keys so reads stay coherent.
#[tauri::command]
pub async fn save_git_credentials(
    state: tauri::State<'_, AppState>,
    credentials: Value,
) -> Result<(), String> {
    let platform = credentials
        .get("platform")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing 'platform' field".to_string())?
        .to_string();
    if !config::KNOWN_PLATFORMS.contains(&platform.as_str()) {
        return Err(format!("unknown platform: {}", platform));
    }
    let creds = config::PlatformCreds {
        user: credentials
            .get("user")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        token: credentials
            .get("token")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        url: credentials
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    };
    let cfg = state.db.get_config();
    config::save_platform_credentials(&cfg.env_path, &platform, &creds)
}

/// Clear one platform's credentials entirely.
#[tauri::command]
pub async fn clear_git_credentials(
    state: tauri::State<'_, AppState>,
    platform: String,
) -> Result<(), String> {
    if !config::KNOWN_PLATFORMS.contains(&platform.as_str()) {
        return Err(format!("unknown platform: {}", platform));
    }
    let cfg = state.db.get_config();
    config::clear_platform_credentials(&cfg.env_path, &platform)
}

/// Derive the API user-info endpoint for a platform from its configured or
/// default base URL.
///
/// Each platform's API lives at a host-specific path. For the public clouds we
/// know the exact endpoints; for self-hosted/enterprise installs we derive from
/// the configured base URL following each platform's documented API routing.
///
/// Notably GitHub's public REST API is on `api.github.com` — NOT `github.com`
/// (which serves the website and returns 406 for API calls). GitHub Enterprise
/// Server instead mounts its API under `<host>/api/v3`.
fn platform_user_endpoint(platform: &str, base_url: &str) -> Result<String, String> {
    let trimmed = base_url.trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(format!(
            "{} 未配置平台地址，无法测试连接（请在“{}地址”中填写）",
            platform, platform
        ));
    }
    let url = reqwest::Url::parse(trimmed)
        .map_err(|_| format!("平台地址格式无效：{}", trimmed))?;
    let host = url.host_str().unwrap_or("");
    let scheme = url.scheme();
    let port = match url.port() {
        Some(p) => format!(":{}", p),
        None => String::new(),
    };

    Ok(match platform {
        // GitHub public cloud uses a dedicated API host; GitHub Enterprise
        // Server (<your-host>) exposes /api/v3/user.
        "github" => {
            if host == "github.com" {
                "https://api.github.com/user".to_string()
            } else {
                format!("{}://{}{}/api/v3/user", scheme, host, port)
            }
        }
        // GitLab (cloud & self-hosted) share the same /api/v4 path on the web host.
        "gitlab" => format!("{}://{}{}/api/v4/user", scheme, host, port),
        // Gitee (cloud & self-hosted) share /api/v5.
        "gitee" => format!("{}://{}{}/api/v5/user", scheme, host, port),
        // Bitbucket cloud: api.bitbucket.org/2.0; Bitbucket Server: <host>/rest/api/1.0.
        "bitbucket" => {
            if host == "bitbucket.org" {
                "https://api.bitbucket.org/2.0/user".to_string()
            } else {
                format!("{}://{}{}/rest/api/1.0/users/me", scheme, host, port)
            }
        }
        // Generic self-hosted server: probe the base URL with basic auth.
        // A 2xx/4xx response (vs. a connection error) still tells the user
        // whether the host is reachable and creds are being considered.
        _ => format!("{}://{}{}", scheme, host, port),
    })
}

/// Test connectivity for the credentials currently in the form. The credentials
/// are passed in directly (NOT read back from disk) so a failed test never
/// overwrites previously-saved good credentials. They are also not persisted by
/// this command — the user must click 保存凭据 separately.
#[tauri::command]
pub async fn test_git_connection(
    state: tauri::State<'_, AppState>,
    credentials: Value,
) -> Result<Value, String> {
    let platform = credentials
        .get("platform")
        .and_then(|v| v.as_str())
        .ok_or("missing 'platform'")?
        .to_string();
    let user = credentials
        .get("user")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let token = credentials
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let configured_url = credentials
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if user.is_empty() || token.is_empty() {
        return Err("请先填写用户名和 Token".to_string());
    }

    // Honor the same proxy toggle as the AI tester. Reads from settings so the
    // user can control it from the UI without per-call plumbing.
    let no_proxy = state
        .db
        .get_settings()
        .ok()
        .and_then(|s| {
            s.get("git_no_proxy")
                .and_then(|v| v.as_str())
                .map(|v| v != "false" && v != "0")
        })
        .unwrap_or(true);

    let creds = config::PlatformCreds {
        user,
        token,
        url: configured_url,
    };
    let base_url = creds.effective_url(&platform);
    let endpoint = platform_user_endpoint(&platform, &base_url)?;

    let mut builder = Client::builder();
    if no_proxy {
        builder = builder.no_proxy();
    }
    // A User-Agent is mandatory for GitHub (else 403) and helps with corporate
    // reverse proxies that filter default reqwest UA on the other platforms.
    builder = builder.user_agent("gitleaks-scanner");
    let client = builder.build().map_err(|e| e.to_string())?;

    // For known platforms we know the auth scheme; "other" falls back to basic auth.
    // GitHub requires a User-Agent header (otherwise it rejects with 403), and
    // works for both classic (ghp_) and fine-grained (github_pat_) tokens with
    // Bearer auth.
    let req = match platform.as_str() {
        "github" => client
            .get(&endpoint)
            .header("Authorization", format!("Bearer {}", creds.token))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28"),
        "gitlab" => client
            .get(&endpoint)
            .header("PRIVATE-TOKEN", &creds.token),
        "gitee" => client
            .get(&endpoint)
            .header("Authorization", format!("token {}", creds.token)),
        // Bitbucket Cloud & Server use HTTP Basic Auth (username + app password).
        _ => client
            .get(&endpoint)
            .basic_auth(&creds.user, Some(&creds.token)),
    };

    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if status.is_success() {
        // Best-effort: pull a username out of the response for a friendlier msg.
        // Fields differ by platform: GitHub/Gitee use "login", GitLab "username",
        // Bitbucket "username"/"display_name"/"nickname".
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        let uname = body
            .get("login")
            .or_else(|| body.get("username"))
            .or_else(|| body.get("display_name"))
            .or_else(|| body.get("nickname"))
            .or_else(|| body.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        Ok(json!({ "ok": true, "message": format!("{} 连接成功，用户：{}", platform, uname) }))
    } else {
        // Give an actionable hint based on the status code:
        //   401 → token/user wrong; 403 → authenticated but lacks permission;
        //   404 → endpoint/host wrong (e.g. wrong platform for this server);
        //   else → surface the code.
        let hint = match status.as_u16() {
            401 => "用户名或 Token 无效".to_string(),
            403 => "认证有效但权限不足（检查 Token 权限范围）".to_string(),
            404 => format!("端点不存在，请确认平台地址与所选平台匹配（请求：{}）", endpoint),
            code => format!("HTTP {}", code),
        };
        Err(format!("{} 认证失败：{}", platform, hint))
    }
}
