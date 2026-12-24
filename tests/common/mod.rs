#![allow(dead_code, unused_imports)]
//! 集成测试公共脚手架（临时目录守卫、滚动库固件、Python/MCP 桩生成器）。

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

pub struct TempGuard(PathBuf);

impl TempGuard {
    pub fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = env::temp_dir().join(format!("cf-relay-test-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = env::temp_dir().join(format!("cf-relay-test-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

// ===== 长期实例滚动存证库（`*-instance-records`）回归 =====

/// 准备一个已授权的 print-quote 目录包，返回 runtime.json 路径。
pub fn rolling_fixture_config(work: &Path) -> PathBuf {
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

pub async fn rolling_fixture_instance(host: &DesktopHost) -> String {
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
pub fn instance_records_runs_dir(work: &Path) -> PathBuf {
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
pub fn committed_slot_dirs(runs: &Path) -> Vec<String> {
    fs::read_dir(runs)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|n| !n.starts_with('.'))
        .collect()
}

pub async fn wake_round(host: &DesktopHost, inst_id: &str) -> Value {
    host.request(json!({"op": "instance_wake", "instance_id": inst_id}))
        .await
        .unwrap_or_else(|e| panic!("instance_wake 返回错误：{e:?}"))
}

/// 构造一份 minimal.json 卡带的"运行中"报告，用于直接驱动 RecordStore。
pub fn rolling_running_report(card_digest: &Value, request_id: &str) -> Value {
    json!({
        "request_id": request_id,
        "status": "running",
        "card_digest": card_digest,
        "input_digest": strict_json::canonical_digest(&json!({"text": "hi"})).unwrap(),
        "steps": [{"id": "work", "status": "not_started"}],
        "artifacts": []
    })
}

pub fn find_test_python() -> String {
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

pub fn make_fuel_release_test_mcp_py(version_tag: &str, fail_tool: bool) -> String {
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
