//! R2e AI节点适配器 · 外部 HTTPS 模型直连（OpenAI-Compatible / Anthropic）与 DeepSeek 联网搜索。

use serde_json::{Value, json};

/// 可选外部模型直连配置（默认支持 DeepSeek / OpenAI-Compatible 中转站 / Anthropic / 本地 Ollama；未配置时零付费离线）。
#[derive(Debug, Clone)]
pub struct ExternalLlmConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub protocol: String,
    pub temperature: f32,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct LlmChatMessage {
    pub role: String,
    pub content: String,
}

impl ExternalLlmConfig {
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        protocol: impl Into<String>,
        temperature: f32,
        timeout_secs: u64,
    ) -> Option<Self> {
        let base_url = base_url.into().trim().trim_end_matches('/').to_owned();
        let api_key = api_key.into().trim().to_owned();
        let model = model.into().trim().to_owned();
        let protocol = {
            let p = protocol.into().trim().to_lowercase();
            if p == "anthropic" {
                "anthropic".to_owned()
            } else {
                "openai_chat".to_owned()
            }
        };
        let is_local = base_url.starts_with("http://127.0.0.1")
            || base_url.starts_with("http://localhost");
        if base_url.is_empty() || model.is_empty() || (api_key.is_empty() && !is_local) {
            return None;
        }
        Some(Self {
            base_url,
            api_key,
            model,
            protocol,
            temperature: temperature.clamp(0.0, 1.5),
            timeout_secs: timeout_secs.clamp(5, 120),
        })
    }

    pub fn from_env() -> Option<Self> {
        let base_url = std::env::var("CF_LLM_BASE_URL").ok()?;
        let api_key = std::env::var("CF_LLM_API_KEY").unwrap_or_default();
        let model = std::env::var("CF_LLM_MODEL").ok()?;
        let protocol = std::env::var("CF_LLM_PROTOCOL").unwrap_or_else(|_| "openai_chat".into());
        Self::new(base_url, api_key, model, protocol, 0.35, 45)
    }
}

/// DeepSeek 专用联网搜索配置（硬限定只允许调用 DeepSeek web_search_20250305 搜索 API，严禁挪作他用）。
#[derive(Debug, Clone)]
pub struct DeepSeekSearchConfig {
    pub api_key: String,
    pub endpoint: String,
    pub model: String,
}

impl DeepSeekSearchConfig {
    pub fn from_key(api_key: &str) -> Option<Self> {
        let api_key = api_key.trim().to_owned();
        if api_key.is_empty() {
            return None;
        }
        Some(Self {
            api_key,
            endpoint: "https://api.deepseek.com/anthropic/v1/messages".to_owned(),
            model: "deepseek-flash".to_owned(),
        })
    }

    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("CF_SEARCH_API_KEY").ok()?;
        Self::from_key(&api_key)
    }
}

/// 严格转义 `curl -K -` 配置值：拒绝任何换行或空字符（防止向 stdin 配置文件注入额外 curl 指令）。
pub fn curl_escape_strict(value: &str) -> Result<String, String> {
    if value.contains('\r') || value.contains('\n') || value.contains('\0') {
        return Err("请求 URL 或 Header 包含非法换行或空字符".into());
    }
    Ok(value.replace('\\', "\\\\").replace('"', "\\\""))
}

static HTTP_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

