#![allow(unused_imports)]
//! 作者开发台（C3/C3a/C3c/C3d）：草稿校验、导出、X-Ray、author-mcp、隔离试跑、素材库与接力测试。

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

#[tokio::test(flavor = "current_thread")]
async fn route3_author_draft_validation_and_portable_package_export() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("route3-author");
    let pkg = Path::new("examples/packages/print-quote");
    let inspected = package_inspect(pkg);
    let digest = inspected["digest"].as_str().unwrap();
    let local_path = work.join("local.json");
    let prepared_dir = work.join("prepared");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "programs": { "python": { "command": bin, "args": ["--internal-quote-mcp"] } },
            "grants": { "printer": { "tools": ["quote_print"], "pass_env": [] } },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    let prep = package_prepare(pkg, digest, &local_path, &prepared_dir);
    assert_eq!(prep["ok"], true);

    let author = AuthorDesk::open(&prepared_dir.join("author.json")).unwrap();

    // 1. 故意制造死循环草稿 -> 必须被 C1 精准拦截 card.cycle
    let cyclic_res = author
        .handle_request(
            "author",
            json!({
                "op": "author_validate_draft",
                "draft": {
                    "card": {
                        "schema": "relay.card/1",
                        "id": "print-quote-cycle",
                        "title": "循环测试",
                        "inputs": {
                            "stock": {"type": "string", "required": true},
                            "quantity": {"type": "string", "required": true}
                        },
                        "tools": {"quote": {"role": "printer", "name": "quote_print"}},
                        "steps": [
                            {"id": "a", "tool": "quote", "args": {"prev": {"step": "b"}}},
                            {"id": "b", "tool": "quote", "args": {"prev": {"step": "a"}}}
                        ],
                        "outputs": {"quote": {"type": "object", "from": {"step": "b"}}}
                    },
                    "view_inputs": [],
                    "view_outputs": []
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(cyclic_res["valid"], false);
    assert_eq!(cyclic_res["error"]["code"], "card.cycle");

    // 2. 合法两步编排草稿（把 stock 锁定为固定值，仅公开 quantity）-> 校验通过并一键导出便携包
    let valid_draft = json!({
        "card": {
            "schema": "relay.card/1",
            "id": "print-quote-studio",
            "title": "作者台编排双步报价卡带",
            "inputs": {
                "stock": {"type": "string", "required": true},
                "quantity": {"type": "string", "required": true}
            },
            "tools": {"quote": {"role": "printer", "name": "quote_print"}},
            "steps": [
                {"id": "estimate", "tool": "quote", "args": {"stock": {"input": "stock"}, "quantity": {"input": "quantity"}}},
                {"id": "review", "tool": "quote", "args": {"stock": {"input": "stock"}, "quantity": {"input": "quantity"}, "prev": {"step": "estimate"}}}
            ],
            "outputs": {"quote": {"type": "object", "from": {"step": "review"}}}
        },
        "view_inputs": [
            {"key": "stock", "label": "纸张类型", "default": "poster", "choices": ["flyer", "poster"], "max_chars": 16, "public": false},
            {"key": "quantity", "label": "印刷份数", "default": "120", "choices": [], "max_chars": 5, "public": true}
        ],
        "view_outputs": [
            {"label": "Total (cents)", "pointer": "/outputs/quote/total_cents"},
            {"label": "Currency", "pointer": "/outputs/quote/currency"}
        ],
        "steward_note": "只关注超时和份数超限",
        "export_name": "print-quote-studio"
    });

    let val_ok = author
        .handle_request("author", json!({"op": "author_validate_draft", "draft": valid_draft}))
        .await
        .unwrap();
    assert_eq!(val_ok["valid"], true, "draft validation failed: {val_ok}");
    assert_eq!(val_ok["plan"], json!(["estimate", "review"]));

    let exported = author
        .handle_request("author", json!({"op": "author_export_package", "draft": valid_draft}))
        .await
        .unwrap();
    assert_eq!(exported["ok"], true, "export failed: {exported}");
    assert_eq!(exported["c2a_verified"], true);
    let export_dir = PathBuf::from(exported["export_dir"].as_str().unwrap());
    assert!(export_dir.join("manifest.json").is_file());
    assert!(export_dir.join("card.json").is_file());
    assert!(export_dir.join("README.md").is_file());

    // 独立再用 C2a package_inspect 复验导出目录，摘要必须完全一致
    let reinspected = package_inspect(&export_dir);
    assert_eq!(reinspected["ok"], true);
    assert_eq!(reinspected["digest"], exported["package_digest"]);
    assert!(author.shutdown().await);

    // 3. 角色边界隔离：R5 客户运行台严禁调用作者草稿或导出操作
    let client = ClientDesk::open(&prepared_dir.join("runtime.json")).unwrap();
    let denied_val = client
        .handle_request("runtime", json!({"op": "author_validate_draft", "draft": valid_draft}))
        .await;
    assert_eq!(denied_val.unwrap_err().code, "operation.denied");
    let denied_exp = client
        .handle_request("runtime", json!({"op": "author_export_package", "draft": valid_draft}))
        .await;
    assert_eq!(denied_exp.unwrap_err().code, "operation.denied");
    assert!(client.shutdown().await);

    let _ = fs::remove_dir_all(&work);
}

#[test]
fn c3c_xray_slots_and_author_mcp_end_to_end_stdio_roundtrip() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("c3c-author-mcp");
    let payload_dir = work.join("payload");
    let runs_dir = work.join("author-runs");
    fs::create_dir_all(payload_dir.join("templates")).unwrap();
    fs::create_dir_all(&runs_dir).unwrap();

    let src_pkg = Path::new("examples/packages/ai-daily-video");
    for rel in [
        "card.json",
        "slots.json",
        "manifest.json",
        "server.py",
        "feeds.json",
        "README.md",
        "templates/cyber-editorial.json",
        "templates/warm-magazine.json",
        "templates/flash-briefing.json",
    ] {
        fs::copy(src_pkg.join(rel), payload_dir.join(rel)).unwrap();
    }

    let card_val = validate_bytes(&fs::read(payload_dir.join("card.json")).unwrap());
    assert_eq!(card_val["valid"], true);
    let card_digest = card_val["digest"].as_str().unwrap();

    let author_cfg = work.join("author.json");
    let manifest: Value = serde_json::from_slice(&fs::read(payload_dir.join("manifest.json")).unwrap()).unwrap();
    let mut card_entry = manifest["view"].clone();
    card_entry["id"] = json!("ai-daily-video");
    card_entry["title"] = json!("AI 科技日报视频卡带");
    card_entry["path"] = json!("card.json");
    card_entry["digest"] = json!(card_digest);
    fs::write(
        &author_cfg,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": payload_dir,
            "runs_root": runs_dir,
            "bindings": null,
            "cards": [card_entry]
        }))
        .unwrap(),
    )
    .unwrap();

    // 1. 直接验证 X-Ray 透视输出三档自由度与 server.py 源码片段
    let card_json: Value = serde_json::from_slice(&fs::read(payload_dir.join("card.json")).unwrap()).unwrap();
    let xray = cartridgeflow_relay::author_agent::inspect_card_xray(&payload_dir, &card_json);
    assert_eq!(xray["has_slots_manifest"], true);
    assert_eq!(xray["steps"]["fetch_rss"]["freedom"], "slot");
    assert_eq!(xray["steps"]["search_trends"]["freedom"], "locked");
    assert_eq!(xray["steps"]["write_script"]["freedom"], "vibe");
    assert_eq!(xray["steps"]["render_video"]["freedom"], "slot");
    assert!(
        xray["steps"]["render_video"]["source"]["snippet"]
            .as_str()
            .unwrap_or("")
            .contains("def render_daily_video"),
        "expected server.py snippet for render_daily_video: {xray}"
    );

    // 2. 启动真实子进程 `cartridgeflow-relay author-mcp --config author.json` 走 stdio MCP 协议
    let mut child = Command::new(bin)
        .args(["author-mcp", "--config", author_cfg.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut sample_tpl: Value =
        serde_json::from_slice(&fs::read(payload_dir.join("templates/warm-magazine.json")).unwrap()).unwrap();
    sample_tpl["id"] = json!("warm-paper-editorial");
    sample_tpl["display_name"] = json!("暖纸编辑风 · Warm Paper");

    let messages = vec![
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "integration-test", "version": "1.0"}
            }
        }),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "cf_desk_overview", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "cf_slot_upsert", "arguments": {
            "slot_id": "motion_template",
            "item_id": "warm-paper-editorial",
            "content": sample_tpl,
            "set_as_default": true
        }}}),
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "cf_draft_update", "arguments": {
            "input_updates": [{"key": "news_count", "public": false, "default": "3"}]
        }}}),
        json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "cf_validate_and_export", "arguments": {
            "export": true,
            "export_name": "ai-daily-warm-paper"
        }}}),
    ];
    {
        let stdin = child.stdin.as_mut().unwrap();
        for msg in &messages {
            writeln!(stdin, "{}", serde_json::to_string(msg).unwrap()).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "author-mcp failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout_str = String::from_utf8_lossy(&out.stdout);
    let responses: Vec<Value> = stdout_str
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();

    let by_id = |id: u64| -> &Value {
        responses
            .iter()
            .find(|r| r["id"].as_u64() == Some(id))
            .unwrap_or_else(|| panic!("missing response id={id} in {stdout_str}"))
    };

    assert_eq!(by_id(2)["result"]["tools"].as_array().unwrap().len(), 10);
    assert_eq!(by_id(3)["result"]["structuredContent"]["ok"], true);
    assert_eq!(by_id(4)["result"]["structuredContent"]["ok"], true);
    assert_eq!(by_id(5)["result"]["structuredContent"]["ok"], true);
    let exp_res = &by_id(6)["result"]["structuredContent"];
    assert_eq!(exp_res["ok"], true, "export failed: {exp_res}");
    assert_eq!(exp_res["c2a_verified"], true);

    let export_dir = PathBuf::from(exp_res["export_dir"].as_str().unwrap());
    assert!(export_dir.join("templates/warm-paper-editorial.json").is_file());
    assert!(export_dir.join("slots.json").is_file());
    let reinspected = package_inspect(&export_dir);
    assert_eq!(reinspected["ok"], true);
    assert_eq!(reinspected["digest"], exp_res["package_digest"]);

    // 3. 验证实时桥接文件已更新为 connected=true、包含最新操作记录，且绝不污染 R3a runs_root 导致 AuthorDesk 无法重开
    assert!(!runs_dir.join("author-agent-bridge.json").exists());
    let desk_reopen = AuthorDesk::open(&author_cfg).expect("AuthorDesk must reopen cleanly after author-mcp bridge writes");
    drop(desk_reopen);
    let bridge = cartridgeflow_relay::author_agent::read_bridge_status(
        &author_cfg,
        &runs_dir,
        &payload_dir,
        Some(&card_json),
    );
    assert_eq!(bridge["connected"], true);
    assert!(bridge["revision"].as_u64().unwrap() >= 4);

    let _ = fs::remove_dir_all(&work);
}

/// 端到端闭环：作者设计台(C3c)新增自定义动效模板插槽 -> 导出便携包(C3a/C2a) ->
/// 本机准备(C2b) -> 客户运行台(R5)加载新模板 + 管家自然语言热更新自定义模板 + 滚动存证状态可见。
#[tokio::test(flavor = "current_thread")]
async fn e2e_three_tier_freedom_author_slot_export_to_client_runtime_and_steward() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("e2e-3tier-client");
    let author_payload = work.path().join("author-payload");
    let author_runs = work.path().join("author-runs");
    fs::create_dir_all(author_payload.join("templates")).unwrap();
    fs::create_dir_all(&author_runs).unwrap();

    let src_pkg = Path::new("examples/packages/ai-daily-video");
    for rel in [
        "card.json",
        "slots.json",
        "manifest.json",
        "server.py",
        "feeds.json",
        "README.md",
        "templates/cyber-editorial.json",
        "templates/warm-magazine.json",
        "templates/flash-briefing.json",
    ] {
        fs::copy(src_pkg.join(rel), author_payload.join(rel)).unwrap();
    }

    // 1. C3c：按 slots.json 契约写入全新自定义动效模板 neon-mint-briefing
    let mut custom_tpl: Value =
        serde_json::from_slice(&fs::read(author_payload.join("templates/flash-briefing.json")).unwrap()).unwrap();
    custom_tpl["id"] = json!("neon-mint-briefing");
    custom_tpl["display_name"] = json!("薄荷霓虹简报 · Neon Mint");
    let written = cartridgeflow_relay::author_agent::upsert_slot_from_desk(
        &author_payload,
        &author_runs,
        "motion_template",
        Some("neon-mint-briefing"),
        custom_tpl,
    )
    .unwrap();
    assert_eq!(written["item_id"], "neon-mint-briefing");

    // 2. C3a：导出带自定义模板的便携包，并由 C2a 整包复验
    let card_bytes = fs::read(author_payload.join("card.json")).unwrap();
    let card_json: Value = serde_json::from_slice(&card_bytes).unwrap();
    let card_digest = validate_bytes(&card_bytes)["digest"].as_str().unwrap().to_owned();
    let manifest: Value =
        serde_json::from_slice(&fs::read(author_payload.join("manifest.json")).unwrap()).unwrap();
    let mut card_entry = manifest["view"].clone();
    card_entry["id"] = json!("ai-daily-video");
    card_entry["title"] = json!("AI 科技日报视频卡带");
    card_entry["path"] = json!("card.json");
    card_entry["digest"] = json!(card_digest);
    let author_cfg = work.path().join("author.json");
    fs::write(
        &author_cfg,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": author_payload,
            "runs_root": author_runs,
            "bindings": null,
            "cards": [card_entry]
        }))
        .unwrap(),
    )
    .unwrap();

    let author = AuthorDesk::open(&author_cfg).unwrap();
    let mut view_inputs: Vec<Value> = manifest["view"]["inputs"].as_array().unwrap().clone();
    for inp in &mut view_inputs {
        inp["public"] = json!(true);
        if inp["key"] == "template" {
            inp["choices"].as_array_mut().unwrap().push(json!("neon-mint-briefing"));
        }
    }
    let exported = author
        .handle_request(
            "author",
            json!({
                "op": "author_export_package",
                "draft": {
                    "card": card_json,
                    "view_inputs": view_inputs,
                    "view_outputs": manifest["view"]["outputs"],
                    "export_name": "ai-daily-neon-mint"
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(exported["ok"], true, "export failed: {exported}");
    assert_eq!(exported["c2a_verified"], true);
    let export_dir = PathBuf::from(exported["export_dir"].as_str().unwrap());
    assert!(export_dir.join("templates/neon-mint-briefing.json").is_file());
    assert!(author.shutdown().await);

    // 3. C2a + C2b：准备给客户运行台（R5）使用
    let pkg_digest = package_inspect(&export_dir)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("client-local.json");
    let client_prepared = work.path().join("client-prepared");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "programs": { "python": {"command": bin, "args": ["--internal-quote-mcp"]} },
            "grants": {
                "studio": {
                    "tools": ["fetch_ai_rss", "search_ai_trends", "write_daily_script", "render_daily_video"],
                    "pass_env": []
                }
            },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    let prep = package_prepare(&export_dir, &pkg_digest, &local_path, &client_prepared);
    assert_eq!(prep["ok"], true, "prepare exported 3-tier package failed: {prep}");

    // 4. R5 客户运行台打开导出包：看到新模板选项、拒绝 inspect、并支持管家热更新自定义模板 ID
    let client = ClientDesk::open(&client_prepared.join("runtime.json")).unwrap();
    let cat = client.handle_request("runtime", json!({"op": "catalog"})).await.unwrap();
    let tpl_input = cat["cards"][0]["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["key"] == "template")
        .unwrap();
    assert!(
        tpl_input["choices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "neon-mint-briefing"),
        "R5 client catalog must expose custom exported template: {tpl_input}"
    );
    assert_eq!(
        client
            .handle_request("runtime", json!({"op": "inspect", "card_id": "ai-daily-video"}))
            .await
            .unwrap_err()
            .code,
        "operation.denied"
    );

    let inst = client
        .handle_request(
            "runtime",
            json!({
                "op": "instance_create",
                "card_id": "ai-daily-video",
                "name": "AI日报自定义模板实例",
                "trigger_kind": "manual",
                "inputs": {
                    "topic_focus": "AI Agent 工程化",
                    "template": "cyber-editorial",
                    "aspect": "vertical-9x16",
                    "voice_rate": "normal",
                    "news_count": "3"
                }
            }),
        )
        .await
        .unwrap();
    let inst_id = inst["instance"]["id"].as_str().unwrap().to_owned();

    // 管家自然语言切换为自定义模板 slug（绝不误配为内置 warm-magazine）
    let hot = client
        .handle_request(
            "runtime",
            json!({
                "op": "steward_ask",
                "instance_id": inst_id,
                "message": "把 template 热更新到 neon-mint-briefing"
            }),
        )
        .await
        .unwrap();
    assert_eq!(hot["reply"]["boundary_denied"], false);
    assert_eq!(hot["reply"]["executed_action"], "stage_public_hot_update");
    assert_eq!(hot["instance"]["pending_inputs"]["template"], "neon-mint-briefing");

    let detail = client
        .handle_request("runtime", json!({"op": "instance_detail", "instance_id": inst_id}))
        .await
        .unwrap();
    assert_eq!(detail["rolling_vault"]["enabled"], true);
    assert_eq!(detail["rolling_vault"]["max_slots"], 32);
    assert!(client.shutdown().await);

    // 5. 额外核验：真实跑完一轮后，instance_detail.memory.rounds[0] 必须携带 integrity=verified 与真实 record_path
    let quote_work = TempGuard::new("e2e-mem-evidence");
    let quote_cfg = rolling_fixture_config(quote_work.path());
    let qhost = DesktopHost::open(&quote_cfg, DesktopRole::Runtime).unwrap();
    let qinst = rolling_fixture_instance(&qhost).await;
    let _ = wake_round(&qhost, &qinst).await;
    let qdetail = qhost
        .request(json!({"op": "instance_detail", "instance_id": qinst}))
        .await
        .unwrap();
    let r0 = &qdetail["memory"]["rounds"][0];
    assert_eq!(r0["integrity"], "verified", "memory round must carry verified integrity: {r0}");
    assert!(
        r0["record_path"]
            .as_str()
            .is_some_and(|p| p.starts_with("runs/") && p.ends_with("/record.json")),
        "memory round must carry genuine record_path: {r0}"
    );
    assert!(qhost.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn c3d_live_trial_isolation_upstream_sweep_feedback_and_promote() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};

    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("c3d-live-trial");
    let payload_dir = work.path().join("payload");
    let runs_dir = work.path().join("author-runs");
    fs::create_dir_all(&payload_dir).unwrap();
    fs::create_dir_all(&runs_dir).unwrap();

    // 构造两步卡带（estimate -> review），复用内置 --internal-quote-mcp 真实子进程，无需外部依赖
    let card = json!({
        "schema": "relay.card/1",
        "id": "trial-lab-quote",
        "title": "试跑实验室双步验证卡带",
        "inputs": {
            "stock": {"type": "string", "required": true},
            "quantity": {"type": "string", "required": true}
        },
        "tools": {
            "quote": {"role": "printer", "name": "quote_print"},
            "preview": {"role": "printer", "name": "quote_preview"}
        },
        "steps": [
            {"id": "estimate", "tool": "quote", "args": {"stock": {"input": "stock"}, "quantity": {"input": "quantity"}}},
            {"id": "review", "tool": "preview", "args": {"stock": {"input": "stock"}, "quantity": {"input": "quantity"}, "prev": {"step": "estimate"}}}
        ],
        "outputs": {
            "quote": {"type": "object", "from": {"step": "review"}}
        }
    });
    let card_bytes = serde_json::to_vec_pretty(&card).unwrap();
    fs::write(payload_dir.join("card.json"), &card_bytes).unwrap();
    let card_val = validate_bytes(&card_bytes);
    assert_eq!(card_val["valid"], true, "card invalid: {card_val}");

    let bindings_path = work.path().join("bindings.json");
    fs::write(
        &bindings_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 30000,
            "roles": {
                "printer": {
                    "command": bin,
                    "args": ["--internal-quote-mcp"],
                    "tools": ["quote_print", "quote_preview"],
                    "pass_env": []
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let author_cfg = work.path().join("author.json");
    fs::write(
        &author_cfg,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": payload_dir,
            "runs_root": runs_dir,
            "bindings": bindings_path,
            "cards": [{
                "id": "trial-lab-quote",
                "title": "试跑实验室双步验证卡带",
                "path": "card.json",
                "digest": card_val["digest"],
                "inputs": [
                    {"key": "stock", "label": "纸张", "default": "flyer", "choices": ["flyer", "poster"], "max_chars": 16},
                    {"key": "quantity", "label": "份数", "default": "10", "choices": [], "max_chars": 8}
                ],
                "fixed_inputs": {},
                "outputs": [
                    {"label": "总价", "pointer": "/outputs/quote/total_cents"}
                ]
            }]
        }))
        .unwrap(),
    )
    .unwrap();

    // 1. 通过真实 author-mcp stdio 执行：单步试跑 -> 报错不脱敏 -> 批量 sweep -> 一键转正 -> 上游锁定继承 -> 向下级联
    let mut child = Command::new(bin)
        .args(["author-mcp", "--config", author_cfg.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let msgs = vec![
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "trial-test", "version": "1.0"}}
        }),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        // id=2: 单步试跑 estimate（quantity=10 -> total_cents=370）
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
            "name": "cf_step_trial",
            "arguments": {"step_id": "estimate"}
        }}),
        // id=3: 改参复跑 estimate（quantity=20 -> diff_vs_prev 必须算出数值差值）
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
            "name": "cf_step_trial",
            "arguments": {"step_id": "estimate", "overrides": {"quantity": "20"}}
        }}),
        // id=4: 参数扫频 sweep（10 / 50 / 100 一次出三组）
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {
            "name": "cf_step_trial",
            "arguments": {"step_id": "estimate", "sweep": {"param": "quantity", "values": ["10", "50", "100"]}}
        }}),
        // id=5: 故意传入非法份数，验证报错不脱敏
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {
            "name": "cf_step_trial",
            "arguments": {"step_id": "estimate", "overrides": {"quantity": "0"}}
        }}),
        // id=6: 一键转正锁定 trial-0001 -> 写 pinned.json + CHANGELOG.md
        json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {
            "name": "cf_trial_promote",
            "arguments": {"trial_id": "trial-0001", "reason": "人工核验基准单价确认通过", "approved_by": "Holo"}
        }}),
        // id=7: 试跑下游 review -> 必须自动继承 estimate 的 locked:v1(trial-0001)
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {
            "name": "cf_step_trial",
            "arguments": {"step_id": "review"}
        }}),
        // id=8: 从 estimate 向下级联试跑（downstream=true）-> 一次跑完 estimate + review
        json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": {
            "name": "cf_step_trial",
            "arguments": {"step_id": "estimate", "downstream": true, "overrides": {"quantity": "30"}}
        }}),
    ];
    let mut responses: Vec<Value> = Vec::new();
    {
        let mut stdin = child.stdin.take().unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        for m in &msgs {
            writeln!(stdin, "{}", serde_json::to_string(m).unwrap()).unwrap();
            stdin.flush().unwrap();
            if m.get("id").is_some() {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(!line.trim().is_empty(), "empty response for {m}");
                responses.push(serde_json::from_str(&line).unwrap());
            }
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "author-mcp failed: {}", String::from_utf8_lossy(&out.stderr));
    let by_id = |id: u64| -> &Value {
        responses.iter().find(|r| r["id"].as_u64() == Some(id)).unwrap()
    };

    // 验证 id=2 单步试跑成功且带 trial-0001
    let r2 = &by_id(2)["result"]["structuredContent"];
    assert_eq!(r2["ok"], true, "trial 1 failed: {r2}");
    assert_eq!(r2["trial_id"], "trial-0001");
    assert_eq!(r2["draft_only"], true);
    assert_eq!(r2["steps"][0]["output"]["total_cents"], 370);

    // 验证 id=3 数值差异 diff_vs_prev
    let r3 = &by_id(3)["result"]["structuredContent"];
    assert_eq!(r3["ok"], true, "trial 2 failed: {r3}");
    assert_eq!(r3["prev_trial_id"], "trial-0001");
    assert!(r3["diff_vs_prev"]["changed_count"].as_u64().unwrap_or(0) >= 1, "missing diff_vs_prev: {r3}");

    // 验证 id=4 sweep 三组一次返回
    let r4 = &by_id(4)["result"]["structuredContent"];
    assert_eq!(r4["ok"], true, "sweep failed: {r4}");
    assert_eq!(r4["mode"], "sweep");
    assert_eq!(r4["steps"].as_array().unwrap().len(), 3);
    assert_eq!(r4["steps"][2]["output"]["total_cents"], 1450);

    // 验证 id=5 报错不脱敏（返回真实工具错误而不是泛化文案）
    let r5 = &by_id(5)["result"]["structuredContent"];
    assert_eq!(r5["ok"], false);
    assert_ne!(r5["error"]["message"].as_str().unwrap_or(""), "External tool reported failure.");
    assert!(!r5["error"]["message"].as_str().unwrap_or("").is_empty());

    // 验证 id=6 转正锁定写入 CHANGELOG.md
    let r6 = &by_id(6)["result"]["structuredContent"];
    assert_eq!(r6["ok"], true, "promote failed: {r6}");
    assert_eq!(r6["promoted"]["version"], 1);
    let changelog = fs::read_to_string(payload_dir.join("CHANGELOG.md")).expect("CHANGELOG.md must exist");
    assert!(changelog.contains("trial-0001") && changelog.contains("Holo") && changelog.contains("人工核验基准单价确认通过"));

    // 验证 id=7 下游 review 自动继承 locked:v1(trial-0001) 且直接返回 MCP ImageContent 预览图
    let r7 = &by_id(7)["result"]["structuredContent"];
    assert_eq!(r7["ok"], true, "downstream review failed: {r7}");
    assert_eq!(r7["upstream_sources"]["estimate"], "locked:v1(trial-0001)");
    assert_eq!(r7["steps"][0]["output"]["prev_total_cents"], 370);
    assert_eq!(r7["images"].as_array().unwrap().len(), 1);
    assert_eq!(r7["images"][0]["width"], 1);
    assert_eq!(r7["images"][0]["height"], 1);
    let r7_content = by_id(7)["result"]["content"].as_array().unwrap();
    assert!(
        r7_content.iter().any(|c| c["type"] == "image" && c["mimeType"] == "image/png"),
        "cf_step_trial must attach MCP ImageContent directly: {r7_content:?}"
    );

    // 验证 id=8 downstream=true 一次跑完两步
    let r8 = &by_id(8)["result"]["structuredContent"];
    assert_eq!(r8["ok"], true, "downstream cascade failed: {r8}");
    assert_eq!(r8["mode"], "downstream");
    assert_eq!(r8["steps"].as_array().unwrap().len(), 2);

    // 2. 铁律校验：所有试跑绝不污染 R3a 正式运行记录库（author-runs/runs/ 必须为 0 条）
    let formal_runs = runs_dir.join("runs");
    if formal_runs.is_dir() {
        assert_eq!(fs::read_dir(&formal_runs).unwrap().count(), 0, "trials must NEVER write into R3a runs_root!");
    }

    // 3. 验证设计台 AuthorDesk IPC 框选批注 -> AI 通过 cf_trial_feedback 精准读回坐标与批注
    let desk = AuthorDesk::open(&author_cfg).unwrap();
    let ann_res = desk
        .handle_request(
            "author",
            json!({
                "op": "author_trial_annotate",
                "trial_id": "trial-0001",
                "image_index": 0,
                "bbox": {"x": 0.25, "y": 0.12, "w": 0.30, "h": 0.20},
                "note": "耳朵太大，再缩 15%",
                "author": "Holo"
            }),
        )
        .await
        .unwrap();
    assert_eq!(ann_res["ok"], true, "annotate failed: {ann_res}");
    let ann_id = ann_res["annotation"]["id"].as_str().unwrap().to_owned();

    let fb = cartridgeflow_relay::author_trial::read_trial_feedback(&runs_dir, Some("trial-0001"), None, true);
    assert_eq!(fb["count"], 1);
    assert_eq!(fb["annotations"][0]["id"], ann_id);
    assert_eq!(fb["annotations"][0]["note"], "耳朵太大，再缩 15%");
    assert_eq!(fb["annotations"][0]["bbox_norm"]["x"], 0.25);

    assert!(desk.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn c3_figma_flow_scaffold_live_trial_vault_open_and_deploy_to_runtime() {
    use cartridgeflow_relay::client_desk::ClientDesk;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let work = TempGuard::new("c3-figma-flow");
    let author_dir = work.path().join("author-desk");
    let cards_root = author_dir.join("payload");
    let runs_root = author_dir.join("author-runs");
    fs::create_dir_all(&cards_root).unwrap();
    fs::create_dir_all(&runs_root).unwrap();

    // 拷贝一张基础卡带作为初始工作区，初始不配 bindings.json
    let src_card = fs::read_to_string("examples/packages/print-quote/card.json").unwrap();
    let pq_dir = cards_root.join("print-quote");
    fs::create_dir_all(&pq_dir).unwrap();
    fs::write(pq_dir.join("card.json"), &src_card).unwrap();
    let pq_val = cartridgeflow_relay::card_rules::validate_card_bytes(src_card.as_bytes(), None)
        .unwrap()
        .validation_json();
    let author_cfg = author_dir.join("author.json");
    fs::write(
        &author_cfg,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root,
            "runs_root": runs_root,
            "bindings": Value::Null,
            "cards": [{
                "id": "print-quote",
                "title": "印刷报价演示",
                "path": "print-quote/card.json",
                "digest": pq_val["digest"],
                "inputs": [],
                "fixed_inputs": {"stock": "flyer", "quantity": "100"},
                "outputs": []
            }]
        }))
        .unwrap(),
    )
    .unwrap();

    let desk = AuthorDesk::open(&author_cfg).unwrap();

    // 1. 初始 catalog 诚实报告 has_bindings == false
    let cat0 = desk
        .handle_request("author", json!({"op": "catalog"}))
        .await
        .unwrap();
    assert_eq!(cat0["has_bindings"], false);

    // 2. 一句话新建可真跑骨架卡带（免重启自动写入 bindings.json 与 author.json）
    let scaf = desk
        .handle_request(
            "author",
            json!({
                "op": "author_card_scaffold",
                "card_id": "ai-radar",
                "title": "AI 热点快讯",
                "goal": "抓取最新 AI 芯片动态并整理 2 条快讯"
            }),
        )
        .await
        .unwrap();
    assert_eq!(scaf["ok"], true, "{scaf}");
    assert_eq!(scaf["card_id"], "ai-radar");

    let cat1 = desk
        .handle_request("author", json!({"op": "catalog"}))
        .await
        .unwrap();
    assert_eq!(cat1["has_bindings"], true, "新建卡带后应自动具备真实 bindings");
    assert!(
        cat1["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == "ai-radar")
    );

    // 3. 带试跑临时覆盖参数（overrides）真实执行新建卡带的 collect 步骤，验证真 Python MCP 跑出结构化数据
    let trial = desk
        .handle_request(
            "author",
            json!({
                "op": "author_step_trial",
                "step_id": "collect",
                "card": scaf["card"],
                "default_inputs": {"topic": "默认主题", "count": "3"},
                "overrides": {"topic": "量子芯片", "count": "2"},
                "downstream": false,
                "auto_upstream": true
            }),
        )
        .await
        .unwrap();
    assert_eq!(trial["ok"], true, "{trial}");
    let out_items = trial["steps"][0]["output"]["items"].as_array().unwrap();
    assert_eq!(out_items.len(), 2, "试跑临时参数 overrides.count=2 必须生效：{trial}");
    assert!(
        out_items[0]["title"].as_str().unwrap().contains("量子芯片"),
        "试跑临时参数 overrides.topic 必须生效：{trial}"
    );

    // 4. 给新卡带挂一个无生命周期松管外挂仓，验证作者设计台内直接通过 author_vault_open 本地回环打开
    let card_dir = cards_root.join("ai-radar");
    fs::create_dir_all(card_dir.join("vault_ui")).unwrap();
    fs::write(
        card_dir.join("vault_ui/studio.html"),
        "<!doctype html><html><body>author-vault-studio-ok</body></html>",
    )
    .unwrap();
    let mut slots_doc: Value =
        serde_json::from_str(&fs::read_to_string(card_dir.join("slots.json")).unwrap()).unwrap();
    slots_doc["attached_vaults"] = json!([{
        "id": "radar-lab",
        "attached_to_step": "produce",
        "title": "快讯版式仓",
        "kind": "workbench",
        "lifecycle": "stateless",
        "governance": "loose",
        "entry": "vault_ui/studio.html",
        "asset_dir": "vault_ui"
    }]);
    fs::write(
        card_dir.join("slots.json"),
        serde_json::to_string_pretty(&slots_doc).unwrap(),
    )
    .unwrap();

    let xray = desk
        .handle_request("author", json!({"op": "author_xray", "card_id": "ai-radar"}))
        .await
        .unwrap();
    assert_eq!(xray["attached_vaults"][0]["id"], "radar-lab", "{xray}");

    let vopen = desk
        .handle_request(
            "author",
            json!({"op": "author_vault_open", "card_id": "ai-radar", "vault_id": "radar-lab"}),
        )
        .await
        .unwrap();
    assert_eq!(vopen["ok"], true, "{vopen}");
    let vault_url = vopen["url"].as_str().unwrap().to_owned();
    assert!(vault_url.starts_with("http://127.0.0.1:"), "{vault_url}");
    let host_port_path = vault_url.strip_prefix("http://").unwrap();
    let (host_port, req_path) = host_port_path.split_once('/').unwrap();
    let mut s = TcpStream::connect(host_port).unwrap();
    s.write_all(
        format!("GET /{req_path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .as_bytes(),
    )
    .unwrap();
    let mut resp = String::new();
    s.read_to_string(&mut resp).unwrap();
    assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
    assert!(resp.contains("author-vault-studio-ok"), "{resp}");

    // 5. 一键部署到同级运行台（runtime-desk/runtime.json），并验证 ClientDesk::open 可直接打开运行
    let deployed = desk
        .handle_request(
            "author",
            json!({
                "op": "author_deploy_to_runtime",
                "draft": {
                    "card": scaf["card"],
                    "view_inputs": [
                        {"key": "topic", "label": "主题", "default": "AI芯片", "choices": [], "max_chars": 120, "public": true},
                        {"key": "count", "label": "条数", "default": "3", "choices": ["2", "3"], "max_chars": 8, "public": true}
                    ],
                    "view_outputs": [
                        {"label": "摘要", "pointer": "/outputs/result/summary"}
                    ]
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(deployed["ok"], true, "{deployed}");
    let rt_cfg = PathBuf::from(deployed["runtime_config"].as_str().unwrap());
    assert!(rt_cfg.is_file(), "runtime.json 必须生成：{deployed}");

    let client = ClientDesk::open(&rt_cfg).unwrap();
    let rt_cat = client
        .handle_request("runtime", json!({"op": "catalog"}))
        .await
        .unwrap();
    assert!(
        rt_cat["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == "ai-radar"),
        "部署后的运行台必须立即可见新卡带：{rt_cat}"
    );
    assert!(client.shutdown().await);
    assert!(desk.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn c3_visual_anatomy_code_entry_and_safe_code_file_reader() {
    let dir = TempGuard::new("c3-anatomy-code");
    let cards_root = dir.path().join("cards");
    let runs_root = dir.path().join("runs");
    fs::create_dir_all(&cards_root).unwrap();
    fs::create_dir_all(&runs_root).unwrap();

    // 复制真实 ai-daily-brief 卡带目录用于端到端验真
    let repo_pkg = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("packages")
        .join("ai-daily-brief");
    let dst_pkg = cards_root.join("ai-daily-brief");
    fs::create_dir_all(dst_pkg.join("motion_lib")).unwrap();
    for rel in [
        "card.json",
        "manifest.json",
        "slots.json",
        "server.py",
        "motion_lib/themes.mjs",
        "motion_lib/router.mjs",
        "motion_lib/compositor.mjs",
        "motion_lib/registry.mjs",
    ] {
        fs::copy(repo_pkg.join(rel), dst_pkg.join(rel)).unwrap();
    }

    let card_bytes = fs::read(dst_pkg.join("card.json")).unwrap();
    let card_val = cartridgeflow_relay::card_rules::validate_card_bytes(&card_bytes, None)
        .unwrap()
        .validation_json();
    let author_cfg = dir.path().join("author.json");
    fs::write(
        &author_cfg,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root,
            "runs_root": runs_root,
            "bindings": Value::Null,
            "cards": [
                {
                    "id": "ai-daily-brief",
                    "title": "AI 晨报",
                    "path": "ai-daily-brief/card.json",
                    "digest": card_val["digest"],
                    "inputs": [
                        {"key": "story_count", "label": "条数", "default": "4", "choices": ["4", "6"], "max_chars": 8},
                        {"key": "voice", "label": "音色", "default": "xiaoxiao", "choices": ["xiaoxiao", "yunxi"], "max_chars": 32},
                        {"key": "theme", "label": "主题", "default": "editorial-morning", "choices": ["editorial-morning"], "max_chars": 64},
                        {"key": "script_file", "label": "剧本来源", "default": "auto", "choices": ["auto"], "max_chars": 120}
                    ],
                    "fixed_inputs": {},
                    "outputs": [{"label": "成片", "pointer": "/outputs/brief/video_path"}]
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let desk = AuthorDesk::open(&author_cfg).unwrap();

    // 1. 验证 author_xray 返回完整的真视觉解剖 anatomy 与单节点代码/接口规范入口 code_entry
    let xray = desk
        .handle_request("author", json!({"op": "author_xray", "card_id": "ai-daily-brief"}))
        .await
        .unwrap();
    assert_eq!(xray["steps"]["build_deck"]["anatomy"]["views"][0]["kind"], "sieve", "{xray}");
    assert_eq!(xray["steps"]["build_deck"]["anatomy"]["views"][1]["kind"], "diff", "{xray}");
    assert_eq!(xray["steps"]["render_voice"]["anatomy"]["views"][0]["kind"], "lanes", "{xray}");
    assert_eq!(xray["steps"]["export_video"]["anatomy"]["views"][0]["kind"], "layers", "{xray}");

    let ce = &xray["steps"]["build_deck"]["code_entry"];
    assert_eq!(ce["file"], "server.py", "{ce}");
    assert_eq!(ce["symbol"], "build_deck", "{ce}");
    assert!(ce["start_line"].as_u64().unwrap_or(0) > 100, "{ce}");
    assert_eq!(ce["interface_spec"]["tool"], "build_deck", "{ce}");
    assert!(
        ce["anchors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["symbol"] == "_query_db_clusters" && a["start_line"].as_u64().unwrap_or(0) > 50),
        "子函数锚点必须自动解析出真实行号：{ce}"
    );

    // 2. 验证 author_read_code_file 可安全读取主脚本与子目录源码并精确高亮目标函数
    let code_res = desk
        .handle_request(
            "author",
            json!({
                "op": "author_read_code_file",
                "card_id": "ai-daily-brief",
                "file": "server.py",
                "symbol": "render_voice"
            }),
        )
        .await
        .unwrap();
    assert_eq!(code_res["ok"], true, "{code_res}");
    assert_eq!(code_res["language"], "python");
    assert!(code_res["highlight_start"].as_u64().unwrap_or(0) > 200, "{code_res}");
    assert!(code_res["content"].as_str().unwrap().contains("def render_voice("));
    assert!(
        code_res["card_files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "motion_lib/themes.mjs"),
        "{code_res}"
    );

    let sub_res = desk
        .handle_request(
            "author",
            json!({
                "op": "author_read_code_file",
                "card_id": "ai-daily-brief",
                "file": "motion_lib/themes.mjs"
            }),
        )
        .await
        .unwrap();
    assert_eq!(sub_res["ok"], true, "{sub_res}");
    assert_eq!(sub_res["language"], "javascript");

    // 3. 验证路径越界拦截（严禁读取卡带目录外文件）
    let bad_res = desk
        .handle_request(
            "author",
            json!({
                "op": "author_read_code_file",
                "card_id": "ai-daily-brief",
                "file": "../author.json"
            }),
        )
        .await
        .unwrap();
    assert_eq!(bad_res["ok"], false, "必须拦截 ../ 越界访问：{bad_res}");

    assert!(desk.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn c3_internal_flow_strategy_presets_and_stop_after_trial_contract() {
    let dir = TempGuard::new("c3-internal-flow-presets");
    let cards_root = dir.path().join("cards");
    let runs_root = dir.path().join("runs");
    fs::create_dir_all(&cards_root).unwrap();
    fs::create_dir_all(&runs_root).unwrap();

    // 1. 验证 ai-daily-brief 包（含 presets.json + internal_flow）静态整包检查通过
    let src_brief = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("packages")
        .join("ai-daily-brief");
    let inspect_pkg = cartridgeflow_relay::package_inspect(&src_brief);
    assert_eq!(inspect_pkg["ok"], true, "ai-daily-brief 整包检查失败：{inspect_pkg}");

    // 复制 ai-daily-brief 到临时工作区进行可写测试
    let dst_brief = cards_root.join("ai-daily-brief");
    fn copy_tree_p(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).unwrap();
        for entry in fs::read_dir(src).unwrap().flatten() {
            let sp = entry.path();
            let dp = dst.join(entry.file_name());
            if sp.is_dir() {
                copy_tree_p(&sp, &dp);
            } else {
                fs::copy(&sp, &dp).unwrap();
            }
        }
    }
    copy_tree_p(&src_brief, &dst_brief);

    // 再准备一张 2 步极简真实 stdio Python MCP 卡带（验证 preset_id 注入与 stop_after 裁枝实跑 + 老卡带降级）
    let mock_dir = cards_root.join("preset-echo");
    fs::create_dir_all(&mock_dir).unwrap();
    let mock_py = mock_dir.join("server.py");
    fs::write(
        &mock_py,
        r#"import json, os, sys
while True:
    raw = sys.stdin.buffer.readline()
    if not raw:
        break
    line = raw.decode("utf-8", errors="replace").strip()
    if not line:
        continue
    msg = json.loads(line)
    mid = msg.get("id")
    m = msg.get("method")
    if m == "initialize":
        resp = {"jsonrpc": "2.0", "id": mid, "result": {
            "protocolVersion": "2025-11-25",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "preset-echo", "version": "1.0"}
        }}
        sys.stdout.buffer.write((json.dumps(resp) + "\n").encode("utf-8"))
        sys.stdout.buffer.flush()
    elif m == "tools/list":
        resp = {"jsonrpc": "2.0", "id": mid, "result": {"tools": [
            {"name": "step_one", "description": "first", "inputSchema": {"type": "object", "properties": {"topic": {"type": "string"}}, "required": ["topic"]}},
            {"name": "step_two", "description": "second", "inputSchema": {"type": "object", "properties": {"prev": {"type": "object"}}, "required": ["prev"]}}
        ]}}
        sys.stdout.buffer.write((json.dumps(resp) + "\n").encode("utf-8"))
        sys.stdout.buffer.flush()
    elif m == "tools/call":
        tname = msg["params"]["name"]
        args = msg["params"].get("arguments") or {}
        if tname == "step_two":
            raise SystemExit("step_two must not run when stopped after step_one")
        pfile = os.environ.get("CF_RELAY_PRESET_FILE", "")
        pid = os.environ.get("CF_RELAY_PRESET_ID", "")
        pdoc = json.loads(open(pfile, encoding="utf-8").read()) if pfile and os.path.isfile(pfile) else {}
        s1 = (pdoc.get("steps") or {}).get("s1") or {}
        out = {
            "topic": args.get("topic", ""),
            "preset_id": pid,
            "mode_seen": s1.get("mode"),
            "guidance_seen": s1.get("guidance")
        }
        resp = {"jsonrpc": "2.0", "id": mid, "result": {
            "content": [{"type": "text", "text": json.dumps(out, ensure_ascii=False)}],
            "structuredContent": out,
            "isError": False
        }}
        sys.stdout.buffer.write((json.dumps(resp, ensure_ascii=False) + "\n").encode("utf-8"))
        sys.stdout.buffer.flush()
"#,
    )
    .unwrap();
    fs::write(
        mock_dir.join("card.json"),
        serde_json::to_string_pretty(&json!({
            "schema": "relay.card/1",
            "id": "preset-echo",
            "title": "预设裁枝验真卡",
            "inputs": { "topic": { "type": "string", "required": true } },
            "tools": {
                "t1": { "role": "echo", "name": "step_one" },
                "t2": { "role": "echo", "name": "step_two" }
            },
            "steps": [
                { "id": "s1", "tool": "t1", "args": { "topic": { "input": "topic" } } },
                { "id": "s2", "tool": "t2", "args": { "prev": { "step": "s1" } } }
            ],
            "outputs": { "final": { "type": "object", "from": { "step": "s2" } } }
        }))
        .unwrap(),
    )
    .unwrap();

    let py_cmd = if cfg!(windows) { "python" } else { "python3" };
    let py_out = std::process::Command::new(py_cmd)
        .args(["-c", "import sys; print(sys.executable)"])
        .output()
        .expect("python must be available to run mock stdio MCP");
    let python_exe = String::from_utf8_lossy(&py_out.stdout).trim().to_owned();
    assert!(Path::new(&python_exe).is_file(), "resolved python not found: {python_exe}");
    let bindings_path = dir.path().join("bindings.json");
    fs::write(
        &bindings_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.bindings/1",
            "roles": {
                "echo": {
                    "command": python_exe,
                    "args": ["-u", "-B", mock_py.to_string_lossy()],
                    "tools": ["step_one", "step_two"],
                    "pass_env": []
                }
            },
            "timeout_ms": 15000
        }))
        .unwrap(),
    )
    .unwrap();

    let brief_digest = cartridgeflow_relay::card_rules::validate_card_bytes(
        &fs::read(dst_brief.join("card.json")).unwrap(),
        None,
    )
    .unwrap()
    .validation_json()["digest"]
        .clone();
    let mock_digest = cartridgeflow_relay::card_rules::validate_card_bytes(
        &fs::read(mock_dir.join("card.json")).unwrap(),
        None,
    )
    .unwrap()
    .validation_json()["digest"]
        .clone();

    let author_cfg = dir.path().join("author.json");
    fs::write(
        &author_cfg,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root.to_string_lossy(),
            "runs_root": runs_root.to_string_lossy(),
            "bindings": bindings_path.to_string_lossy(),
            "cards": [
                {
                    "id": "ai-daily-brief",
                    "title": "AI 晨报",
                    "path": "ai-daily-brief/card.json",
                    "digest": brief_digest,
                    "inputs": [
                        {"key": "story_count", "label": "本期条数", "default": "10", "choices": ["3", "6", "10"], "max_chars": 4},
                        {"key": "voice", "label": "主播", "default": "xiaoxiao", "choices": ["xiaoxiao", "yunxi"], "max_chars": 16},
                        {"key": "theme", "label": "主题", "default": "editorial-morning", "choices": ["editorial-morning", "night-desk"], "max_chars": 24},
                        {"key": "script_file", "label": "剧本", "default": "auto", "choices": [], "max_chars": 120}
                    ],
                    "fixed_inputs": {},
                    "outputs": [{"label": "标题", "pointer": "/outputs/brief/title"}]
                },
                {
                    "id": "preset-echo",
                    "title": "预设裁枝验真卡",
                    "path": "preset-echo/card.json",
                    "digest": mock_digest,
                    "inputs": [
                        {"key": "topic", "label": "主题", "default": "默认主题", "choices": [], "max_chars": 64}
                    ],
                    "fixed_inputs": {},
                    "outputs": [{"label": "结果", "pointer": "/outputs/final/topic"}]
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let desk = AuthorDesk::open(&author_cfg).unwrap();

    // 2. 验证 ai-daily-brief 的 internal_flow（1:1 源码锚点）与 3 套策略级预设
    let xray = desk
        .handle_request("author", json!({"op": "author_xray", "card_id": "ai-daily-brief"}))
        .await
        .unwrap();
    let bflow = &xray["steps"]["build_deck"]["internal_flow"];
    assert_eq!(bflow["synthesized"], false, "{bflow}");
    assert_eq!(bflow["nodes"].as_array().unwrap().len(), 5, "{bflow}");
    assert_eq!(bflow["nodes"][0]["code_anchor"]["symbol"], "_query_db_clusters", "{bflow}");
    assert!(bflow["nodes"][0]["code_anchor"]["start_line"].as_u64().unwrap_or(0) > 50, "{bflow}");
    assert_eq!(bflow["modes"].as_array().unwrap().len(), 3, "{bflow}");

    let pdoc = &xray["presets_doc"];
    assert_eq!(pdoc["synthesized"], false, "{pdoc}");
    assert_eq!(pdoc["presets"].as_array().unwrap().len(), 3, "{pdoc}");
    let insider_plan = &pdoc["compiled_plans"]["text-insider"];
    assert_eq!(insider_plan["stop_after"], "build_deck", "{insider_plan}");
    assert_eq!(insider_plan["skipped_map"]["render_voice"], "stop_after", "{insider_plan}");
    assert_eq!(insider_plan["skipped_map"]["export_video"], "stop_after", "{insider_plan}");

    // 3. 验证非法单独旁路（下游依赖且未声明 bypassable）必须被静态拦截
    let bad_bypass = desk
        .handle_request(
            "author",
            json!({
                "op": "author_preset_compile",
                "card_id": "ai-daily-brief",
                "preset": {
                    "id": "bad-bypass",
                    "name": "非法跳过配音",
                    "inputs": {},
                    "stop_after": null,
                    "steps": {
                        "render_voice": { "enabled": false },
                        "export_video": { "enabled": true }
                    }
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(bad_bypass["ok"], false, "未声明 bypassable 的依赖节点不能单独跳过：{bad_bypass}");

    // 4. 验证无 slots.json / presets.json 的旧卡带自动合成降级 internal_flow 与默认预设
    let legacy_xray = desk
        .handle_request("author", json!({"op": "author_xray", "card_id": "preset-echo"}))
        .await
        .unwrap();
    assert_eq!(legacy_xray["steps"]["s1"]["internal_flow"]["synthesized"], true, "{legacy_xray}");
    assert_eq!(legacy_xray["presets_doc"]["synthesized"], true, "{legacy_xray}");

    // 5. 验证保存策略级预设（含提前止步 stop_after=s1 与策略口径），并真实执行 downstream 试跑验证裁枝与环境变量注入
    let saved = desk
        .handle_request(
            "author",
            json!({
                "op": "author_preset_upsert",
                "card_id": "preset-echo",
                "set_default": true,
                "preset": {
                    "id": "quick-stop",
                    "name": "极速止步版",
                    "purpose": "只跑 s1 并注入策略口径，跳过 s2",
                    "inputs": { "topic": "策略特调主题" },
                    "stop_after": "s1",
                    "steps": {
                        "s1": {
                            "enabled": true,
                            "mode": "insider_memo",
                            "guidance": "零废话内参口径"
                        },
                        "s2": { "enabled": false }
                    }
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(saved["ok"], true, "{saved}");
    assert!(mock_dir.join("presets.json").is_file());

    let mock_card = serde_json::from_slice::<Value>(&fs::read(mock_dir.join("card.json")).unwrap()).unwrap();
    let trial = desk
        .handle_request(
            "author",
            json!({
                "op": "author_step_trial",
                "step_id": "s1",
                "card": mock_card,
                "default_inputs": { "topic": "默认主题" },
                "preset_id": "quick-stop",
                "downstream": true,
                "auto_upstream": true
            }),
        )
        .await
        .unwrap();
    assert_eq!(trial["ok"], true, "预设提前止步试跑应成功且不触发 s2：{trial}");
    assert_eq!(trial["preset_id"], "quick-stop", "{trial}");
    assert_eq!(trial["stop_after"], "s1", "{trial}");
    let s1_out = &trial["steps"][0]["output"];
    assert_eq!(s1_out["topic"], "策略特调主题", "{trial}");
    assert_eq!(s1_out["preset_id"], "quick-stop", "{trial}");
    assert_eq!(s1_out["mode_seen"], "insider_memo", "{trial}");
    assert_eq!(s1_out["guidance_seen"], "零废话内参口径", "{trial}");
    assert_eq!(trial["steps"][1]["step_id"], "s2", "{trial}");
    assert_eq!(trial["steps"][1]["variant"], "skipped_by_preset:stop_after", "{trial}");

    assert!(desk.shutdown().await);
}

#[tokio::test]
async fn c3_datastore_vault_query_flag_and_sources_editor_contract() {
    let dir = temp_dir("c3-datastore-vault");
    let cards_root = dir.join("cards");
    let runs_root = dir.join("author-runs");
    let card_dir = cards_root.join("ds-demo");
    let news_dir = dir.join("news-data");
    fs::create_dir_all(&card_dir).unwrap();
    fs::create_dir_all(&runs_root).unwrap();
    fs::create_dir_all(&news_dir).unwrap();

    // 构造极简卡带与附带 datastore 外挂仓声明（含真实 SQLite .db + sources.json + 越界拦截用例）
    let card_json = json!({
        "schema": "relay.card/1",
        "id": "ds-demo",
        "title": "数据仓校验卡带",
        "tools": { "t1": { "role": "demo", "name": "echo" } },
        "inputs": {},
        "steps": [{ "id": "s1", "tool": "t1", "with": {} }],
        "outputs": { "out": { "from": "steps.s1.output" } }
    });
    fs::write(card_dir.join("card.json"), serde_json::to_vec_pretty(&card_json).unwrap()).unwrap();
    let slots_json = json!({
        "schema": "relay.slots/1",
        "card_id": "ds-demo",
        "summary": "datastore 契约测试",
        "steps": {},
        "attached_vaults": [
            {
                "id": "evidence-datastore",
                "attached_to_step": "s1",
                "title": "证据素材仓 · news.db",
                "kind": "datastore",
                "lifecycle": "stateless",
                "governance": "loose",
                "db_path": "../../news-data/news.db",
                "sources_file": "sources.json",
                "producer_card": "news-harvester",
                "producer_step": "fetch_sources"
            },
            {
                "id": "escape-vault",
                "attached_to_step": "s1",
                "title": "越界测试仓",
                "kind": "datastore",
                "db_path": "../../../../outside.db",
                "sources_file": "../../../../outside.json"
            }
        ]
    });
    fs::write(card_dir.join("slots.json"), serde_json::to_vec_pretty(&slots_json).unwrap()).unwrap();
    let sources_json = json!({
        "sources": [
            {
                "id": "openai-news",
                "name": "OpenAI Official",
                "adapter": "rss",
                "url": "https://openai.com/news/rss.xml",
                "tier": 1,
                "weight": 3.0,
                "category": "official",
                "interval_mins": 60,
                "max_items": 10,
                "require_ai_match": false
            }
        ],
        "ai_relevance_keywords": ["ai", "llm"],
        "noise_keywords": ["hiring"]
    });
    fs::write(card_dir.join("sources.json"), serde_json::to_vec_pretty(&sources_json).unwrap()).unwrap();

    // 用 Python stdlib sqlite3 写入真实 news.db（含 news_items + source_states）
    let db_path = news_dir.join("news.db");
    let py_init = r#"
import sqlite3, sys
c = sqlite3.connect(sys.argv[1])
c.execute("CREATE TABLE news_items (id INTEGER PRIMARY KEY AUTOINCREMENT, url_hash TEXT, url TEXT, title TEXT, zh_title TEXT DEFAULT '', source TEXT, category TEXT DEFAULT 'official', summary TEXT DEFAULT '', key_takeaway TEXT DEFAULT '', published_at INTEGER DEFAULT 0, fetched_at INTEGER DEFAULT 1797217466, score REAL DEFAULT 80.0, editorial_flag TEXT DEFAULT 'normal', used_in_video TEXT DEFAULT '', cluster_id TEXT DEFAULT '', primary_source_url TEXT DEFAULT '')")
c.execute("CREATE TABLE source_states (source_id TEXT PRIMARY KEY, name TEXT, last_success_at INTEGER, total_fetched INTEGER, consecutive_failures INTEGER DEFAULT 0, last_error TEXT DEFAULT '')")
c.execute("INSERT INTO news_items (url_hash, url, title, source, summary, score) VALUES ('h1', 'https://openai.com/index/demo', 'OpenAI Demo Release', 'OpenAI Official', 'Official release summary', 95.0)")
c.execute("INSERT INTO source_states (source_id, name, last_success_at, total_fetched) VALUES ('openai-news', 'OpenAI Official', 1797217466, 1)")
c.commit()
c.close()
"#;
    let py_bin = if cfg!(windows) { "python" } else { "python3" };
    let st = std::process::Command::new(py_bin)
        .args(["-B", "-c", py_init, &db_path.to_string_lossy()])
        .status()
        .expect("spawn python sqlite3");
    assert!(st.success());

    let author_cfg = dir.join("author.json");
    let cfg_doc = json!({
        "schema": "relay.desktop/1",
        "cards_root": cards_root.to_string_lossy(),
        "runs_root": runs_root.to_string_lossy(),
        "bindings": Value::Null,
        "cards": [{
            "id": "ds-demo",
            "title": "数据仓校验卡带",
            "path": "ds-demo/card.json",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "inputs": [],
            "fixed_inputs": {},
            "outputs": []
        }]
    });
    fs::write(&author_cfg, serde_json::to_vec_pretty(&cfg_doc).unwrap()).unwrap();
    let desk = AuthorDesk::open(&author_cfg).unwrap();

    // 1. 打开外挂数据仓：返回 datastore_meta 且识别真实 .db 与 sources.json
    let opened = desk
        .handle_request("author", json!({"op": "author_vault_open", "card_id": "ds-demo", "vault_id": "evidence-datastore"}))
        .await
        .unwrap();
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(opened["datastore_meta"]["db_exists"], true, "{opened}");
    assert_eq!(opened["datastore_meta"]["sources_exists"], true, "{opened}");

    // 2. 查询 .db 内容与 sources.json
    let q = desk
        .handle_request("author", json!({"op": "author_datastore_query", "card_id": "ds-demo", "vault_id": "evidence-datastore"}))
        .await
        .unwrap();
    assert_eq!(q["ok"], true, "{q}");
    assert_eq!(q["active_table"], "news_items", "{q}");
    assert_eq!(q["items"].as_array().unwrap().len(), 1, "{q}");
    assert_eq!(q["items"][0]["title"], "OpenAI Demo Release");
    assert_eq!(q["sources_config"]["sources"][0]["url"], "https://openai.com/news/rss.xml");

    // 3. 置顶标记直接写回 .db 并可复查
    let pin = desk
        .handle_request("author", json!({
            "op": "author_datastore_mutate",
            "card_id": "ds-demo",
            "vault_id": "evidence-datastore",
            "action": "set_flag",
            "id": 1,
            "flag": "pinned"
        }))
        .await
        .unwrap();
    assert_eq!(pin["ok"], true, "{pin}");
    let q2 = desk
        .handle_request("author", json!({"op": "author_datastore_query", "card_id": "ds-demo", "vault_id": "evidence-datastore", "flag": "pinned"}))
        .await
        .unwrap();
    assert_eq!(q2["flag_counts"]["pinned"], 1, "{q2}");

    // 4. 在线修改并新增数据抓取地址写入 sources.json（并拒绝非法协议）
    let bad_save = desk
        .handle_request("author", json!({
            "op": "author_datastore_mutate",
            "card_id": "ds-demo",
            "vault_id": "evidence-datastore",
            "action": "save_sources",
            "sources_config": { "sources": [{ "id": "bad", "name": "Bad", "url": "file:///etc/passwd" }] }
        }))
        .await
        .unwrap();
    assert_eq!(bad_save["ok"], false, "必须拦截非 http(s) 抓取地址：{bad_save}");

    let good_save = desk
        .handle_request("author", json!({
            "op": "author_datastore_mutate",
            "card_id": "ds-demo",
            "vault_id": "evidence-datastore",
            "action": "save_sources",
            "sources_config": {
                "sources": [
                    { "id": "openai-news", "name": "OpenAI Official", "adapter": "rss", "url": "https://openai.com/news/rss.xml", "max_items": 15 },
                    { "id": "anthropic-rss", "name": "Anthropic News", "adapter": "rss", "url": "https://www.anthropic.com/news/rss.xml", "max_items": 10 }
                ],
                "ai_relevance_keywords": ["ai", "agent"],
                "noise_keywords": ["hiring", "sponsored"]
            }
        }))
        .await
        .unwrap();
    assert_eq!(good_save["ok"], true, "{good_save}");
    assert_eq!(good_save["sources_config"]["sources"].as_array().unwrap().len(), 2);

    // 5. 拒绝越界路径（跳出工作区目录）
    let esc = desk
        .handle_request("author", json!({"op": "author_datastore_query", "card_id": "ds-demo", "vault_id": "escape-vault"}))
        .await
        .unwrap();
    assert_eq!(esc["ok"], false, "必须拦截越界 datastore 路径：{esc}");

    assert!(desk.shutdown().await);
}

#[tokio::test]
async fn c3_chat_local_media_resolver_and_os_open_security() {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let dir = temp_dir("c3-chat-media");
    let cards_root = dir.join("cards");
    let runs_root = dir.join("author-runs");
    let card_dir = cards_root.join("media-demo");
    let out_dir = card_dir.join("out");
    fs::create_dir_all(&out_dir).unwrap();
    fs::create_dir_all(&runs_root).unwrap();

    let card_json = json!({
        "schema": "relay.card/1",
        "id": "media-demo",
        "title": "会话媒体解析测试卡带",
        "tools": { "t1": { "role": "demo", "name": "echo" } },
        "inputs": {},
        "steps": [{ "id": "s1", "tool": "t1", "with": {} }],
        "outputs": { "out": { "from": "steps.s1.output" } }
    });
    fs::write(card_dir.join("card.json"), serde_json::to_vec_pretty(&card_json).unwrap()).unwrap();

    // 写入真实最小 PNG 头、一个 .json 文件和一个 .bat 脚本
    let png_path = out_dir.join("cover_demo.png");
    let png_bytes: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0];
    fs::write(&png_path, png_bytes).unwrap();
    let secret_env = out_dir.join("secret.env");
    fs::write(&secret_env, b"API_KEY=do_not_expose").unwrap();
    let bat_file = out_dir.join("danger.bat");
    fs::write(&bat_file, b"@echo off\r\necho nope\r\n").unwrap();

    let author_cfg = dir.join("author.json");
    let cfg_doc = json!({
        "schema": "relay.desktop/1",
        "cards_root": cards_root.to_string_lossy(),
        "runs_root": runs_root.to_string_lossy(),
        "bindings": Value::Null,
        "cards": [{
            "id": "media-demo",
            "title": "会话媒体解析测试卡带",
            "path": "media-demo/card.json",
            "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            "inputs": [],
            "fixed_inputs": {},
            "outputs": []
        }]
    });
    fs::write(&author_cfg, serde_json::to_vec_pretty(&cfg_doc).unwrap()).unwrap();
    let desk = AuthorDesk::open(&author_cfg).unwrap();

    let uri_png = format!("file:///{}#L1", png_path.to_string_lossy().replace('\\', "/"));
    let uri_env = format!("file:///{}", secret_env.to_string_lossy().replace('\\', "/"));
    let res = desk
        .handle_request(
            "author",
            json!({
                "op": "author_resolve_local_media",
                "card_id": "media-demo",
                "paths": [&uri_png, &uri_env, "C:/does_not_exist_12345.png"]
            }),
        )
        .await
        .unwrap();
    assert_eq!(res["ok"], true, "{res}");
    let png_info = &res["items"][&uri_png];
    assert_eq!(png_info["ok"], true, "{res}");
    assert_eq!(png_info["kind"], "image", "{res}");
    let url = png_info["url"].as_str().unwrap();
    assert!(url.starts_with("http://127.0.0.1:") && url.contains("/api/chat-media/"), "{url}");

    // 真实 HTTP GET 拉取回环 URL，确认返回 200 image/png 与完整字节
    let rest = url.strip_prefix("http://").unwrap();
    let (addr, req_path) = rest.split_once('/').unwrap();
    let mut sock = TcpStream::connect(addr).unwrap();
    write!(sock, "GET /{req_path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").unwrap();
    let mut resp_bytes = Vec::new();
    sock.read_to_end(&mut resp_bytes).unwrap();
    let split_pos = resp_bytes.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head_str = String::from_utf8_lossy(&resp_bytes[..split_pos]);
    let body_bytes = &resp_bytes[split_pos + 4..];
    assert!(head_str.contains("200 OK"), "{head_str}");
    assert!(head_str.to_ascii_lowercase().contains("content-type: image/png"), "{head_str}");
    assert_eq!(body_bytes, png_bytes);

    // 非媒体文件（.env）必须被拒绝映射为 HTTP URL
    assert_eq!(res["items"][&uri_env]["ok"], false, "必须拦截非媒体文件：{res}");
    assert_eq!(res["items"]["C:/does_not_exist_12345.png"]["ok"], false);

    // author_open_local_file 必须拦截可执行脚本 (.bat)
    let bat_open = desk
        .handle_request(
            "author",
            json!({
                "op": "author_open_local_file",
                "card_id": "media-demo",
                "path": bat_file.to_string_lossy(),
                "reveal": false
            }),
        )
        .await
        .unwrap();
    assert_eq!(bat_open["ok"], false, "必须拦截直接执行 .bat：{bat_open}");

    assert!(desk.shutdown().await);
}

#[tokio::test]
async fn c3_author_card_delete_cleans_dir_config_bindings_and_sessions() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("c3-card-delete");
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

    // 1. 安全门禁拦截非法卡带 ID
    for bad in ["../evil", "CON", "nonexistent-card"] {
        let r = author
            .handle_request("author", json!({"op": "author_card_delete", "card_id": bad}))
            .await
            .unwrap();
        assert_eq!(r["ok"], false, "bad card_id={bad} must fail: {r}");
    }

    // 2. 新建一张卡带并建立会话与检查点
    let scaf = author
        .handle_request(
            "author",
            json!({
                "op": "author_card_scaffold",
                "card_id": "short-drama-demo",
                "title": "短剧测试卡带",
                "goal": "测试创建后彻底删除"
            }),
        )
        .await
        .unwrap();
    assert_eq!(scaf["ok"], true, "{scaf}");
    let created_dir = PathBuf::from(scaf["card_dir"].as_str().unwrap());
    assert!(created_dir.is_dir());

    let sess = author
        .handle_request(
            "author",
            json!({
                "op": "agent_session_start",
                "card_id": "short-drama-demo",
                "driver_id": "cf-builtin",
                "permission_profile": "card_dev"
            }),
        )
        .await
        .unwrap();
    assert_eq!(sess["ok"], true, "{sess}");
    let sid = sess["session"]["session_id"].as_str().unwrap().to_owned();
    let _ = author
        .handle_request(
            "author",
            json!({
                "op": "agent_prompt_send",
                "card_id": "short-drama-demo",
                "session_id": sid,
                "text": "测试消息"
            }),
        )
        .await
        .unwrap();

    // 确认 catalog 可见且检查点目录已落盘
    let cat_before = author
        .handle_request("author", json!({"op": "catalog"}))
        .await
        .unwrap();
    assert!(
        cat_before["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == "short-drama-demo")
    );
    let cp_dir = prepared_dir
        .join("author-runs-sessions")
        .join("checkpoints")
        .join("short-drama-demo");
    assert!(cp_dir.is_dir());

    // 3. 一键删除卡带：验证磁盘目录、author.json、bindings.json 孤儿角色、会话/检查点及运行中 catalog 全部清理干净
    let del = author
        .handle_request(
            "author",
            json!({"op": "author_card_delete", "card_id": "short-drama-demo"}),
        )
        .await
        .unwrap();
    assert_eq!(del["ok"], true, "{del}");
    assert_eq!(del["deleted_dir"], true);
    assert_eq!(del["removed_from_config"], true);
    assert!(del["removed_sessions"].as_u64().unwrap() >= 1);
    assert!(!created_dir.exists(), "卡带目录必须已从磁盘删除");
    assert!(!cp_dir.exists(), "卡带检查点目录必须已级联删除");

    let cat_after = author
        .handle_request("author", json!({"op": "catalog"}))
        .await
        .unwrap();
    let cards_after = cat_after["cards"].as_array().unwrap();
    assert!(!cards_after.iter().any(|c| c["id"] == "short-drama-demo"));
    assert!(cards_after.iter().any(|c| c["id"] == "print-quote"), "原有卡带绝不能受影响");

    let insp_deleted = author
        .handle_request("author", json!({"op": "inspect", "card_id": "short-drama-demo"}))
        .await;
    assert!(insp_deleted.is_err(), "已删除卡带的 inspect 应被拒绝");

    let author_cfg: Value =
        serde_json::from_str(&fs::read_to_string(prepared_dir.join("author.json")).unwrap()).unwrap();
    assert!(
        !author_cfg["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == "short-drama-demo")
    );
    if let Some(b_str) = author_cfg["bindings"].as_str() {
        let b_doc: Value = serde_json::from_str(&fs::read_to_string(b_str).unwrap()).unwrap();
        let roles = b_doc["roles"].as_object().unwrap();
        assert!(!roles.contains_key("worker_short_drama_demo"));
        assert!(roles.contains_key("printer"), "其他卡带的角色绑定绝不能误删");
    }

    let sess_after = author
        .handle_request(
            "author",
            json!({"op": "agent_session_list", "card_id": "short-drama-demo"}),
        )
        .await
        .unwrap();
    assert_eq!(sess_after["sessions"].as_array().unwrap().len(), 0);

    assert!(author.shutdown().await);
}

#[tokio::test]
async fn c3_human_relay_and_shared_media_vault_e2e() {
    let work_buf = temp_dir("c3_human_relay_and_shared_media_vault_e2e");
    let work = work_buf.as_path();
    let cards_root = work.join("cards");
    let runs_root = work.join("author-runs");
    fs::create_dir_all(&cards_root).unwrap();
    fs::create_dir_all(&runs_root).unwrap();

    // 1. 构造两张共享同一个跨卡带 media_vault（../../vaults/shared-cast）的测试卡带：
    //    - card-a：2 步（step_relay 为原生 human_relay 节点，step_down 消费其真实回填文件路径）
    //    - card-b：另一张独立卡带，挂接同一个 shared-cast 共享媒体仓，验证跨卡带资产读写复用
    let card_a_dir = cards_root.join("card-a");
    let card_b_dir = cards_root.join("card-b");
    fs::create_dir_all(&card_a_dir).unwrap();
    fs::create_dir_all(&card_b_dir).unwrap();

    let server_py = card_a_dir.join("server.py");
    fs::write(
        &server_py,
        r#"
import json, os, sys
from pathlib import Path

if hasattr(sys.stdin, "reconfigure"):
    sys.stdin.reconfigure(encoding="utf-8")
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=True) + "\n")
    sys.stdout.flush()

TOOLS = [
    {
        "name": "gen_relay_kit",
        "description": "Human relay step",
        "inputSchema": {
            "type": "object",
            "properties": {"topic": {"type": "string"}},
            "required": ["topic"]
        }
    },
    {
        "name": "consume_relay",
        "description": "Downstream step consuming returned human files",
        "inputSchema": {
            "type": "object",
            "properties": {"upstream": {"type": "object"}},
            "required": ["upstream"]
        }
    }
]

while True:
    line = sys.stdin.readline()
    if not line:
        break
    line = line.strip()
    if not line:
        continue
    req = json.loads(line)
    rid = req.get("id")
    method = req.get("method")
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": rid, "result": {
            "protocolVersion": "2025-11-25",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "relay-e2e", "version": "1.0"}
        }})
    elif method == "notifications/initialized":
        continue
    elif method == "tools/list":
        send({"jsonrpc": "2.0", "id": rid, "result": {"tools": TOOLS}})
    elif method == "tools/call":
        params = req.get("params") or {}
        name = params.get("name")
        args = params.get("arguments") or {}
        if name == "gen_relay_kit":
            state_dir = Path(os.environ.get("CF_RELAY_STATE_DIR", ""))
            vault_root = Path(os.environ.get("CF_MEDIA_VAULT_ROOT", ""))
            st_file = state_dir / "step_relay.json"
            items_map = {}
            if st_file.is_file():
                items_map = (json.loads(st_file.read_text(encoding="utf-8")).get("items") or {})
            sub = items_map.get("hero_sheet") or {}
            fp = str(sub.get("file_path") or "")
            ready = bool(fp and Path(fp).is_file() and sub.get("status") != "needs_tweak")
            out = {
                "relay_status": "ready" if ready else "awaiting_human",
                "relay_completed": 1 if ready else 0,
                "relay_total": 1,
                "vault_root_seen": str(vault_root),
                "submitted_path": fp,
                "relay_items": [{
                    "id": "hero_sheet",
                    "title": "主角定妆图",
                    "media_kind": "image",
                    "prompt": f"Cinema portrait for {args.get('topic', '')}",
                    "submitted_path": fp,
                    "status": sub.get("status", "empty")
                }]
            }
            send({"jsonrpc": "2.0", "id": rid, "result": {"content": [{"type": "text", "text": json.dumps(out, ensure_ascii=False)}], "structuredContent": out}})
        elif name == "consume_relay":
            up = args.get("upstream") or {}
            sp = str(up.get("submitted_path") or "")
            out = {
                "ok": True,
                "consumed_file": sp,
                "consumed_exists": bool(sp and Path(sp).is_file()),
                "upstream_status": up.get("relay_status")
            }
            send({"jsonrpc": "2.0", "id": rid, "result": {"content": [{"type": "text", "text": json.dumps(out, ensure_ascii=False)}], "structuredContent": out}})
"#,
    )
    .unwrap();

    let card_a = json!({
        "schema": "relay.card/1",
        "id": "card-a",
        "title": "接力测试卡带 A",
        "inputs": {"topic": {"type": "string", "required": true}},
        "tools": {
            "t_relay": {"role": "relay_worker", "name": "gen_relay_kit"},
            "t_down": {"role": "relay_worker", "name": "consume_relay"}
        },
        "steps": [
            {"id": "step_relay", "tool": "t_relay", "args": {"topic": {"input": "topic"}}},
            {"id": "step_down", "tool": "t_down", "args": {"upstream": {"step": "step_relay"}}}
        ],
        "outputs": {"final": {"type": "object", "from": {"step": "step_down"}}}
    });
    let card_b = json!({
        "schema": "relay.card/1",
        "id": "card-b",
        "title": "复用共享仓卡带 B",
        "inputs": {"topic": {"type": "string", "required": true}},
        "tools": {"t_relay": {"role": "relay_worker", "name": "gen_relay_kit"}},
        "steps": [{"id": "step_b", "tool": "t_relay", "args": {"topic": {"input": "topic"}}}],
        "outputs": {"final": {"type": "object", "from": {"step": "step_b"}}}
    });
    fs::write(card_a_dir.join("card.json"), serde_json::to_vec_pretty(&card_a).unwrap()).unwrap();
    fs::write(card_b_dir.join("card.json"), serde_json::to_vec_pretty(&card_b).unwrap()).unwrap();

    let card_a_digest = cartridgeflow_relay::card_rules::validate_card_bytes(
        &fs::read(card_a_dir.join("card.json")).unwrap(),
        None,
    )
    .unwrap()
    .digest;
    let card_b_digest = cartridgeflow_relay::card_rules::validate_card_bytes(
        &fs::read(card_b_dir.join("card.json")).unwrap(),
        None,
    )
    .unwrap()
    .digest;

    let shared_vault_decl = json!({
        "id": "shared-cast",
        "kind": "media_vault",
        "title": "跨卡带共享角色仓",
        "attached_to_step": "step_relay",
        "lifecycle": "stateless",
        "vault_path": "../../vaults/shared-cast",
        "categories": ["character", "scene"]
    });
    fs::write(
        card_a_dir.join("slots.json"),
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.slots/1",
            "card_id": "card-a",
            "attached_vaults": [shared_vault_decl],
            "steps": {
                "step_relay": {
                    "freedom": "vibe",
                    "label": "角色定妆接力",
                    "human_relay": {
                        "enabled": true,
                        "mode": "image",
                        "external_tool_name": "Google Flow",
                        "external_tool_url": "https://labs.google/flow",
                        "vault_id": "shared-cast",
                        "vault_role": "read_write"
                    },
                    "internal_flow": {
                        "bypassable": true,
                        "stop_after_allowed": true,
                        "nodes": []
                    }
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        card_b_dir.join("slots.json"),
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.slots/1",
            "card_id": "card-b",
            "attached_vaults": [{
                "id": "shared-cast",
                "kind": "media_vault",
                "title": "跨卡带共享角色仓",
                "attached_to_step": "step_b",
                "lifecycle": "stateless",
                "vault_path": "../../vaults/shared-cast",
                "categories": ["character", "scene"]
            }]
        }))
        .unwrap(),
    )
    .unwrap();

    let python_exe = {
        let probe = if cfg!(windows) { "python" } else { "python3" };
        let out = std::process::Command::new(probe)
            .args(["-c", "import sys; print(sys.executable)"])
            .output()
            .expect("locate python executable");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    let bindings_path = work.join("bindings.json");
    fs::write(
        &bindings_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 30000,
            "roles": {
                "relay_worker": {
                    "command": python_exe,
                    "args": ["-u", "-B", server_py.to_string_lossy()],
                    "pass_env": ["TEMP"],
                    "tools": ["gen_relay_kit", "consume_relay"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let author_cfg = work.join("author.json");
    fs::write(
        &author_cfg,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root.to_string_lossy(),
            "runs_root": runs_root.to_string_lossy(),
            "bindings": bindings_path.to_string_lossy(),
            "cards": [
                {
                    "id": "card-a",
                    "title": "接力测试卡带 A",
                    "path": "card-a/card.json",
                    "digest": card_a_digest,
                    "fixed_inputs": {},
                    "inputs": [{"key": "topic", "label": "主题", "default": "雨夜便利店", "choices": [], "max_chars": 80}],
                    "outputs": [{"label": "消费结果路径", "pointer": "/outputs/final/consumed_file"}]
                },
                {
                    "id": "card-b",
                    "title": "复用共享仓卡带 B",
                    "path": "card-b/card.json",
                    "digest": card_b_digest,
                    "fixed_inputs": {},
                    "inputs": [{"key": "topic", "label": "主题", "default": "续集", "choices": [], "max_chars": 80}],
                    "outputs": [{"label": "接力状态", "pointer": "/outputs/final/relay_status"}]
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let author = AuthorDesk::open(&author_cfg).unwrap();

    // 2. 验证 xray 透出 human_relay 与 media_vault
    let xray = author
        .handle_request("author", json!({"op": "author_xray", "card_id": "card-a"}))
        .await
        .unwrap();
    assert_eq!(xray["steps"]["step_relay"]["human_relay"]["enabled"], true);
    assert_eq!(xray["steps"]["step_relay"]["human_relay"]["vault_id"], "shared-cast");
    assert_eq!(xray["attached_vaults"][0]["kind"], "media_vault");

    // 3. 首次向下级联试跑：尚未回填素材，必须优雅停在 step_relay（awaiting_human_step）且不崩下游
    let t1 = author
        .handle_request(
            "author",
            json!({
                "op": "author_step_trial",
                "step_id": "step_relay",
                "card": card_a,
                "default_inputs": {"topic": "雨夜便利店"},
                "downstream": true,
                "auto_upstream": true
            }),
        )
        .await
        .unwrap();
    assert_eq!(t1["ok"], true, "{t1}");
    assert_eq!(t1["awaiting_human_step"], "step_relay", "{t1}");
    assert_eq!(t1["steps"].as_array().unwrap().len(), 1, "缺素材时不应提前冲进下游导致报错");

    // 4. 安全防线：拒绝上传 .exe 非媒体文件
    let bad = author
        .handle_request(
            "author",
            json!({
                "op": "author_relay_submit_item",
                "card_id": "card-a",
                "step_id": "step_relay",
                "item_id": "hero_sheet",
                "data_base64": "TVqQAAMAAAA=",
                "file_name": "evil.exe"
            }),
        )
        .await
        .unwrap();
    assert_eq!(bad["ok"], false, "必须拒绝非媒体扩展名上传");

    // 5. 人类回传一张真实 PNG 并一键存入跨卡带共享仓 shared-cast（⭐ 满意锁定复用）
    let tiny_png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO7Z0ioAAAAASUVORK5CYII=";
    let sub = author
        .handle_request(
            "author",
            json!({
                "op": "author_relay_submit_item",
                "card_id": "card-a",
                "step_id": "step_relay",
                "item_id": "hero_sheet",
                "data_base64": tiny_png_b64,
                "file_name": "linmo_sheet.png",
                "status": "approved",
                "save_to_vault_id": "shared-cast",
                "asset_name": "主角林默",
                "asset_category": "character",
                "asset_prompt": "Lin Mo neon noir portrait"
            }),
        )
        .await
        .unwrap();
    assert_eq!(sub["ok"], true, "{sub}");
    assert_eq!(sub["items"]["hero_sheet"]["status"], "approved");
    assert_eq!(sub["items"]["hero_sheet"]["exists"], true);
    assert!(
        sub["items"]["hero_sheet"]["url"]
            .as_str()
            .unwrap_or("")
            .contains("/api/relay-media/"),
        "{sub}"
    );
    let saved_asset_id = sub["saved_vault_asset"]["id"].as_str().unwrap().to_owned();
    assert!(!saved_asset_id.is_empty());

    // 6. 跨卡带复用校验：切换到完全不同的 card-b 读取同一个 shared-cast 共享仓，必须立即可见并锁定！
    let list_from_b = author
        .handle_request(
            "author",
            json!({
                "op": "author_media_vault_list",
                "card_id": "card-b",
                "vault_id": "shared-cast",
                "locked_only": true
            }),
        )
        .await
        .unwrap();
    assert_eq!(list_from_b["ok"], true, "{list_from_b}");
    assert_eq!(list_from_b["locked_count"], 1, "{list_from_b}");
    assert_eq!(list_from_b["items"][0]["name"], "主角林默");
    assert_eq!(list_from_b["items"][0]["source_card_id"], "card-a");

    // 7. 素材齐备后再点「继续往下跑」：step_relay 返回 ready，自动级联跑通下游 step_down 并拿到真实文件路径！
    let t2 = author
        .handle_request(
            "author",
            json!({
                "op": "author_step_trial",
                "step_id": "step_relay",
                "card": card_a,
                "default_inputs": {"topic": "雨夜便利店"},
                "downstream": true,
                "auto_upstream": true
            }),
        )
        .await
        .unwrap();
    assert_eq!(t2["ok"], true, "{t2}");
    assert!(t2["awaiting_human_step"].is_null(), "素材齐备后不应再暂停：{t2}");
    let steps_out = t2["steps"].as_array().unwrap();
    assert_eq!(steps_out.len(), 2, "必须贯通 step_relay 与 step_down：{t2}");
    assert_eq!(steps_out[1]["step_id"], "step_down");
    assert_eq!(steps_out[1]["output"]["consumed_exists"], true, "{t2}");
    assert_eq!(steps_out[1]["output"]["upstream_status"], "ready");

    // 8. 测试共享仓解锁与删除
    let unlocked = author
        .handle_request(
            "author",
            json!({
                "op": "author_media_vault_mutate",
                "card_id": "card-b",
                "vault_id": "shared-cast",
                "action": "toggle_lock",
                "asset_id": saved_asset_id,
                "locked_for_reuse": false
            }),
        )
        .await
        .unwrap();
    assert_eq!(unlocked["ok"], true);
    assert_eq!(unlocked["locked_count"], 0);

    let deleted = author
        .handle_request(
            "author",
            json!({
                "op": "author_media_vault_mutate",
                "card_id": "card-b",
                "vault_id": "shared-cast",
                "action": "delete",
                "asset_id": saved_asset_id
            }),
        )
        .await
        .unwrap();
    assert_eq!(deleted["ok"], true);
    assert_eq!(deleted["total_count"], 0);

    assert!(author.shutdown().await);
}

#[tokio::test]
async fn c3_ux_lint_gate_and_native_docs_vault_contract() {
    let tmp = TempGuard::new("ux-lint-docs-vault");
    let cards_root = tmp.path().join("cards");
    let card_dir = cards_root.join("demo-story");
    let skill_dir = card_dir.join("skill");
    let refs_dir = skill_dir.join("references");
    fs::create_dir_all(&refs_dir).unwrap();

    fs::write(
        skill_dir.join("SKILL.md"),
        "---\nname: demo-story\ndescription: >-\n  测试用文档仓主手册。\n---\n\n# 主剧本规则手册\n\n这里定义核心铁律。\n",
    )
    .unwrap();
    fs::write(
        refs_dir.join("style-bible.md"),
        "# 写作圣经\n\n| 差稿 | 爆款稿 |\n|---|---|\n| 很惨 | 余额 35.5 |\n",
    )
    .unwrap();
    fs::write(
        skill_dir.join("skill_manifest.json"),
        serde_json::to_string_pretty(&json!({"title": "规则索引", "rules": ["铁律 1", "铁律 2"]})).unwrap(),
    )
    .unwrap();

    let card = json!({
        "schema": "relay.card/1",
        "id": "demo-story",
        "title": "测试故事卡带",
        "inputs": {
            "tier": {"type": "string", "required": true}
        },
        "tools": {
            "t1": {"role": "demo", "name": "run_story"}
        },
        "steps": [
            {"id": "step_one", "tool": "t1", "args": {"tier": {"input": "tier"}}}
        ],
        "outputs": {
            "res": {"type": "object", "from": {"step": "step_one"}}
        }
    });
    let card_bytes = serde_json::to_vec_pretty(&card).unwrap();
    fs::write(card_dir.join("card.json"), &card_bytes).unwrap();

    // 1. 故意缺 input_meta、缺插槽中文说明、写超长标题、未挂载 skill/ -> ux_lint 必须精准全部抓出！
    fs::write(
        card_dir.join("slots.json"),
        serde_json::to_string_pretty(&json!({
            "schema": "relay.slots/1",
            "card_id": "demo-story",
            "slots": [
                {"id": "raw_override", "kind": "single_json", "file": "ov.json"}
            ],
            "steps": {
                "step_one": {"freedom": "slot", "label": "这是一个特别特别长的黑盒大节点标题"}
            },
            "attached_vaults": []
        }))
        .unwrap(),
    )
    .unwrap();

    let view_inputs = vec![json!({
        "key": "tier",
        "label": "时长档位",
        "default": "pilot_60s",
        "choices": ["pilot_60s", "standard_3m"],
        "max_chars": 80
    })];
    let bad_lint = cartridgeflow_relay::author_agent::audit_card_ux_contract(&cards_root, &card, &view_inputs);
    assert_eq!(bad_lint["ok"], false, "{bad_lint}");
    let codes: Vec<&str> = bad_lint["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["code"].as_str())
        .collect();
    assert!(codes.contains(&"missing_choice_label"), "应抓出未注释枚举代号：{bad_lint}");
    assert!(codes.contains(&"missing_slot_human_meta"), "应抓出缺中文 title/description 的插槽：{bad_lint}");
    assert!(codes.contains(&"long_step_label"), "应抓出超长节点标题：{bad_lint}");
    assert!(codes.contains(&"unattached_docs_dir"), "应抓出未挂载的 skill/ 文档目录：{bad_lint}");

    // 2. 试跑轨迹 ux_lint：必须抓出截断省略号（…）与未翻译英文/布尔代号
    let bad_trace = cartridgeflow_relay::author_agent::audit_trial_trace_ux(&[(
        "step_one".to_owned(),
        json!({
            "data_trace": {
                "stages": [
                    {
                        "node_id": "s1",
                        "kind": "pairs",
                        "pairs": [
                            {"before_title": "镜01", "before_meta": "来源：gold_catalog", "after_text": "正文正常", "after_caption": "画面：昏暗客厅…"}
                        ]
                    },
                    {
                        "node_id": "s2",
                        "kind": "filter",
                        "kept": [{"title": "铁律4", "source": "第2幕埋线=True"}]
                    }
                ]
            }
        }),
    )]);
    assert_eq!(bad_trace["ok"], false, "{bad_trace}");
    let t_codes: Vec<&str> = bad_trace["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["code"].as_str())
        .collect();
    assert!(t_codes.contains(&"truncated_trace_field"), "{bad_trace}");
    assert!(t_codes.contains(&"raw_code_in_trace"), "{bad_trace}");

    // 3. 补齐 input_meta、插槽中文说明、短标题并声明原生 kind: "docs_vault" -> ux_lint 必须 0 告警通过！
    fs::write(
        card_dir.join("slots.json"),
        serde_json::to_string_pretty(&json!({
            "schema": "relay.slots/1",
            "card_id": "demo-story",
            "input_meta": {
                "tier": {
                    "label": "成片时长",
                    "description": "控制分镜镜数与节奏",
                    "choice_labels": {
                        "pilot_60s": "精华试播版 · 60秒",
                        "standard_3m": "完整标准版 · 3分钟"
                    }
                }
            },
            "slots": [
                {"id": "raw_override", "title": "单镜台词微调槽", "kind": "single_json", "file": "ov.json", "description": "覆盖指定镜号口播或画面"}
            ],
            "steps": {
                "step_one": {"freedom": "slot", "label": "写剧本"}
            },
            "attached_vaults": [
                {
                    "id": "demo-skill-docs",
                    "kind": "docs_vault",
                    "title": "规则与文档仓",
                    "description": "平台原生扫描目录并自动渲染 Markdown 预览",
                    "attached_to_step": "step_one",
                    "dir": "skill",
                    "file_notes": {
                        "SKILL.md": "核心主手册"
                    }
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let clean_lint = cartridgeflow_relay::author_agent::audit_card_ux_contract(&cards_root, &card, &view_inputs);
    assert_eq!(clean_lint["ok"], true, "补齐后应 0 告警通过：{clean_lint}");
    assert_eq!(clean_lint["issue_count"], 0);

    // 4. 通过真实 AuthorDesk 验证平台原生 docs_vault 列表、Markdown 读取与目录穿越拦截
    let validated = validate_bytes(&card_bytes);
    assert_eq!(validated["valid"], true, "{validated}");
    let bindings_path = tmp.path().join("bindings.json");
    let dummy_exe = std::env::current_exe().unwrap();
    fs::write(
        &bindings_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 15000,
            "roles": {
                "demo": {
                    "command": dummy_exe.to_string_lossy(),
                    "args": [],
                    "pass_env": [],
                    "tools": ["run_story"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let runs_root = tmp.path().join("runs");
    fs::create_dir_all(&runs_root).unwrap();
    let author_cfg = json!({
        "schema": "relay.desktop/1",
        "cards_root": cards_root,
        "runs_root": runs_root,
        "bindings": bindings_path,
        "cards": [
            {
                "id": "demo-story",
                "title": "测试故事卡带",
                "path": "demo-story/card.json",
                "digest": validated["digest"],
                "fixed_inputs": {},
                "inputs": view_inputs,
                "outputs": []
            }
        ]
    });
    let author_cfg_path = tmp.path().join("author.json");
    fs::write(&author_cfg_path, serde_json::to_vec_pretty(&author_cfg).unwrap()).unwrap();
    let author = AuthorDesk::open(&author_cfg_path).unwrap();

    let opened = author
        .handle_request(
            "author",
            json!({"op": "author_vault_open", "card_id": "demo-story", "vault_id": "demo-skill-docs"}),
        )
        .await
        .unwrap();
    assert_eq!(opened["ok"], true, "{opened}");
    assert!(opened["url"].is_null(), "docs_vault 走原生模态渲染，不需要外置 HTML URL");
    let meta = &opened["docs_vault_meta"];
    assert_eq!(meta["total_files"], 3, "{meta}");
    assert_eq!(meta["files"][0]["rel_path"], "SKILL.md", "SKILL.md 应优先排在第一位：{meta}");
    assert_eq!(meta["files"][0]["title"], "主剧本规则手册");
    assert!(
        meta["active_file"]["content"].as_str().unwrap_or("").contains("核心铁律"),
        "应预加载首份文档正文：{meta}"
    );

    let read_sub = author
        .handle_request(
            "author",
            json!({
                "op": "author_docs_vault_read",
                "card_id": "demo-story",
                "vault_id": "demo-skill-docs",
                "rel_path": "references/style-bible.md"
            }),
        )
        .await
        .unwrap();
    assert_eq!(read_sub["ok"], true, "{read_sub}");
    assert_eq!(read_sub["kind"], "markdown");
    assert!(read_sub["content"].as_str().unwrap().contains("余额 35.5"));

    // 安全防线：目录穿越必须拦截
    let bad_read = author
        .handle_request(
            "author",
            json!({
                "op": "author_docs_vault_read",
                "card_id": "demo-story",
                "vault_id": "demo-skill-docs",
                "rel_path": "../card.json"
            }),
        )
        .await
        .unwrap();
    assert_eq!(bad_read["ok"], false, "目录穿越必须拒绝：{bad_read}");

    assert!(author.shutdown().await);
}
