#![allow(unused_imports)]
//! 作者台可插拔代理驱动与会话宿主（C3e）：驱动注册、ACP 流、斜杠命令、分支恢复与检查点时间旅行测试。

mod common;
use common::*;
use cartridgeflow_relay::{
    AuthorDesk, Bindings, CardStore, ClientDesk, DesktopHost, DesktopRole, RecordStore, RunManager,
    StewardAction, StewardPublicView, TraceCollector, ai_node,
    instance_policy::{BasePolicyBounds, PolicyOverrides, resolve_policy},
    instance_scheduler::{RecoveryDecision, evaluate_recovery},
    instance_steward::{diagnose_failure, diagnose_failure_with_attempts, validate_steward_action},
    instance_store::{InstanceStatus, InstanceStore, TriggerKind},
    package_inspect, package_prepare,
    records_vault::{CommitFence, PublishFailure},
    run_cleanup::{PostCleanupDecision, decide_post_cleanup},
    safe_fs, strict_json, validate_bytes,
};
use serde_json::{Map, Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

#[tokio::test]
async fn c3e_driver_registry_custom_sdk_handoff_and_zero_pollution_cli() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("c3e-drivers");
    let pkg = Path::new("examples/packages/print-quote");
    let inspected = package_inspect(pkg);
    assert_eq!(inspected["ok"], true);
    let digest = inspected["digest"].as_str().unwrap();

    let local_path = work.join("local.json");
    let prepared_dir = work.join("prepared");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "programs": { "python": {"command": bin, "args": ["--internal-quote-mcp"]} },
            "grants": { "printer": {"tools": ["quote_print"], "pass_env": []} },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(package_prepare(pkg, digest, &local_path, &prepared_dir)["ok"], true);

    let author = AuthorDesk::open(&prepared_dir.join("author.json")).unwrap();

    // 1. 列出内置预设驱动（仅 1 套内置默认兜底 + 主流外部 CLI）
    let drv_res = author
        .handle_request("author", json!({"op": "agent_drivers_list"}))
        .await
        .unwrap();
    assert_eq!(drv_res["ok"], true);
    let drivers = drv_res["drivers"].as_array().unwrap();
    assert!(drivers.iter().any(|d| d["manifest"]["id"] == "cf-builtin" && d["available"] == true));
    assert!(drivers.iter().any(|d| d["manifest"]["id"] == "antigravity"));
    assert!(drivers.iter().any(|d| d["manifest"]["id"] == "claude-code"));
    assert!(drivers.iter().any(|d| d["manifest"]["id"] == "codex"));

    // 2. 非法驱动 ID（目录穿越、Windows 设备名、覆盖内置默认）均被安全门禁拦截
    for bad_id in ["../evil", "CON", "cf-builtin"] {
        let bad = author
            .handle_request(
                "author",
                json!({
                    "op": "agent_driver_save_custom",
                    "driver": {
                        "schema": "relay.agent-driver/1",
                        "id": bad_id,
                        "name": "Bad Driver",
                        "vendor": "Test",
                        "description": "bad",
                        "kind": "acp",
                        "executable": "python"
                    }
                }),
            )
            .await
            .unwrap();
        assert_eq!(bad["ok"], false, "bad_id={bad_id} must be rejected: {bad}");
    }

    // 3. 启动 cf-builtin 默认会话，发送带拾取上下文的消息并切换权限档位
    let started = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "print-quote",
                "driver_id": "cf-builtin",
                "permission_profile": "card_dev",
                "active_step_id": "quote"
            }),
        )
        .await
        .unwrap();
    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(started["cf_index"]["schema"], "relay.cf-agent-index/1");
    assert_eq!(started["cf_index"]["card_id"], "print-quote");
    let sid = started["session"]["session_id"].as_str().unwrap().to_owned();

    let perm = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_set_permission",
                "session_id": sid,
                "permission_profile": "safe_tune"
            }),
        )
        .await
        .unwrap();
    assert_eq!(perm["ok"], true);
    assert_eq!(perm["session"]["permission_profile"], "safe_tune");

    let sent = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": sid,
                "text": "帮我检查报价步骤契约",
                "picked_context": {"type": "步骤节点", "label": "quote", "json": "{\"id\":\"quote\"}"}
            }),
        )
        .await
        .unwrap();
    assert_eq!(sent["ok"], true, "{sent}");
    assert!(sent["message"]["text"].as_str().unwrap().contains("print-quote")
        || sent["message"]["text"].as_str().unwrap().contains("报价")
        || sent["message"]["text"].as_str().unwrap().contains("离线兜底"));

    // 验证会话账本落在 <runs_root>-sessions/，与 R3a author-runs/ 物理隔离
    assert!(prepared_dir.join("author-runs-sessions").join("sessions.json").is_file());
    assert!(!prepared_dir.join("author-runs").join("sessions.json").exists());

    // 4. 验证零污染外弹 CLI 启动规格生成（绝不改写用户全局配置）
    let cli = author
        .handle_request(
            "author",
            json!({
                "op": "agent_terminal_launch",
                "card_id": "print-quote",
                "driver_id": "antigravity",
                "permission_profile": "safe_tune",
                "spawn_window": false
            }),
        )
        .await
        .unwrap();
    assert_eq!(cli["ok"], true, "{cli}");
    assert_eq!(cli["launched"], false);
    let settings_file = Path::new(cli["terminal_spec"]["settings_path"].as_str().unwrap());
    assert!(settings_file.is_file());
    let settings_raw = fs::read_to_string(settings_file).unwrap();
    assert!(settings_raw.contains("cartridgeflow-author"));
    assert!(settings_raw.contains("author-mcp"));
    assert!(cli["terminal_spec"]["command_line"].as_str().unwrap().contains("--settings"));
    assert!(cli["terminal_spec"]["command_line"].as_str().unwrap().contains("--sandbox"));

    assert!(author.shutdown().await);
}

