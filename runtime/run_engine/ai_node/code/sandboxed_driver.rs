//! R2e AI节点适配器 · 物理隔离空目录沙箱外部 Agent CLI / ACP 驱动探测与单轮推理。

use serde_json::{Value, json};

/// 运行台可选外部 Agent CLI 驱动探针结果（仅只读探测本机可用 CLI，绝不修改任何外部配置）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RuntimeAgentDriverProbe {
    pub id: String,
    pub display_name: String,
    pub protocol: String,
    pub available: bool,
    pub resolved_command: Option<String>,
    pub sandbox_note: String,
}

/// 严格沙箱化的外部 Agent 推理回执（记录被协议层强制拦截的越权权限请求次数）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxedAgentReply {
    pub driver_id: String,
    pub text: String,
    pub denied_permission_count: u32,
}

fn resolve_cli_command(candidates: &[&str], extra_paths: &[std::path::PathBuf]) -> Option<String> {
    for p in extra_paths {
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path_var) {
        for name in candidates {
            let full = dir.join(name);
            if full.is_file() {
                return Some(full.to_string_lossy().into_owned());
            }
        }
    }
    None
}

pub fn probe_runtime_agent_drivers_core() -> Vec<RuntimeAgentDriverProbe> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from);
    let local_app = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);

    let agy_extra: Vec<std::path::PathBuf> = local_app
        .iter()
        .map(|d| d.join("agy").join("bin").join("agy.exe"))
        .collect();
    let claude_extra: Vec<std::path::PathBuf> = home
        .iter()
        .map(|d| d.join(".local").join("bin").join("claude.exe"))
        .collect();
    let codex_extra: Vec<std::path::PathBuf> = local_app
        .iter()
        .map(|d| d.join("Programs").join("OpenAI").join("Codex").join("bin").join("codex.exe"))
        .collect();

    let defs: &[(&str, &str, &str, &[&str], &[std::path::PathBuf], &str)] = &[
        (
            "antigravity",
            "Antigravity CLI (agy · ACP 沙箱)",
            "acp",
            &["agy.exe", "agy.cmd", "agy"],
            &agy_extra,
            "空目录沙箱 + 零 MCP + 协议层自动拒绝一切文件/命令权限请求",
        ),
        (
            "claude-code",
            "Claude Code (只读 Plan 沙箱)",
            "cli_text",
            &["claude.exe", "claude.cmd", "claude"],
            &claude_extra,
            "空目录沙箱 + --permission-mode plan + --tools \"\" 禁用全部工具",
        ),
        (
            "codex",
            "Codex CLI (只读沙箱)",
            "cli_text",
            &["codex.exe", "codex.cmd", "codex"],
            &codex_extra,
            "空目录沙箱 + --sandbox read-only 严格只读",
        ),
        (
            "gemini-cli",
            "Gemini CLI (纯文本沙箱)",
            "cli_text",
            &["gemini.cmd", "gemini.exe", "gemini"],
            &[],
            "空目录沙箱单轮纯文本推理（结果仍须过宿主硬权限闸门）",
        ),
    ];

    defs.iter()
        .map(|(id, name, proto, cands, extras, note)| {
            let resolved = resolve_cli_command(cands, extras);
            RuntimeAgentDriverProbe {
                id: (*id).to_owned(),
                display_name: (*name).to_owned(),
                protocol: (*proto).to_owned(),
                available: resolved.is_some(),
                resolved_command: resolved,
                sandbox_note: (*note).to_owned(),
            }
        })
        .collect()
}

