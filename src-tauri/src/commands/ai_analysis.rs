use crate::db::Database;
use crate::AppState;
use serde_json::{json, Value};
use std::time::Duration;

struct AiConfig {
    client: reqwest::Client,
    base_url: String,
    model: String,
    api_key: String,
}

#[derive(serde::Deserialize)]
pub struct Analysis {
    pub finding_id: i64,
    pub is_fp: bool,
    #[serde(default)]
    pub fp_reason: String,
    #[serde(default)]
    pub assignee_id: i64,
    #[serde(default)]
    pub confidence: String,
}

#[derive(serde::Deserialize)]
struct AnalysisResult {
    analyses: Vec<Analysis>,
}

fn load_ai_config(db: &Database) -> Result<AiConfig, String> {
    let settings = db.get_settings()?;
    let base_url = settings
        .get("ai_api_base_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("AI API 端点未配置，请在设置中填写 ai_api_base_url")?
        .to_string();
    let model = settings
        .get("ai_model")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("AI 模型未配置，请在设置中填写 ai_model")?
        .to_string();
    let api_key = settings
        .get("ai_api_key")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("AI API Key 未配置，请在设置中填写 ai_api_key")?
        .to_string();
    let no_proxy = settings
        .get("ai_no_proxy")
        .and_then(|v| v.as_str().map(|s| s != "false" && s != "0"))
        .unwrap_or(true);
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180));
    if no_proxy {
        builder = builder.no_proxy();
    }
    let client = builder
        .build()
        .map_err(|e| format!("构建 HTTP 客户端失败: {}", e))?;
    log::info!(
        "AI 配置加载: base_url={}, model={}, no_proxy={}",
        base_url,
        model,
        no_proxy
    );
    Ok(AiConfig {
        client,
        base_url,
        model,
        api_key,
    })
}

fn fmt_reqwest_err(e: &reqwest::Error) -> String {
    let mut parts = vec![e.to_string()];
    let mut cur = std::error::Error::source(e);
    while let Some(c) = cur {
        parts.push(c.to_string());
        cur = c.source();
    }
    parts.join(" → ")
}

fn extract_json_str(content: &str) -> &str {
    let s = match content.find('\u{1F917}') {
        Some(i) => content[i + 8..].trim_start(),
        None => content,
    };
    let s = s
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    if let (Some(a), Some(b)) = (s.find('{'), s.rfind('}')) {
        if b > a {
            return &s[a..=b];
        }
    }
    if let (Some(a), Some(b)) = (s.find('['), s.rfind(']')) {
        if b > a {
            return &s[a..=b];
        }
    }
    s
}