#[tokio::test]
async fn c3e_acp_end_to_end_streaming_image_permission_fork_and_resume() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("c3e-acp-e2e");
    let pkg = Path::new("examples/packages/print-quote");
    let inspected = package_inspect(pkg);
    assert_eq!(inspected["ok"], true);
    let digest = inspected["digest"].as_str().unwrap();

    let local_path = work.join("local.json");
    let prepared_dir = work.join("prepared");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "programs": { "python": {"command": bin, "args": ["--internal-quote-mcp"]} },
            "grants": { "printer": {"tools": ["quote_print"], "pass_env": []} },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(package_prepare(pkg, digest, &local_path, &prepared_dir)["ok"], true);

    // 写入自包含离线 Mock ACP v1 stdio 服务端（模拟 agy acp 全部核心能力）
    let mock_acp = work.join("mock_acp.py");
    fs::write(
        &mock_acp,
        r#"import json, sys

def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()

session_meta = {}
seq = 0

for raw in sys.stdin:
    line = raw.strip()
    if not line:
        continue
    msg = json.loads(line)
    rid = msg.get("id")
    method = msg.get("method")
    params = msg.get("params") or {}

    if method == "initialize":
        send({
            "jsonrpc": "2.0",
            "id": rid,
            "result": {
                "protocolVersion": 1,
                "agentCapabilities": {
                    "loadSession": True,
                    "promptCapabilities": {"image": True, "embeddedContext": True},
                    "sessionCapabilities": {"resume": {}, "load": {}, "fork": {}, "list": {}}
                },
                "agentInfo": {"name": "Mock ACP Server", "version": "1.0.0"}
            }
        })
    elif method == "session/new":
        seq += 1
        sid = f"acp-native-{seq}"
        mcp_names = [m.get("name") for m in (params.get("mcpServers") or [])]
        append_prompt = (((params.get("_meta") or {}).get("antigravity") or {}).get("systemPrompt") or {}).get("append", "")
        session_meta[sid] = {"mcp_names": mcp_names, "has_index": "relay.cf-agent-index/1" in append_prompt}
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": sid}})
    elif method in ("session/resume", "session/load"):
        sid = params.get("sessionId", "acp-resumed")
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": sid, "resumed": True}})
    elif method == "session/fork":
        seq += 1
        sid = f"acp-forked-{seq}"
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": sid}})
    elif method == "session/fork":
        st = load_state()
        src_sid = params.get("sessionId", "")
        src = st["sessions"].get(src_sid) or {"append": "", "turns": []}
        st["seq"] += 1
        new_sid = f"native-br-fork-{st['seq']}"
        st["sessions"][new_sid] = {"append": src.get("append", ""), "resumed": False, "turns": list(src.get("turns", []))}
        save_state(st)
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": new_sid}})
    elif method == "session/prompt":
        sid = params.get("sessionId", "")
        blocks = params.get("prompt") or []
        has_image = any(b.get("type") == "image" and b.get("mimeType") == "image/png" and len(b.get("data", "")) > 8 for b in blocks)
        meta = session_meta.get(sid, {})

        # 1. 发送流式思考块与工具调用事件
        send({"jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": sid,
            "update": {"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "先核对 CF 索引与附带截图"}}
        }})
        send({"jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": sid,
            "update": {"sessionUpdate": "tool_call", "toolCallId": "tc-1", "title": "cf_step_trial", "kind": "mcp", "status": "completed"}
        }})

        # 2. 发起交互式权限确认请求并等待宿主答复
        send({"jsonrpc": "2.0", "id": 9001, "method": "session/request_permission", "params": {
            "sessionId": sid,
            "toolCall": {"title": "写入模板插槽", "name": "cf_slot_upsert"},
            "options": [
                {"optionId": "allow_once", "name": "允许本次", "kind": "allow_once"},
                {"optionId": "reject_once", "name": "拒绝", "kind": "reject_once"}
            ]
        }})
        perm_line = sys.stdin.readline().strip()
        perm_resp = json.loads(perm_line) if perm_line else {}
        chosen = ((perm_resp.get("result") or {}).get("outcome") or {}).get("optionId", "none")

        reply = f"ACP_OK mcp={meta.get('mcp_names')} index={meta.get('has_index')} image={has_image} perm={chosen}"
        send({"jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": sid,
            "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": reply}}
        }})
        send({"jsonrpc": "2.0", "id": rid, "result": {"stopReason": "end_turn"}})
