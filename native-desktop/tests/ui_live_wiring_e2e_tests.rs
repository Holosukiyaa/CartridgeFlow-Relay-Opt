//! L2 端到端真实后端接线验证（直连真实 ClientDesk / AuthorDesk + 真实卡带目录，零 Mock，零污染正式数据）。
//! 逐项断言前端实际发送的 JSON 载荷与读取的响应字段与后端 100% 严丝合缝，彻底杜绝「有样式没接线 / 左栏空壳」。

use cf_native_desktop::author_app::state::build_draft_spec;
use cf_native_desktop::bridge::{AuthorBridge, RuntimeBridge, check_ok_payload};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn make_temp_config(src_cfg: &Path, tag: &str) -> Option<(PathBuf, PathBuf)> {
    if !src_cfg.is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(src_cfg).ok()?;
    let mut doc: Value = serde_json::from_str(&raw).ok()?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("cf-native-l2-{tag}-{nonce}"));
    std::fs::create_dir_all(&dir).ok()?;
    let runs_dir = dir.join("runs");
    std::fs::create_dir_all(&runs_dir).ok()?;
    doc["runs_root"] = json!(runs_dir.to_string_lossy());
    // 保持指向真实 cards_root（若原配置为相对路径则解析为绝对路径）
    if let Some(cr) = doc["cards_root"].as_str() {
        let p = PathBuf::from(cr);
        if p.is_relative() {
            if let Some(parent) = src_cfg.parent() {
                doc["cards_root"] = json!(parent.join(p).to_string_lossy());
            }
        }
    }
    let cfg_path = dir.join(format!("{tag}.json"));
    std::fs::write(&cfg_path, serde_json::to_vec_pretty(&doc).unwrap()).ok()?;
    Some((dir, cfg_path))
}