async fn llm_analyze_chunk(
    cfg: &AiConfig,
    members_json: &str,
    chunk: &[Value],
) -> Result<Vec<Analysis>, String> {
    let findings_json = serde_json::to_string_pretty(chunk).map_err(|e| e.to_string())?;
    let prompt = format!(
        r#"
你是一个代码安全专家，负责分析 gitleaks 扫描结果。
## 团队成员（id 对应关系）
{}
## Findings（JSON 数组）
{}
## 任务
对每条 finding：
1. 判断是否为误报（is_fp: true/false）+ 给出理由
2. 推荐分配人（assignee_id：从成员列表中选最合适的，confidence: high/medium/low）
## 误报判断标准
- 示例/测试占位符 secret → 误报
- 构建产物（dist/, target/, node_modules/）中的假数据 → 误报
- 真实生产凭据（AWS key、JWT） → 真泄露
- commit_msg 含 test/dummy/example/placeholder → 倾向误报
## 输出格式（严格 JSON）
{{"analyses": [{{"finding_id": 123,"is_fp": false,"fp_reason": "真实 AWS 凭据","assignee_id": 45,"confidence": "high"}}]}}
只分析 JSON 数组里存在的 finding_id，不要编造。
"#,
        members_json, findings_json
    );
    let url = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    log::info!(
        "AI 分析请求: POST {}, findings={}, model={}",
        url,
        chunk.len(),
        cfg.model
    );
    let request_body = json!({
        "model": cfg.model,
        "messages": [{"role": "user", "content": prompt}],
        "temperature": 0.1,
        "max_tokens": 8192
    });
    let resp = cfg
        .client
        .post(&url)
        .header("Authorization", format!("Bearer {}", cfg.api_key))
        .header("Content-Type", "application/json")
        .json(&request_body)
        .send()
        .await
        .map_err(|e| {
            let msg = fmt_reqwest_err(&e);
            log::warn!(
                "AI 分析请求失败: is_connect={}, is_timeout={}, is_request={}, 详情={}",
                e.is_connect(),
                e.is_timeout(),
                e.is_request(),
                msg
            );
            format!("HTTP 请求失败: {}", msg)
        })?;
    log::info!("收到响应: status={} {}", resp.status(), url);
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        log::warn!(
            "API 返回非 2xx: {} body={}",
            status,
            &text[..text.len().min(500)]
        );
        return Err(format!("API 返回错误 {}: {}", status, text));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("响应解析失败: {}", e))?;
    let content = body["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("LLM 返回内容为空")?;
    log::debug!(
        "LLM 原始返回内容（前 500 字）: {}",
        &content[..content.len().min(500)]
    );
    let json_str = extract_json_str(content);
    log::debug!(
        "提取出的 JSON 区段: {}",
        &json_str[..json_str.len().min(500)]
    );
    let analyses: Vec<Analysis> = serde_json::from_str::<AnalysisResult>(json_str)
        .map(|r| r.analyses)
        .or_else(|_| serde_json::from_str::<Vec<Analysis>>(json_str))
        .map_err(|e| {
            log::warn!(
                "AI 结果 JSON 解析失败: {}，原始内容: {}",
                e,
                &content[..content.len().min(300)]
            );
            format!(
                "JSON 解析失败: {}，原始内容: {}",
                e,
                &content[..content.len().min(300)]
            )
        })?;
    log::info!("AI 解析成功: 本批返回 {} 条分析结果", analyses.len());
    Ok(analyses)
}

pub async fn run_llm_analysis(db: &Database, findings: Vec<Value>) -> Result<Value, String> {
    if findings.is_empty() {
        return Ok(json!({"analyzed": 0, "fp_count": 0, "assigned_count": 0, "missing": 0}));
    }
    let cfg = load_ai_config(db)?;
    let members = db.list_members_for_agent()?;
    let valid_member_ids: std::collections::HashSet<i64> =
        members.iter().filter_map(|m| m["id"].as_i64()).collect();
    let members_json = serde_json::to_string_pretty(&members).map_err(|e| e.to_string())?;

    const CHUNK_SIZE: usize = 20;
    let total_requested = findings.len();
    let total_chunks = total_requested.div_ceil(CHUNK_SIZE);
    let mut items: Vec<(i64, bool, String, i64, String)> = Vec::new();
    let mut analyzed_ids: std::collections::HashSet<i64> = std::collections::HashSet::new();
    let mut skipped_assignee = 0i64;

    for (idx, chunk) in findings.chunks(CHUNK_SIZE).enumerate() {
        log::info!(
            "AI 分析分块 {}/{}: 本块 {} 条",
            idx + 1,
            total_chunks,
            chunk.len()
        );
        match llm_analyze_chunk(&cfg, &members_json, chunk).await {
            Err(e) => {
                log::warn!(
                    "分块 {}/{} 失败，跳过 {} 条（将计入缺失）: {}",
                    idx + 1,
                    total_chunks,
                    chunk.len(),
                    e
                );
                continue;
            }
            Ok(analyses) => {
                for a in analyses {
                    analyzed_ids.insert(a.finding_id);
                    let valid_assignee =
                        if a.assignee_id > 0 && valid_member_ids.contains(&a.assignee_id) {
                            a.assignee_id
                        } else {
                            if a.assignee_id > 0 {
                                log::warn!(
                                "finding_id={} assignee_id={} 不在 team_members，已忽略该分配推荐",
                                a.finding_id,
                                a.assignee_id
                            );
                                skipped_assignee += 1;
                            }
                            0
                        };
                    log::debug!(
                        "入队 finding_id={} is_fp={} assignee_id={} confidence='{}'",
                        a.finding_id,
                        a.is_fp,
                        valid_assignee,
                        a.confidence
                    );
                    items.push((
                        a.finding_id,
                        a.is_fp,
                        a.fp_reason,
                        valid_assignee,
                        a.confidence,
                    ));
                }
            }
        }
    }

    let missing = total_requested as i64 - analyzed_ids.len() as i64;
    if missing > 0 {
        log::warn!(
            "AI 分析对账: 请求 {} 条，实际分析 {} 条，缺失 {} 条",
            total_requested,
            analyzed_ids.len(),
            missing
        );
    }
    let fp_count = items.iter().filter(|(_, is_fp, _, _, _)| *is_fp).count() as i64;
    let assigned_count = items.iter().filter(|(_, _, _, aid, _)| *aid > 0).count() as i64;

    db.apply_ai_analyses(&items)
        .map_err(|e| format!("批量写库失败: {}", e))?;
    log::info!(
        "AI 分析完成: 请求={} 已分析={} 缺失={} fp={} assigned={} 跳过无效assignee={}",
        total_requested,
        analyzed_ids.len(),
        missing,
        fp_count,
        assigned_count,
        skipped_assignee
    );

    Ok(json!({
        "analyzed": analyzed_ids.len() as i64,
        "fp_count": fp_count,
        "assigned_count": assigned_count,
        "missing": missing,
    }))
}

