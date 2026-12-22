//! C3e 原生斜杠命令、会话配置与 ACP 挂载操作。

use super::*;

impl AgentHost {
    /// 列出当前驱动与活跃会话的全部可用斜杠命令（宿主控制命令 + ACP 推送的原生 Agent 命令）及实时元数据。
    pub async fn list_commands_and_meta(
        &self,
        session_id: Option<&str>,
        driver_id: &str,
    ) -> Result<Value, String> {
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("未找到驱动 `{driver_id}`"))?;
        let live_meta = if let Some(sid) = session_id {
            let map = self.inner.live_acp.lock().await;
            map.get(sid).map(|l| l.meta_snapshot())
        } else {
            None
        };
        let acp_logout = live_meta
            .as_ref()
            .and_then(|m| m["supports_logout"].as_bool())
            .unwrap_or(false);
        let host_commands = actual::host_slash_commands(&driver, acp_logout);
        let agent_commands: Vec<Value> = live_meta
            .as_ref()
            .and_then(|m| m["available_commands"].as_array())
            .map(|arr| {
                arr.iter()
                    .map(|c| {
                        json!({
                            "name": c["name"].as_str().unwrap_or(""),
                            "scope": "agent",
                            "icon": "⚡",
                            "description": c["description"].as_str().unwrap_or("驱动原生 Agent 斜杠命令"),
                            "takes_arg": true,
                            "supported": true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(json!({
            "ok": true,
            "driver_id": driver.manifest.id,
            "driver_name": driver.manifest.name,
            "host_commands": host_commands,
            "agent_commands": agent_commands,
            "session_meta": live_meta,
        }))
    }

    /// 实时切换活跃 ACP 会话的模型、思考深度或执行模式（无需重启会话）。
    pub async fn set_session_config(
        &self,
        session_id: &str,
        kind: &str,
        config_id: Option<&str>,
        value: &str,
    ) -> Result<Value, String> {
        let live = self
            .inner
            .live_acp
            .lock()
            .await
            .get(session_id)
            .cloned()
            .ok_or_else(|| "当前会话未建立活跃 ACP 连接，请先发送一条消息或启动 ACP 会话后再切换".to_owned())?;
        let rpc_res = match kind {
            "model" => live.set_model(value).await?,
            "mode" => live.set_mode(value).await?,
            "config" => {
                let cid = config_id.ok_or("缺少 config_id")?;
                live.set_config_option(cid, value).await?
            }
            other => return Err(format!("不支持的配置项类型 `{other}`")),
        };
        let meta = live.meta_snapshot();
        let _ = self.inner.events_tx.send(AgentUiEvent::SessionMetaUpdated {
            session_id: session_id.to_owned(),
            meta: meta.clone(),
        });
        Ok(json!({
            "ok": true,
            "session_id": session_id,
            "kind": kind,
            "value": value,
            "result": rpc_res,
            "session_meta": meta,
        }))
    }

    /// 将驱动原生的历史会话（如 `agy` 的 `session/list` 中某条会话）接管并恢复进 CF 设计台。
    pub async fn attach_native_session(
        &self,
        ctx: CfCardContext,
        driver_id: &str,
        native_session_id: &str,
        profile: PermissionProfile,
        title: Option<&str>,
    ) -> Result<Value, String> {
        let native_trimmed = native_session_id.trim();
        if native_trimmed.is_empty() || native_trimmed.len() > 160 {
            return Err("原生会话 ID 不合法".into());
        }
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("未找到驱动 `{driver_id}`"))?;
        if !driver.available {
            return Err(format!("驱动 `{}` 当前不可用", driver.manifest.name));
        }

        // 若本卡带账本中已绑定过该原生会话，直接续接它；否则新建一条 CF 会话记录并接管恢复
        let existing_sid = {
            let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
            actual::load_sessions_index(&self.inner.runs_root)
                .sessions
                .into_iter()
                .find(|s| {
                    s.driver_id == driver_id
                        && s.native_session_id.as_deref() == Some(native_trimmed)
                })
                .map(|s| s.session_id)
        };
        if let Some(sid) = existing_sid {
            return self.resume_session(&sid, ctx).await;
        }

        let now = actual::now_epoch_secs();
        let session_id = actual::next_session_id();
        let rec = AgentSessionRecord {
            schema: actual::SESSION_SCHEMA.into(),
            session_id: session_id.clone(),
            card_id: ctx.card_id.clone(),
            branch_id: ctx.branch_name.clone(),
            driver_id: driver.manifest.id.clone(),
            permission_profile: profile,
            view_mode: if driver.supports_agent_ui { "agent".into() } else { "cli".into() },
            native_session_id: Some(native_trimmed.to_owned()),
            status: "starting".into(),
            title: title
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| format!("续接 · {}", s.chars().take(40).collect::<String>()))
                .unwrap_or_else(|| format!("续接 · {}", &native_trimmed[..native_trimmed.len().min(8)])),
            last_step_id: ctx.active_step_id.clone(),
            last_trial_id: None,
            last_error: None,
            handoff_from_session: None,
            last_user_message: None,
            session_kind: Some("conversation".into()),
            root_conversation_id: None,
            created_at_epoch: now,
            updated_at_epoch: now,
            message_count: 0,
        };
        self.upsert_session_record(&rec, true)?;
        self.resume_session(&session_id, ctx).await
    }

    /// 本地拦截并执行宿主级 `/` 斜杠命令（/usage /sessions /model /mode /login /logout /status /clear /help /resume），
    /// 零 LLM Token 消耗，返回可直接渲染为交互卡片的结构化结果。
    pub async fn exec_slash_command(
        &self,
        session_id: Option<&str>,
        driver_id: &str,
        raw_command: &str,
        ctx: CfCardContext,
        spawn_window: bool,
    ) -> Result<Value, String> {
        let Some((cmd_name, arg)) = actual::parse_slash_input(raw_command) else {
            return Err("请输入以 `/` 开头的有效命令（例如 `/usage`、`/sessions`、`/login`、`/logout`、`/model`）".into());
        };
        let driver = actual::find_driver(&self.inner.runs_root, driver_id)
            .ok_or_else(|| format!("未找到驱动 `{driver_id}`"))?;
        let live = if let Some(sid) = session_id {
            self.inner.live_acp.lock().await.get(sid).cloned()
        } else {
            None
        };
        let live_meta = live.as_ref().map(|l| l.meta_snapshot());

        // 若不是宿主命令，通知前端应作为驱动原生 Agent 命令走正常对话流
        if !actual::is_host_slash_command(&cmd_name) {
            return Ok(json!({
                "ok": true,
                "handled": false,
                "forward_to_agent": true,
                "command": cmd_name,
                "arg": arg,
            }));
        }

        let now = actual::now_epoch_secs();
        let (summary_text, rich_card, session_action) = match cmd_name.as_str() {
            "usage" | "quota" => {
                let mut tier_name = live_meta
                    .as_ref()
                    .and_then(|m| m["tier_name"].as_str())
                    .map(str::to_owned);
                let context_used = live_meta
                    .as_ref()
                    .and_then(|m| m["context_used"].as_u64())
                    .unwrap_or(0);
                let context_size = live_meta
                    .as_ref()
                    .and_then(|m| m["context_size"].as_u64())
                    .unwrap_or(0);

                if !driver.manifest.usage_args.is_empty() && driver.available {
                    match actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.usage_args,
                        &ctx.cards_root,
                        20,
                    )
                    .await
                    {
                        Ok((raw_text, parsed_json)) => {
                            let groups = parsed_json
                                .as_ref()
                                .and_then(|v| v.pointer("/command/data/groups"))
                                .and_then(Value::as_array)
                                .cloned()
                                .unwrap_or_default();
                            let desc = parsed_json
                                .as_ref()
                                .and_then(|v| v.pointer("/command/data/description"))
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned();
                            if tier_name.is_none() && driver.manifest.id == "antigravity" {
                                tier_name = Some("Google Antigravity 订阅账号".into());
                            }
                            let card = json!({
                                "kind": "usage_card",
                                "driver_id": driver.manifest.id,
                                "driver_name": driver.manifest.name,
                                "tier_name": tier_name,
                                "description": desc,
                                "groups": groups,
                                "raw_text": parsed_json.as_ref().and_then(|v| v["response"].as_str()).unwrap_or(&raw_text),
                                "context_used": context_used,
                                "context_size": context_size,
                                "can_login": !driver.manifest.login_args.is_empty(),
                                "can_logout": !driver.manifest.logout_args.is_empty() || driver.manifest.kind == DriverKind::Acp,
                            });
                            let txt = format!("已获取 {} 官方实时订阅额度（零 Token 消耗）。", driver.manifest.name);
                            (txt, card, None)
                        }
                        Err(err) => {
                            let card = json!({
                                "kind": "usage_card",
                                "driver_id": driver.manifest.id,
                                "driver_name": driver.manifest.name,
                                "tier_name": tier_name,
                                "groups": [],
                                "error": err,
                                "context_used": context_used,
                                "context_size": context_size,
                                "can_login": !driver.manifest.login_args.is_empty(),
                                "can_logout": !driver.manifest.logout_args.is_empty() || driver.manifest.kind == DriverKind::Acp,
                            });
                            (format!("读取 {} 额度时返回提示（如未登录可点下方登入按钮）。", driver.manifest.name), card, None)
                        }
                    }
                } else {
                    let card = json!({
                        "kind": "usage_card",
                        "driver_id": driver.manifest.id,
                        "driver_name": driver.manifest.name,
                        "tier_name": tier_name,
                        "groups": [],
                        "note": format!("当前驱动 `{}` 未提供 CLI 额度查询接口；若已连接会话，下方显示当前上下文窗口占用。", driver.manifest.name),
                        "context_used": context_used,
                        "context_size": context_size,
                        "can_login": !driver.manifest.login_args.is_empty(),
                        "can_logout": !driver.manifest.logout_args.is_empty() || driver.manifest.kind == DriverKind::Acp,
                    });
                    (format!("已汇总 {} 当前上下文与账号状态。", driver.manifest.name), card, None)
                }
            }
            "sessions" | "resume" => {
                if cmd_name == "resume" && !arg.is_empty() {
                    let profile = session_id
                        .and_then(|sid| self.get_session_record(sid).ok())
                        .map(|r| r.permission_profile)
                        .unwrap_or_default();
                    let attached = self
                        .attach_native_session(ctx, driver_id, &arg, profile, None)
                        .await?;
                    return Ok(json!({
                        "ok": true,
                        "handled": true,
                        "command": "resume",
                        "session_replaced": true,
                        "attached": attached,
                    }));
                }

                let cf_sessions: Vec<Value> = {
                    let _g = self.inner.io_lock.lock().unwrap_or_else(|e| e.into_inner());
                    actual::load_sessions_index(&self.inner.runs_root)
                        .sessions
                        .into_iter()
                        .filter(|s| s.card_id == ctx.card_id)
                        .take(12)
                        .map(|s| serde_json::to_value(s).unwrap_or(Value::Null))
                        .collect()
                };

                let mut native_sessions: Vec<Value> = Vec::new();
                let mut native_source = "none";
                if let Some(ref l) = live {
                    if let Ok(list) = l.list_native_sessions(&ctx.cards_root).await {
                        native_sessions = list.into_iter().take(15).collect();
                        native_source = "acp_session_list";
                    }
                }
                if native_sessions.is_empty() && !driver.manifest.list_sessions_args.is_empty() && driver.available {
                    if let Ok((raw_txt, parsed)) = actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.list_sessions_args,
                        &ctx.cards_root,
                        15,
                    )
                    .await
                    {
                        if let Some(arr) = parsed.as_ref().and_then(|v| v["sessions"].as_array()) {
                            native_sessions = arr.iter().take(15).cloned().collect();
                        } else {
                            native_sessions = actual::parse_conversations_list_text(&raw_txt)
                                .into_iter()
                                .take(15)
                                .collect();
                        }
                        native_source = "cli_list";
                    }
                }

                let card = json!({
                    "kind": "sessions_card",
                    "driver_id": driver.manifest.id,
                    "driver_name": driver.manifest.name,
                    "active_session_id": session_id,
                    "cf_sessions": cf_sessions,
                    "native_sessions": native_sessions,
                    "native_source": native_source,
                });
                let txt = format!(
                    "已拉取 {} 条本卡带会话与 {} 条 {} 原生历史会话，点任意一条即可一键续接。",
                    card["cf_sessions"].as_array().map(|a| a.len()).unwrap_or(0),
                    card["native_sessions"].as_array().map(|a| a.len()).unwrap_or(0),
                    driver.manifest.name
                );
                (txt, card, None)
            }
            "model" | "mode" => {
                if !arg.is_empty() {
                    let sid = session_id
                        .ok_or_else(|| "请先启动或发送一条消息建立 ACP 会话后再切换模型/模式".to_owned())?;
                    let res = self.set_session_config(sid, &cmd_name, None, &arg).await?;
                    let card = json!({
                        "kind": "config_card",
                        "focus": cmd_name,
                        "driver_name": driver.manifest.name,
                        "updated": { "kind": cmd_name, "value": arg },
                        "session_meta": res["session_meta"],
                    });
                    (format!("已将当前会话 {} 实时切换为 `{arg}`（无需重启）。", if cmd_name == "model" { "模型" } else { "执行模式" }), card, None)
                } else {
                    let card = json!({
                        "kind": "config_card",
                        "focus": cmd_name,
                        "driver_name": driver.manifest.name,
                        "session_id": session_id,
                        "session_meta": live_meta,
                        "note": if live_meta.is_none() { "尚未建立活跃 ACP 会话：先点「+ 新会话」或发一条消息即可拉取完整可用模型与思考档位列表。" } else { "" },
                    });
                    (format!("请选择要切换的{}（点击即刻热生效）。", if cmd_name == "model" { "模型或思考深度" } else { "执行模式" }), card, None)
                }
            }
            "login" => {
                if !driver.manifest.login_args.is_empty() && driver.available {
                    let launch = actual::spawn_driver_auth_terminal(
                        &driver,
                        &driver.manifest.login_args,
                        &ctx.cards_root,
                        spawn_window,
                    )?;
                    let card = json!({
                        "kind": "auth_card",
                        "action": "login",
                        "driver_id": driver.manifest.id,
                        "driver_name": driver.manifest.name,
                        "launched": launch["launched"],
                        "command_line": launch["command_line"],
                        "launch_error": launch["launch_error"],
                        "auth_methods": live_meta.as_ref().and_then(|m| m["auth_methods"].as_array()).cloned().unwrap_or_default(),
                    });
                    let txt = if launch["launched"].as_bool() == Some(true) {
                        format!("已为你弹出 {} 官方登录终端，请在浏览器中完成 Google/账号授权；授权完成后回这里点「/usage」即可刷新订阅额度。", driver.manifest.name)
                    } else {
                        format!("请在本机终端运行下方官方登录命令完成认证：{}", launch["command_line"].as_str().unwrap_or(""))
                    };
                    (txt, card, None)
                } else {
                    let card = json!({
                        "kind": "auth_card",
                        "action": "login",
                        "driver_id": driver.manifest.id,
                        "driver_name": driver.manifest.name,
                        "launched": false,
                        "note": format!("驱动 `{}` 未声明命令行登录方式；如为内置引擎请在右上角「⚙ 设置」填写 API Key。", driver.manifest.name),
                    });
                    ("当前驱动无需命令行 OAuth 登录。".into(), card, None)
                }
            }
            "logout" => {
                let mut logout_ok = false;
                let detail;
                if let Some(ref l) = live
                    && l.meta.lock().unwrap_or_else(|e| e.into_inner()).supports_logout
                {
                    match l.logout().await {
                        Ok(_) => {
                            logout_ok = true;
                            detail = format!("已通过 ACP 原生 `logout` RPC 登出 {} 账号。", driver.manifest.name);
                        }
                        Err(e) => detail = format!("ACP 登出返回错误：{e}"),
                    }
                } else if driver.manifest.kind == DriverKind::Acp && driver.available {
                    match actual::run_ephemeral_acp_logout(&driver, &ctx.cards_root).await {
                        Ok(_) => {
                            logout_ok = true;
                            detail = format!("已通过 ACP 原生 `logout` RPC 登出 {} 账号。", driver.manifest.name);
                        }
                        Err(e) => detail = format!("ACP 登出失败：{e}"),
                    }
                } else if !driver.manifest.logout_args.is_empty() && driver.available {
                    match actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.logout_args,
                        &ctx.cards_root,
                        15,
                    )
                    .await
                    {
                        Ok((out, _)) => {
                            logout_ok = true;
                            detail = if out.is_empty() {
                                format!("已执行 {} 登出命令。", driver.manifest.name)
                            } else {
                                out
                            };
                        }
                        Err(e) => detail = format!("登出失败：{e}"),
                    }
                } else {
                    detail = format!("当前驱动 `{}` 不支持账号登出。", driver.manifest.name);
                }

                if logout_ok && let Some(sid) = session_id {
                    self.stop_session(sid).await;
                }
                let card = json!({
                    "kind": "auth_card",
                    "action": "logout",
                    "driver_id": driver.manifest.id,
                    "driver_name": driver.manifest.name,
                    "ok": logout_ok,
                    "detail": detail,
                    "can_login": !driver.manifest.login_args.is_empty(),
                });
                (detail, card, if logout_ok { Some("stopped") } else { None })
            }
            "status" => {
                let mut auth_status_text = None;
                if !driver.manifest.auth_status_args.is_empty() && driver.available {
                    if let Ok((out, _)) = actual::run_driver_cli_utility(
                        &driver,
                        &driver.manifest.auth_status_args,
                        &ctx.cards_root,
                        10,
                    )
                    .await
                    {
                        auth_status_text = Some(out);
                    }
                }
                let rec = session_id.and_then(|sid| self.get_session_record(sid).ok());
                let card = json!({
                    "kind": "status_card",
                    "driver_id": driver.manifest.id,
                    "driver_name": driver.manifest.name,
                    "driver_kind": driver.manifest.kind,
                    "resolved_path": driver.resolved_path,
                    "session": rec,
                    "session_meta": live_meta,
                    "auth_status_text": auth_status_text,
                    "card_id": ctx.card_id,
                    "branch_name": ctx.branch_name,
                });
                (format!("当前驱动：{}（{}）。", driver.manifest.name, driver.status_hint), card, None)
            }
            "clear" | "new" => {
                let profile = session_id
                    .and_then(|sid| self.get_session_record(sid).ok())
                    .map(|r| r.permission_profile)
                    .unwrap_or_default();
                if let Some(sid) = session_id {
                    self.stop_session(sid).await;
                }
                let started = self
                    .start_session(ctx, driver_id, profile, None, None)
                    .await?;
                return Ok(json!({
                    "ok": true,
                    "handled": true,
                    "command": cmd_name,
                    "session_replaced": true,
                    "started": started,
                }));
            }
            _ => {
                let cmds = self.list_commands_and_meta(session_id, driver_id).await?;
                let card = json!({
                    "kind": "help_card",
                    "driver_name": driver.manifest.name,
                    "host_commands": cmds["host_commands"],
                    "agent_commands": cmds["agent_commands"],
                });
                ("以下为当前驱动支持的全部 `/` 斜杠命令，点击任意项即可直接触发：".into(), card, None)
            }
        };

        let msg = AgentMessageEntry {
            id: actual::next_message_id(),
            epoch: now,
            role: "system".into(),
            sender: format!("/{cmd_name} · {}", driver.manifest.name),
            driver_id: driver.manifest.id.clone(),
            text: summary_text,
            thinking: None,
            tool_call_id: None,
            tool_name: None,
            tool_status: None,
            tool_input: None,
            tool_output: None,
            tools: Vec::new(),
            step_id: None,
            trial_id: None,
            attachments: Vec::new(),
            rollback_ref: None,
            rich_card: Some(rich_card.clone()),
        };

        if let Some(sid) = session_id {
            let _ = actual::append_session_message(&self.inner.runs_root, sid, &msg, &is_safe_host_id);
        }

        Ok(json!({
            "ok": true,
            "handled": true,
            "command": cmd_name,
            "arg": arg,
            "message": msg,
            "rich_card": rich_card,
            "session_action": session_action,
            "session_meta": live_meta,
        }))
    }

    // ==================== 100% 完整状态检查点（对话全文 + 源码快照 + 原生 ACP 记忆） ====================

}
