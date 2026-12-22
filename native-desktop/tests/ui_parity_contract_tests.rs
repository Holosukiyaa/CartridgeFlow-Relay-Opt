//! L1 自动化契约与防回退校验套件（对照 tests/ui_rewrite_parity_spec.md）。
//! 保障：
//! 1. 客户运行台 34/34 op、作者设计台 58/58 op、6+8 种推送事件无一遗漏；
//! 2. 方案 B 纵向地铁蓝图 + 跨节点共享插槽联动（如 focus_keywords -> [01, 03]）数学精确；
//! 3. 关键词插槽胶囊切分与截断计数无偏差；
//! 4. 默认偏好满足「暖纸浅色、管家/AI 代理默认收起 0px、左栏宽 ≥260px 防截断」；
//! 5. 严禁出现任何 macOS 左上角红黄绿三点装饰。

use cf_native_desktop::contract::{
    AGENT_PUSH_EVENTS, AUTHOR_REQUIRED_OPS, RUNTIME_PUSH_EVENTS, RUNTIME_REQUIRED_OPS,
    UiPreferences, build_metro_topology, compact_keyword_chips, parse_keyword_tags,
};
use serde_json::json;
use std::collections::HashSet;
use std::path::PathBuf;

#[test]
fn l1_runtime_and_author_op_registries_are_complete_and_unique() {
    assert_eq!(RUNTIME_REQUIRED_OPS.len(), 39, "运行台必须覆盖全部 39 个后端 op");
    assert_eq!(AUTHOR_REQUIRED_OPS.len(), 58, "设计台必须覆盖全部 58 个显式后端 op");
    assert_eq!(RUNTIME_PUSH_EVENTS.len(), 6, "relay:event 必须覆盖全部 6 种事件");
    assert_eq!(AGENT_PUSH_EVENTS.len(), 8, "relay:agent_event 必须覆盖全部 8 种事件");

    let rt_set: HashSet<&str> = RUNTIME_REQUIRED_OPS.iter().copied().collect();
    assert_eq!(rt_set.len(), RUNTIME_REQUIRED_OPS.len(), "运行台 op 列表不得重复");
    let au_set: HashSet<&str> = AUTHOR_REQUIRED_OPS.iter().copied().collect();
    assert_eq!(au_set.len(), AUTHOR_REQUIRED_OPS.len(), "设计台 op 列表不得重复");

    // 校验所有运行台 34 个 op 均已在 runtime/desktop_host 或 runtime/client_desk 存在
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let client_rs = std::fs::read_to_string(repo_root.join("runtime/client_desk/ports/entry.rs")).unwrap();
    let host_rs = std::fs::read_to_string(repo_root.join("runtime/desktop_host/code/impl.rs")).unwrap();
    let author_rs = std::fs::read_to_string(repo_root.join("studio/author_desk/ports/entry.rs")).unwrap();

    for op in AUTHOR_REQUIRED_OPS {
        assert!(
            author_rs.contains(&format!("\"{op}\"")),
            "设计台后端 studio/author_desk/ports/entry.rs 未找到 op `{op}`"
        );
    }
    for op in RUNTIME_REQUIRED_OPS {
        // DesktopRequest 枚举为 PascalCase，ClientDesk 为 snake_case 字符串
        let pascal: String = op
            .split('_')
            .map(|seg| {
                let mut chs = seg.chars();
                match chs.next() {
                    Some(c) => c.to_ascii_uppercase().to_string() + chs.as_str(),
                    None => String::new(),
                }
            })
            .collect();
        assert!(
            client_rs.contains(&format!("\"{op}\"")) || host_rs.contains(&format!("{pascal} {{")),
            "运行台后端未找到 op `{op}` (PascalCase `{pascal}`)"
        );
    }
}

#[test]
fn l1_keyword_slot_tag_chips_and_compact_overflow() {
    let raw = "AI短片,脑洞反转,微电影,微观奇观,悬疑故事,Google Flow多镜头";
    let all = parse_keyword_tags(raw);
    assert_eq!(all.len(), 6);
    assert_eq!(all[0], "AI短片");
    assert_eq!(all[5], "Google Flow多镜头");

    let (vis, hidden) = compact_keyword_chips(raw, 3);
    assert_eq!(vis, vec!["AI短片", "脑洞反转", "微电影"]);
    assert_eq!(hidden, 3);
}

