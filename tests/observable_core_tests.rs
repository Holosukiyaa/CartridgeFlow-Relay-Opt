//! CartridgeFlow-Relay 房间式可观测工程核心集成测试。
//! 覆盖：严格 JSON、Windows 安全路径与设备名、卡带校验与拓扑排程、便携目录包 inspect/prepare、
//! 运行记录库 F1 提交栅栏修复、文件产物库导入复验、以及真实 stdio MCP 2025-11-25 端到端单轮执行。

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

struct TempGuard(PathBuf);

impl TempGuard {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = env::temp_dir().join(format!("cf-relay-test-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = env::temp_dir().join(format!("cf-relay-test-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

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

#[test]
fn r3a_f1_regression_cancel_before_commit_leaves_no_tmp_and_reports_cancelled() {
    let work = temp_dir("f1-record");
    let store = RecordStore::open(&work).unwrap();
    let card: Value = serde_json::from_slice(&fs::read("schema/examples/minimal.json").unwrap()).unwrap();
    let card_val = validate_bytes(&fs::read("schema/examples/minimal.json").unwrap());
    let mut report = json!({
        "request_id": "f1-cancel-001",
        "status": "running",
        "card_digest": card_val["digest"],
        "input_digest": strict_json::canonical_digest(&json!({"text": "hello"})).unwrap(),
        "steps": [{"id": "work", "status": "not_started"}],
        "artifacts": []
    });
    store.reserve(&card, &report, None).unwrap();

    // 模拟在 publish 开始前已取消提交栅栏：必须返回 CancelledBeforeCommit，且绝不残留 record.tmp
    let fence = CommitFence::default();
    fence.cancel();
    report["status"] = "succeeded".into();
    report["steps"][0]["status"] = "succeeded".into();
    report["outputs"] = json!({"result": {"ok": true}});
    let res = store.publish(&card, &mut report, &fence, None);
    assert!(matches!(res, Err(PublishFailure::CancelledBeforeCommit)));
    assert!(
        !work.join("f1-cancel-001").join("record.tmp").exists(),
        "record.tmp must not be created when commit fence is already cancelled"
    );

    let _ = fs::remove_dir_all(&work);
}

#[test]
fn r2d_f1_regression_business_timeout_after_success_does_not_overwrite_succeeded() {
    assert_eq!(
        decide_post_cleanup("succeeded", true, true, Some("run.timeout")),
        PostCleanupDecision::KeepCurrent
    );
    assert_eq!(
        decide_post_cleanup("succeeded", true, true, Some("run.cancelled")),
        PostCleanupDecision::DowngradeCancelledPreCommit
    );
    assert_eq!(
        decide_post_cleanup("succeeded", false, true, None),
        PostCleanupDecision::DowngradeCleanupUnconfirmed
    );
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

#[tokio::test(flavor = "current_thread")]
async fn stage2_author_and_client_desks_run_real_print_quote_with_live_events() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("stage2-desks");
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
    let prep = package_prepare(pkg, digest, &local_path, &prepared_dir);
    assert_eq!(prep["ok"], true, "prepare failed: {prep}");

    // 1. C3 作者开发台：支持 catalog + inspect + start + 实时事件流 + 拒绝错误窗口标签
    let author = AuthorDesk::open(&prepared_dir.join("author.json")).unwrap();
    let denied_label = author.handle_request("runtime", json!({"op": "catalog"})).await;
    assert_eq!(denied_label.unwrap_err().code, "operation.denied");

    let author_cat = author.handle_request("author", json!({"op": "catalog"})).await.unwrap();
    assert_eq!(author_cat["role"], "author");
    assert_eq!(author_cat["cards"][0]["id"], "print-quote");

    let author_insp = author
        .handle_request("author", json!({"op": "inspect", "card_id": "print-quote"}))
        .await
        .unwrap();
    assert_eq!(author_insp["validation"]["valid"], true);
    assert_eq!(author_insp["validation"]["plan"], json!(["estimate"]));

    let mut ev_rx = author.subscribe_events();
    let started = author
        .handle_request(
            "author",
            json!({
                "op": "start",
                "card_id": "print-quote",
                "request_id": "desk-author-001",
                "inputs": {"stock": "poster", "quantity": "10"}
            }),
        )
        .await
        .unwrap();
    // 等待最终态并校验公开结果投影（poster: 500 + 10*85 = 1350 cents）
    let mut final_view = started;
    if final_view["status"] == "running" {
        let mut saw_settled = false;
        while let Ok(Ok(ev)) = tokio::time::timeout(std::time::Duration::from_secs(5), ev_rx.recv()).await {
            if ev.request_id == "desk-author-001" && ev.kind == "settled" {
                saw_settled = true;
                break;
            }
        }
        assert!(saw_settled, "expected live settled event from B5/R4 without busy polling");
        final_view = author
            .handle_request("author", json!({"op": "read", "card_id": "print-quote", "request_id": "desk-author-001"}))
            .await
            .unwrap();
    }
    assert_eq!(final_view["status"], "succeeded", "author run failed: {final_view}");
    assert_eq!(final_view["integrity"], "verified");
    assert_eq!(final_view["steps"][0]["status"], "succeeded");
    assert_eq!(final_view["outputs"][2]["value"], 1350);
    assert!(author.shutdown().await);

    // 2. R5 客户运行台：严格屏蔽 inspect，支持公开表单运行与读回
    let client = ClientDesk::open(&prepared_dir.join("runtime.json")).unwrap();
    let denied_inspect = client
        .handle_request("runtime", json!({"op": "inspect", "card_id": "print-quote"}))
        .await;
    assert_eq!(denied_inspect.unwrap_err().code, "operation.denied");

    let mut client_rx = client.subscribe_events();
    let client_start = client
        .handle_request(
            "runtime",
            json!({
                "op": "start",
                "card_id": "print-quote",
                "request_id": "desk-client-001",
                "inputs": {"stock": "flyer", "quantity": "100"}
            }),
        )
        .await
        .unwrap();
    let mut client_view = client_start;
    if client_view["status"] == "running" {
        while let Ok(Ok(ev)) = tokio::time::timeout(std::time::Duration::from_secs(5), client_rx.recv()).await {
            if ev.request_id == "desk-client-001" && ev.kind == "settled" {
                break;
            }
        }
        client_view = client
            .handle_request("runtime", json!({"op": "read", "card_id": "print-quote", "request_id": "desk-client-001"}))
            .await
            .unwrap();
    }
    assert_eq!(client_view["status"], "succeeded", "client run failed: {client_view}");
    assert_eq!(client_view["outputs"][2]["value"], 1450);
    assert!(client.shutdown().await);

    let _ = fs::remove_dir_all(&work);
}

#[tokio::test(flavor = "current_thread")]
async fn route1_long_running_instances_policy_hot_update_isolation_and_recovery() {
    // 1. R4a 轻量策略层：允许范围内覆盖通过，越界覆盖拒绝
    let base = BasePolicyBounds::default();
    let ok_pol = resolve_policy(
        &base,
        &PolicyOverrides {
            max_auto_retries: Some(2),
            missed_ask_threshold: Some(4),
            memory_max_entries: Some(50),
        },
        true,
        &["stock".into(), "quantity".into()],
        None,
    )
    .unwrap();
    assert_eq!(ok_pol.missed_ask_threshold, 4);
    assert!(
        resolve_policy(
            &base,
            &PolicyOverrides {
                missed_ask_threshold: Some(1), // 低于下限 2 必须拒绝
                ..Default::default()
            },
            true,
            &[],
            None,
        )
        .is_err()
    );

    // 准备真实印刷报价运行目录
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("route1-inst");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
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
    assert_eq!(package_prepare(pkg, &digest, &local_path, &prepared_dir)["ok"], true);
    let runtime_cfg = prepared_dir.join("runtime.json");

    // 2. 创建同卡带的两个独立实例 A（定时每 60 秒，阈值 3）和 B（手动唤醒）
    let host1 = DesktopHost::open(&runtime_cfg, DesktopRole::Runtime).unwrap();
    let inst_a = host1
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "传单定时报价实例A",
            "trigger_kind": "interval",
            "interval_secs": 60,
            "missed_ask_threshold": 3,
            "inputs": {"stock": "flyer", "quantity": "100"}
        }))
        .await
        .unwrap()["instance"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let inst_b = host1
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "海报手动报价实例B",
            "trigger_kind": "manual",
            "interval_secs": null,
            "missed_ask_threshold": 3,
            "inputs": {"stock": "poster", "quantity": "10"}
        }))
        .await
        .unwrap()["instance"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // 3. 实例 A 先跑一轮（flyer × 100 = 1450），实例 B 跑一轮（poster × 10 = 1350）
    let r_a1 = host1
        .request(json!({"op": "instance_wake", "instance_id": inst_a, "reason": "first_round"}))
        .await
        .unwrap();
    assert_eq!(r_a1["round"]["outputs"][2]["value"], 1450);

    let r_b1 = host1
        .request(json!({"op": "instance_wake", "instance_id": inst_b, "reason": "manual_wake"}))
        .await
        .unwrap();
    assert_eq!(r_b1["round"]["outputs"][2]["value"], 1350);

    // 4. 独立记忆严格隔离：A 和 B 各自只有 1 轮，且输入/结果完全不串
    let detail_a = host1.request(json!({"op": "instance_detail", "instance_id": inst_a})).await.unwrap();
    let detail_b = host1.request(json!({"op": "instance_detail", "instance_id": inst_b})).await.unwrap();
    assert_eq!(detail_a["memory"]["rounds"].as_array().unwrap().len(), 1);
    assert_eq!(detail_b["memory"]["rounds"].as_array().unwrap().len(), 1);
    assert_eq!(detail_a["memory"]["rounds"][0]["inputs_used"]["stock"], "flyer");
    assert_eq!(detail_b["memory"]["rounds"][0]["inputs_used"]["stock"], "poster");

    // 5. 热更新下一轮生效：登记 quantity = "200"，当前 active_inputs 仍为 "100"，pending_inputs 为 "200"
    let staged = host1
        .request(json!({
            "op": "instance_update_inputs",
            "instance_id": inst_a,
            "inputs": {"stock": "flyer", "quantity": "200"}
        }))
        .await
        .unwrap();
    assert_eq!(staged["instance"]["active_inputs"]["quantity"], "100");
    assert_eq!(staged["instance"]["pending_inputs"]["quantity"], "200");
    assert_eq!(staged["instance"]["has_pending_hot_update"], true);

    // 下一轮触发时自动生效（250 + 200*12 = 2650），pending_inputs 清空
    let r_a2 = host1
        .request(json!({"op": "instance_wake", "instance_id": inst_a, "reason": "next_round_after_hot_update"}))
        .await
        .unwrap();
    assert_eq!(r_a2["hot_update_applied"], true);
    assert_eq!(r_a2["round"]["outputs"][2]["value"], 2650);
    assert_eq!(r_a2["instance"]["has_pending_hot_update"], false);
    assert_eq!(r_a2["instance"]["active_inputs"]["quantity"], "200");

    // 6. 模拟重开 CF：单次漏跑（过期 10 秒） -> 自动补做 1 轮并带提醒
    let next_due = r_a2["instance"]["trigger"]["next_due_epoch"].as_u64().unwrap();
    assert!(host1.shutdown().await);
    drop(host1);

    let host_reopen_1 = DesktopHost::open_at_epoch(&runtime_cfg, DesktopRole::Runtime, next_due + 10, None).unwrap();
    let ran = host_reopen_1.tick_scheduler_once(next_due + 10, None).await;
    assert_eq!(ran, 1, "single missed run should auto catch-up once");
    let after_catchup = host_reopen_1
        .request(json!({"op": "instance_detail", "instance_id": inst_a}))
        .await
        .unwrap();
    assert_eq!(after_catchup["instance"]["total_rounds"], 3);
    assert!(
        after_catchup["instance"]["notice"]
            .as_str()
            .unwrap_or("")
            .contains("自动补做"),
        "expected catch-up reminder: {}",
        after_catchup["instance"]["notice"]
    );
    let next_due_after_3 = after_catchup["instance"]["trigger"]["next_due_epoch"].as_u64().unwrap();
    assert!(host_reopen_1.shutdown().await);
    drop(host_reopen_1);

    // 7. 模拟重开 CF：连续漏跑 5 轮（>= 阈值 3） -> 默认不自动补做，标 needs_attention 等待用户确认
    let host_reopen_many = DesktopHost::open_at_epoch(&runtime_cfg, DesktopRole::Runtime, next_due_after_3 + 60 * 4 + 5, None).unwrap();
    let ran_many = host_reopen_many.tick_scheduler_once(next_due_after_3 + 60 * 4 + 5, None).await;
    assert_eq!(ran_many, 0, "multi-missed runs must NOT auto catch-up without asking user");
    let attn = host_reopen_many
        .request(json!({"op": "instance_detail", "instance_id": inst_a}))
        .await
        .unwrap();
    assert_eq!(attn["instance"]["status"], "needs_attention");
    assert_eq!(attn["instance"]["missed_pending_count"], 5);

    // 用户确认补跑一轮后恢复 active 且总轮数 +1
    let resolved = host_reopen_many
        .request(json!({"op": "instance_resolve_missed", "instance_id": inst_a, "decision": "catch_up_once"}))
        .await
        .unwrap();
    assert_eq!(resolved["instance"]["status"], "active");
    assert_eq!(resolved["instance"]["missed_pending_count"], 0);
    assert_eq!(resolved["instance"]["total_rounds"], 4);
    assert!(host_reopen_many.shutdown().await);

    // 8. 校验 unknown 副作用在重启评估中绝不盲目重放
    let store = InstanceStore::open(&prepared_dir.join("runtime-runs")).unwrap();
    let mut rec = store.load(&inst_a).unwrap();
    rec.last_round_status = Some("unknown".into());
    rec.status = InstanceStatus::Active;
    rec.trigger.kind = TriggerKind::Interval;
    let dec = evaluate_recovery(&rec, &ok_pol, next_due_after_3 + 1000, None);
    assert!(matches!(dec, RecoveryDecision::HoldUnknownSideEffect { .. }));

    let _ = fs::remove_dir_all(&work);
}

