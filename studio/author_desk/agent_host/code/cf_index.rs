//! C3e 代理驱动与会话宿主 · CF 一跳 JSON 索引、特调护栏、零污染会话配置与终端启动器。

use super::ledger::session_dir;
use super::types::{
    AgentSessionRecord, CfCardContext, DriverProbeStatus, PermissionProfile, atomic_write_json,
};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Stdio,
};

// ==================== CF 一跳 JSON 认知索引、特调护栏与零污染配置 ====================

/// 生成面向任意 AI 引擎的“一跳轻量化 JSON 认知索引”（人看精简 UI，AI 看一层 JSON 索引）。
pub fn build_cf_json_index(ctx: &CfCardContext) -> Value {
    let steps: Vec<Value> = ctx
        .card_json
        .get("steps")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|s| {
                    let sid = s["id"].as_str().unwrap_or("");
                    let xmeta = ctx.xray.as_ref().and_then(|x| x["steps"].get(sid));
                    json!({
                        "id": sid,
                        "tool": s["tool"],
                        "freedom": xmeta.and_then(|m| m["freedom"].as_str()).unwrap_or("locked"),
                        "label": xmeta.and_then(|m| m["label"].as_str()).unwrap_or(sid),
                        "impl_file": xmeta.and_then(|m| m["impl_file"].as_str()),
                        "impl_symbol": xmeta.and_then(|m| m["impl_symbol"].as_str()),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let slots: Vec<Value> = ctx
        .xray
        .as_ref()
        .and_then(|x| x["slots"].as_array())
        .map(|arr| {
            arr.iter()
                .map(|sl| {
                    json!({
                        "id": sl["id"],
                        "title": sl["title"],
                        "kind": sl["kind"],
                        "input_key": sl["input_key"],
                        "item_count": sl["items"].as_array().map(|a| a.len()).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let recent_trials: Vec<Value> = ctx
        .recent_trials
        .get("trials")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .take(5)
                .map(|t| {
                    json!({
                        "trial_id": t["trial_id"],
                        "step_id": t["step_id"],
                        "ok": t["ok"],
                        "elapsed_ms": t["elapsed_ms"],
                        "image_count": t["image_count"],
                        "error_code": t["error_code"],
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let unresolved_feedback = ctx
        .unresolved_annotations
        .get("items")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().take(6).cloned().collect::<Vec<_>>())
        .unwrap_or_default();

    let (bundle_meta, _) = discover_card_bundle_context(&ctx.cards_root, &ctx.card_id);

    json!({
        "schema": "relay.cf-agent-index/1",
        "card_id": ctx.card_id,
        "card_title": ctx.card_title,
        "cards_root": ctx.cards_root.to_string_lossy(),
        "active_step_id": ctx.active_step_id,
        "branch": ctx.branch_name,
        "steps": steps,
        "slots": slots,
        "bundled_resources": bundle_meta,
        "recent_trials": recent_trials,
        "unresolved_annotations": unresolved_feedback,
        "mcp_server_name": "cartridgeflow-author",
        "mcp_tools": [
            "cf_desk_overview",
            "cf_step_xray",
            "cf_slot_read",
            "cf_slot_upsert",
            "cf_draft_update",
            "cf_validate_and_export",
            "cf_step_trial",
            "cf_trial_read",
            "cf_trial_feedback",
            "cf_trial_promote"
        ]
    })
}

/// 通用探测卡带目录内自包含的资源包（`skill/SKILL.md`、`api_config.json`、`PROGRESS.md`），
/// 零业务硬编码，让管家在启动任意卡带会话时立刻掌握该卡带内置的创作规则、API 配置与最新进度。
fn discover_card_bundle_context(cards_root: &Path, card_id: &str) -> (Value, String) {
    let sub = cards_root.join(card_id);
    let card_dir = if sub.join("card.json").is_file() || sub.join("slots.json").is_file() {
        sub
    } else if cards_root.join("card.json").is_file() || cards_root.join("slots.json").is_file() {
        cards_root.to_path_buf()
    } else if sub.is_dir() {
        sub
    } else {
        cards_root.to_path_buf()
    };

    let skill_dir = card_dir.join("skill");
    let mut skill_files: Vec<String> = Vec::new();
    if skill_dir.is_dir() {
        let mut stack = vec![(skill_dir, String::from("skill"))];
        while let Some((dir, prefix)) = stack.pop() {
            if let Ok(entries) = fs::read_dir(&dir) {
                let mut children: Vec<_> = entries.flatten().collect();
                children.sort_by_key(|e| e.file_name());
                for entry in children {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let rel = format!("{prefix}/{name}");
                    if path.is_dir() {
                        stack.push((path, rel));
                    } else if path.is_file() {
                        skill_files.push(rel);
                        if skill_files.len() >= 16 {
                            break;
                        }
                    }
                }
            }
            if skill_files.len() >= 16 {
                break;
            }
        }
    }
    let has_skill_md = card_dir.join("skill").join("SKILL.md").is_file();
    let has_api_config = card_dir.join("api_config.json").is_file();
    let progress_path = if card_dir.join("PROGRESS.md").is_file() {
        Some(card_dir.join("PROGRESS.md"))
    } else if card_dir.join("HANDOFF.md").is_file() {
        Some(card_dir.join("HANDOFF.md"))
    } else {
        None
    };
    let progress_excerpt = progress_path
        .as_ref()
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|s| s.trim().chars().take(3600).collect::<String>())
        .unwrap_or_default();

    let meta = json!({
        "card_dir": card_dir.to_string_lossy(),
        "skill_entrypoint": if has_skill_md { Value::String("skill/SKILL.md".to_owned()) } else { Value::Null },
        "skill_files": skill_files,
        "api_config": if has_api_config { Value::String("api_config.json".to_owned()) } else { Value::Null },
        "progress_file": progress_path.as_ref().and_then(|p| p.file_name()).map(|n| Value::String(n.to_string_lossy().into_owned())).unwrap_or(Value::Null),
    });
    (meta, progress_excerpt)
}

/// 读取用户本机 `~/.gemini/config/mcp_config.json` 中配置的全局外部 MCP（如 `gemini-media-studio`），
/// 供 CF 设计台管家在启动 ACP/CLI 会话时与 `cartridgeflow-author` 一并自动挂载（不覆写或污染全局配置）。
pub fn load_user_global_mcp_servers() -> Vec<(String, Value)> {
    let Some(home) = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
    else {
        return Vec::new();
    };
    let path = home.join(".gemini").join("config").join("mcp_config.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(map) = doc.get("mcpServers").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, cfg) in map {
        let nm = name.trim();
        if nm.is_empty() || nm == "cartridgeflow-author" || nm.len() > 64 {
            continue;
        }
        let Some(obj) = cfg.as_object() else { continue };
        let has_cmd = obj.get("command").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
        let has_url = obj.get("url").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
        if has_cmd || has_url {
            out.push((nm.to_owned(), Value::Object(obj.clone())));
        }
        if out.len() >= 16 {
            break;
        }
    }
    out
}

/// 生成 CF 适配特调护栏提示词（吸收实战教训：禁污染平台底座、禁交空白占位框、必用试跑验真、结果带血缘）。
pub fn build_cf_system_adaptation(ctx: &CfCardContext, profile: PermissionProfile) -> String {
    let index_json = serde_json::to_string_pretty(&build_cf_json_index(ctx))
        .unwrap_or_else(|_| "{}".to_owned());
    let extra_mcps = load_user_global_mcp_servers();
    let extra_mcp_line = if extra_mcps.is_empty() {
        String::new()
    } else {
        let names: Vec<&str> = extra_mcps.iter().map(|(n, _)| n.as_str()).collect();
        format!(
            "9. **已自动挂载的用户全局 MCP 能力（{}）**：除 `cartridgeflow-author` 外，本会话已同步挂载上述外部 MCP 服务（例如 `gemini-media-studio` 封装的 Nano Banana 3 生图、Gemini Omni 1.2 Flash 生视频、Gemini 3.8 TTS 配音、Lyria 3.5 配乐与转写），制作全自动媒体卡带或直接生成素材时可按需调用；所有 API Key 严禁硬编码进卡带源码，必须从环境变量 `GEMINI_API_KEY` 动态读取。\n",
            names.join("、")
        )
    };
    let (_, progress_excerpt) = discover_card_bundle_context(&ctx.cards_root, &ctx.card_id);
    let progress_block = if progress_excerpt.is_empty() {
        String::new()
    } else {
        format!(
            "\n\n## 当前卡带内置进度与交接记录（PROGRESS.md）\n{progress_excerpt}"
        )
    };
    let perm_rule = match profile {
        PermissionProfile::SafeTune => {
            "当前为【安全微调档（safe_tune）】：你仅允许通过 `cartridgeflow-author` 的 MCP 工具（`cf_slot_read / cf_slot_upsert / cf_draft_update / cf_step_trial / cf_validate_and_export`）调整有界插槽、公开参数边界与试跑验证；严禁直接改写卡带底层源码或 CF 平台代码。"
        }
        PermissionProfile::CardDev => {
            "当前为【卡带开发档（card_dev）】：你可以读写当前卡带目录（`cards_root`）内的卡带文件、插槽与伴随脚本，并通过 `cf_step_trial` 真实试跑验真；但**严禁**将具体业务硬编码进 CF-Relay 通用平台底座（`platform/`、`runtime/`），也禁止篡改 `R3a` 正式存证库。"
        }
    };

    format!(
        "你是嵌入在 CartridgeFlow-Relay 作者设计台（Author Desk）中的特调卡带协同代理。\n\
         \n\
         ## 必须遵守的 CF 工程与创作者可读性铁律\n\
         1. {perm_rule}\n\
         2. **严格尊重三档自由度**：`locked` 步骤保骨架稳定，`slot` 必须遵守 `slots.json` 契约校验，`vibe` 须守住输出契约。\n\
         3. **禁止空白占位与口头交差（即时试跑闭环）**：每次修改卡带步骤、脚本、插槽或参数后，**必须立即主动调用 `cf_step_trial` 做真实单步或级联试跑**，让底部宽屏试跑台与「展开详情」（两者 100% 同源）立刻呈现真实产出、音频时间轴、预览图或成片；绝不口头交差。\n\
         4. **先还原意图再按房间原子拆节点（严禁黑盒大节点）**：\n\
            - 当用户首次描述新卡带或做大结构改造时（除非用户已明确要求直接开干），**先用 1 句连贯人话串读你准备拆出的步骤链路与下挂仓**向用户确认理解无误再落盘；\n\
            - 必须按 CF 房间哲学把「入口选题/采集 → AI 创作/加工 → 独立规则质检门 → 素材生成 → 成品封装」拆为职责单一的透明原子节点（禁止把写稿+质检或生图+剪辑塞进同一个黑盒节点），**每个节点标题控制在 4～6 个中文字**，确保画布清爽不挤压；底层脚本按职责拆进 `rooms/` 子模块，并确保 `bindings.json` 就绪后立刻真跑一次。\n\
         5. **创作者可读性硬门禁（零裸代号 · 零截断 · 必过 `ux_lint`）**：\n\
            - 在 `slots.json` 中**必须声明 `input_meta`**，为每个参数提供中文 `label`、`description`、`placeholder`，以及**每一个非纯数字枚举值的 `choice_labels` 中文注释**（绝不允许界面出现看不懂的 `pilot_60s` / `ep01_civil_exam` 等裸代号）；\n\
            - `slots.json` 中每个 `slots[]` **必须写清中文 `title` 与一句话功能 `description`**；\n\
            - 节点试跑输出的 `data_trace`（`relay.step-trace/1`）**严禁使用 `…` / `...` 截断正文或画面描述**（完整正文放 `after_text`，完整画面/补充放 `after_caption`），也严禁向用户露出 `gold_catalog`、`glitch_drop`、`True/False` 等未翻译英文代号；\n\
            - 每次调用 `cf_validate_and_export` / `cf_step_trial` 后必须检查回执中的 `ux_lint`：只要 `issue_count > 0`，立即按 `issues` 与 `next_hint` 修到 0 条再汇报。\n\
         6. **结果导向与参数血缘**：汇报精简清晰，写明「本次改了什么 → 用了哪组参数/`trial_id` → 真实产出与下一步建议」，不倾倒冗余流水账。\n\
         7. **优先复用 `cartridgeflow-author` MCP 10 工具与策略级预设**：通过 MCP 工具修改自动联动设计台画布、分支时间点与底部试跑台；多场景流程在 `presets.json`（`relay.presets/1`）维护预设，靠 `cf_step_trial(preset_id=...)` 实跑验真，严禁编造假样例。\n\
         8. **平台原生下挂仓双件套（`docs_vault` 文档规则仓 + `human_relay`/`media_vault` 媒体接力仓）**：\n\
            - **文档 / Skill / 选题 / 提示词目录一律用平台原生 `kind: \"docs_vault\"`**：在 `slots.json` 的 `attached_vaults` 中声明 `{{\"id\": \"...\", \"kind\": \"docs_vault\", \"title\": \"...\", \"description\": \"...\", \"attached_to_step\": \"<step_id>\", \"dir\": \"<相对目录如 skill>\", \"file_notes\": {{\"SKILL.md\": \"核心规则主手册\"}}}}`，**无需手写 HTML 网页**，平台原生自动扫描目录并渲染「仓内资产清单 + GFM Markdown 富文本预览 + 原文切换」；\n\
            - **外部生图/生视频人工接力一律用 `human_relay` + `media_vault`**：在 `steps.<id>` 声明 `human_relay`（读取 `CF_RELAY_STATE_DIR` / `CF_MEDIA_VAULT_ROOT`，缺素材返回 `relay_status: \"awaiting_human\"` + `relay_items`，齐备返回 `ready`），跨卡带复用角色/场景图在 `attached_vaults` 声明 `kind: \"media_vault\"` + `vault_path: \"../../vaults/<vault_id>\"`。\n\
         {extra_mcp_line}\
         \n\
         ## 当前卡带一跳 JSON 认知索引\n\
         ```json\n{index_json}\n```{progress_block}"
    )
}

/// 在 `<runs_root>-sessions/<session_id>/` 生成零污染会话级配置文件（绝不改写用户全局 CLI 设置）。
pub fn write_session_runtime_files(
    runs_root: &Path,
    session_id: &str,
    ctx: &CfCardContext,
    profile: PermissionProfile,
    is_safe_id: &dyn Fn(&str) -> bool,
) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let dir = session_dir(runs_root, session_id, is_safe_id)?;
    fs::create_dir_all(&dir).map_err(|e| format!("创建会话临时配置目录失败：{e}"))?;

    let cfg_str = ctx
        .author_config_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned();
    let mut servers_map = serde_json::Map::new();
    servers_map.insert(
        "cartridgeflow-author".to_owned(),
        json!({
            "command": ctx.cli_exe_path,
            "args": ["author-mcp", "--config", cfg_str]
        }),
    );
    for (name, cfg) in load_user_global_mcp_servers() {
        servers_map.insert(name, cfg);
    }
    let mcp_cfg = json!({
        "mcpServers": Value::Object(servers_map.clone())
    });

    let mcp_path = dir.join("session-mcp.json");
    atomic_write_json(&mcp_path, &mcp_cfg)?;

    let agy_settings = json!({
        "mcpServers": Value::Object(servers_map)
    });
    let settings_path = dir.join("session-agy-settings.json");
    atomic_write_json(&settings_path, &agy_settings)?;

    let prompt_path = dir.join("cf-adaptation-prompt.txt");
    let adaptation = build_cf_system_adaptation(ctx, profile);
    fs::write(&prompt_path, adaptation.as_bytes())
        .map_err(|e| format!("写入特调提示词失败：{e}"))?;

    Ok((settings_path, mcp_path, prompt_path))
}

/// 构造外弹或嵌入式 CLI 终端的零污染启动命令规格。
pub fn build_terminal_launch_spec(
    driver: &DriverProbeStatus,
    session: &AgentSessionRecord,
    ctx: &CfCardContext,
    settings_path: &Path,
    mcp_path: &Path,
) -> Value {
    let exe = driver
        .resolved_path
        .clone()
        .unwrap_or_else(|| driver.manifest.executable.clone());
    let mut args: Vec<String> = Vec::new();

    match driver.manifest.id.as_str() {
        "antigravity" => {
            args.push("--settings".into());
            args.push(settings_path.to_string_lossy().into_owned());
            args.push("--add-dir".into());
            args.push(ctx.cards_root.to_string_lossy().into_owned());
            if session.permission_profile == PermissionProfile::SafeTune {
                args.push("--sandbox".into());
            }
            if let Some(ref native_id) = session.native_session_id {
                args.push("--resume".into());
                args.push(native_id.clone());
            } else {
                args.push("-i".into());
                args.push(format!(
                    "请先调用 cf_desk_overview 确认当前 CartridgeFlow 卡带「{}」（{}）的三档自由度、插槽与最近试跑，并遵循 CF 工程纪律协助我迭代。",
                    ctx.card_title, ctx.card_id
                ));
            }
        }
        "claude-code" => {
            args.push("--mcp-config".into());
            args.push(mcp_path.to_string_lossy().into_owned());
            args.push("--add-dir".into());
            args.push(ctx.cards_root.to_string_lossy().into_owned());
            if session.permission_profile == PermissionProfile::SafeTune {
                args.push("--permission-mode".into());
                args.push("plan".into());
            }
            if let Some(ref native_id) = session.native_session_id {
                args.push("--resume".into());
                args.push(native_id.clone());
            }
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
            if let Some(ref native_id) = session.native_session_id {
                args.push("resume".into());
                args.push(native_id.clone());
            }
        }
        _ => {
            args.extend(driver.manifest.pty_args.clone());
            if let (Some(flag), Some(native_id)) = (&driver.manifest.resume_flag, &session.native_session_id) {
                args.push(flag.clone());
                args.push(native_id.clone());
            }
        }
    }

    let command_line = std::iter::once(quote_shell_arg(&exe))
        .chain(args.iter().map(|a| quote_shell_arg(a)))
        .collect::<Vec<_>>()
        .join(" ");

    json!({
        "driver_id": driver.manifest.id,
        "driver_name": driver.manifest.name,
        "executable": exe,
        "args": args,
        "cwd": ctx.cards_root.to_string_lossy(),
        "settings_path": settings_path.to_string_lossy(),
        "mcp_config_path": mcp_path.to_string_lossy(),
        "command_line": command_line,
        "resuming": session.native_session_id.is_some(),
        "native_session_id": session.native_session_id,
    })
}

pub(super) fn quote_shell_arg(s: &str) -> String {
    if s.is_empty() || s.chars().any(|c| c.is_whitespace() || "\"'&|<>^$".contains(c)) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        s.to_owned()
    }
}

/// 一键弹出已装载 CF 零污染特调的原生系统终端窗口（Windows PowerShell / Linux 终端）。
pub fn spawn_external_terminal(spec: &Value) -> Result<(), String> {
    let exe = spec["executable"].as_str().ok_or("缺少可执行程序路径")?;
    let cwd = spec["cwd"].as_str().unwrap_or(".");
    let args: Vec<String> = spec["args"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();

    #[cfg(windows)]
    {
        let ps_escape = |s: &str| format!("'{}'", s.replace('\'', "''"));
        let mut invoke = format!("& {}", ps_escape(exe));
        for a in &args {
            invoke.push(' ');
            invoke.push_str(&ps_escape(a));
        }
        let script = format!("Set-Location -LiteralPath {}; {}", ps_escape(cwd), invoke);
        std::process::Command::new("cmd.exe")
            .args([
                "/C",
                "start",
                "CartridgeFlow Agent CLI",
                "powershell.exe",
                "-NoExit",
                "-Command",
                &script,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("弹出外置终端失败：{e}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let cmdline = spec["command_line"].as_str().unwrap_or(exe);
        for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
            if super::drivers::resolve_executable_path(term, &[]).is_some() {
                let mut c = std::process::Command::new(term);
                c.current_dir(cwd);
                if term == "gnome-terminal" {
                    c.args(["--", "bash", "-lc", &format!("{cmdline}; exec bash")]);
                } else {
                    c.args(["-e", "bash", "-lc", &format!("{cmdline}; exec bash")]);
                }
                c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                if c.spawn().is_ok() {
                    return Ok(());
                }
            }
        }
        Err("当前环境未检测到图形终端，请复制启动命令手动运行".into())
    }
}