#[test]
fn l1_plan_b_vertical_metro_topology_and_shared_slot_arcs() {
    let card = json!({
        "id": "viral-kernel-forge",
        "steps": [
            {"id": "crawl_viral_pool", "args": {"track_profile": "/inputs/track_profile", "focus_keywords": "/inputs/focus_keywords"}},
            {"id": "decision_redline_gate", "args": {"max_age_hours": "/inputs/max_age_hours"}},
            {"id": "decision_potential_rank", "args": {"focus_keywords": {"from": "/inputs/focus_keywords"}}},
            {"id": "extract_script_comments", "args": {}},
            {"id": "capture_hook_evidence", "args": {}},
            {"id": "forge_kernel_feedstock", "args": {"forge_engine": "/inputs/forge_engine"}},
            {"id": "archive_kernel_arsenal", "args": {}}
        ]
    });
    let xray = json!({
        "slots": {
            "steps": {
                "crawl_viral_pool": {"label": "捕猎成名神作", "freedom": "slot"},
                "decision_redline_gate": {"label": "去水帖红线闸", "freedom": "slot"},
                "decision_potential_rank": {"label": "高流复刻排榜", "freedom": "slot"}
            }
        },
        "vaults": [
            {"id": "viral_sources", "title": "猎场仓", "step_id": "crawl_viral_pool"},
            {"id": "arsenal_db", "title": "arsenal.db", "step_id": "archive_kernel_arsenal"}
        ]
    });
    let mut pauses = HashSet::new();
    pauses.insert("decision_redline_gate".to_owned());

    let (nodes, arcs) = build_metro_topology(&card, Some(&xray), &pauses);
    assert_eq!(nodes.len(), 7);
    assert_eq!(nodes[0].label, "捕猎成名神作");
    assert_eq!(nodes[0].vault_badges, vec!["猎场仓"]);
    assert!(nodes[1].has_pause_gate);
    assert_eq!(nodes[6].vault_badges, vec!["arsenal.db"]);

    let fk_arc = arcs
        .iter()
        .find(|a| a.input_key == "focus_keywords")
        .expect("必须自动识别跨房共享插槽 focus_keywords");
    assert_eq!(fk_arc.step_indices, vec![0, 2], "focus_keywords 必须精确联动 01 与 03");

    // 同步校验真实 CartridgeFlow card.json (`{"input": "..."}`) + author_xray (`steps` / `attached_vaults`) 协议
    let real_card = json!({
        "id": "viral-kernel-forge",
        "steps": [
            {"id": "crawl_viral_pool", "args": {"focus_keywords": {"input": "focus_keywords"}, "track_profile": {"input": "track_profile"}}},
            {"id": "decision_redline_gate", "args": {}},
            {"id": "decision_potential_rank", "args": {"focus_keywords": {"input": "focus_keywords"}}}
        ]
    });
    let real_xray = json!({
        "steps": {
            "crawl_viral_pool": {"label": "捕猎成名神作", "freedom": "slot"},
            "decision_potential_rank": {"label": "高流复刻排榜", "freedom": "slot"}
        },
        "attached_vaults": [
            {"id": "viral-sources-vault", "title": "四大高流量作品猎场仓", "attached_to_step": "crawl_viral_pool"}
        ]
    });
    let (r_nodes, r_arcs) = build_metro_topology(&real_card, Some(&real_xray), &HashSet::new());
    assert_eq!(r_nodes[0].label, "捕猎成名神作");
    assert_eq!(r_nodes[0].vault_badges, vec!["四大高流量作品猎场仓"]);
    assert!(r_arcs.iter().any(|a| a.input_key == "focus_keywords" && a.step_indices == vec![0, 2]));
}

