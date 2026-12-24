#![allow(unused_imports)]
//! 客户运行台（R5）、Linux 无头守护（B6）、看门狗复盘、Token 预算熔断与零停机热更新回归测试。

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

    // 额外校验：自动回滚后实例必须保持/恢复为 active，且回滚简报符合 OnDutyBriefing 严格结构
    let detail_after_rb = client
        .handle_request("runtime", json!({"op": "instance_detail", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(
        detail_after_rb["instance"]["status"], "active",
        "金丝雀自动回滚后应保持 active 以恢复 24h 值班：{detail_after_rb}"
    );
    let brief_val = detail_after_rb["latest_briefing"].clone();
    let parsed: cartridgeflow_relay::OnDutyBriefing =
        serde_json::from_value(brief_val).expect("回滚简报必须符合 OnDutyBriefing Schema");
    assert!(!parsed.briefing_id.is_empty());
    assert!(!parsed.fallback_boundary_note.is_empty());

    assert!(client.shutdown().await);
    assert!(author.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn regression_24h_budget_briefing_schema_and_next_day_auto_resume() {
    let py = find_test_python();
    let work = TempGuard::new("budget-briefing-auto-resume");
    let cards_root = work.path().join("cards");
    let card_dir = cards_root.join("fuel-card");
    fs::create_dir_all(&card_dir).unwrap();
    let srv_path = card_dir.join("server.py");
    fs::write(&srv_path, make_fuel_release_test_mcp_py("v1", false)).unwrap();

    let card_val = json!({
        "schema": "relay.card/1",
        "id": "fuel-card",
        "title": "预算次日自动复产回归卡带",
        "inputs": { "tokens": { "type": "string", "required": true } },
        "tools": { "gen": { "role": "worker", "name": "produce_item" } },
        "steps": [{ "id": "s1", "tool": "gen", "args": { "tokens": { "input": "tokens" } } }],
        "outputs": { "res": { "type": "object", "from": { "step": "s1" } } }
    });
    let card_bytes = serde_json::to_vec_pretty(&card_val).unwrap();
    fs::write(card_dir.join("card.json"), &card_bytes).unwrap();
    let digest = cartridgeflow_relay::card_rules::validate_card_bytes(&card_bytes, None)
        .unwrap()
        .validation_json()["digest"]
        .as_str()
        .unwrap()
        .to_owned();

    let bindings_path = work.path().join("bindings.json");
    fs::write(
        &bindings_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.bindings/1",
            "timeout_ms": 30000,
            "roles": {
                "worker": {
                    "command": py,
                    "args": [srv_path.to_string_lossy().to_string()],
                    "tools": ["produce_item"],
                    "pass_env": []
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let runs_root = work.path().join("runtime-runs");
    fs::create_dir_all(&runs_root).unwrap();
    let cfg_path = work.path().join("runtime.json");
    fs::write(
        &cfg_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "relay.desktop/1",
            "cards_root": cards_root,
            "runs_root": runs_root,
            "bindings": bindings_path,
            "cards": [{
                "id": "fuel-card",
                "title": "预算次日自动复产回归卡带",
                "path": "fuel-card/card.json",
                "digest": digest,
                "fixed_inputs": {},
                "inputs": [{ "key": "tokens", "label": "tokens", "default": "600", "choices": [], "max_chars": 32 }],
                "outputs": [{ "label": "版本", "pointer": "/outputs/res/version" }]
            }]
        }))
        .unwrap(),
    )
    .unwrap();

    let host = DesktopHost::open(&cfg_path, DesktopRole::Runtime).unwrap();
    let created = host
        .request(json!({
            "op": "instance_create",
            "card_id": "fuel-card",
            "name": "预算熔断自动复产实例",
            "trigger_kind": "interval",
            "interval_secs": 300,
            "inputs": { "tokens": "600" }
        }))
        .await
        .unwrap();
    let iid = created["instance"]["id"].as_str().unwrap().to_owned();

    // 设单实例日上限 500 token，跑一轮 600 token 触发预算软暂停
    host.request(json!({
        "op": "budget_update",
        "scope": "instance",
        "instance_id": iid,
        "daily_token_limit": 500,
        "pause_on_limit": true
    }))
    .await
    .unwrap();

    let r1 = host
        .request(json!({"op": "instance_wake", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(r1["round"]["status"], "succeeded", "{r1}");

    let det = host
        .request(json!({"op": "instance_detail", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(det["instance"]["status"], "paused", "超日限额应进入软暂停：{det}");
    assert_eq!(det["instance"]["paused_by_budget"], true, "应标记 paused_by_budget=true：{det}");
    let brief_val = det["latest_briefing"].clone();
    let parsed: cartridgeflow_relay::OnDutyBriefing =
        serde_json::from_value(brief_val).expect("预算熔断简报必须符合 OnDutyBriefing Schema");
    assert!(!parsed.briefing_id.is_empty());
    assert!(!parsed.trigger_event.is_empty());
    assert!(!parsed.fallback_boundary_note.is_empty());

    // 推进到次日（+86400s）执行一次 tick_scheduler_once，验证预算软暂停实例自动恢复 active
    let tomorrow_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 86_400
        + 600;
    host.tick_scheduler_once(tomorrow_epoch, None).await;

    let det2 = host
        .request(json!({"op": "instance_detail", "instance_id": iid}))
        .await
        .unwrap();
    assert_eq!(
        det2["instance"]["status"], "active",
        "次日日切清零后，因预算软暂停的实例应自动恢复 active：{det2}"
    );
    assert_eq!(det2["instance"]["paused_by_budget"], false, "{det2}");

    assert!(host.shutdown().await);
}

#[tokio::test(flavor = "current_thread")]
async fn regression_b6_http_error_codes_by_path_media_and_notify_filter() {
    use cartridgeflow_relay::headless_daemon::{
        HeadlessOptions, SmtpNotifyConfig, http_client_json, should_notify_instance_event,
        start_headless_server,
    };
    use std::io::{Read, Write};
    use std::net::TcpStream;

    // 1. 验证通知过滤器排除了非告警噪音事件
    let smtp_cfg = SmtpNotifyConfig {
        host: "smtp.qq.com".into(),
        port: 465,
        user: "u@qq.com".into(),
        pass: "p".into(),
        to: "t@qq.com".into(),
        from_name: "CF".into(),
        public_url: "http://127.0.0.1:18420".into(),
        notify_all_success: true,
    };
    for noisy in ["hot_update_staged", "paused", "resumed", "reflection", "deleted"] {
        assert!(
            !should_notify_instance_event(&smtp_cfg, noisy, "needs_attention", false),
            "状态 {noisy} 不应在 needs_attention 下误发告警邮件"
        );
    }

    let work = TempGuard::new("b6-by-path-and-codes");
    let config = rolling_fixture_config(work.path());
    let data_dir = work.path().join("data");
    let media_dir = data_dir.join("media");
    fs::create_dir_all(&media_dir).unwrap();
    let sample_txt = media_dir.join("hello.txt");
    fs::write(&sample_txt, b"hello-b6-media").unwrap();

    let opts = HeadlessOptions {
        config_path: config.clone(),
        listen_addr: "127.0.0.1:0".into(),
        data_dir: Some(data_dir),
        media_dir: Some(media_dir),
        news_db: None,
    };
    let (addr, server) = start_headless_server(opts, false).unwrap();
    let base = format!("http://{addr}");
    let bindings_path = config.parent().unwrap().join("bindings.json");

    tokio::task::spawn_blocking(move || {
        // 2. 不存在卡带回滚必须返回非 200（400/409），确保 ctl rollback 退出码非 0
        let (rb_status, rb_body) = http_client_json(
            &base,
            "POST",
            "/api/rollback",
            Some(&json!({"card_id": "nonexistent-card"})),
            None,
        )
        .unwrap();
        assert!(
            rb_status == 400 || rb_status == 409,
            "回滚失败必须返回 400/409，实际 {rb_status}: {rb_body}"
        );

        // 3. GET /api/media/by-path 放行 media_dir 内合法文件，拒绝 bindings.json
        let raw_get = |path_q: &str| -> (u16, String) {
            let mut s = TcpStream::connect(addr).unwrap();
            let req = format!(
                "GET /api/media/by-path?path={path_q} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
            );
            s.write_all(req.as_bytes()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            let code = out
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|c| c.parse::<u16>().ok())
                .unwrap_or(0);
            (code, out)
        };
        let enc = |p: &Path| -> String {
            p.to_string_lossy()
                .bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        (b as char).to_string()
                    }
                    _ => format!("%{b:02X}"),
                })
                .collect()
        };
        let (ok_code, ok_resp) = raw_get(&enc(&sample_txt));
        assert_eq!(ok_code, 200, "合法 media_dir 文件应返回 200：{ok_resp}");
        assert!(ok_resp.ends_with("hello-b6-media"), "{ok_resp}");

        let (deny_code, deny_resp) = raw_get(&enc(&bindings_path));
        assert_eq!(deny_code, 403, "bindings.json 必须被拒绝：{deny_resp}");
    })
    .await
    .unwrap();

    let _ = server.shutdown().await;
}
