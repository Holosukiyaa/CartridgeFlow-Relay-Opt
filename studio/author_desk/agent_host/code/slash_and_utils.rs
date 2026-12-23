//! C3e 代理驱动与会话宿主 · 宿主斜杠命令解析、只读工具子命令与认证终端辅助。

use super::cf_index::{quote_shell_arg, spawn_external_terminal};
use super::types::{DriverKind, DriverProbeStatus};
use serde_json::{Value, json};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, Command},
};

// ==================== 原生 `/` 斜杠命令路由、用量查询、账号认证与原生会话枚举 ====================

/// 解析用户输入中的斜杠命令（返回 `(小写命令名不含斜杠, 剩余参数)`）。
pub fn parse_slash_input(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix('/')?;
    if rest.is_empty() {
        return None;
    }
    let mut parts = rest.splitn(2, char::is_whitespace);
    let name = parts.next()?.trim().to_ascii_lowercase();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return None;
    }
    let arg = parts.next().unwrap_or("").trim().to_owned();
    Some((name, arg))
}

/// 判断该斜杠命令是否应由宿主本地拦截执行（零 LLM Token 消耗，不发给模型瞎回复）。
pub fn is_host_slash_command(name: &str) -> bool {
    matches!(
        name,
        "usage" | "quota" | "sessions" | "resume" | "model" | "mode" | "login" | "logout" | "status" | "clear" | "new" | "help"
    )
}

/// 根据当前驱动声明的能力动态生成宿主侧斜杠命令目录（与 ACP `available_commands_update` 合并展示）。
pub fn host_slash_commands(driver: &DriverProbeStatus, acp_supports_logout: bool) -> Vec<Value> {
    let m = &driver.manifest;
    let has_usage = !m.usage_args.is_empty();
    let has_login = !m.login_args.is_empty();
    let has_logout = !m.logout_args.is_empty() || acp_supports_logout || m.kind == DriverKind::Acp;
    let is_acp = m.kind == DriverKind::Acp;

    vec![
        json!({
            "name": "usage",
            "scope": "host",
            "icon": "📊",
            "description": if has_usage { "查看订阅等级、5小时/周剩余配额与上下文占用（零 Token）" } else { "查看当前会话上下文与驱动用量状态" },
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "sessions",
            "scope": "host",
            "icon": "🗂",
            "description": "查看本卡带与驱动原生的全部历史会话，支持一键续接",
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "model",
            "scope": "host",
            "icon": "🧠",
            "description": if is_acp { "查看并实时切换当前会话模型与思考深度（无需重启）" } else { "查看当前驱动模型配置" },
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "mode",
            "scope": "host",
            "icon": "🎛",
            "description": if is_acp { "切换执行模式（Default / Accept edits / Plan）" } else { "查看当前权限档位" },
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "login",
            "scope": "host",
            "icon": "🔐",
            "description": if has_login { format!("唤起 {} 官方账号 OAuth 登入（浏览器认证）", m.name) } else { "查看当前引擎认证方式".to_owned() },
            "takes_arg": false,
            "supported": has_login
        }),
        json!({
            "name": "logout",
            "scope": "host",
            "icon": "🚪",
            "description": if has_logout { format!("登出当前 {} 账号并断开活跃会话", m.name) } else { "当前内置引擎无需登出".to_owned() },
            "takes_arg": false,
            "supported": has_logout
        }),
        json!({
            "name": "status",
            "scope": "host",
            "icon": "🩺",
            "description": "汇总当前驱动、订阅等级、模型、MCP 桥接与上下文窗口状态",
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "clear",
            "scope": "host",
            "icon": "✨",
            "description": "开启一条全新干净的代理会话",
            "takes_arg": false,
            "supported": true
        }),
        json!({
            "name": "help",
            "scope": "host",
            "icon": "❓",
            "description": "列出当前驱动全部可用的宿主命令与原生 Agent 斜杠命令",
            "takes_arg": false,
            "supported": true
        }),
    ]
}

/// 静默执行驱动的只读工具子命令（如 `agy usage --json`、`agy conversations list`、`claude auth status`、`claude auth logout`）。
pub async fn run_driver_cli_utility(
    driver: &DriverProbeStatus,
    args: &[String],
    cwd: &Path,
    timeout_secs: u64,
) -> Result<(String, Option<Value>), String> {
    if args.is_empty() {
        return Err(format!("驱动 `{}` 未声明该命令参数", driver.manifest.name));
    }
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("未在本机检测到 `{}` 可执行文件", driver.manifest.name))?;

    let mut cmd = Command::new(exe);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let child = cmd
        .spawn()
        .map_err(|e| format!("启动 `{exe}` 失败：{e}"))?;
    let out = tokio::time::timeout(
        Duration::from_secs(timeout_secs.clamp(5, 45)),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| format!("执行 `{} {}` 超时", driver.manifest.executable, args.join(" ")))?
    .map_err(|e| format!("读取命令输出失败：{e}"))?;

    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    if !out.status.success() {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(if msg.is_empty() {
            format!("命令退出码 {:?}", out.status.code())
        } else {
            msg
        });
    }
    let parsed_json = serde_json::from_str::<Value>(&stdout).ok();
    Ok((stdout, parsed_json))
}