"#,
    )
    .unwrap();

    // 写入一张最小合法 PNG 用于测试原生图片直传
    let png_path = work.join("ref_frame.png");
    let png_bytes: [u8; 33] = [
        0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a,
        0x00, 0x00, 0x00, 0x0d, b'I', b'H', b'D', b'R',
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
        0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xde,
    ];
    fs::write(&png_path, png_bytes).unwrap();

    let python_exe = if cfg!(windows) { "python" } else { "python3" };
    let author = AuthorDesk::open(&prepared_dir.join("author.json")).unwrap();
    let mut rx = author.subscribe_agent_events();

    // 1. 通过开放 Driver SDK 注册自定义 ACP 驱动
    let saved = author
        .handle_request(
            "author",
            json!({
                "op": "agent_driver_save_custom",
                "driver": {
                    "schema": "relay.agent-driver/1",
                    "id": "mock_acp",
                    "name": "Mock ACP Agent",
                    "vendor": "Test",
                    "description": "离线验证 ACP v1 双向流与权限审批",
                    "kind": "acp",
                    "executable": python_exe,
                    "acp_args": ["-u", mock_acp.to_string_lossy()],
                    "mcp_injection": "acp_native",
                    "system_prompt_mode": "acp_meta_append",
                    "supports_resume": true,
                    "supports_fork": true,
                    "supports_image": true,
                    "supports_terminal": true
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(saved["ok"], true, "{saved}");

    // 2. 启动 ACP 会话
    let started = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "print-quote",
                "driver_id": "mock_acp",
                "permission_profile": "card_dev",
                "active_step_id": "quote"
            }),
        )
        .await
        .unwrap();
    assert_eq!(started["ok"], true, "{started}");
    let sid = started["session"]["session_id"].as_str().unwrap().to_owned();
    let native_id = started["session"]["native_session_id"].as_str().unwrap().to_owned();
    assert_eq!(native_id, "acp-native-1");

    // 3. 并发监听实时流事件并在收到 PermissionRequested 时批准，验证思考/工具/图片/审批全链路
    let author_for_perm = author.clone();
    let sid_for_perm = sid.clone();
    let collector = tokio::spawn(async move {
        let mut saw_thinking = false;
        let mut saw_tool = false;
        let mut saw_perm = false;
        let mut saw_done = false;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            match tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv()).await {
                Ok(Ok(ev)) => match ev {
                    cartridgeflow_relay::AgentUiEvent::MessageDelta { channel, .. } if channel == "thinking" => {
                        saw_thinking = true;
                    }
                    cartridgeflow_relay::AgentUiEvent::ToolCallUpdate { title, .. } if title == "cf_step_trial" => {
                        saw_tool = true;
                    }
                    cartridgeflow_relay::AgentUiEvent::PermissionRequested { request_id, .. } => {
                        saw_perm = true;
                        let r = author_for_perm
                            .handle_request(
                                "author",
                                json!({
                                    "op": "agent_permission_reply",
                                    "session_id": sid_for_perm,
                                    "request_id": request_id,
                                    "option_id": "allow_once"
                                }),
                            )
                            .await
                            .unwrap();
                        assert_eq!(r["resolved"], true);
                    }
                    cartridgeflow_relay::AgentUiEvent::TurnCompleted { .. } => {
                        saw_done = true;
                        break;
                    }
                    _ => {}
                },
                _ => break,
            }
        }
        (saw_thinking, saw_tool, saw_perm, saw_done)
    });

    let prompt_res = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": sid,
                "text": "请按参考图微调版式",
                "attachments": [{"path": png_path.to_string_lossy(), "label": "ref_frame.png"}]
            }),
        )
        .await
        .unwrap();
    assert_eq!(prompt_res["ok"], true, "{prompt_res}");
    let reply_text = prompt_res["message"]["text"].as_str().unwrap();
    assert!(reply_text.contains("cartridgeflow-author"), "expected auto-mounted author-mcp: {reply_text}");
    assert!(reply_text.contains("index=True"), "expected CF 1-hop JSON index in systemPrompt.append: {reply_text}");
    assert!(reply_text.contains("image=True"), "expected native PNG Base64 image block: {reply_text}");
    assert!(reply_text.contains("perm=allow_once"), "expected interactive permission approval: {reply_text}");
    assert_eq!(prompt_res["message"]["thinking"].as_str().unwrap(), "先核对 CF 索引与附带截图");
    assert_eq!(prompt_res["message"]["tools"].as_array().unwrap().len(), 1);
    assert_eq!(prompt_res["message"]["tools"][0]["title"], "cf_step_trial");
    assert_eq!(prompt_res["checkpoint"]["seq"], 1);
    assert_eq!(prompt_res["checkpoint"]["native_session_id"], "acp-forked-2");

    let (saw_thinking, saw_tool, saw_perm, saw_done) = collector.await.unwrap();
    assert!(saw_thinking && saw_tool && saw_perm && saw_done);

    // 4. 原生 ACP session/fork 分支分叉
    let forked = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_fork",
                "card_id": "print-quote",
                "session_id": sid,
                "branch_id": "exp-visual"
            }),
        )
        .await
        .unwrap();
    assert_eq!(forked["ok"], true, "{forked}");
    assert_eq!(forked["session"]["branch_id"], "exp-visual");
    assert!(
        forked["session"]["native_session_id"]
            .as_str()
            .unwrap()
            .starts_with("acp-forked-")
    );

    // 5. 模拟断线/停止后一键断点续接（session/resume）
    let stopped = author
        .handle_request("author", json!({"op": "agent_session_stop", "session_id": sid}))
        .await
        .unwrap();
    assert_eq!(stopped["ok"], true);
    let resumed = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_resume",
                "card_id": "print-quote",
                "session_id": sid
            }),
        )
        .await
        .unwrap();
    assert_eq!(resumed["ok"], true, "{resumed}");
    assert_eq!(resumed["session"]["native_session_id"], native_id);
    assert!(resumed["messages"].as_array().unwrap().len() >= 3);

    // 6. 跨引擎切换（mock_acp -> cf-builtin）自动带入交接单
    let switched = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_switch_driver",
                "card_id": "print-quote",
                "from_session_id": sid,
                "driver_id": "cf-builtin",
                "permission_profile": "card_dev"
            }),
        )
        .await
        .unwrap();
    assert_eq!(switched["ok"], true, "{switched}");
    assert_eq!(switched["session"]["driver_id"], "cf-builtin");
    assert_eq!(switched["session"]["handoff_from_session"], sid);
    assert!(switched["messages"][0]["text"].as_str().unwrap().contains("跨引擎交接单"));

    assert!(author.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn c3e_slash_commands_quota_sessions_model_config_and_acp_auth() {
    let work = TempGuard::new("c3e-slash-acp");
    let cfg_path = rolling_fixture_config(work.path());
    let author_cfg = cfg_path.parent().unwrap().join("author.json");

    // 编写模拟驱动脚本：既支持 ACP v1（含 tier / models / modes / configOptions / available_commands_update / usage_update / session/list / set_model / set_mode / set_config_option / logout），
    // 也支持 CLI 子命令 `usage --json`，用于验证零 Token 本地斜杠拦截。
    let mock_cli = work.path().join("mock_agy_slash.py");
    fs::write(
        &mock_cli,
        r#"import json, sys

if len(sys.argv) >= 2 and sys.argv[1] == "usage":
    print(json.dumps({
        "status": "SUCCESS",
        "response": "Gemini Models\tWeekly\t96%",
        "command": {
            "name": "usage",
            "data": {
                "groups": [
                    {
                        "name": "Gemini Models",
                        "buckets": [
                            {"id": "gemini-weekly", "name": "Weekly Limit Remaining", "remaining_fraction": 0.96, "description": "Refreshes in 3 days"}
                        ]
                    }
                ]
            }
        }
    }))
    sys.exit(0)

def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()

current_model = "gemini-4-neon-high"
current_mode = "default"
prompt_count = 0

for raw in sys.stdin:
    raw = raw.strip()
    if not raw:
        continue
    msg = json.loads(raw)
    mid = msg.get("id")
    method = msg.get("method")
    params = msg.get("params", {})
    if method == "initialize":
        send({
            "jsonrpc": "2.0", "id": mid,
            "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "Mock AGY ACP", "version": "1.5.25"},
                "agentCapabilities": {
                    "promptCapabilities": {"image": True},
                    "sessionCapabilities": {"resume": {}, "fork": {}, "list": {}},
                    "auth": {"logout": {}}
                },
                "authMethods": [{"id": "oauth-personal", "name": "Log in with Google"}]
            }
        })
    elif method in ("session/new", "session/resume", "session/load"):
        sid = params.get("sessionId") or "native-sess-1"
        send({
            "jsonrpc": "2.0", "id": mid,
            "result": {
                "sessionId": sid,
                "models": {
                    "currentModelId": current_model,
                    "availableModels": [
                        {"modelId": "gemini-4-neon-high", "name": "Gemini 4 Neon (High)"},
                        {"modelId": "claude-opus-5-5-high", "name": "Claude Opus 5.5 (High)"}
                    ]
                },
                "modes": {
                    "currentModeId": current_mode,
                    "availableModes": [
                        {"id": "default", "name": "Default"},
                        {"id": "plan", "name": "Plan"}
                    ]
                },
                "configOptions": [
                    {
                        "id": "thought_level",
                        "name": "Thinking Level",
                        "currentValue": "high",
                        "options": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]
                    }
                ],
                "_meta": {"antigravity": {"tier": {"name": "Google AI Ultra", "id": "g1-ultra-tier"}}}
            }
        })
        send({
            "jsonrpc": "2.0", "method": "session/update",
            "params": {
                "sessionId": sid,
                "update": {
                    "sessionUpdate": "available_commands_update",
                    "availableCommands": [
                        {"name": "plan", "description": "Plan before coding"},
                        {"name": "compact", "description": "Compact history"}
                    ]
                }
            }
        })
        send({
            "jsonrpc": "2.0", "method": "session/update",
            "params": {"sessionId": sid, "update": {"sessionUpdate": "usage_update", "used": 12345, "size": 1048576}}
        })
    elif method == "session/list":
        send({
            "jsonrpc": "2.0", "id": mid,
            "result": {
                "sessions": [
                    {"sessionId": "native-hist-99", "title": "上次历史调优会话", "updatedAt": "2026-12-09T01:00:00Z"}
                ]
            }
        })
    elif method == "session/set_model":
        current_model = params.get("modelId", current_model)
        send({"jsonrpc": "2.0", "id": mid, "result": {}})
    elif method == "session/set_mode":
        current_mode = params.get("modeId", current_mode)
        send({"jsonrpc": "2.0", "id": mid, "result": {}})
    elif method == "session/set_config_option":
        send({"jsonrpc": "2.0", "id": mid, "result": {"configOptions": [{"id": "thought_level", "currentValue": params.get("value")}]}})
    elif method == "logout":
        send({"jsonrpc": "2.0", "id": mid, "result": {"loggedOut": True}})
    elif method == "session/fork":
        st = load_state()
        src_sid = params.get("sessionId", "")
        src = st["sessions"].get(src_sid) or {"append": "", "turns": []}
        st["seq"] += 1
        new_sid = f"native-br-fork-{st['seq']}"
        st["sessions"][new_sid] = {"append": src.get("append", ""), "resumed": False, "turns": list(src.get("turns", []))}
        save_state(st)
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": new_sid}})
    elif method == "session/prompt":
        prompt_count += 1
        send({
            "jsonrpc": "2.0", "method": "session/update",
            "params": {
                "sessionId": params.get("sessionId"),
                "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": f"LLM_PROMPT_COUNT={prompt_count}"}}
            }
        })
        send({"jsonrpc": "2.0", "id": mid, "result": {"stopReason": "end_turn"}})