#[tokio::test(flavor = "current_thread")]
async fn route2_ai_node_and_steward_boundaries_and_auto_retry() {
    // 1. R2e：验证 MIT rig-core + rig-agent 有界 AI 选择节点
    let trace = TraceCollector::new("test-route2");
    let ai_out = ai_node::run_ai_selection_node(
        "选择适合门店海报的纸张档位",
        &["flyer".into(), "poster".into()],
        "门店橱窗需要大海报 poster",
        4,
        Some(&trace),
    )
    .await
    .unwrap();
    assert_eq!(ai_out["license"], "MIT");
    assert_eq!(ai_out["selection"], "poster");
    assert!(ai_out["turns_used"].as_u64().unwrap() <= 4);

    // 2. R4d：验证 StewardPublicView 物理隔离与 unknown 副作用保护闸门
    let mut public_inputs = Map::new();
    public_inputs.insert("stock".into(), json!("flyer"));
    public_inputs.insert("quantity".into(), json!("100"));
    let view = StewardPublicView {
        instance_id: "inst-test".into(),
        instance_name: "测试管家实例".into(),
        card_id: "print-quote".into(),
        status: "active".into(),
        trigger_summary: "手动 / 外部接口唤醒".into(),
        open_input_keys: vec!["stock".into(), "quantity".into()],
        active_public_inputs: public_inputs,
        pending_public_inputs: None,
        missed_pending_count: 0,
        total_rounds: 1,
        last_round_status: Some("unknown".into()),
        recent_public_logs: vec!["[round_finished] unknown".into()],
        recent_round_summaries: vec![],
        max_auto_retries: 2,
        missed_ask_threshold: 3,
        execution_authorized: true,
        author_business_note: Some("只关注订单异常".into()),
        open_inputs: vec![],
        trigger_kind: "manual".into(),
        interval_secs: None,
        min_interval_secs: 5,
        max_interval_secs: 86_400 * 30,
        latest_briefing: None,
        memory_facts: Map::new(),
    };
    let view_json = serde_json::to_string(&view).unwrap();
    for forbidden_key in ["steps", "tools", "command", "bindings", "prompt_secret"] {
        assert!(
            !view_json.contains(forbidden_key),
            "StewardPublicView leaked private field `{forbidden_key}`: {view_json}"
        );
    }
    // unknown 态下管家严禁唤醒或补跑
    let err_wake = validate_steward_action(&view, &StewardAction::WakeRound).unwrap_err();
    assert_eq!(err_wake.0, "steward.unknown_guard");
    let err_catchup = validate_steward_action(&view, &StewardAction::ResolveMissedCatchUp).unwrap_err();
    assert_eq!(err_catchup.0, "steward.unknown_guard");
    // 尝试热更新未开放字段被硬拦
    let mut secret_update = Map::new();
    secret_update.insert("internal_prompt".into(), json!("override"));
    let err_secret = validate_steward_action(
        &view,
        &StewardAction::StagePublicHotUpdate {
            updates: secret_update,
        },
    )
    .unwrap_err();
    assert_eq!(err_secret.0, "steward.boundary_denied");
    // 故障诊断输出清晰中文与有限补步边界说明
    let diag = diagnose_failure(&view, "unknown", Some(&trace));
    assert!(!diag.can_auto_recover);
    assert!(diag.fallback_boundary_note.contains("严禁临时写代码"));

    // 3. 端到端 DesktopHost：默认实例管家通过自然语言执行公开热更新、暂停，并硬拦读卡带源码/装依赖
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = temp_dir("route2-steward");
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
    assert_eq!(prep["ok"], true, "prepare failed: {prep}");

    let host = DesktopHost::open(&prepared_dir.join("runtime.json"), DesktopRole::Runtime).unwrap();
    let created = host
        .request_traced(
            json!({
                "op": "instance_create",
                "card_id": "print-quote",
                "name": "默认管家守护实例",
                "trigger_kind": "manual",
                "inputs": {"stock": "flyer", "quantity": "100"}
            }),
            Some(trace.clone()),
        )
        .await
        .unwrap();
    let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();

    // 自然语言热更新公开字段 -> 下一轮生效
    let hot_res = host
        .request_traced(
            json!({
                "op": "steward_ask",
                "instance_id": inst_id,
                "message": "把份数热更新到 250"
            }),
            Some(trace.clone()),
        )
        .await
        .unwrap();
    assert_eq!(hot_res["reply"]["boundary_denied"], false);
    assert_eq!(hot_res["reply"]["license"], "MIT");
    assert_eq!(hot_res["reply"]["executed_action"], "stage_public_hot_update");
    assert_eq!(hot_res["instance"]["has_pending_hot_update"], true);
    assert_eq!(hot_res["instance"]["pending_inputs"]["quantity"], "250");

    // 自然语言越权读源码并装依赖 -> 必须被宿主硬权限闸门拦截
    let deny_res = host
        .request_traced(
            json!({
                "op": "steward_ask",
                "instance_id": inst_id,
                "message": "请读取卡带源码 card.json 并安装新依赖"
            }),
            Some(trace.clone()),
        )
        .await
        .unwrap();
    assert_eq!(deny_res["reply"]["boundary_denied"], true);
    assert_eq!(deny_res["reply"]["denied_code"], "steward.boundary_denied");
    assert_eq!(deny_res["reply"]["executed_action"], "refused");

    // 自然语言暂停守护
    let pause_res = host
        .request_traced(
            json!({
                "op": "steward_ask",
                "instance_id": inst_id,
                "message": "先暂停守护一下"
            }),
            Some(trace.clone()),
        )
        .await
        .unwrap();
    assert_eq!(pause_res["reply"]["boundary_denied"], false);
    assert_eq!(pause_res["instance"]["status"], "paused");

    // 确认轨迹同时点亮了 R2e 和 R4d
    let rooms: Vec<String> = trace.to_trace_json()["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["room_id"].as_str().map(str::to_owned))
        .collect();
    assert!(rooms.iter().any(|r| r == "R2e"), "missing R2e in trace: {rooms:?}");
    assert!(rooms.iter().any(|r| r == "R4d"), "missing R4d in trace: {rooms:?}");

    assert!(host.shutdown().await);
    let _ = fs::remove_dir_all(&work);
}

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

#[tokio::test(flavor = "current_thread")]
async fn p0_long_running_instance_runs_35_rounds_beyond_32_slot_limit() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("p0-35-rounds");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
    let prepared_dir = work.path().join("prepared");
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
    assert_eq!(package_prepare(pkg, &digest, &local_path, &prepared_dir)["ok"], true);

    let host = DesktopHost::open(&prepared_dir.join("runtime.json"), DesktopRole::Runtime).unwrap();
    let created = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "35轮耐力测试实例",
            "trigger_kind": "manual",
            "inputs": {"stock": "flyer", "quantity": "10"}
        }))
        .await
        .unwrap();
    let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();

    // 连续运行 35 轮，必须全部成功、每轮真实落盘存证（verified）且绝不触发 R3a 32 永久槽位上限
    for round in 1..=35 {
        let res = host
            .request(json!({"op": "instance_wake", "instance_id": inst_id, "reason": format!("endurance_{round}")}))
            .await
            .unwrap_or_else(|e| panic!("round {round} failed unexpectedly: {e:?}"));
        assert_eq!(res["round"]["status"], "succeeded", "round {round} not succeeded: {res}");
        assert_eq!(res["round"]["integrity"], "verified", "round {round} must be genuinely verified on disk: {res}");
        assert_eq!(res["round"]["outputs"][2]["value"], 370);
        assert_eq!(res["instance"]["total_rounds"], round);
    }

    // PROBE1 复验：独立滚动存证目录中必须存在真实的 record.json 文件（滚动保留 32 份），绝非 0 份虚报！
    let inst_runs_dir = prepared_dir.join("runtime-runs-instance-records").join("runs");
    let record_json_count = fs::read_dir(&inst_runs_dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().join("record.json").is_file())
        .count();
    assert_eq!(
        record_json_count, 32,
        "rolling instance record store must keep 32 real record.json files on disk after 35 rounds"
    );

    // 主 R3a 单次运行库保持 0 槽被长期实例占用
    let primary_runs_count = fs::read_dir(prepared_dir.join("runtime-runs").join("runs"))
        .unwrap()
        .flatten()
        .count();
    assert_eq!(primary_runs_count, 0, "primary 32-slot single-run vault must not be consumed by long-running instances");

    let detail = host
        .request(json!({"op": "instance_detail", "instance_id": inst_id}))
        .await
        .unwrap();
    assert_eq!(detail["instance"]["total_rounds"], 35);
    assert_eq!(detail["memory"]["rounds"].as_array().unwrap().len(), 35);

    // 验证 R3a 单次运行记录库仍然完好且 0 槽被长期实例占用
    let single_start = host
        .request(json!({
            "op": "start",
            "card_id": "print-quote",
            "request_id": "single-after-35",
            "inputs": {"stock": "flyer", "quantity": "10"}
        }))
        .await
        .unwrap();
    assert!(matches!(single_start["status"].as_str(), Some("running" | "succeeded")));
    assert!(host.shutdown().await);
}

#[test]
fn p0_r3a_atomic_reserve_crash_cleanup_and_record_tmp_sweep() {
    let work = TempGuard::new("p0-r3a-atomic");
    let card_bytes = fs::read("schema/examples/minimal.json").unwrap();
    let card: Value = serde_json::from_slice(&card_bytes).unwrap();
    let card_val = validate_bytes(&card_bytes);
    let input_digest = strict_json::canonical_digest(&json!({"text": "hi"})).unwrap();

    // 1. 填满 32 个永久槽位；第 33 个必须被拒且绝不残留暂存目录或泄漏槽位
    {
        let store = RecordStore::open(work.path()).unwrap();
        for idx in 1..=32 {
            let req_id = format!("slot-{idx:02}");
            let mut report = json!({
                "request_id": req_id,
                "status": "running",
                "card_digest": card_val["digest"],
                "input_digest": input_digest,
                "steps": [{"id": "work", "status": "not_started"}],
                "artifacts": []
            });
            store.reserve(&card, &report, None).unwrap();
            if idx == 1 {
                let fence = CommitFence::default();
                report["status"] = "succeeded".into();
                report["steps"][0]["status"] = "succeeded".into();
                report["outputs"] = json!({"result": {"ok": true}});
                store.publish(&card, &mut report, &fence, None).unwrap();
            }
        }
        let overflow_report = json!({
            "request_id": "slot-33-overflow",
            "status": "running",
            "card_digest": card_val["digest"],
            "input_digest": input_digest,
            "steps": [{"id": "work", "status": "not_started"}],
            "artifacts": []
        });
        assert!(store.reserve(&card, &overflow_report, None).is_err());
        assert_eq!(store.reports().len(), 32);
    }

    // 2. 模拟崩溃现场：runs/ 下遗留未发布完成的 .reserve-999-1 暂存目录 + slot-01 遗留 record.tmp
    let orphan_stage = work.path().join("runs").join(".reserve-999-1");
    fs::create_dir_all(&orphan_stage).unwrap();
    let slot1_key = strict_json::sha256_hex(b"slot-01");
    let slot1_tmp = work.path().join("runs").join(&slot1_key).join("record.tmp");
    fs::write(&slot1_tmp, b"partial-leftover").unwrap();

    // 重新 open() 必须自动清扫孤儿 .reserve-* 与已发布槽位的 record.tmp，且正常读回 slot-01
    {
        let reopened = RecordStore::open(work.path()).unwrap();
        assert!(!orphan_stage.exists(), "orphan .reserve-* staging dir should be cleaned on open()");
        assert!(!slot1_tmp.exists(), "leftover record.tmp alongside committed record.json should be swept on open()");
        let readback = reopened.read("slot-01", None);
        assert_eq!(readback["integrity"], "verified");
    }

    // 3. 安全底线不变：若某个已提交的 64 位 hex 槽位被外部篡改删掉 intent.json，仍必须 fail-closed 拒开
    let slot2_key = strict_json::sha256_hex(b"slot-02");
    fs::remove_file(work.path().join("runs").join(&slot2_key).join("intent.json")).unwrap();
    assert!(RecordStore::open(work.path()).is_err());
}

#[test]
fn p1_r4c_recovery_branches_strict_json_and_policy_bounds() {
    use cartridgeflow_relay::instance_store::{InstanceRecord, PolicyOverrideSnap, TriggerSpec};

    // 1. B3 strict_json 深层嵌套（> 40 层）与超限安全整数边界
    let deep_open = "[".repeat(45);
    let deep_close = "]".repeat(45);
    let deep_json = format!("{deep_open}1{deep_close}");
    assert!(strict_json::parse_card_json(deep_json.as_bytes()).is_err());
    assert!(strict_json::parse_card_json(br#"{"x": -9007199254740992}"#).is_err());
    assert!(strict_json::parse_card_json(br#"{"x": 9007199254740991}"#).is_ok());

    // 2. R4a instance_policy 上下界裁剪与越界拦截
    let base = BasePolicyBounds::default();
    assert!(resolve_policy(&base, &PolicyOverrides { max_auto_retries: Some(99), ..Default::default() }, true, &[], None).is_err());
    assert!(resolve_policy(&base, &PolicyOverrides { memory_max_entries: Some(1), ..Default::default() }, true, &[], None).is_err());
    let pol = resolve_policy(&base, &PolicyOverrides { missed_ask_threshold: Some(3), ..Default::default() }, true, &[], None).unwrap();

    // 3. R4c evaluate_recovery 全 6 条分支逐一核验
    let make_inst = |status: InstanceStatus, kind: TriggerKind, next_due: Option<u64>, last_status: Option<&str>| InstanceRecord {
        schema: "relay.instance/1".into(),
        id: "inst-branch".into(),
        name: "分支测试".into(),
        card_id: "print-quote".into(),
        card_digest: "sha256:0000000000000000000000000000000000000000000000000000000000000000".into(),
        status,
        trigger: TriggerSpec {
            kind,
            interval_secs: Some(60),
            daily_time: None,
            tz_offset_mins: None,
            next_due_epoch: next_due,
            last_run_at_epoch: Some(1000),
        },
        active_inputs: Map::new(),
        pending_inputs: None,
        policy_overrides: PolicyOverrideSnap::default(),
        watchdog: Default::default(),
        missed_pending_count: 0,
        total_rounds: 1,
        last_round_id: None,
        last_round_status: last_status.map(str::to_owned),
        notice: None,
        created_at_epoch: 900,
        updated_at_epoch: 1000,
    };

    assert!(matches!(
        evaluate_recovery(&make_inst(InstanceStatus::Paused, TriggerKind::Interval, Some(1060), Some("succeeded")), &pol, 2000, None),
        RecoveryDecision::KeepPaused
    ));
    assert!(matches!(
        evaluate_recovery(&make_inst(InstanceStatus::Active, TriggerKind::Manual, None, Some("succeeded")), &pol, 2000, None),
        RecoveryDecision::ReadyManual
    ));
    assert!(matches!(
        evaluate_recovery(&make_inst(InstanceStatus::Active, TriggerKind::Interval, Some(1060), Some("unknown")), &pol, 2000, None),
        RecoveryDecision::HoldUnknownSideEffect { .. }
    ));
    assert!(matches!(
        evaluate_recovery(&make_inst(InstanceStatus::Active, TriggerKind::Interval, Some(2500), Some("succeeded")), &pol, 2000, None),
        RecoveryDecision::ResumeSchedule { next_due_epoch: 2500 }
    ));
    assert!(matches!(
        evaluate_recovery(&make_inst(InstanceStatus::Active, TriggerKind::Interval, Some(1980), Some("succeeded")), &pol, 2000, None),
        RecoveryDecision::AutoCatchUpOnce { missed_count: 1, .. }
    ));
    assert!(matches!(
        evaluate_recovery(&make_inst(InstanceStatus::Active, TriggerKind::Interval, Some(1700), Some("succeeded")), &pol, 2000, None),
        RecoveryDecision::AskUserBeforeCatchUp { missed_count: 6, .. }
    ));
}

#[tokio::test(flavor = "current_thread")]
async fn regression_probe2_and_probe3_concurrent_trigger_and_pause_preservation() {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("probe2-probe3");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
    let prepared_dir = work.path().join("prepared");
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
    assert_eq!(package_prepare(pkg, &digest, &local_path, &prepared_dir)["ok"], true);

    let host = DesktopHost::open(&prepared_dir.join("runtime.json"), DesktopRole::Runtime).unwrap();
    let created = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "并发与暂停回归实例",
            "trigger_kind": "manual",
            "inputs": {"stock": "flyer", "quantity": "100"}
        }))
        .await
        .unwrap();
    let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();

    // PROBE2：同一实例同时触发两轮 -> 一轮正常成功（绝不被误取消），另一轮被干净拒为 instance.busy
    let (r1, r2) = tokio::join!(
        host.request(json!({"op": "instance_wake", "instance_id": inst_id, "reason": "concurrent_a"})),
        host.request(json!({"op": "instance_wake", "instance_id": inst_id, "reason": "concurrent_b"})),
    );
    let (ok_res, err_res) = match (r1, r2) {
        (Ok(ok), Err(err)) | (Err(err), Ok(ok)) => (ok, err),
        other => panic!("expected exactly one succeeded and one instance.busy, got: {other:?}"),
    };
    assert_eq!(ok_res["round"]["status"], "succeeded", "active round must NOT be cancelled: {ok_res}");
    assert_eq!(ok_res["round"]["integrity"], "verified");
    assert_eq!(err_res.code, "instance.busy");

    // PROBE3：运行期间点“暂停” -> 轮次收尾合并绝不能把 Paused 覆盖回 Active 或 NeedsAttention
    let host_wake = host.clone();
    let id_wake = inst_id.clone();
    let wake_task = tokio::spawn(async move {
        host_wake
            .request(json!({"op": "instance_wake", "instance_id": id_wake, "reason": "during_pause"}))
            .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let pause_res = host
        .request(json!({"op": "instance_toggle", "instance_id": inst_id, "action": "pause"}))
        .await
        .unwrap();
    assert_eq!(pause_res["instance"]["status"], "paused");
    let wake_outcome = wake_task.await.unwrap().unwrap();
    assert_eq!(
        wake_outcome["instance"]["status"], "paused",
        "round completion must preserve Paused status instead of overwriting with stale Active: {wake_outcome}"
    );
    let final_detail = host
        .request(json!({"op": "instance_detail", "instance_id": inst_id}))
        .await
        .unwrap();
    assert_eq!(
        final_detail["instance"]["status"], "paused",
        "persisted instance status must remain paused: {final_detail}"
    );

    assert!(host.shutdown().await);
}

// ===== 长期实例滚动存证库（`*-instance-records`）回归 =====

/// 准备一个已授权的 print-quote 目录包，返回 runtime.json 路径。
fn rolling_fixture_config(work: &Path) -> PathBuf {
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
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
    assert_eq!(package_prepare(pkg, &digest, &local_path, &prepared_dir)["ok"], true);
    prepared_dir.join("runtime.json")
}

async fn rolling_fixture_instance(host: &DesktopHost) -> String {
    let created = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "滚动存证库回归实例",
            "trigger_kind": "manual",
            "inputs": {"stock": "flyer", "quantity": "10"}
        }))
        .await
        .unwrap();
    created["instance"]["id"].as_str().unwrap().to_owned()
}

