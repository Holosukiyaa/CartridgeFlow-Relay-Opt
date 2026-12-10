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
            next_due_epoch: next_due,
            last_run_at_epoch: Some(1000),
        },
        active_inputs: Map::new(),
        pending_inputs: None,
        policy_overrides: PolicyOverrideSnap::default(),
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

    // 2. 越界 timeout_ms (> 300000) 必须被拒绝（守住 R1 上限铁律）
    let local_bad_timeout = work.join("local-bad-timeout.json");
    fs::write(
        &local_bad_timeout,
        serde_json::to_string_pretty(&json!({
            "schema": "relay.package-local/1",
            "timeout_ms": 999999,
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
            next_due_epoch: Some(1500),
            last_run_at_epoch: Some(1000),
        },
        active_inputs: Map::new(),
        pending_inputs: None,
        policy_overrides: PolicyOverrideSnap::default(),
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
            assert!(html.contains("single-tab-ext"));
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
    assert_eq!(forked["session"]["native_session_id"], "acp-forked-2");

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
            last_run_at_epoch: None,
            next_due_epoch: None,
        },
        active_inputs: Map::new(),
        pending_inputs: None,
        policy_overrides: PolicyOverrideSnap::default(),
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