#[tauri::command]
pub async fn analyze_findings_batch(
    state: tauri::State<'_, AppState>,
    batch_id: i64,
    unanalyzed_only: Option<bool>,
) -> Result<Value, String> {
    let unanalyzed = unanalyzed_only.unwrap_or(false);
    let findings = state.db.list_findings_for_analysis(batch_id, unanalyzed)?;
    run_llm_analysis(&state.db, findings).await
}

#[tauri::command]
pub async fn analyze_single_finding(
    state: tauri::State<'_, AppState>,
    finding_id: i64,
) -> Result<Value, String> {
    let findings = state.db.list_single_finding_for_analysis(finding_id)?;
    if findings.is_empty() {
        return Err(format!("finding {} 不存在", finding_id));
    }
    run_llm_analysis(&state.db, findings).await
}

#[tauri::command]
pub async fn test_ai_connection(state: tauri::State<'_, AppState>) -> Result<Value, String> {
    let cfg = load_ai_config(&state.db)?;
    let url = format!("{}/models", cfg.base_url.trim_end_matches('/'));
    log::info!("测试 AI 连接: GET {}", url);
    log::debug!("请求准备就绪，正在发送（connect_timeout=10s, timeout=180s, no_proxy 已在 client 构建时应用）");
    let resp = cfg
        .client
        .get(&url)
        .header("Authorization", format!("Bearer {}", cfg.api_key))
        .send()
        .await
        .map_err(|e| {
            let msg = fmt_reqwest_err(&e);
            log::warn!(
                "测试 AI 连接失败: is_connect={}, is_timeout={}, is_request={}, 详情={}",
                e.is_connect(),
                e.is_timeout(),
                e.is_request(),
                msg
            );
            format!("连接失败: {}", msg)
        })?;
    log::info!("收到响应: status={} {}", resp.status(), url);
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        log::warn!(
            "API 返回非 2xx: {} body={}",
            status,
            &text[..text.len().min(500)]
        );
        return Err(format!("API 返回错误 {}: {}", status, text));
    }
    let body: Value = resp.json().await.map_err(|e| {
        log::warn!("响应 JSON 解析失败: {}", e);
        format!("响应解析失败: {}", e)
    })?;
    let models: Vec<String> = body["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["id"].as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "ok": true, "count": models.len(), "models": models }))
}