struct TempFileGuard(std::path::PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// 通过本机 curl.exe（Headers 走 stdin `-K -`，Body 走 PID+序号隔离的临时文件）安全发 HTTPS POST，
/// 密钥绝不出现在进程命令行参数中，Windows 下静默无黑框。
async fn post_json_via_curl(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    timeout_secs: u64,
) -> Result<Value, String> {
    use std::process::Stdio;
    use std::sync::atomic::Ordering;
    use tokio::io::AsyncWriteExt;

    let seq = HTTP_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let fname = format!("cf-relay-http-{}-{seq}.json", std::process::id());
    let body_bytes = serde_json::to_vec(body).map_err(|e| format!("序列化请求体失败：{e}"))?;

    let mut candidate_dirs = vec![std::env::temp_dir()];
    if let Ok(la) = std::env::var("LOCALAPPDATA")
        && !la.trim().is_empty()
    {
        candidate_dirs.push(std::path::PathBuf::from(la).join("CartridgeFlow").join("tmp"));
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"))
        && !home.trim().is_empty()
    {
        candidate_dirs.push(std::path::PathBuf::from(home).join(".cf-relay-tmp"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidate_dirs.push(cwd);
    }

    let mut written_path = None;
    let mut last_err = None;
    for dir in candidate_dirs {
        let _ = std::fs::create_dir_all(&dir);
        let cand = dir.join(&fname);
        match std::fs::write(&cand, &body_bytes) {
            Ok(()) => {
                written_path = Some(cand);
                break;
            }
            Err(e) => last_err = Some(e),
        }
    }
    let body_path = written_path.ok_or_else(|| {
        format!(
            "写入临时请求体失败：{}",
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "无可用临时目录".into())
        )
    })?;
    let _cleanup = TempFileGuard(body_path.clone());

    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", curl_escape_strict(url)?));
    cfg.push_str("request = \"POST\"\n");
    cfg.push_str(&format!("max-time = {timeout_secs}\n"));
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    for (k, v) in headers {
        cfg.push_str(&format!(
            "header = \"{}: {}\"\n",
            curl_escape_strict(k)?,
            curl_escape_strict(v)?
        ));
    }
    cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        curl_escape_strict(&body_path.to_string_lossy())?
    ));

    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = tokio::process::Command::new(curl_bin);
    cmd.args(["-sS", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 {curl_bin} 失败：{e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }

    let outer_timeout =
        std::time::Duration::from_secs(timeout_secs.clamp(5, 120).saturating_add(10));
    let output = tokio::time::timeout(outer_timeout, child.wait_with_output())
        .await
        .map_err(|_| format!("HTTPS 请求超时（超过 {} 秒未返回）", outer_timeout.as_secs()))?
        .map_err(|e| format!("等待网络响应失败：{e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTPS 请求失败：{stderr}"));
    }
    serde_json::from_slice::<Value>(&output.stdout).map_err(|e| {
        let preview = String::from_utf8_lossy(&output.stdout);
        format!("解析响应 JSON 失败：{e}（片段：{}）", preview.chars().take(200).collect::<String>())
    })
}

/// 调用外部模型多轮聊天补全接口（支持 OpenAI-Compatible 与 Anthropic 原生协议；密钥仅经 curl stdin 传递）。
pub async fn call_external_llm_messages_core(
    cfg: &ExternalLlmConfig,
    system_prompt: &str,
    messages: &[LlmChatMessage],
    max_tokens: u32,
) -> Result<String, String> {
    if cfg.protocol == "anthropic" {
        let url = if cfg.base_url.ends_with("/messages") {
            cfg.base_url.clone()
        } else {
            format!("{}/messages", cfg.base_url)
        };
        let anthropic_msgs: Vec<Value> = messages
            .iter()
            .map(|m| {
                let role = if m.role == "assistant" { "assistant" } else { "user" };
                json!({"role": role, "content": m.content})
            })
            .collect();
        let payload = json!({
            "model": cfg.model,
            "max_tokens": max_tokens,
            "temperature": cfg.temperature,
            "system": system_prompt,
            "messages": anthropic_msgs
        });
        let resp = post_json_via_curl(
            &url,
            &[
                ("x-api-key", &cfg.api_key),
                ("anthropic-version", "2023-06-01"),
            ],
            &payload,
            cfg.timeout_secs,
        )
        .await?;
        if let Some(err) = resp.get("error") {
            return Err(format!("模型接口返回错误：{err}"));
        }
        let text = resp["content"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|b| {
                        if b["type"] == "text" {
                            b["text"].as_str()
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
            .trim()
            .to_owned();
        if text.is_empty() {
            return Err("模型返回内容为空".into());
        }
        return Ok(text);
    }

    let url = if cfg.base_url.ends_with("/chat/completions") {
        cfg.base_url.clone()
    } else {
        format!("{}/chat/completions", cfg.base_url)
    };
    let mut oa_msgs = Vec::with_capacity(messages.len() + 1);
    if !system_prompt.trim().is_empty() {
        oa_msgs.push(json!({"role": "system", "content": system_prompt}));
    }
    for m in messages {
        let role = match m.role.as_str() {
            "assistant" => "assistant",
            "system" => "system",
            _ => "user",
        };
        oa_msgs.push(json!({"role": role, "content": m.content}));
    }
    let payload = json!({
        "model": cfg.model,
        "messages": oa_msgs,
        "max_tokens": max_tokens,
        "temperature": cfg.temperature
    });
    let auth = format!("Bearer {}", cfg.api_key);
    let headers: Vec<(&str, &str)> = if cfg.api_key.is_empty() {
        Vec::new()
    } else {
        vec![("Authorization", auth.as_str())]
    };
    let resp = post_json_via_curl(&url, &headers, &payload, cfg.timeout_secs).await?;
    if let Some(err) = resp.get("error") {
        return Err(format!("模型接口返回错误：{err}"));
    }
    let text = resp["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_owned();
    if text.is_empty() {
        return Err("模型返回内容为空".into());
    }
    Ok(text)
}

/// 单轮快捷封装：兼容已有外部模型调用入口。
pub async fn call_openai_compat_chat_core(
    cfg: &ExternalLlmConfig,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    call_external_llm_messages_core(
        cfg,
        system_prompt,
        &[LlmChatMessage {
            role: "user".into(),
            content: user_prompt.to_owned(),
        }],
        max_tokens,
    )
    .await
}

/// 快速连通性探测（最小 token，15 秒超时），用于运行台管家引擎设置页“测试连接”。
pub async fn ping_external_llm_core(cfg: &ExternalLlmConfig) -> Result<String, String> {
    let mut probe = cfg.clone();
    probe.timeout_secs = probe.timeout_secs.min(15);
    probe.temperature = 0.0;
    call_openai_compat_chat_core(&probe, "Reply with OK only.", "ping", 16).await
}

/// 调用 DeepSeek 专用联网搜索 API（web_search_20250305）获取真实网络素材与来源链接。
pub async fn call_deepseek_web_search_core(
    cfg: &DeepSeekSearchConfig,
    query: &str,
    max_uses: u32,
) -> Result<Value, String> {
    let payload = json!({
        "model": cfg.model,
        "max_tokens": 900,
        "tools": [
            {
                "type": "web_search_20250305",
                "name": "web_search",
                "max_uses": max_uses.clamp(1, 3)
            }
        ],
        "messages": [
            {
                "role": "user",
                "content": format!("请使用联网搜索查找以下主题的最新真实资讯与公开讨论，给出简洁事实要点和来源名称，不要编造：{query}")
            }
        ]
    });
    let resp = post_json_via_curl(
        &cfg.endpoint,
        &[
            ("x-api-key", &cfg.api_key),
            ("anthropic-version", "2023-06-01"),
        ],
        &payload,
        45,
    )
    .await?;
    if let Some(err) = resp.get("error") {
        return Err(format!("DeepSeek 联网搜索接口返回错误：{err}"));
    }

    let mut summary_parts = Vec::new();
    let mut results = Vec::new();
    if let Some(blocks) = resp["content"].as_array() {
        for block in blocks {
            match block["type"].as_str() {
                Some("text") => {
                    if let Some(t) = block["text"].as_str() {
                        summary_parts.push(t.trim().to_owned());
                    }
                }
                Some("web_search_tool_result") => {
                    if let Some(items) = block["content"].as_array() {
                        for item in items {
                            if item["type"] == "web_search_result" && results.len() < 8 {
                                results.push(json!({
                                    "title": item["title"].as_str().unwrap_or(""),
                                    "url": item["url"].as_str().unwrap_or(""),
                                    "site_name": item["site_name"].as_str().unwrap_or(""),
                                    "snippet": item["snippet"].as_str().unwrap_or("").chars().take(180).collect::<String>(),
                                    "page_age": item["page_age"].as_str().unwrap_or("")
                                }));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(json!({
        "provider": "deepseek-web-search-only",
        "query": query,
        "summary": summary_parts.join("\n"),
        "result_count": results.len(),
        "results": results
    }))
}