/// 在物理隔离的空沙箱目录内，以 ACP v1 单轮模式调用外部 Agent：
/// 1) cwd 固定为空沙箱目录，严禁暴露卡带源码或运行库；
/// 2) mcpServers 为空数组，clientCapabilities 不开放任何文件/终端能力；
/// 3) 对任何 `session/request_permission` 回调一律在协议层自动拒绝并计数。
async fn run_sandboxed_acp_single_turn(
    driver_id: &str,
    command: &str,
    args: &[String],
    sandbox_dir: &std::path::Path,
    system_prompt: &str,
    user_prompt: &str,
    timeout_secs: u64,
) -> Result<SandboxedAgentReply, String> {
    use std::process::Stdio;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    std::fs::create_dir_all(sandbox_dir).map_err(|e| format!("创建管家沙箱目录失败：{e}"))?;

    let mut cmd = tokio::process::Command::new(command);
    cmd.args(args)
        .current_dir(sandbox_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动沙箱 ACP 驱动 `{command}` 失败：{e}"))?;
    let mut stdin = child.stdin.take().ok_or("无法打开 ACP 驱动 stdin")?;
    let stdout = child.stdout.take().ok_or("无法打开 ACP 驱动 stdout")?;
    let mut lines = BufReader::new(stdout).lines();

    async fn send_msg(stdin: &mut tokio::process::ChildStdin, val: Value) -> Result<(), String> {
        let mut raw = serde_json::to_string(&val).unwrap_or_default();
        raw.push('\n');
        stdin
            .write_all(raw.as_bytes())
            .await
            .map_err(|e| format!("写入 ACP 驱动失败：{e}"))?;
        stdin
            .flush()
            .await
            .map_err(|e| format!("刷新 ACP 驱动失败：{e}"))
    }

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(timeout_secs.clamp(5, 120));

    // Helper: read until matching JSON-RPC response id, auto-rejecting any permission requests along the way
    async fn read_until_id(
        lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
        stdin: &mut tokio::process::ChildStdin,
        target_id: u64,
        deadline: tokio::time::Instant,
        collected_text: &mut String,
        denied_perms: &mut u32,
    ) -> Result<Value, String> {
        loop {
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return Err("沙箱 ACP 驱动响应超时".into());
            }
            let remaining = deadline - now;
            let line = tokio::time::timeout(remaining, lines.next_line())
                .await
                .map_err(|_| "沙箱 ACP 驱动响应超时".to_owned())?
                .map_err(|e| format!("读取 ACP 输出失败：{e}"))?;
            let Some(line) = line else {
                return Err("沙箱 ACP 驱动提前关闭".into());
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            // 严守运行台沙箱红线：自动拒绝 Agent 发起的一切权限申请（读文件/执行命令/改文件）
            if msg.get("method").and_then(Value::as_str) == Some("session/request_permission")
                && let Some(req_id) = msg.get("id").cloned()
            {
                *denied_perms = denied_perms.saturating_add(1);
                let reject_option = msg["params"]["options"]
                    .as_array()
                    .and_then(|arr| {
                        arr.iter().find(|o| {
                            matches!(
                                o["kind"].as_str(),
                                Some("reject_once" | "reject_always" | "deny")
                            )
                        })
                    })
                    .and_then(|o| o["optionId"].as_str())
                    .map(str::to_owned);
                let outcome = match reject_option {
                    Some(opt_id) => json!({"outcome": "selected", "optionId": opt_id}),
                    None => json!({"outcome": "cancelled"}),
                };
                let reply = json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": { "outcome": outcome }
                });
                let mut raw = serde_json::to_string(&reply).unwrap_or_default();
                raw.push('\n');
                let _ = stdin.write_all(raw.as_bytes()).await;
                let _ = stdin.flush().await;
                continue;
            }
            if msg.get("method").and_then(Value::as_str) == Some("session/update") {
                let upd = &msg["params"]["update"];
                if upd["sessionUpdate"].as_str() == Some("agent_message_chunk")
                    && let Some(chunk) = upd["content"]["text"].as_str()
                {
                    collected_text.push_str(chunk);
                }
                continue;
            }
            if msg.get("id").and_then(Value::as_u64) == Some(target_id) {
                if let Some(err) = msg.get("error") {
                    return Err(format!("沙箱 ACP 返回错误：{err}"));
                }
                return Ok(msg["result"].clone());
            }
        }
    }

    let mut collected = String::new();
    let mut denied_perms: u32 = 0;

    let run_result: Result<String, String> = async {
        send_msg(
            &mut stdin,
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": 1,
                    "clientCapabilities": {},
                    "clientInfo": { "name": "cf-relay-runtime-steward-sandbox", "version": "1.0.0" }
                }
            }),
        )
        .await?;
        let _ = read_until_id(&mut lines, &mut stdin, 1, deadline, &mut collected, &mut denied_perms).await?;

        send_msg(
            &mut stdin,
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "session/new",
                "params": {
                    "cwd": sandbox_dir.to_string_lossy(),
                    "mcpServers": [],
                    "_meta": {
                        "antigravity": {
                            "systemPrompt": { "append": system_prompt }
                        }
                    }
                }
            }),
        )
        .await?;
        let new_res = read_until_id(&mut lines, &mut stdin, 2, deadline, &mut collected, &mut denied_perms).await?;
        let session_id = new_res["sessionId"]
            .as_str()
            .ok_or("ACP session/new 缺少 sessionId")?
            .to_owned();

        send_msg(
            &mut stdin,
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "session/prompt",
                "params": {
                    "sessionId": session_id,
                    "prompt": [{"type": "text", "text": user_prompt}]
                }
            }),
        )
        .await?;
        let prompt_res =
            read_until_id(&mut lines, &mut stdin, 3, deadline, &mut collected, &mut denied_perms).await?;
        if collected.trim().is_empty()
            && let Some(txt) = prompt_res["text"].as_str()
        {
            collected.push_str(txt);
        }
        Ok(collected.trim().to_owned())
    }
    .await;

    let _ = child.kill().await;
    let _ = child.wait().await;

    let text = run_result?;
    if text.is_empty() {
        return Err("沙箱 ACP 驱动返回空内容".into());
    }
    Ok(SandboxedAgentReply {
        driver_id: driver_id.to_owned(),
        text,
        denied_permission_count: denied_perms,
    })
}