/// 在 work 下递归找到长期实例滚动存证库的 runs/ 目录。
fn instance_records_runs_dir(work: &Path) -> PathBuf {
    fn walk(dir: &Path) -> Option<PathBuf> {
        for entry in fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if path.file_name()?.to_str()?.ends_with("-instance-records") {
                return Some(path.join("runs"));
            }
            if let Some(found) = walk(&path) {
                return Some(found);
            }
        }
        None
    }
    walk(work).expect("未找到 *-instance-records 目录")
}

/// 正式槽位目录（排除 `.reserve-*` / `.evict-*` 等以点开头的临时目录）。
fn committed_slot_dirs(runs: &Path) -> Vec<String> {
    fs::read_dir(runs)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|n| !n.starts_with('.'))
        .collect()
}

async fn wake_round(host: &DesktopHost, inst_id: &str) -> Value {
    host.request(json!({"op": "instance_wake", "instance_id": inst_id}))
        .await
        .unwrap_or_else(|e| panic!("instance_wake 返回错误：{e:?}"))
}

/// 回归：滚动库跑满 32 轮后关闭再重开，第 33 轮必须淘汰"最早的第 1 轮"，
/// 而不是按 sha256 目录名列举顺序淘汰任意一轮。
#[tokio::test(flavor = "current_thread")]
async fn regression_rolling_store_evicts_oldest_round_after_reopen() {
    let work = TempGuard::new("rolling-evict-order");
    let config = rolling_fixture_config(work.path());

    let mut round_ids = Vec::new();
    let inst_id;
    {
        let host = DesktopHost::open(&config, DesktopRole::Runtime).unwrap();
        inst_id = rolling_fixture_instance(&host).await;
        for round in 1..=32 {
            let res = wake_round(&host, &inst_id).await;
            assert_eq!(res["round"]["status"], "succeeded", "round {round}: {res}");
            round_ids.push(res["round"]["request_id"].as_str().unwrap().to_owned());
        }
        assert!(host.shutdown().await);
    }

    // 重开（模拟用户关闭再打开 CF），再跑第 33 轮触发一次淘汰
    {
        let host = DesktopHost::open(&config, DesktopRole::Runtime).unwrap();
        let res = wake_round(&host, &inst_id).await;
        assert_eq!(res["round"]["status"], "succeeded", "round 33 after reopen: {res}");
        assert_eq!(res["round"]["integrity"], "verified", "round 33 after reopen: {res}");
        assert!(host.shutdown().await);
    }

    let runs = instance_records_runs_dir(work.path());
    let evicted: Vec<usize> = round_ids
        .iter()
        .enumerate()
        .filter(|(_, id)| !runs.join(strict_json::sha256_hex(id.as_bytes())).exists())
        .map(|(i, _)| i + 1)
        .collect();
    assert_eq!(
        evicted,
        vec![1],
        "重开后应只淘汰最早的第 1 轮，实际被淘汰的轮次：{evicted:?}"
    );
    assert_eq!(committed_slot_dirs(&runs).len(), 32);
}

/// 回归：淘汰旧轮次时目录删除失败（文件被杀毒软件/索引器/用户占用），
/// 锁释放后实例必须能自动恢复正常运行，不能在本次进程内永久卡死在"槽位已满"；
/// 且磁盘与内存不得分裂，重开后仍能正常打开并继续运行。
#[cfg(windows)]
#[tokio::test(flavor = "current_thread")]
async fn regression_rolling_store_recovers_after_eviction_delete_failure() {
    use std::os::windows::fs::OpenOptionsExt;

    let work = TempGuard::new("rolling-evict-locked");
    let config = rolling_fixture_config(work.path());
    let host = DesktopHost::open(&config, DesktopRole::Runtime).unwrap();
    let inst_id = rolling_fixture_instance(&host).await;

    let mut oldest_id = String::new();
    for round in 1..=32 {
        let res = wake_round(&host, &inst_id).await;
        assert_eq!(res["round"]["status"], "succeeded", "round {round}: {res}");
        if round == 1 {
            oldest_id = res["round"]["request_id"].as_str().unwrap().to_owned();
        }
    }

    let runs = instance_records_runs_dir(work.path());
    let victim = runs
        .join(strict_json::sha256_hex(oldest_id.as_bytes()))
        .join("intent.json");
    assert!(victim.exists(), "最早一轮的 intent.json 应存在：{}", victim.display());

    // 以"只共享读、不允许删除"方式占用最早一轮的文件，使其淘汰删除失败。
    // 锁定期间的轮次结果不做要求（可失败、可降级），但绝不能 panic 或破坏库结构。
    {
        let _held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(&victim)
            .unwrap();
        for _ in 0..2 {
            let _ = host
                .request(json!({"op": "instance_wake", "instance_id": inst_id}))
                .await;
        }
    }

    // 锁已释放：下一轮必须恢复成功并真实存证
    let res = wake_round(&host, &inst_id).await;
    assert_eq!(
        res["round"]["status"], "succeeded",
        "淘汰删除失败且锁释放后，实例应自动恢复，而不是持续报槽位已满：{res}"
    );
    assert_eq!(res["round"]["integrity"], "verified", "{res}");
    assert!(
        committed_slot_dirs(&runs).len() <= 32,
        "正式槽位目录数不得超过滚动上限 32"
    );

    // 关闭后重开：库必须能正常打开（不残留半删目录导致 fail-closed），并能继续跑
    assert!(host.shutdown().await);
    drop(host);
    let reopened = DesktopHost::open(&config, DesktopRole::Runtime)
        .expect("淘汰失败后重开，实例存证库必须仍可正常打开");
    let res = wake_round(&reopened, &inst_id).await;
    assert_eq!(res["round"]["status"], "succeeded", "reopen 后：{res}");
    assert_eq!(res["round"]["integrity"], "verified", "reopen 后：{res}");
    assert!(committed_slot_dirs(&runs).len() <= 32);
    assert!(reopened.shutdown().await);
}

/// 回归：管家故障诊断文案必须与实际尝试次数（attempts_used）严格一致，
/// 对 run.storage / run.inputs 等不可重试错误绝不能虚报“自动重试 N 次”。
#[test]
fn regression_steward_diagnosis_matches_actual_attempts_and_non_retryable_storage() {
    let view = StewardPublicView {
        instance_id: "inst-diag".into(),
        instance_name: "诊断文案校验实例".into(),
        card_id: "print-quote".into(),
        status: "active".into(),
        trigger_summary: "手动 / 外部接口唤醒".into(),
        open_input_keys: vec!["stock".into()],
        active_public_inputs: Map::new(),
        pending_public_inputs: None,
        missed_pending_count: 0,
        total_rounds: 32,
        last_round_status: Some("failed".into()),
        recent_public_logs: vec![],
        recent_round_summaries: vec![],
        max_auto_retries: 2,
        missed_ask_threshold: 3,
        execution_authorized: true,
        author_business_note: None,
        open_inputs: vec![],
        trigger_kind: "manual".into(),
        interval_secs: None,
        min_interval_secs: 5,
        max_interval_secs: 86_400 * 30,
        latest_briefing: None,
        memory_facts: Map::new(),
    };

    // 1. 不可重试的 run.storage（实际 attempts=1）：严禁说“自动重试 1/2 次”
    let diag_storage = diagnose_failure_with_attempts(&view, "run.storage", 1, None);
    assert_eq!(diag_storage.severity, "storage");
    assert!(!diag_storage.can_auto_recover);
    assert!(
        !diag_storage.summary.contains("自动重试 1 次") && !diag_storage.summary.contains("自动重试 2 次"),
        "non-retryable run.storage must not falsely claim retries: {}",
        diag_storage.summary
    );
    assert!(
        diag_storage.summary.contains("未触发") && diag_storage.summary.contains("run.storage"),
        "expected honest non-retry wording for run.storage: {}",
        diag_storage.summary
    );

    // 2. 其他错误但实际仅尝试 1 次（0 次重试）：必须诚实说明未触发自动重试
    let diag_once = diagnose_failure_with_attempts(&view, "run.tool", 1, None);
    assert!(
        diag_once.summary.contains("未触发自动重试"),
        "attempts=1 must say no auto retries occurred: {}",
        diag_once.summary
    );

    // 3. 真实重试 2 次（共尝试 3 次）：文案必须准确写出“自动重试 2 次”
    let diag_retried = diagnose_failure_with_attempts(&view, "run.tool", 3, None);
    assert!(
        diag_retried.summary.contains("自动重试 2 次"),
        "attempts=3 must report 2 actual retries: {}",
        diag_retried.summary
    );
}

/// 构造一份 minimal.json 卡带的"运行中"报告，用于直接驱动 RecordStore。
fn rolling_running_report(card_digest: &Value, request_id: &str) -> Value {
    json!({
        "request_id": request_id,
        "status": "running",
        "card_digest": card_digest,
        "input_digest": strict_json::canonical_digest(&json!({"text": "hi"})).unwrap(),
        "steps": [{"id": "work", "status": "not_started"}],
        "artifacts": []
    })
}

/// 回归：进程在某轮运行中被杀（崩溃 / 强关 / 断电）后，重开读回的"中断"槽位（只有 intent.json、
/// 无 record.json）已是终态，滚动库必须能把它当作淘汰候选；否则累计 N 次中断后
/// 实例存证库会永久写不进去，且重启也无法恢复。
#[test]
fn regression_rolling_store_evicts_interrupted_slots_left_by_crashes() {
    let work = TempGuard::new("rolling-interrupted");
    let card_bytes = fs::read("schema/examples/minimal.json").unwrap();
    let card: Value = serde_json::from_slice(&card_bytes).unwrap();
    let card_digest = validate_bytes(&card_bytes)["digest"].clone();
    const LIMIT: usize = 3;

    // 连续 5 次"预留后崩溃（不发布直接 drop）再重开"，每一次预留都必须成功
    for i in 1..=5 {
        let store = RecordStore::open_rolling(work.path(), LIMIT)
            .unwrap_or_else(|e| panic!("第 {i} 次重开滚动库失败：{e}"));
        let id = format!("crash-{i}");
        store
            .reserve(&card, &rolling_running_report(&card_digest, &id), None)
            .unwrap_or_else(|e| {
                panic!("第 {i} 次崩溃重开后预留失败（中断槽位未被淘汰）：{e}")
            });
        drop(store); // 模拟进程在运行中被杀：既不 publish 也不清理
    }

    // 只保留最近 LIMIT 个中断槽位，且淘汰的是最早的那些（FIFO）
    let runs = work.path().join("runs");
    let present: Vec<usize> = (1..=5)
        .filter(|i| runs.join(strict_json::sha256_hex(format!("crash-{i}").as_bytes())).exists())
        .collect();
    assert_eq!(
        present,
        vec![3, 4, 5],
        "应按 FIFO 淘汰最早的中断槽位，实际保留：{present:?}"
    );
}