#[test]
fn l1_default_ui_preferences_and_roundtrip_persistence() {
    let prefs = UiPreferences::default();
    assert_eq!(prefs.theme, "dark", "默认必须为深邃曜黑主题");
    assert!(!prefs.runtime_steward_open, "运行台左侧管家必须默认收起");
    assert!(!prefs.runtime_fleet_open, "运行台首页总控 AI 必须默认收起");
    assert!(!prefs.author_agent_open, "设计台左侧 AI 代理必须默认收起");
    assert!(prefs.runtime_rounds_width >= 260.0, "左侧轮次列表默认宽度必须 ≥260px 防截断");

    let tmp = std::env::temp_dir().join("cf_native_ui_prefs_test.json");
    let _ = std::fs::remove_file(&tmp);
    let mut modified = prefs.clone();
    modified.runtime_rounds_width = 304.0;
    modified.theme = "pure".into();
    modified.save_to(&tmp).unwrap();
    let loaded = UiPreferences::load_from(&tmp);
    assert_eq!(loaded, modified);
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn l1_no_macos_traffic_lights_in_native_sources() {
    let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    fn scan(dir: &std::path::Path) {
        for ent in std::fs::read_dir(dir).unwrap() {
            let p = ent.unwrap().path();
            if p.is_dir() {
                scan(&p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                for banned in ["0xFF5F56", "0xFFBD2E", "0x27C93F", "ff5f56", "ffbd2e", "27c93f"] {
                    assert!(
                        !text.contains(banned),
                        "严禁在 Windows/Linux 原生代码 {:?} 中绘制 macOS 红黄绿三点 ({banned})",
                        p
                    );
                }
            }
        }
    }
    scan(&src_dir);
}

#[test]
fn l1_native_ui_actually_wires_all_webview_active_ops() {
    fn collect_rs(dir: &std::path::Path, out: &mut String) {
        for ent in std::fs::read_dir(dir).unwrap() {
            let p = ent.unwrap().path();
            if p.is_dir() {
                collect_rs(&p, out);
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                out.push_str(&std::fs::read_to_string(&p).unwrap());
                out.push('\n');
            }
        }
    }

    let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut rt_ui = String::new();
    collect_rs(&src_dir.join("runtime_app"), &mut rt_ui);
    let mut au_ui = String::new();
    collect_rs(&src_dir.join("author_app"), &mut au_ui);

    let bridge_rs = std::fs::read_to_string(src_dir.join("bridge.rs")).unwrap();

    // 运行台前端实际必须绑定的全部 30 个 WebView 活跃 op（支持直接字面量或经 RuntimeBridge::req_* 类型化包装）
    let runtime_ui_ops = [
        ("catalog", "req_catalog"),
        ("instance_list", "req_instance_list"),
        ("instance_create", "req_instance_create"),
        ("instance_detail", "req_instance_detail"),
        ("instance_toggle", "req_instance_toggle"),
        ("instance_wake", "req_instance_wake"),
        ("instance_resolve_missed", "req_instance_resolve_missed"),
        ("instance_update_inputs", "req_instance_update_inputs"),
        ("instance_update_trigger", "req_instance_update_trigger"),
        ("instance_update_watchdog", "req_instance_update_watchdog"),
        ("instance_run_reflection", "req_instance_run_reflection"),
        ("instance_delete", "req_instance_delete"),
        ("steward_ask", "req_steward_ask"),
        ("steward_confirm_proposal", "req_steward_confirm_proposal"),
        ("steward_ack_briefing", "req_steward_ack_briefing"),
        ("fleet_overview", "req_fleet_overview"),
        ("fleet_ask", "req_fleet_ask"),
        ("steward_engine_get", "req_steward_engine_get"),
        ("steward_engine_save", "req_steward_engine_save"),
        ("steward_engine_test", "req_steward_engine_test"),
        ("runtime_vault_list", "req_runtime_vault_list"),
        ("runtime_vault_read", "req_runtime_vault_read"),
        ("runtime_input_preview", "req_runtime_input_preview"),
        ("runtime_vault_curate", "req_runtime_vault_curate"),
        ("runtime_supply_chain", "req_runtime_supply_chain"),
        ("runtime_env_health", "req_runtime_env_health"),
        ("runtime_env_save_keys", "req_runtime_env_save_keys"),
        ("runtime_resolve_media", "req_runtime_resolve_media"),
        ("runtime_reveal_media", "req_runtime_reveal_media"),
        ("usage_overview", "req_usage_overview"),
        ("budget_update", "req_budget_update"),
        ("card_releases_list", "req_card_releases_list"),
        ("card_hot_reload", "req_card_hot_reload"),
        ("card_rollback_release", "req_card_rollback_release"),
    ];
    for (op, helper) in runtime_ui_ops {
        let direct = rt_ui.contains(&format!("\"{op}\""));
        let via_helper = rt_ui.contains(helper) && bridge_rs.contains(&format!("fn {helper}("));
        assert!(
            direct || via_helper,
            "运行台 GPUI 前端 src/runtime_app/*.rs 未真正调用后端 op `{op}`（未找到字面量或 RuntimeBridge::{helper}）"
        );
    }

    // 设计台前端实际必须绑定的核心 op（含此前 13 个未接线 op + 4 个运行态镜像 op）
    let author_ui_ops = [
        "catalog",
        "inspect",
        "author_xray",
        "author_presets_list",
        "author_preset_upsert",
        "author_preset_delete",
        "author_sync_draft",
        "author_validate_draft",
        "author_deploy_to_runtime",
        "author_export_package",
        "author_card_scaffold",
        "author_card_delete",
        "author_read_code_file",
        "author_vault_open",
        "author_docs_vault_read",
        "author_datastore_query",
        "author_datastore_mutate",
        "author_datastore_fetch_now",
        "author_media_vault_list",
        "author_media_vault_save",
        "author_media_vault_mutate",
        "author_relay_read",
        "author_relay_scan_downloads",
        "author_relay_submit_item",
        "author_resolve_local_media",
        "author_open_local_file",
        "author_step_trial",
        "author_trial_list",
        "author_trial_read",
        "author_trial_annotate",
        "author_trial_promote",
        "author_agent_status",
        "agent_drivers_list",
        "agent_driver_save_custom",
        "agent_driver_delete_custom",
        "agent_session_list",
        "agent_session_read",
        "agent_session_start",
        "agent_session_resume",
        "agent_session_stop",
        "agent_session_delete",
        "agent_session_switch_driver",
        "agent_session_set_permission",
        "agent_session_set_config",
        "agent_session_attach_native",
        "agent_session_fork",
        "agent_session_restore_branch",
        "agent_prompt_send",
        "agent_prompt_cancel",
        "agent_permission_reply",
        "agent_checkpoint_list",
        "agent_checkpoint_save",
        "agent_checkpoint_restore",
        "agent_terminal_launch",
        "agent_commands_list",
        "agent_slash_exec",
        "author_preset_compile",
        "author_slot_upsert",
        "instance_list",
        "instance_create",
        "instance_toggle",
        "instance_wake",
    ];
    for op in author_ui_ops {
        assert!(
            au_ui.contains(&format!("\"{op}\"")),
            "设计台 GPUI 前端 src/author_app/*.rs 未真正调用后端 op `{op}`"
        );
    }
}

#[test]
fn l1_preset_save_preserves_strategy_fields_without_wiping() {
    use cf_native_desktop::author_app::merge_preset_steps_preserving_strategy;

    let existing = json!({
        "id": "ui-reverse",
        "name": "浅色官网逆向",
        "purpose": "拆解顶级浅色官网",
        "stop_after": "forge_kernel_feedstock",
        "inputs": {"focus_keywords": "浅色UI"},
        "steps": {
            "crawl_viral_pool": {
                "enabled": true,
                "mode": "deep_web",
                "disabled_substeps": ["bilibili_hot"],
                "guidance": "只抓大厂浅色官网",
                "rules": ["no_dark_mode"],
                "params": {"limit": 12},
                "gate": {"enabled": false, "note": "自动放行"}
            },
            "decision_redline_gate": {
                "enabled": false,
                "guidance": "本预设旁路红线闸"
            },
            "capture_hook_evidence": {
                "pause_after": true,
                "gate": {"enabled": true, "note": "人工核验9宫格"}
            }
        }
    });

    let mut inputs = serde_json::Map::new();
    inputs.insert("focus_keywords".into(), json!("Bear,Stripe,Linear"));
    let mut pauses = HashSet::new();
    pauses.insert("crawl_viral_pool".to_owned()); // 开启 crawl 停顿口，关闭 capture 停顿口

    let merged = merge_preset_steps_preserving_strategy(&existing, &inputs, &pauses);

    assert_eq!(merged["purpose"], "拆解顶级浅色官网");
    assert_eq!(merged["stop_after"], "forge_kernel_feedstock");
    assert_eq!(merged["inputs"]["focus_keywords"], "Bear,Stripe,Linear");

    // crawl_viral_pool 既开启了 pause_after/gate.enabled，又完好保留所有策略字段
    let s1 = &merged["steps"]["crawl_viral_pool"];
    assert_eq!(s1["mode"], "deep_web");
    assert_eq!(s1["disabled_substeps"], json!(["bilibili_hot"]));
    assert_eq!(s1["guidance"], "只抓大厂浅色官网");
    assert_eq!(s1["rules"], json!(["no_dark_mode"]));
    assert_eq!(s1["params"]["limit"], 12);
    assert_eq!(s1["pause_after"], true);
    assert_eq!(s1["gate"]["enabled"], true);
    assert_eq!(s1["gate"]["note"], "自动放行");

    // decision_redline_gate 的旁路跳过 enabled=false 和 guidance 绝不能被抹除
    let s2 = &merged["steps"]["decision_redline_gate"];
    assert_eq!(s2["enabled"], false);
    assert_eq!(s2["guidance"], "本预设旁路红线闸");

    // capture_hook_evidence 关闭了停顿口，但 gate.note 仍在
    let s3 = &merged["steps"]["capture_hook_evidence"];
    assert!(s3.get("pause_after").is_none());
    assert_eq!(s3["gate"]["enabled"], false);
    assert_eq!(s3["gate"]["note"], "人工核验9宫格");
}

#[test]
fn l1_runtime_round_view_keeps_all_docs_and_scalars_untruncated() {
    use cf_native_desktop::runtime_app::state::parse_round_view;

    let tmp_dir = std::env::temp_dir().join("cf_native_round_view_test");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let md_path = tmp_dir.join("brief.md");
    let srt_path = tmp_dir.join("subs.srt");
    let json_path = tmp_dir.join("meta.json");

    let long_md: String = (1..=350)
        .map(|i| format!("Line {i}: Markdown content must never truncate at 260 lines"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&md_path, &long_md).unwrap();
    std::fs::write(
        &srt_path,
        "1\n00:00:00,000 --> 00:00:02,500\n第一句字幕\n\n2\n00:00:02,600 --> 00:00:05,000\n第二句字幕\n",
    )
    .unwrap();
    std::fs::write(&json_path, r#"{"score": 9.4, "tier": "殿堂母版"}"#).unwrap();

    let round = json!({
        "round_id": "r-test-1",
        "status": "succeeded",
        "outputs_summary": [
            {"label": "施工单 Markdown", "value": md_path.to_string_lossy()},
            {"label": "配音字幕 SRT", "value": srt_path.to_string_lossy()},
            {"label": "结构化元数据 JSON", "value": json_path.to_string_lossy()},
            {"label": "复刻价值评分", "value": "9.4 / 10（殿堂母版）"},
            {"label": "被拆原作品链接", "value": "https://bear.app/"},
            {"label": "选型引擎", "value": "Gemini 4 Neon"},
            {"label": "作品分类", "value": "浅色官网设计系统"}
        ]
    });

    let view = parse_round_view(&round);
    assert_eq!(view.docs.len(), 3, "必须完整保留 .md / .srt / .json 全部 3 份文档产出");
    let md_doc = view.docs.iter().find(|d| d.kind == "markdown").expect("应包含 markdown 文档");
    assert_eq!(md_doc.body.lines().count(), 350, "Markdown 文档不得在 260 行处截断");
    assert!(view.docs.iter().any(|d| d.kind == "srt"), "应包含 srt 字幕文档");
    assert!(view.docs.iter().any(|d| d.kind == "json"), "应包含 json 文档");
    assert!(
        view.submeta.contains("9.4") && view.submeta.contains("bear.app"),
        "评级与原链接标量应展示在摘要栏 submeta 中"
    );
    assert!(
        view.scalars.iter().any(|(k, v)| k == "选型引擎" && v == "Gemini 4 Neon")
            && view.scalars.iter().any(|(k, v)| k == "作品分类" && v == "浅色官网设计系统"),
        "其余非文件路径标量字段不得被吞掉"
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn l1_widgets_srt_steward_unwrap_base64_and_supply_chain() {
    use cf_native_desktop::runtime_app::state::supply_chain_for_card;
    use cf_native_desktop::widgets::{encode_base64, parse_srt_cues, unwrap_steward_message};

    let cues = parse_srt_cues("1\n00:00:01,000 --> 00:00:03,500\n你好世界\n\n2\n00:00:04,000 --> 00:00:06,000\n第二行\n");
    assert_eq!(cues.len(), 2);
    assert_eq!(cues[0].1, "00:00:01.000 --> 00:00:03.500");
    assert_eq!(cues[0].2, "你好世界");

    assert_eq!(encode_base64(b"hello"), "aGVsbG8=");
    assert_eq!(encode_base64(b"CartridgeFlow"), "Q2FydHJpZGdlRmxvdw==");

    let wrapped = r#"{"reply": "巡检正常，余粮充足"}"#;
    assert_eq!(unwrap_steward_message(wrapped), "巡检正常，余粮充足");
    assert_eq!(unwrap_steward_message("普通文本"), "普通文本");

    let sc = json!({
        "by_card": {
            "viral-kernel-forge": {
                "probe": {
                    "fresh_24h_unbroadcast": 18,
                    "unbroadcast_count": 46,
                    "pinned_count": 3,
                    "episodes_possible": 7
                }
            }
        }
    });
    assert_eq!(
        supply_chain_for_card(&sc, "viral-kernel-forge"),
        Some((18, 46, 3, 7))
    );
}

#[test]
fn l1_bbox_contain_rect_and_image_dimension_parsers() {
    use cf_native_desktop::author_app::state::{
        compute_contain_image_rect, parse_image_dimensions_bytes,
    };

    // PNG 1600x900
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&13u32.to_be_bytes());
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&1600u32.to_be_bytes());
    png.extend_from_slice(&900u32.to_be_bytes());
    assert_eq!(parse_image_dimensions_bytes(&png), Some((1600, 900)));

    // GIF 320x240
    let mut gif = b"GIF89a".to_vec();
    gif.extend_from_slice(&320u16.to_le_bytes());
    gif.extend_from_slice(&240u16.to_le_bytes());
    assert_eq!(parse_image_dimensions_bytes(&gif), Some((320, 240)));

    // JPEG SOF0 1080x1920
    let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
    jpg.extend_from_slice(&1920u16.to_be_bytes());
    jpg.extend_from_slice(&1080u16.to_be_bytes());
    assert_eq!(parse_image_dimensions_bytes(&jpg), Some((1080, 1920)));

    // 16:9 横图放进 400x400 正方盒 -> 宽撑满 400，高 225，上下各留白 87.5
    let (ox, oy, rw, rh) = compute_contain_image_rect(400.0, 400.0, Some((1600, 900)));
    assert!((ox - 0.0).abs() < 0.01);
    assert!((oy - 87.5).abs() < 0.1);
    assert!((rw - 400.0).abs() < 0.01);
    assert!((rh - 225.0).abs() < 0.1);

    // 9:16 竖图放进 800x400 宽盒 -> 高撑满 400，宽 225，左右各留白 287.5
    let (ox2, oy2, rw2, rh2) = compute_contain_image_rect(800.0, 400.0, Some((900, 1600)));
    assert!((ox2 - 287.5).abs() < 0.1);
    assert!((oy2 - 0.0).abs() < 0.01);
    assert!((rw2 - 225.0).abs() < 0.1);
    assert!((rh2 - 400.0).abs() < 0.01);

    // 未知尺寸安全退回全盒
    assert_eq!(
        compute_contain_image_rect(500.0, 300.0, None),
        (0.0, 0.0, 500.0, 300.0)
    );
}

#[test]
fn l1_round_view_cache_key_stable_and_sensitive() {
    use cf_native_desktop::runtime_app::state::round_view_cache_key;

    let r1 = json!({
        "round_id": "r-10",
        "status": "succeeded",
        "timestamp_epoch": 1000,
        "duration_ms": 5000,
        "outputs_summary": [{"label": "标题", "value": "A"}]
    });
    let r1_dup = r1.clone();
    let r1_changed = json!({
        "round_id": "r-10",
        "status": "succeeded",
        "timestamp_epoch": 1000,
        "duration_ms": 5000,
        "outputs_summary": [{"label": "标题", "value": "B"}]
    });

    assert_eq!(round_view_cache_key(&r1), round_view_cache_key(&r1_dup));
    assert_ne!(round_view_cache_key(&r1).1, round_view_cache_key(&r1_changed).1);
}

#[test]
fn l1_code_enterprise_compliance_audit_and_numbered_window() {
    use cf_native_desktop::author_app::state::{
        analyze_step_code_compliance, extract_numbered_code_window,
    };

    // 1. 纯净锁死步骤：使用 os.getenv 读取密钥，不误报硬编码风险
    let clean_py = r#"
import os

def run_step(ctx):
    key = os.getenv("GEMINI_API_KEY", "")
    return {"ok": True, "has_key": bool(key)}
"#;
    let a1 = analyze_step_code_compliance("rooms/room01.py", clean_py, "locked");
    assert!(!a1.has_secret_risk, "os.getenv 不得误报硬编码密钥风险");
    assert!(a1.boundary_ok, "纯净代码不应报跨机边界告警");
    assert!(a1.compliance_label.contains("锁死规范"));
    assert!(a1.side_effects.iter().any(|s| s.contains("纯内存")));

    // 2. 违规样本：硬编码密钥 + 本机路径 + 网络/落盘/子进程/大模型副作用全检出
    let fake_key = concat!("sk-", "ant-", "test-placeholder-000001");
    let risky_py = format!(
        r#"
import requests, subprocess, sqlite3

API_KEY = "{fake_key}"
LOCAL = r"C:\Users\Holo\Desktop\secret.txt"

def run_step():
    r = requests.get("https://example.com")
    subprocess.run(["echo", "hi"])
    open(LOCAL, "w").write(r.text)
    return "gemini-2.5-pro"
"#
    );
    let a2 = analyze_step_code_compliance("rooms/room02.py", &risky_py, "slot");
    assert!(a2.has_secret_risk, "必须检出硬编码 sk-ant- 密钥");
    assert!(!a2.secret_hits.is_empty());
    assert!(!a2.boundary_ok, "必须检出硬编码 C:\\Users\\ 本机绝对路径");
    assert!(!a2.boundary_notes.is_empty());
    assert!(a2.side_effects.iter().any(|s| s.contains("外部网络")));
    assert!(a2.side_effects.iter().any(|s| s.contains("文件/库写入")));
    assert!(a2.side_effects.iter().any(|s| s.contains("子进程")));
    assert!(a2.side_effects.iter().any(|s| s.contains("大模型")));

    // 3. 按真实行号截取本步入口窗口
    let sample = "line1\nline2\nline3\nline4\nline5\n";
    let win = extract_numbered_code_window(sample, Some(2), Some(4));
    assert_eq!(win, "  2 | line2\n  3 | line3\n  4 | line4\n");
}

#[test]
fn l1_preset_human_readable_diff_and_card_enterprise_audit_report() {
    use cf_native_desktop::author_app::state::{
        StepAuditRow, analyze_step_code_compliance, build_card_enterprise_audit,
        compute_preset_human_diff, format_card_audit_markdown,
    };

    let xray = json!({
        "input_meta": {
            "track_profile": {
                "label": "高流量作品拆解猎场（可选）",
                "choice_labels": {
                    "ai_flow": "猎场1 · AI短片",
                    "ui_light": "猎场6 · 大厂浅色官网"
                }
            },
            "focus_keywords": {"label": "题材母题偏好词"}
        },
        "steps": {
            "crawl_viral_pool": {"label": "捕猎成名神作"},
            "decision_redline_gate": {"label": "去水帖红线闸"},
            "forge_kernel_feedstock": {"label": "逆向拆透做法"}
        }
    });
    let base = json!({
        "id": "p1",
        "name": "AI短片预设",
        "inputs": {"track_profile": "ai_flow", "focus_keywords": "AI短片"},
        "steps": {
            "decision_redline_gate": {"enabled": true, "pause_after": false}
        }
    });
    let target = json!({
        "id": "p2",
        "name": "浅色官网逆向",
        "stop_after": "forge_kernel_feedstock",
        "inputs": {"track_profile": "ui_light", "focus_keywords": "Bear,Stripe"},
        "steps": {
            "decision_redline_gate": {"enabled": false, "pause_after": true}
        }
    });

    let diff = compute_preset_human_diff(&base, &target, Some(&xray));
    assert_eq!(diff.input_changes.len(), 2);
    assert!(diff.input_changes.iter().any(|s| s.contains("猎场1") && s.contains("猎场6")));
    assert_eq!(diff.bypass_changes.len(), 1);
    assert!(diff.bypass_changes[0].contains("去水帖红线闸") && diff.bypass_changes[0].contains("旁路跳过"));
    assert_eq!(diff.pause_changes.len(), 1);
    assert!(diff.pause_changes[0].contains("停顿口"));
    assert!(diff.strategy_changes.iter().any(|s| s.contains("逆向拆透做法")));
    assert!(diff.one_liner.contains("改了 2 项插槽") && diff.one_liner.contains("旁路"));

    let same = compute_preset_human_diff(&base, &base, Some(&xray));
    assert!(same.one_liner.contains("完全一致"));

    // 整链企业体检单聚合与 Markdown 导出
    let r1 = StepAuditRow {
        step_idx: 0,
        step_id: "crawl".into(),
        label: "采集".into(),
        freedom: "locked".into(),
        code_path: "rooms/room01.py".into(),
        audit: Some(analyze_step_code_compliance("rooms/room01.py", "import requests\nrequests.get('https://a.com')\n", "locked")),
        read_error: None,
        has_output_contract: true,
        slot_count: 2,
    };
    let r2 = StepAuditRow {
        step_idx: 1,
        step_id: "forge".into(),
        label: "拆解".into(),
        freedom: "slot".into(),
        code_path: "rooms/room02.py".into(),
        audit: Some(analyze_step_code_compliance("rooms/room02.py", "K = 'sk-ant-demo'\n", "slot")),
        read_error: None,
        has_output_contract: false,
        slot_count: 1,
    };
    let rep = build_card_enterprise_audit("demo-card", "测试卡带", vec![r1, r2]);
    assert_eq!(rep.locked_count, 1);
    assert_eq!(rep.secret_risk_steps, 1);
    assert_eq!(rep.grade_level, "err");
    let md = format_card_audit_markdown(&rep);
    assert!(md.contains("卡带整链企业规范体检单") && md.contains("密钥红线") && md.contains("rooms/room02.py"));
}

#[test]
fn l1_runtime_thumbnail_downsampling_and_disk_cache_hit() {
    use cf_native_desktop::runtime_app::thumbs::{ensure_thumbnail_file, try_existing_thumb_fast};
    use image::{ImageBuffer, Rgba};

    let tmp_dir = std::env::temp_dir().join("cf_native_thumb_l1_test");
    let cache_dir = tmp_dir.join("cache");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    // 生成一张 1600x900 的大 PNG（模拟 2K 截图）
    let src_png = tmp_dir.join("big_shot.png");
    let img_buf: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_fn(1600, 900, |x, y| {
        Rgba([(x % 256) as u8, (y % 256) as u8, 220, 255])
    });
    img_buf.save(&src_png).unwrap();

    // 首次生成 max_edge=320 缩略图 -> 精确等比缩至 320x180 的 JPEG
    let thumb = ensure_thumbnail_file(&src_png, &cache_dir, 320).expect("必须生成缩略图");
    assert_ne!(thumb, src_png);
    let (tw, th) = image::image_dimensions(&thumb).unwrap();
    assert_eq!((tw, th), (320, 180));

    // 二次查询必须零解码命中磁盘缓存
    let fast = try_existing_thumb_fast(&src_png, &cache_dir, 320).expect("应命中磁盘缓存");
    assert_eq!(fast, thumb);

    // 若目标边长 >= 原图尺寸，直接复用原图不重复转码
    let orig_reuse = ensure_thumbnail_file(&src_png, &cache_dir, 2000).unwrap();
    assert_eq!(orig_reuse, src_png);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn l1_lucide_svg_icons_and_windows_ico_resources_are_valid() {
    use gpui_kit::AssetSource as _;
    use gpui_kit::assets::AllAssets;

    // 1. 校验双端专属 Windows .ico 资源存在且包含多分辨率帧（>= 5 档尺寸）
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for ico_rel in ["assets/icons/cf-author.ico", "assets/icons/cf-runtime.ico"] {
        let p = manifest_dir.join(ico_rel);
        let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("缺少应用图标 {ico_rel}: {e}"));
        assert!(bytes.len() > 22 && &bytes[0..4] == &[0, 0, 1, 0], "{ico_rel} 不是合法 ICO 文件头");
        let count = u16::from_le_bytes([bytes[4], bytes[5]]);
        assert!(count >= 5, "{ico_rel} 至少需含 5 档多分辨率尺寸，实际仅 {count}");
    }

    // 2. 校验项目中所有引用的 Lucide 矢量图标名均真实存在于 AllAssets 打包资源内（杜绝空白漏图）
    let expected_icons = [
        "panel-left-close",
        "panel-left-open",
        "workflow",
        "chevron-right",
        "chevron-down",
        "chevron-up",
        "sliders-horizontal",
        "check",
        "crosshair",
        "shield-check",
        "shield-alert",
        "activity",
        "settings",
        "flag",
        "skip-forward",
        "hand",
        "message-square",
        "circle-check",
        "triangle-alert",
        "code",
        "play",
        "database",
        "images",
        "folder-open",
        "arrow-up-right",
        "zap",
        "minus",
        "plus",
        "maximize-2",
        "layout-grid",
        "rotate-ccw",
        "lock",
        "plug",
        "terminal",
        "target",
        "layers",
        "box",
        "sparkles",
        "file-diff",
        "refresh-cw",
        "bot",
        "upload",
        "sun",
        "moon",
        "layout-dashboard",
        "settings-2",
        "chevron-left",
        "arrow-up",
        "arrow-right",
        "copy",
        "book-open",
        "search",
        "maximize",
        "loader-circle",
        "circle-x",
    ];
    for name in expected_icons {
        let path = format!("icons/{name}.svg");
        let loaded = AllAssets.load(&path).unwrap_or_else(|e| panic!("Lucide 图标 `{path}` 加载异常: {e}"));
        assert!(
            loaded.as_deref().is_some_and(|b| !b.is_empty()),
            "Lucide 矢量图标 `{path}` 在 AllAssets 中不存在或为空"
        );
    }
}

#[test]
fn l1_zero_cli_bootstrap_cfcard_roundtrip_zipslip_and_sanitized_diag() {
    use cf_native_desktop::bootstrap::{
        DeskKind, bootstrap_workspace_at, sanitize_diagnostic_text,
    };
    use cf_native_desktop::bridge::RuntimeBridge;
    use cf_native_desktop::pkg_archive::{
        extract_archive_safe, import_package_into_runtime, inspect_package_for_import,
        pack_dir_to_cfcard,
    };

    let tmp_root = std::env::temp_dir().join(format!("cf_commercial_mvp_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_root);

    // 1. 零参数自举：自动生成 runtime-desk 与 author-desk 及开箱示范卡带，且真实 RuntimeBridge 可直接打开并读出 catalog
    let (rt_cfg, fresh_rt) = bootstrap_workspace_at(&tmp_root, DeskKind::Runtime).unwrap();
    let (au_cfg, fresh_au) = bootstrap_workspace_at(&tmp_root, DeskKind::Author).unwrap();
    assert!(fresh_rt && fresh_au);
    assert!(rt_cfg.is_file() && au_cfg.is_file());
    // 幂等二次调用不重复覆写
    let (_, fresh_rt2) = bootstrap_workspace_at(&tmp_root, DeskKind::Runtime).unwrap();
    assert!(!fresh_rt2);

    let bridge = RuntimeBridge::open(&rt_cfg).expect("自举生成的 runtime.json 必须能被 RuntimeBridge 直接打开");
    let cat = bridge.call_blocking(RuntimeBridge::req_catalog()).unwrap();
    assert!(
        cat["cards"]
            .as_array()
            .is_some_and(|a| a.iter().any(|c| c["id"].as_str() == Some("starter-quick-brief"))),
        "自举目录应包含开箱示范卡带 starter-quick-brief"
    );

    // 2. 单文件 .cfcard 打包 -> 预检 -> 导入运行台 -> 热重载全闭环
    let starter_dir = tmp_root.join("workspace/author-desk/cards/starter-quick-brief");
    let cfcard_file = tmp_root.join("starter-quick-brief.cfcard");
    let packed_n = pack_dir_to_cfcard(&starter_dir, &cfcard_file).expect("应成功打包 .cfcard");
    assert!(packed_n >= 4);

    let prev = inspect_package_for_import(&cfcard_file, &rt_cfg).expect("预检 .cfcard 必须通过");
    assert_eq!(prev.card_id, "starter-quick-brief");
    assert!(prev.digest.starts_with("sha256:"));
    assert!(prev.will_overwrite);

    let outcome = import_package_into_runtime(&cfcard_file, &rt_cfg).expect("导入 .cfcard 必须成功");
    assert_eq!(outcome.card_id, "starter-quick-brief");
    assert!(outcome.installed_dir.join("card.json").is_file());

    // 真实热重载 RuntimeBridge
    let rt_handle = bridge.runtime_handle();
    rt_handle.block_on(bridge.reload_from_disk()).expect("导入后 RuntimeBridge 热重载必须成功");
    let _ = bridge.shutdown_blocking();

    // 3. Zip-Slip 路径穿越攻击拦截
    let mut bad_zip = std::fs::read(&cfcard_file).unwrap();
    if let Some(pos) = bad_zip.windows(8).position(|w| w == b"card.jso") {
        // 替换为非法穿越路径（仅构造用于触发 Central Directory 校验拦截）
        let evil_src = tmp_root.join("evil_zip.cfcard");
        // 直接手写最小恶意 ZIP（含 ../pwn.txt）
        let name = b"../pwn.txt";
        let body = b"bad";
        let crc = crc32fast::hash(body);
        let mut z = Vec::new();
        z.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        z.extend_from_slice(&20u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&crc.to_le_bytes());
        z.extend_from_slice(&(body.len() as u32).to_le_bytes());
        z.extend_from_slice(&(body.len() as u32).to_le_bytes());
        z.extend_from_slice(&(name.len() as u16).to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(name);
        z.extend_from_slice(body);
        let cd_off = z.len() as u32;
        z.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        z.extend_from_slice(&20u16.to_le_bytes());
        z.extend_from_slice(&20u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&crc.to_le_bytes());
        z.extend_from_slice(&(body.len() as u32).to_le_bytes());
        z.extend_from_slice(&(body.len() as u32).to_le_bytes());
        z.extend_from_slice(&(name.len() as u16).to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u32.to_le_bytes());
        z.extend_from_slice(&0u32.to_le_bytes());
        z.extend_from_slice(name);
        let cd_sz = (z.len() as u32) - cd_off;
        z.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&1u16.to_le_bytes());
        z.extend_from_slice(&1u16.to_le_bytes());
        z.extend_from_slice(&cd_sz.to_le_bytes());
        z.extend_from_slice(&cd_off.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        std::fs::write(&evil_src, &z).unwrap();
        let err = extract_archive_safe(&evil_src, &tmp_root.join("evil_out")).unwrap_err();
        assert!(err.contains("非法越界路径"), "必须拦截 Zip-Slip: {err}");
        let _ = pos;
        let _ = &mut bad_zip;
    }

    // 4. 诊断日志脱敏测试：绝不泄露任何明文密钥
    let raw_log = "GEMINI_API_KEY=AIzaSyDemoSecret12345\nheader: Bearer sk-test-placeholder-redaction-check\nnormal line ok";
    let clean = sanitize_diagnostic_text(raw_log);
    assert!(!clean.contains("AIzaSyDemoSecret12345"));
    assert!(!clean.contains("sk-test-placeholder-redaction-check"));
    assert!(clean.contains("GEMINI_API_KEY=***REDACTED***"));
    assert!(clean.contains("normal line ok"));

    let _ = std::fs::remove_dir_all(&tmp_root);
}
