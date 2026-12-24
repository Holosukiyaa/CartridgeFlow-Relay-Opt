#![allow(unused_imports)]
//! 单轮执行引擎（R2/R2d）、持久保险库（R3a/R3b）提交栅栏与滚动淘汰回归测试。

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