/// 为需要浏览器 OAuth 交互的 `/login` 弹出干净的原生终端（CF 绝不接触或拦截用户密码与 Cookie）。
pub fn spawn_driver_auth_terminal(
    driver: &DriverProbeStatus,
    args: &[String],
    cwd: &Path,
    spawn_window: bool,
) -> Result<Value, String> {
    if args.is_empty() {
        return Err(format!("驱动 `{}` 未声明交互登录命令", driver.manifest.name));
    }
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("未在本机检测到 `{}` 可执行文件", driver.manifest.name))?;
    let cmd_line = std::iter::once(quote_shell_arg(exe))
        .chain(args.iter().map(|a| quote_shell_arg(a)))
        .collect::<Vec<_>>()
        .join(" ");
    let spec = json!({
        "executable": exe,
        "args": args,
        "cwd": cwd.to_string_lossy(),
        "command_line": cmd_line,
    });
    let mut launched = false;
    let mut launch_error = None;
    if spawn_window {
        match spawn_external_terminal(&spec) {
            Ok(()) => launched = true,
            Err(e) => launch_error = Some(e),
        }
    }
    Ok(json!({
        "launched": launched,
        "launch_error": launch_error,
        "command_line": cmd_line,
        "driver_name": driver.manifest.name,
    }))
}

/// 当尚未建立活跃 ACP 会话时，拉起一次性 ACP 握手并执行原生 `logout` RPC 后安全退出。
pub async fn run_ephemeral_acp_logout(driver: &DriverProbeStatus, cwd: &Path) -> Result<Value, String> {
    let exe = driver
        .resolved_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("未在本机检测到 `{}` 可执行文件", driver.manifest.name))?;
    let mut cmd = Command::new(exe);
    cmd.args(&driver.manifest.acp_args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    let mut child = cmd.spawn().map_err(|e| format!("启动 ACP 登出进程失败：{e}"))?;
    let mut stdin = child.stdin.take().ok_or("无法打开 ACP stdin")?;
    let stdout = child.stdout.take().ok_or("无法打开 ACP stdout")?;
    let mut lines = BufReader::new(stdout).lines();

    async fn rpc(
        stdin: &mut ChildStdin,
        lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
        id: u64,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        let mut line = serde_json::to_string(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .map_err(|e| e.to_string())?;
        line.push('\n');
        stdin.write_all(line.as_bytes()).await.map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        loop {
            let rem = deadline.saturating_duration_since(tokio::time::Instant::now());
            if rem.is_zero() {
                return Err(format!("ACP `{method}` 超时"));
            }
            let next = tokio::time::timeout(rem, lines.next_line())
                .await
                .map_err(|_| format!("ACP `{method}` 超时"))?
                .map_err(|e| e.to_string())?;
            let Some(raw) = next else {
                return Err("ACP 进程提前退出".into());
            };
            let Ok(v) = serde_json::from_str::<Value>(raw.trim()) else {
                continue;
            };
            if v.get("id").and_then(Value::as_u64) == Some(id) {
                if let Some(err) = v.get("error") {
                    return Err(err["message"].as_str().unwrap_or("ACP 返回错误").to_owned());
                }
                return Ok(v.get("result").cloned().unwrap_or(Value::Null));
            }
        }
    }

    let res = async {
        let init = rpc(
            &mut stdin,
            &mut lines,
            1,
            "initialize",
            json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"cf-relay-auth","version":"1.0.0"}}),
        )
        .await?;
        if init["agentCapabilities"]["auth"].get("logout").is_none() {
            return Err("当前 ACP 驱动未声明 auth.logout 能力".into());
        }
        rpc(&mut stdin, &mut lines, 2, "logout", json!({})).await
    }
    .await;

    let _ = child.kill().await;
    let _ = child.wait().await;
    res
}

/// 解析 `agy conversations list` 纯文本表格输出（当未连入活跃 ACP 会话时的只读降级枚举）。
pub fn parse_conversations_list_text(raw: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with("Saved conversations:")
            || t.starts_with("ID ")
            || t.starts_with("ID\t")
        {
            continue;
        }
        let cols: Vec<&str> = t.split_whitespace().collect();
        if cols.len() >= 6 && cols[0].len() >= 16 && cols[0].contains('-') {
            let id = cols[0];
            let updated = format!("{} {}", cols[3], cols[4]);
            let status = cols[5];
            let title = if cols.len() > 6 { cols[6..].join(" ") } else { "(untitled)".into() };
            out.push(json!({
                "sessionId": id,
                "title": title,
                "updatedAt": updated,
                "status": status,
                "size": format!("{} {}", cols[1], cols[2]),
            }));
        }
    }
    out
}
