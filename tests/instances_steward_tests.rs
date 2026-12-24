#![allow(unused_imports)]
//! 长期运行实例（R4/R4a/R4b/R4c）、AI 节点适配器（R2e）与双层实例管家（R4d）集成测试。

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