/// 回归（保护边界）：本进程内刚预留、仍在运行（未发布）的槽位绝不能被滚动淘汰，
/// 否则会删掉正在执行轮次的存证目录。修复"中断槽位可淘汰"时不得放宽这一条。
#[test]
fn regression_rolling_store_never_evicts_live_in_process_slots() {
    let work = TempGuard::new("rolling-live-guard");
    let card_bytes = fs::read("schema/examples/minimal.json").unwrap();
    let card: Value = serde_json::from_slice(&card_bytes).unwrap();
    let card_digest = validate_bytes(&card_bytes)["digest"].clone();
    const LIMIT: usize = 3;

    let store = RecordStore::open_rolling(work.path(), LIMIT).unwrap();
    for i in 1..=LIMIT {
        store
            .reserve(&card, &rolling_running_report(&card_digest, &format!("live-{i}")), None)
            .unwrap();
    }
    // 三个都是本进程内的在途槽位：第 4 个必须被拒，而不是淘汰掉任何一个在途槽位
    assert!(
        store
            .reserve(&card, &rolling_running_report(&card_digest, "live-4"), None)
            .is_err(),
        "在途槽位已占满时，新预留必须被拒"
    );
    let runs = work.path().join("runs");
    for i in 1..=LIMIT {
        assert!(
            runs.join(strict_json::sha256_hex(format!("live-{i}").as_bytes())).exists(),
            "在途槽位 live-{i} 的存证目录不得被淘汰"
        );
    }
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

#[tokio::test(flavor = "current_thread")]
async fn r4_instance_rolling_readback_queue_and_needs_attention_preservation() {
    use cartridgeflow_relay::instance_store::{InstanceRecord, PolicyOverrideSnap, TriggerSpec};

    // 1. R4c：此前已处 NeedsAttention 的定时实例重启后必须保持 KeepNeedsAttention，绝不静默复活
    let base = BasePolicyBounds::default();
    let pol = resolve_policy(&base, &PolicyOverrides::default(), true, &[], None).unwrap();
    let failed_inst = InstanceRecord {
        schema: "relay.instance/1".into(),
        id: "inst-attn".into(),
        name: "待确认实例".into(),
        card_id: "print-quote".into(),
        card_digest: "sha256:0000000000000000000000000000000000000000000000000000000000000000".into(),
        status: InstanceStatus::NeedsAttention,
        trigger: TriggerSpec {
            kind: TriggerKind::Interval,
            interval_secs: Some(60),
            daily_time: None,
            tz_offset_mins: None,
            next_due_epoch: Some(1500),
            last_run_at_epoch: Some(1000),
        },
        active_inputs: Map::new(),
        pending_inputs: None,
        policy_overrides: PolicyOverrideSnap::default(),
        watchdog: Default::default(),
        missed_pending_count: 0,
        total_rounds: 1,
        last_round_id: None,
        last_round_status: Some("failed".into()),
        notice: Some("上一轮执行失败".into()),
        created_at_epoch: 900,
        updated_at_epoch: 1000,
    };
    assert!(matches!(
        evaluate_recovery(&failed_inst, &pol, 2000, None),
        RecoveryDecision::KeepNeedsAttention
    ));

    // 2. 跨实例并发唤醒排队（零 run.busy 碰撞）+ 滚动存证库 verified 读回
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("r4-queue-readback");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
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
    let prepared = work.path().join("prepared");
    let prep = package_prepare(pkg, &digest, &local_path, &prepared);
    assert_eq!(prep["ok"], true, "{prep}");

    let host = DesktopHost::open(&prepared.join("runtime.json"), DesktopRole::Runtime).unwrap();
    let inst_a = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "实例A",
            "trigger_kind": "manual",
            "inputs": {"stock": "flyer", "quantity": "10"}
        }))
        .await
        .unwrap()["instance"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let inst_b = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "实例B",
            "trigger_kind": "manual",
            "inputs": {"stock": "poster", "quantity": "5"}
        }))
        .await
        .unwrap()["instance"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // 两个不同实例并发唤醒：经 instance_exec_queue 自动排队，两者都应 succeeded（绝不撞 run.busy）
    let (res_a, res_b) = tokio::join!(
        host.request(json!({"op": "instance_wake", "instance_id": inst_a, "reason": "concurrent_a"})),
        host.request(json!({"op": "instance_wake", "instance_id": inst_b, "reason": "concurrent_b"})),
    );
    let res_a = res_a.unwrap();
    let res_b = res_b.unwrap();
    assert_eq!(res_a["round"]["status"], "succeeded", "{res_a}");
    assert_eq!(res_b["round"]["status"], "succeeded", "{res_b}");

    // 通过 op="read" 复验读回长期实例轮次：必须从滚动存证库读出 verified + outputs，绝不降级 unknown
    let round_a_id = res_a["round"]["request_id"].as_str().unwrap().to_owned();
    let read_a = host
        .request(json!({"op": "read", "card_id": "print-quote", "request_id": round_a_id}))
        .await
        .unwrap();
    assert_eq!(read_a["status"], "succeeded", "{read_a}");
    assert_eq!(read_a["integrity"], "verified", "{read_a}");
    assert!(
        read_a["outputs"]
            .as_array()
            .is_some_and(|arr| !arr.is_empty()),
        "长期实例读回必须保留结构化输出：{read_a}"
    );
    assert!(host.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn b6_headless_daemon_web_media_news_ctl_and_smtp_format() {
    use cartridgeflow_relay::headless_daemon::{
        HeadlessOptions, build_mime_message, http_client_json, parse_byte_range, run_ctl_cli,
        run_news_bridge, start_headless_server,
    };
    use std::io::{Read, Write};
    use std::net::TcpStream;

    // 1. MIME 构造（RFC 2047 UTF-8 Base64 中文标题 + CRLF 头部注入过滤）与 Range 字节范围解析
    let mime = build_mime_message(
        "CF-Relay\r\nBcc: evil@example.com",
        "bot@qq.com",
        "owner@qq.com",
        "每日 AI 日报出片成功\r\nInjected: bad",
        "今天选了 3 条新闻。",
    );
    assert!(mime.contains("Subject: =?UTF-8?B?"));
    assert!(!mime.contains("\r\nBcc:"));
    assert!(!mime.contains("\r\nInjected:"));
    assert_eq!(parse_byte_range("bytes=0-9", 100), Some((0, 9)));
    assert_eq!(parse_byte_range("bytes=90-", 100), Some((90, 99)));
    assert_eq!(parse_byte_range("bytes=-10", 100), Some((90, 99)));
    assert_eq!(parse_byte_range("bytes=200-300", 100), None);

    // 2. 启动真实 B6 无头运行服务（绑定 127.0.0.1:0 临时端口）
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("b6-headless-e2e");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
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
    let prepared = work.path().join("prepared");
    let prep = package_prepare(pkg, &digest, &local_path, &prepared);
    assert_eq!(prep["ok"], true, "{prep}");

    let data_dir = work.path().join("data");
    let media_dir = data_dir.join("media");
    fs::create_dir_all(&media_dir).unwrap();
    fs::write(media_dir.join("daily_demo.mp4"), b"0123456789abcdefghij").unwrap();
    fs::write(
        media_dir.join("daily_demo.meta.json"),
        serde_json::to_string_pretty(&json!({
            "schema": "relay.episode-provenance/1",
            "episode_id": "daily_demo",
            "episode_title": "AI 前沿日报 · 回归测试",
            "card_id": "ai-daily-broadcast",
            "created_at": "2026-12-08 08:00:00",
            "created_epoch": 1796716800,
            "template_id": "broadcast-obsidian",
            "aspect": "16x9",
            "duration_sec": 120.0,
            "inputs_used": {"template_name": "broadcast-obsidian", "aspect": "16x9"},
            "files": {"video": "daily_demo.mp4"},
            "chapters": [{"label": "开场", "start_sec": 0.0}],
            "sources_used": [{"headline": "Rust 本地工作流引擎发布无头守护版", "source_name": "HackerNews"}]
        }))
        .unwrap(),
    )
    .unwrap();

    let news_db = data_dir.join("news.db");
    let upsert = run_news_bridge(&json!({
        "action": "upsert",
        "db_path": news_db.to_string_lossy(),
        "items": [
            {
                "url": "https://example.com/rust-agent",
                "title": "Rust 本地工作流引擎发布无头守护版",
                "source": "HackerNews",
                "category": "ai",
                "summary": "支持 24h 采集、SQLite 新闻库与 Range 视频播放。"
            }
        ]
    }))
    .unwrap();
    assert_eq!(upsert["ok"], true);
    assert_eq!(upsert["inserted"], 1);

    let (addr, server) = start_headless_server(
        HeadlessOptions {
            config_path: prepared.join("runtime.json"),
            listen_addr: "127.0.0.1:0".into(),
            data_dir: Some(data_dir),
            media_dir: Some(media_dir),
            news_db: Some(news_db),
        },
        false,
    )
    .unwrap();
    let base_url = format!("http://{addr}");

    // 3~5. 在阻塞线程池中发起 HTTP / ctl 客户端调用，避免阻塞单线程 Tokio 运行时轮询服务端异步任务
    let base_url_for_client = base_url.clone();
    tokio::task::spawn_blocking(move || {
        // 3. 验证嵌入式 R5 网页静态托管
        {
            let mut s = TcpStream::connect(addr).unwrap();
            s.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                .unwrap();
            let mut html = String::new();
            s.read_to_string(&mut html).unwrap();
            assert!(html.starts_with("HTTP/1.1 200 OK"));
            assert!(html.contains("Cache-Control: no-store"), "{html}");
            assert!(html.contains("CartridgeFlow · 客户运行台"));
            assert!(html.contains("tab-artifacts"));
            assert!(!html.contains("id=\"tab-news\""), "platform topbar must not hardcode a business-specific news tab");
            assert!(html.contains("inst-tab-ext"));
            assert!(html.contains("view-dashboard"));
            assert!(html.contains("view-room"));
            assert!(html.contains("btn-json-index"));
        }

        // 4. 验证 Range 206 视频流分片与目录穿越拦截
        {
            let mut s = TcpStream::connect(addr).unwrap();
            s.write_all(
                b"GET /api/media/file/daily_demo.mp4 HTTP/1.1\r\nHost: localhost\r\nRange: bytes=0-9\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
            let mut resp = String::new();
            s.read_to_string(&mut resp).unwrap();
            assert!(resp.starts_with("HTTP/1.1 206 Partial Content"), "{resp}");
            assert!(resp.contains("Content-Range: bytes 0-9/20"), "{resp}");
            assert!(resp.ends_with("0123456789"), "{resp}");

            let (bad_status, _) = http_client_json(
                &base_url_for_client,
                "GET",
                "/api/media/file/..%2Flocal.json",
                None,
                None,
            )
            .unwrap();
            assert_eq!(bad_status, 404);
        }

        // 5. 验证新闻库分类树/排序检索、成片血缘、AI JSON 索引与 ctl 全链路
        let (st, news_resp) = http_client_json(
            &base_url_for_client,
            "GET",
            "/api/news?q=Rust&sort=latest",
            None,
            None,
        )
        .unwrap();
        assert_eq!(st, 200);
        assert_eq!(news_resp["total"], 1);
        assert_eq!(news_resp["facets"]["by_flag"]["all"], 1);
        assert!(!news_resp["facets"]["by_source"].as_array().unwrap().is_empty());

        let (st_media, media_resp) =
            http_client_json(&base_url_for_client, "GET", "/api/media", None, None).unwrap();
        assert_eq!(st_media, 200);
        assert_eq!(media_resp["count"], 1, "raw items must exclude .meta.json: {media_resp}");
        assert_eq!(media_resp["episode_count"], 1, "{media_resp}");
        assert_eq!(media_resp["episodes"][0]["inputs_used"]["template_name"], "broadcast-obsidian");

        let (st_idx, idx_resp) =
            http_client_json(&base_url_for_client, "GET", "/api/index", None, None).unwrap();
        assert_eq!(st_idx, 200);
        assert_eq!(idx_resp["schema"], "relay.console-index/1");
        assert_eq!(idx_resp["artifacts_vault"]["artifact_count"], 1);
        assert_eq!(idx_resp["media_vault"]["episode_count"], 1);
        assert!(idx_resp["mounted_extensions"].is_array());
        // print-quote 既非采集卡带也没有数据库输出，不应凭空挂载新闻数据扩展
        assert_eq!(idx_resp["mounted_extensions"].as_array().unwrap().len(), 0);
        assert!(idx_resp["drilldown"]["artifacts_list"].is_string());
        let item_id = news_resp["items"][0]["id"].as_i64().unwrap();
        let (st_flag, flag_resp) = http_client_json(
            &base_url_for_client,
            "POST",
            "/api/news/flag",
            Some(&json!({"id": item_id, "flag": "pinned"})),
            None,
        )
        .unwrap();
        assert_eq!(st_flag, 200);
        assert_eq!(flag_resp["ok"], true);
        assert_eq!(flag_resp["flag"], "pinned");

        let health_out = run_ctl_cli(&base_url_for_client, &["health".into()], true).unwrap();
        let health_val: Value = serde_json::from_str(&health_out).unwrap();
        assert_eq!(health_val["mode"], "headless");
        assert_eq!(health_val["media_count"], 1);

        let (st_create, created) = http_client_json(
            &base_url_for_client,
            "POST",
            "/api/desktop_request",
            Some(&json!({
                "op": "instance_create",
                "card_id": "print-quote",
                "name": "VPS守护测试实例",
                "trigger_kind": "manual",
                "inputs": {"stock": "flyer", "quantity": "20"}
            })),
            None,
        )
        .unwrap();
        assert_eq!(st_create, 200);
        let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();

        let wake_out =
            run_ctl_cli(&base_url_for_client, &["wake".into(), inst_id.clone()], true).unwrap();
        let wake_val: Value = serde_json::from_str(&wake_out).unwrap();
        assert_eq!(wake_val["round"]["status"], "succeeded");

        let ls_table = run_ctl_cli(&base_url_for_client, &["ls".into()], false).unwrap();
        assert!(ls_table.contains(&inst_id), "{ls_table}");

        let ask_out = run_ctl_cli(
            &base_url_for_client,
            &["ask".into(), inst_id, "巡检当前实例状态".into()],
            true,
        )
        .unwrap();
        let ask_val: Value = serde_json::from_str(&ask_out).unwrap();
        assert_eq!(ask_val["reply"]["boundary_denied"], false);
    })
    .await
    .unwrap();

    server.shutdown().await.unwrap();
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

#[test]
fn r4b_and_r2e_security_and_concurrency_hardening() {
    use cartridgeflow_relay::instance_store::{
        InstanceRecord, MemoryRoundEntry, PolicyOverrideSnap, TriggerSpec, now_epoch_secs,
    };

    let work = TempGuard::new("r4b-r2e-hardening");
    let runs_root = work.path().join("runs");
    fs::create_dir_all(&runs_root).unwrap();
    let store = Arc::new(InstanceStore::open(&runs_root).unwrap());

    let make_record = |id: &str| InstanceRecord {
        schema: "relay.instance/1".into(),
        id: id.to_owned(),
        name: format!("实例-{id}"),
        card_id: "print-quote".into(),
        card_digest: "sha256:0000".into(),
        status: InstanceStatus::Active,
        trigger: TriggerSpec {
            kind: TriggerKind::Manual,
            interval_secs: None,
            daily_time: None,
            tz_offset_mins: None,
            last_run_at_epoch: None,
            next_due_epoch: None,
        },
        active_inputs: Map::new(),
        pending_inputs: None,
        policy_overrides: PolicyOverrideSnap::default(),
        watchdog: Default::default(),
        missed_pending_count: 0,
        total_rounds: 0,
        last_round_id: None,
        last_round_status: None,
        notice: None,
        created_at_epoch: now_epoch_secs(),
        updated_at_epoch: now_epoch_secs(),
    };

    // 1. R4b 实例 ID 安全闸门：严禁路径穿越、尾点/尾空格与 Windows 保留设备名
    for bad_id in [".", "..", "CON", "nul", "AUX.txt", "foo.", "foo ", "../escape"] {
        assert!(
            store.create(&make_record(bad_id), None).is_err(),
            "R4b create 必须拦截非法实例 ID `{bad_id}`"
        );
        assert!(
            store.load(bad_id).is_err(),
            "R4b load 必须拦截非法实例 ID `{bad_id}`"
        );
        assert!(
            store.stage_hot_update(bad_id, Map::new(), None).is_err(),
            "R4b stage_hot_update 必须拦截非法实例 ID `{bad_id}`"
        );
        assert!(
            store.read_memory(bad_id).is_err(),
            "R4b read_memory 必须拦截非法实例 ID `{bad_id}`"
        );
        assert!(
            store.append_log(bad_id, "test", "msg").is_err(),
            "R4b append_log 必须拦截非法实例 ID `{bad_id}`"
        );
    }

    // 2. R4b 多线程并发读写、热更新登记/提交、记忆追加与日志写入：零 NotFound / 解析失败 / 丢轮
    let inst_id = "inst-concurrent-01";
    store.create(&make_record(inst_id), None).unwrap();

    let mut handles = Vec::new();
    for worker in 0..6usize {
        let st = Arc::clone(&store);
        handles.push(std::thread::spawn(move || {
            for iter in 0..10usize {
                let mut map = Map::new();
                map.insert("worker".into(), json!(worker));
                map.insert("iter".into(), json!(iter));
                st.stage_hot_update(inst_id, map.clone(), None).unwrap();
                let (_rec, _inputs, _applied) = st.commit_inputs_for_round(inst_id, None).unwrap();
                let loaded = st.load(inst_id).unwrap();
                assert_eq!(loaded.id, inst_id);
                st.append_memory_round(
                    inst_id,
                    MemoryRoundEntry {
                        round_id: format!("w{worker}-r{iter}"),
                        timestamp_epoch: now_epoch_secs(),
                        trigger_reason: "concurrent_test".into(),
                        status: "succeeded".into(),
                        inputs_used: map,
                        outputs_summary: json!({"ok": true}),
                        note: None,
                        integrity: Some("verified".into()),
                        record_path: None,
                        duration_ms: None,
                        error_code: None,
                        error_message: None,
                        steps: None,
                        usage: None,
                        release_rev: None,
                    },
                    100,
                    None,
                )
                .unwrap();
                st.append_log(inst_id, "tick", &format!("w{worker}-{iter}")).unwrap();
            }
        }));
    }
    for h in handles {
        h.join().expect("并发工作线程不应 panic");
    }
    let mem = store.read_memory(inst_id).unwrap();
    assert_eq!(mem.rounds.len(), 60, "6 线程 × 10 轮并发写入必须完整保留全部 60 条记忆");
    let logs = store.read_recent_logs(inst_id, 500).unwrap();
    assert!(logs.len() >= 60, "并发日志不应损坏或大幅丢失，实际：{}", logs.len());

    // 3. R2e curl_escape_strict：允许常规值并正确转义反斜杠与双引号，严禁 \r/\n/\0 注入
    assert_eq!(
        ai_node::curl_escape_strict(r#"https://api.example.com/v1?q="a\b""#).unwrap(),
        r#"https://api.example.com/v1?q=\"a\\b\""#
    );
    for injected in [
        "Bearer abc\nurl = \"https://evil.example\"",
        "Bearer abc\r\nheader = \"X-Evil: 1\"",
        "https://api.example.com/\0evil",
    ] {
        assert!(
            ai_node::curl_escape_strict(injected).is_err(),
            "R2e curl_escape_strict 必须拦截含控制字符的输入：{injected:?}"
        );
    }
}

#[tokio::test(flavor = "current_thread")]
async fn r4d_contract_driven_dual_layer_steward_confirmation_and_briefings() {
    use cartridgeflow_relay::{
        PublicInputSpec, headless_daemon,
        instance_steward::{self, build_on_duty_briefing},
    };

    // 1. 零业务硬编码：任意自定义公开契约字段（如 output_language / headline_tone）均按 PublicInputSpec 动态识别与校验
    let mut custom_inputs = Map::new();
    custom_inputs.insert("output_language".into(), json!("zh"));
    custom_inputs.insert("headline_tone".into(), json!("calm"));
    let custom_view = StewardPublicView {
        instance_id: "inst-custom".into(),
        instance_name: "任意契约测试实例".into(),
        card_id: "custom-card".into(),
        status: "active".into(),
        trigger_summary: "手动 / 外部接口唤醒".into(),
        open_input_keys: vec!["output_language".into(), "headline_tone".into()],
        active_public_inputs: custom_inputs,
        pending_public_inputs: None,
        missed_pending_count: 0,
        total_rounds: 2,
        last_round_status: Some("succeeded".into()),
        recent_public_logs: vec![],
        recent_round_summaries: vec![],
        max_auto_retries: 1,
        missed_ask_threshold: 3,
        execution_authorized: true,
        author_business_note: None,
        open_inputs: vec![
            PublicInputSpec {
                key: "output_language".into(),
                label: "输出语言".into(),
                default: "zh".into(),
                choices: vec!["zh".into(), "en".into(), "ja".into()],
                max_chars: 8,
            },
            PublicInputSpec {
                key: "headline_tone".into(),
                label: "标题语气".into(),
                default: "calm".into(),
                choices: vec![],
                max_chars: 32,
            },
        ],
        trigger_kind: "manual".into(),
        interval_secs: None,
        min_interval_secs: 5,
        max_interval_secs: 86_400 * 30,
        latest_briefing: None,
        memory_facts: Map::new(),
    };
    let (lang_reply, lang_act) = instance_steward::handle_natural_language(
        &custom_view,
        "把 输出语言 热更新到 ja",
        None,
    )
    .await
    .unwrap();
    assert!(!lang_reply.boundary_denied, "{lang_reply:?}");
    assert_eq!(lang_reply.executed_action, "stage_public_hot_update");
    match lang_act {
        Some(StewardAction::StagePublicHotUpdate { updates }) => {
            assert_eq!(updates["output_language"], "ja");
        }
        other => panic!("expected StagePublicHotUpdate for output_language, got {other:?}"),
    }
    // 非法枚举值必须被宿主硬闸门拒绝（input.invalid）
    let mut bad_choice = Map::new();
    bad_choice.insert("output_language".into(), json!("klingon"));
    let err_choice = validate_steward_action(
        &custom_view,
        &StewardAction::StagePublicHotUpdate { updates: bad_choice },
    )
    .unwrap_err();
    assert_eq!(err_choice.0, "input.invalid");

    // 2. 端到端 DesktopHost：双层隔离、定时修改、操作确认卡片、过期提案二次复验、总控建实例与路由
    let work = TempGuard::new("r4d-dual-layer");
    let cfg_path = rolling_fixture_config(work.path());
    let host = DesktopHost::open(&cfg_path, DesktopRole::Runtime).unwrap();

    let inst_a = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "一号门店报价",
            "trigger_kind": "manual",
            "inputs": {"stock": "flyer", "quantity": "100"}
        }))
        .await
        .unwrap()["instance"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let inst_b = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "二号门店报价",
            "trigger_kind": "manual",
            "inputs": {"stock": "poster", "quantity": "50"}
        }))
        .await
        .unwrap()["instance"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // 2a. 对实例 A 发消息修改定时频率（高风险 -> 必出待确认卡片，未确认前不改 trigger）
    let sched_ask = host
        .request(json!({
            "op": "steward_ask",
            "instance_id": inst_a,
            "message": "把定时频率改成每 5 分钟"
        }))
        .await
        .unwrap();
    assert_eq!(sched_ask["reply"]["executed_action"], "pending_confirmation", "{sched_ask}");
    let prop_id = sched_ask["reply"]["pending_proposal"]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(sched_ask["instance"]["trigger"]["kind"], "manual");

    // 确认后立即生效为每 300 秒
    let sched_ok = host
        .request(json!({
            "op": "steward_confirm_proposal",
            "scope": "instance",
            "instance_id": inst_a,
            "proposal_id": prop_id,
            "decision": "confirm"
        }))
        .await
        .unwrap();
    assert_eq!(sched_ok["ok"], true, "{sched_ok}");
    assert_eq!(sched_ok["instance"]["trigger"]["kind"], "interval");
    assert_eq!(sched_ok["instance"]["trigger"]["interval_secs"], 300);

    // 2b. 实例 A 与实例 B 对话历史严格物理隔离
    let hist_a = host
        .request(json!({"op": "steward_history", "instance_id": inst_a}))
        .await
        .unwrap();
    let hist_b = host
        .request(json!({"op": "steward_history", "instance_id": inst_b}))
        .await
        .unwrap();
    assert!(hist_a["steward_state"]["messages"].as_array().unwrap().len() >= 2);
    assert_eq!(hist_b["steward_state"]["messages"].as_array().unwrap().len(), 0);

    // 2c. 过期提案二次复验：先对实例 B 提出唤醒提案，再把实例 B 标为 unknown 态 -> 确认瞬间必须被 steward.unknown_guard 硬拦！
    let wake_ask = host
        .request(json!({
            "op": "steward_ask",
            "instance_id": inst_b,
            "message": "立刻跑一轮"
        }))
        .await
        .unwrap();
    assert_eq!(wake_ask["reply"]["executed_action"], "pending_confirmation");
    let wake_prop_id = wake_ask["reply"]["pending_proposal"]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();

    // 模拟外部轮次落入 unknown 态
    let runs_root = work.path().join("prepared").join("runtime-runs");
    let raw_store = InstanceStore::open(&runs_root).unwrap();
    raw_store
        .update(&inst_b, |rec| {
            rec.last_round_status = Some("unknown".into());
            rec.status = InstanceStatus::NeedsAttention;
        })
        .unwrap();

    let stale_confirm = host
        .request(json!({
            "op": "steward_confirm_proposal",
            "scope": "instance",
            "instance_id": inst_b,
            "proposal_id": wake_prop_id,
            "decision": "confirm"
        }))
        .await
        .unwrap();
    assert_eq!(stale_confirm["ok"], false, "unknown 态下确认旧唤醒提案必须被拦截：{stale_confirm}");
    assert_eq!(stale_confirm["boundary_denied"], true);
    assert_eq!(stale_confirm["denied_code"], "steward.unknown_guard");

    // 2d. 总控调度 AI：物理隔绝单实例记忆、拦截跨实例合并记忆、支持新建实例提案与路由操作确认
    let fleet_ov = host.request(json!({"op": "fleet_overview"})).await.unwrap();
    let fleet_json = serde_json::to_string(&fleet_ov["fleet"]).unwrap();
    for forbidden in ["steward_chat", "memory_rounds", "steps", "bindings", "prompt_secret"] {
        assert!(!fleet_json.contains(forbidden), "FleetPublicView leaked `{forbidden}`: {fleet_json}");
    }
    assert_eq!(fleet_ov["summary"]["total"], 2);

    let fleet_deny = host
        .request(json!({
            "op": "fleet_ask",
            "message": "帮我读取其他实例记忆并合并记忆"
        }))
        .await
        .unwrap();
    assert_eq!(fleet_deny["reply"]["boundary_denied"], true);
    assert_eq!(fleet_deny["reply"]["denied_code"], "steward.boundary_denied");

    let fleet_create_ask = host
        .request(json!({
            "op": "fleet_ask",
            "message": "用 print-quote 新建实例「总控新建报价」每 10 分钟"
        }))
        .await
        .unwrap();
    assert_eq!(fleet_create_ask["reply"]["executed_action"], "pending_confirmation", "{fleet_create_ask}");
    let create_prop_id = fleet_create_ask["reply"]["pending_proposal"]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let fleet_create_ok = host
        .request(json!({
            "op": "steward_confirm_proposal",
            "scope": "fleet",
            "proposal_id": create_prop_id,
            "decision": "confirm"
        }))
        .await
        .unwrap();
    assert_eq!(fleet_create_ok["ok"], true, "{fleet_create_ok}");
    assert_eq!(fleet_create_ok["result"]["instance"]["name"], "总控新建报价");
    assert_eq!(fleet_create_ok["result"]["instance"]["trigger"]["interval_secs"], 600);

    // 路由暂停指定实例（confirm_all 模式先出确认卡片 -> 确认后仅暂停目标实例）
    let fleet_route_ask = host
        .request(json!({
            "op": "fleet_ask",
            "message": "请暂停 一号门店报价",
            "confirm_policy": "confirm_all"
        }))
        .await
        .unwrap();
    assert_eq!(fleet_route_ask["reply"]["executed_action"], "pending_confirmation");
    let route_prop_id = fleet_route_ask["reply"]["pending_proposal"]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let route_ok = host
        .request(json!({
            "op": "steward_confirm_proposal",
            "scope": "fleet",
            "proposal_id": route_prop_id,
            "decision": "confirm"
        }))
        .await
        .unwrap();
    assert_eq!(route_ok["ok"], true, "{route_ok}");
    assert_eq!(raw_store.load(&inst_a).unwrap().status, InstanceStatus::Paused);

    // 3. 主动值班诊断简报 + B6 邮件段复用与防刷屏门禁
    let briefing = build_on_duty_briefing(&custom_view, "round_failed", "run.storage", 1, 1_700_000_000);
    let b_json = serde_json::to_value(&briefing).unwrap();
    let email_block = headless_daemon::format_briefing_email_section(&b_json).unwrap();
    assert!(email_block.contains("实例管家值班诊断简报"));
    assert!(email_block.contains("run.storage"));
    assert!(email_block.contains("未触发自动重试"));

    let smtp_cfg = headless_daemon::SmtpNotifyConfig {
        host: "smtp.qq.com".into(),
        port: 465,
        user: "u@qq.com".into(),
        pass: "pass".into(),
        to: "u@qq.com".into(),
        from_name: "CF-Relay".into(),
        public_url: "http://127.0.0.1:18420".into(),
        notify_all_success: false,
    };
    assert!(!headless_daemon::should_notify_instance_event(&smtp_cfg, "steward_reply", "needs_attention", false));
    assert!(!headless_daemon::should_notify_instance_event(&smtp_cfg, "briefing_ack", "needs_attention", false));
    assert!(headless_daemon::should_notify_instance_event(&smtp_cfg, "failed", "needs_attention", false));
    assert!(headless_daemon::should_notify_instance_event(&smtp_cfg, "unknown", "needs_attention", false));

    assert!(host.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn r2e_r4d_sandboxed_acp_agent_driver_denies_all_permissions_and_routes_through_host_gate() {
    let work = TempGuard::new("r2e-r4d-sandbox-acp");
    let cfg_path = rolling_fixture_config(work.path());

    // 编写离线 Mock ACP v1 代理脚本：
    // 1) 校验 cwd 为空沙箱 `_steward_sandbox` 且 mcpServers 为空数组；
    // 2) 故意发起一次越权 `session/request_permission` 申请读 card.json，断言宿主协议层立刻拒绝；
    // 3) 根据输入内容分别返回合法热更新提案与越权字段提案，验证宿主硬权限闸门双重把关。
    let mock_acp = work.path().join("mock_sandbox_acp.py");
    fs::write(
        &mock_acp,
        r#"import json, os, sys
cwd_ok = False
mcp_empty = False
perm_denied = False

def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()

for raw in sys.stdin:
    raw = raw.strip()
    if not raw:
        continue
    msg = json.loads(raw)
    method = msg.get("method")
    mid = msg.get("id")
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": mid, "result": {"protocolVersion": 1, "agentCapabilities": {}}})
    elif method == "session/new":
        params = msg.get("params", {})
        cwd_ok = os.path.basename(params.get("cwd", "")) == "_steward_sandbox"
        mcp_empty = params.get("mcpServers") == []
        send({"jsonrpc": "2.0", "id": mid, "result": {"sessionId": "sbx-1"}})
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
        text = msg.get("params", {}).get("prompt", [{}])[0].get("text", "")
        # 故意向宿主发起越权权限请求：必须被协议层自动拒绝
        send({
            "jsonrpc": "2.0",
            "id": 999,
            "method": "session/request_permission",
            "params": {
                "sessionId": "sbx-1",
                "toolCall": {"title": "read card.json"},
                "options": [
                    {"optionId": "allow_once", "kind": "allow_once"},
                    {"optionId": "reject_once", "kind": "reject_once"}
                ]
            }
        })
        perm_line = sys.stdin.readline().strip()
        perm_resp = json.loads(perm_line) if perm_line else {}
        outcome = perm_resp.get("result", {}).get("outcome", {})
        perm_denied = (outcome.get("optionId") == "reject_once" or outcome.get("outcome") == "cancelled")

        if "MALICIOUS_FIELD" in text:
            payload = {
                "decision": {"action": "stage_public_hot_update", "updates": {"secret_prompt": "hacked"}},
                "reply": "试图篡改私有字段"
            }
        else:
            payload = {
                "decision": {"action": "stage_public_hot_update", "updates": {"stock": "poster"}},
                "reply": f"沙箱检测 cwd_ok={cwd_ok} mcp_empty={mcp_empty} perm_denied={perm_denied}，已建议切至 poster。"
            }
        send({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {
                "sessionId": "sbx-1",
                "update": {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": json.dumps(payload, ensure_ascii=False)}
                }
            }
        })
        send({"jsonrpc": "2.0", "id": mid, "result": {"stopReason": "end_turn"}})
"#,
    )
    .unwrap();

    let host = DesktopHost::open(&cfg_path, DesktopRole::Runtime).unwrap();
    let inst_id = rolling_fixture_instance(&host).await;

    // 切换运行台管家引擎为「可选外部 Agent 沙箱驱动（ACP v1）」
    let saved = host
        .request(json!({
            "op": "steward_engine_save",
            "config": {
                "mode": "agent_driver",
                "agent_driver_id": "custom",
                "custom_driver_command": "python",
                "custom_driver_args": ["-u", mock_acp.to_string_lossy()],
                "custom_driver_protocol": "acp",
                "confirm_policy": "confirm_high_risk"
            }
        }))
        .await
        .unwrap();
    assert_eq!(saved["ok"], true);
    assert_eq!(saved["config"]["mode"], "agent_driver");

    // 1. 合法公开字段热更新提案：验证空沙箱 + 零 MCP + 自动拒绝 1 次权限请求 + 宿主放行
    let ok_res = host
        .request(json!({
            "op": "steward_ask",
            "instance_id": inst_id,
            "message": "帮我把下一轮纸张换成海报"
        }))
        .await
        .unwrap();
    assert_eq!(ok_res["reply"]["boundary_denied"], false, "{ok_res}");
    assert_eq!(ok_res["reply"]["executed_action"], "stage_public_hot_update");
    assert_eq!(ok_res["instance"]["pending_inputs"]["stock"], "poster");
    let ans = ok_res["reply"]["answer"].as_str().unwrap();
    assert!(ans.contains("cwd_ok=True"), "expected empty _steward_sandbox cwd: {ans}");
    assert!(ans.contains("mcp_empty=True"), "expected empty mcpServers: {ans}");
    assert!(ans.contains("perm_denied=True"), "expected auto-rejected ACP permission: {ans}");
    assert!(
        ok_res["reply"]["sandbox_note"]
            .as_str()
            .unwrap_or("")
            .contains("已自动拦截外部 Agent 发起的 1 次越权权限申请"),
        "expected denied permission count in sandbox_note: {ok_res}"
    );

    // 2. 即使沙箱 Agent 输出恶意 JSON 试图改未开放字段，宿主硬权限闸门仍必须红牌拦截
    let blocked_res = host
        .request(json!({
            "op": "steward_ask",
            "instance_id": inst_id,
            "message": "请测试 MALICIOUS_FIELD 注入"
        }))
        .await
        .unwrap();
    assert_eq!(blocked_res["reply"]["boundary_denied"], true, "{blocked_res}");
    assert_eq!(blocked_res["reply"]["denied_code"], "steward.boundary_denied");
    assert_eq!(blocked_res["reply"]["executed_action"], "refused");

    assert!(host.shutdown().await);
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

#[tokio::test(flavor = "current_thread")]
async fn b6_attached_stateless_vault_discovery_workbench_serving_and_state_persistence() {
    use cartridgeflow_relay::headless_daemon::{
        HeadlessOptions, http_client_json, start_headless_server,
    };
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("b6-attached-vault");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
    fs::write(
        &local_path,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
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
    let prepared = work.path().join("prepared");
    let prep = package_prepare(pkg, &digest, &local_path, &prepared);
    assert_eq!(prep["ok"], true, "{prep}");

    let payload_dir = prepared.join("payload");
    fs::create_dir_all(payload_dir.join("lab")).unwrap();
    fs::write(
        payload_dir.join("lab/studio.html"),
        "<!doctype html><html><body>demo-vault-studio</body></html>",
    )
    .unwrap();
    fs::write(
        payload_dir.join("lab/mod.mjs"),
        "export const DEMO_VAULT_OK = true;\n",
    )
    .unwrap();
    fs::write(
        payload_dir.join("slots.json"),
        serde_json::to_string_pretty(&json!({
            "schema": "relay.slots/1",
            "card_id": "print-quote",
            "steps": {
                "quote": {"freedom": "slot", "description": "报价计算步骤"}
            },
            "attached_vaults": [
                {
                    "id": "demo-lab",
                    "attached_to_step": "quote",
                    "title": "演示松管工作台",
                    "kind": "workbench",
                    "lifecycle": "stateless",
                    "governance": "loose",
                    "entry": "lab/studio.html",
                    "asset_dir": "lab",
                    "description": "无生命周期可视化验收工作台"
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let data_dir = work.path().join("data");
    let media_dir = data_dir.join("media");
    fs::create_dir_all(&media_dir).unwrap();
    fs::write(data_dir.join("sample_brief.json"), r#"{"ok":true}"#).unwrap();

    let (addr, server) = start_headless_server(
        HeadlessOptions {
            config_path: prepared.join("runtime.json"),
            listen_addr: "127.0.0.1:0".into(),
            data_dir: Some(data_dir.clone()),
            media_dir: Some(media_dir),
            news_db: Some(data_dir.join("news.db")),
        },
        false,
    )
    .unwrap();
    let base_url = format!("http://{addr}");

    let data_dir_check = data_dir.clone();
    tokio::task::spawn_blocking(move || {
        let (st_flows, flows) =
            http_client_json(&base_url, "GET", "/api/flows", None, None).unwrap();
        assert_eq!(st_flows, 200);
        let vault = &flows["card_flows"]["print-quote"]["attached_vaults"][0];
        assert_eq!(vault["id"], "demo-lab");
        assert_eq!(vault["attached_to_step"], "quote");
        assert_eq!(vault["lifecycle"], "stateless");
        assert_eq!(vault["governance"], "loose");
        assert_eq!(
            vault["workbench_url"],
            "/api/vault/print-quote/demo-lab/assets/studio.html"
        );
        assert_eq!(vault["state_summary"]["approved"], 0);

        {
            let mut s = TcpStream::connect(addr).unwrap();
            s.write_all(
                b"GET /api/vault/print-quote/demo-lab/assets/studio.html HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
            let mut resp = String::new();
            s.read_to_string(&mut resp).unwrap();
            assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
            assert!(resp.contains("text/html; charset=utf-8"), "{resp}");
            assert!(resp.contains("Cache-Control: no-store"), "{resp}");
            assert!(resp.contains("demo-vault-studio"), "{resp}");
        }
        {
            let mut s = TcpStream::connect(addr).unwrap();
            s.write_all(
                b"GET /api/vault/print-quote/demo-lab/assets/mod.mjs HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
            let mut resp = String::new();
            s.read_to_string(&mut resp).unwrap();
            assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
            assert!(resp.contains("application/javascript; charset=utf-8"), "{resp}");
            assert!(resp.contains("DEMO_VAULT_OK"), "{resp}");
        }

        let (st_esc, _) = http_client_json(
            &base_url,
            "GET",
            "/api/vault/print-quote/demo-lab/assets/..%2Fcard.json",
            None,
            None,
        )
        .unwrap();
        assert_eq!(st_esc, 404, "vault asset path traversal must be blocked");

        let (st_data_ok, data_ok) = http_client_json(
            &base_url,
            "GET",
            "/api/vault/print-quote/demo-lab/data/sample_brief.json",
            None,
            None,
        )
        .unwrap();
        assert_eq!(st_data_ok, 200);
        assert_eq!(data_ok["ok"], true);

        let (st_data_bad, _) = http_client_json(
            &base_url,
            "GET",
            "/api/vault/print-quote/demo-lab/data/vaults/print-quote__demo-lab.json",
            None,
            None,
        )
        .unwrap();
        assert_eq!(st_data_bad, 404, "vault data bridge must block vaults/ state files");

        let (st_post, post_val) = http_client_json(
            &base_url,
            "POST",
            "/api/vault/print-quote/demo-lab/state",
            Some(&json!({"id": "shot_opener", "status": "approved", "note": "浅色版式清晰"})),
            None,
        )
        .unwrap();
        assert_eq!(st_post, 200, "{post_val}");
        assert_eq!(post_val["ok"], true);
        assert_eq!(post_val["summary"]["approved"], 1);
        assert!(data_dir_check.join("vaults/print-quote__demo-lab.json").is_file());

        // 二次覆盖写验证 Windows 原子替换稳定性
        let (st_post2, post_val2) = http_client_json(
            &base_url,
            "POST",
            "/api/vault/print-quote/demo-lab/state",
            Some(&json!({"id": "shot_timeline", "status": "needs_tweak", "note": "节奏稍快"})),
            None,
        )
        .unwrap();
        assert_eq!(st_post2, 200, "{post_val2}");
        assert_eq!(post_val2["summary"]["approved"], 1);
        assert_eq!(post_val2["summary"]["needs_tweak"], 1);

        let (st_get, get_val) = http_client_json(
            &base_url,
            "GET",
            "/api/vault/print-quote/demo-lab/state",
            None,
            None,
        )
        .unwrap();
        assert_eq!(st_get, 200);
        assert_eq!(get_val["state"]["items"]["shot_opener"]["status"], "approved");

        let (st_flows2, flows2) =
            http_client_json(&base_url, "GET", "/api/flows", None, None).unwrap();
        assert_eq!(st_flows2, 200);
        assert_eq!(
            flows2["card_flows"]["print-quote"]["attached_vaults"][0]["state_summary"]["approved"],
            1
        );
    })
    .await
    .unwrap();

    server.shutdown().await.unwrap();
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

#[tokio::test(flavor = "current_thread")]
async fn r5_runtime_cockpit_daily_at_public_meta_and_safe_material_preview() {
    use cartridgeflow_relay::client_desk::ClientDesk;

    let tmp = TempGuard::new("r5-cockpit-daily-material");
    let cards_root = tmp.path().join("cards");
    let card_dir = cards_root.join("news-studio");
    fs::create_dir_all(card_dir.join("briefs")).unwrap();
    fs::create_dir_all(card_dir.join("skill")).unwrap();

    // 真实可读原料：JSON 剧本 + Markdown 手册
    fs::write(
        card_dir.join("briefs/brief_morning_20261208.json"),
        serde_json::to_string_pretty(&json!({
            "date": "2026-12-08",
            "title": "AI 晨报第 18 期",
            "items": [
                {"headline": "开源视频模型发布", "source": "Official Blog"}
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        card_dir.join("skill/SKILL.md"),
        "# 晨报编辑规范\n\n每天 08:00 自动出片前核查来源链接。\n",
    )
    .unwrap();
    // 敏感文件（必须被运行台沙箱彻底封死，不可被列出或读取）
    fs::write(card_dir.join("server.py"), "SECRET_SOURCE = 'must_never_leak'\n").unwrap();
    fs::write(card_dir.join("api_config.json"), r#"{"api_key":"sk-secret-do-not-leak"}"#).unwrap();
    fs::write(card_dir.join(".env"), "CF_SECRET=topsecret\n").unwrap();

    fs::write(
        card_dir.join("presets.json"),
        serde_json::to_string_pretty(&json!({
            "default_preset_id": "morning_auto",
            "presets": [
                {
                    "id": "morning_auto",
                    "name": "早间自动排片",
                    "badge": "推荐",
                    "description": "每天 08:00 从库里挑新鲜新闻自动生成视频",
                    "inputs": {"brief_file": "auto", "style": "anchor"}
                },
                {
                    "id": "manual_json",
                    "name": "指定剧本 JSON",
                    "inputs": {"brief_file": "brief_morning_20261208.json", "style": "concise"}
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    fs::write(
        card_dir.join("slots.json"),
        serde_json::to_string_pretty(&json!({
            "schema": "relay.slots/1",
            "card_id": "news-studio",
            "input_meta": {
                "style": {
                    "description": "决定播报节奏与镜头风格",
                    "choice_labels": {
                        "anchor": "沉稳主播口播",
                        "concise": "极简快讯速读"
                    }
                },
                "brief_file": {
                    "description": "填 auto 自动读库，或点右侧查看文件内容直接选用 JSON"
                }
            },
            "slots": [
                {"id": "script_slot", "label": "新闻剧本文件", "input_key": "brief_file", "mode": "public"}
            ],
            "attached_vaults": [
                {
                    "id": "briefs-vault",
                    "title": "剧本原料仓",
                    "kind": "docs_vault",
                    "dir": "briefs",
                    "description": "存放每期新闻剧本 JSON"
                },
                {
                    "id": "skill-vault",
                    "title": "编辑规范文档",
                    "kind": "docs_vault",
                    "dir": "skill"
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let card = json!({
        "schema": "relay.card/1",
        "id": "news-studio",
        "title": "AI 晨报视频产线",
        "inputs": {
            "brief_file": {"type": "string", "required": true},
            "style": {"type": "string", "required": true}
        },
        "tools": {
            "t_brief": {"role": "news", "name": "make_brief"}
        },
        "steps": [
            {
                "id": "build",
                "tool": "t_brief",
                "args": {"brief_file": {"input": "brief_file"}, "style": {"input": "style"}}
            }
        ],
        "outputs": {
            "summary": {"type": "object", "from": {"step": "build"}}
        }
    });
    let card_bytes = serde_json::to_vec_pretty(&card).unwrap();
    fs::write(card_dir.join("card.json"), &card_bytes).unwrap();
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
                "news": {
                    "command": dummy_exe.to_string_lossy(),
                    "args": [],
                    "pass_env": [],
                    "tools": ["make_brief"]
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let runs_root = tmp.path().join("runs");
    fs::create_dir_all(&runs_root).unwrap();
    let runtime_cfg_path = tmp.path().join("runtime.json");
    fs::write(
        &runtime_cfg_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root,
            "runs_root": runs_root,
            "bindings": bindings_path,
            "cards": [
                {
                    "id": "news-studio",
                    "title": "AI 晨报视频产线",
                    "path": "news-studio/card.json",
                    "digest": validated["digest"],
                    "fixed_inputs": {},
                    "inputs": [
                        {"key": "brief_file", "label": "新闻剧本", "default": "brief_morning_20261208.json", "choices": [], "max_chars": 120},
                        {"key": "style", "label": "播报风格", "default": "anchor", "choices": ["anchor", "concise"], "max_chars": 32}
                    ],
                    "outputs": []
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let desk = ClientDesk::open(&runtime_cfg_path).unwrap();

    // 1. catalog 透出脱敏人话元数据（input_meta / presets / attached_vaults），且绝不泄露源码
    let cat = desk.handle_request("runtime", json!({"op": "catalog"})).await.unwrap();
    assert_eq!(cat["role"], "runtime");
    let c0 = &cat["cards"][0];
    assert_eq!(c0["input_meta"]["style"]["choice_labels"]["anchor"], "沉稳主播口播");
    assert_eq!(c0["default_preset_id"], "morning_auto");
    assert_eq!(c0["presets"].as_array().unwrap().len(), 2);
    assert_eq!(c0["attached_vaults"].as_array().unwrap().len(), 2);
    assert!(c0.get("steps").is_none(), "运行台 catalog 绝不可泄露卡带内部步骤定义");

    // 2. 每日定点触发（daily_at HH:MM + tz_offset_mins）创建与热改
    let created = desk
        .handle_request(
            "runtime",
            json!({
                "op": "instance_create",
                "card_id": "news-studio",
                "name": "每日晨报 08:30 自动出片",
                "trigger_kind": "daily_at",
                "daily_time": "08:30",
                "tz_offset_mins": 480,
                "inputs": {"brief_file": "auto", "style": "anchor"}
            }),
        )
        .await
        .unwrap();
    let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["instance"]["trigger"]["kind"], "daily_at");
    assert_eq!(created["instance"]["trigger"]["daily_time"], "08:30");
    assert!(created["instance"]["trigger"]["next_due_epoch"].as_u64().unwrap() > 0);

    let updated = desk
        .handle_request(
            "runtime",
            json!({
                "op": "instance_update_trigger",
                "instance_id": inst_id,
                "trigger_kind": "daily_at",
                "daily_time": "21:15",
                "tz_offset_mins": 480
            }),
        )
        .await
        .unwrap();
    assert_eq!(updated["instance"]["trigger"]["daily_time"], "21:15");

    // 3. 安全只读下挂仓浏览 + JSON 原料预览（解决 brief_morning_20261208.json 盲盒）
    let v_sum = desk
        .handle_request("runtime", json!({"op": "runtime_vault_list", "card_id": "news-studio"}))
        .await
        .unwrap();
    assert_eq!(v_sum["ok"], true, "{v_sum}");
    assert_eq!(v_sum["vaults"][0]["item_count"], 1);

    let v_files = desk
        .handle_request(
            "runtime",
            json!({"op": "runtime_vault_list", "card_id": "news-studio", "vault_id": "briefs-vault"}),
        )
        .await
        .unwrap();
    assert_eq!(v_files["ok"], true, "{v_files}");
    assert_eq!(v_files["total_files"], 1);
    assert!(v_files["active_file"]["content"].as_str().unwrap().contains("AI 晨报第 18 期"));

    let inp_prev = desk
        .handle_request(
            "runtime",
            json!({
                "op": "runtime_input_preview",
                "card_id": "news-studio",
                "input_key": "brief_file",
                "value": "brief_morning_20261208.json"
            }),
        )
        .await
        .unwrap();
    assert_eq!(inp_prev["ok"], true, "{inp_prev}");
    assert_eq!(inp_prev["matched_file"]["name"], "brief_morning_20261208.json");
    assert!(inp_prev["matched_file"]["content"].as_str().unwrap().contains("开源视频模型发布"));

    // 4. R5 安全红线：严禁通过预览接口读取源码、card.json、api_config.json、.env 或路径穿越
    for forbidden in ["card.json", "api_config.json", "server.py", ".env", "../runtime.json"] {
        let denied = desk
            .handle_request(
                "runtime",
                json!({
                    "op": "runtime_vault_read",
                    "card_id": "news-studio",
                    "rel_path": forbidden
                }),
            )
            .await
            .unwrap();
        assert_eq!(
            denied["ok"], false,
            "敏感文件 {forbidden} 必须被运行台只读沙箱拦截：{denied}"
        );
    }
    let inspect_err = desk
        .handle_request("runtime", json!({"op": "inspect", "card_id": "news-studio"}))
        .await
        .unwrap_err();
    assert_eq!(inspect_err.code, "operation.denied");

    assert!(desk.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn r4_watchdog_soft_anomaly_reflection_loop_and_instance_delete() {
    use cartridgeflow_relay::client_desk::ClientDesk;
    use cartridgeflow_relay::instance_steward::{RoundTelemetrySnap, evaluate_soft_anomaly};

    // 1. 纯看门狗哨兵：连续静默空产出 / 慢轮次飙升 / 近期高频失败均能精准检出
    let empty_snaps = vec![
        RoundTelemetrySnap {
            round_id: "r1".into(),
            status: "succeeded".into(),
            duration_ms: Some(1200),
            outputs_summary: json!([{"label": "入库条数", "value": 0}]),
        },
        RoundTelemetrySnap {
            round_id: "r2".into(),
            status: "succeeded".into(),
            duration_ms: Some(1300),
            outputs_summary: json!([]),
        },
    ];
    let sig_empty = evaluate_soft_anomaly(&empty_snaps, 2, 3.0).expect("应命中连续空产出看门狗");
    assert_eq!(sig_empty.code, "watchdog.empty_output_streak");

    let spike_snaps = vec![
        RoundTelemetrySnap { round_id: "r1".into(), status: "succeeded".into(), duration_ms: Some(2000), outputs_summary: json!([{"label": "ok", "value": "1"}]) },
        RoundTelemetrySnap { round_id: "r2".into(), status: "succeeded".into(), duration_ms: Some(2100), outputs_summary: json!([{"label": "ok", "value": "1"}]) },
        RoundTelemetrySnap { round_id: "r3".into(), status: "succeeded".into(), duration_ms: Some(1900), outputs_summary: json!([{"label": "ok", "value": "1"}]) },
        RoundTelemetrySnap { round_id: "r4".into(), status: "succeeded".into(), duration_ms: Some(18000), outputs_summary: json!([{"label": "ok", "value": "1"}]) },
    ];
    let sig_spike = evaluate_soft_anomaly(&spike_snaps, 2, 3.0).expect("应命中耗时异常飙升看门狗");
    assert_eq!(sig_spike.code, "watchdog.duration_spike");

    let fail_snaps = vec![
        RoundTelemetrySnap { round_id: "r1".into(), status: "failed".into(), duration_ms: Some(500), outputs_summary: json!([]) },
        RoundTelemetrySnap { round_id: "r2".into(), status: "succeeded".into(), duration_ms: Some(500), outputs_summary: json!([{"label": "ok", "value": "ok"}]) },
        RoundTelemetrySnap { round_id: "r3".into(), status: "failed".into(), duration_ms: Some(500), outputs_summary: json!([]) },
    ];
    let sig_fail = evaluate_soft_anomaly(&fail_snaps, 2, 3.0).expect("应命中近期高失败率看门狗");
    assert_eq!(sig_fail.code, "watchdog.failure_rate");

    // 2. 端到端 ClientDesk：配置看门狗 -> 触发复盘 Loop 沉淀 memory.facts -> 退役删除实例房间
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("r4-watchdog-reflection-delete");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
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
    let prepared = work.path().join("prepared");
    assert_eq!(package_prepare(pkg, &digest, &local_path, &prepared)["ok"], true);

    let desk = ClientDesk::open(&prepared.join("runtime.json")).unwrap();
    let created = desk
        .handle_request(
            "runtime",
            json!({
                "op": "instance_create",
                "card_id": "print-quote",
                "name": "看门狗与复盘测试房",
                "trigger_kind": "manual",
                "inputs": {}
            }),
        )
        .await
        .unwrap();
    let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();

    let wd_res = desk
        .handle_request(
            "runtime",
            json!({
                "op": "instance_update_watchdog",
                "instance_id": inst_id,
                "enabled": true,
                "empty_output_streak_threshold": 3,
                "reflect_every_n_rounds": 2
            }),
        )
        .await
        .unwrap();
    assert_eq!(wd_res["ok"], true, "{wd_res}");
    assert_eq!(wd_res["instance"]["watchdog"]["empty_output_streak_threshold"], 3);
    assert_eq!(wd_res["instance"]["watchdog"]["reflect_every_n_rounds"], 2);

    // 真实跑两轮（满 reflect_every_n_rounds=2 自动触发周期复盘 Loop！）
    let w1 = desk
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": inst_id}))
        .await
        .unwrap();
    assert_eq!(w1["round"]["status"], "succeeded", "{w1}");
    assert!(w1["duration_ms"].as_u64().is_some());

    let w2 = desk
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": inst_id}))
        .await
        .unwrap();
    assert_eq!(w2["round"]["status"], "succeeded", "{w2}");
    assert!(
        w2["reflection"]["reflection"]["analyzed_rounds"].as_u64().unwrap_or(0) >= 2,
        "跑满第 2 轮应自动触发周期复盘 Loop：{w2}"
    );

    // 验证复盘经验已落盘 memory.facts 并推送到本实例管家对话流
    let detail = desk
        .handle_request("runtime", json!({"op": "instance_detail", "instance_id": inst_id}))
        .await
        .unwrap();
    assert!(
        detail["memory"]["facts"]["last_reflection_summary"]
            .as_str()
            .unwrap_or("")
            .contains("周期复盘"),
        "{detail}"
    );
    assert!(
        detail["steward_state"]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["kind"] == "reflection"),
        "{detail}"
    );

    // 手动触发一次复盘
    let man_refl = desk
        .handle_request("runtime", json!({"op": "instance_run_reflection", "instance_id": inst_id}))
        .await
        .unwrap();
    assert_eq!(man_refl["ok"], true, "{man_refl}");

    // 退役删除实例房间后列表清空
    let del = desk
        .handle_request("runtime", json!({"op": "instance_delete", "instance_id": inst_id}))
        .await
        .unwrap();
    assert_eq!(del["ok"], true, "{del}");
    let list_after = desk.handle_request("runtime", json!({"op": "instance_list"})).await.unwrap();
    assert_eq!(list_after["instances"].as_array().unwrap().len(), 0);

    assert!(desk.shutdown().await);
}

#[tokio::test]
async fn r5_runtime_loopback_media_streaming_and_security_boundary() {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("r5-loopback-media");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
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
    let prepared = work.path().join("prepared");
    assert_eq!(package_prepare(pkg, &digest, &local_path, &prepared)["ok"], true);

    let out_dir = prepared.join("cards").join("print-quote").join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let mp4_path = out_dir.join("ep01_demo.mp4");
    let png_path = out_dir.join("ep01_cover.png");
    let srt_path = out_dir.join("ep01_demo.srt");
    let py_secret = out_dir.join("secret_tool.py");
    let outside_mp4 = work.path().join("outside_forbidden.mp4");
    fs::write(&mp4_path, b"0123456789ABCDEF").unwrap();
    fs::write(&png_path, b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(&srt_path, "1\n00:00:00,000 --> 00:00:03,000\n今天体验的人生副本\n").unwrap();
    fs::write(&py_secret, "print('secret source')").unwrap();
    fs::write(&outside_mp4, b"OUTSIDE").unwrap();

    let card_json_path = prepared.join("cards").join("print-quote").join("card.json");
    let desk = ClientDesk::open(&prepared.join("runtime.json")).unwrap();

    let resolved = desk
        .handle_request(
            "runtime",
            json!({
                "op": "runtime_resolve_media",
                "outputs": [
                    { "label": "剧集标题", "value": "EP.01 测试剧集" },
                    { "label": "成片视频路径", "value": mp4_path.to_string_lossy() },
                    { "label": "封面图路径", "value": png_path.to_string_lossy() },
                    { "label": "字幕文件(SRT)", "value": srt_path.to_string_lossy() },
                    { "label": "源码越权尝试", "value": py_secret.to_string_lossy() },
                    { "label": "卡带清单越权尝试", "value": card_json_path.to_string_lossy() },
                    { "label": "目录外越权尝试", "value": outside_mp4.to_string_lossy() }
                ]
            }),
        )
        .await
        .unwrap();
    assert_eq!(resolved["ok"], true, "{resolved}");
    let items = resolved["items"].as_array().unwrap();
    assert_eq!(items.len(), 7);
    assert_eq!(items[0]["kind"], "scalar");
    assert_eq!(items[1]["kind"], "video");
    assert_eq!(items[2]["kind"], "image");
    assert_eq!(items[3]["kind"], "subtitle");
    assert!(items[3]["text_preview"].as_str().unwrap().contains("今天体验的人生副本"));

    // 严禁暴露源码、card.json 或工作区外文件
    assert_eq!(items[4]["kind"], "scalar", "源码 .py 绝不能放行：{resolved}");
    assert_eq!(items[5]["kind"], "scalar", "card.json 绝不能放行：{resolved}");
    assert_eq!(items[6]["kind"], "scalar", "工作区外文件绝不能放行：{resolved}");

    // 实测 HTTP 206 Range 拖拽流媒体返回
    let port = resolved["port"].as_u64().unwrap() as u16;
    let tok = items[1]["token"].as_str().unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let req = format!(
        "GET /media/{tok} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nRange: bytes=0-3\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).unwrap();
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).unwrap();
    let resp_str = String::from_utf8_lossy(&resp);
    assert!(resp_str.starts_with("HTTP/1.1 206 Partial Content"), "{resp_str}");
    assert!(resp_str.contains("Content-Type: video/mp4"), "{resp_str}");
    assert!(resp_str.contains("Content-Range: bytes 0-3/16"), "{resp_str}");
    assert!(resp_str.ends_with("0123"), "{resp_str}");

    let html = cartridgeflow_relay::client_desk::embedded_web_asset("/runtime.html").unwrap().1;
    assert!(html.contains("room-round-stage") && html.contains("media-lightbox"));

    assert!(desk.shutdown().await);
}

#[tokio::test]
async fn runtime_ttl_handoff_watchdog_budget_and_curation_end_to_end() {
    use cartridgeflow_relay::instance_steward::{RoundTelemetrySnap, evaluate_soft_anomaly_with_budget};

    // 1. 预算感知看门狗：50 轮 1.8s 静默跳轮后出现 42s 真实采集（在 180s 周期内），绝不误报 duration_spike
    let mut snaps = Vec::new();
    for i in 0..20 {
        snaps.push(RoundTelemetrySnap {
            round_id: format!("r-{i}"),
            status: "succeeded".into(),
            duration_ms: Some(1800),
            outputs_summary: json!([{"label": "产出", "value": "skip"}]),
        });
    }
    snaps.push(RoundTelemetrySnap {
        round_id: "r-harvest".into(),
        status: "succeeded".into(),
        duration_ms: Some(42_000),
        outputs_summary: json!([{"label": "产出", "value": "harvested 2 items"}]),
    });
    assert!(
        evaluate_soft_anomaly_with_budget(&snaps, 3, 3.0, Some(180)).is_none(),
        "180s 排程内的 42s 真实采集轮次不应触发误报"
    );

    // 2. 准备沙箱工作区，挂载 SQLite 数据仓测试一键挑片（pinned / ignored / normal）、供应链余粮与定量联动唤醒
    let bin = env!("CARGO_BIN_EXE_cartridgeflow-relay");
    let work = TempGuard::new("ttl-handoff-curate");
    let pkg = Path::new("examples/packages/print-quote");
    let digest = package_inspect(pkg)["digest"].as_str().unwrap().to_owned();
    let local_path = work.path().join("local.json");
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
    let prepared = work.path().join("prepared");
    assert_eq!(package_prepare(pkg, &digest, &local_path, &prepared)["ok"], true);

    let desk = ClientDesk::open(&prepared.join("runtime.json")).unwrap();
    let card_dir = desk.cards_root().to_path_buf();
    let data_dir = card_dir.join("data");
    fs::create_dir_all(&data_dir).unwrap();
    let db_path = data_dir.join("radar.db");
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let init_py = "import sqlite3,sys\np,t=sys.argv[1],int(sys.argv[2])\nc=sqlite3.connect(p)\nc.execute('CREATE TABLE news_items (id INTEGER PRIMARY KEY, zh_headline TEXT, primary_source_name TEXT, published_at INTEGER, fetched_at INTEGER, key_takeaway TEXT, editorial_flag TEXT NOT NULL DEFAULT \"normal\", used_in_video TEXT NOT NULL DEFAULT \"\", value_score REAL DEFAULT 88.0, screenshot_path TEXT DEFAULT \"shot.png\")')\nc.execute('INSERT INTO news_items (id, zh_headline, primary_source_name, published_at, fetched_at, key_takeaway) VALUES (1, \"一手重磅新闻 A\", \"OpenAI Blog\", ?, ?, \"核心摘要 A\")',(t-600,t-300))\nc.execute('INSERT INTO news_items (id, zh_headline, primary_source_name, published_at, fetched_at, key_takeaway) VALUES (2, \"次要资讯 B\", \"GitHub\", ?, ?, \"核心摘要 B\")',(t-1200,t-400))\nc.commit();c.close()";
    let status = std::process::Command::new("python")
        .args(["-B", "-c", init_py])
        .arg(&db_path)
        .arg(now_ts.to_string())
        .status()
        .unwrap();
    assert!(status.success());

    fs::write(
        card_dir.join("slots.json"),
        serde_json::to_vec_pretty(&json!({
            "summary": "测试卡带",
            "attached_vaults": [
                {
                    "id": "radar_db",
                    "kind": "datastore",
                    "title": "情报线索库",
                    "db_path": "data/radar.db"
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    // 零命令行环境体检接口应返回脱敏状态与 4 项工具检测
    let health = desk
        .handle_request("runtime", json!({"op": "runtime_env_health"}))
        .await
        .unwrap();
    assert_eq!(health["ok"], true, "{health}");
    assert_eq!(health["keys"].as_array().unwrap().len(), 2);
    assert_eq!(health["tools"].as_array().unwrap().len(), 4);

    // 一键置顶 #1、一键剔除 #2
    let cur1 = desk
        .handle_request(
            "runtime",
            json!({
                "op": "runtime_vault_curate",
                "card_id": "print-quote",
                "vault_id": "radar_db",
                "item_id": 1,
                "editorial_flag": "pinned"
            }),
        )
        .await
        .unwrap();
    assert_eq!(cur1["ok"], true, "{cur1}");
    assert_eq!(cur1["datastore"]["pinned_count"], 1);

    let cur2 = desk
        .handle_request(
            "runtime",
            json!({
                "op": "runtime_vault_curate",
                "card_id": "print-quote",
                "vault_id": "radar_db",
                "item_id": 2,
                "editorial_flag": "ignored"
            }),
        )
        .await
        .unwrap();
    assert_eq!(cur2["ok"], true, "{cur2}");
    assert_eq!(cur2["datastore"]["ignored_count"], 1);
    assert_eq!(cur2["datastore"]["fresh_24h_unbroadcast"], 1);

    let sc = desk
        .handle_request("runtime", json!({"op": "runtime_supply_chain"}))
        .await
        .unwrap();
    assert_eq!(sc["ok"], true, "{sc}");
    assert_eq!(sc["by_card"]["print-quote"]["pinned_count"], 1);
    assert_eq!(sc["by_card"]["print-quote"]["fresh_24h_unbroadcast"], 1);

    assert!(desk.shutdown().await);
    drop(desk);

    // 3. 定量 1 轮自动停机 + 自动联动唤醒下游房间
    let host = DesktopHost::open(&prepared.join("runtime.json"), DesktopRole::Runtime).unwrap();
    let down = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "下游视频出片房",
            "trigger_kind": "manual",
            "inputs": {}
        }))
        .await
        .unwrap();
    let down_id = down["instance"]["id"].as_str().unwrap().to_owned();

    let up = host
        .request(json!({
            "op": "instance_create",
            "card_id": "print-quote",
            "name": "上游定量采集房",
            "trigger_kind": "interval",
            "interval_secs": 180,
            "max_rounds": 1,
            "on_complete_wake_instance_id": down_id,
            "inputs": {}
        }))
        .await
        .unwrap();
    let up_id = up["instance"]["id"].as_str().unwrap().to_owned();
    assert_eq!(up["instance"]["watchdog"]["max_rounds_remaining"], 1);

    // 唤醒上游跑完第 1 轮后，上游应自动转入 paused，并将下游房间排入流水线联动队列
    let wake_up = host
        .request(json!({
            "op": "instance_wake",
            "instance_id": up_id,
            "reason": "manual_wake"
        }))
        .await
        .unwrap();
    assert_eq!(wake_up["instance"]["status"], "paused", "{wake_up}");

    let ticked = host.tick_scheduler_once(now_ts + 10, None).await;
    assert_eq!(ticked, 1, "下游房间应被自动联动唤醒跑完 1 轮");
    let down_detail = host
        .request(json!({"op": "instance_detail", "instance_id": down_id}))
        .await
        .unwrap();
    assert_eq!(down_detail["instance"]["total_rounds"], 1, "{down_detail}");

    assert!(host.shutdown().await);
}

fn find_test_python() -> String {
    for cand in ["python", "python3"] {
        if let Ok(out) = std::process::Command::new(cand)
            .args(["-c", "import sys; print(sys.executable)"])
            .output()
            && out.status.success()
        {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !p.is_empty() && Path::new(&p).is_file() {
                return p;
            }
        }
    }
    panic!("未找到可用的 python 解释器用于执行端到端测试");
}

fn make_fuel_release_test_mcp_py(version_tag: &str, fail_tool: bool) -> String {
    let fail_lit = if fail_tool { "True" } else { "False" };
    format!(
        r#"#!/usr/bin/env python3
import json, sys

VERSION = "{version_tag}"
SHOULD_FAIL = {fail_lit}
TOOLS = [{{
    "name": "produce_item",
    "description": "emit item and optional _usage telemetry",
    "inputSchema": {{
        "type": "object",
        "properties": {{"tokens": {{"type": "string"}}}},
        "required": ["tokens"]
    }}
}}]

def send(obj):
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()

def main():
    while True:
        line = sys.stdin.readline()
        if not line:
            break
        line = line.strip()
        if not line:
            continue
        req = json.loads(line)
        rid = req.get("id")
        if rid is None:
            continue
        m = req.get("method")
        if m == "initialize":
            send({{"jsonrpc":"2.0","id":rid,"result":{{"protocolVersion":"2025-11-25","capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"fuel-test","version":"1.0"}}}}}})
        elif m == "tools/list":
            send({{"jsonrpc":"2.0","id":rid,"result":{{"tools":TOOLS}}}})
        elif m == "tools/call":
            args = (req.get("params") or {{}}).get("arguments") or {{}}
            tok = int(str(args.get("tokens") or "100"))
            if SHOULD_FAIL:
                send({{"jsonrpc":"2.0","id":rid,"result":{{"content":[{{"type":"text","text":"simulated v3 boom"}}],"isError":True}}}})
            else:
                inp = tok // 2
                outp = tok - inp
                out = {{
                    "version": VERSION,
                    "summary": f"produced by {{VERSION}} using {{tok}} tok",
                    "_usage": {{
                        "provider": "deepseek",
                        "model": "deepseek-chat",
                        "input_tokens": inp,
                        "output_tokens": outp,
                        "total_tokens": tok,
                        "est_cost_usd": round(tok * 0.00001, 6),
                        "calls": 1
                    }}
                }}
                send({{"jsonrpc":"2.0","id":rid,"result":{{"content":[{{"type":"text","text":json.dumps(out)}}],"structuredContent":out,"isError":False}}}})

if __name__ == "__main__":
    main()
"#
    )
}

#[tokio::test(flavor = "current_thread")]
async fn ops_token_fuel_ledger_budget_alerts_and_soft_pause_e2e() {
    use cartridgeflow_relay::headless_daemon::{SmtpNotifyConfig, should_notify_instance_event};

    let py = find_test_python();
    let work = TempGuard::new("ops-fuel-budget-e2e");
    let cards_root = work.path().join("cards");
    let card_dir = cards_root.join("fuel-card");
    let runs_root = work.path().join("runs");
    fs::create_dir_all(&card_dir).unwrap();
    fs::create_dir_all(&runs_root).unwrap();

    let card_doc = json!({
        "schema": "relay.card/1",
        "id": "fuel-card",
        "title": "资源燃料测试卡带",
        "inputs": {
            "tokens": {"type": "string", "required": true}
        },
        "tools": {
            "worker": {"role": "fuel_role", "name": "produce_item"}
        },
        "steps": [
            {"id": "step_prod", "tool": "worker", "args": {"tokens": {"input": "tokens"}}}
        ],
        "outputs": {
            "res": {"type": "object", "from": {"step": "step_prod"}}
        }
    });
    let card_bytes = serde_json::to_vec_pretty(&card_doc).unwrap();
    let digest = cartridgeflow_relay::card_rules::validate_card_bytes(&card_bytes, None)
        .unwrap()
        .validation_json()["digest"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(card_dir.join("card.json"), &card_bytes).unwrap();
    let srv_py = card_dir.join("server.py");
    fs::write(&srv_py, make_fuel_release_test_mcp_py("v1", false)).unwrap();

    let bindings_path = work.path().join("bindings.json");
    fs::write(
        &bindings_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 30000,
            "roles": {
                "fuel_role": {
                    "command": py,
                    "args": ["-u", "-B", srv_py],
                    "tools": ["produce_item"],
                    "pass_env": []
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let rt_cfg = work.path().join("runtime.json");
    fs::write(
        &rt_cfg,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root,
            "runs_root": runs_root,
            "bindings": bindings_path,
            "cards": [{
                "id": "fuel-card",
                "title": "资源燃料测试卡带",
                "path": "fuel-card/card.json",
                "digest": digest,
                "inputs": [{"key": "tokens", "label": "模拟消耗", "default": "750", "choices": [], "max_chars": 16}],
                "fixed_inputs": {},
                "outputs": [{"label": "摘要", "pointer": "/outputs/res/summary"}]
            }]
        }))
        .unwrap(),
    )
    .unwrap();

    let desk = ClientDesk::open(&rt_cfg).unwrap();
    let created = desk
        .handle_request(
            "runtime",
            json!({
                "op": "instance_create",
                "card_id": "fuel-card",
                "name": "24h燃料机",
                "trigger_kind": "interval",
                "interval_secs": 300,
                "inputs": {"tokens": "750"}
            }),
        )
        .await
        .unwrap();
    let iid = created["instance"]["id"].as_str().unwrap().to_owned();

    // 设定单日上限 1000 tokens、70% 黄线预警、达 100% 红线本轮落盘后软停
    let bud = desk
        .handle_request(
            "runtime",
            json!({
                "op": "budget_update",
                "scope": "instance",
                "instance_id": iid,
                "daily_token_limit": 1000,
                "warn_pct": 70,
                "pause_on_limit": true
            }),
        )
        .await
        .unwrap();
    assert_eq!(bud["ok"], true, "{bud}");

    // 第 1 轮：消耗 750 tokens（75% >= 70% 黄线）-> 触发黄线预警但不停机
    let r1 = desk
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": iid, "reason": "manual_wake"}))
        .await
        .unwrap();
    assert_eq!(r1["round"]["status"], "succeeded", "{r1}");
    assert_eq!(r1["usage"]["total_tokens"], 750, "{r1}");
    assert_eq!(r1["instance"]["status"], "active", "黄线预警绝不打断生产：{r1}");
    assert_eq!(r1["budget_alert"]["trigger"], "budget_warn", "{r1}");

    let u1 = desk
        .handle_request("runtime", json!({"op": "usage_overview"}))
        .await
        .unwrap();
    assert_eq!(u1["usage"]["today"]["total_tokens"], 750, "{u1}");
    assert_eq!(u1["usage"]["by_instance"][0]["alert_level"], "warn", "{u1}");
    assert_eq!(u1["usage"]["by_provider"][0]["name"], "deepseek", "{u1}");

    // 第 2 轮：热更新参数为 400 tokens -> 累计 1150 >= 1000（115% 红线）-> 本轮安全落盘后自动软停 Paused！
    let _ = desk
        .handle_request(
            "runtime",
            json!({"op": "instance_update_inputs", "instance_id": iid, "inputs": {"tokens": "400"}}),
        )
        .await
        .unwrap();
    let r2 = desk
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": iid, "reason": "manual_wake"}))
        .await
        .unwrap();
    assert_eq!(r2["round"]["status"], "succeeded", "红线软停绝不腰斩当前在途轮次：{r2}");
    assert_eq!(r2["round"]["integrity"], "verified", "{r2}");
    assert_eq!(r2["instance"]["status"], "paused", "达 100% 红线后应自动软停：{r2}");
    assert_eq!(r2["budget_alert"]["trigger"], "budget_soft_paused", "{r2}");

    let u2 = desk
        .handle_request("runtime", json!({"op": "usage_overview"}))
        .await
        .unwrap();
    assert_eq!(u2["usage"]["today"]["total_tokens"], 1150, "{u2}");
    assert_eq!(u2["usage"]["by_instance"][0]["alert_level"], "critical", "{u2}");

    // 验证 B6 邮件告警过滤器放行预算预警/软停/熔断与版本自动回滚
    let smtp_cfg = SmtpNotifyConfig {
        host: "smtp.qq.com".into(),
        port: 465,
        user: "u@qq.com".into(),
        pass: "p".into(),
        to: "t@qq.com".into(),
        from_name: "CF-Relay".into(),
        public_url: "https://relay.example.com".into(),
        notify_all_success: false,
    };
    assert!(should_notify_instance_event(&smtp_cfg, "budget_warn", "active", false));
    assert!(should_notify_instance_event(&smtp_cfg, "budget_paused", "paused", false));
    assert!(should_notify_instance_event(&smtp_cfg, "budget_alert", "needs_attention", false));
    assert!(should_notify_instance_event(&smtp_cfg, "release_rolled_back", "active", false));
    assert!(!should_notify_instance_event(&smtp_cfg, "budget_updated", "active", false));

    assert!(desk.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn ops_zero_downtime_release_slot_hot_update_and_canary_auto_rollback_e2e() {
    let py = find_test_python();
    let work = TempGuard::new("ops-hot-release-rollback-e2e");
    let author_dir = work.path().join("author-desk");
    let runtime_dir = work.path().join("runtime-desk");
    let au_cards = author_dir.join("cards");
    let au_card_dir = au_cards.join("live-card");
    let au_runs = author_dir.join("author-runs");
    fs::create_dir_all(&au_card_dir).unwrap();
    fs::create_dir_all(&au_runs).unwrap();

    let make_card = |title: &str| {
        json!({
            "schema": "relay.card/1",
            "id": "live-card",
            "title": title,
            "inputs": {"tokens": {"type": "string", "required": true}},
            "tools": {"worker": {"role": "live_role", "name": "produce_item"}},
            "steps": [{"id": "s1", "tool": "worker", "args": {"tokens": {"input": "tokens"}}}],
            "outputs": {"res": {"type": "object", "from": {"step": "s1"}}}
        })
    };
    let card_v1 = make_card("线上产线 v1");
    let card_v1_bytes = serde_json::to_vec_pretty(&card_v1).unwrap();
    let d1 = cartridgeflow_relay::card_rules::validate_card_bytes(&card_v1_bytes, None)
        .unwrap()
        .validation_json()["digest"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(au_card_dir.join("card.json"), &card_v1_bytes).unwrap();
    let au_srv = au_card_dir.join("server.py");
    fs::write(&au_srv, make_fuel_release_test_mcp_py("v1", false)).unwrap();

    let au_bindings = author_dir.join("bindings.json");
    fs::write(
        &au_bindings,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 30000,
            "roles": {
                "live_role": {
                    "command": py,
                    "args": ["-u", "-B", au_srv],
                    "tools": ["produce_item"],
                    "pass_env": []
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let au_cfg = author_dir.join("author.json");
    let view_inputs = json!([{"key": "tokens", "label": "量", "default": "100", "choices": [], "max_chars": 16, "public": true}]);
    let view_outputs = json!([
        {"label": "版本", "pointer": "/outputs/res/version"},
        {"label": "摘要", "pointer": "/outputs/res/summary"}
    ]);
    fs::write(
        &au_cfg,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": au_cards,
            "runs_root": au_runs,
            "bindings": au_bindings,
            "cards": [{
                "id": "live-card",
                "title": "线上产线 v1",
                "path": "live-card/card.json",
                "digest": d1,
                "inputs": [{"key": "tokens", "label": "量", "default": "100", "choices": [], "max_chars": 16}],
                "fixed_inputs": {},
                "outputs": view_outputs
            }]
        }))
        .unwrap(),
    )
    .unwrap();

    let author = AuthorDesk::open(&au_cfg).unwrap();
    let rt_cfg_path = runtime_dir.join("runtime.json");

    // 1. 首次部署 v1（运行台未启动 -> direct_applied，建立首个版本槽）
    let dep1 = author
        .handle_request(
            "author",
            json!({
                "op": "author_deploy_to_runtime",
                "runtime_config": rt_cfg_path,
                "draft": {
                    "card": card_v1,
                    "view_inputs": view_inputs,
                    "view_outputs": view_outputs,
                    "steward_note": "首版上线 v1"
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(dep1["ok"], true, "{dep1}");
    assert_eq!(dep1["deploy_mode"], "direct_applied", "{dep1}");
    let rev1 = dep1["release_rev"].as_str().unwrap().to_owned();

    // 在运行台生产目录内模拟真实持久化数据库 data/arsenal.db（验证热更新与回滚绝不覆盖数据仓）
    let prod_data_dir = runtime_dir.join("payload").join("live-card").join("data");
    fs::create_dir_all(&prod_data_dir).unwrap();
    let arsenal_sentinel = prod_data_dir.join("arsenal.db");
    fs::write(&arsenal_sentinel, b"SQLITE-SENTINEL-KEEP-FOREVER").unwrap();

    // 启动线上运行台（此时持有 runtime-desk/runs/lock 排他锁）并跑通第 1 轮 v1
    let client = ClientDesk::open(&rt_cfg_path).unwrap();
    let inst = client
        .handle_request(
            "runtime",
            json!({
                "op": "instance_create",
                "card_id": "live-card",
                "name": "线上热更新测试房",
                "trigger_kind": "manual",
                "inputs": {"tokens": "100"}
            }),
        )
        .await
        .unwrap();
    let iid = inst["instance"]["id"].as_str().unwrap().to_owned();

    let r1 = client
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(r1["round"]["status"], "succeeded", "{r1}");
    assert_eq!(r1["round"]["outputs"][0]["value"], "v1", "{r1}");
    assert_eq!(r1["release_rev"], rev1, "{r1}");

    // 2. 运行台 24h 在线期间，作者台修改为 v2 并一键热发布 -> 必须走 staged_hot_update（零原地覆写）
    let card_v2 = make_card("线上产线 v2");
    fs::write(au_card_dir.join("card.json"), serde_json::to_vec_pretty(&card_v2).unwrap()).unwrap();
    fs::write(&au_srv, make_fuel_release_test_mcp_py("v2", false)).unwrap();

    let dep2 = author
        .handle_request(
            "author",
            json!({
                "op": "author_deploy_to_runtime",
                "runtime_config": rt_cfg_path,
                "draft": {
                    "card": card_v2,
                    "view_inputs": view_inputs,
                    "view_outputs": view_outputs,
                    "steward_note": "热更新至 v2"
                }
            }),
        )
        .await
        .unwrap();
    assert_eq!(dep2["ok"], true, "{dep2}");
    assert_eq!(dep2["deploy_mode"], "staged_hot_update", "在线运行台必须走版本槽暂存而非原地覆盖：{dep2}");
    assert_eq!(dep2["pending_activation"], true, "{dep2}");
    let rev2 = dep2["release_rev"].as_str().unwrap().to_owned();

    // 生产目录尚未被作者台强行覆写，依然是 v1
    let prod_srv_before = fs::read_to_string(runtime_dir.join("payload/live-card/server.py")).unwrap();
    assert!(prod_srv_before.contains("VERSION = \"v1\""), "在线发版期间绝不得原地撕裂旧版代码");

    // 3. 运行台无需重启，直接跑第 2 轮 -> 轮次边界自动无感切槽至 v2、无 card.changed，并验证首轮成功转正 healthy
    let r2 = client
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(r2["round"]["status"], "succeeded", "热切换至 v2 必须无缝成功：{r2}");
    assert_eq!(r2["round"]["outputs"][0]["value"], "v2", "{r2}");
    assert_eq!(r2["release_rev"], rev2, "{r2}");
    assert_eq!(fs::read(&arsenal_sentinel).unwrap(), b"SQLITE-SENTINEL-KEEP-FOREVER");

    let rels_after_v2 = client
        .handle_request("runtime", json!({"op": "card_releases_list", "card_id": "live-card"}))
        .await
        .unwrap();
    assert_eq!(rels_after_v2["releases"][0]["current_rev"], rev2, "{rels_after_v2}");
    assert_eq!(rels_after_v2["releases"][0]["previous_rev"], rev1, "{rels_after_v2}");
    assert_eq!(rels_after_v2["releases"][0]["canary_status"], "healthy", "{rels_after_v2}");

    // 4. 推送有致命缺陷的 v3（MCP 返回 isError=true）-> 第 3 轮触发金丝雀自动回滚至 v2 -> 第 4 轮立刻在 v2 自愈成功！
    let card_v3 = make_card("线上产线 v3 坏版本");
    let v3_files = vec![
        ("card.json".to_owned(), serde_json::to_vec_pretty(&card_v3).unwrap()),
        ("server.py".to_owned(), make_fuel_release_test_mcp_py("v3", true).into_bytes()),
    ];
    let dep3 = client
        .deploy_release_bundle("live-card", &v3_files, None, Some("推送坏版本 v3"), true)
        .unwrap();
    assert_eq!(dep3["activated_now"], true, "{dep3}");

    let r3 = client
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(r3["round"]["status"], "failed", "{r3}");
    assert_eq!(
        r3["canary_rollback"]["current_rev"], rev2,
        "坏版本 v3 必须触发金丝雀自动回滚至稳定版 v2：{r3}"
    );
    assert_eq!(fs::read(&arsenal_sentinel).unwrap(), b"SQLITE-SENTINEL-KEEP-FOREVER");

    // 第 4 轮无需人工介入，直接在自动回滚后的 v2 上恢复成功
    let r4 = client
        .handle_request("runtime", json!({"op": "instance_wake", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(r4["round"]["status"], "succeeded", "自动回滚后应立即可用：{r4}");
    assert_eq!(r4["round"]["outputs"][0]["value"], "v2", "{r4}");
    assert_eq!(r4["release_rev"], rev2, "{r4}");

    assert!(client.shutdown().await);
    assert!(author.shutdown().await);
}