"#,
    )
    .unwrap();

    let author = AuthorDesk::open(&author_cfg).unwrap();
    let reg = author
        .handle_request(
            "author",
            json!({
                "op": "agent_driver_save_custom",
                "driver": {
                    "schema": "relay.agent-driver/1",
                    "id": "mock_agy_slash",
                    "name": "Mock AGY Slash",
                    "vendor": "Test",
                    "description": "mock acp + slash driver",
                    "kind": "acp",
                    "executable": "python",
                    "acp_args": ["-u", mock_cli.to_string_lossy()],
                    "usage_args": ["-u", mock_cli.to_string_lossy(), "usage", "--json"],
                    "login_args": ["-u", mock_cli.to_string_lossy(), "acp", "--login"],
                    "supports_resume": true,
                    "supports_fork": true,
                    "supports_image": true,
                    "supports_terminal": true
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(reg["ok"], true, "{reg}");

    // 1. 启动 ACP 会话：验证 tier / models / modes / configOptions 立即回传
    let started = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "print-quote",
                "driver_id": "mock_agy_slash",
                "permission_profile": "card_dev"
            }),
        )
        .await
        .unwrap();
    assert_eq!(started["ok"], true, "{started}");
    let sid = started["session"]["session_id"].as_str().unwrap().to_owned();
    assert_eq!(started["session_meta"]["tier_name"], "Google AI Ultra");
    assert_eq!(started["session_meta"]["current_model_id"], "gemini-4-neon-high");

    // 稍等后台读取到 available_commands_update + usage_update
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    let cmds = author
        .handle_request(
            "author",
            json!({"op": "agent_commands_list", "driver_id": "mock_agy_slash", "session_id": sid}),
        )
        .await
        .unwrap();
    assert_eq!(cmds["ok"], true);
    assert!(cmds["host_commands"].as_array().unwrap().iter().any(|c| c["name"] == "usage"));
    assert!(cmds["agent_commands"].as_array().unwrap().iter().any(|c| c["name"] == "plan"));
    assert_eq!(cmds["session_meta"]["context_used"], 12345);

    // 2. 执行 `/usage`（经 agent_prompt_send 兜底拦截）：绝不发给 LLM，直接返回结构化配额卡片！
    let usage_res = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": sid,
                "text": "/usage"
            }),
        )
        .await
        .unwrap();
    assert_eq!(usage_res["ok"], true, "{usage_res}");
    assert_eq!(usage_res["handled"], true);
    assert_eq!(usage_res["rich_card"]["kind"], "usage_card");
    assert_eq!(usage_res["rich_card"]["tier_name"], "Google AI Ultra");
    assert_eq!(usage_res["rich_card"]["groups"][0]["name"], "Gemini Models");

    // 3. 驱动原生 Agent 命令 `/plan` 经 agent_slash_exec 返回 forward_to_agent=true，绝不误拦
    let plan_chk = author
        .handle_request(
            "author",
            json!({
                "op": "agent_slash_exec",
                "card_id": "print-quote",
                "driver_id": "mock_agy_slash",
                "session_id": sid,
                "command": "/plan 优化步骤"
            }),
        )
        .await
        .unwrap();
    assert_eq!(plan_chk["forward_to_agent"], true, "{plan_chk}");

    // 4. `/sessions` 拉取原生 ACP session/list + 一键接管原生历史会话
    let sess_res = author
        .handle_request(
            "author",
            json!({
                "op": "agent_slash_exec",
                "card_id": "print-quote",
                "driver_id": "mock_agy_slash",
                "session_id": sid,
                "command": "/sessions"
            }),
        )
        .await
        .unwrap();
    assert_eq!(sess_res["rich_card"]["kind"], "sessions_card");
    assert_eq!(sess_res["rich_card"]["native_sessions"][0]["sessionId"], "native-hist-99");

    // 5. 实时切模型 / 模式 / 思考深度
    let set_m = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_set_config",
                "session_id": sid,
                "kind": "model",
                "value": "claude-opus-5-5-high"
            }),
        )
        .await
        .unwrap();
    assert_eq!(set_m["ok"], true, "{set_m}");
    assert_eq!(set_m["session_meta"]["current_model_id"], "claude-opus-5-5-high");

    let set_mode = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_set_config",
                "session_id": sid,
                "kind": "mode",
                "value": "plan"
            }),
        )
        .await
        .unwrap();
    assert_eq!(set_mode["ok"], true);
    assert_eq!(set_mode["session_meta"]["current_mode_id"], "plan");

    // 6. `/login`（测试模式下不弹真实窗口）与 `/logout`（走 ACP 原生 logout RPC 并安全断开会话）
    let login_res = author
        .handle_request(
            "author",
            json!({
                "op": "agent_slash_exec",
                "card_id": "print-quote",
                "driver_id": "mock_agy_slash",
                "session_id": sid,
                "command": "/login",
                "spawn_window": false
            }),
        )
        .await
        .unwrap();
    assert_eq!(login_res["rich_card"]["kind"], "auth_card");
    assert!(login_res["rich_card"]["command_line"].as_str().unwrap().contains("--login"));

    let logout_res = author
        .handle_request(
            "author",
            json!({
                "op": "agent_slash_exec",
                "card_id": "print-quote",
                "driver_id": "mock_agy_slash",
                "session_id": sid,
                "command": "/logout"
            }),
        )
        .await
        .unwrap();
    assert_eq!(logout_res["ok"], true, "{logout_res}");
    assert_eq!(logout_res["rich_card"]["kind"], "auth_card");
    assert_eq!(logout_res["rich_card"]["ok"], true);
    assert_eq!(logout_res["session_action"], "stopped");

    // 7. 接管原生历史会话 `native-hist-99`
    let attached = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_attach_native",
                "card_id": "print-quote",
                "driver_id": "mock_agy_slash",
                "native_session_id": "native-hist-99",
                "title": "上次历史调优会话"
            }),
        )
        .await
        .unwrap();
    assert_eq!(attached["ok"], true, "{attached}");
    assert_eq!(attached["session"]["native_session_id"], "native-hist-99");

    assert!(author.shutdown().await);
}

#[tokio::test]
async fn c3e_branch_switch_restores_ai_context_and_last_user_message() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("c3e-branch-context-switch");
    let pkg = Path::new("examples/packages/print-quote");
    let inspected = package_inspect(pkg);
    assert_eq!(inspected["ok"], true);
    let digest = inspected["digest"].as_str().unwrap();

    let local_path = work.join("local.json");
    let prepared_dir = work.join("prepared");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "programs": { "python": {"command": bin, "args": ["--internal-quote-mcp"]} },
            "grants": { "printer": {"tools": ["quote_print"], "pass_env": []} },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(package_prepare(pkg, digest, &local_path, &prepared_dir)["ok"], true);

    // 写入自包含离线 Mock ACP 服务端：记录每个会话收到的 systemPrompt.append（含交接单）与 resumed 标记，并在回复中回显
    let mock_acp = work.join("mock_branch_acp.py");
    fs::write(
        &mock_acp,
        r#"import json, os, sys

def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()

state_file = os.path.join(os.path.dirname(os.path.abspath(__file__)), "acp_state.json")
def load_state():
    if os.path.exists(state_file):
        with open(state_file, "r", encoding="utf-8") as f:
            return json.load(f)
    return {"seq": 0, "sessions": {}}

def save_state(st):
    with open(state_file, "w", encoding="utf-8") as f:
        json.dump(st, f, ensure_ascii=False)

for raw in sys.stdin:
    line = raw.strip()
    if not line:
        continue
    msg = json.loads(line)
    rid = msg.get("id")
    method = msg.get("method")
    params = msg.get("params") or {}

    if method == "initialize":
        send({
            "jsonrpc": "2.0",
            "id": rid,
            "result": {
                "protocolVersion": 1,
                "agentCapabilities": {
                    "loadSession": True,
                    "promptCapabilities": {"image": False, "embeddedContext": True},
                    "sessionCapabilities": {"resume": {}, "load": {}, "fork": {}}
                },
                "agentInfo": {"name": "Mock Branch ACP", "version": "1.0.0"}
            }
        })
    elif method == "session/new":
        st = load_state()
        st["seq"] += 1
        sid = f"native-br-{st['seq']}"
        append_prompt = (((params.get("_meta") or {}).get("antigravity") or {}).get("systemPrompt") or {}).get("append", "")
        st["sessions"][sid] = {"append": append_prompt, "resumed": False, "turns": []}
        save_state(st)
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": sid}})
    elif method in ("session/resume", "session/load"):
        st = load_state()
        sid = params.get("sessionId", "native-resumed")
        rec = st["sessions"].get(sid) or {"append": "", "turns": []}
        rec["resumed"] = True
        st["sessions"][sid] = rec
        save_state(st)
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": sid, "resumed": True}})
    elif method == "session/fork":
        st = load_state()
        src_sid = params.get("sessionId", "")
        src = st["sessions"].get(src_sid) or {"append": "", "turns": []}
        st["seq"] += 1
        new_sid = f"native-br-fork-{st['seq']}"
        st["sessions"][new_sid] = {"append": src.get("append", ""), "resumed": False, "turns": list(src.get("turns", []))}
        save_state(st)
        send({"jsonrpc": "2.0", "id": rid, "result": {"sessionId": new_sid}})
    elif method == "session/prompt":
        st = load_state()
        sid = params.get("sessionId", "")
        blocks = params.get("prompt") or []
        user_txt = " ".join(b.get("text", "") for b in blocks if b.get("type") == "text")
        rec = st["sessions"].get(sid) or {"append": "", "resumed": False, "turns": []}
        rec["turns"].append(user_txt)
        st["sessions"][sid] = rec
        save_state(st)
        reply = json.dumps({
            "native_sid": sid,
            "resumed": rec.get("resumed", False),
            "turns": rec.get("turns", []),
            "append_ctx": rec.get("append", "")
        }, ensure_ascii=False)
        send({"jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": sid,
            "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": reply}}
        }})
        send({"jsonrpc": "2.0", "id": rid, "result": {"stopReason": "end_turn"}})
