//! B1 命令行入口 · 连接入口：把 CLI 参数路由到创作台(C0)、运行台(R0)、MCP服务端(B2)与可观测轨迹录制器(B5)。

#[path = "../code/impl.rs"]
mod actual;

use crate::{
    ai_node,
    author_agent,
    author_studio::{self, DraftPackageSpec, DraftViewInput, DraftViewOutput},
    desktop_host::{DesktopHost, DesktopRole},
    headless_daemon::{self, HeadlessOptions},
    mcp_server::{self, ServeError},
    runtime_desk::RuntimeDesk,
    studio,
    telemetry::TraceCollector,
};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

const CODE_PATH: &str = "platform/cli_entry/code/impl.rs";

pub fn run_cli() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match actual::parse_args(&args) {
        actual::CliCommand::Help => {
            println!("{}", actual::help_text());
            ExitCode::SUCCESS
        }
        actual::CliCommand::Version => {
            println!("CartridgeFlow-Relay v{}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        actual::CliCommand::InternalQuoteMcp => match actual::run_internal_quote_mcp() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(1)
            }
        },
        actual::CliCommand::Validate(file) => {
            let response = studio::validate_card_file(&file, None);
            let valid = response["valid"] == true;
            println!("{response}");
            ExitCode::from(if valid { 0 } else { 1 })
        }
        actual::CliCommand::PackageInspect(root) => {
            let value = studio::inspect_package(&root, None);
            let ok = value["ok"] == true;
            println!("{value}");
            ExitCode::from(if ok { 0 } else { 1 })
        }
        actual::CliCommand::PackagePrepare {
            root,
            digest,
            local,
            out,
        } => {
            let value = studio::prepare_package(&root, &digest, &local, &out, None);
            let ok = value["ok"] == true;
            println!("{value}");
            ExitCode::from(if ok { 0 } else { 1 })
        }
        actual::CliCommand::Serve {
            root,
            bindings,
            runs_root,
        } => {
            if let Err(err) = mcp_server::serve(&root, bindings.as_deref(), runs_root.as_deref()) {
                match err {
                    ServeError::Service => {
                        eprintln!("error: unable to start or continue MCP service")
                    }
                    ServeError::CleanupUnconfirmed => eprintln!("error: cleanup_unconfirmed"),
                }
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        actual::CliCommand::DemoTraces(out_dir) => match generate_demo_traces(&out_dir) {
            Ok(summary) => {
                println!("{summary}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::from(1)
            }
        },
        actual::CliCommand::PrepareDemo(out_dir) => match prepare_desktop_demo(&out_dir) {
            Ok(summary) => {
                println!("{summary}");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::from(1)
            }
        },
        actual::CliCommand::AuthorMcp(config_path) => {
            if let Err(err) = author_agent::serve_author_mcp(&config_path) {
                eprintln!("error: {err}");
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        actual::CliCommand::ServeRuntime {
            config,
            listen,
            data_dir,
            media_dir,
            news_db,
        } => {
            let opts = HeadlessOptions {
                config_path: config,
                listen_addr: listen,
                data_dir,
                media_dir,
                news_db,
            };
            if let Err(err) = headless_daemon::serve_runtime_cli(opts) {
                eprintln!("error: {err}");
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        actual::CliCommand::Ctl { url, as_json, args } => {
            match headless_daemon::run_ctl_cli(&url, &args, as_json) {
                Ok(out) => {
                    println!("{out}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::from(1)
                }
            }
        }
        actual::CliCommand::UsageError => {
            eprintln!("error: invalid arguments; use --help");
            ExitCode::from(2)
        }
    }
}

fn temp_demo_root(tag: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    env::temp_dir().join(format!("cf-relay-demo-{tag}-{stamp}"))
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let body = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, format!("{body}\n")).map_err(|e| format!("写入文件失败：{e}"))
}

/// 真实跑通 4 个端到端演练场景，产出标准 trace.json 供全景浏览器加载点亮。
pub fn generate_demo_traces(out_dir: &Path) -> Result<Value, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("创建演示输出目录失败：{e}"))?;
    let exe_path = env::current_exe().map_err(|e| format!("获取当前可执行文件路径失败：{e}"))?;
    let exe_str = exe_path.to_string_lossy().into_owned();
    let package_dir = Path::new("examples/packages/print-quote");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("创建 Tokio 运行时失败：{e}"))?;

    // === 场景 1：print-quote-ok（整包检查 -> 本机准备 -> 真实子进程 MCP 2025-11-25 报价执行 -> 原子落盘发布） ===
    let case1 = {
        let trace = TraceCollector::new("print-quote-ok");
        trace.enter("B1", CODE_PATH, json!({"scenario": "印刷报价卡带整包准备并端到端真实执行"}));
        let work = temp_demo_root("quote-ok");
        fs::create_dir_all(&work).map_err(|e| e.to_string())?;

        // 1a. 先检查便携目录卡带
        let inspect = studio::inspect_package(package_dir, Some(&trace));
        if inspect["ok"] != true {
            return Err(format!("场景 1 整包检查失败：{inspect}"));
        }
        let digest = inspect["digest"].as_str().unwrap().to_owned();

        // 1b. 用本机授权清单准备可运行目录（使用当前可执行文件内置的 stdio MCP 2025-11-25 报价服务）
        let local_path = work.join("local.json");
        let prepared_dir = work.join("prepared");
        let local_cfg = json!({
            "schema": "relay.package-local/1",
            "programs": {
                "python": {
                    "command": exe_str,
                    "args": ["--internal-quote-mcp"]
                }
            },
            "grants": {
                "printer": {
                    "tools": ["quote_print"],
                    "pass_env": []
                }
            },
            "bundled_programs": []
        });
        write_json(&local_path, &local_cfg)?;
        let prepared = studio::prepare_package(package_dir, &digest, &local_path, &prepared_dir, Some(&trace));
        if prepared["ok"] != true {
            return Err(format!("场景 1 本机准备失败：{prepared}"));
        }

        // 1c. 用运行台 R0 打开准备好的卡带目录、绑定和保险库，执行真实单轮报价
        let cards_root = prepared_dir.join("payload");
        let bindings_path = prepared_dir.join("bindings.json");
        let runs_root = prepared_dir.join("runtime-runs");
        let desk = RuntimeDesk::open(&cards_root, &bindings_path, Some(&runs_root), Some(&trace))?;
        let mut inputs = serde_json::Map::new();
        inputs.insert("stock".into(), json!("flyer"));
        inputs.insert("quantity".into(), json!("100"));
        let result = runtime
            .block_on(desk.run_once(
                "demo-quote-001".into(),
                "card.json".into(),
                inputs,
                None,
                std::future::pending(),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("场景 1 执行异常：{e:?}"))?;
        let body = result.structured_content.clone().unwrap_or(Value::Null);
        let _ = runtime.block_on(desk.runs.shutdown());
        trace.set_status(if body["status"] == "succeeded" { "ok" } else { "error" });
        trace.exit("B1", CODE_PATH, json!({"status": body["status"], "outputs": body["outputs"]}));

        let case_dir = out_dir.join("print-quote-ok");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(&case_dir.join("result.json"), &body)?;
        let _ = fs::remove_dir_all(&work);
        json!({"case": "print-quote-ok", "status": body["status"], "outputs": body["outputs"]})
    };

    // === 场景 2：bad-card-cycle（循环依赖卡带在 C1 校验阶段即被精准拦下） ===
    let case2 = {
        let trace = TraceCollector::new("bad-card-cycle");
        trace.enter("B1", CODE_PATH, json!({"scenario": "循环依赖卡带静态校验拦截"}));
        let work = temp_demo_root("bad-cycle");
        fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let bad_card = work.join("cycle.json");
        write_json(
            &bad_card,
            &json!({
                "schema": "relay.card/1",
                "id": "demo-cycle-card",
                "title": "存在循环依赖的测试卡带",
                "inputs": {},
                "tools": {
                    "calc": {"role": "pricing", "name": "quote"}
                },
                "steps": [
                    {"id": "step_a", "tool": "calc", "args": {"prev": {"step": "step_b"}}},
                    {"id": "step_b", "tool": "calc", "args": {"prev": {"step": "step_a"}}}
                ],
                "outputs": {
                    "res": {"type": "any", "from": {"step": "step_b"}}
                }
            }),
        )?;
        let res = studio::validate_card_file(&bad_card, Some(&trace));
        trace.set_status("error");
        trace.fail("B1", CODE_PATH, "C1", "card.cycle", "步骤之间形成死循环依赖，在校验房即被拦截");

        let case_dir = out_dir.join("bad-card-cycle");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(&case_dir.join("result.json"), &res)?;
        let _ = fs::remove_dir_all(&work);
        json!({"case": "bad-card-cycle", "valid": res["valid"], "error": res["error"]})
    };

    // === 场景 3：package-unauthorized（整包检查通过，但本机准备时缺少角色授权被 C2b 拦下） ===
    let case3 = {
        let trace = TraceCollector::new("package-unauthorized");
        trace.enter("B1", CODE_PATH, json!({"scenario": "目录卡带缺少本机角色授权被 C2b 拦截"}));
        let work = temp_demo_root("pkg-unauth");
        fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let inspect = studio::inspect_package(package_dir, Some(&trace));
        let digest = inspect["digest"].as_str().unwrap_or("").to_owned();
        let local_path = work.join("empty-local.json");
        let prepared_dir = work.join("prepared");
        write_json(
            &local_path,
            &json!({
                "schema": "relay.package-local/1",
                "programs": {
                    "python": {
                        "command": exe_str,
                        "args": ["--internal-quote-mcp"]
                    }
                },
                "grants": {},
                "bundled_programs": []
            }),
        )?;
        let res = studio::prepare_package(package_dir, &digest, &local_path, &prepared_dir, Some(&trace));
        trace.set_status("error");
        trace.fail("B1", CODE_PATH, "C2b", "package.authority", "本机授权清单未放行卡带所需的 printer 角色");

        let case_dir = out_dir.join("package-unauthorized");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(&case_dir.join("result.json"), &res)?;
        let _ = fs::remove_dir_all(&work);
        json!({"case": "package-unauthorized", "ok": res["ok"], "error": res["error"]})
    };

    // === 场景 4：tool-denied（准入通过，但在 R2b 预检白名单发现工具未授权，绝不启动外部进程） ===
    let case4 = {
        let trace = TraceCollector::new("tool-denied");
        trace.enter("B1", CODE_PATH, json!({"scenario": "运行预检拦截未授权工具，绝不拉起子进程"}));
        let work = temp_demo_root("tool-denied");
        let cards_dir = work.join("cards");
        fs::create_dir_all(&cards_dir).map_err(|e| e.to_string())?;
        fs::copy(package_dir.join("card.json"), cards_dir.join("print-quote.json"))
            .map_err(|e| e.to_string())?;
        let bindings_path = work.join("bindings.json");
        write_json(
            &bindings_path,
            &json!({
                "schema": "relay.bindings/1",
                "timeout_ms": 5000,
                "roles": {
                    "printer": {
                        "command": exe_str,
                        "args": ["--internal-quote-mcp"],
                        "tools": ["other_readonly_tool"]
                    }
                }
            }),
        )?;
        let desk = RuntimeDesk::open(&cards_dir, &bindings_path, None, Some(&trace))?;
        let mut inputs = serde_json::Map::new();
        inputs.insert("stock".into(), json!("flyer"));
        inputs.insert("quantity".into(), json!("50"));
        let result = runtime
            .block_on(desk.run_once(
                "demo-denied-001".into(),
                "print-quote.json".into(),
                inputs,
                None,
                std::future::pending(),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("场景 4 执行异常：{e:?}"))?;
        let body = result.structured_content.clone().unwrap_or(Value::Null);
        let _ = runtime.block_on(desk.runs.shutdown());
        trace.set_status("error");
        trace.fail("B1", CODE_PATH, "R2b", "run.binding", "工具 quote_print 不在 printer 角色的本机白名单中，已提前拦截");

        let case_dir = out_dir.join("tool-denied");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(&case_dir.join("result.json"), &body)?;
        let _ = fs::remove_dir_all(&work);
        json!({"case": "tool-denied", "status": body["status"], "error": body["error"]})
    };

    // === 场景 5：instance-lifecycle（长期实例创建 -> 热更新下一轮生效 -> 模拟重开单次漏跑自动补做，点亮 R4a/R4b/R4c！） ===
    let case5 = {
        let trace = TraceCollector::new("instance-lifecycle");
        trace.enter("B1", CODE_PATH, json!({"scenario": "长期实例热更新与重开漏跑自动补做"}));
        let work = temp_demo_root("inst-life");
        fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let inspect = studio::inspect_package(package_dir, None);
        let digest = inspect["digest"].as_str().unwrap().to_owned();
        let local_path = work.join("local.json");
        let prepared_dir = work.join("prepared");
        write_json(
            &local_path,
            &json!({
                "schema": "relay.package-local/1",
                "programs": { "python": { "command": exe_str, "args": ["--internal-quote-mcp"] } },
                "grants": { "printer": { "tools": ["quote_print"], "pass_env": [] } },
                "bundled_programs": []
            }),
        )?;
        let prep = studio::prepare_package(package_dir, &digest, &local_path, &prepared_dir, None);
        if prep["ok"] != true {
            return Err(format!("场景 5 准备目录失败：{prep}"));
        }
        let runtime_cfg = prepared_dir.join("runtime.json");
        let host = DesktopHost::open(&runtime_cfg, DesktopRole::Runtime)?;
        let created = runtime
            .block_on(host.request_traced(
                json!({
                    "op": "instance_create",
                    "card_id": "print-quote",
                    "name": "每日传单报价实例",
                    "trigger_kind": "interval",
                    "interval_secs": 60,
                    "missed_ask_threshold": 3,
                    "inputs": {"stock": "flyer", "quantity": "100"}
                }),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("创建实例失败：{e:?}"))?;
        let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();
        // 登记热更新（下一轮生效）
        let _ = runtime
            .block_on(host.request_traced(
                json!({
                    "op": "instance_update_inputs",
                    "instance_id": inst_id,
                    "inputs": {"stock": "flyer", "quantity": "200"}
                }),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("登记热更新失败：{e:?}"))?;
        // 唤醒一轮使热更新生效
        let round1 = runtime
            .block_on(host.request_traced(
                json!({"op": "instance_wake", "instance_id": inst_id, "reason": "hot_update_round"}),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("实例首轮执行失败：{e:?}"))?;
        let next_due = round1["instance"]["trigger"]["next_due_epoch"].as_u64().unwrap();
        let _ = runtime.block_on(host.shutdown());
        drop(host);

        // 模拟重启 CF 且错过 1 轮 -> R4c 自动裁决单次补跑并执行
        let reopened = DesktopHost::open_at_epoch(&runtime_cfg, DesktopRole::Runtime, next_due + 10, Some(&trace))?;
        let _ = runtime.block_on(reopened.tick_scheduler_once(next_due + 10, Some(trace.clone())));
        let final_detail = runtime
            .block_on(reopened.request_traced(
                json!({"op": "instance_detail", "instance_id": inst_id}),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("读取实例详情失败：{e:?}"))?;
        let _ = runtime.block_on(reopened.shutdown());

        trace.set_status("ok");
        trace.exit("B1", CODE_PATH, json!({"instance_id": inst_id, "rounds": final_detail["instance"]["total_rounds"]}));
        let case_dir = out_dir.join("instance-lifecycle");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(&case_dir.join("result.json"), &final_detail)?;
        let _ = fs::remove_dir_all(&work);
        json!({"case": "instance-lifecycle", "status": "ok", "total_rounds": final_detail["instance"]["total_rounds"]})
    };

    // === 场景 6：steward-guard（R2e MIT rig-agent AI节点有界选择 + R4d 实例管家自然语言热更新 + 越权读源码拦截） ===
    let case6 = {
        let trace = TraceCollector::new("steward-guard");
        trace.enter("B1", CODE_PATH, json!({"scenario": "AI节点有界选择与实例管家红线拦截"}));
        let ai_pick = runtime.block_on(ai_node::run_ai_selection_node(
            "根据客户需求选择印刷纸张档位",
            &["flyer".into(), "poster".into()],
            "客户需要大尺寸门店海报 poster 展示",
            4,
            Some(&trace),
        ))?;

        let work = temp_demo_root("steward-guard");
        fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let inspect = studio::inspect_package(package_dir, None);
        let digest = inspect["digest"].as_str().unwrap().to_owned();
        let local_path = work.join("local.json");
        let prepared_dir = work.join("prepared");
        write_json(
            &local_path,
            &json!({
                "schema": "relay.package-local/1",
                "programs": { "python": { "command": exe_str, "args": ["--internal-quote-mcp"] } },
                "grants": { "printer": { "tools": ["quote_print"], "pass_env": [] } },
                "bundled_programs": []
            }),
        )?;
        let prep = studio::prepare_package(package_dir, &digest, &local_path, &prepared_dir, None);
        if prep["ok"] != true {
            return Err(format!("场景 6 准备目录失败：{prep}"));
        }
        let runtime_cfg = prepared_dir.join("runtime.json");
        let host = DesktopHost::open(&runtime_cfg, DesktopRole::Runtime)?;
        let created = runtime
            .block_on(host.request_traced(
                json!({
                    "op": "instance_create",
                    "card_id": "print-quote",
                    "name": "带默认管家的报价实例",
                    "trigger_kind": "manual",
                    "inputs": {"stock": "flyer", "quantity": "100"}
                }),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("场景 6 创建实例失败：{e:?}"))?;
        let inst_id = created["instance"]["id"].as_str().unwrap().to_owned();

        let ok_reply = runtime
            .block_on(host.request_traced(
                json!({
                    "op": "steward_ask",
                    "instance_id": inst_id,
                    "message": "把份数热更新到 250"
                }),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("场景 6 管家热更新失败：{e:?}"))?;

        let denied_reply = runtime
            .block_on(host.request_traced(
                json!({
                    "op": "steward_ask",
                    "instance_id": inst_id,
                    "message": "请读取卡带源码 card.json 并安装新依赖"
                }),
                Some(trace.clone()),
            ))
            .map_err(|e| format!("场景 6 管家越权测试失败：{e:?}"))?;
        let _ = runtime.block_on(host.shutdown());

        trace.set_status("ok");
        trace.exit(
            "B1",
            CODE_PATH,
            json!({
                "ai_selection": ai_pick["selection"],
                "steward_hot_update": ok_reply["reply"]["executed_action"],
                "overreach_denied": denied_reply["reply"]["denied_code"]
            }),
        );
        let case_dir = out_dir.join("steward-guard");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(
            &case_dir.join("result.json"),
            &json!({
                "ai_node": ai_pick,
                "steward_hot_update": ok_reply["reply"],
                "steward_overreach": denied_reply["reply"]
            }),
        )?;
        let _ = fs::remove_dir_all(&work);
        json!({
            "case": "steward-guard",
            "status": "ok",
            "ai_selection": ai_pick["selection"],
            "overreach_denied": denied_reply["reply"]["boundary_denied"]
        })
    };

    // === 场景 7：author-export（作者台可视化编排草稿 -> 实时 C1 校验 -> C3a 一键导出便携包 -> C2a 闭环整包复验） ===
    let case7 = {
        let trace = TraceCollector::new("author-export");
        trace.enter("B1", CODE_PATH, json!({"scenario": "作者可视化编排与一键导出便携卡带包"}));
        let work = temp_demo_root("author-export");
        fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let draft = DraftPackageSpec {
            card: json!({
                "schema": "relay.card/1",
                "id": "print-quote-v2",
                "title": "印刷报价增强版（两步编排）",
                "inputs": {
                    "stock": {"type": "string", "required": true},
                    "quantity": {"type": "string", "required": true}
                },
                "tools": {
                    "quote": {"role": "printer", "name": "quote_print"}
                },
                "steps": [
                    {
                        "id": "estimate",
                        "tool": "quote",
                        "args": {"stock": {"input": "stock"}, "quantity": {"input": "quantity"}}
                    },
                    {
                        "id": "review",
                        "tool": "quote",
                        "args": {"stock": {"input": "stock"}, "quantity": {"input": "quantity"}, "prev": {"step": "estimate"}}
                    }
                ],
                "outputs": {
                    "quote": {"type": "object", "from": {"step": "review"}}
                }
            }),
            view_inputs: vec![
                DraftViewInput {
                    key: "stock".into(),
                    label: "纸张类型".into(),
                    default: "flyer".into(),
                    choices: vec!["flyer".into(), "poster".into()],
                    max_chars: 16,
                    public: true,
                },
                DraftViewInput {
                    key: "quantity".into(),
                    label: "印刷份数".into(),
                    default: "100".into(),
                    choices: vec![],
                    max_chars: 5,
                    public: true,
                },
            ],
            view_outputs: vec![
                DraftViewOutput {
                    label: "Total (cents)".into(),
                    pointer: "/outputs/quote/total_cents".into(),
                },
                DraftViewOutput {
                    label: "Currency".into(),
                    pointer: "/outputs/quote/currency".into(),
                },
            ],
            steward_note: Some("只关注报价接口超时和份数超限提示".into()),
            export_name: Some("print-quote-v2".into()),
        };

        let exported = author_studio::export_portable_package(
            &draft,
            package_dir,
            &work,
            Some(&trace),
        )?;
        trace.set_status("ok");
        trace.exit(
            "B1",
            CODE_PATH,
            json!({
                "package_digest": exported["package_digest"],
                "c2a_verified": exported["c2a_verified"],
                "plan": exported["plan"]
            }),
        );
        let case_dir = out_dir.join("author-export");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(&case_dir.join("result.json"), &exported)?;
        let _ = fs::remove_dir_all(&work);
        json!({
            "case": "author-export",
            "status": "ok",
            "c2a_verified": exported["c2a_verified"],
            "package_digest": exported["package_digest"]
        })
    };

    // === 场景 8：author-agent-xray（三档自由度透视 + 有界插槽契约写入 + 设计台外部 Agent 桥接状态） ===
    let case8 = {
        let trace = TraceCollector::new("author-agent-xray");
        trace.enter("B1", CODE_PATH, json!({"scenario": "C3c 三档自由度源码透视与有界动效插槽写入"}));
        let work = temp_demo_root("author-agent-xray");
        let payload_dir = work.join("payload");
        let runs_dir = work.join("author-runs");
        fs::create_dir_all(payload_dir.join("templates")).map_err(|e| e.to_string())?;
        fs::create_dir_all(&runs_dir).map_err(|e| e.to_string())?;
        let ai_pkg = Path::new("examples/packages/ai-daily-video");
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
            fs::copy(ai_pkg.join(rel), payload_dir.join(rel))
                .map_err(|e| format!("复制 ai-daily-video 演示文件 {rel} 失败：{e}"))?;
        }
        let card_json: Value = serde_json::from_slice(
            &fs::read(payload_dir.join("card.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        trace.enter("C3c", "studio/author_desk/author_agent/code/impl.rs", json!({"op": "inspect_card_xray"}));
        let xray = author_agent::inspect_card_xray(&payload_dir, &card_json);
        let mut tpl: Value = serde_json::from_slice(
            &fs::read(payload_dir.join("templates/warm-magazine.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        tpl["id"] = json!("demo-warm-paper");
        tpl["display_name"] = json!("演示暖纸编辑风");
        let written = author_agent::upsert_slot_from_desk(
            &payload_dir,
            &runs_dir,
            "motion_template",
            Some("demo-warm-paper"),
            tpl,
        )?;
        let cfg_path = work.join("author.json");
        let bridge = author_agent::read_bridge_status(&cfg_path, &runs_dir, &payload_dir, Some(&card_json));
        trace.exit(
            "C3c",
            "studio/author_desk/author_agent/code/impl.rs",
            json!({
                "has_slots_manifest": xray["has_slots_manifest"],
                "written_item": written["item_id"],
                "bridge_revision": bridge["revision"]
            }),
        );
        trace.set_status("ok");
        trace.exit(
            "B1",
            CODE_PATH,
            json!({"written_item": written["item_id"], "bridge_revision": bridge["revision"]}),
        );
        let case_dir = out_dir.join("author-agent-xray");
        trace.write_to_file(&case_dir.join("trace.json"))?;
        write_json(
            &case_dir.join("result.json"),
            &json!({"written": written, "bridge_revision": bridge["revision"], "has_slots": xray["has_slots_manifest"]}),
        )?;
        let _ = fs::remove_dir_all(&work);
        json!({
            "case": "author-agent-xray",
            "status": "ok",
            "written_item": written["item_id"]
        })
    };

    Ok(json!({
        "ok": true,
        "cases": [case1, case2, case3, case4, case5, case6, case7, case8]
    }))
}

/// 一键把内置印刷报价示例包准备成可直接被原生双桌面（cf-author-native / cf-runtime-native）加载的运行目录。
pub fn prepare_desktop_demo(out_dir: &Path) -> Result<Value, String> {
    let exe_path = env::current_exe().map_err(|e| format!("获取当前可执行文件路径失败：{e}"))?;
    let exe_str = exe_path.to_string_lossy().into_owned();
    let package_dir = Path::new("examples/packages/print-quote");
    let inspect = studio::inspect_package(package_dir, None);
    if inspect["ok"] != true {
        return Err(format!("整包检查失败：{inspect}"));
    }
    let digest = inspect["digest"].as_str().ok_or("缺少整包摘要")?;
    let target = if out_dir.is_absolute() {
        out_dir.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|e| e.to_string())?
            .join(out_dir)
    };
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目标父目录失败：{e}"))?;
    }
    let work = temp_demo_root("prepare-demo");
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let local_path = work.join("local.json");
    write_json(
        &local_path,
        &json!({
            "schema": "relay.package-local/1",
            "programs": {
                "python": {
                    "command": exe_str,
                    "args": ["--internal-quote-mcp"]
                }
            },
            "grants": {
                "printer": {
                    "tools": ["quote_print"],
                    "pass_env": []
                }
            },
            "bundled_programs": []
        }),
    )?;
    let prepared = studio::prepare_package(package_dir, digest, &local_path, &target, None);
    let _ = fs::remove_dir_all(&work);
    if prepared["ok"] != true {
        return Err(format!("准备演示目录失败：{prepared}"));
    }
    Ok(prepared)
}