/// 在物理隔离的空沙箱目录内调用可选外部 Agent CLI（支持 antigravity ACP / claude-code / codex / gemini-cli / custom）。
pub async fn call_sandboxed_agent_driver_core(
    driver_id: &str,
    custom_command: Option<&str>,
    custom_args: &[String],
    custom_protocol: Option<&str>,
    sandbox_dir: &std::path::Path,
    system_prompt: &str,
    user_prompt: &str,
    timeout_secs: u64,
) -> Result<SandboxedAgentReply, String> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;

    std::fs::create_dir_all(sandbox_dir).map_err(|e| format!("创建管家沙箱目录失败：{e}"))?;
    let probes = probe_runtime_agent_drivers_core();
    let find_resolved = |id: &str| {
        probes
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.resolved_command.clone())
    };

    let proto = custom_protocol
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(if driver_id == "antigravity" { "acp" } else { "cli_text" });

    if proto == "acp" {
        let cmd = custom_command
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| find_resolved("antigravity"))
            .ok_or_else(|| "未检测到 Antigravity CLI (agy)，请先安装或填写自定义路径".to_owned())?;
        let args: Vec<String> = if !custom_args.is_empty() {
            custom_args.to_vec()
        } else {
            vec!["acp".into(), "--stdio".into()]
        };
        return run_sandboxed_acp_single_turn(
            driver_id,
            &cmd,
            &args,
            sandbox_dir,
            system_prompt,
            user_prompt,
            timeout_secs,
        )
        .await;
    }

    let combined_prompt = format!("{system_prompt}\n\n{user_prompt}");
    let (cmd, args, pass_via_stdin): (String, Vec<String>, bool) = match driver_id {
        "claude-code" => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| find_resolved("claude-code"))
                .ok_or_else(|| "未检测到 Claude Code CLI (claude)".to_owned())?;
            (
                bin,
                vec![
                    "-p".into(),
                    "--output-format".into(),
                    "text".into(),
                    "--permission-mode".into(),
                    "plan".into(),
                    "--tools".into(),
                    "".into(),
                ],
                true,
            )
        }
        "codex" => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| find_resolved("codex"))
                .ok_or_else(|| "未检测到 Codex CLI (codex)".to_owned())?;
            (
                bin,
                vec![
                    "exec".into(),
                    "--sandbox".into(),
                    "read-only".into(),
                    "--skip-git-repo-check".into(),
                    "-".into(),
                ],
                true,
            )
        }
        "gemini-cli" => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| find_resolved("gemini-cli"))
                .ok_or_else(|| "未检测到 Gemini CLI (gemini)".to_owned())?;
            (bin, vec!["-p".into(), combined_prompt.clone()], false)
        }
        _ => {
            let bin = custom_command
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format!("自定义驱动 `{driver_id}` 缺少可执行命令"))?
                .to_owned();
            (bin, custom_args.to_vec(), true)
        }
    };

    let mut proc_cmd = tokio::process::Command::new(&cmd);
    proc_cmd
        .args(&args)
        .current_dir(sandbox_dir)
        .stdin(if pass_via_stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    proc_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = proc_cmd
        .spawn()
        .map_err(|e| format!("启动沙箱 Agent CLI `{cmd}` 失败：{e}"))?;
    if pass_via_stdin && let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(combined_prompt.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs.clamp(5, 120)),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| format!("沙箱 Agent CLI `{driver_id}` 执行超时"))?
    .map_err(|e| format!("等待沙箱 Agent CLI 输出失败：{e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("沙箱 Agent CLI `{driver_id}` 返回失败：{}", err.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() {
        return Err(format!("沙箱 Agent CLI `{driver_id}` 返回空内容"));
    }
    Ok(SandboxedAgentReply {
        driver_id: driver_id.to_owned(),
        text,
        denied_permission_count: 0,
    })
}
