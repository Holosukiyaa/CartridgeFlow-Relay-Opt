//! C3e 代理驱动与会话宿主 · NDJSON 流式驱动、内置极简兜底引擎与多模态 Prompt 组装。

use super::cf_index::{build_cf_json_index, build_cf_system_adaptation};
use super::types::{
    AgentMessageEntry, AgentUiEvent, BuiltinLlmOverride, CfCardContext, DriverProbeStatus,
    MAX_IMAGE_ATTACH_BYTES, PermissionProfile, SendPromptRequest, TEMP_SEQ,
};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::Path,
    process::Stdio,
    sync::atomic::Ordering,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
    sync::broadcast,
};

// ==================== NDJSON 流式驱动（Claude Code / Codex / 自定义） ====================

pub async fn run_stream_json_turn(
    session_id: &str,
    message_id: &str,
    driver: &DriverProbeStatus,
    ctx: &CfCardContext,
    profile: PermissionProfile,
    native_session_id: Option<&str>,
    mcp_path: &Path,
    prompt_text: &str,
    events_tx: &broadcast::Sender<AgentUiEvent>,
) -> Result<(Option<String>, String), String> {
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&driver.manifest.executable);

    let mut args: Vec<String> = Vec::new();
    match driver.manifest.id.as_str() {
        "claude-code" => {
            args.extend(driver.manifest.stream_args.clone());
            args.push("--mcp-config".into());
            args.push(mcp_path.to_string_lossy().into_owned());
            args.push("--add-dir".into());
            args.push(ctx.cards_root.to_string_lossy().into_owned());
            match profile {
                PermissionProfile::SafeTune => args.extend(driver.manifest.safe_tune_extra_args.clone()),
                PermissionProfile::CardDev => args.extend(driver.manifest.card_dev_extra_args.clone()),
            }
            if let Some(nid) = native_session_id.filter(|s| !s.trim().is_empty()) {
                args.push("--resume".into());
                args.push(nid.to_owned());
            } else {
                args.push("--append-system-prompt".into());
                args.push(build_cf_system_adaptation(ctx, profile));
            }
            args.push(prompt_text.to_owned());
        }
        "codex" => {
            let cfg_str = ctx
                .author_config_path
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .replace('\\', "\\\\");
            let exe_esc = ctx.cli_exe_path.replace('\\', "\\\\");
            args.push("-c".into());
            args.push(format!("mcp_servers.cartridgeflow_author.command=\"{exe_esc}\""));
            args.push("-c".into());
            args.push(format!(
                "mcp_servers.cartridgeflow_author.args=[\"author-mcp\",\"--config\",\"{cfg_str}\"]"
            ));
            args.push("exec".into());
            args.push("--json".into());
            match profile {
                PermissionProfile::SafeTune => args.extend(driver.manifest.safe_tune_extra_args.clone()),
                PermissionProfile::CardDev => args.extend(driver.manifest.card_dev_extra_args.clone()),
            }
            if let Some(nid) = native_session_id.filter(|s| !s.trim().is_empty()) {
                args.push("resume".into());
                args.push(nid.to_owned());
                args.push(prompt_text.to_owned());
            } else {
                let full_prompt = format!(
                    "{}\n\n---\n用户需求：\n{}",
                    build_cf_system_adaptation(ctx, profile),
                    prompt_text
                );
                args.push(full_prompt);
            }
        }
        _ => {
            args.extend(driver.manifest.stream_args.clone());
            if let (Some(flag), Some(nid)) = (&driver.manifest.resume_flag, native_session_id) {
                args.push(flag.clone());
                args.push(nid.to_owned());
            }
            args.push(prompt_text.to_owned());
        }
    }

    let mut cmd = Command::new(exe);
    cmd.args(&args)
        .current_dir(&ctx.cards_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动流式驱动 `{}` 失败：{e}", driver.manifest.name))?;
    let stdout = child.stdout.take().ok_or("无法读取驱动 stdout")?;
    let mut lines = BufReader::new(stdout).lines();

    let mut captured_native_id = native_session_id.map(str::to_owned);
    let mut reply_buf = String::new();

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(sid) = obj["session_id"]
            .as_str()
            .or_else(|| obj["thread_id"].as_str())
            .filter(|s| !s.is_empty())
        {
            captured_native_id = Some(sid.to_owned());
        }
        // 解析 Claude stream-json / Codex exec --json 常见文本与结果事件
        let delta = obj["result"]
            .as_str()
            .or_else(|| obj["item"]["text"].as_str())
            .or_else(|| obj["delta"]["text"].as_str())
            .or_else(|| {
                obj["message"]["content"]
                    .as_array()
                    .and_then(|arr| arr.iter().find_map(|b| b["text"].as_str()))
            });
        if let Some(text) = delta.filter(|s| !s.is_empty()) {
            if obj["type"] == "result" || obj["type"] == "item.completed" {
                reply_buf = text.to_owned();
            } else {
                reply_buf.push_str(text);
            }
            let _ = events_tx.send(AgentUiEvent::MessageDelta {
                session_id: session_id.to_owned(),
                message_id: message_id.to_owned(),
                channel: "text".into(),
                delta: text.to_owned(),
            });
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("等待驱动退出失败：{e}"))?;
    if !status.success() && reply_buf.trim().is_empty() {
        return Err(format!(
            "驱动 `{}` 退出码 {:?}，未能产出有效回复",
            driver.manifest.name,
            status.code()
        ));
    }
    Ok((
        captured_native_id,
        if reply_buf.trim().is_empty() {
            "驱动已完成本轮执行。".to_owned()
        } else {
            reply_buf
        },
    ))
}