"#,
    )
    .unwrap();

    let python_exe = if cfg!(windows) { "python" } else { "python3" };
    let author = AuthorDesk::open(&prepared_dir.join("author.json")).unwrap();

    let saved = author
        .handle_request(
            "author",
            json!({
                "op": "agent_driver_save_custom",
                "driver": {
                    "schema": "relay.agent-driver/1",
                    "id": "mock_branch_acp",
                    "name": "Mock Branch ACP",
                    "vendor": "Test",
                    "description": "验证分支切换时 AI 上下文精准隔离与恢复",
                    "kind": "acp",
                    "executable": python_exe,
                    "acp_args": ["-u", mock_acp.to_string_lossy()],
                    "mcp_injection": "acp_native",
                    "system_prompt_mode": "acp_meta_append",
                    "supports_resume": true,
                    "supports_fork": true,
                    "supports_image": false,
                    "supports_terminal": false
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(saved["ok"], true, "{saved}");

    // 1. 在主线 main 启动对话并发送第 1 条用户消息
    let started = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "print-quote",
                "driver_id": "mock_branch_acp",
                "permission_profile": "card_dev",
                "branch_id": "main",
                "branch_name": "main",
                "active_step_id": "quote"
            }),
        )
        .await
        .unwrap();
    assert_eq!(started["ok"], true, "{started}");
    let s1_id = started["session"]["session_id"].as_str().unwrap().to_owned();
    let s1_native = started["session"]["native_session_id"].as_str().unwrap().to_owned();

    let m1 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": s1_id,
                "branch_name": "main",
                "text": "主线需求：保持 6 条晨报"
            }),
        )
        .await
        .unwrap();
    assert_eq!(m1["ok"], true, "{m1}");
    assert_eq!(m1["session"]["last_user_message"], "主线需求：保持 6 条晨报");
    let cut_main = m1["message"]["id"].as_str().unwrap().to_owned();

    // 2. 在同一对话下推进到“深度改版”分支并发送第 2 条用户消息
    let m2 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": s1_id,
                "branch_name": "深度改版",
                "text": "实验分支需求：改成 12 条深度长文版"
            }),
        )
        .await
        .unwrap();
    assert_eq!(m2["ok"], true, "{m2}");
    assert_eq!(m2["session"]["last_user_message"], "实验分支需求：改成 12 条深度长文版");
    let cut_exp = m2["message"]["id"].as_str().unwrap().to_owned();

    // 3. 切回之前的 main 分支检查点：必须截断后续消息，并启动只含 main 历史的新 ACP 上下文
    let back_to_main = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_restore_branch",
                "card_id": "print-quote",
                "branch_id": "main",
                "branch_name": "main",
                "target_session_id": s1_id,
                "source_session_id": s1_id,
                "cutoff_message_id": cut_main,
                "branch_summary": "主线底稿（6 条晨报版本）",
                "active_step_id": "quote"
            }),
        )
        .await
        .unwrap();
    assert_eq!(back_to_main["ok"], true, "{back_to_main}");
    assert_eq!(back_to_main["switched"], true);
    assert_eq!(back_to_main["created_checkpoint_session"], true);
    assert_eq!(back_to_main["session"]["session_kind"], "branch_checkpoint");
    assert_eq!(back_to_main["session"]["root_conversation_id"], s1_id);
    assert_eq!(back_to_main["session"]["last_user_message"], "主线需求：保持 6 条晨报");

    let s_main_id = back_to_main["session"]["session_id"].as_str().unwrap().to_owned();
    let s_main_native = back_to_main["session"]["native_session_id"].as_str().unwrap().to_owned();
    assert_ne!(s_main_id, s1_id);
    assert_ne!(s_main_native, s1_native, "回切旧分支必须启用全新原生会话隔离未来分支上下文");

    let main_msgs_json = serde_json::to_string(&back_to_main["messages"]).unwrap();
    assert!(main_msgs_json.contains("主线需求：保持 6 条晨报"), "{main_msgs_json}");
    assert!(
        !main_msgs_json.contains("实验分支需求：改成 12 条深度长文版"),
        "切回旧分支后消息列表中不能残留未来分支消息：{main_msgs_json}"
    );

    // 4. 在回切后的 main 分支上继续向 AI 发问：验证真实 ACP 进程收到的上下文仅含 main、绝不含深度改版
    let m3 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": s_main_id,
                "branch_name": "main",
                "text": "主线追问：确认当前分支需求"
            }),
        )
        .await
        .unwrap();
    assert_eq!(m3["ok"], true, "{m3}");
    let m3_echo: Value = serde_json::from_str(m3["message"]["text"].as_str().unwrap()).unwrap();
    let main_ctx = m3_echo["append_ctx"].as_str().unwrap();
    assert!(main_ctx.contains("主线需求：保持 6 条晨报"), "回切后的 AI 必须保留旧分支之前上下文：{main_ctx}");
    assert!(main_ctx.contains("已切换至分支「main」"), "{main_ctx}");
    assert!(
        !main_ctx.contains("实验分支需求：改成 12 条深度长文版"),
        "回切后的 AI 上下文绝不能混入未来分支需求：{main_ctx}"
    );

    // 5. 再向前切回“深度改版”分支（s1_id）：必须无损恢复其原生会话与第 2 条消息，且不含 main 的追问
    let fwd_to_exp = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_restore_branch",
                "card_id": "print-quote",
                "branch_id": "exp-deep",
                "branch_name": "深度改版",
                "target_session_id": s1_id,
                "cutoff_message_id": cut_exp
            }),
        )
        .await
        .unwrap();
    assert_eq!(fwd_to_exp["ok"], true, "{fwd_to_exp}");
    assert_eq!(fwd_to_exp["created_checkpoint_session"], false);
    assert_eq!(fwd_to_exp["session"]["session_id"], s1_id);
    assert_eq!(fwd_to_exp["session"]["native_session_id"], s1_native);
    let exp_msgs_json = serde_json::to_string(&fwd_to_exp["messages"]).unwrap();
    assert!(exp_msgs_json.contains("实验分支需求：改成 12 条深度长文版"), "{exp_msgs_json}");
    assert!(!exp_msgs_json.contains("主线追问：确认当前分支需求"), "{exp_msgs_json}");

    let m4 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": s1_id,
                "branch_name": "深度改版",
                "text": "深度分支继续执行"
            }),
        )
        .await
        .unwrap();
    assert_eq!(m4["ok"], true, "{m4}");
    let m4_echo: Value = serde_json::from_str(m4["message"]["text"].as_str().unwrap()).unwrap();
    assert_eq!(m4_echo["native_sid"], s1_native);
    assert_eq!(m4_echo["resumed"], true, "切回原分支必须通过 session/resume 无损续接原生会话");
    let turns_str = serde_json::to_string(&m4_echo["turns"]).unwrap();
    assert!(turns_str.contains("实验分支需求：改成 12 条深度长文版"), "{turns_str}");
    assert!(!turns_str.contains("主线追问：确认当前分支需求"), "{turns_str}");

    // 6. 再次切回 main（s_main_id，不截断）：保留刚才在 main 发出的追问，依然隔离深度分支
    let back_again = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_restore_branch",
                "card_id": "print-quote",
                "branch_id": "main",
                "branch_name": "main",
                "target_session_id": s_main_id
            }),
        )
        .await
        .unwrap();
    assert_eq!(back_again["ok"], true, "{back_again}");
    assert_eq!(back_again["created_checkpoint_session"], false);
    let again_msgs = serde_json::to_string(&back_again["messages"]).unwrap();
    assert!(again_msgs.contains("主线追问：确认当前分支需求"), "{again_msgs}");
    assert!(!again_msgs.contains("深度分支继续执行"), "{again_msgs}");

    // 7. 模拟旧版 sessions.json 缺失 last_user_message 字段，验证 list_sessions 自动从 messages.jsonl 回填
    let idx_path = prepared_dir.join("author-runs-sessions").join("sessions.json");
    let mut idx_val: Value = serde_json::from_str(&fs::read_to_string(&idx_path).unwrap()).unwrap();
    for s in idx_val["sessions"].as_array_mut().unwrap() {
        s.as_object_mut().unwrap().remove("last_user_message");
    }
    fs::write(&idx_path, serde_json::to_string_pretty(&idx_val).unwrap()).unwrap();

    let listed = author
        .handle_request("author", json!({"op": "agent_session_list", "card_id": "print-quote"}))
        .await
        .unwrap();
    let sessions = listed["sessions"].as_array().unwrap();
    let s1_listed = sessions.iter().find(|s| s["session_id"] == s1_id).unwrap();
    let s_main_listed = sessions.iter().find(|s| s["session_id"] == s_main_id).unwrap();
    assert_eq!(s1_listed["last_user_message"], "深度分支继续执行");
    assert_eq!(s_main_listed["last_user_message"], "主线追问：确认当前分支需求");

    // 8. 验证删除会话安全门禁与级联清理：非法路径 ID 被拒；删除主对话连带删除其分支检查点并清理磁盘目录
    let bad_del = author
        .handle_request("author", json!({"op": "agent_session_delete", "session_id": "../evil"}))
        .await
        .unwrap();
    assert_eq!(bad_del["ok"], false, "必须拦截非法会话 ID：{bad_del}");

    // 先开启第 2 条独立对话，以便验证删掉 s1 后 active_session_id 自动落到剩余对话
    let s2 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "print-quote",
                "driver_id": "cf-builtin",
                "permission_profile": "card_dev",
                "active_step_id": "quote"
            }),
        )
        .await
        .unwrap();
    assert_eq!(s2["ok"], true, "{s2}");
    let s2_id = s2["session"]["session_id"].as_str().unwrap().to_owned();

    let del_res = author
        .handle_request("author", json!({"op": "agent_session_delete", "session_id": s1_id}))
        .await
        .unwrap();
    assert_eq!(del_res["ok"], true, "{del_res}");
    let deleted_ids = del_res["deleted_ids"].as_array().unwrap();
    assert!(deleted_ids.iter().any(|v| v == &s1_id), "{del_res}");
    assert!(deleted_ids.iter().any(|v| v == &s_main_id), "删除父对话应连带清理其分支检查点：{del_res}");
    assert!(!prepared_dir.join("author-runs-sessions").join(&s1_id).exists());
    assert!(!prepared_dir.join("author-runs-sessions").join(&s_main_id).exists());
    assert_eq!(del_res["active_session_id"], s2_id);
    assert_eq!(del_res["sessions"].as_array().unwrap().len(), 1);

    assert!(author.shutdown().await);
}

