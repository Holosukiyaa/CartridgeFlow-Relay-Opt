#![allow(unused_imports)]
//! 核心底座（B3/B4）、卡带校验（C1）、目录包检查准备（C2/C2b）与单轮 MCP 端到端测试。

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

#[test]
fn b3_strict_json_enforces_bom_duplicate_keys_and_safe_integers() {
    let with_bom = b"\xEF\xBB\xBF{\"a\":1}";
    assert!(strict_json::parse_card_json(with_bom).is_err());

    let dup_keys = br#"{"a":1,"a":2}"#;
    assert!(strict_json::parse_card_json(dup_keys).is_err());

    let unsafe_int = br#"{"n":9007199254740992}"#;
    assert!(strict_json::parse_card_json(unsafe_int).is_err());

    let ok_a = strict_json::parse_card_json(br#"{"b":2,"a":1}"#).unwrap();
    let ok_b = strict_json::parse_card_json(br#"{"a":1,"b":2}"#).unwrap();
    assert_eq!(
        strict_json::canonical_digest(&ok_a).unwrap(),
        strict_json::canonical_digest(&ok_b).unwrap()
    );
}

#[test]
fn b4_safe_fs_blocks_windows_device_names_and_traversal() {
    for bad in [
        "../secret.json",
        "/abs/path.json",
        "dir/CON.json",
        "dir/CONIN$.json",
        "dir/CONOUT$.json",
        "dir/COM1.json",
        "dir/LPT\u{00B9}.json",
        "dir/trailing /a.json",
        "dir/a\\b.json",
    ] {
        assert!(
            !safe_fs::is_safe_relative_path(bad, true, false, None),
            "should reject unsafe path: {bad}"
        );
    }
    assert!(safe_fs::is_safe_relative_path("cards/print-quote.json", true, false, None));
}

#[test]
fn c1_card_validation_accepts_minimal_and_rejects_cycles_and_privacy() {
    let minimal = fs::read("schema/examples/minimal.json").unwrap();
    let res = validate_bytes(&minimal);
    assert_eq!(res["valid"], true, "minimal card should validate: {res}");

    let cyclic = serde_json::to_vec(&json!({
        "schema": "relay.card/1",
        "id": "cycle-card",
        "title": "Cycle",
        "inputs": {},
        "tools": {"t": {"role": "r", "name": "op"}},
        "steps": [
            {"id": "a", "tool": "t", "args": {"x": {"step": "b"}}},
            {"id": "b", "tool": "t", "args": {"x": {"step": "a"}}}
        ],
        "outputs": {"out": {"type": "any", "from": {"step": "a"}}}
    }))
    .unwrap();
    let cyc_res = validate_bytes(&cyclic);
    assert_eq!(cyc_res["valid"], false);
    assert_eq!(cyc_res["error"]["code"], "card.cycle");

    let private = serde_json::to_vec(&json!({
        "schema": "relay.card/1",
        "id": "priv-card",
        "title": "C:\\Users\\Alice\\secret",
        "inputs": {},
        "tools": {},
        "steps": [],
        "outputs": {}
    }))
    .unwrap();
    let priv_res = validate_bytes(&private);
    assert_eq!(priv_res["valid"], false);
    assert_eq!(priv_res["error"]["code"], "card.private");
}

#[test]
fn c2_package_inspect_and_prepare_enforce_digest_and_authority() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let pkg = Path::new("examples/packages/print-quote");
    let inspected = package_inspect(pkg);
    assert_eq!(inspected["ok"], true, "inspect failed: {inspected}");
    let digest = inspected["digest"].as_str().unwrap().to_owned();

    let work = temp_dir("pkg");
    let bad_local = work.join("empty-local.json");
    fs::write(
        &bad_local,
        serde_json::to_string(&json!({
            "schema": "relay.package-local/1",
            "programs": {
                "python": {"command": bin, "args": ["--internal-quote-mcp"]}
            },
            "grants": {},
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();

    // 1. 摘要篡改必须拒绝
    let wrong_digest = package_prepare(pkg, "sha256:0000000000000000000000000000000000000000000000000000000000000000", &bad_local, &work.join("out1"));
    assert_eq!(wrong_digest["ok"], false);
    assert_eq!(wrong_digest["error"]["code"], "package.changed");

    // 2. 缺少本机角色授权必须拒绝
    let unauth = package_prepare(pkg, &digest, &bad_local, &work.join("out2"));
    assert_eq!(unauth["ok"], false);
    assert_eq!(unauth["error"]["code"], "package.authority");

    let _ = fs::remove_dir_all(&work);
}

#[tokio::test(flavor = "current_thread")]
async fn r2_end_to_end_real_stdio_mcp_and_tool_denied() {
    // 利用 cargo 编译出的主可执行文件 --internal-quote-mcp，真实走 stdio MCP 2025-11-25 协议
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("e2e-mcp");
    let cards_dir = work.join("cards");
    let runs_dir = work.join("runs");
    fs::create_dir_all(&cards_dir).unwrap();
    fs::create_dir_all(&runs_dir).unwrap();
    fs::copy(
        "examples/packages/print-quote/card.json",
        cards_dir.join("print-quote.json"),
    )
    .unwrap();

    // 1. 成功端到端运行 + 持久记录重放 + 轨迹采集
    let bindings_ok = work.join("bindings-ok.json");
    fs::write(
        &bindings_ok,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 10000,
            "roles": {
                "printer": {
                    "command": bin,
                    "args": ["--internal-quote-mcp"],
                    "tools": ["quote_print"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let store = Arc::new(CardStore::open(&cards_dir).unwrap());
    let records = Arc::new(RecordStore::open(&runs_dir).unwrap());
    let bindings = Bindings::load_with_artifacts(&bindings_ok, &cards_dir, &runs_dir).unwrap();
    let manager = RunManager::new_persistent(store.clone(), bindings, records.clone());

    let trace = TraceCollector::new("test-quote-ok");
    let mut inputs = Map::new();
    inputs.insert("stock".into(), json!("flyer"));
    inputs.insert("quantity".into(), json!("100"));

    let res = manager
        .call_traced(
            "run-quote-1".into(),
            "print-quote.json".into(),
            inputs.clone(),
            None,
            std::future::pending(),
            Some(trace.clone()),
        )
        .await
        .unwrap();
    let body = res.structured_content.unwrap();
    assert_eq!(body["status"], "succeeded", "run failed: {body}");
    assert_eq!(body["outputs"]["quote"]["total_cents"], 1450);
    assert!(body["record_path"].is_string());

    // 同 request_id 幂等重放
    let replay = manager
        .call("run-quote-1".into(), "print-quote.json".into(), inputs, std::future::pending())
        .await
        .unwrap();
    assert_eq!(replay.structured_content.unwrap()["outputs"]["quote"]["total_cents"], 1450);
    assert!(manager.shutdown().await);

    // 轨迹中应真实记录到 R2a/R2b/R2c/R2d/R3a
    let trace_json = trace.to_trace_json();
    let rooms: Vec<&str> = trace_json["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["room_id"].as_str())
        .collect();
    for expected in ["R2", "R2a", "R2b", "R2c", "R2d", "R3a"] {
        assert!(rooms.contains(&expected), "trace missing room {expected}: {rooms:?}");
    }

    // 2. 工具未授权必须在 R2b 被拦下（绝不启动子进程）
    let bindings_deny = work.join("bindings-deny.json");
    fs::write(
        &bindings_deny,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 5000,
            "roles": {
                "printer": {
                    "command": bin,
                    "args": ["--internal-quote-mcp"],
                    "tools": ["not_quote"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let deny_mgr = RunManager::new(store, Bindings::load(&bindings_deny).unwrap());
    let mut deny_inputs = Map::new();
    deny_inputs.insert("stock".into(), json!("flyer"));
    deny_inputs.insert("quantity".into(), json!("10"));
    let deny_res = deny_mgr
        .call("deny-1".into(), "print-quote.json".into(), deny_inputs, std::future::pending())
        .await
        .unwrap();
    let deny_body = deny_res.structured_content.unwrap();
    assert_eq!(deny_body["status"], "failed");
    assert_eq!(deny_body["error"]["code"], "run.binding");
    assert!(deny_mgr.shutdown().await);

    let _ = fs::remove_dir_all(&work);
}

#[test]
fn operator_diag_log_captures_internal_reason_without_leaking_to_response() {
    let dir = TempGuard::new("operator-diag-log");
    let diag_file = dir.path().join("diag.jsonl");
    let pkg_dir = dir.path().join("pkg");
    fs::create_dir_all(&pkg_dir).unwrap();
    fs::write(pkg_dir.join("manifest.json"), "{invalid json").unwrap();

    // SAFETY: 单测显式开关并立即清理本机诊断日志环境变量
    unsafe { std::env::set_var("CF_RELAY_DIAG_LOG", &diag_file) };
    let res = cartridgeflow_relay::package_inspect(&pkg_dir);
    unsafe { std::env::remove_var("CF_RELAY_DIAG_LOG") };

    assert_eq!(res["ok"], false);
    // 对外响应保持脱敏，绝不泄露本机目录路径
    let resp_str = res.to_string();
    assert!(!resp_str.contains("operator-diag-log"), "response must stay sanitized: {resp_str}");

    // 操作者本机诊断文件收到真实根因记录
    let raw = fs::read_to_string(&diag_file).expect("operator diag log should be written");
    let entries: Vec<Value> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("diag line must be valid json"))
        .collect();
    let entry = entries
        .iter()
        .find(|e| e["root_room_id"] == "C2a")
        .expect("diag log should contain a C2a failure entry");
    assert!(!entry["message"].as_str().unwrap_or("").is_empty());
}

#[test]
fn c2b_local_json_optional_timeout_artifacts_and_mcp_json_generation() {
    let work = temp_dir("c2b-greenlight");
    let pkg = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/packages/print-quote");
    let insp = package_inspect(&pkg);
    assert_eq!(insp["ok"], true, "inspect failed: {insp}");
    let digest = insp["digest"].as_str().unwrap().to_owned();
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");

    // 1. local.json 显式声明 timeout_ms + artifacts_root="auto" -> 自动生成 stage-artifacts/、bindings.json 与 .mcp.json
    let local_ok = work.join("local-ok.json");
    fs::write(
        &local_ok,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "timeout_ms": 240000,
            "programs": {
                "python": {"command": bin, "args": ["--internal-quote-mcp"]}
            },
            "grants": {
                "printer": {
                    "tools": ["quote_print"],
                    "pass_env": [],
                    "artifacts_root": "auto"
                }
            },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();

    let out_ok = work.join("prepared-ok");
    let prep = package_prepare(&pkg, &digest, &local_ok, &out_ok);
    assert_eq!(prep["ok"], true, "prepare with timeout_ms + artifacts_root=auto failed: {prep}");
    assert!(out_ok.join("stage-artifacts").is_dir(), "stage-artifacts must be auto-created");

    let bindings: Value = serde_json::from_str(&fs::read_to_string(out_ok.join("bindings.json")).unwrap()).unwrap();
    assert_eq!(bindings["timeout_ms"], 240000);
    assert_eq!(
        PathBuf::from(bindings["roles"]["printer"]["artifacts_root"].as_str().unwrap()),
        out_ok.join("stage-artifacts")
    );

    let mcp_path = PathBuf::from(prep["mcp_config"].as_str().unwrap());
    assert_eq!(mcp_path, out_ok.join(".mcp.json"));
    let mcp: Value = serde_json::from_str(&fs::read_to_string(&mcp_path).unwrap()).unwrap();
    assert_eq!(mcp["mcpServers"]["cf-author"]["args"][0], "author-mcp");
    assert_eq!(mcp["mcpServers"]["cf-author"]["args"][1], "--config");
    assert_eq!(
        PathBuf::from(mcp["mcpServers"]["cf-author"]["args"][2].as_str().unwrap()),
        out_ok.join("author.json")
    );
    assert_eq!(mcp["mcpServers"]["cf-relay"]["args"][0], "serve");

    // 2. 越界 timeout_ms (> 1800000) 必须被拒绝（守住 R1 上限铁律）
    let local_bad_timeout = work.join("local-bad-timeout.json");
    fs::write(
        &local_bad_timeout,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "timeout_ms": 9999999,
            "programs": {
                "python": {"command": bin, "args": ["--internal-quote-mcp"]}
            },
            "grants": {
                "printer": {"tools": ["quote_print"], "pass_env": []}
            },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    let bad_t = package_prepare(&pkg, &digest, &local_bad_timeout, &work.join("prepared-bad-t"));
    assert_eq!(bad_t["ok"], false);
    assert_eq!(bad_t["error"]["code"], "package.limit");

    // 3. 不存在的 artifacts_root 路径必须被拒绝
    let local_bad_art = work.join("local-bad-art.json");
    fs::write(
        &local_bad_art,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "programs": {
                "python": {"command": bin, "args": ["--internal-quote-mcp"]}
            },
            "grants": {
                "printer": {
                    "tools": ["quote_print"],
                    "pass_env": [],
                    "artifacts_root": work.join("nonexistent-dir-xyz")
                }
            },
            "bundled_programs": []
        }))
        .unwrap(),
    )
    .unwrap();
    let bad_a = package_prepare(&pkg, &digest, &local_bad_art, &work.join("prepared-bad-a"));
    assert_eq!(bad_a["ok"], false);
    assert_eq!(bad_a["error"]["code"], "package.authority");

    // 4. 守住 C2b 铁律：对已有 prepared-ok 再次 prepare 必须拒绝覆盖
    let dup = package_prepare(&pkg, &digest, &local_ok, &out_ok);
    assert_eq!(dup["ok"], false);
    assert_eq!(dup["error"]["code"], "package.output");

    let _ = fs::remove_dir_all(&work);
}

#[test]
fn news_harvester_package_passes_static_inspection_and_slots_contract() {
    let pkg = Path::new("examples/packages/news-harvester");
    let inspected = package_inspect(pkg);
    assert_eq!(inspected["ok"], true, "{inspected}");
    assert_eq!(inspected["roles"]["harvester"]["tools"].as_array().unwrap().len(), 4);

    let slots: Value =
        serde_json::from_str(&fs::read_to_string(pkg.join("slots.json")).unwrap()).unwrap();
    assert_eq!(slots["schema"], "relay.slots/1");
    assert_eq!(slots["card_id"], "news-harvester");
    assert_eq!(slots["steps"]["fetch_sources"]["freedom"], "slot");
    assert_eq!(slots["steps"]["harvest_evidence"]["freedom"], "locked");
    assert_eq!(slots["steps"]["synthesize_dossier"]["freedom"], "vibe");
}

#[test]
fn ai_daily_broadcast_package_passes_static_inspection_and_slots_contract() {
    let pkg = Path::new("examples/packages/ai-daily-broadcast");
    let inspected = package_inspect(pkg);
    assert_eq!(inspected["ok"], true, "{inspected}");
    assert_eq!(inspected["roles"]["broadcast"]["tools"].as_array().unwrap().len(), 4);

    let card: Value =
        serde_json::from_str(&fs::read_to_string(pkg.join("card.json")).unwrap()).unwrap();
    let xray = cartridgeflow_relay::author_agent::inspect_card_xray(pkg, &card);
    assert_eq!(xray["has_slots_manifest"], true);
    assert_eq!(xray["steps"]["select_stories"]["freedom"], "locked");
    assert_eq!(xray["steps"]["compose_script"]["freedom"], "vibe");
    assert_eq!(xray["steps"]["synthesize_audio"]["freedom"], "locked");
    assert_eq!(xray["steps"]["render_broadcast"]["freedom"], "slot");

    for tpl_name in ["broadcast-obsidian.json", "editorial-ivory.json", "studio-crimson.json"] {
        let tpl: Value = serde_json::from_str(
            &fs::read_to_string(pkg.join("templates").join(tpl_name)).unwrap(),
        )
        .unwrap();
        assert!(tpl["progress_active"].is_array(), "missing progress_active in {tpl_name}");
        assert!(tpl["accent_quote"].is_array(), "missing accent_quote in {tpl_name}");
    }
}