#[test]
fn l2_runtime_bridge_live_wiring_all_core_paths() {
    let live_cfg = PathBuf::from(r"C:\Users\Holo\WorkSpace\Code\CF-Relay-Opt\target\live-runtime\runtime.json");
    let Some((tmp_dir, cfg_path)) = make_temp_config(&live_cfg, "runtime") else {
        eprintln!("跳过 L2 运行台实测：未找到 {:?}", live_cfg);
        return;
    };

    let bridge = RuntimeBridge::open(&cfg_path).expect("打开真实 ClientDesk 失败");

    // 1. catalog
    let cat = bridge
        .call_blocking(RuntimeBridge::req_catalog())
        .expect("catalog 失败");
    let cards = cat["cards"].as_array().expect("cards 必须为数组");
    assert!(!cards.is_empty(), "catalog 必须包含真实卡带");
    let card_id = cards
        .iter()
        .find(|c| c["id"].as_str() == Some("viral-kernel-forge"))
        .or_else(|| cards.first())
        .and_then(|c| c["id"].as_str())
        .unwrap()
        .to_owned();

    // 2. runtime_env_health（验证前端读取的 all_core_ready / keys / tools[].label / tools[].ready）
    let env = bridge
        .call_blocking(RuntimeBridge::req_runtime_env_health())
        .expect("runtime_env_health 失败");
    check_ok_payload(&env).expect("runtime_env_health ok 必须为 true");
    assert!(env["all_core_ready"].is_boolean(), "缺少 all_core_ready");
    let tools = env["tools"].as_array().expect("tools 必须为数组");
    assert!(!tools.is_empty());
    assert!(tools[0]["label"].is_string(), "tools[0] 必须含 label");
    assert!(tools[0]["ready"].is_boolean(), "tools[0] 必须含 ready");

    // 3. steward_engine_get & runtime_supply_chain
    let eng = bridge
        .call_blocking(RuntimeBridge::req_steward_engine_get())
        .expect("steward_engine_get 失败");
    assert!(eng["config"].is_object(), "steward_engine_get 必须含 config");
    let sc = bridge
        .call_blocking(RuntimeBridge::req_runtime_supply_chain())
        .expect("runtime_supply_chain 失败");
    check_ok_payload(&sc).expect("runtime_supply_chain ok 必须为 true");

    // 3b. 资源燃料表、预算更新与零停机版本槽接口实盘接线
    let uo = bridge
        .call_blocking(RuntimeBridge::req_usage_overview())
        .expect("usage_overview 失败");
    check_ok_payload(&uo).expect("usage_overview ok 必须为 true");
    assert!(uo["usage"]["today"].is_object(), "usage_overview 必须含 today 统计");
    let bu = bridge
        .call_blocking(RuntimeBridge::req_budget_update(json!({
            "scope": "fleet",
            "daily_token_limit": 500000,
            "daily_cost_limit_usd": 12.5,
            "warn_pct": 75,
            "pause_on_limit": true,
        })))
        .expect("budget_update 失败");
    check_ok_payload(&bu).expect("budget_update ok 必须为 true");
    assert_eq!(bu["fleet_budget"]["daily_token_limit"], 500000);
    let rels = bridge
        .call_blocking(RuntimeBridge::req_card_releases_list(None))
        .expect("card_releases_list 失败");
    check_ok_payload(&rels).expect("card_releases_list ok 必须为 true");
    assert!(rels["releases"].is_array(), "card_releases_list 必须含 releases 数组");
    let hrel = bridge
        .call_blocking(RuntimeBridge::req_card_hot_reload())
        .expect("card_hot_reload 失败");
    check_ok_payload(&hrel).expect("card_hot_reload ok 必须为 true");

    // 4. fleet_overview + fleet_ask（验证左栏总控 AI 实际读写 fleet_state.messages）
    let fl0 = bridge
        .call_blocking(RuntimeBridge::req_fleet_overview())
        .expect("fleet_overview 失败");
    assert!(fl0["fleet_state"]["messages"].is_array(), "fleet_overview 必须含 fleet_state.messages");
    assert!(fl0["fleet_state"]["pending_proposals"].is_array(), "fleet_overview 必须含 fleet_state.pending_proposals");

    let fl_ask = bridge
        .call_blocking(RuntimeBridge::req_fleet_ask("巡检全部房间", "confirm_high_risk"))
        .expect("fleet_ask 失败");
    check_ok_payload(&fl_ask).expect("fleet_ask 业务返回异常");
    assert!(
        fl_ask["fleet_state"]["messages"]
            .as_array()
            .is_some_and(|m| m.len() >= 2),
        "fleet_ask 必须真实写入用户与总控 AI 回复到 fleet_state.messages"
    );
    let fl1 = bridge
        .call_blocking(RuntimeBridge::req_fleet_overview())
        .expect("二次 fleet_overview 失败");
    assert!(
        fl1["fleet_state"]["messages"]
            .as_array()
            .is_some_and(|m| m.len() >= 2),
        "fleet_overview 必须持久化读回总控 AI 对话"
    );

    // 5. instance_create -> instance_detail -> steward_ask（验证本房专属管家读写 steward_state.messages 与 policy）
    let created = bridge
        .call_blocking(RuntimeBridge::req_instance_create(json!({
            "op": "instance_create",
            "card_id": card_id,
            "name": "L2 接线自检临时房",
            "trigger_kind": "manual",
            "inputs": {},
        })))
        .expect("instance_create 失败");
    let iid = created["instance"]["id"]
        .as_str()
        .expect("新建实例必须返回 instance.id")
        .to_owned();

    let det0 = bridge
        .call_blocking(RuntimeBridge::req_instance_detail(&iid))
        .expect("instance_detail 失败");
    assert!(det0["steward_state"]["messages"].is_array(), "instance_detail 必须含 steward_state.messages");
    assert!(det0["policy"].is_object(), "instance_detail 必须含 policy");

    let st_ask = bridge
        .call_blocking(RuntimeBridge::req_steward_ask(&iid, "巡检状态", "confirm_high_risk"))
        .expect("steward_ask 失败");
    check_ok_payload(&st_ask).expect("steward_ask 业务返回异常");
    assert!(
        st_ask["steward_state"]["messages"]
            .as_array()
            .is_some_and(|m| m.len() >= 2),
        "steward_ask 必须真实写入本房专属管家对话"
    );

    // 6. runtime_vault_list（两步法：先摘要、再取单仓明细）+ runtime_vault_read + runtime_input_preview
    let vlist = bridge
        .call_blocking(RuntimeBridge::req_runtime_vault_list(&card_id, None))
        .expect("runtime_vault_list 摘要失败");
    check_ok_payload(&vlist).expect("runtime_vault_list ok 必须为 true");
    let vaults = vlist["vaults"].as_array().expect("vaults 必须为数组");
    assert!(!vaults.is_empty(), "viral-kernel-forge 必须挂载至少 1 个素材仓");
    let first_vid = vaults[0]["id"].as_str().unwrap();
    let vdet = bridge
        .call_blocking(RuntimeBridge::req_runtime_vault_list(&card_id, Some(first_vid)))
        .expect("runtime_vault_list 明细失败");
    check_ok_payload(&vdet).expect("runtime_vault_list 明细 ok 必须为 true");
    if vdet["kind"].as_str() == Some("docs_vault") {
        let files = vdet["files"].as_array().expect("docs_vault 必须含 files");
        assert!(!files.is_empty(), "docs_vault 必须含真实文档");
        let rel = files[0]["rel_path"].as_str().unwrap();
        let fread = bridge
            .call_blocking(RuntimeBridge::req_runtime_vault_read(&card_id, Some(first_vid), rel))
            .expect("runtime_vault_read 失败");
        check_ok_payload(&fread).expect("runtime_vault_read ok 必须为 true");
        assert!(!fread["content"].as_str().unwrap_or("").is_empty(), "文档正文不得为空");
    }
    let prev = bridge
        .call_blocking(RuntimeBridge::req_runtime_input_preview(&card_id, "track_profile", "all_4_priority"))
        .expect("runtime_input_preview 失败");
    check_ok_payload(&prev).expect("runtime_input_preview ok 必须为 true");

    // 7. 热更新 / 排程 / 看门狗 / 复盘 / 删除闭环
    let upd_in = bridge
        .call_blocking(RuntimeBridge::req_instance_update_inputs(&iid, json!({"max_age_hours": "168"})))
        .expect("instance_update_inputs 失败");
    assert!(upd_in["instance"].is_object());
    let upd_tr = bridge
        .call_blocking(RuntimeBridge::req_instance_update_trigger(json!({
            "instance_id": iid,
            "trigger_kind": "interval",
            "interval_secs": 3600,
        })))
        .expect("instance_update_trigger 失败");
    assert!(upd_tr["instance"].is_object());
    let upd_wd = bridge
        .call_blocking(RuntimeBridge::req_instance_update_watchdog(json!({
            "instance_id": iid,
            "enabled": true,
            "empty_output_streak_threshold": 3,
            "reflect_every_n_rounds": 10,
        })))
        .expect("instance_update_watchdog 失败");
    check_ok_payload(&upd_wd).expect("instance_update_watchdog ok 必须为 true");
    let refl = bridge
        .call_blocking(RuntimeBridge::req_instance_run_reflection(&iid))
        .expect("instance_run_reflection 失败");
    check_ok_payload(&refl).expect("instance_run_reflection ok 必须为 true");
    let del = bridge
        .call_blocking(RuntimeBridge::req_instance_delete(&iid))
        .expect("instance_delete 失败");
    check_ok_payload(&del).expect("instance_delete ok 必须为 true");

    assert!(bridge.shutdown_blocking());
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn l2_author_bridge_live_wiring_all_core_paths() {
    let live_cfg = PathBuf::from(r"C:\Users\Holo\AppData\Local\Temp\cf-relay-opt-live\author-desk\author.json");
    let Some((tmp_dir, cfg_path)) = make_temp_config(&live_cfg, "author") else {
        eprintln!("跳过 L2 设计台实测：未找到 {:?}", live_cfg);
        return;
    };

    let bridge = AuthorBridge::open(&cfg_path).expect("打开真实 AuthorDesk 失败");

    // 1. catalog + inspect + author_xray + author_presets_list
    let cat = bridge.call_blocking(json!({"op": "catalog"})).expect("catalog 失败");
    let cards = cat["cards"].as_array().expect("cards 必须为数组");
    let cat_card = cards
        .iter()
        .find(|c| c["id"].as_str() == Some("viral-kernel-forge"))
        .or_else(|| cards.first())
        .expect("缺少真实卡带");
    let card_id = cat_card["id"].as_str().unwrap().to_owned();

    let insp = bridge
        .call_blocking(json!({"op": "inspect", "card_id": card_id}))
        .expect("inspect 失败");
    let card_json = insp["card"].clone();
    assert!(card_json["steps"].as_array().is_some_and(|s| !s.is_empty()));

    let xray = bridge
        .call_blocking(json!({"op": "author_xray", "card_id": card_id}))
        .expect("author_xray 失败");
    let vaults = xray["attached_vaults"].as_array().expect("attached_vaults 必须为数组");
    assert!(!vaults.is_empty(), "必须包含外挂仓");

    let presets = bridge
        .call_blocking(json!({"op": "author_presets_list", "card_id": card_id}))
        .expect("author_presets_list 失败");
    assert!(presets["presets_doc"]["presets"].as_array().is_some_and(|a| !a.is_empty()));

    // 2. build_draft_spec + author_validate_draft（验证 DraftPackageSpec 100% 合法通过）
    let draft = build_draft_spec(&card_json, Some(cat_card), Some(&xray), &Map::new());
    let val_res = bridge
        .call_blocking(json!({"op": "author_validate_draft", "draft": draft}))
        .expect("author_validate_draft 失败");
    assert_eq!(
        val_res["valid"].as_bool(),
        Some(true),
        "草稿契约校验必须 valid=true，实际返回：{val_res}"
    );

    // 3. 文档仓 author_vault_open + author_docs_vault_read
    if let Some(doc_v) = vaults.iter().find(|v| v["kind"].as_str() == Some("docs_vault")) {
        let vid = doc_v["id"].as_str().unwrap();
        let opened = bridge
            .call_blocking(json!({"op": "author_vault_open", "card_id": card_id, "vault_id": vid}))
            .expect("author_vault_open 失败");
        check_ok_payload(&opened).expect("author_vault_open 必须 ok=true");
        let files = opened["docs_vault_meta"]["files"]
            .as_array()
            .expect("docs_vault_meta.files 必须为数组");
        assert!(!files.is_empty(), "文档仓必须真实扫描出文件");
        let first_rel = files[0]["rel_path"].as_str().unwrap();
        let rd = bridge
            .call_blocking(json!({
                "op": "author_docs_vault_read",
                "card_id": card_id,
                "vault_id": vid,
                "rel_path": first_rel,
            }))
            .expect("author_docs_vault_read 失败");
        check_ok_payload(&rd).expect("author_docs_vault_read 必须 ok=true");
        assert!(!rd["content"].as_str().unwrap_or("").is_empty(), "文档正文不得为空");
    }

    // 4. 数据仓 author_datastore_query
    if let Some(ds_v) = vaults.iter().find(|v| v["kind"].as_str() == Some("datastore")) {
        let vid = ds_v["id"].as_str().unwrap();
        let q = bridge
            .call_blocking(json!({
                "op": "author_datastore_query",
                "card_id": card_id,
                "vault_id": vid,
                "q": "",
                "limit": 10,
            }))
            .expect("author_datastore_query 失败");
        check_ok_payload(&q).expect("author_datastore_query 必须 ok=true");
        assert!(q["items"].is_array(), "datastore query 必须返回 items 数组");
    }

    // 5. 节点源码只读 author_read_code_file
    let first_step = card_json["steps"][0]["id"].as_str().unwrap();
    let code_file = xray["steps"][first_step]["code_entry"]["file"]
        .as_str()
        .unwrap_or("server.py");
    let code = bridge
        .call_blocking(json!({
            "op": "author_read_code_file",
            "card_id": card_id,
            "file": code_file,
        }))
        .expect("author_read_code_file 失败");
    check_ok_payload(&code).expect("author_read_code_file 必须 ok=true");
    assert!(
        code["content"].as_str().or_else(|| code["code"].as_str()).is_some_and(|s| !s.is_empty()),
        "源码内容不得为空"
    );

    // 6. 左侧 AI 代理全链路：author_agent_status + agent_drivers_list + start + list + read + checkpoint + permission + commands + terminal_launch
    let st = bridge
        .call_blocking(json!({"op": "author_agent_status", "card_id": card_id}))
        .expect("author_agent_status 失败");
    check_ok_payload(&st).expect("author_agent_status 必须 ok=true");

    let drvs = bridge
        .call_blocking(json!({"op": "agent_drivers_list"}))
        .expect("agent_drivers_list 失败");
    check_ok_payload(&drvs).expect("agent_drivers_list 必须 ok=true");
    let rec_drv = drvs["recommended_driver_id"].as_str().unwrap_or("");
    assert!(!rec_drv.is_empty() && rec_drv != "agy", "推荐驱动不得为空或错误硬编码 agy");

    let started = bridge
        .call_blocking(json!({
            "op": "agent_session_start",
            "card_id": card_id,
            "active_step_id": first_step,
            "driver_id": "cf-builtin",
            "permission_profile": "card_dev",
        }))
        .expect("agent_session_start 失败");
    check_ok_payload(&started).expect("agent_session_start 必须 ok=true");
    let sid = started["session"]["session_id"]
        .as_str()
        .expect("必须返回 session_id")
        .to_owned();
    assert!(
        started["messages"].as_array().is_some_and(|m| !m.is_empty()),
        "新会话必须包含宿主欢迎消息"
    );

    let slist = bridge
        .call_blocking(json!({"op": "agent_session_list", "card_id": card_id}))
        .expect("agent_session_list 失败");
    assert_eq!(slist["active_session_id"].as_str(), Some(sid.as_str()));
    assert!(
        slist["messages"].as_array().is_some_and(|m| !m.is_empty()),
        "agent_session_list 必须携带 active session 的真实消息"
    );

    let sread = bridge
        .call_blocking(json!({"op": "agent_session_read", "session_id": sid, "limit": 80}))
        .expect("agent_session_read 失败");
    check_ok_payload(&sread).expect("agent_session_read 必须 ok=true");
    assert!(sread["messages"].as_array().is_some_and(|m| !m.is_empty()));

    let perm_res = bridge
        .call_blocking(json!({
            "op": "agent_session_set_permission",
            "session_id": sid,
            "permission_profile": "safe_tune",
        }))
        .expect("agent_session_set_permission 失败");
    check_ok_payload(&perm_res).expect("agent_session_set_permission 必须 ok=true");

    let cp_save = bridge
        .call_blocking(json!({
            "op": "agent_checkpoint_save",
            "card_id": card_id,
            "session_id": sid,
            "kind": "edit",
            "title": "L2 自检快照",
        }))
        .expect("agent_checkpoint_save 失败");
    check_ok_payload(&cp_save).expect("agent_checkpoint_save 必须 ok=true");

    let cp_list = bridge
        .call_blocking(json!({"op": "agent_checkpoint_list", "card_id": card_id}))
        .expect("agent_checkpoint_list 失败");
    check_ok_payload(&cp_list).expect("agent_checkpoint_list 必须 ok=true");
    assert!(cp_list["checkpoints"].as_array().is_some_and(|a| !a.is_empty()));

    let cmds = bridge
        .call_blocking(json!({"op": "agent_commands_list", "driver_id": "cf-builtin", "session_id": sid}))
        .expect("agent_commands_list 失败");
    check_ok_payload(&cmds).expect("agent_commands_list 必须 ok=true");
    assert!(
        cmds["host_commands"].as_array().is_some_and(|a| !a.is_empty()),
        "agent_commands_list 必须返回非空 host_commands，实际：{cmds}"
    );

    // 若存在支持 CLI 终端的外部驱动（如 antigravity），验证 agent_terminal_launch（不弹出窗口）
    if let Some(term_drv) = drvs["drivers"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find(|d| {
                d["available"].as_bool() == Some(true)
                    && d["manifest"]["supports_terminal"].as_bool() == Some(true)
            })
        })
        .and_then(|d| d["manifest"]["id"].as_str())
    {
        let term = bridge
            .call_blocking(json!({
                "op": "agent_terminal_launch",
                "card_id": card_id,
                "driver_id": term_drv,
                "spawn_window": false,
            }))
            .expect("agent_terminal_launch 失败");
        check_ok_payload(&term).expect("外部驱动 agent_terminal_launch 必须 ok=true");
    }

    let relay = bridge
        .call_blocking(json!({"op": "author_relay_read", "card_id": card_id, "step_id": first_step}))
        .expect("author_relay_read 失败");
    check_ok_payload(&relay).expect("author_relay_read 必须 ok=true");

    assert!(bridge.shutdown_blocking());
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