#[tokio::test]
async fn c3e_full_checkpoint_100pct_agent_and_workspace_time_travel() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("c3e-full-checkpoint");
    let pkg = Path::new("examples/packages/print-quote");
    let inspected = package_inspect(pkg);
    assert_eq!(inspected["ok"], true);
    let digest = inspected["digest"].as_str().unwrap();

    let local_path = work.join("local.json");
    let prepared_dir = work.join("prepared");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "programs": { "python": {"command": bin, "args": ["--internal-quote-mcp"]} },
            "grants": { "printer": {"tools": ["quote_print"], "pass_env": []} },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(package_prepare(pkg, digest, &local_path, &prepared_dir)["ok"], true);

    // 从 author.json 读取真实 cards_root，在卡带目录准备初始源码文件 helper.py = "v0" 以及应被忽略保留的 out/keep_me.txt
    let author_cfg: Value =
        serde_json::from_str(&fs::read_to_string(prepared_dir.join("author.json")).unwrap()).unwrap();
    let cfg_cards_root = PathBuf::from(author_cfg["cards_root"].as_str().unwrap());
    let resolved_cards_root = if cfg_cards_root.is_absolute() {
        cfg_cards_root
    } else {
        prepared_dir.join(cfg_cards_root)
    };
    let sub_card_dir = resolved_cards_root.join("print-quote");
    let actual_card_dir = if sub_card_dir.join("card.json").is_file() {
        sub_card_dir
    } else {
        resolved_cards_root
    };
    fs::write(actual_card_dir.join("helper.py"), "VERSION = 'v0'\n").unwrap();
    fs::create_dir_all(actual_card_dir.join("out")).unwrap();
    fs::write(actual_card_dir.join("out").join("keep_me.txt"), "CACHED_OUT").unwrap();

    // 真实持久化状态的 Mock ACP：支持原生 session/fork（深拷贝每条原生会话的历史）+ session/resume + 直接改写磁盘文件
    let state_file = work.join("acp_time_travel_state.json");
    let mock_acp = work.join("mock_time_travel_acp.py");
    fs::write(
        &mock_acp,
        format!(
            r#"import json, os, sys
from pathlib import Path

STATE_FILE = Path(r"{state}")
CARD_DIR = Path(r"{card_dir}")

def load_state():
    if STATE_FILE.exists():
        return json.loads(STATE_FILE.read_text(encoding="utf-8"))
    return {{"seq": 0, "sessions": {{}}}}

def save_state(st):
    STATE_FILE.write_text(json.dumps(st, ensure_ascii=False), encoding="utf-8")

def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()

for raw in sys.stdin:
    line = raw.strip()
    if not line:
        continue
    msg = json.loads(line)
    rid = msg.get("id")
    method = msg.get("method")
    params = msg.get("params") or {{}}

    if method == "initialize":
        send({{
            "jsonrpc": "2.0",
            "id": rid,
            "result": {{
                "protocolVersion": 1,
                "agentCapabilities": {{
                    "loadSession": True,
                    "promptCapabilities": {{"image": False}},
                    "sessionCapabilities": {{"resume": {{}}, "load": {{}}, "fork": {{}}}}
                }},
                "agentInfo": {{"name": "TimeTravel ACP", "version": "1.0.0"}}
            }}
        }})
    elif method == "session/new":
        st = load_state()
        st["seq"] += 1
        sid = f"tt-native-{{st['seq']}}"
        st["sessions"][sid] = {{"history": [], "resumed_from": None}}
        save_state(st)
        send({{"jsonrpc": "2.0", "id": rid, "result": {{"sessionId": sid}}}})
    elif method in ("session/resume", "session/load"):
        st = load_state()
        sid = params.get("sessionId", "")
        if sid in st["sessions"]:
            st["sessions"][sid]["resumed_from"] = sid
            save_state(st)
            send({{"jsonrpc": "2.0", "id": rid, "result": {{"sessionId": sid, "resumed": True}}}})
        else:
            send({{"jsonrpc": "2.0", "id": rid, "error": {{"code": -32000, "message": "unknown session"}}}})
    elif method == "session/fork":
        st = load_state()
        src_sid = params.get("sessionId", "")
        src_hist = list((st["sessions"].get(src_sid) or {{}}).get("history") or [])
        st["seq"] += 1
        new_sid = f"tt-fork-{{st['seq']}}"
        st["sessions"][new_sid] = {{"history": src_hist, "forked_from": src_sid}}
        save_state(st)
        send({{"jsonrpc": "2.0", "id": rid, "result": {{"sessionId": new_sid}}}})
    elif method == "session/prompt":
        st = load_state()
        sid = params.get("sessionId", "")
        blocks = params.get("prompt") or []
        txt = "\n".join(b.get("text", "") for b in blocks if b.get("type") == "text")
        sess = st["sessions"].setdefault(sid, {{"history": []}})

        if "升级到 v1" in txt:
            (CARD_DIR / "helper.py").write_text("VERSION = 'v1'\n", encoding="utf-8")
            send({{"jsonrpc": "2.0", "method": "session/update", "params": {{
                "sessionId": sid,
                "update": {{"sessionUpdate": "agent_thought_chunk", "content": {{"type": "text", "text": "思考一：修改 helper.py 到 v1"}}}}
            }}}})
            send({{"jsonrpc": "2.0", "method": "session/update", "params": {{
                "sessionId": sid,
                "update": {{"sessionUpdate": "tool_call", "toolCallId": "tc-v1", "title": "cf_step_trial", "kind": "mcp", "status": "completed"}}
            }}}})
            reply = "完整回复一：已将 helper.py 改写为 v1 并通过试跑验证。"
        elif "升级到 v2" in txt:
            (CARD_DIR / "helper.py").write_text("VERSION = 'v2'\n", encoding="utf-8")
            (CARD_DIR / "extra.py").write_text("EXTRA = 'added_in_v2'\n", encoding="utf-8")
            send({{"jsonrpc": "2.0", "method": "session/update", "params": {{
                "sessionId": sid,
                "update": {{"sessionUpdate": "agent_thought_chunk", "content": {{"type": "text", "text": "思考二：升级 v2 并新增 extra.py"}}}}
            }}}})
            send({{"jsonrpc": "2.0", "method": "session/update", "params": {{
                "sessionId": sid,
                "update": {{"sessionUpdate": "tool_call", "toolCallId": "tc-v2", "title": "edit_extra_py", "kind": "edit", "status": "completed"}}
            }}}})
            reply = "完整回复二：已将 helper.py 升级到 v2 并创建 extra.py。"
        else:
            reply = json.dumps({{
                "native_sid": sid,
                "forked_from": sess.get("forked_from"),
                "remembered_history": sess["history"]
            }}, ensure_ascii=False)

        sess["history"].append({{"user": txt, "assistant": reply}})
        save_state(st)
        send({{"jsonrpc": "2.0", "method": "session/update", "params": {{
            "sessionId": sid,
            "update": {{"sessionUpdate": "agent_message_chunk", "content": {{"type": "text", "text": reply}}}}
        }}}})
        send({{"jsonrpc": "2.0", "id": rid, "result": {{"stopReason": "end_turn"}}}})
"#,
            state = state_file.to_string_lossy(),
            card_dir = actual_card_dir.to_string_lossy()
        ),
    )
    .unwrap();

    let python_exe = if cfg!(windows) { "python" } else { "python3" };
    let author = AuthorDesk::open(&prepared_dir.join("author.json")).unwrap();

    // 注册 TimeTravel ACP 驱动
    let reg = author
        .handle_request(
            "author",
            json!({
                "op": "agent_driver_save_custom",
                "driver": {
                    "schema": "relay.agent-driver/1",
                    "id": "tt_acp",
                    "name": "TimeTravel ACP",
                    "vendor": "Test",
                    "description": "验证 100% 完整时间点还原（对话+回复+工具+源码+原生记忆）",
                    "kind": "acp",
                    "executable": python_exe,
                    "acp_args": ["-u", mock_acp.to_string_lossy()],
                    "mcp_injection": "acp_native",
                    "system_prompt_mode": "acp_meta_append",
                    "supports_resume": true,
                    "supports_fork": true,
                    "supports_image": false,
                    "supports_terminal": false
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(reg["ok"], true, "{reg}");

    // 1. 启动会话：自动落盘 #0 初始底稿检查点（含 helper.py == v0 快照）
    let s0 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "print-quote",
                "driver_id": "tt_acp",
                "permission_profile": "card_dev",
                "active_step_id": "quote"
            }),
        )
        .await
        .unwrap();
    assert_eq!(s0["ok"], true, "{s0}");
    let sid = s0["session"]["session_id"].as_str().unwrap().to_owned();
    let cp0_id = s0["checkpoint"]["checkpoint_id"].as_str().unwrap().to_owned();
    assert_eq!(s0["checkpoint"]["seq"], 0);
    assert_eq!(s0["checkpoint"]["is_baseline"], true);
    assert_eq!(s0["checkpoint"]["has_workspace_snapshot"], true);

    // 2. 第一轮对话：改写 helper.py -> v1 + 思考 + 工具调用 + 完整回复一
    let t1 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": sid,
                "text": "第一轮：请把脚本升级到 v1",
                "draft_snapshot": {"card": {"id": "print-quote", "title": "报价卡带 v1"}, "view_inputs": []},
                "preset_snapshot": {"id": "fast", "name": "极速预设 v1"},
                "latest_trial_id": "trial-0001"
            }),
        )
        .await
        .unwrap();
    assert_eq!(t1["ok"], true, "{t1}");
    assert_eq!(t1["message"]["thinking"], "思考一：修改 helper.py 到 v1");
    assert_eq!(t1["message"]["tools"][0]["title"], "cf_step_trial");
    let cp1_id = t1["checkpoint"]["checkpoint_id"].as_str().unwrap().to_owned();
    let cp1_frozen_native = t1["checkpoint"]["native_session_id"].as_str().unwrap().to_owned();
    assert_eq!(t1["checkpoint"]["seq"], 1);
    assert!(cp1_frozen_native.starts_with("tt-fork-"), "{t1}");
    assert!(fs::read_to_string(actual_card_dir.join("helper.py")).unwrap().contains("v1"));

    // 3. 第二轮对话：改写 helper.py -> v2 + 新增 extra.py + 完整回复二
    let t2 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": sid,
                "text": "第二轮：请把脚本升级到 v2 并新增 extra.py",
                "draft_snapshot": {"card": {"id": "print-quote", "title": "报价卡带 v2"}, "view_inputs": []},
                "preset_snapshot": {"id": "pro", "name": "专业预设 v2"},
                "latest_trial_id": "trial-0002"
            }),
        )
        .await
        .unwrap();
    assert_eq!(t2["ok"], true, "{t2}");
    let cp2_id = t2["checkpoint"]["checkpoint_id"].as_str().unwrap().to_owned();
    assert_eq!(t2["checkpoint"]["seq"], 2);
    assert!(fs::read_to_string(actual_card_dir.join("helper.py")).unwrap().contains("v2"));
    assert!(actual_card_dir.join("extra.py").is_file());

    // 4. 100% 还原到 #1：验证源码、删掉新增文件、保留 out/、对话+完整回复一+思考+工具、预设与原生记忆全部 100% 还原！
    let r1 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_checkpoint_restore",
                "card_id": "print-quote",
                "checkpoint_id": cp1_id
            }),
        )
        .await
        .unwrap();
    assert_eq!(r1["ok"], true, "{r1}");
    assert_eq!(r1["workspace_restored"], true);
    assert_eq!(r1["removed_files"], 1, "回退到 #1 必须移除 #2 新增的 extra.py：{r1}");
    assert_eq!(r1["native_restored"], true, "必须直接恢复 #1 冻结的原生 ACP 记忆：{r1}");
    assert_eq!(fs::read_to_string(actual_card_dir.join("helper.py")).unwrap().trim(), "VERSION = 'v1'");
    assert!(!actual_card_dir.join("extra.py").exists(), "extra.py 必须已被回退清理");
    assert_eq!(fs::read_to_string(actual_card_dir.join("out").join("keep_me.txt")).unwrap(), "CACHED_OUT");
    assert_eq!(r1["preset"]["id"], "fast");
    assert_eq!(r1["latest_trial_id"], "trial-0001");

    let r1_msgs = r1["messages"].as_array().unwrap();
    let r1_msgs_str = serde_json::to_string(r1_msgs).unwrap();
    assert!(r1_msgs_str.contains("完整回复一：已将 helper.py 改写为 v1 并通过试跑验证。"), "{r1_msgs_str}");
    assert!(r1_msgs_str.contains("思考一：修改 helper.py 到 v1"), "{r1_msgs_str}");
    assert!(r1_msgs_str.contains("cf_step_trial"), "{r1_msgs_str}");
    assert!(!r1_msgs_str.contains("完整回复二"), "还原到 #1 绝不能残留 #2 的回复：{r1_msgs_str}");
    assert!(!r1_msgs_str.contains("升级到 v2"), "还原到 #1 绝不能残留 #2 的提问：{r1_msgs_str}");
    assert!(!r1_msgs_str.contains("isBranchMilestone"), "绝不能注入假路标卡片：{r1_msgs_str}");

    // 在 #1 基础上继续发问：验证 Agent 真实原生记忆 100% 停在 #1（记得回复一，彻底不知道回复二），且不破坏冻结的 cp1_frozen_native！
    let t3 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": sid,
                "text": "检查你此刻的原生记忆"
            }),
        )
        .await
        .unwrap();
    assert_eq!(t3["ok"], true, "{t3}");
    let t3_mem: Value = serde_json::from_str(t3["message"]["text"].as_str().unwrap()).unwrap();
    assert_eq!(t3_mem["forked_from"], cp1_frozen_native, "工作副本必须是从冻结检查点 fork 出来的，保护原冻结快照永久纯净");
    let remembered = serde_json::to_string(&t3_mem["remembered_history"]).unwrap();
    assert!(remembered.contains("完整回复一"), "原生记忆必须 100% 保留第一轮完整回复：{remembered}");
    assert!(!remembered.contains("完整回复二"), "原生记忆绝不能混入未来第二轮内容：{remembered}");
    assert_eq!(t3["checkpoint"]["seq"], 3);

    // 5. 切回未来节点 #2：验证 100% 无损恢复 v2 + extra.py + 完整回复二 + 专业预设 v2，且不含 #3 分叉内容！
    let r2 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_checkpoint_restore",
                "card_id": "print-quote",
                "checkpoint_id": cp2_id
            }),
        )
        .await
        .unwrap();
    assert_eq!(r2["ok"], true, "{r2}");
    assert_eq!(r2["workspace_restored"], true);
    assert_eq!(r2["native_restored"], true);
    assert_eq!(fs::read_to_string(actual_card_dir.join("helper.py")).unwrap().trim(), "VERSION = 'v2'");
    assert_eq!(fs::read_to_string(actual_card_dir.join("extra.py")).unwrap().trim(), "EXTRA = 'added_in_v2'");
    assert_eq!(r2["preset"]["id"], "pro");
    let r2_msgs_str = serde_json::to_string(&r2["messages"]).unwrap();
    assert!(r2_msgs_str.contains("完整回复一"), "{r2_msgs_str}");
    assert!(r2_msgs_str.contains("完整回复二"), "{r2_msgs_str}");
    assert!(!r2_msgs_str.contains("检查你此刻的原生记忆"), "{r2_msgs_str}");

    // 6. 彻底还原回 #0 初始底稿：helper.py 回到 v0，extra.py 移除，0 条用户/助手轮次
    let r0 = author
        .handle_request(
            "author",
            json!({
                "op": "agent_checkpoint_restore",
                "card_id": "print-quote",
                "checkpoint_id": cp0_id
            }),
        )
        .await
        .unwrap();
    assert_eq!(r0["ok"], true, "{r0}");
    assert_eq!(fs::read_to_string(actual_card_dir.join("helper.py")).unwrap().trim(), "VERSION = 'v0'");
    assert!(!actual_card_dir.join("extra.py").exists());
    let r0_turns = r0["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| matches!(m["role"].as_str(), Some("user" | "assistant")))
        .count();
    assert_eq!(r0_turns, 0, "回到 #0 后应无任何用户/助手对话：{r0}");

    // 7. 删除对话：验证对应检查点目录与索引级联清空
    let del = author
        .handle_request("author", json!({"op": "agent_session_delete", "session_id": sid}))
        .await
        .unwrap();
    assert_eq!(del["ok"], true, "{del}");
    let listed_after = author
        .handle_request("author", json!({"op": "agent_checkpoint_list", "card_id": "print-quote"}))
        .await
        .unwrap();
    assert_eq!(listed_after["checkpoints"].as_array().unwrap().len(), 0);
    assert!(!prepared_dir.join("author-runs-sessions").join("checkpoints").join("print-quote").join(&cp1_id).exists());

    // 8. 验证升级前旧历史会话（无 checkpoints 索引）自动按逐轮切分出可 100% 还原的时间点
    let legacy_s = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "print-quote",
                "driver_id": "cf-builtin",
                "permission_profile": "card_dev",
                "active_step_id": "quote"
            }),
        )
        .await
        .unwrap();
    let legacy_sid = legacy_s["session"]["session_id"].as_str().unwrap().to_owned();
    let _ = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": legacy_sid,
                "text": "旧轮次一：核对报价参数"
            }),
        )
        .await
        .unwrap();
    let _ = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "print-quote",
                "session_id": legacy_sid,
                "text": "旧轮次二：调整纸张克重"
            }),
        )
        .await
        .unwrap();
    // 删除 checkpoints/print-quote 模拟升级前旧账本，验证 agent_checkpoint_list 自动补齐 #0/#1/#2 并能 100% 还原 #1
    let cp_card_root = prepared_dir
        .join("author-runs-sessions")
        .join("checkpoints")
        .join("print-quote");
    let _ = fs::remove_dir_all(&cp_card_root);
    let seeded = author
        .handle_request("author", json!({"op": "agent_checkpoint_list", "card_id": "print-quote"}))
        .await
        .unwrap();
    assert_eq!(seeded["ok"], true, "{seeded}");
    let seeded_cps = seeded["checkpoints"].as_array().unwrap();
    assert_eq!(seeded_cps.len(), 3, "2 轮旧历史应自动切出 #0/#1/#2 共 3 个检查点：{seeded}");
    let seeded_cp1 = seeded_cps.iter().find(|c| c["seq"] == 1).unwrap()["checkpoint_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let restored_legacy = author
        .handle_request(
            "author",
            json!({
                "op": "agent_checkpoint_restore",
                "card_id": "print-quote",
                "checkpoint_id": seeded_cp1
            }),
        )
        .await
        .unwrap();
    assert_eq!(restored_legacy["ok"], true, "{restored_legacy}");
    let leg_str = serde_json::to_string(&restored_legacy["messages"]).unwrap();
    assert!(leg_str.contains("旧轮次一：核对报价参数"), "{leg_str}");
    assert!(!leg_str.contains("旧轮次二：调整纸张克重"), "旧历史回溯到 #1 绝不能残留 #2：{leg_str}");

    assert!(author.shutdown().await);
}