// ==================== 内置极简默认兜底驱动（cf-builtin） ====================

fn curl_escape_strict(value: &str) -> Result<String, String> {
    if value.contains('\r') || value.contains('\n') || value.contains('\0') {
        return Err("请求头或配置包含非法控制字符".into());
    }
    Ok(value.replace('\\', "\\\\").replace('"', "\\\""))
}

async fn post_builtin_llm(
    cfg: &BuiltinLlmOverride,
    system_prompt: &str,
    history: &[AgentMessageEntry],
    user_prompt: &str,
) -> Result<String, String> {
    let base = cfg.base_url.trim().trim_end_matches('/');
    if base.is_empty() || cfg.api_key.trim().is_empty() {
        return Err("未配置内置默认引擎的外部中转 Base URL 或 API Key".into());
    }
    let is_anthropic = cfg.protocol == "anthropic";
    let url = if is_anthropic {
        format!("{base}/messages")
    } else {
        format!("{base}/chat/completions")
    };
    let model = if cfg.model.trim().is_empty() {
        "gpt-4.1"
    } else {
        cfg.model.trim()
    };
    let mut chat_turns: Vec<Value> = history
        .iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant") && !m.text.trim().is_empty())
        .rev()
        .take(10)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|m| json!({"role": m.role, "content": m.text}))
        .collect();
    chat_turns.push(json!({"role": "user", "content": user_prompt}));

    let body = if is_anthropic {
        json!({
            "model": model,
            "max_tokens": 1024,
            "system": system_prompt,
            "messages": chat_turns
        })
    } else {
        let mut msgs = Vec::with_capacity(chat_turns.len() + 1);
        msgs.push(json!({"role": "system", "content": system_prompt}));
        msgs.extend(chat_turns);
        json!({
            "model": model,
            "temperature": cfg.temperature.unwrap_or(0.35),
            "messages": msgs
        })
    };

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let body_path = env::temp_dir().join(format!("cf-builtin-llm-{}-{seq}.json", std::process::id()));
    let bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
    fs::write(&body_path, &bytes).map_err(|e| format!("写入临时请求失败：{e}"))?;

    let mut curl_cfg = String::new();
    curl_cfg.push_str(&format!("url = \"{}\"\n", curl_escape_strict(&url)?));
    curl_cfg.push_str("request = \"POST\"\n");
    curl_cfg.push_str("max-time = 45\n");
    curl_cfg.push_str("header = \"Content-Type: application/json\"\n");
    if is_anthropic {
        curl_cfg.push_str(&format!("header = \"x-api-key: {}\"\n", curl_escape_strict(cfg.api_key.trim())?));
        curl_cfg.push_str("header = \"anthropic-version: 2023-06-01\"\n");
    } else {
        curl_cfg.push_str(&format!(
            "header = \"Authorization: Bearer {}\"\n",
            curl_escape_strict(cfg.api_key.trim())?
        ));
    }
    curl_cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        curl_escape_strict(&body_path.to_string_lossy())?
    ));

    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = Command::new(curl_bin);
    cmd.args(["-sS", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    let mut child = cmd.spawn().map_err(|e| {
        let _ = fs::remove_file(&body_path);
        format!("启动 {curl_bin} 失败：{e}")
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(curl_cfg.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }
    let output = child.wait_with_output().await;
    let _ = fs::remove_file(&body_path);
    let output = output.map_err(|e| format!("等待响应失败：{e}"))?;
    if !output.status.success() {
        return Err(format!(
            "请求失败：{}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let parsed: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("解析模型 JSON 失败：{e}"))?;
    if let Some(err) = parsed.get("error") {
        return Err(format!("模型接口返回错误：{err}"));
    }
    let text = if is_anthropic {
        parsed["content"][0]["text"].as_str()
    } else {
        parsed["choices"][0]["message"]["content"].as_str()
    }
    .unwrap_or("")
    .trim()
    .to_owned();
    if text.is_empty() {
        return Err("模型返回内容为空".into());
    }
    Ok(text)
}

pub async fn run_builtin_turn(
    ctx: &CfCardContext,
    profile: PermissionProfile,
    history: &[AgentMessageEntry],
    prompt_text: &str,
    builtin_llm: Option<&BuiltinLlmOverride>,
) -> String {
    if let Some(cfg) = builtin_llm.filter(|c| !c.base_url.trim().is_empty() && !c.api_key.trim().is_empty()) {
        let sys = build_cf_system_adaptation(ctx, profile);
        match post_builtin_llm(cfg, &sys, history, prompt_text).await {
            Ok(reply) => return reply,
            Err(err) => {
                return format!(
                    "内置默认引擎调用外部接口失败（{err}）。你可以在顶部引擎下拉栏一键切换为本机已安装的 Antigravity (agy) / Claude Code / Codex，或在 ⚙ 设置里检查中转地址。"
                );
            }
        }
    }

    let idx = build_cf_json_index(ctx);
    let step_cnt = idx["steps"].as_array().map(|a| a.len()).unwrap_or(0);
    let slot_cnt = idx["slots"].as_array().map(|a| a.len()).unwrap_or(0);
    let trial_cnt = idx["recent_trials"].as_array().map(|a| a.len()).unwrap_or(0);
    let ann_cnt = idx["unresolved_annotations"].as_array().map(|a| a.len()).unwrap_or(0);
    let history_turns = history
        .iter()
        .filter(|m| matches!(m.role.as_str(), "user" | "assistant"))
        .count();
    format!(
        "【CF 默认极简引擎 · 离线兜底模式】\n\
         当前已读取卡带「{}」（分支：{} · 上下文 {} 条对话 · {} 步 · {} 个插槽 · {} 条近期试跑 · {} 条待处理批注 · 权限：{}）。\n\
         若需要完整自主改代码、真实多轮试跑与看图修 Bug，推荐直接在左上角引擎选择器切换为本机已安装的 **Antigravity (agy)** / **Claude Code** / **Codex**，或在 ⚙ 中为默认引擎填入中转 API Key。",
        ctx.card_title,
        ctx.branch_name,
        history_turns,
        step_cnt,
        slot_cnt,
        trial_cnt,
        ann_cnt,
        profile.display_label()
    )
}

/// 将文本、拾取上下文、未解决批注与本地图片附件打包成标准 ACP prompt 块（或纯文本摘要）。
pub fn build_prompt_blocks(
    req: &SendPromptRequest,
    ctx: &CfCardContext,
    supports_image: bool,
    encode_base64: &dyn Fn(&[u8]) -> String,
) -> (String, Vec<Value>) {
    let mut sections = Vec::new();
    if let Some(picked) = &req.picked_context {
        let label = picked["label"].as_str().unwrap_or("界面元素");
        let kind = picked["type"].as_str().unwrap_or("元素");
        let snippet = picked["json"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| serde_json::to_string_pretty(picked).unwrap_or_default());
        sections.push(format!("【🎯 设计台拾取上下文 · {kind}：{label}】\n```json\n{snippet}\n```"));
    }

    if !req.annotation_ids.is_empty() {
        let matched: Vec<Value> = ctx
            .unresolved_annotations
            .get("items")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter(|a| {
                        a["id"]
                            .as_str()
                            .is_some_and(|id| req.annotation_ids.iter().any(|wanted| wanted == id))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if !matched.is_empty() {
            sections.push(format!(
                "【📌 附带人类试跑框选批注】\n```json\n{}\n```",
                serde_json::to_string_pretty(&matched).unwrap_or_default()
            ));
        }
    }

    let mut image_blocks: Vec<Value> = Vec::new();
    let mut media_notes: Vec<String> = Vec::new();
    for att in &req.attachments {
        let p = Path::new(&att.path);
        let mime = att.media_type.clone().or_else(|| guess_media_mime(p));
        let label = att.label.as_deref().unwrap_or(&att.path);
        if supports_image {
            if let Some(ref m) = mime {
                if m.starts_with("image/") {
                    if let Ok(bytes) = fs::read(p) {
                        if !bytes.is_empty() && bytes.len() <= MAX_IMAGE_ATTACH_BYTES {
                            image_blocks.push(json!({
                                "type": "image",
                                "data": encode_base64(&bytes),
                                "mimeType": m,
                            }));
                            media_notes.push(format!("- 已原生附带图片 `{label}`（{m}，{} KB）", bytes.len() / 1024));
                            continue;
                        }
                    }
                }
            }
        }
        media_notes.push(format!("- 本地参考素材路径：`{}`（{}）", att.path, label));
    }
    if !media_notes.is_empty() {
        sections.push(format!("【📎 附带参考素材】\n{}", media_notes.join("\n")));
    }

    sections.push(req.text.trim().to_owned());
    let composed_text = sections.join("\n\n");

    let mut blocks = vec![json!({ "type": "text", "text": composed_text })];
    blocks.extend(image_blocks);
    (composed_text, blocks)
}

fn guess_media_mime(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(
        match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "mp4" => "video/mp4",
            "mov" => "video/quicktime",
            _ => return None,
        }
        .to_owned(),
    )
}
