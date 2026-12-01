// 自动生成，请运行 python -B tools/build_viewer_data.py 刷新。
window.ROOM_PROJECT_DATA = {
  "schema_version": 2,
  "project_name": "CF-Relay-可观测工程",
  "config": {
    "title": "看看 CF-Relay 里面是怎么运转的",
    "subtitle": "把原黑盒 Rust 引擎彻底拆成房间：看清卡带校验、目录包、受控执行与持久保险库的每一步。",
    "eyebrow": "接口与底座 → 卡带与创作台 → 运行台",
    "intro": "这是 CartridgeFlow-Relay 的房间式可观测重构版。每一间房都是真实编译运行的 Rust 源码目录，点进任意房间就能看清它做什么、和谁协作、真实代码怎么写；点击上方轨迹按钮，还能直接把正常执行、校验拦下、包准备、撞授权拒绝等真实运行过程点亮在全景图上。",
    "roots": [
      "platform",
      "studio",
      "runtime"
    ],
    "root_notes": [
      "ARCHITECTURE.md"
    ],
    "sync_loop": {
      "test_command": [
        "cargo",
        "+stable-x86_64-pc-windows-msvc",
        "test",
        "--offline",
        "--locked"
      ]
    },
    "journey": [
      {
        "step": "第 1 步 · 验卡",
        "title": "卡带规则校验",
        "desc": "检查结构、引用、无环与隐私，排出确定顺序",
        "room_id": "C1",
        "tone": "primary"
      },
      {
        "step": "第 2 步 · 拆包授权",
        "title": "本机准备",
        "desc": "核对目录包摘要与仓外授权，生成本机绑定",
        "room_id": "C2b",
        "tone": "primary"
      },
      {
        "step": "第 3 步 · 准入",
        "title": "准入与幂等",
        "desc": "32 槽位管理、同 ID 重放与单活把关",
        "room_id": "R2a",
        "tone": "secondary"
      },
      {
        "step": "第 4 步 · 预检",
        "title": "预检与进程监管",
        "desc": "拉起外部 MCP 子进程并校验工具 Schema",
        "room_id": "R2b",
        "tone": "secondary"
      },
      {
        "step": "第 5 步 · 步进",
        "title": "按步执行器",
        "desc": "串行调用工具、校验值边界并导入文件产物",
        "room_id": "R2c",
        "tone": "secondary"
      },
      {
        "step": "第 6 步 · 存证",
        "title": "运行记录库",
        "desc": "先抢提交栅栏再原子落盘，随时可复验读回",
        "room_id": "R3a",
        "tone": "secondary"
      }
    ],
    "demo_labels": {
      "print-quote-ok": "印刷报价全链路成功",
      "instance-lifecycle": "长期实例热更新与漏跑自恢复",
      "steward-guard": "AI节点与实例管家红线拦截",
      "author-export": "作者编排并导出便携卡带包",
      "bad-card-cycle": "卡带存在死循环",
      "package-unauthorized": "目录包缺本机授权",
      "tool-denied": "未授权工具被拦下"
    }
  },
  "generated_at": "2026-12-01T14:39:02+00:00",
  "pending": false,
  "root_names": [
    "platform",
    "studio",
    "runtime"
  ],
  "tree": [
    {
      "path": "platform",
      "name": "接口与底座",
      "type": "root",
      "room_id": "B0",
      "children": [
        {
          "path": "platform/cli_entry",
          "name": "命令行入口",
          "type": "room",
          "room_id": "B1",
          "children": []
        },
        {
          "path": "platform/mcp_server",
          "name": "MCP服务端",
          "type": "room",
          "room_id": "B2",
          "children": []
        },
        {
          "path": "platform/safe_fs",
          "name": "安全路径与系统原语",
          "type": "room",
          "room_id": "B4",
          "children": []
        },
        {
          "path": "platform/strict_json",
          "name": "严格JSON与摘要",
          "type": "room",
          "room_id": "B3",
          "children": []
        },
        {
          "path": "platform/telemetry",
          "name": "运行事件与轨迹",
          "type": "room",
          "room_id": "B5",
          "children": []
        }
      ]
    },
    {
      "path": "studio",
      "name": "卡带与创作台",
      "type": "root",
      "room_id": "C0",
      "children": [
        {
          "path": "studio/author_desk",
          "name": "作者开发台",
          "type": "room",
          "room_id": "C3",
          "children": [
            {
              "path": "studio/author_desk/author_agent",
              "name": "设计台透视与代理控制",
              "type": "room",
              "room_id": "C3c",
              "children": []
            },
            {
              "path": "studio/author_desk/author_studio",
              "name": "卡带编排与导出",
              "type": "room",
              "room_id": "C3a",
              "children": []
            },
            {
              "path": "studio/author_desk/author_ui",
              "name": "设计台前端总装",
              "type": "room",
              "room_id": "C3b",
              "children": [
                {
                  "path": "studio/author_desk/author_ui/canvas",
                  "name": "蓝图自由画布",
                  "type": "room",
                  "room_id": "C3b1",
                  "children": []
                },
                {
                  "path": "studio/author_desk/author_ui/inspector",
                  "name": "节点与边界检查器",
                  "type": "room",
                  "room_id": "C3b2",
                  "children": []
                }
              ]
            }
          ]
        },
        {
          "path": "studio/card_rules",
          "name": "卡带规则校验",
          "type": "room",
          "room_id": "C1",
          "children": []
        },
        {
          "path": "studio/package_hub",
          "name": "目录卡带管理",
          "type": "room",
          "room_id": "C2",
          "children": [
            {
              "path": "studio/package_hub/pkg_inspect",
              "name": "整包检查",
              "type": "room",
              "room_id": "C2a",
              "children": []
            },
            {
              "path": "studio/package_hub/pkg_prepare",
              "name": "本机准备",
              "type": "room",
              "room_id": "C2b",
              "children": []
            }
          ]
        }
      ]
    },
    {
      "path": "runtime",
      "name": "运行台",
      "type": "root",
      "room_id": "R0",
      "children": [
        {
          "path": "runtime/bindings",
          "name": "本机授权与绑定",
          "type": "room",
          "room_id": "R1",
          "children": []
        },
        {
          "path": "runtime/client_desk",
          "name": "客户运行台",
          "type": "room",
          "room_id": "R5",
          "children": []
        },
        {
          "path": "runtime/desktop_host",
          "name": "运行实例与管家",
          "type": "room",
          "room_id": "R4",
          "children": [
            {
              "path": "runtime/desktop_host/instance_store",
              "name": "实例与独立记忆",
              "type": "room",
              "room_id": "R4b",
              "children": []
            },
            {
              "path": "runtime/desktop_host/policy",
              "name": "轻量策略层",
              "type": "room",
              "room_id": "R4a",
              "children": []
            },
            {
              "path": "runtime/desktop_host/scheduler",
              "name": "触发与恢复调度",
              "type": "room",
              "room_id": "R4c",
              "children": []
            },
            {
              "path": "runtime/desktop_host/single_run_session",
              "name": "单次运行会话",
              "type": "room",
              "room_id": "R4e",
              "children": []
            },
            {
              "path": "runtime/desktop_host/steward",
              "name": "实例管家",
              "type": "room",
              "room_id": "R4d",
              "children": []
            }
          ]
        },
        {
          "path": "runtime/run_engine",
          "name": "单轮执行引擎",
          "type": "room",
          "room_id": "R2",
          "children": [
            {
              "path": "runtime/run_engine/admission",
              "name": "准入与幂等",
              "type": "room",
              "room_id": "R2a",
              "children": []
            },
            {
              "path": "runtime/run_engine/ai_node",
              "name": "AI节点适配器",
              "type": "room",
              "room_id": "R2e",
              "children": []
            },
            {
              "path": "runtime/run_engine/cleanup",
              "name": "取消与有界清理",
              "type": "room",
              "room_id": "R2d",
              "children": []
            },
            {
              "path": "runtime/run_engine/executor",
              "name": "按步执行器",
              "type": "room",
              "room_id": "R2c",
              "children": []
            },
            {
              "path": "runtime/run_engine/preflight",
              "name": "预检与进程监管",
              "type": "room",
              "room_id": "R2b",
              "children": []
            }
          ]
        },
        {
          "path": "runtime/vault_hub",
          "name": "持久保险库",
          "type": "room",
          "room_id": "R3",
          "children": [
            {
              "path": "runtime/vault_hub/artifacts",
              "name": "文件产物库",
              "type": "room",
              "room_id": "R3b",
              "children": []
            },
            {
              "path": "runtime/vault_hub/records",
              "name": "运行记录库",
              "type": "room",
              "room_id": "R3a",
              "children": []
            }
          ]
        }
      ]
    }
  ],
  "rooms": [
    {
      "id": "B0",
      "name": "接口与底座",
      "status": "组合",
      "summary": "对外协议入口（命令行 B1、MCP 服务端 B2）与三大公共技术底座（严格 JSON B3、安全文件系统 B4、运行事件轨迹 B5）的总汇模块。",
      "inputs": [
        "命令行参数",
        "标准输入输出 MCP 协议流"
      ],
      "outputs": [
        "JSON / 退出码结果、MCP 工具响应与全景轨迹文件"
      ],
      "connections": [
        {
          "to": "B1",
          "kind": "call",
          "what": "导出命令行总入口",
          "when": "从终端启动可执行文件时"
        },
        {
          "to": "B2",
          "kind": "call",
          "what": "导出 stdio MCP 服务端入口",
          "when": "以 MCP 模式接入宿主时"
        },
        {
          "to": "B3",
          "kind": "data",
          "what": "导出严格 JSON 解析与规范摘要原语",
          "when": "供全工程各房间调用"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "导出安全路径、Windows 防护与原子落盘原语",
          "when": "供全工程各房间调用"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "导出实时事件广播与 trace.json 录制器",
          "when": "供全工程各房间调用"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "把“怎么和外面说话（CLI/MCP）”以及“大家共同依赖的基础工具（JSON/安全路径/事件轨迹）”统一收在底座区，业务房间就能专注讲业务故事。",
        "这间房负责什么": "汇总对外入口与公共原语模块，为 crate 顶层导出提供清晰结构。",
        "相邻房间负责什么": "B1/B2 负责外部交互协议，B3/B4/B5 为 C 族与 R 族提供统一基础设施。"
      },
      "path": "platform",
      "metadata_path": "platform/ports/room.json",
      "root_path": "platform",
      "parent_room_id": null,
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "platform/ports/entry.rs",
            "text": "//! B0 接口与底座 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\npub use crate::{cli_entry, mcp_server, safe_fs, strict_json, telemetry};\npub use actual::platform_summary;\n"
          },
          {
            "name": "room.json",
            "path": "platform/ports/room.json",
            "text": "{\n  \"id\": \"B0\",\n  \"name\": \"接口与底座\",\n  \"status\": \"组合\",\n  \"summary\": \"对外协议入口（命令行 B1、MCP 服务端 B2）与三大公共技术底座（严格 JSON B3、安全文件系统 B4、运行事件轨迹 B5）的总汇模块。\",\n  \"inputs\": [\n    \"命令行参数\",\n    \"标准输入输出 MCP 协议流\"\n  ],\n  \"outputs\": [\n    \"JSON / 退出码结果、MCP 工具响应与全景轨迹文件\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"B1\",\n      \"kind\": \"call\",\n      \"what\": \"导出命令行总入口\",\n      \"when\": \"从终端启动可执行文件时\"\n    },\n    {\n      \"to\": \"B2\",\n      \"kind\": \"call\",\n      \"what\": \"导出 stdio MCP 服务端入口\",\n      \"when\": \"以 MCP 模式接入宿主时\"\n    },\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"导出严格 JSON 解析与规范摘要原语\",\n      \"when\": \"供全工程各房间调用\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"导出安全路径、Windows 防护与原子落盘原语\",\n      \"when\": \"供全工程各房间调用\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"导出实时事件广播与 trace.json 录制器\",\n      \"when\": \"供全工程各房间调用\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"把“怎么和外面说话（CLI/MCP）”以及“大家共同依赖的基础工具（JSON/安全路径/事件轨迹）”统一收在底座区，业务房间就能专注讲业务故事。\",\n    \"这间房负责什么\": \"汇总对外入口与公共原语模块，为 crate 顶层导出提供清晰结构。\",\n    \"相邻房间负责什么\": \"B1/B2 负责外部交互协议，B3/B4/B5 为 C 族与 R 族提供统一基础设施。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "platform/code/impl.rs",
            "text": "//! B0 接口与底座 · 核心实现（纯内部实现，不直接引用其他房间）。\n\npub fn platform_summary() -\u003e \u0026'static str {\n    \"接口与底座模块：命令行入口(B1)、MCP服务端(B2)、严格JSON与摘要(B3)、安全路径与系统原语(B4)、运行事件与轨迹(B5)\"\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "platform/docs/room.md",
            "text": "# 接口与底座（B0）\n\n这一整个区域干两件事：前面两间房（`B1`、`B2`）负责接待终端用户和 MCP 客户端，后面三间房（`B3`、`B4`、`B5`）是全屋共用的水电地基。\n\n```\n外部世界 ─▶ B1 命令行 / B2 MCP服务端 ─▶ 创作台(C0) \u0026 运行台(R0)\n公共地基： B3 严格JSON与摘要  |  B4 安全路径与系统原语  |  B5 运行事件与轨迹\n```\n\n所有安全红线（防 BOM、防重复键、防 Windows 设备名、防目录逃逸）都收敛在公共地基里，不会在各个业务房里各写一套、漏掉边界。\n"
          }
        ]
      }
    },
    {
      "id": "B1",
      "name": "命令行入口",
      "status": "已填示例",
      "summary": "解析 validate、package inspect/prepare、serve、demo-traces 子命令并分发到创作台、运行台与 MCP 服务，内置离线报价 MCP 演示工具。",
      "inputs": [
        "进程启动参数（argv）"
      ],
      "outputs": [
        "标准输出 JSON 与规范退出码（0 成功 / 1 校验或服务失败 / 2 用法错误）",
        "7 组真实端到端 trace.json 轨迹文件"
      ],
      "connections": [
        {
          "to": "C0",
          "kind": "call",
          "what": "分发 validate、package inspect 与 package prepare 命令",
          "when": "用户执行创作侧子命令时"
        },
        {
          "to": "C3a",
          "kind": "call",
          "what": "在 demo-traces 中演练作者可视化编排草稿校验与便携目录卡带包闭环导出",
          "when": "生成 author-export 轨迹时"
        },
        {
          "to": "C3c",
          "kind": "call",
          "what": "启动面向外部 AI Agent 的设计台 stdio MCP 服务（author-mcp --config \u003cauthor.json\u003e）",
          "when": "外部 Agent 客户端通过命令行拉起设计台 MCP 进程时"
        },
        {
          "to": "R0",
          "kind": "call",
          "what": "在 demo-traces 演练中打开运行台执行真实报价与拒权场景",
          "when": "生成全景图真实轨迹时"
        },
        {
          "to": "R4",
          "kind": "call",
          "what": "在 demo-traces 中演练长期实例热更新、独立记忆、漏跑恢复与实例管家红线拦截",
          "when": "生成长期实例与管家全景轨迹时"
        },
        {
          "to": "R2e",
          "kind": "call",
          "what": "在 demo-traces 中演练基于 MIT rig-agent 的有界 AI 选择节点",
          "when": "生成 steward-guard 轨迹时"
        },
        {
          "to": "B2",
          "kind": "call",
          "what": "启动 stdio MCP 服务端",
          "when": "用户执行 serve 子命令时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "创建 TraceCollector 并把 4 个真实场景写为 trace.json",
          "when": "运行 demo-traces 时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "命令行参数解析、退出码约定和帮助文案属于交互外壳，独立成房后不会和核心业务纠缠，也方便单独扩展 `demo-traces` 轨迹演练命令。",
        "这间房负责什么": "解析 CLI 参数、映射退出码、路由到 C0/R0/B2，并提供 `--internal-quote-mcp` 离线 stdio MCP 报价演示工具供端到端验证。",
        "相邻房间负责什么": "B2 负责 MCP 长驻会话，C0 负责验卡与拆包，R0 负责单轮运行。"
      },
      "path": "platform/cli_entry",
      "metadata_path": "platform/cli_entry/ports/room.json",
      "root_path": "platform",
      "parent_room_id": "B0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "platform/cli_entry/ports/entry.rs",
            "text": "//! B1 命令行入口 · 连接入口：把 CLI 参数路由到创作台(C0)、运行台(R0)、MCP服务端(B2)与可观测轨迹录制器(B5)。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    ai_node,\n    author_agent,\n    author_studio::{self, DraftPackageSpec, DraftViewInput, DraftViewOutput},\n    desktop_host::{DesktopHost, DesktopRole},\n    mcp_server::{self, ServeError},\n    runtime_desk::RuntimeDesk,\n    studio,\n    telemetry::TraceCollector,\n};\nuse serde_json::{Value, json};\nuse std::{\n    env, fs,\n    path::{Path, PathBuf},\n    process::ExitCode,\n    time::{SystemTime, UNIX_EPOCH},\n};\n\nconst CODE_PATH: \u0026str = \"platform/cli_entry/code/impl.rs\";\n\npub fn run_cli() -\u003e ExitCode {\n    let args: Vec\u003c_\u003e = env::args_os().skip(1).collect();\n    match actual::parse_args(\u0026args) {\n        actual::CliCommand::Help =\u003e {\n            println!(\"{}\", actual::help_text());\n            ExitCode::SUCCESS\n        }\n        actual::CliCommand::Version =\u003e {\n            println!(\"CartridgeFlow-Relay v{}\", env!(\"CARGO_PKG_VERSION\"));\n            ExitCode::SUCCESS\n        }\n        actual::CliCommand::InternalQuoteMcp =\u003e match actual::run_internal_quote_mcp() {\n            Ok(()) =\u003e ExitCode::SUCCESS,\n            Err(e) =\u003e {\n                eprintln!(\"error: {e}\");\n                ExitCode::from(1)\n            }\n        },\n        actual::CliCommand::Validate(file) =\u003e {\n            let response = studio::validate_card_file(\u0026file, None);\n            let valid = response[\"valid\"] == true;\n            println!(\"{response}\");\n            ExitCode::from(if valid { 0 } else { 1 })\n        }\n        actual::CliCommand::PackageInspect(root) =\u003e {\n            let value = studio::inspect_package(\u0026root, None);\n            let ok = value[\"ok\"] == true;\n            println!(\"{value}\");\n            ExitCode::from(if ok { 0 } else { 1 })\n        }\n        actual::CliCommand::PackagePrepare {\n            root,\n            digest,\n            local,\n            out,\n        } =\u003e {\n            let value = studio::prepare_package(\u0026root, \u0026digest, \u0026local, \u0026out, None);\n            let ok = value[\"ok\"] == true;\n            println!(\"{value}\");\n            ExitCode::from(if ok { 0 } else { 1 })\n        }\n        actual::CliCommand::Serve {\n            root,\n            bindings,\n            runs_root,\n        } =\u003e {\n            if let Err(err) = mcp_server::serve(\u0026root, bindings.as_deref(), runs_root.as_deref()) {\n                match err {\n                    ServeError::Service =\u003e {\n                        eprintln!(\"error: unable to start or continue MCP service\")\n                    }\n                    ServeError::CleanupUnconfirmed =\u003e eprintln!(\"error: cleanup_unconfirmed\"),\n                }\n                return ExitCode::from(1);\n            }\n            ExitCode::SUCCESS\n        }\n        actual::CliCommand::DemoTraces(out_dir) =\u003e match generate_demo_traces(\u0026out_dir) {\n            Ok(summary) =\u003e {\n                println!(\"{summary}\");\n                ExitCode::SUCCESS\n            }\n            Err(err) =\u003e {\n                eprintln!(\"error: {err}\");\n                ExitCode::from(1)\n            }\n        },\n        actual::CliCommand::PrepareDemo(out_dir) =\u003e match prepare_desktop_demo(\u0026out_dir) {\n            Ok(summary) =\u003e {\n                println!(\"{summary}\");\n                ExitCode::SUCCESS\n            }\n            Err(err) =\u003e {\n                eprintln!(\"error: {err}\");\n                ExitCode::from(1)\n            }\n        },\n        actual::CliCommand::AuthorMcp(config_path) =\u003e {\n            if let Err(err) = author_agent::serve_author_mcp(\u0026config_path) {\n                eprintln!(\"error: {err}\");\n                return ExitCode::from(1);\n            }\n            ExitCode::SUCCESS\n        }\n        actual::CliCommand::UsageError =\u003e {\n            eprintln!(\"error: invalid arguments; use --help\");\n            ExitCode::from(2)\n        }\n    }\n}\n\nfn temp_demo_root(tag: \u0026str) -\u003e PathBuf {\n    let stamp = SystemTime::now()\n        .duration_since(UNIX_EPOCH)\n        .unwrap_or_default()\n        .as_nanos();\n    env::temp_dir().join(format!(\"cf-relay-demo-{tag}-{stamp}\"))\n}\n\nfn write_json(path: \u0026Path, value: \u0026Value) -\u003e Result\u003c(), String\u003e {\n    if let Some(parent) = path.parent() {\n        fs::create_dir_all(parent).map_err(|e| format!(\"创建目录失败：{e}\"))?;\n    }\n    let body = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;\n    fs::write(path, format!(\"{body}\\n\")).map_err(|e| format!(\"写入文件失败：{e}\"))\n}\n\n/// 真实跑通 4 个端到端演练场景，产出标准 trace.json 供全景浏览器加载点亮。\npub fn generate_demo_traces(out_dir: \u0026Path) -\u003e Result\u003cValue, String\u003e {\n    fs::create_dir_all(out_dir).map_err(|e| format!(\"创建演示输出目录失败：{e}\"))?;\n    let exe_path = env::current_exe().map_err(|e| format!(\"获取当前可执行文件路径失败：{e}\"))?;\n    let exe_str = exe_path.to_string_lossy().into_owned();\n    let package_dir = Path::new(\"examples/packages/print-quote\");\n    let runtime = tokio::runtime::Builder::new_current_thread()\n        .enable_all()\n        .build()\n        .map_err(|e| format!(\"创建 Tokio 运行时失败：{e}\"))?;\n\n    // === 场景 1：print-quote-ok（整包检查 -\u003e 本机准备 -\u003e 真实子进程 MCP 2025-11-25 报价执行 -\u003e 原子落盘发布） ===\n    let case1 = {\n        let trace = TraceCollector::new(\"print-quote-ok\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"印刷报价卡带整包准备并端到端真实执行\"}));\n        let work = temp_demo_root(\"quote-ok\");\n        fs::create_dir_all(\u0026work).map_err(|e| e.to_string())?;\n\n        // 1a. 先检查便携目录卡带\n        let inspect = studio::inspect_package(package_dir, Some(\u0026trace));\n        if inspect[\"ok\"] != true {\n            return Err(format!(\"场景 1 整包检查失败：{inspect}\"));\n        }\n        let digest = inspect[\"digest\"].as_str().unwrap().to_owned();\n\n        // 1b. 用本机授权清单准备可运行目录（使用当前可执行文件内置的 stdio MCP 2025-11-25 报价服务）\n        let local_path = work.join(\"local.json\");\n        let prepared_dir = work.join(\"prepared\");\n        let local_cfg = json!({\n            \"schema\": \"relay.package-local/1\",\n            \"programs\": {\n                \"python\": {\n                    \"command\": exe_str,\n                    \"args\": [\"--internal-quote-mcp\"]\n                }\n            },\n            \"grants\": {\n                \"printer\": {\n                    \"tools\": [\"quote_print\"],\n                    \"pass_env\": []\n                }\n            },\n            \"bundled_programs\": []\n        });\n        write_json(\u0026local_path, \u0026local_cfg)?;\n        let prepared = studio::prepare_package(package_dir, \u0026digest, \u0026local_path, \u0026prepared_dir, Some(\u0026trace));\n        if prepared[\"ok\"] != true {\n            return Err(format!(\"场景 1 本机准备失败：{prepared}\"));\n        }\n\n        // 1c. 用运行台 R0 打开准备好的卡带目录、绑定和保险库，执行真实单轮报价\n        let cards_root = prepared_dir.join(\"payload\");\n        let bindings_path = prepared_dir.join(\"bindings.json\");\n        let runs_root = prepared_dir.join(\"runtime-runs\");\n        let desk = RuntimeDesk::open(\u0026cards_root, \u0026bindings_path, Some(\u0026runs_root), Some(\u0026trace))?;\n        let mut inputs = serde_json::Map::new();\n        inputs.insert(\"stock\".into(), json!(\"flyer\"));\n        inputs.insert(\"quantity\".into(), json!(\"100\"));\n        let result = runtime\n            .block_on(desk.run_once(\n                \"demo-quote-001\".into(),\n                \"card.json\".into(),\n                inputs,\n                None,\n                std::future::pending(),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"场景 1 执行异常：{e:?}\"))?;\n        let body = result.structured_content.clone().unwrap_or(Value::Null);\n        let _ = runtime.block_on(desk.runs.shutdown());\n        trace.set_status(if body[\"status\"] == \"succeeded\" { \"ok\" } else { \"error\" });\n        trace.exit(\"B1\", CODE_PATH, json!({\"status\": body[\"status\"], \"outputs\": body[\"outputs\"]}));\n\n        let case_dir = out_dir.join(\"print-quote-ok\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\u0026case_dir.join(\"result.json\"), \u0026body)?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\"case\": \"print-quote-ok\", \"status\": body[\"status\"], \"outputs\": body[\"outputs\"]})\n    };\n\n    // === 场景 2：bad-card-cycle（循环依赖卡带在 C1 校验阶段即被精准拦下） ===\n    let case2 = {\n        let trace = TraceCollector::new(\"bad-card-cycle\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"循环依赖卡带静态校验拦截\"}));\n        let work = temp_demo_root(\"bad-cycle\");\n        fs::create_dir_all(\u0026work).map_err(|e| e.to_string())?;\n        let bad_card = work.join(\"cycle.json\");\n        write_json(\n            \u0026bad_card,\n            \u0026json!({\n                \"schema\": \"relay.card/1\",\n                \"id\": \"demo-cycle-card\",\n                \"title\": \"存在循环依赖的测试卡带\",\n                \"inputs\": {},\n                \"tools\": {\n                    \"calc\": {\"role\": \"pricing\", \"name\": \"quote\"}\n                },\n                \"steps\": [\n                    {\"id\": \"step_a\", \"tool\": \"calc\", \"args\": {\"prev\": {\"step\": \"step_b\"}}},\n                    {\"id\": \"step_b\", \"tool\": \"calc\", \"args\": {\"prev\": {\"step\": \"step_a\"}}}\n                ],\n                \"outputs\": {\n                    \"res\": {\"type\": \"any\", \"from\": {\"step\": \"step_b\"}}\n                }\n            }),\n        )?;\n        let res = studio::validate_card_file(\u0026bad_card, Some(\u0026trace));\n        trace.set_status(\"error\");\n        trace.fail(\"B1\", CODE_PATH, \"C1\", \"card.cycle\", \"步骤之间形成死循环依赖，在校验房即被拦截\");\n\n        let case_dir = out_dir.join(\"bad-card-cycle\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\u0026case_dir.join(\"result.json\"), \u0026res)?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\"case\": \"bad-card-cycle\", \"valid\": res[\"valid\"], \"error\": res[\"error\"]})\n    };\n\n    // === 场景 3：package-unauthorized（整包检查通过，但本机准备时缺少角色授权被 C2b 拦下） ===\n    let case3 = {\n        let trace = TraceCollector::new(\"package-unauthorized\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"目录卡带缺少本机角色授权被 C2b 拦截\"}));\n        let work = temp_demo_root(\"pkg-unauth\");\n        fs::create_dir_all(\u0026work).map_err(|e| e.to_string())?;\n        let inspect = studio::inspect_package(package_dir, Some(\u0026trace));\n        let digest = inspect[\"digest\"].as_str().unwrap_or(\"\").to_owned();\n        let local_path = work.join(\"empty-local.json\");\n        let prepared_dir = work.join(\"prepared\");\n        write_json(\n            \u0026local_path,\n            \u0026json!({\n                \"schema\": \"relay.package-local/1\",\n                \"programs\": {\n                    \"python\": {\n                        \"command\": exe_str,\n                        \"args\": [\"--internal-quote-mcp\"]\n                    }\n                },\n                \"grants\": {},\n                \"bundled_programs\": []\n            }),\n        )?;\n        let res = studio::prepare_package(package_dir, \u0026digest, \u0026local_path, \u0026prepared_dir, Some(\u0026trace));\n        trace.set_status(\"error\");\n        trace.fail(\"B1\", CODE_PATH, \"C2b\", \"package.authority\", \"本机授权清单未放行卡带所需的 printer 角色\");\n\n        let case_dir = out_dir.join(\"package-unauthorized\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\u0026case_dir.join(\"result.json\"), \u0026res)?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\"case\": \"package-unauthorized\", \"ok\": res[\"ok\"], \"error\": res[\"error\"]})\n    };\n\n    // === 场景 4：tool-denied（准入通过，但在 R2b 预检白名单发现工具未授权，绝不启动外部进程） ===\n    let case4 = {\n        let trace = TraceCollector::new(\"tool-denied\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"运行预检拦截未授权工具，绝不拉起子进程\"}));\n        let work = temp_demo_root(\"tool-denied\");\n        let cards_dir = work.join(\"cards\");\n        fs::create_dir_all(\u0026cards_dir).map_err(|e| e.to_string())?;\n        fs::copy(package_dir.join(\"card.json\"), cards_dir.join(\"print-quote.json\"))\n            .map_err(|e| e.to_string())?;\n        let bindings_path = work.join(\"bindings.json\");\n        write_json(\n            \u0026bindings_path,\n            \u0026json!({\n                \"schema\": \"relay.bindings/1\",\n                \"timeout_ms\": 5000,\n                \"roles\": {\n                    \"printer\": {\n                        \"command\": exe_str,\n                        \"args\": [\"--internal-quote-mcp\"],\n                        \"tools\": [\"other_readonly_tool\"]\n                    }\n                }\n            }),\n        )?;\n        let desk = RuntimeDesk::open(\u0026cards_dir, \u0026bindings_path, None, Some(\u0026trace))?;\n        let mut inputs = serde_json::Map::new();\n        inputs.insert(\"stock\".into(), json!(\"flyer\"));\n        inputs.insert(\"quantity\".into(), json!(\"50\"));\n        let result = runtime\n            .block_on(desk.run_once(\n                \"demo-denied-001\".into(),\n                \"print-quote.json\".into(),\n                inputs,\n                None,\n                std::future::pending(),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"场景 4 执行异常：{e:?}\"))?;\n        let body = result.structured_content.clone().unwrap_or(Value::Null);\n        let _ = runtime.block_on(desk.runs.shutdown());\n        trace.set_status(\"error\");\n        trace.fail(\"B1\", CODE_PATH, \"R2b\", \"run.binding\", \"工具 quote_print 不在 printer 角色的本机白名单中，已提前拦截\");\n\n        let case_dir = out_dir.join(\"tool-denied\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\u0026case_dir.join(\"result.json\"), \u0026body)?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\"case\": \"tool-denied\", \"status\": body[\"status\"], \"error\": body[\"error\"]})\n    };\n\n    // === 场景 5：instance-lifecycle（长期实例创建 -\u003e 热更新下一轮生效 -\u003e 模拟重开单次漏跑自动补做，点亮 R4a/R4b/R4c！） ===\n    let case5 = {\n        let trace = TraceCollector::new(\"instance-lifecycle\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"长期实例热更新与重开漏跑自动补做\"}));\n        let work = temp_demo_root(\"inst-life\");\n        fs::create_dir_all(\u0026work).map_err(|e| e.to_string())?;\n        let inspect = studio::inspect_package(package_dir, None);\n        let digest = inspect[\"digest\"].as_str().unwrap().to_owned();\n        let local_path = work.join(\"local.json\");\n        let prepared_dir = work.join(\"prepared\");\n        write_json(\n            \u0026local_path,\n            \u0026json!({\n                \"schema\": \"relay.package-local/1\",\n                \"programs\": { \"python\": { \"command\": exe_str, \"args\": [\"--internal-quote-mcp\"] } },\n                \"grants\": { \"printer\": { \"tools\": [\"quote_print\"], \"pass_env\": [] } },\n                \"bundled_programs\": []\n            }),\n        )?;\n        let prep = studio::prepare_package(package_dir, \u0026digest, \u0026local_path, \u0026prepared_dir, None);\n        if prep[\"ok\"] != true {\n            return Err(format!(\"场景 5 准备目录失败：{prep}\"));\n        }\n        let runtime_cfg = prepared_dir.join(\"runtime.json\");\n        let host = DesktopHost::open(\u0026runtime_cfg, DesktopRole::Runtime)?;\n        let created = runtime\n            .block_on(host.request_traced(\n                json!({\n                    \"op\": \"instance_create\",\n                    \"card_id\": \"print-quote\",\n                    \"name\": \"每日传单报价实例\",\n                    \"trigger_kind\": \"interval\",\n                    \"interval_secs\": 60,\n                    \"missed_ask_threshold\": 3,\n                    \"inputs\": {\"stock\": \"flyer\", \"quantity\": \"100\"}\n                }),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"创建实例失败：{e:?}\"))?;\n        let inst_id = created[\"instance\"][\"id\"].as_str().unwrap().to_owned();\n        // 登记热更新（下一轮生效）\n        let _ = runtime\n            .block_on(host.request_traced(\n                json!({\n                    \"op\": \"instance_update_inputs\",\n                    \"instance_id\": inst_id,\n                    \"inputs\": {\"stock\": \"flyer\", \"quantity\": \"200\"}\n                }),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"登记热更新失败：{e:?}\"))?;\n        // 唤醒一轮使热更新生效\n        let round1 = runtime\n            .block_on(host.request_traced(\n                json!({\"op\": \"instance_wake\", \"instance_id\": inst_id, \"reason\": \"hot_update_round\"}),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"实例首轮执行失败：{e:?}\"))?;\n        let next_due = round1[\"instance\"][\"trigger\"][\"next_due_epoch\"].as_u64().unwrap();\n        let _ = runtime.block_on(host.shutdown());\n        drop(host);\n\n        // 模拟重启 CF 且错过 1 轮 -\u003e R4c 自动裁决单次补跑并执行\n        let reopened = DesktopHost::open_at_epoch(\u0026runtime_cfg, DesktopRole::Runtime, next_due + 10, Some(\u0026trace))?;\n        let _ = runtime.block_on(reopened.tick_scheduler_once(next_due + 10, Some(trace.clone())));\n        let final_detail = runtime\n            .block_on(reopened.request_traced(\n                json!({\"op\": \"instance_detail\", \"instance_id\": inst_id}),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"读取实例详情失败：{e:?}\"))?;\n        let _ = runtime.block_on(reopened.shutdown());\n\n        trace.set_status(\"ok\");\n        trace.exit(\"B1\", CODE_PATH, json!({\"instance_id\": inst_id, \"rounds\": final_detail[\"instance\"][\"total_rounds\"]}));\n        let case_dir = out_dir.join(\"instance-lifecycle\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\u0026case_dir.join(\"result.json\"), \u0026final_detail)?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\"case\": \"instance-lifecycle\", \"status\": \"ok\", \"total_rounds\": final_detail[\"instance\"][\"total_rounds\"]})\n    };\n\n    // === 场景 6：steward-guard（R2e MIT rig-agent AI节点有界选择 + R4d 实例管家自然语言热更新 + 越权读源码拦截） ===\n    let case6 = {\n        let trace = TraceCollector::new(\"steward-guard\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"AI节点有界选择与实例管家红线拦截\"}));\n        let ai_pick = runtime.block_on(ai_node::run_ai_selection_node(\n            \"根据客户需求选择印刷纸张档位\",\n            \u0026[\"flyer\".into(), \"poster\".into()],\n            \"客户需要大尺寸门店海报 poster 展示\",\n            4,\n            Some(\u0026trace),\n        ))?;\n\n        let work = temp_demo_root(\"steward-guard\");\n        fs::create_dir_all(\u0026work).map_err(|e| e.to_string())?;\n        let inspect = studio::inspect_package(package_dir, None);\n        let digest = inspect[\"digest\"].as_str().unwrap().to_owned();\n        let local_path = work.join(\"local.json\");\n        let prepared_dir = work.join(\"prepared\");\n        write_json(\n            \u0026local_path,\n            \u0026json!({\n                \"schema\": \"relay.package-local/1\",\n                \"programs\": { \"python\": { \"command\": exe_str, \"args\": [\"--internal-quote-mcp\"] } },\n                \"grants\": { \"printer\": { \"tools\": [\"quote_print\"], \"pass_env\": [] } },\n                \"bundled_programs\": []\n            }),\n        )?;\n        let prep = studio::prepare_package(package_dir, \u0026digest, \u0026local_path, \u0026prepared_dir, None);\n        if prep[\"ok\"] != true {\n            return Err(format!(\"场景 6 准备目录失败：{prep}\"));\n        }\n        let runtime_cfg = prepared_dir.join(\"runtime.json\");\n        let host = DesktopHost::open(\u0026runtime_cfg, DesktopRole::Runtime)?;\n        let created = runtime\n            .block_on(host.request_traced(\n                json!({\n                    \"op\": \"instance_create\",\n                    \"card_id\": \"print-quote\",\n                    \"name\": \"带默认管家的报价实例\",\n                    \"trigger_kind\": \"manual\",\n                    \"inputs\": {\"stock\": \"flyer\", \"quantity\": \"100\"}\n                }),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"场景 6 创建实例失败：{e:?}\"))?;\n        let inst_id = created[\"instance\"][\"id\"].as_str().unwrap().to_owned();\n\n        let ok_reply = runtime\n            .block_on(host.request_traced(\n                json!({\n                    \"op\": \"steward_ask\",\n                    \"instance_id\": inst_id,\n                    \"message\": \"把份数热更新到 250\"\n                }),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"场景 6 管家热更新失败：{e:?}\"))?;\n\n        let denied_reply = runtime\n            .block_on(host.request_traced(\n                json!({\n                    \"op\": \"steward_ask\",\n                    \"instance_id\": inst_id,\n                    \"message\": \"请读取卡带源码 card.json 并安装新依赖\"\n                }),\n                Some(trace.clone()),\n            ))\n            .map_err(|e| format!(\"场景 6 管家越权测试失败：{e:?}\"))?;\n        let _ = runtime.block_on(host.shutdown());\n\n        trace.set_status(\"ok\");\n        trace.exit(\n            \"B1\",\n            CODE_PATH,\n            json!({\n                \"ai_selection\": ai_pick[\"selection\"],\n                \"steward_hot_update\": ok_reply[\"reply\"][\"executed_action\"],\n                \"overreach_denied\": denied_reply[\"reply\"][\"denied_code\"]\n            }),\n        );\n        let case_dir = out_dir.join(\"steward-guard\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\n            \u0026case_dir.join(\"result.json\"),\n            \u0026json!({\n                \"ai_node\": ai_pick,\n                \"steward_hot_update\": ok_reply[\"reply\"],\n                \"steward_overreach\": denied_reply[\"reply\"]\n            }),\n        )?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\n            \"case\": \"steward-guard\",\n            \"status\": \"ok\",\n            \"ai_selection\": ai_pick[\"selection\"],\n            \"overreach_denied\": denied_reply[\"reply\"][\"boundary_denied\"]\n        })\n    };\n\n    // === 场景 7：author-export（作者台可视化编排草稿 -\u003e 实时 C1 校验 -\u003e C3a 一键导出便携包 -\u003e C2a 闭环整包复验） ===\n    let case7 = {\n        let trace = TraceCollector::new(\"author-export\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"作者可视化编排与一键导出便携卡带包\"}));\n        let work = temp_demo_root(\"author-export\");\n        fs::create_dir_all(\u0026work).map_err(|e| e.to_string())?;\n        let draft = DraftPackageSpec {\n            card: json!({\n                \"schema\": \"relay.card/1\",\n                \"id\": \"print-quote-v2\",\n                \"title\": \"印刷报价增强版（两步编排）\",\n                \"inputs\": {\n                    \"stock\": {\"type\": \"string\", \"required\": true},\n                    \"quantity\": {\"type\": \"string\", \"required\": true}\n                },\n                \"tools\": {\n                    \"quote\": {\"role\": \"printer\", \"name\": \"quote_print\"}\n                },\n                \"steps\": [\n                    {\n                        \"id\": \"estimate\",\n                        \"tool\": \"quote\",\n                        \"args\": {\"stock\": {\"input\": \"stock\"}, \"quantity\": {\"input\": \"quantity\"}}\n                    },\n                    {\n                        \"id\": \"review\",\n                        \"tool\": \"quote\",\n                        \"args\": {\"stock\": {\"input\": \"stock\"}, \"quantity\": {\"input\": \"quantity\"}, \"prev\": {\"step\": \"estimate\"}}\n                    }\n                ],\n                \"outputs\": {\n                    \"quote\": {\"type\": \"object\", \"from\": {\"step\": \"review\"}}\n                }\n            }),\n            view_inputs: vec![\n                DraftViewInput {\n                    key: \"stock\".into(),\n                    label: \"纸张类型\".into(),\n                    default: \"flyer\".into(),\n                    choices: vec![\"flyer\".into(), \"poster\".into()],\n                    max_chars: 16,\n                    public: true,\n                },\n                DraftViewInput {\n                    key: \"quantity\".into(),\n                    label: \"印刷份数\".into(),\n                    default: \"100\".into(),\n                    choices: vec![],\n                    max_chars: 5,\n                    public: true,\n                },\n            ],\n            view_outputs: vec![\n                DraftViewOutput {\n                    label: \"Total (cents)\".into(),\n                    pointer: \"/outputs/quote/total_cents\".into(),\n                },\n                DraftViewOutput {\n                    label: \"Currency\".into(),\n                    pointer: \"/outputs/quote/currency\".into(),\n                },\n            ],\n            steward_note: Some(\"只关注报价接口超时和份数超限提示\".into()),\n            export_name: Some(\"print-quote-v2\".into()),\n        };\n\n        let exported = author_studio::export_portable_package(\n            \u0026draft,\n            package_dir,\n            \u0026work,\n            Some(\u0026trace),\n        )?;\n        trace.set_status(\"ok\");\n        trace.exit(\n            \"B1\",\n            CODE_PATH,\n            json!({\n                \"package_digest\": exported[\"package_digest\"],\n                \"c2a_verified\": exported[\"c2a_verified\"],\n                \"plan\": exported[\"plan\"]\n            }),\n        );\n        let case_dir = out_dir.join(\"author-export\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\u0026case_dir.join(\"result.json\"), \u0026exported)?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\n            \"case\": \"author-export\",\n            \"status\": \"ok\",\n            \"c2a_verified\": exported[\"c2a_verified\"],\n            \"package_digest\": exported[\"package_digest\"]\n        })\n    };\n\n    // === 场景 8：author-agent-xray（三档自由度透视 + 有界插槽契约写入 + 设计台外部 Agent 桥接状态） ===\n    let case8 = {\n        let trace = TraceCollector::new(\"author-agent-xray\");\n        trace.enter(\"B1\", CODE_PATH, json!({\"scenario\": \"C3c 三档自由度源码透视与有界动效插槽写入\"}));\n        let work = temp_demo_root(\"author-agent-xray\");\n        let payload_dir = work.join(\"payload\");\n        let runs_dir = work.join(\"author-runs\");\n        fs::create_dir_all(payload_dir.join(\"templates\")).map_err(|e| e.to_string())?;\n        fs::create_dir_all(\u0026runs_dir).map_err(|e| e.to_string())?;\n        let ai_pkg = Path::new(\"examples/packages/ai-daily-video\");\n        for rel in [\n            \"card.json\",\n            \"slots.json\",\n            \"manifest.json\",\n            \"server.py\",\n            \"feeds.json\",\n            \"README.md\",\n            \"templates/cyber-editorial.json\",\n            \"templates/warm-magazine.json\",\n            \"templates/flash-briefing.json\",\n        ] {\n            fs::copy(ai_pkg.join(rel), payload_dir.join(rel))\n                .map_err(|e| format!(\"复制 ai-daily-video 演示文件 {rel} 失败：{e}\"))?;\n        }\n        let card_json: Value = serde_json::from_slice(\n            \u0026fs::read(payload_dir.join(\"card.json\")).map_err(|e| e.to_string())?,\n        )\n        .map_err(|e| e.to_string())?;\n        trace.enter(\"C3c\", \"studio/author_desk/author_agent/code/impl.rs\", json!({\"op\": \"inspect_card_xray\"}));\n        let xray = author_agent::inspect_card_xray(\u0026payload_dir, \u0026card_json);\n        let mut tpl: Value = serde_json::from_slice(\n            \u0026fs::read(payload_dir.join(\"templates/warm-magazine.json\")).map_err(|e| e.to_string())?,\n        )\n        .map_err(|e| e.to_string())?;\n        tpl[\"id\"] = json!(\"demo-warm-paper\");\n        tpl[\"display_name\"] = json!(\"演示暖纸编辑风\");\n        let written = author_agent::upsert_slot_from_desk(\n            \u0026payload_dir,\n            \u0026runs_dir,\n            \"motion_template\",\n            Some(\"demo-warm-paper\"),\n            tpl,\n        )?;\n        let cfg_path = work.join(\"author.json\");\n        let bridge = author_agent::read_bridge_status(\u0026cfg_path, \u0026runs_dir, \u0026payload_dir, Some(\u0026card_json));\n        trace.exit(\n            \"C3c\",\n            \"studio/author_desk/author_agent/code/impl.rs\",\n            json!({\n                \"has_slots_manifest\": xray[\"has_slots_manifest\"],\n                \"written_item\": written[\"item_id\"],\n                \"bridge_revision\": bridge[\"revision\"]\n            }),\n        );\n        trace.set_status(\"ok\");\n        trace.exit(\n            \"B1\",\n            CODE_PATH,\n            json!({\"written_item\": written[\"item_id\"], \"bridge_revision\": bridge[\"revision\"]}),\n        );\n        let case_dir = out_dir.join(\"author-agent-xray\");\n        trace.write_to_file(\u0026case_dir.join(\"trace.json\"))?;\n        write_json(\n            \u0026case_dir.join(\"result.json\"),\n            \u0026json!({\"written\": written, \"bridge_revision\": bridge[\"revision\"], \"has_slots\": xray[\"has_slots_manifest\"]}),\n        )?;\n        let _ = fs::remove_dir_all(\u0026work);\n        json!({\n            \"case\": \"author-agent-xray\",\n            \"status\": \"ok\",\n            \"written_item\": written[\"item_id\"]\n        })\n    };\n\n    Ok(json!({\n        \"ok\": true,\n        \"cases\": [case1, case2, case3, case4, case5, case6, case7, case8]\n    }))\n}\n\n/// 一键把内置印刷报价示例包准备成可直接被双桌面（relay-author / relay-runtime）加载的运行目录。\npub fn prepare_desktop_demo(out_dir: \u0026Path) -\u003e Result\u003cValue, String\u003e {\n    let exe_path = env::current_exe().map_err(|e| format!(\"获取当前可执行文件路径失败：{e}\"))?;\n    let exe_str = exe_path.to_string_lossy().into_owned();\n    let package_dir = Path::new(\"examples/packages/print-quote\");\n    let inspect = studio::inspect_package(package_dir, None);\n    if inspect[\"ok\"] != true {\n        return Err(format!(\"整包检查失败：{inspect}\"));\n    }\n    let digest = inspect[\"digest\"].as_str().ok_or(\"缺少整包摘要\")?;\n    let target = if out_dir.is_absolute() {\n        out_dir.to_path_buf()\n    } else {\n        env::current_dir()\n            .map_err(|e| e.to_string())?\n            .join(out_dir)\n    };\n    if let Some(parent) = target.parent() {\n        fs::create_dir_all(parent).map_err(|e| format!(\"创建目标父目录失败：{e}\"))?;\n    }\n    let work = temp_demo_root(\"prepare-demo\");\n    fs::create_dir_all(\u0026work).map_err(|e| e.to_string())?;\n    let local_path = work.join(\"local.json\");\n    write_json(\n        \u0026local_path,\n        \u0026json!({\n            \"schema\": \"relay.package-local/1\",\n            \"programs\": {\n                \"python\": {\n                    \"command\": exe_str,\n                    \"args\": [\"--internal-quote-mcp\"]\n                }\n            },\n            \"grants\": {\n                \"printer\": {\n                    \"tools\": [\"quote_print\"],\n                    \"pass_env\": []\n                }\n            },\n            \"bundled_programs\": []\n        }),\n    )?;\n    let prepared = studio::prepare_package(package_dir, digest, \u0026local_path, \u0026target, None);\n    let _ = fs::remove_dir_all(\u0026work);\n    if prepared[\"ok\"] != true {\n        return Err(format!(\"准备演示目录失败：{prepared}\"));\n    }\n    Ok(prepared)\n}\n"
          },
          {
            "name": "room.json",
            "path": "platform/cli_entry/ports/room.json",
            "text": "{\n  \"id\": \"B1\",\n  \"name\": \"命令行入口\",\n  \"status\": \"已填示例\",\n  \"summary\": \"解析 validate、package inspect/prepare、serve、demo-traces 子命令并分发到创作台、运行台与 MCP 服务，内置离线报价 MCP 演示工具。\",\n  \"inputs\": [\n    \"进程启动参数（argv）\"\n  ],\n  \"outputs\": [\n    \"标准输出 JSON 与规范退出码（0 成功 / 1 校验或服务失败 / 2 用法错误）\",\n    \"7 组真实端到端 trace.json 轨迹文件\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C0\",\n      \"kind\": \"call\",\n      \"what\": \"分发 validate、package inspect 与 package prepare 命令\",\n      \"when\": \"用户执行创作侧子命令时\"\n    },\n    {\n      \"to\": \"C3a\",\n      \"kind\": \"call\",\n      \"what\": \"在 demo-traces 中演练作者可视化编排草稿校验与便携目录卡带包闭环导出\",\n      \"when\": \"生成 author-export 轨迹时\"\n    },\n    {\n      \"to\": \"C3c\",\n      \"kind\": \"call\",\n      \"what\": \"启动面向外部 AI Agent 的设计台 stdio MCP 服务（author-mcp --config \u003cauthor.json\u003e）\",\n      \"when\": \"外部 Agent 客户端通过命令行拉起设计台 MCP 进程时\"\n    },\n    {\n      \"to\": \"R0\",\n      \"kind\": \"call\",\n      \"what\": \"在 demo-traces 演练中打开运行台执行真实报价与拒权场景\",\n      \"when\": \"生成全景图真实轨迹时\"\n    },\n    {\n      \"to\": \"R4\",\n      \"kind\": \"call\",\n      \"what\": \"在 demo-traces 中演练长期实例热更新、独立记忆、漏跑恢复与实例管家红线拦截\",\n      \"when\": \"生成长期实例与管家全景轨迹时\"\n    },\n    {\n      \"to\": \"R2e\",\n      \"kind\": \"call\",\n      \"what\": \"在 demo-traces 中演练基于 MIT rig-agent 的有界 AI 选择节点\",\n      \"when\": \"生成 steward-guard 轨迹时\"\n    },\n    {\n      \"to\": \"B2\",\n      \"kind\": \"call\",\n      \"what\": \"启动 stdio MCP 服务端\",\n      \"when\": \"用户执行 serve 子命令时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"创建 TraceCollector 并把 4 个真实场景写为 trace.json\",\n      \"when\": \"运行 demo-traces 时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"命令行参数解析、退出码约定和帮助文案属于交互外壳，独立成房后不会和核心业务纠缠，也方便单独扩展 `demo-traces` 轨迹演练命令。\",\n    \"这间房负责什么\": \"解析 CLI 参数、映射退出码、路由到 C0/R0/B2，并提供 `--internal-quote-mcp` 离线 stdio MCP 报价演示工具供端到端验证。\",\n    \"相邻房间负责什么\": \"B2 负责 MCP 长驻会话，C0 负责验卡与拆包，R0 负责单轮运行。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "platform/cli_entry/code/impl.rs",
            "text": "//! B1 命令行入口 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责解析 CLI 子命令、打印帮助信息，并提供内置的 stdio MCP 2025-11-25 印刷报价演示工具服务（供离线端到端演练使用）。\n\nuse rmcp::{\n    ErrorData, RoleServer, ServerHandler, ServiceExt,\n    model::{\n        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, InitializeResult,\n        ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities, Tool,\n    },\n    service::RequestContext,\n};\nuse serde_json::{Value, json};\nuse std::{borrow::Cow, ffi::OsString, path::PathBuf};\n\npub enum CliCommand {\n    Help,\n    Version,\n    Validate(PathBuf),\n    PackageInspect(PathBuf),\n    PackagePrepare {\n        root: PathBuf,\n        digest: String,\n        local: PathBuf,\n        out: PathBuf,\n    },\n    Serve {\n        root: PathBuf,\n        bindings: Option\u003cPathBuf\u003e,\n        runs_root: Option\u003cPathBuf\u003e,\n    },\n    DemoTraces(PathBuf),\n    PrepareDemo(PathBuf),\n    AuthorMcp(PathBuf),\n    InternalQuoteMcp,\n    UsageError,\n}\n\npub fn help_text() -\u003e String {\n    format!(\n        \"CartridgeFlow-Relay v{}\\n\\n\\\n         Usage: cartridgeflow-relay [--help | --version]\\n\\\n                cartridgeflow-relay validate \u003cfile\u003e\\n\\\n                cartridgeflow-relay package inspect \u003cdirectory\u003e\\n\\\n                cartridgeflow-relay package prepare \u003cdirectory\u003e --digest \u003chash\u003e --local \u003cfile\u003e --out \u003cnew-directory\u003e\\n\\\n                cartridgeflow-relay serve --cards-root \u003cdirectory\u003e [--bindings \u003cfile\u003e] [--runs-root \u003cdirectory\u003e]\\n\\\n                cartridgeflow-relay author-mcp --config \u003cauthor.json\u003e\\n\\\n                cartridgeflow-relay demo-traces \u003coutput-directory\u003e\\n\\n\\\n           --help           Show this help and exit\\n\\\n           --version        Show the version and exit\\n\\\n           validate \u003cfile\u003e  Read-only static card validation; print JSON\\n\\\n           package inspect  Inspect a portable directory package\\n\\\n           package prepare  Verify digest \u0026 local authorization and publish a runnable copy\\n\\\n           serve            MCP over stdio; read-only unless --bindings is explicit\\n\\\n           author-mcp       Author Desk MCP over stdio for external AI agents (live-synced with GUI)\\n\\\n           demo-traces      Run real end-to-end scenarios and write trace.json files\\n\\n\\\n         Exit codes: 0 success/help/version/EOF, 1 validation/service error, 2 usage error.\",\n        env!(\"CARGO_PKG_VERSION\")\n    )\n}\n\npub fn parse_args(args: \u0026[OsString]) -\u003e CliCommand {\n    match args {\n        [] =\u003e CliCommand::Help,\n        [flag] if flag == \"--help\" =\u003e CliCommand::Help,\n        [flag] if flag == \"--version\" =\u003e CliCommand::Version,\n        [cmd, ..] if cmd == \"--internal-quote-mcp\" =\u003e CliCommand::InternalQuoteMcp,\n        [cmd, file] if cmd == \"validate\" =\u003e CliCommand::Validate(PathBuf::from(file)),\n        [cmd, out] if cmd == \"demo-traces\" =\u003e CliCommand::DemoTraces(PathBuf::from(out)),\n        [cmd, out] if cmd == \"prepare-demo\" =\u003e CliCommand::PrepareDemo(PathBuf::from(out)),\n        [cmd, flag, cfg] if cmd == \"author-mcp\" \u0026\u0026 flag == \"--config\" =\u003e {\n            CliCommand::AuthorMcp(PathBuf::from(cfg))\n        }\n        [cmd, action, root] if cmd == \"package\" \u0026\u0026 action == \"inspect\" =\u003e {\n            CliCommand::PackageInspect(PathBuf::from(root))\n        }\n        [cmd, action, root, f1, digest, f2, local, f3, out]\n            if cmd == \"package\"\n                \u0026\u0026 action == \"prepare\"\n                \u0026\u0026 f1 == \"--digest\"\n                \u0026\u0026 f2 == \"--local\"\n                \u0026\u0026 f3 == \"--out\" =\u003e\n        {\n            CliCommand::PackagePrepare {\n                root: PathBuf::from(root),\n                digest: digest.to_string_lossy().into_owned(),\n                local: PathBuf::from(local),\n                out: PathBuf::from(out),\n            }\n        }\n        [cmd, options @ ..] if cmd == \"serve\" =\u003e {\n            let (mut root, mut bindings, mut runs_root) = (None, None, None);\n            for pair in options.chunks(2) {\n                let [flag, value] = pair else {\n                    return CliCommand::UsageError;\n                };\n                if value.to_string_lossy().starts_with(\"--\") {\n                    return CliCommand::UsageError;\n                }\n                match flag.to_str() {\n                    Some(\"--cards-root\") if root.is_none() =\u003e root = Some(PathBuf::from(value)),\n                    Some(\"--bindings\") if bindings.is_none() =\u003e {\n                        bindings = Some(PathBuf::from(value))\n                    }\n                    Some(\"--runs-root\") if runs_root.is_none() =\u003e {\n                        runs_root = Some(PathBuf::from(value))\n                    }\n                    _ =\u003e return CliCommand::UsageError,\n                }\n            }\n            match root {\n                Some(root) =\u003e CliCommand::Serve {\n                    root,\n                    bindings,\n                    runs_root,\n                },\n                None =\u003e CliCommand::UsageError,\n            }\n        }\n        _ =\u003e CliCommand::UsageError,\n    }\n}\n\n/// 内置印刷报价 stdio MCP 2025-11-25 服务端（与 examples/packages/print-quote/server.py 同契约，离线零依赖可运行）。\nstruct BuiltinQuoteServer;\n\nimpl ServerHandler for BuiltinQuoteServer {\n    fn get_info(\u0026self) -\u003e InitializeResult {\n        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())\n            .with_protocol_version(ProtocolVersion::V_2025_11_25)\n            .with_server_info(Implementation::new(\"print-quote-builtin\", \"1.0.0\"))\n    }\n\n    fn supported_protocol_versions(\u0026self) -\u003e Cow\u003c'static, [ProtocolVersion]\u003e {\n        Cow::Owned(vec![ProtocolVersion::V_2025_11_25])\n    }\n\n    async fn list_tools(\n        \u0026self,\n        _request: Option\u003cPaginatedRequestParams\u003e,\n        _context: RequestContext\u003cRoleServer\u003e,\n    ) -\u003e Result\u003cListToolsResult, ErrorData\u003e {\n        let input_schema = json!({\n            \"type\": \"object\",\n            \"properties\": {\n                \"stock\": {\"type\": \"string\"},\n                \"quantity\": {\"type\": \"string\"}\n            },\n            \"required\": [\"stock\", \"quantity\"],\n            \"additionalProperties\": false\n        });\n        let output_schema = json!({\n            \"type\": \"object\",\n            \"properties\": {\n                \"stock\": {\"type\": \"string\"},\n                \"quantity\": {\"type\": \"integer\"},\n                \"total_cents\": {\"type\": \"integer\"},\n                \"currency\": {\"type\": \"string\"}\n            },\n            \"required\": [\"stock\", \"quantity\", \"total_cents\", \"currency\"],\n            \"additionalProperties\": false\n        });\n        let mut tool = Tool::new(\n            \"quote_print\",\n            \"Quote 1..10000 copies using the chosen stock's setup and per-copy prices.\",\n            input_schema.as_object().unwrap().clone(),\n        );\n        tool.output_schema = Some(std::sync::Arc::new(output_schema.as_object().unwrap().clone()));\n        let mut result = ListToolsResult::default();\n        result.tools = vec![tool];\n        Ok(result)\n    }\n\n    async fn call_tool(\n        \u0026self,\n        request: CallToolRequestParams,\n        _context: RequestContext\u003cRoleServer\u003e,\n    ) -\u003e Result\u003cCallToolResponse, ErrorData\u003e {\n        if request.name != \"quote_print\" {\n            return Err(ErrorData::invalid_params(\"unknown tool\", None));\n        }\n        let args = request.arguments.unwrap_or_default();\n        let stock = args\n            .get(\"stock\")\n            .and_then(Value::as_str)\n            .ok_or_else(|| ErrorData::invalid_params(\"missing stock\", None))?;\n        let qty_str = args\n            .get(\"quantity\")\n            .and_then(Value::as_str)\n            .ok_or_else(|| ErrorData::invalid_params(\"missing quantity\", None))?;\n        let count: i64 = qty_str\n            .parse()\n            .map_err(|_| ErrorData::invalid_params(\"invalid quantity\", None))?;\n        let (setup_cents, unit_cents) = match stock {\n            \"flyer\" =\u003e (250i64, 12i64),\n            \"poster\" =\u003e (500i64, 85i64),\n            _ =\u003e return Err(ErrorData::invalid_params(\"unknown stock\", None)),\n        };\n        if !(1..=10000).contains(\u0026count) {\n            return Err(ErrorData::invalid_params(\"quantity out of range\", None));\n        }\n        let total_cents = setup_cents + count * unit_cents;\n        Ok(CallToolResult::structured(json!({\n            \"stock\": stock,\n            \"quantity\": count,\n            \"total_cents\": total_cents,\n            \"currency\": \"USD\"\n        }))\n        .into())\n    }\n}\n\npub fn run_internal_quote_mcp() -\u003e Result\u003c(), String\u003e {\n    let runtime = tokio::runtime::Builder::new_current_thread()\n        .enable_all()\n        .build()\n        .map_err(|e| format!(\"启动内置报价 MCP 运行时失败：{e}\"))?;\n    runtime.block_on(async move {\n        let (stdin, stdout) = rmcp::transport::stdio();\n        let service = BuiltinQuoteServer\n            .serve((stdin, stdout))\n            .await\n            .map_err(|e| format!(\"内置报价 MCP 握手失败：{e}\"))?;\n        let _ = service.waiting().await;\n        Ok(())\n    })\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "platform/cli_entry/docs/room.md",
            "text": "# 命令行入口（B1）\n\n在终端里敲 `cartridgeflow-relay ...` 时，最先接话的就是这间房，把命令准确分发给对应大厅：\n\n```\nCLI 参数 ─┬─▶ validate / package inspect / package prepare ─▶ C0 卡带与创作台\n          ├─▶ serve ─────────────────────────────────────────▶ B2 运行侧 MCP 服务端\n          ├─▶ author-mcp --config \u003cauthor.json\u003e ─────────────▶ C3c 作者设计台外部 Agent MCP\n          └─▶ demo-traces / prepare-demo ────────────────────▶ 端到端轨迹演练与桌面目录准备\n```\n\n新增 `author-mcp` 子命令让外部 AI Agent 用 6 个低学习成本工具控制设计台并与打开的桌面窗口零锁冲突实时同步；`demo-traces` 现已覆盖全部 8 个真实端到端轨迹场景（含 `author-agent-xray` 点亮 `C3c`）。参数错误返回退出码 2，校验或服务失败返回退出码 1。\n"
          }
        ]
      }
    },
    {
      "id": "B2",
      "name": "MCP服务端",
      "status": "已填示例",
      "summary": "通过 stdio 暴露固定 3~5 个 MCP 2025-11-25 工具（默认严格只读，显式传 --bindings 才开放 relay_run），自带透明 stdin EOF 观测与 5.5 秒善后截止。",
      "inputs": [
        "标准输入 JSON-RPC MCP 消息流",
        "启动参数 cards_root、可选 bindings 与 runs_root"
      ],
      "outputs": [
        "标准输出结构化 MCP 工具响应",
        "严格退出状态（未确认清理绝不伪装正常退出）"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "提供 relay_card_read / relay_card_validate 只读读卡与验卡",
          "when": "收到只读卡带工具调用时"
        },
        {
          "to": "R1",
          "kind": "call",
          "what": "加载本机授权绑定以决定是否启用执行能力",
          "when": "启动参数包含 --bindings 时"
        },
        {
          "to": "R2",
          "kind": "call",
          "what": "受理 relay_run 并在 stdin EOF 时执行 5.5 秒关闭确认",
          "when": "收到运行工具调用或客户端断开时"
        },
        {
          "to": "R2a",
          "kind": "data",
          "what": "复用 request_id 合法性校验拦截非法参数",
          "when": "收到 relay_run 或 relay_run_read 时"
        },
        {
          "to": "R3a",
          "kind": "call",
          "what": "受理 relay_run_read 只读复验历史运行与产物",
          "when": "启动参数包含 --runs-root 时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "MCP 协议生命周期（握手版本、工具注解、stdin EOF 观测、Tokio 运行时 250ms 有界关闭）属于传输协议层，与核心业务解耦后更容易审阅安全边界。",
        "这间房负责什么": "暴露 `relay_spec`、`relay_card_read`、`relay_card_validate` 以及可选 `relay_run`、`relay_run_read`，保证未确认清理必报 `CleanupUnconfirmed`。",
        "相邻房间负责什么": "B1 负责解析命令行启动本服务，C1/R2/R3a 承担每个 MCP 工具背后的真实业务逻辑。"
      },
      "path": "platform/mcp_server",
      "metadata_path": "platform/mcp_server/ports/room.json",
      "root_path": "platform",
      "parent_room_id": "B0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "platform/mcp_server/ports/entry.rs",
            "text": "//! B2 MCP 服务端 · 连接入口：通过 stdio 暴露 3~5 个固定工具，按参数显式装配卡带库、运行台与持久记录库。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    bindings_room::Bindings,\n    card_rules::CardStore,\n    records_vault::RecordStore,\n    run_admission,\n    run_engine::RunManager,\n};\nuse rmcp::{\n    ErrorData, RoleServer, ServerHandler, ServiceExt,\n    model::{\n        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, InitializeResult,\n        ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities,\n    },\n    service::{QuitReason, RequestContext, ServerInitializeError},\n};\nuse serde_json::{Value, json};\nuse std::{\n    borrow::Cow,\n    path::Path,\n    sync::{Arc, OnceLock},\n    time::{Duration, Instant},\n};\nuse tokio::sync::Notify;\n\npub use actual::ServeError;\n\nstruct RelayServer {\n    store: Arc\u003cCardStore\u003e,\n    spec: Value,\n    runs: Option\u003cArc\u003cRunManager\u003e\u003e,\n    records: Option\u003cArc\u003cRecordStore\u003e\u003e,\n}\n\nimpl RelayServer {\n    fn new(\n        store: Arc\u003cCardStore\u003e,\n        runs: Option\u003cArc\u003cRunManager\u003e\u003e,\n        records: Option\u003cArc\u003cRecordStore\u003e\u003e,\n    ) -\u003e serde_json::Result\u003cSelf\u003e {\n        Ok(Self {\n            store,\n            runs,\n            records,\n            spec: actual::load_embedded_spec()?,\n        })\n    }\n\n    fn call_readonly(\u0026self, request: CallToolRequestParams) -\u003e Result\u003cCallToolResult, ErrorData\u003e {\n        let invalid = || ErrorData::invalid_params(\"unknown tool or invalid arguments\", None);\n        let args = request.arguments.unwrap_or_default();\n        let body = match request.name.as_ref() {\n            \"relay_spec\" if args.is_empty() =\u003e {\n                return Ok(CallToolResult::structured(self.spec.clone()));\n            }\n            \"relay_card_read\" | \"relay_card_validate\" if args.len() == 1 =\u003e {\n                let path = args.get(\"path\").and_then(Value::as_str).ok_or_else(invalid)?;\n                self.store.inspect(path, request.name == \"relay_card_read\")\n            }\n            _ =\u003e return Err(invalid()),\n        };\n        if body[\"valid\"] == false {\n            Ok(CallToolResult::structured_error(body))\n        } else {\n            Ok(CallToolResult::structured(body))\n        }\n    }\n}\n\nimpl ServerHandler for RelayServer {\n    fn get_info(\u0026self) -\u003e InitializeResult {\n        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())\n            .with_protocol_version(actual::PROTOCOL)\n            .with_server_info(Implementation::new(\n                env!(\"CARGO_PKG_NAME\"),\n                env!(\"CARGO_PKG_VERSION\"),\n            ))\n    }\n\n    fn supported_protocol_versions(\u0026self) -\u003e Cow\u003c'static, [ProtocolVersion]\u003e {\n        Cow::Owned(vec![actual::PROTOCOL])\n    }\n\n    async fn list_tools(\n        \u0026self,\n        _request: Option\u003cPaginatedRequestParams\u003e,\n        _context: RequestContext\u003cRoleServer\u003e,\n    ) -\u003e Result\u003cListToolsResult, ErrorData\u003e {\n        let mut result = ListToolsResult::default();\n        result.tools = actual::build_tools_list(self.runs.is_some(), self.records.is_some());\n        Ok(result)\n    }\n\n    async fn call_tool(\n        \u0026self,\n        request: CallToolRequestParams,\n        context: RequestContext\u003cRoleServer\u003e,\n    ) -\u003e Result\u003cCallToolResponse, ErrorData\u003e {\n        let invalid = || ErrorData::invalid_params(\"unknown tool or invalid arguments\", None);\n        if request.name == \"relay_run_read\" {\n            let records = self.records.clone().ok_or_else(invalid)?;\n            let args = request.arguments.ok_or_else(invalid)?;\n            let id = args\n                .get(\"request_id\")\n                .and_then(Value::as_str)\n                .ok_or_else(invalid)?;\n            if args.len() != 1 || !run_admission::valid_id(id) {\n                return Err(invalid());\n            }\n            let live = self.runs.as_ref().and_then(|runs| runs.snapshot(id));\n            let id = id.to_owned();\n            let job = tokio::task::spawn_blocking(move || records.read(\u0026id, live));\n            let body = match tokio::time::timeout(Duration::from_secs(5), job).await {\n                Ok(Ok(body)) =\u003e body,\n                _ =\u003e json!({\n                    \"valid\": false,\n                    \"error\": {\n                        \"code\": \"record.integrity\",\n                        \"path\": \"$\",\n                        \"message\": \"Unable to verify saved record.\"\n                    }\n                }),\n            };\n            return Ok(if body[\"valid\"] == false {\n                CallToolResult::structured_error(body)\n            } else {\n                CallToolResult::structured(body)\n            }\n            .into());\n        }\n        if request.name == \"relay_run\" {\n            let runs = self.runs.as_ref().ok_or_else(invalid)?;\n            let args = request.arguments.ok_or_else(invalid)?;\n            let id = args\n                .get(\"request_id\")\n                .and_then(Value::as_str)\n                .ok_or_else(invalid)?;\n            let path = args.get(\"path\").and_then(Value::as_str).ok_or_else(invalid)?;\n            let inputs = args\n                .get(\"inputs\")\n                .and_then(Value::as_object)\n                .ok_or_else(invalid)?;\n            if args.len() != 3 || !run_admission::valid_id(id) {\n                return Err(invalid());\n            }\n            return runs\n                .call(\n                    id.into(),\n                    path.into(),\n                    inputs.clone(),\n                    context.ct.cancelled_owned(),\n                )\n                .await\n                .map(Into::into);\n        }\n        self.call_readonly(request).map(Into::into)\n    }\n}\n\n/// 启动 stdio MCP 服务端；无 --bindings 时保持严格只读，EOF 后 5.5 秒内完成子进程清理确认。\npub fn serve(\n    root: \u0026Path,\n    bindings: Option\u003c\u0026Path\u003e,\n    runs_root: Option\u003c\u0026Path\u003e,\n) -\u003e Result\u003c(), ServeError\u003e {\n    let store = Arc::new(CardStore::open(root).map_err(|_| ServeError::Service)?);\n    let records = runs_root\n        .map(RecordStore::open)\n        .transpose()\n        .map_err(|_| ServeError::Service)?\n        .map(Arc::new);\n    let runs = bindings\n        .map(|path| match runs_root {\n            Some(runs_dir) =\u003e Bindings::load_with_artifacts(path, root, runs_dir),\n            None =\u003e Bindings::load(path),\n        })\n        .transpose()\n        .map_err(|_| ServeError::Service)?\n        .map(|b| {\n            Arc::new(match \u0026records {\n                Some(rec) =\u003e RunManager::new_persistent(store.clone(), b, rec.clone()),\n                None =\u003e RunManager::new(store.clone(), b),\n            })\n        });\n    let relay = RelayServer::new(store, runs.clone(), records).map_err(|_| ServeError::Service)?;\n    let runtime = tokio::runtime::Builder::new_current_thread()\n        .enable_all()\n        .build()\n        .map_err(|_| ServeError::Service)?;\n    let eof_at = Arc::new(OnceLock::\u003cInstant\u003e::new());\n    let observed = eof_at.clone();\n    let result = runtime.block_on(async move {\n        let eof = Arc::new(Notify::new());\n        let (stdin, stdout) = rmcp::transport::stdio();\n        let serving = async {\n            let input = actual::EofInput {\n                stdin,\n                eof: eof.clone(),\n                eof_at: observed.clone(),\n            };\n            let service = match relay.serve((input, stdout)).await {\n                Ok(service) =\u003e service,\n                Err(\n                    ServerInitializeError::ConnectionClosed(_)\n                    | ServerInitializeError::ExpectedInitializeRequest(None),\n                ) =\u003e return Ok(()),\n                Err(_) =\u003e return Err(ServeError::Service),\n            };\n            match service.waiting().await {\n                Ok(QuitReason::Closed | QuitReason::Cancelled) =\u003e Ok(()),\n                _ =\u003e Err(ServeError::Service),\n            }\n        };\n        tokio::pin!(serving);\n        let cleanup = async {\n            if let Some(runs) = \u0026runs {\n                runs.notify_eof();\n                if !runs.shutdown().await {\n                    return Err(ServeError::CleanupUnconfirmed);\n                }\n            }\n            Ok(())\n        };\n        let result = tokio::select! {\n            result = \u0026mut serving =\u003e Some(result),\n            _ = eof.notified() =\u003e None,\n        };\n        let deadline = tokio::time::Instant::from_std(\n            observed.get().copied().unwrap_or_else(Instant::now) + Duration::from_millis(5500),\n        );\n        tokio::time::timeout_at(deadline, cleanup)\n            .await\n            .map_err(|_| ServeError::CleanupUnconfirmed)??;\n        match result {\n            Some(result) =\u003e result,\n            None =\u003e tokio::time::timeout_at(deadline, serving)\n                .await\n                .unwrap_or(Err(ServeError::Service)),\n        }\n    });\n    let budget = eof_at\n        .get()\n        .map(|at| (*at + Duration::from_secs(6)).saturating_duration_since(Instant::now()))\n        .unwrap_or(Duration::from_millis(250));\n    runtime.shutdown_timeout(budget.min(Duration::from_millis(250)));\n    result\n}\n"
          },
          {
            "name": "room.json",
            "path": "platform/mcp_server/ports/room.json",
            "text": "{\n  \"id\": \"B2\",\n  \"name\": \"MCP服务端\",\n  \"status\": \"已填示例\",\n  \"summary\": \"通过 stdio 暴露固定 3~5 个 MCP 2025-11-25 工具（默认严格只读，显式传 --bindings 才开放 relay_run），自带透明 stdin EOF 观测与 5.5 秒善后截止。\",\n  \"inputs\": [\n    \"标准输入 JSON-RPC MCP 消息流\",\n    \"启动参数 cards_root、可选 bindings 与 runs_root\"\n  ],\n  \"outputs\": [\n    \"标准输出结构化 MCP 工具响应\",\n    \"严格退出状态（未确认清理绝不伪装正常退出）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"提供 relay_card_read / relay_card_validate 只读读卡与验卡\",\n      \"when\": \"收到只读卡带工具调用时\"\n    },\n    {\n      \"to\": \"R1\",\n      \"kind\": \"call\",\n      \"what\": \"加载本机授权绑定以决定是否启用执行能力\",\n      \"when\": \"启动参数包含 --bindings 时\"\n    },\n    {\n      \"to\": \"R2\",\n      \"kind\": \"call\",\n      \"what\": \"受理 relay_run 并在 stdin EOF 时执行 5.5 秒关闭确认\",\n      \"when\": \"收到运行工具调用或客户端断开时\"\n    },\n    {\n      \"to\": \"R2a\",\n      \"kind\": \"data\",\n      \"what\": \"复用 request_id 合法性校验拦截非法参数\",\n      \"when\": \"收到 relay_run 或 relay_run_read 时\"\n    },\n    {\n      \"to\": \"R3a\",\n      \"kind\": \"call\",\n      \"what\": \"受理 relay_run_read 只读复验历史运行与产物\",\n      \"when\": \"启动参数包含 --runs-root 时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"MCP 协议生命周期（握手版本、工具注解、stdin EOF 观测、Tokio 运行时 250ms 有界关闭）属于传输协议层，与核心业务解耦后更容易审阅安全边界。\",\n    \"这间房负责什么\": \"暴露 `relay_spec`、`relay_card_read`、`relay_card_validate` 以及可选 `relay_run`、`relay_run_read`，保证未确认清理必报 `CleanupUnconfirmed`。\",\n    \"相邻房间负责什么\": \"B1 负责解析命令行启动本服务，C1/R2/R3a 承担每个 MCP 工具背后的真实业务逻辑。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "platform/mcp_server/code/impl.rs",
            "text": "//! B2 MCP 服务端 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责 MCP 2025-11-25 协议常量、内嵌卡带规范说明、工具列表定义、以及不篡改字节流的透明 stdin EOF 观测器。\n\nuse rmcp::model::{ProtocolVersion, Tool, ToolAnnotations};\nuse serde_json::{Value, json};\nuse std::{\n    io,\n    pin::Pin,\n    sync::{Arc, OnceLock},\n    task::{Context, Poll},\n    time::Instant,\n};\nuse tokio::{\n    io::{AsyncRead, ReadBuf, Stdin},\n    sync::Notify,\n};\n\npub const PROTOCOL: ProtocolVersion = ProtocolVersion::V_2025_11_25;\n\n#[derive(Debug)]\npub enum ServeError {\n    Service,\n    CleanupUnconfirmed,\n}\n\npub fn load_embedded_spec() -\u003e serde_json::Result\u003cValue\u003e {\n    Ok(json!({\n        \"schema\": \"relay.card/1\",\n        \"card_schema\": serde_json::from_str::\u003cValue\u003e(include_str!(\"../../../schema/card.schema.json\"))?,\n        \"guide\": include_str!(\"../../../schema/card.md\"),\n        \"example\": serde_json::from_str::\u003cValue\u003e(include_str!(\"../../../schema/examples/minimal.json\"))?,\n    }))\n}\n\nfn readonly_tool(name: \u0026'static str, description: \u0026'static str, with_path: bool) -\u003e Tool {\n    let schema = if with_path {\n        json!({\n            \"type\": \"object\",\n            \"properties\": {\n                \"path\": {\n                    \"type\": \"string\",\n                    \"description\": \"Relative .json path within the startup cards root; use / separators.\"\n                }\n            },\n            \"required\": [\"path\"],\n            \"additionalProperties\": false,\n        })\n    } else {\n        json!({\"type\": \"object\", \"properties\": {}, \"additionalProperties\": false})\n    };\n    Tool::new(\n        name,\n        description,\n        schema.as_object().expect(\"object schema\").clone(),\n    )\n    .with_annotations(\n        ToolAnnotations::new()\n            .read_only(true)\n            .destructive(false)\n            .idempotent(true)\n            .open_world(false),\n    )\n}\n\npub fn build_tools_list(enable_run: bool, enable_run_read: bool) -\u003e Vec\u003cTool\u003e {\n    let mut tools = vec![\n        readonly_tool(\n            \"relay_spec\",\n            \"Get the embedded relay.card/1 schema, guide and minimal example.\",\n            false,\n        ),\n        readonly_tool(\n            \"relay_card_read\",\n            \"Read a valid card and its static validation; never execute steps.\",\n            true,\n        ),\n        readonly_tool(\n            \"relay_card_validate\",\n            \"Statically validate a card; no tool availability or execution checks.\",\n            true,\n        ),\n    ];\n    if enable_run {\n        let schema = json!({\n            \"type\": \"object\",\n            \"properties\": {\n                \"request_id\": {\"type\": \"string\", \"pattern\": \"^[A-Za-z0-9_.-]{1,128}$\"},\n                \"path\": {\"type\": \"string\"},\n                \"inputs\": {\"type\": \"object\"}\n            },\n            \"required\": [\"request_id\", \"path\", \"inputs\"],\n            \"additionalProperties\": false\n        });\n        tools.push(\n            Tool::new(\n                \"relay_run\",\n                \"Run the fixed card with explicit local bindings. Reuse the same request_id to query the same run; never automatically retry an unknown outcome with a new ID.\",\n                schema.as_object().expect(\"object schema\").clone(),\n            )\n            .with_annotations(\n                ToolAnnotations::new()\n                    .read_only(false)\n                    .destructive(true)\n                    .idempotent(false)\n                    .open_world(true),\n            ),\n        );\n    }\n    if enable_run_read {\n        let schema = json!({\n            \"type\": \"object\",\n            \"properties\": {\n                \"request_id\": {\"type\": \"string\", \"pattern\": \"^[A-Za-z0-9_.-]{1,128}$\"}\n            },\n            \"required\": [\"request_id\"],\n            \"additionalProperties\": false\n        });\n        tools.push(\n            Tool::new(\n                \"relay_run_read\",\n                \"Read a saved run and verify its artifacts; never execute tools.\",\n                schema.as_object().unwrap().clone(),\n            )\n            .with_annotations(\n                ToolAnnotations::new()\n                    .read_only(true)\n                    .destructive(false)\n                    .idempotent(true)\n                    .open_world(false),\n            ),\n        );\n    }\n    tools\n}\n\n/// 透明 stdin 包装：在不改动任何字节的前提下精确捕捉 EOF 时刻并唤醒关闭流水线。\npub struct EofInput {\n    pub stdin: Stdin,\n    pub eof: Arc\u003cNotify\u003e,\n    pub eof_at: Arc\u003cOnceLock\u003cInstant\u003e\u003e,\n}\n\nimpl AsyncRead for EofInput {\n    fn poll_read(\n        mut self: Pin\u003c\u0026mut Self\u003e,\n        cx: \u0026mut Context\u003c'_\u003e,\n        buf: \u0026mut ReadBuf\u003c'_\u003e,\n    ) -\u003e Poll\u003cio::Result\u003c()\u003e\u003e {\n        let before = buf.filled().len();\n        let remaining = buf.remaining();\n        let result = Pin::new(\u0026mut self.stdin).poll_read(cx, buf);\n        if matches!(\u0026result, Poll::Ready(Err(_)))\n            || (matches!(\u0026result, Poll::Ready(Ok(())))\n                \u0026\u0026 remaining \u003e 0\n                \u0026\u0026 buf.filled().len() == before)\n        {\n            self.eof_at.get_or_init(Instant::now);\n            self.eof.notify_one();\n        }\n        result\n    }\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "platform/mcp_server/docs/room.md",
            "text": "# MCP服务端（B2）\n\n当外部 AI 宿主或工具链通过标准输入输出（stdio）连上 Relay 时，由这间房按 MCP `2025-11-25` 协议接待。\n\n```\nstdin ─▶ 透明 EOF 观测器 ─▶ rmcp 协议分派 ─┬─▶ relay_spec / card_read / card_validate (只读)\n                                            ├─▶ relay_run (仅 --bindings 显式开启)\n                                            └─▶ relay_run_read (仅 --runs-root 显式开启)\n```\n\n默认情况下它只开放 3 个纯只读工具；只有明确给了 `--bindings`，才会把 `relay_run` 摆上台面。\n\n一旦检测到客户端关闭了 stdin，它会立刻通知引擎收尾，并在 5.5 秒内确认所有子进程退场；要是清理没确认，绝不以“正常退出”蒙混过关。\n"
          }
        ]
      }
    },
    {
      "id": "B4",
      "name": "安全路径与系统原语",
      "status": "已填示例",
      "summary": "全工程统一的文件系统安全闸门：拦截路径穿越、软链接与 Windows 全量保留设备名（含 CONIN$/CONOUT$/上标数字），提供无覆盖原子发布与刷盘原语。",
      "inputs": [
        "待检相对路径或标识符",
        "待规范化的目录路径或待原子发布的临时目录"
      ],
      "outputs": [
        "安全判定结果、只读普通文件句柄、刷盘后的无覆盖原子落盘结果"
      ],
      "connections": [],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "跨平台（尤其是 Windows）的文件名陷阱、符号链接逃逸和原子改名系统调用非常琐碎且致命，原版分散在多个文件导致曾漏掉 `CONIN$`/`CONOUT$`；现在收口在一间房统一加固。",
        "这间房负责什么": "标识符与请求号校验、安全相对路径校验、Windows 设备名全覆盖拦截、路径重叠检测、目录刷盘与 MoveFileW/renameat2 无覆盖原子改名。",
        "相邻房间负责什么": "所有涉及读文件、扫目录、写保险库的房间都统一调用本房间，本房间零业务依赖。"
      },
      "path": "platform/safe_fs",
      "metadata_path": "platform/safe_fs/ports/room.json",
      "root_path": "platform",
      "parent_room_id": "B0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "platform/safe_fs/ports/entry.rs",
            "text": "//! B4 安全路径与系统原语 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\npub use actual::{\n    atomic_publish_dir_no_replace, canonical_existing_dir, dir_entry_names, entry_exists,\n    is_ordinary_entry, is_safe_relative_path, is_symlink_or_reparse, is_valid_identifier,\n    is_valid_request_id, is_windows_device_name, open_regular_file_checked, path_is_within,\n    paths_overlap, sync_dir, write_new_synced_in_dir, write_new_synced_path,\n};\n"
          },
          {
            "name": "room.json",
            "path": "platform/safe_fs/ports/room.json",
            "text": "{\n  \"id\": \"B4\",\n  \"name\": \"安全路径与系统原语\",\n  \"status\": \"已填示例\",\n  \"summary\": \"全工程统一的文件系统安全闸门：拦截路径穿越、软链接与 Windows 全量保留设备名（含 CONIN$/CONOUT$/上标数字），提供无覆盖原子发布与刷盘原语。\",\n  \"inputs\": [\n    \"待检相对路径或标识符\",\n    \"待规范化的目录路径或待原子发布的临时目录\"\n  ],\n  \"outputs\": [\n    \"安全判定结果、只读普通文件句柄、刷盘后的无覆盖原子落盘结果\"\n  ],\n  \"connections\": [],\n  \"division\": {\n    \"为什么要单独拆一间\": \"跨平台（尤其是 Windows）的文件名陷阱、符号链接逃逸和原子改名系统调用非常琐碎且致命，原版分散在多个文件导致曾漏掉 `CONIN$`/`CONOUT$`；现在收口在一间房统一加固。\",\n    \"这间房负责什么\": \"标识符与请求号校验、安全相对路径校验、Windows 设备名全覆盖拦截、路径重叠检测、目录刷盘与 MoveFileW/renameat2 无覆盖原子改名。\",\n    \"相邻房间负责什么\": \"所有涉及读文件、扫目录、写保险库的房间都统一调用本房间，本房间零业务依赖。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "platform/safe_fs/code/impl.rs",
            "text": "//! B4 安全路径与系统原语：统一标识符规则、Windows 设备名拦截、路径不重叠判定与跨平台原子文件操作。\n\nuse cap_std::fs::{Dir, OpenOptions};\nuse std::{\n    fs::{self, File},\n    io::Write,\n    path::{Path, PathBuf},\n};\n\n/// 统一 request_id 校验（原工程重复了 4 份）。\npub fn is_valid_request_id(id: \u0026str) -\u003e bool {\n    !id.is_empty()\n        \u0026\u0026 id.len() \u003c= 128\n        \u0026\u0026 id.bytes().all(|b| b.is_ascii_alphanumeric() || b\"_.-\".contains(\u0026b))\n}\n\n/// 统一标识符校验（卡带 ID、步骤 ID、角色名、工具名）。\npub fn is_valid_identifier(text: \u0026str, tool_name: bool) -\u003e bool {\n    let bytes = text.as_bytes();\n    !bytes.is_empty()\n        \u0026\u0026 bytes.len() \u003c= if tool_name { 128 } else { 64 }\n        \u0026\u0026 (tool_name || bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')\n        \u0026\u0026 bytes.iter().all(|c| {\n            c.is_ascii_alphanumeric() || b\"_.-\".contains(c) || (tool_name \u0026\u0026 *c == b':')\n        })\n}\n\n/// 统一完整 Windows 保留设备名检查（修补原 package.rs 漏检 CONIN$/CONOUT$/上标 ¹²³ 的不一致）。\npub fn is_windows_device_name(part: \u0026str) -\u003e bool {\n    let stem = part\n        .split('.')\n        .next()\n        .unwrap_or(\"\")\n        .trim_end_matches(' ')\n        .to_ascii_uppercase();\n    if matches!(\n        stem.as_str(),\n        \"CON\" | \"PRN\" | \"AUX\" | \"NUL\" | \"CONIN$\" | \"CONOUT$\" | \"CLOCK$\"\n    ) {\n        return true;\n    }\n    matches!(\n        stem.strip_prefix(\"COM\").or_else(|| stem.strip_prefix(\"LPT\")),\n        Some(\"1\" | \"2\" | \"3\" | \"4\" | \"5\" | \"6\" | \"7\" | \"8\" | \"9\" | \"¹\" | \"²\" | \"³\")\n    )\n}\n\n/// 统一相对路径安全检查（卡带路径、产物源路径、目录包成员路径共用）。\npub fn is_safe_relative_path(\n    path: \u0026str,\n    require_json_ext: bool,\n    ascii_only: bool,\n    max_len: Option\u003cusize\u003e,\n) -\u003e bool {\n    if path.is_empty() {\n        return false;\n    }\n    if let Some(limit) = max_len {\n        if path.len() \u003e limit {\n            return false;\n        }\n    }\n    if require_json_ext \u0026\u0026 !path.ends_with(\".json\") {\n        return false;\n    }\n    if ascii_only\n        \u0026\u0026 !path\n            .bytes()\n            .all(|b| b.is_ascii_alphanumeric() || b\"_.-/\".contains(\u0026b))\n    {\n        return false;\n    }\n    path.split('/').all(|part| {\n        !part.is_empty()\n            \u0026\u0026 !matches!(part, \".\" | \"..\")\n            \u0026\u0026 !part.ends_with([' ', '.'])\n            \u0026\u0026 !part.chars().any(|c| c.is_control() || \"\\\\:\u003c\u003e\\\"|?*\".contains(c))\n            \u0026\u0026 !is_windows_device_name(part)\n    })\n}\n\n/// 统一路径组件前缀重叠检查（避免把 `data` 误判成 `data2` 的父目录）。\npub fn paths_overlap(left: \u0026Path, right: \u0026Path) -\u003e bool {\n    let components = |path: \u0026Path| {\n        path.components()\n            .map(|part| {\n                let text = part.as_os_str().to_string_lossy().into_owned();\n                if cfg!(windows) { text.to_lowercase() } else { text }\n            })\n            .collect::\u003cVec\u003c_\u003e\u003e()\n    };\n    let (l, r) = (components(left), components(right));\n    l.starts_with(\u0026r) || r.starts_with(\u0026l)\n}\n\npub fn path_is_within(child: \u0026Path, parent: \u0026Path) -\u003e bool {\n    let components = |path: \u0026Path| {\n        path.components()\n            .map(|part| {\n                let text = part.as_os_str().to_string_lossy().into_owned();\n                if cfg!(windows) { text.to_lowercase() } else { text }\n            })\n            .collect::\u003cVec\u003c_\u003e\u003e()\n    };\n    components(child).starts_with(\u0026components(parent))\n}\n\npub fn canonical_existing_dir(path: \u0026Path) -\u003e Result\u003cPathBuf, String\u003e {\n    if !path.is_absolute() {\n        return Err(\"必须提供绝对目录路径\".into());\n    }\n    let resolved = path.canonicalize().map_err(|e| format!(\"目录无法解析：{e}\"))?;\n    if !resolved.is_dir() {\n        return Err(\"路径不是有效目录\".into());\n    }\n    Ok(resolved)\n}\n\npub fn dir_entry_names(dir: \u0026Dir) -\u003e Result\u003cVec\u003cString\u003e, String\u003e {\n    dir.entries()\n        .map_err(|e| format!(\"读取目录项失败：{e}\"))?\n        .map(|entry| {\n            entry\n                .map_err(|e| format!(\"遍历目录项失败：{e}\"))?\n                .file_name()\n                .into_string()\n                .map_err(|_| \"目录项文件名不是合法 UTF-8\".to_owned())\n        })\n        .collect()\n}\n\npub fn is_ordinary_entry(dir: \u0026Dir, name: \u0026str, expect_dir: bool) -\u003e Result\u003c(), String\u003e {\n    let meta = dir\n        .symlink_metadata(name)\n        .map_err(|e| format!(\"读取元数据失败 `{name}`：{e}\"))?;\n    let ok = if expect_dir { meta.is_dir() } else { meta.is_file() };\n    if ok {\n        Ok(())\n    } else {\n        Err(format!(\"`{name}` 不是预期的普通{}\", if expect_dir { \"目录\" } else { \"文件\" }))\n    }\n}\n\npub fn entry_exists(dir: \u0026Dir, name: \u0026str) -\u003e Result\u003cbool, String\u003e {\n    match dir.symlink_metadata(name) {\n        Ok(_) =\u003e Ok(true),\n        Err(e) if e.kind() == std::io::ErrorKind::NotFound =\u003e Ok(false),\n        Err(e) =\u003e Err(format!(\"检查 `{name}` 是否存在失败：{e}\")),\n    }\n}\n\npub fn is_symlink_or_reparse(dir: \u0026Dir, rel: \u0026Path) -\u003e Result\u003cbool, String\u003e {\n    let meta = dir\n        .symlink_metadata(rel)\n        .map_err(|e| format!(\"读取路径元数据失败：{e}\"))?;\n    let mut linked = meta.file_type().is_symlink();\n    #[cfg(windows)]\n    {\n        use cap_std::fs::MetadataExt;\n        linked = linked || (meta.file_attributes() \u0026 0x400 != 0);\n    }\n    Ok(linked)\n}\n\npub fn write_new_synced_in_dir(dir: \u0026Dir, name: \u0026str, bytes: \u0026[u8]) -\u003e Result\u003c(), String\u003e {\n    let mut options = OpenOptions::new();\n    options.write(true).create_new(true);\n    let mut file = dir\n        .open_with(name, \u0026options)\n        .map_err(|e| format!(\"创建新文件 `{name}` 失败：{e}\"))?;\n    file.write_all(bytes)\n        .and_then(|_| file.flush())\n        .and_then(|_| file.sync_all())\n        .map_err(|e| format!(\"写入并落盘 `{name}` 失败：{e}\"))\n}\n\npub fn write_new_synced_path(path: \u0026Path, bytes: \u0026[u8]) -\u003e Result\u003c(), String\u003e {\n    let mut file = fs::OpenOptions::new()\n        .write(true)\n        .create_new(true)\n        .open(path)\n        .map_err(|e| format!(\"创建目标文件失败：{e}\"))?;\n    file.write_all(bytes)\n        .and_then(|_| file.flush())\n        .and_then(|_| file.sync_all())\n        .map_err(|e| format!(\"落盘目标文件失败：{e}\"))\n}\n\npub fn sync_dir(dir: \u0026Dir) -\u003e Result\u003c(), String\u003e {\n    #[cfg(windows)]\n    {\n        use cap_std::fs::OpenOptionsExt;\n        let mut options = OpenOptions::new();\n        options.read(true).write(true).custom_flags(0x02000000).share_mode(3);\n        dir.open_with(\".\", \u0026options)\n            .and_then(|f| f.sync_all())\n            .map_err(|e| format!(\"目录刷盘失败：{e}\"))\n    }\n    #[cfg(not(windows))]\n    dir.try_clone()\n        .and_then(|d| d.into_std_file().sync_all())\n        .map_err(|e| format!(\"目录刷盘失败：{e}\"))\n}\n\n/// 通过能力句柄安全打开普通文件（防写并发、防 FIFO 阻塞、可选校验单硬链接）。\npub fn open_regular_file_checked(\n    dir: \u0026Dir,\n    path: \u0026str,\n    require_single_link: bool,\n) -\u003e Result\u003cFile, String\u003e {\n    let mut options = OpenOptions::new();\n    options.read(true);\n    #[cfg(windows)]\n    {\n        use cap_std::fs::OpenOptionsExt;\n        options.share_mode(1); // 仅允许并发读，拒绝复制期间被写入或替换\n    }\n    #[cfg(any(target_os = \"linux\", target_os = \"android\"))]\n    {\n        use cap_std::fs::OpenOptionsExt;\n        options.custom_flags(0x800); // O_NONBLOCK 防止打开命名管道卡死\n    }\n    let file = dir\n        .open_with(path, \u0026options)\n        .map_err(|e| format!(\"打开文件 `{path}` 失败：{e}\"))?\n        .into_std();\n    let metadata = file.metadata().map_err(|e| format!(\"读取文件属性失败：{e}\"))?;\n    if !metadata.is_file() {\n        return Err(format!(\"`{path}` 不是普通文件\"));\n    }\n    if require_single_link \u0026\u0026 !is_single_link(\u0026file) {\n        return Err(format!(\"`{path}` 存在多个硬链接，拒绝作为来源导入\"));\n    }\n    Ok(file)\n}\n\n#[cfg(windows)]\nfn is_single_link(file: \u0026File) -\u003e bool {\n    use std::os::windows::io::AsRawHandle;\n\n    #[repr(C)]\n    #[derive(Default)]\n    struct FileTime {\n        low_date_time: u32,\n        high_date_time: u32,\n    }\n\n    #[repr(C)]\n    #[derive(Default)]\n    struct ByHandleFileInformation {\n        file_attributes: u32,\n        creation_time: FileTime,\n        last_access_time: FileTime,\n        last_write_time: FileTime,\n        volume_serial_number: u32,\n        file_size_high: u32,\n        file_size_low: u32,\n        number_of_links: u32,\n        file_index_high: u32,\n        file_index_low: u32,\n    }\n\n    #[link(name = \"kernel32\")]\n    unsafe extern \"system\" {\n        fn GetFileInformationByHandle(\n            handle: *mut std::ffi::c_void,\n            info: *mut ByHandleFileInformation,\n        ) -\u003e i32;\n    }\n\n    let mut info = ByHandleFileInformation::default();\n    unsafe { GetFileInformationByHandle(file.as_raw_handle(), \u0026mut info) != 0 \u0026\u0026 info.number_of_links == 1 }\n}\n\n#[cfg(unix)]\nfn is_single_link(file: \u0026File) -\u003e bool {\n    use std::os::unix::fs::MetadataExt;\n    file.metadata().is_ok_and(|m| m.nlink() == 1)\n}\n\n#[cfg(not(any(windows, unix)))]\nfn is_single_link(_file: \u0026File) -\u003e bool {\n    false\n}\n\n/// 无覆盖原子目录发布（Windows MoveFileW / Linux renameat2 RENAME_NOREPLACE）。\n#[cfg(windows)]\npub fn atomic_publish_dir_no_replace(stage: \u0026Path, dest: \u0026Path) -\u003e Result\u003c(), String\u003e {\n    use std::os::windows::ffi::OsStrExt;\n    #[link(name = \"kernel32\")]\n    unsafe extern \"system\" {\n        fn MoveFileW(existing: *const u16, new: *const u16) -\u003e i32;\n    }\n    let from: Vec\u003cu16\u003e = stage.as_os_str().encode_wide().chain(Some(0)).collect();\n    let to: Vec\u003cu16\u003e = dest.as_os_str().encode_wide().chain(Some(0)).collect();\n    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {\n        let os_err = std::io::Error::last_os_error();\n        return Err(format!(\"无覆盖原子发布目录失败：{os_err}\"));\n    }\n    Ok(())\n}\n\n#[cfg(target_os = \"linux\")]\npub fn atomic_publish_dir_no_replace(stage: \u0026Path, dest: \u0026Path) -\u003e Result\u003c(), String\u003e {\n    use std::{\n        ffi::{CString, c_char},\n        os::unix::ffi::OsStrExt,\n    };\n    const AT_FDCWD: i32 = -100;\n    const RENAME_NOREPLACE: u32 = 1;\n    unsafe extern \"C\" {\n        fn renameat2(\n            oldfd: i32,\n            old: *const c_char,\n            newfd: i32,\n            new: *const c_char,\n            flags: u32,\n        ) -\u003e i32;\n    }\n    let from = CString::new(stage.as_os_str().as_bytes()).map_err(|_| \"源路径含空字符\")?;\n    let to = CString::new(dest.as_os_str().as_bytes()).map_err(|_| \"目标路径含空字符\")?;\n    if unsafe { renameat2(AT_FDCWD, from.as_ptr(), AT_FDCWD, to.as_ptr(), RENAME_NOREPLACE) } != 0 {\n        let os_err = std::io::Error::last_os_error();\n        return Err(format!(\"无覆盖原子发布目录失败（renameat2）：{os_err}\"));\n    }\n    Ok(())\n}\n\n#[cfg(not(any(windows, target_os = \"linux\")))]\npub fn atomic_publish_dir_no_replace(_stage: \u0026Path, _dest: \u0026Path) -\u003e Result\u003c(), String\u003e {\n    Err(\"当前平台暂未提供无覆盖目录原子重命名原语\".into())\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "platform/safe_fs/docs/room.md",
            "text": "# 安全路径与系统原语（B4）\n\n所有和操作系统文件系统打交道的危险动作——查路径、防软链、防目录重叠、单硬链接核验、原子改名——全都收口在这间安全底座房里：\n\n```\n路径 / 文件操作 ─▶ 查标识符与相对路径 ─▶ 拦 Windows 保留设备名 ─▶ 拒软链接/重解析点 ─▶ 刷盘与无覆盖原子发布\n```\n\n- **Windows 安全原语**：拦截 `CON/PRN/AUX/NUL/COM1..9/LPT1..9`、`CONIN$`、`CONOUT$` 及上标变体；使用显式 `#[repr(C)] ByHandleFileInformation` 读取硬链接数，消除魔数下标，`MoveFileW` 失败附带 `last_os_error()`。\n- **Linux 跨架构兼容**：`renameat2` FFI 使用 `std::ffi::c_char`（兼容 x86_64 与 ARM64）及具名常量 `AT_FDCWD / RENAME_NOREPLACE`，失败返回完整 OS errno。\n"
          }
        ]
      }
    },
    {
      "id": "B3",
      "name": "严格JSON与摘要",
      "status": "已填示例",
      "summary": "全工程唯一的严格 JSON 解析器与规范 SHA-256 摘要器：拒 UTF-8 BOM、拒重复键、限嵌套深度、限 ±(2^53-1) 安全整数、排序键规范序列化。",
      "inputs": [
        "原始 UTF-8 字节流与大小/深度上限",
        "待算指纹的 JSON 值"
      ],
      "outputs": [
        "校验通过的 serde_json::Value",
        "确定不变的 sha256:... 规范摘要"
      ],
      "connections": [],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "卡带、绑定、目录包清单和运行记录都要求零歧义解析与确定性摘要；统一收进这一间无外部依赖的纯函数房，杜绝不同模块对“重复键/大整数”标准不一。",
        "这间房负责什么": "流式逐字符解析 JSON（带深度与安全整数拦截）、字段集合白名单校验、按 UTF-16/Unicode 码点排序键的规范摘要计算。",
        "相邻房间负责什么": "C1、C2a、C2b、R1、R2a、R3a 都通过数据通道调用本房间，本房间不依赖任何其他业务房。"
      },
      "path": "platform/strict_json",
      "metadata_path": "platform/strict_json/ports/room.json",
      "root_path": "platform",
      "parent_room_id": "B0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "platform/strict_json/ports/entry.rs",
            "text": "//! B3 严格 JSON 与摘要 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\npub use actual::{\n    JsonError, JsonErrorKind, MAX_CARD_BYTES, MAX_SAFE_INTEGER, MAX_SAFE_NUMBER_F64, bytes_digest,\n    canonical_bytes, canonical_digest, check_exact_fields, is_sha256_digest, is_sha256_hex,\n    parse_card_json, parse_strict, sha256_hex,\n};\n"
          },
          {
            "name": "room.json",
            "path": "platform/strict_json/ports/room.json",
            "text": "{\n  \"id\": \"B3\",\n  \"name\": \"严格JSON与摘要\",\n  \"status\": \"已填示例\",\n  \"summary\": \"全工程唯一的严格 JSON 解析器与规范 SHA-256 摘要器：拒 UTF-8 BOM、拒重复键、限嵌套深度、限 ±(2^53-1) 安全整数、排序键规范序列化。\",\n  \"inputs\": [\n    \"原始 UTF-8 字节流与大小/深度上限\",\n    \"待算指纹的 JSON 值\"\n  ],\n  \"outputs\": [\n    \"校验通过的 serde_json::Value\",\n    \"确定不变的 sha256:... 规范摘要\"\n  ],\n  \"connections\": [],\n  \"division\": {\n    \"为什么要单独拆一间\": \"卡带、绑定、目录包清单和运行记录都要求零歧义解析与确定性摘要；统一收进这一间无外部依赖的纯函数房，杜绝不同模块对“重复键/大整数”标准不一。\",\n    \"这间房负责什么\": \"流式逐字符解析 JSON（带深度与安全整数拦截）、字段集合白名单校验、按 UTF-16/Unicode 码点排序键的规范摘要计算。\",\n    \"相邻房间负责什么\": \"C1、C2a、C2b、R1、R2a、R3a 都通过数据通道调用本房间，本房间不依赖任何其他业务房。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "platform/strict_json/code/impl.rs",
            "text": "//! B3 严格 JSON 与摘要：统一全工程的严格 JSON 解析、安全整数检查、字段精确校验与规范化 SHA-256 摘要。\n\nuse serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};\nuse serde_json::{Map, Number, Value};\nuse sha2::{Digest, Sha256};\nuse std::{cell::Cell, fmt};\n\npub const MAX_CARD_BYTES: usize = 262_144;\npub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;\npub const MAX_SAFE_NUMBER_F64: f64 = 9_007_199_254_740_991.0;\n\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum JsonErrorKind {\n    TooLarge,\n    InvalidUtf8,\n    BomNotAllowed,\n    IntegerOutOfRange,\n    DepthExceeded,\n    DuplicateKey,\n    TrailingData,\n    InvalidSyntax,\n    SerializeFailed,\n}\n\n#[derive(Debug, Clone)]\npub struct JsonError {\n    pub kind: JsonErrorKind,\n    pub detail: String,\n}\n\nimpl JsonError {\n    pub fn new(kind: JsonErrorKind, detail: impl Into\u003cString\u003e) -\u003e Self {\n        Self { kind, detail: detail.into() }\n    }\n\n    pub fn is_limit(\u0026self) -\u003e bool {\n        matches!(\n            self.kind,\n            JsonErrorKind::TooLarge | JsonErrorKind::IntegerOutOfRange | JsonErrorKind::DepthExceeded\n        )\n    }\n}\n\nimpl fmt::Display for JsonError {\n    fn fmt(\u0026self, f: \u0026mut fmt::Formatter\u003c'_\u003e) -\u003e fmt::Result {\n        write!(f, \"{:?}: {}\", self.kind, self.detail)\n    }\n}\n\n/// 词法预扫整数，防止超过 u64/安全整数范围的数字在反序列化时被静默舍入成 f64。\nfn check_integer_lexemes(raw: \u0026[u8]) -\u003e Result\u003c(), JsonError\u003e {\n    let (mut i, mut quoted) = (0, false);\n    while i \u003c raw.len() {\n        match raw[i] {\n            b'\\\\' if quoted =\u003e i += 2,\n            b'\"' =\u003e {\n                quoted = !quoted;\n                i += 1;\n            }\n            b'-' | b'0'..=b'9' if !quoted =\u003e {\n                let start = i;\n                i += 1;\n                while i \u003c raw.len() \u0026\u0026 matches!(raw[i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {\n                    i += 1;\n                }\n                let digits = \u0026raw[start + usize::from(raw[start] == b'-')..i];\n                if !digits.is_empty()\n                    \u0026\u0026 digits.iter().all(u8::is_ascii_digit)\n                    \u0026\u0026 (digits.len() \u003e 16\n                        || (digits.len() == 16 \u0026\u0026 digits \u003e b\"9007199254740991\".as_slice()))\n                {\n                    return Err(JsonError::new(\n                        JsonErrorKind::IntegerOutOfRange,\n                        \"整数超出 JS/JSON 安全整数上限 2^53 - 1\",\n                    ));\n                }\n            }\n            _ =\u003e i += 1,\n        }\n    }\n    Ok(())\n}\n\nstruct StrictSeed\u003c'a\u003e {\n    depth: usize,\n    max_depth: usize,\n    failure: \u0026'a Cell\u003cJsonErrorKind\u003e,\n}\n\nimpl\u003c'de\u003e DeserializeSeed\u003c'de\u003e for StrictSeed\u003c'_\u003e {\n    type Value = Value;\n\n    fn deserialize\u003cD: de::Deserializer\u003c'de\u003e\u003e(self, deserializer: D) -\u003e Result\u003cValue, D::Error\u003e {\n        deserializer.deserialize_any(self)\n    }\n}\n\nimpl StrictSeed\u003c'_\u003e {\n    fn check_container\u003cE: de::Error\u003e(\u0026self) -\u003e Result\u003c(), E\u003e {\n        if self.depth \u003e= self.max_depth {\n            self.failure.set(JsonErrorKind::DepthExceeded);\n            return Err(E::custom(\"nesting depth limit exceeded\"));\n        }\n        Ok(())\n    }\n\n    fn check_int\u003cE: de::Error\u003e(\u0026self, magnitude: u64) -\u003e Result\u003c(), E\u003e {\n        if magnitude \u003e MAX_SAFE_INTEGER {\n            self.failure.set(JsonErrorKind::IntegerOutOfRange);\n            return Err(E::custom(\"integer out of safe range\"));\n        }\n        Ok(())\n    }\n}\n\nimpl\u003c'de\u003e Visitor\u003c'de\u003e for StrictSeed\u003c'_\u003e {\n    type Value = Value;\n\n    fn expecting(\u0026self, formatter: \u0026mut fmt::Formatter) -\u003e fmt::Result {\n        formatter.write_str(\"a strict JSON value\")\n    }\n\n    fn visit_bool\u003cE: de::Error\u003e(self, v: bool) -\u003e Result\u003cValue, E\u003e { Ok(Value::Bool(v)) }\n    fn visit_unit\u003cE: de::Error\u003e(self) -\u003e Result\u003cValue, E\u003e { Ok(Value::Null) }\n    fn visit_str\u003cE: de::Error\u003e(self, v: \u0026str) -\u003e Result\u003cValue, E\u003e { Ok(Value::String(v.into())) }\n    fn visit_string\u003cE: de::Error\u003e(self, v: String) -\u003e Result\u003cValue, E\u003e { Ok(Value::String(v)) }\n\n    fn visit_i64\u003cE: de::Error\u003e(self, v: i64) -\u003e Result\u003cValue, E\u003e {\n        self.check_int(v.unsigned_abs())?;\n        Ok(Value::Number(v.into()))\n    }\n\n    fn visit_u64\u003cE: de::Error\u003e(self, v: u64) -\u003e Result\u003cValue, E\u003e {\n        self.check_int(v)?;\n        Ok(Value::Number(v.into()))\n    }\n\n    fn visit_f64\u003cE: de::Error\u003e(self, v: f64) -\u003e Result\u003cValue, E\u003e {\n        Number::from_f64(v).map(Value::Number).ok_or_else(|| E::custom(\"non-finite float\"))\n    }\n\n    fn visit_seq\u003cA: SeqAccess\u003c'de\u003e\u003e(self, mut access: A) -\u003e Result\u003cValue, A::Error\u003e {\n        self.check_container()?;\n        let mut items = Vec::new();\n        while let Some(v) = access.next_element_seed(StrictSeed {\n            depth: self.depth + 1,\n            max_depth: self.max_depth,\n            failure: self.failure,\n        })? {\n            items.push(v);\n        }\n        Ok(Value::Array(items))\n    }\n\n    fn visit_map\u003cA: MapAccess\u003c'de\u003e\u003e(self, mut access: A) -\u003e Result\u003cValue, A::Error\u003e {\n        self.check_container()?;\n        let mut map = Map::new();\n        while let Some(key) = access.next_key::\u003cString\u003e()? {\n            if map.contains_key(\u0026key) {\n                self.failure.set(JsonErrorKind::DuplicateKey);\n                return Err(de::Error::custom(\"duplicate object key\"));\n            }\n            let v = access.next_value_seed(StrictSeed {\n                depth: self.depth + 1,\n                max_depth: self.max_depth,\n                failure: self.failure,\n            })?;\n            map.insert(key, v);\n        }\n        Ok(Value::Object(map))\n    }\n}\n\npub fn parse_strict(raw: \u0026[u8], max_bytes: usize, max_depth: usize) -\u003e Result\u003cValue, JsonError\u003e {\n    if raw.len() \u003e max_bytes {\n        return Err(JsonError::new(\n            JsonErrorKind::TooLarge,\n            format!(\"文档体积 {} 字节超过上限 {} 字节\", raw.len(), max_bytes),\n        ));\n    }\n    let text = std::str::from_utf8(raw)\n        .map_err(|_| JsonError::new(JsonErrorKind::InvalidUtf8, \"文档不是合法的 UTF-8 文本\"))?;\n    if text.starts_with('\\u{feff}') {\n        return Err(JsonError::new(JsonErrorKind::BomNotAllowed, \"不允许包含 UTF-8 BOM 头\"));\n    }\n    check_integer_lexemes(raw)?;\n    let failure = Cell::new(JsonErrorKind::InvalidSyntax);\n    let mut deserializer = serde_json::Deserializer::from_str(text);\n    let value = StrictSeed { depth: 0, max_depth, failure: \u0026failure }\n        .deserialize(\u0026mut deserializer)\n        .map_err(|err| JsonError::new(failure.get(), err.to_string()))?;\n    deserializer\n        .end()\n        .map_err(|_| JsonError::new(JsonErrorKind::TrailingData, \"JSON 主体后存在多余尾随内容\"))?;\n    Ok(value)\n}\n\npub fn parse_card_json(raw: \u0026[u8]) -\u003e Result\u003cValue, JsonError\u003e {\n    parse_strict(raw, MAX_CARD_BYTES, 32)\n}\n\nfn write_canonical(value: \u0026Value, out: \u0026mut Vec\u003cu8\u003e) -\u003e serde_json::Result\u003c()\u003e {\n    match value {\n        Value::Object(object) =\u003e {\n            out.push(b'{');\n            let mut keys: Vec\u003c_\u003e = object.keys().collect();\n            keys.sort_unstable();\n            for (index, key) in keys.into_iter().enumerate() {\n                if index \u003e 0 {\n                    out.push(b',');\n                }\n                serde_json::to_writer(\u0026mut *out, key)?;\n                out.push(b':');\n                write_canonical(\u0026object[key], out)?;\n            }\n            out.push(b'}');\n        }\n        Value::Array(array) =\u003e {\n            out.push(b'[');\n            for (index, item) in array.iter().enumerate() {\n                if index \u003e 0 {\n                    out.push(b',');\n                }\n                write_canonical(item, out)?;\n            }\n            out.push(b']');\n        }\n        _ =\u003e serde_json::to_writer(out, value)?,\n    }\n    Ok(())\n}\n\npub fn canonical_bytes(value: \u0026Value) -\u003e Result\u003cVec\u003cu8\u003e, JsonError\u003e {\n    let mut bytes = Vec::new();\n    write_canonical(value, \u0026mut bytes)\n        .map_err(|e| JsonError::new(JsonErrorKind::SerializeFailed, e.to_string()))?;\n    Ok(bytes)\n}\n\npub fn sha256_hex(raw: \u0026[u8]) -\u003e String {\n    Sha256::digest(raw).iter().map(|byte| format!(\"{byte:02x}\")).collect()\n}\n\npub fn bytes_digest(raw: \u0026[u8]) -\u003e String {\n    format!(\"sha256:{}\", sha256_hex(raw))\n}\n\npub fn canonical_digest(value: \u0026Value) -\u003e Result\u003cString, JsonError\u003e {\n    Ok(bytes_digest(\u0026canonical_bytes(value)?))\n}\n\npub fn is_sha256_hex(text: \u0026str) -\u003e bool {\n    text.len() == 64 \u0026\u0026 text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(\u0026b))\n}\n\npub fn is_sha256_digest(value: \u0026Value) -\u003e bool {\n    value.as_str().and_then(|s| s.strip_prefix(\"sha256:\")).is_some_and(is_sha256_hex)\n}\n\n/// 统一精确字段校验：消灭原工程 5 处重复手写的 exact/fields 函数。\npub fn check_exact_fields\u003c'a\u003e(\n    value: \u0026'a Value,\n    required: \u0026[\u0026str],\n    optional: \u0026[\u0026str],\n) -\u003e Result\u003c\u0026'a Map\u003cString, Value\u003e, String\u003e {\n    let Some(map) = value.as_object() else {\n        return Err(\"期望是 JSON 对象\".into());\n    };\n    for \u0026req in required {\n        if !map.contains_key(req) {\n            return Err(format!(\"缺少必填字段 `{req}`\"));\n        }\n    }\n    for key in map.keys() {\n        if !required.contains(\u0026key.as_str()) \u0026\u0026 !optional.contains(\u0026key.as_str()) {\n            return Err(format!(\"包含未声明的多余字段 `{key}`\"));\n        }\n    }\n    Ok(map)\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "platform/strict_json/docs/room.md",
            "text": "# 严格JSON与摘要（B3）\n\n普通的 JSON 解析库往往太宽容——重复写了两个同名字段它只认最后一个，超大整数悄悄丢精度。这间房就是全屋统一的严格裁判。\n\n```\n原始字节 ─▶ 拒 BOM / 限字节与深度 ─▶ 拒重复键 / 限安全整数(±2^53-1) ─▶ 排序键规范序列化 ─▶ sha256 指纹\n```\n\n比如一份 JSON 里写了 `{\"a\":1,\"b\":2}` 和 `{\"b\":2,\"a\":1}`，只要内容等价，算出的规范指纹就完全一致；但如果写了 `{\"a\":1,\"a\":2}`，当场直接拒收。\n\n它不依赖任何业务房间，谁要读配置、验卡带或算指纹，都统一来这里过一遍。\n"
          }
        ]
      }
    },
    {
      "id": "B5",
      "name": "运行事件与轨迹",
      "status": "已填示例",
      "summary": "提供强类型实时 RunEvent 广播频道（供阶段二桌面订阅告别 1ms 忙轮询）和标准 trace.json 录制器，直接点亮离线全景浏览器。",
      "inputs": [
        "各房间上报的 enter / exit / fail 节点、步骤状态切换与运行终态事件"
      ],
      "outputs": [
        "tokio::sync::broadcast 实时事件流",
        "标准格式 trace.json 文件"
      ],
      "connections": [],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "可观测性必须作为一等公民底座独立存在：业务房间只需在入口报一声“进门/出门/出错”，就能同时驱动实时界面订阅和离线全景图轨迹点亮。",
        "这间房负责什么": "定义 RunEvent 枚举与 TraceCollector，维护耗时毫秒数、首个根因错误（root_error）以及标准 trace.json 写出。",
        "相邻房间负责什么": "业务房间通过可选参数接入本房间；不传 TraceCollector 时零额外文件开销，保持生产执行极速干净。"
      },
      "path": "platform/telemetry",
      "metadata_path": "platform/telemetry/ports/room.json",
      "root_path": "platform",
      "parent_room_id": "B0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "platform/telemetry/ports/entry.rs",
            "text": "//! B5 运行事件与轨迹 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\npub use actual::{RunEvent, TraceCollector, TraceError, TraceRecord};\n"
          },
          {
            "name": "room.json",
            "path": "platform/telemetry/ports/room.json",
            "text": "{\n  \"id\": \"B5\",\n  \"name\": \"运行事件与轨迹\",\n  \"status\": \"已填示例\",\n  \"summary\": \"提供强类型实时 RunEvent 广播频道（供阶段二桌面订阅告别 1ms 忙轮询）和标准 trace.json 录制器，直接点亮离线全景浏览器。\",\n  \"inputs\": [\n    \"各房间上报的 enter / exit / fail 节点、步骤状态切换与运行终态事件\"\n  ],\n  \"outputs\": [\n    \"tokio::sync::broadcast 实时事件流\",\n    \"标准格式 trace.json 文件\"\n  ],\n  \"connections\": [],\n  \"division\": {\n    \"为什么要单独拆一间\": \"可观测性必须作为一等公民底座独立存在：业务房间只需在入口报一声“进门/出门/出错”，就能同时驱动实时界面订阅和离线全景图轨迹点亮。\",\n    \"这间房负责什么\": \"定义 RunEvent 枚举与 TraceCollector，维护耗时毫秒数、首个根因错误（root_error）以及标准 trace.json 写出。\",\n    \"相邻房间负责什么\": \"业务房间通过可选参数接入本房间；不传 TraceCollector 时零额外文件开销，保持生产执行极速干净。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "platform/telemetry/code/impl.rs",
            "text": "//! B5 运行事件与轨迹：强类型实时事件流（供桌面订阅，消除 1ms 忙轮询）+ 标准 trace.json 录制器（点亮全景图）。\n\nuse serde::Serialize;\nuse serde_json::{Value, json};\nuse std::{\n    fs,\n    path::Path,\n    sync::{Arc, Mutex},\n    time::Instant,\n};\nuse tokio::sync::broadcast;\n\n#[derive(Debug, Clone, Serialize)]\npub struct TraceError {\n    pub room_id: String,\n    pub code: String,\n    pub message: String,\n}\n\n#[derive(Debug, Clone, Serialize)]\npub struct TraceRecord {\n    pub room_id: String,\n    pub stage: String,\n    pub input: Value,\n    pub output: Value,\n    pub error: Option\u003cTraceError\u003e,\n    pub code_path: String,\n    pub elapsed_ms: f64,\n}\n\n#[derive(Debug, Clone, Serialize)]\n#[serde(tag = \"kind\", rename_all = \"snake_case\")]\npub enum RunEvent {\n    RoomEntered { room_id: String, summary: Value },\n    RoomExited { room_id: String, summary: Value },\n    RoomFailed { room_id: String, root_room_id: String, code: String, message: String },\n    StepStatusChanged { request_id: String, step_id: String, status: String },\n    RunSettled { request_id: String, status: String },\n}\n\nstruct TraceState {\n    case_name: String,\n    status: String,\n    started: Instant,\n    events: Vec\u003cTraceRecord\u003e,\n    root_error: Option\u003cTraceError\u003e,\n}\n\n/// 线程安全的可观测轨迹收集器，同时支持实时事件广播订阅。\n#[derive(Clone)]\npub struct TraceCollector {\n    state: Arc\u003cMutex\u003cTraceState\u003e\u003e,\n    bus: broadcast::Sender\u003cRunEvent\u003e,\n}\n\nimpl TraceCollector {\n    pub fn new(case_name: impl Into\u003cString\u003e) -\u003e Self {\n        let (bus, _) = broadcast::channel(256);\n        Self {\n            state: Arc::new(Mutex::new(TraceState {\n                case_name: case_name.into(),\n                status: \"running\".into(),\n                started: Instant::now(),\n                events: Vec::new(),\n                root_error: None,\n            })),\n            bus,\n        }\n    }\n\n    pub fn subscribe(\u0026self) -\u003e broadcast::Receiver\u003cRunEvent\u003e {\n        self.bus.subscribe()\n    }\n\n    pub fn emit_event(\u0026self, event: RunEvent) {\n        let _ = self.bus.send(event);\n    }\n\n    pub fn enter(\u0026self, room_id: \u0026str, code_path: \u0026str, input: Value) {\n        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());\n        let elapsed_ms = (st.started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;\n        st.events.push(TraceRecord {\n            room_id: room_id.into(),\n            stage: \"enter\".into(),\n            input: input.clone(),\n            output: Value::Null,\n            error: None,\n            code_path: code_path.into(),\n            elapsed_ms,\n        });\n        let _ = self.bus.send(RunEvent::RoomEntered { room_id: room_id.into(), summary: input });\n    }\n\n    pub fn exit(\u0026self, room_id: \u0026str, code_path: \u0026str, output: Value) {\n        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());\n        let elapsed_ms = (st.started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;\n        st.events.push(TraceRecord {\n            room_id: room_id.into(),\n            stage: \"exit\".into(),\n            input: Value::Null,\n            output: output.clone(),\n            error: None,\n            code_path: code_path.into(),\n            elapsed_ms,\n        });\n        let _ = self.bus.send(RunEvent::RoomExited { room_id: room_id.into(), summary: output });\n    }\n\n    pub fn fail(\u0026self, room_id: \u0026str, code_path: \u0026str, root_room_id: \u0026str, code: \u0026str, message: impl Into\u003cString\u003e) {\n        let message = message.into();\n        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());\n        let elapsed_ms = (st.started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;\n        let err = TraceError {\n            room_id: root_room_id.into(),\n            code: code.into(),\n            message: message.clone(),\n        };\n        if st.root_error.is_none() {\n            st.root_error = Some(err.clone());\n        }\n        st.events.push(TraceRecord {\n            room_id: room_id.into(),\n            stage: \"error\".into(),\n            input: Value::Null,\n            output: Value::Null,\n            error: Some(err),\n            code_path: code_path.into(),\n            elapsed_ms,\n        });\n        let _ = self.bus.send(RunEvent::RoomFailed {\n            room_id: room_id.into(),\n            root_room_id: root_room_id.into(),\n            code: code.into(),\n            message,\n        });\n    }\n\n    pub fn set_status(\u0026self, status: \u0026str) {\n        self.state.lock().unwrap_or_else(|e| e.into_inner()).status = status.into();\n    }\n\n    pub fn to_trace_json(\u0026self) -\u003e Value {\n        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());\n        let mut out = json!({\n            \"case\": st.case_name,\n            \"status\": st.status,\n            \"events\": st.events,\n        });\n        if let Some(err) = \u0026st.root_error {\n            out[\"error\"] = json!(err);\n        }\n        out\n    }\n\n    pub fn write_to_file(\u0026self, path: \u0026Path) -\u003e Result\u003c(), String\u003e {\n        if let Some(parent) = path.parent() {\n            fs::create_dir_all(parent).map_err(|e| format!(\"创建轨迹目录失败：{e}\"))?;\n        }\n        let body = serde_json::to_string_pretty(\u0026self.to_trace_json())\n            .map_err(|e| format!(\"序列化轨迹失败：{e}\"))?;\n        fs::write(path, format!(\"{body}\\n\")).map_err(|e| format!(\"写入轨迹文件失败：{e}\"))\n    }\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "platform/telemetry/docs/room.md",
            "text": "# 运行事件与轨迹（B5）\n\n这间房是整座建筑的“透明行车记录仪”。打开录制开关后，每一笔请求经过的房间、耗时与根因错都会如实记录并广播：\n\n```\n各房间入口 ─▶ enter / exit / fail / StepStatusChanged ─┬─▶ 实时广播频道（供桌面订阅）\n                                                       └─▶ 写出标准 trace.json（点亮全景图）\n```\n\n同时记录第一处出错的根因房间号（如 `R2b` 或 `C1`），全链路 `TraceCollector` 内部状态锁已做防中毒保护，避免观测层引发级联 panic。\n"
          }
        ]
      }
    },
    {
      "id": "C0",
      "name": "卡带与创作台",
      "status": "组合",
      "summary": "统一受理卡带静态校验、目录卡带整包检查与本机准备三个创作侧动作，把请求分发给对应子房间。",
      "inputs": [
        "单卡带 JSON 文件路径",
        "便携目录卡带路径与本机授权清单"
      ],
      "outputs": [
        "卡带体检结果与确定执行计划",
        "便携包整包体检报告或已准备好的本机运行目录"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "校验单张卡带并排出确定执行顺序",
          "when": "用户执行 validate 或校验草稿时"
        },
        {
          "to": "C2",
          "kind": "call",
          "what": "转交便携目录卡带的检查与本机准备",
          "when": "用户执行 package inspect / prepare 时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录创作台进入、完成与失败轨迹",
          "when": "开启可观测轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "把“制作、校验和拆包卡带”与“真正跑外部工具”的运行台彻底隔开，创作侧永远不会误拉起外部进程。",
        "这间房负责什么": "作为创作侧总入口，对外提供 validate、inspect、prepare 三个清晰动作并记录外层轨迹。",
        "相邻房间负责什么": "C1 管单张卡带规则，C2 管整包目录与本机授权落地，C3 预留给阶段二作者桌面界面。"
      },
      "path": "studio",
      "metadata_path": "studio/ports/room.json",
      "root_path": "studio",
      "parent_room_id": null,
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/ports/entry.rs",
            "text": "//! C0 卡带与创作台 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{card_rules, package_hub, telemetry::TraceCollector};\nuse serde_json::{Value, json};\nuse std::path::Path;\n\nconst CODE_PATH: \u0026str = \"studio/code/impl.rs\";\n\npub fn validate_card_file(path: \u0026Path, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Value {\n    if let Some(t) = trace {\n        t.enter(\"C0\", CODE_PATH, json!({\"action\": \"validate_card\"}));\n    }\n    let res = actual::forward(|| card_rules::validate_file_traced(path, trace));\n    if let Some(t) = trace {\n        if res[\"valid\"] == true {\n            t.exit(\"C0\", CODE_PATH, json!({\"valid\": true, \"digest\": res[\"digest\"]}));\n        } else {\n            let code = res[\"error\"][\"code\"].as_str().unwrap_or(\"card.io\");\n            t.fail(\"C0\", CODE_PATH, \"C1\", code, res[\"error\"][\"message\"].as_str().unwrap_or(\"\"));\n        }\n    }\n    res\n}\n\npub fn inspect_package(root: \u0026Path, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Value {\n    if let Some(t) = trace {\n        t.enter(\"C0\", CODE_PATH, json!({\"action\": \"package_inspect\"}));\n    }\n    let res = actual::forward(|| package_hub::package_inspect_traced(root, trace));\n    if let Some(t) = trace {\n        if res[\"ok\"] == true {\n            t.exit(\"C0\", CODE_PATH, json!({\"ok\": true}));\n        } else {\n            let code = res[\"error\"][\"code\"].as_str().unwrap_or(\"package.io\");\n            t.fail(\"C0\", CODE_PATH, \"C2a\", code, res[\"error\"][\"message\"].as_str().unwrap_or(\"\"));\n        }\n    }\n    res\n}\n\npub fn prepare_package(\n    source: \u0026Path,\n    digest: \u0026str,\n    local: \u0026Path,\n    out: \u0026Path,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Value {\n    if let Some(t) = trace {\n        t.enter(\"C0\", CODE_PATH, json!({\"action\": \"package_prepare\"}));\n    }\n    let res = actual::forward(|| package_hub::package_prepare_traced(source, digest, local, out, trace));\n    if let Some(t) = trace {\n        if res[\"ok\"] == true {\n            t.exit(\"C0\", CODE_PATH, json!({\"ok\": true}));\n        } else {\n            let code = res[\"error\"][\"code\"].as_str().unwrap_or(\"package.io\");\n            t.fail(\"C0\", CODE_PATH, \"C2b\", code, res[\"error\"][\"message\"].as_str().unwrap_or(\"\"));\n        }\n    }\n    res\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/ports/room.json",
            "text": "{\n  \"id\": \"C0\",\n  \"name\": \"卡带与创作台\",\n  \"status\": \"组合\",\n  \"summary\": \"统一受理卡带静态校验、目录卡带整包检查与本机准备三个创作侧动作，把请求分发给对应子房间。\",\n  \"inputs\": [\n    \"单卡带 JSON 文件路径\",\n    \"便携目录卡带路径与本机授权清单\"\n  ],\n  \"outputs\": [\n    \"卡带体检结果与确定执行计划\",\n    \"便携包整包体检报告或已准备好的本机运行目录\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"校验单张卡带并排出确定执行顺序\",\n      \"when\": \"用户执行 validate 或校验草稿时\"\n    },\n    {\n      \"to\": \"C2\",\n      \"kind\": \"call\",\n      \"what\": \"转交便携目录卡带的检查与本机准备\",\n      \"when\": \"用户执行 package inspect / prepare 时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录创作台进入、完成与失败轨迹\",\n      \"when\": \"开启可观测轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"把“制作、校验和拆包卡带”与“真正跑外部工具”的运行台彻底隔开，创作侧永远不会误拉起外部进程。\",\n    \"这间房负责什么\": \"作为创作侧总入口，对外提供 validate、inspect、prepare 三个清晰动作并记录外层轨迹。\",\n    \"相邻房间负责什么\": \"C1 管单张卡带规则，C2 管整包目录与本机授权落地，C3 预留给阶段二作者桌面界面。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/code/impl.rs",
            "text": "//! C0 卡带与创作台总入口：统筹卡带规则校验与目录卡带检查/准备。\n\nuse serde_json::Value;\n\npub fn forward\u003cF: FnOnce() -\u003e Value\u003e(action: F) -\u003e Value {\n    action()\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/docs/room.md",
            "text": "# 卡带与创作台（C0）\n\n这里管的是“卡带在真正运行之前的所有准备工作”——验卡、查整包、把便携包落成这台机器能跑的目录。\n\n```\n外部请求 ─▶ C0 创作台总控 ─┬─▶ C1 卡带规则校验（单卡体检）\n                           └─▶ C2 目录卡带管理（整包检查 / 本机准备）\n```\n\n比如你收到一个印刷报价文件夹，想先确认里面没夹带奇怪文件、再按自己电脑上的程序路径落地，请求都会先从这里分流。\n\n如果单张卡带写错了或者目录包缺授权，这里会直接把对应子房间的错误原样带回，绝不继续往下走。\n"
          }
        ]
      }
    },
    {
      "id": "C3",
      "name": "作者开发台",
      "status": "组合",
      "summary": "Tauri 2 作者桌面总控房间：以 Author 角色守住窗口与权限门禁，后端连接 R4 运行实例与 C3a 卡带编排与导出，前端资产与交互独立拆分至 C3b 设计台前端总装及其子房。",
      "inputs": [
        "relay.desktop/1 作者桌面配置文件（--config \u003cauthor.json\u003e）",
        "C3b 设计台前端通过 Tauri desktop_request 发来的选卡、校验与导出请求"
      ],
      "outputs": [
        "授权卡带目录、拓扑结构(inspect)与实时试跑响应",
        "经 C1 校验与 C2a 整包复验的可分发便携目录卡带包"
      ],
      "connections": [
        {
          "to": "C3a",
          "kind": "call",
          "what": "处理作者独享的草稿实时校验(author_validate_draft)与便携目录包导出(author_export_package)",
          "when": "作者在可视化编排器里校验草稿或点击一键导出时"
        },
        {
          "to": "C3c",
          "kind": "call",
          "what": "提供节点三档自由度与源码透视(author_xray)、有界插槽写入(author_slot_upsert)以及外部 Agent 连接与共享草稿桥接(author_agent_status)",
          "when": "作者点开节点内部透视或设计台轮询外部 Agent 实时连接状态时"
        },
        {
          "to": "C3b",
          "kind": "data",
          "what": "通过 Tauri desktop_request IPC 向设计台前端总装提供卡带目录、拓扑校验与导出响应",
          "when": "作者桌面窗口加载或作者在前端触发校验与打包时"
        },
        {
          "to": "R4",
          "kind": "call",
          "what": "以 Author 角色委托读取卡带目录、查看真实结构(inspect)与发起受控试跑",
          "when": "作者桌面打开或切换卡带、发起试跑时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "把“面向作者的权限门禁与后端路由”从客户运行台、底层实例引擎和前端 UI 房间中拆清，确保作者独享能力（inspect、编辑草稿、导出卡带包）物理上不会泄露到客户桌面。",
        "这间房负责什么": "纯 Rust 侧作者窗口标签校验、导航白名单（author.html / runtime.html）与 desktop_request 路由分发，不再混放前端 HTML/CSS/JS。",
        "相邻房间负责什么": "C3a 负责草稿校验与便携包导出；C3b（含 C3b1 画布、C3b2 检查器）负责作者设计台前端 UI；R4 负责卡带目录与实例调度；R5 负责终端客户运行台。"
      },
      "path": "studio/author_desk",
      "metadata_path": "studio/author_desk/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/author_desk/ports/entry.rs",
            "text": "//! C3 作者开发台 · 连接入口：以 Author 角色封装 R4 运行实例与管家、C3a 卡带编排与导出、\n//! 以及 C3c 设计台透视与代理控制，开放卡带结构审阅、三档自由度源码透视、可视化草稿编排、\n//! 外部 Agent 实时桥接与一键导出便携目录卡带包。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    author_agent,\n    author_studio::{self, DraftPackageSpec},\n    desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error},\n};\nuse serde_json::{Value, json};\nuse std::path::{Path, PathBuf};\nuse tokio::sync::broadcast;\n\npub use actual::{WINDOW_LABEL, is_allowed_author_path};\n\n#[derive(Clone)]\npub struct AuthorDesk {\n    host: DesktopHost,\n    config_path: PathBuf,\n}\n\nimpl AuthorDesk {\n    pub fn open(config_path: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        let host = DesktopHost::open(config_path, DesktopRole::Author)?;\n        let abs = config_path.canonicalize().unwrap_or_else(|_| config_path.to_path_buf());\n        Ok(Self {\n            host,\n            config_path: abs,\n        })\n    }\n\n    fn exports_parent_dir(\u0026self) -\u003e PathBuf {\n        let runs_root = self.host.runs_root();\n        let name = runs_root\n            .file_name()\n            .map(|n| format!(\"{}-exports\", n.to_string_lossy()))\n            .unwrap_or_else(|| \"relay-exports\".to_owned());\n        runs_root.parent().unwrap_or(runs_root).join(name)\n    }\n\n    pub async fn handle_request(\u0026self, window_label: \u0026str, raw: Value) -\u003e Result\u003cValue, ApiError\u003e {\n        if !actual::window_label_matches(window_label) {\n            return Err(api_error(\"operation.denied\"));\n        }\n        match raw[\"op\"].as_str() {\n            Some(\"author_validate_draft\") =\u003e {\n                let spec: DraftPackageSpec =\n                    serde_json::from_value(raw[\"draft\"].clone()).map_err(|_| api_error(\"input.invalid\"))?;\n                Ok(author_studio::validate_draft(\u0026spec, None))\n            }\n            Some(\"author_export_package\") =\u003e {\n                let spec: DraftPackageSpec =\n                    serde_json::from_value(raw[\"draft\"].clone()).map_err(|_| api_error(\"input.invalid\"))?;\n                let cards_root = self.host.cards_root().to_path_buf();\n                let exports_dir = self.exports_parent_dir();\n                tokio::task::spawn_blocking(move || {\n                    author_studio::export_portable_package(\u0026spec, \u0026cards_root, \u0026exports_dir, None)\n                })\n                .await\n                .map_err(|_| api_error(\"run.unavailable\"))?\n                .map_err(|_| api_error(\"input.invalid\"))\n            }\n            Some(\"author_xray\") =\u003e {\n                let card_id = raw[\"card_id\"].as_str().ok_or_else(|| api_error(\"input.invalid\"))?;\n                let inspected = self\n                    .host\n                    .request(json!({\"op\": \"inspect\", \"card_id\": card_id}))\n                    .await?;\n                Ok(author_agent::inspect_card_xray(\n                    self.host.cards_root(),\n                    \u0026inspected[\"card\"],\n                ))\n            }\n            Some(\"author_agent_status\") =\u003e {\n                let active_card = if let Some(cid) = raw[\"card_id\"].as_str().filter(|s| !s.is_empty()) {\n                    self.host\n                        .request(json!({\"op\": \"inspect\", \"card_id\": cid}))\n                        .await\n                        .ok()\n                        .map(|v| v[\"card\"].clone())\n                } else {\n                    None\n                };\n                Ok(author_agent::read_bridge_status(\n                    \u0026self.config_path,\n                    self.host.runs_root(),\n                    self.host.cards_root(),\n                    active_card.as_ref(),\n                ))\n            }\n            Some(\"author_slot_upsert\") =\u003e {\n                let slot_id = raw[\"slot_id\"].as_str().ok_or_else(|| api_error(\"input.invalid\"))?;\n                let item_id = raw[\"item_id\"].as_str();\n                let content = raw[\"content\"].clone();\n                author_agent::upsert_slot_from_desk(\n                    self.host.cards_root(),\n                    self.host.runs_root(),\n                    slot_id,\n                    item_id,\n                    content,\n                )\n                .map_err(|_| api_error(\"input.invalid\"))\n            }\n            Some(\"author_sync_draft\") =\u003e {\n                let card_id = raw[\"card_id\"].as_str().ok_or_else(|| api_error(\"input.invalid\"))?;\n                let draft = raw[\"draft\"].clone();\n                author_agent::sync_draft_from_desk(self.host.runs_root(), card_id, draft)\n                    .map_err(|_| api_error(\"input.invalid\"))\n            }\n            _ =\u003e self.host.request(raw).await,\n        }\n    }\n\n    pub fn subscribe_events(\u0026self) -\u003e broadcast::Receiver\u003cDesktopPushEvent\u003e {\n        self.host.subscribe_events()\n    }\n\n    pub fn start_scheduler(\u0026self) {\n        self.host.start_scheduler();\n    }\n\n    pub async fn shutdown(\u0026self) -\u003e bool {\n        self.host.shutdown().await\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/author_desk/ports/room.json",
            "text": "{\n  \"id\": \"C3\",\n  \"name\": \"作者开发台\",\n  \"status\": \"组合\",\n  \"summary\": \"Tauri 2 作者桌面总控房间：以 Author 角色守住窗口与权限门禁，后端连接 R4 运行实例与 C3a 卡带编排与导出，前端资产与交互独立拆分至 C3b 设计台前端总装及其子房。\",\n  \"inputs\": [\n    \"relay.desktop/1 作者桌面配置文件（--config \u003cauthor.json\u003e）\",\n    \"C3b 设计台前端通过 Tauri desktop_request 发来的选卡、校验与导出请求\"\n  ],\n  \"outputs\": [\n    \"授权卡带目录、拓扑结构(inspect)与实时试跑响应\",\n    \"经 C1 校验与 C2a 整包复验的可分发便携目录卡带包\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C3a\",\n      \"kind\": \"call\",\n      \"what\": \"处理作者独享的草稿实时校验(author_validate_draft)与便携目录包导出(author_export_package)\",\n      \"when\": \"作者在可视化编排器里校验草稿或点击一键导出时\"\n    },\n    {\n      \"to\": \"C3c\",\n      \"kind\": \"call\",\n      \"what\": \"提供节点三档自由度与源码透视(author_xray)、有界插槽写入(author_slot_upsert)以及外部 Agent 连接与共享草稿桥接(author_agent_status)\",\n      \"when\": \"作者点开节点内部透视或设计台轮询外部 Agent 实时连接状态时\"\n    },\n    {\n      \"to\": \"C3b\",\n      \"kind\": \"data\",\n      \"what\": \"通过 Tauri desktop_request IPC 向设计台前端总装提供卡带目录、拓扑校验与导出响应\",\n      \"when\": \"作者桌面窗口加载或作者在前端触发校验与打包时\"\n    },\n    {\n      \"to\": \"R4\",\n      \"kind\": \"call\",\n      \"what\": \"以 Author 角色委托读取卡带目录、查看真实结构(inspect)与发起受控试跑\",\n      \"when\": \"作者桌面打开或切换卡带、发起试跑时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"把“面向作者的权限门禁与后端路由”从客户运行台、底层实例引擎和前端 UI 房间中拆清，确保作者独享能力（inspect、编辑草稿、导出卡带包）物理上不会泄露到客户桌面。\",\n    \"这间房负责什么\": \"纯 Rust 侧作者窗口标签校验、导航白名单（author.html / runtime.html）与 desktop_request 路由分发，不再混放前端 HTML/CSS/JS。\",\n    \"相邻房间负责什么\": \"C3a 负责草稿校验与便携包导出；C3b（含 C3b1 画布、C3b2 检查器）负责作者设计台前端 UI；R4 负责卡带目录与实例调度；R5 负责终端客户运行台。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/author_desk/code/impl.rs",
            "text": "//! C3 作者开发台 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 定义作者桌面窗口标识、导航白名单规则与界面元数据。\n\npub const WINDOW_LABEL: \u0026str = \"author\";\n\npub fn is_allowed_author_path(path: \u0026str) -\u003e bool {\n    matches!(path, \"/author.html\" | \"/runtime.html\")\n}\n\npub fn window_label_matches(label: \u0026str) -\u003e bool {\n    label == WINDOW_LABEL\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/author_desk/docs/room.md",
            "text": "# 作者开发台（C3）\n\n纯 Rust 侧作者桌面总控房间，下设三路独立子房协同工作：\n\n- **后端编排与打包（`C3a 卡带编排与导出`）**：承接 `author_validate_draft` 与 `author_export_package`，串联 `C1` 规则校验与 `C2a` 便携包整包复验。\n- **独立前端界面（`C3b 设计台前端总装` → `C3b1 蓝图自由画布` / `C3b2 节点与边界检查器`）**：以独立房间承载 Gray2/Gray3 暖纸编辑风设计台，纯生产 IPC 接入。\n- **透视与外部代理控制（`C3c 设计台透视与代理控制`）**：承接 `author_xray / author_agent_status / author_slot_upsert / author_sync_draft`，把三档自由度源码透视与外部 AI Agent 的 MCP 控制实时同步到设计台。\n"
          }
        ]
      }
    },
    {
      "id": "C3c",
      "name": "设计台透视与代理控制",
      "status": "已填示例",
      "summary": "承接卡带三档自由度契约（slots.json: locked/slot/vibe）、源码节点透视（Recipe X-Ray）、有界插槽强校验写入，以及面向外部 AI Agent 的低学习成本 6 工具 stdio MCP 服务与实时 GUI 桥接。",
      "inputs": [
        "author.json 工作区路径、卡带目录内的 slots.json 与伴随源码/模板样例",
        "外部 AI Agent 发来的 stdio MCP 2025-11-25 工具调用或设计台 GUI 的透视/同步请求"
      ],
      "outputs": [
        "含三档自由度、源码行号片段与样例模板的节点透视报告（relay.xray/1）",
        "经强契约校验的新插槽文件与实时同步给设计台画布的共享草稿状态（author-agent-bridge.json）",
        "经 C1 校验与 C2a 整包复验的便携卡带包导出结果"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "读取并静态校验工作区卡带结构与执行拓扑序",
          "when": "Agent 调用 cf_desk_overview 或初始化共享草稿时"
        },
        {
          "to": "C3a",
          "kind": "call",
          "what": "对共享草稿执行实时校验并一键导出经 C2a 复验的便携目录卡带包",
          "when": "Agent 调用 cf_draft_update 或 cf_validate_and_export 时"
        },
        {
          "to": "B4",
          "kind": "call",
          "what": "校验新增步骤标识合法性并守住安全路径边界",
          "when": "Agent 通过 cf_draft_update 新增步骤时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "节点源码透视、有界插槽校验与外部 Agent stdio MCP 会话各自围绕同一套「人机协同改卡」契约运转，但与 C3a 离线打包器和 R4 运行实例锁完全不同，单独成房后可与打开的设计台 GUI 零锁冲突协同。",
        "这间房负责什么": "解析 slots.json、提取步骤源码片段、校验并写入插槽 JSON、持久化共享桥接文件 author-agent-bridge.json，以及提供 6 个低学习成本 MCP 工具。",
        "相邻房间负责什么": "C3 负责把桌面 IPC 路由给本房；C3a 负责最终便携包组装与 C2a 复验；B1 负责暴露 author-mcp 命令行子入口。"
      },
      "path": "studio/author_desk/author_agent",
      "metadata_path": "studio/author_desk/author_agent/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C3",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/author_desk/author_agent/ports/entry.rs",
            "text": "//! C3c 设计台透视与代理控制 · 连接入口：\n//! 1. 为 C3 作者开发台提供节点内部实现透视（X-Ray）、有界插槽写入与 Agent 实时桥接状态；\n//! 2. 为 B1 命令行提供零锁冲突的 stdio MCP 2025-11-25 服务端（cartridgeflow-relay author-mcp --config \u003cauthor.json\u003e），\n//!    让外部 AI Agent 用 6 个低学习成本工具直接审阅、微调插槽与导出便携卡带包，并实时同步到设计台界面。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    author_studio::{self, DraftPackageSpec, DraftViewInput, DraftViewOutput},\n    card_rules::CardStore,\n    safe_fs,\n};\nuse rmcp::{\n    ErrorData, RoleServer, ServerHandler, ServiceExt,\n    model::{\n        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, InitializeResult,\n        ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities,\n    },\n    service::{QuitReason, RequestContext, ServerInitializeError},\n};\nuse serde_json::{Value, json};\nuse std::{\n    borrow::Cow,\n    fs,\n    path::{Path, PathBuf},\n    sync::{Arc, Mutex},\n};\n\npub use actual::{AuthorBridgeState, is_agent_connected};\n\n/// 计算当前可执行文件旁边的核心 CLI 路径（用于给用户生成一键复制的 MCP 配置 JSON）。\nfn discover_cli_command_path() -\u003e String {\n    if let Ok(exe) = std::env::current_exe() {\n        if let Some(dir) = exe.parent() {\n            for name in [\"cartridgeflow-relay.exe\", \"cartridgeflow-relay\"] {\n                let cand = dir.join(name);\n                if cand.is_file() {\n                    return cand.to_string_lossy().into_owned();\n                }\n            }\n        }\n    }\n    \"cartridgeflow-relay\".to_owned()\n}\n\n/// 读取某张卡带的完整透视报告（三档自由度 + 源码片段 + 有界插槽与真实样例）。\npub fn inspect_card_xray(cards_root: \u0026Path, card: \u0026Value) -\u003e Value {\n    actual::build_card_xray(cards_root, card)\n}\n\n/// 给设计台 GUI 返回当前 Agent 连接状态、一键接入 MCP 配置 JSON、以及最新共享草稿。\npub fn read_bridge_status(\n    config_path: \u0026Path,\n    runs_root: \u0026Path,\n    cards_root: \u0026Path,\n    active_card: Option\u003c\u0026Value\u003e,\n) -\u003e Value {\n    let state = actual::load_bridge_state(runs_root);\n    let connected = actual::is_agent_connected(\u0026state);\n    let cli_cmd = discover_cli_command_path();\n    let cfg_str = config_path\n        .to_string_lossy()\n        .trim_start_matches(r\"\\\\?\\\")\n        .to_owned();\n    let mcp_config = json!({\n        \"mcpServers\": {\n            \"cartridgeflow-author\": {\n                \"command\": cli_cmd,\n                \"args\": [\"author-mcp\", \"--config\", cfg_str]\n            }\n        }\n    });\n    let xray = active_card.map(|c| actual::build_card_xray(cards_root, c));\n    json!({\n        \"ok\": true,\n        \"revision\": state.revision,\n        \"connected\": connected,\n        \"agent\": state.agent,\n        \"active_card_id\": state.active_card_id,\n        \"draft\": state.draft,\n        \"last_validation\": state.last_validation,\n        \"last_export\": state.last_export,\n        \"highlighted_step_id\": state.highlighted_step_id,\n        \"highlighted_slot_id\": state.highlighted_slot_id,\n        \"mcp_config\": mcp_config,\n        \"config_path\": cfg_str,\n        \"xray\": xray,\n    })\n}\n\n/// 从设计台 GUI 同步当前草稿到共享桥接文件（便于外部 Agent 看到作者刚做的修改）。\npub fn sync_draft_from_desk(runs_root: \u0026Path, card_id: \u0026str, draft: Value) -\u003e Result\u003cValue, String\u003e {\n    let mut state = actual::load_bridge_state(runs_root);\n    state.active_card_id = card_id.to_owned();\n    state.draft = Some(draft);\n    state.revision = state.revision.saturating_add(1);\n    actual::save_bridge_state(runs_root, \u0026state)?;\n    Ok(json!({\"ok\": true, \"revision\": state.revision}))\n}\n\n/// 从设计台 GUI 直接写入有界插槽文件（与外部 Agent 走同一份强契约校验）。\npub fn upsert_slot_from_desk(\n    cards_root: \u0026Path,\n    runs_root: \u0026Path,\n    slot_id: \u0026str,\n    item_id: Option\u003c\u0026str\u003e,\n    content: Value,\n) -\u003e Result\u003cValue, String\u003e {\n    let written = actual::validate_and_write_slot_item(cards_root, slot_id, item_id, content)?;\n    let mut state = actual::load_bridge_state(runs_root);\n    state.highlighted_slot_id = Some(slot_id.to_owned());\n    state.revision = state.revision.saturating_add(1);\n    let _ = actual::save_bridge_state(runs_root, \u0026state);\n    Ok(written)\n}\n\n// ==================== 低学习成本外部 Agent MCP 服务端 ====================\n\nstruct AuthorWorkspace {\n    cards_root: PathBuf,\n    runs_root: PathBuf,\n    exports_root: PathBuf,\n    cards_cfg: Vec\u003cValue\u003e,\n}\n\nimpl AuthorWorkspace {\n    fn open(config_path: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        let raw = fs::read_to_string(config_path)\n            .map_err(|e| format!(\"无法读取作者配置文件 {}: {e}\", config_path.display()))?;\n        let cfg: Value =\n            serde_json::from_str(\u0026raw).map_err(|e| format!(\"作者配置文件 JSON 无效：{e}\"))?;\n        if cfg[\"schema\"] != \"relay.desktop/1\" {\n            return Err(\"配置文件 schema 必须为 relay.desktop/1\".into());\n        }\n        let cards_root = PathBuf::from(\n            cfg[\"cards_root\"]\n                .as_str()\n                .ok_or(\"作者配置缺少 cards_root\")?,\n        );\n        let runs_root = PathBuf::from(\n            cfg[\"runs_root\"]\n                .as_str()\n                .ok_or(\"作者配置缺少 runs_root\")?,\n        );\n        let cards_cfg = cfg[\"cards\"]\n            .as_array()\n            .cloned()\n            .filter(|a| !a.is_empty())\n            .ok_or(\"作者配置 cards 为空\")?;\n        let name = runs_root\n            .file_name()\n            .map(|n| format!(\"{}-exports\", n.to_string_lossy()))\n            .unwrap_or_else(|| \"relay-exports\".to_owned());\n        let exports_root = runs_root.parent().unwrap_or(\u0026runs_root).join(name);\n        Ok(Self {\n            cards_root,\n            runs_root,\n            exports_root,\n            cards_cfg,\n        })\n    }\n\n    fn resolve_card_entry(\u0026self, card_id: Option\u003c\u0026str\u003e) -\u003e Result\u003c\u0026Value, String\u003e {\n        if let Some(id) = card_id.filter(|s| !s.trim().is_empty()) {\n            self.cards_cfg\n                .iter()\n                .find(|c| c[\"id\"].as_str() == Some(id))\n                .ok_or_else(|| format!(\"未找到卡带 `{id}`\"))\n        } else {\n            self.cards_cfg.first().ok_or_else(|| \"卡带列表为空\".to_owned())\n        }\n    }\n\n    fn inspect_card(\u0026self, entry: \u0026Value) -\u003e Result\u003cValue, String\u003e {\n        let store = CardStore::open(\u0026self.cards_root).map_err(|e| format!(\"打开卡带库失败：{e}\"))?;\n        let rel_path = entry[\"path\"].as_str().unwrap_or(\"card.json\");\n        let res = store.inspect(rel_path, true);\n        if res[\"validation\"][\"valid\"] != true {\n            return Err(format!(\"卡带静态校验未通过：{res}\"));\n        }\n        Ok(res)\n    }\n\n    fn default_draft_for(\u0026self, entry: \u0026Value, card: \u0026Value) -\u003e DraftPackageSpec {\n        let mut view_inputs = Vec::new();\n        for inp in entry[\"inputs\"].as_array().into_iter().flatten() {\n            view_inputs.push(DraftViewInput {\n                key: inp[\"key\"].as_str().unwrap_or(\"\").to_owned(),\n                label: inp[\"label\"].as_str().unwrap_or(\"\").to_owned(),\n                default: inp[\"default\"].as_str().unwrap_or(\"\").to_owned(),\n                choices: inp[\"choices\"]\n                    .as_array()\n                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())\n                    .unwrap_or_default(),\n                max_chars: inp[\"max_chars\"].as_u64().unwrap_or(64) as usize,\n                public: true,\n            });\n        }\n        if let Some(fixed) = entry[\"fixed_inputs\"].as_object() {\n            for (k, v) in fixed {\n                view_inputs.push(DraftViewInput {\n                    key: k.clone(),\n                    label: k.clone(),\n                    default: v.as_str().unwrap_or(\"\").to_owned(),\n                    choices: Vec::new(),\n                    max_chars: 64,\n                    public: false,\n                });\n            }\n        }\n        let view_outputs = entry[\"outputs\"]\n            .as_array()\n            .into_iter()\n            .flatten()\n            .map(|o| DraftViewOutput {\n                label: o[\"label\"].as_str().unwrap_or(\"\").to_owned(),\n                pointer: o[\"pointer\"].as_str().unwrap_or(\"\").to_owned(),\n            })\n            .collect();\n        DraftPackageSpec {\n            card: card.clone(),\n            view_inputs,\n            view_outputs,\n            steward_note: None,\n            export_name: Some(format!(\"{}-custom\", card[\"id\"].as_str().unwrap_or(\"card\"))),\n        }\n    }\n\n    fn load_or_init_draft(\u0026self, state: \u0026AuthorBridgeState, card_id: Option\u003c\u0026str\u003e) -\u003e Result\u003cDraftPackageSpec, String\u003e {\n        let entry = self.resolve_card_entry(card_id.or(if state.active_card_id.is_empty() {\n            None\n        } else {\n            Some(state.active_card_id.as_str())\n        }))?;\n        if let Some(saved) = \u0026state.draft {\n            if saved[\"card\"][\"id\"] == entry[\"id\"] {\n                if let Ok(parsed) = serde_json::from_value::\u003cDraftPackageSpec\u003e(saved.clone()) {\n                    return Ok(parsed);\n                }\n            }\n        }\n        let inspected = self.inspect_card(entry)?;\n        Ok(self.default_draft_for(entry, \u0026inspected[\"card\"]))\n    }\n}\n\nstruct AuthorMcpServer {\n    ws: Arc\u003cAuthorWorkspace\u003e,\n    client_name: Arc\u003cMutex\u003cString\u003e\u003e,\n}\n\nimpl AuthorMcpServer {\n    fn client(\u0026self) -\u003e String {\n        self.client_name\n            .lock()\n            .map(|g| g.clone())\n            .unwrap_or_else(|_| \"MCP Agent\".to_owned())\n    }\n\n    fn ok_result(payload: Value) -\u003e CallToolResponse {\n        CallToolResult::structured(payload).into()\n    }\n\n    fn err_result(code: \u0026str, message: impl Into\u003cString\u003e, next_hint: \u0026str) -\u003e CallToolResponse {\n        CallToolResult::structured_error(json!({\n            \"ok\": false,\n            \"error\": {\"code\": code, \"message\": message.into()},\n            \"next_hint\": next_hint\n        }))\n        .into()\n    }\n\n    fn handle_overview(\u0026self, args: \u0026serde_json::Map\u003cString, Value\u003e) -\u003e CallToolResponse {\n        let card_id = args.get(\"card_id\").and_then(Value::as_str);\n        let mut state = actual::load_bridge_state(\u0026self.ws.runs_root);\n        let entry = match self.ws.resolve_card_entry(card_id) {\n            Ok(e) =\u003e e,\n            Err(e) =\u003e return Self::err_result(\"card.not_found\", e, \"Omit card_id to inspect the active card.\"),\n        };\n        let inspected = match self.ws.inspect_card(entry) {\n            Ok(v) =\u003e v,\n            Err(e) =\u003e return Self::err_result(\"card.invalid\", e, \"Fix card.json before continuing.\"),\n        };\n        let draft = match self.ws.load_or_init_draft(\u0026state, entry[\"id\"].as_str()) {\n            Ok(d) =\u003e d,\n            Err(e) =\u003e return Self::err_result(\"draft.init_failed\", e, \"Retry cf_desk_overview.\"),\n        };\n        let xray = actual::build_card_xray(\u0026self.ws.cards_root, \u0026draft.card);\n        let steps_brief: Vec\u003cValue\u003e = inspected[\"validation\"][\"plan\"]\n            .as_array()\n            .into_iter()\n            .flatten()\n            .filter_map(Value::as_str)\n            .map(|sid| {\n                let s = \u0026xray[\"steps\"][sid];\n                json!({\n                    \"step_id\": sid,\n                    \"freedom\": s[\"freedom\"],\n                    \"label\": s[\"label\"],\n                    \"summary\": s[\"summary\"],\n                    \"tool\": s[\"tool_name\"],\n                    \"slot_ids\": s[\"slot_ids\"],\n                })\n            })\n            .collect();\n        let slots_brief: Vec\u003cValue\u003e = xray[\"slots\"]\n            .as_array()\n            .into_iter()\n            .flatten()\n            .map(|sl| {\n                let item_ids: Vec\u003c\u0026str\u003e = sl[\"items\"]\n                    .as_array()\n                    .into_iter()\n                    .flatten()\n                    .filter_map(|i| i[\"id\"].as_str())\n                    .collect();\n                json!({\n                    \"slot_id\": sl[\"id\"],\n                    \"title\": sl[\"title\"],\n                    \"kind\": sl[\"kind\"],\n                    \"input_key\": sl[\"input_key\"],\n                    \"existing_items\": item_ids,\n                    \"description\": sl[\"description\"],\n                })\n            })\n            .collect();\n\n        let active_id = entry[\"id\"].as_str().unwrap_or(\"\").to_owned();\n        state.active_card_id = active_id.clone();\n        if state.draft.is_none() {\n            state.draft = serde_json::to_value(\u0026draft).ok();\n        }\n        actual::record_agent_action(\n            \u0026mut state,\n            \u0026self.client(),\n            \"cf_desk_overview\",\n            true,\n            format!(\"读取卡带 {active_id} 总览与插槽清单\"),\n            Some(active_id),\n        );\n        let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n\n        Self::ok_result(json!({\n            \"ok\": true,\n            \"active_card\": {\n                \"id\": draft.card[\"id\"],\n                \"title\": draft.card[\"title\"],\n                \"plan\": inspected[\"validation\"][\"plan\"],\n                \"digest\": inspected[\"validation\"][\"digest\"],\n            },\n            \"steps\": steps_brief,\n            \"slots\": slots_brief,\n            \"draft_inputs\": draft.view_inputs,\n            \"draft_export_name\": draft.export_name,\n            \"next_hint\": \"Call cf_slot_read(slot_id) to inspect sample JSON \u0026 schema before writing a slot item, or cf_step_xray(step_id) to inspect step source code.\"\n        }))\n    }\n\n    fn handle_step_xray(\u0026self, args: \u0026serde_json::Map\u003cString, Value\u003e) -\u003e CallToolResponse {\n        let Some(step_id) = args.get(\"step_id\").and_then(Value::as_str) else {\n            return Self::err_result(\"input.invalid\", \"Missing required parameter: step_id\", \"Call cf_desk_overview to list step_ids.\");\n        };\n        let card_id = args.get(\"card_id\").and_then(Value::as_str);\n        let mut state = actual::load_bridge_state(\u0026self.ws.runs_root);\n        let draft = match self.ws.load_or_init_draft(\u0026state, card_id) {\n            Ok(d) =\u003e d,\n            Err(e) =\u003e return Self::err_result(\"card.not_found\", e, \"Call cf_desk_overview first.\"),\n        };\n        let xray = actual::build_card_xray(\u0026self.ws.cards_root, \u0026draft.card);\n        let Some(step_info) = xray[\"steps\"].get(step_id) else {\n            return Self::err_result(\n                \"step.not_found\",\n                format!(\"Step `{step_id}` not found\"),\n                \"Call cf_desk_overview to inspect valid step_id values.\",\n            );\n        };\n        state.highlighted_step_id = Some(step_id.to_owned());\n        actual::record_agent_action(\n            \u0026mut state,\n            \u0026self.client(),\n            \"cf_step_xray\",\n            true,\n            format!(\"透视步骤 {step_id} 内部源码与契约\"),\n            Some(step_id.to_owned()),\n        );\n        let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n        Self::ok_result(json!({\n            \"ok\": true,\n            \"step\": step_info,\n            \"next_hint\": \"If this step links to a slot_id, call cf_slot_read(slot_id) to view its schema and sample JSON.\"\n        }))\n    }\n\n    fn handle_slot_read(\u0026self, args: \u0026serde_json::Map\u003cString, Value\u003e) -\u003e CallToolResponse {\n        let Some(slot_id) = args.get(\"slot_id\").and_then(Value::as_str) else {\n            return Self::err_result(\"input.invalid\", \"Missing required parameter: slot_id\", \"Call cf_desk_overview to list slot_ids.\");\n        };\n        let item_filter = args.get(\"item_id\").and_then(Value::as_str);\n        let mut state = actual::load_bridge_state(\u0026self.ws.runs_root);\n        let draft = match self.ws.load_or_init_draft(\u0026state, None) {\n            Ok(d) =\u003e d,\n            Err(e) =\u003e return Self::err_result(\"card.not_found\", e, \"Call cf_desk_overview first.\"),\n        };\n        let xray = actual::build_card_xray(\u0026self.ws.cards_root, \u0026draft.card);\n        let Some(slot) = xray[\"slots\"]\n            .as_array()\n            .and_then(|arr| arr.iter().find(|s| s[\"id\"].as_str() == Some(slot_id)))\n        else {\n            return Self::err_result(\n                \"slot.not_found\",\n                format!(\"Slot `{slot_id}` not found\"),\n                \"Call cf_desk_overview to inspect available slot_ids.\",\n            );\n        };\n        let items: Vec\u003cValue\u003e = slot[\"items\"]\n            .as_array()\n            .into_iter()\n            .flatten()\n            .filter(|i| item_filter.map(|f| i[\"id\"].as_str() == Some(f)).unwrap_or(true))\n            .cloned()\n            .collect();\n\n        state.highlighted_slot_id = Some(slot_id.to_owned());\n        actual::record_agent_action(\n            \u0026mut state,\n            \u0026self.client(),\n            \"cf_slot_read\",\n            true,\n            format!(\"读取插槽 {slot_id} 契约与样例（{} 项）\", items.len()),\n            Some(slot_id.to_owned()),\n        );\n        let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n        Self::ok_result(json!({\n            \"ok\": true,\n            \"slot\": {\n                \"id\": slot[\"id\"],\n                \"title\": slot[\"title\"],\n                \"kind\": slot[\"kind\"],\n                \"dir\": slot[\"dir\"],\n                \"file\": slot[\"file\"],\n                \"input_key\": slot[\"input_key\"],\n                \"description\": slot[\"description\"],\n                \"required_keys\": slot[\"required_keys\"],\n                \"rgb_keys\": slot[\"rgb_keys\"],\n                \"enum_values\": slot[\"enum_values\"],\n                \"field_hints\": slot[\"field_hints\"],\n                \"vibe_guidance\": slot[\"vibe_guidance\"],\n                \"items\": items\n            },\n            \"next_hint\": \"Call cf_slot_upsert(slot_id, item_id, content, set_as_default) with a JSON object satisfying required_keys, rgb_keys, and enum_values.\"\n        }))\n    }\n\n    fn handle_slot_upsert(\u0026self, args: \u0026serde_json::Map\u003cString, Value\u003e) -\u003e CallToolResponse {\n        let Some(slot_id) = args.get(\"slot_id\").and_then(Value::as_str) else {\n            return Self::err_result(\"input.invalid\", \"Missing required parameter: slot_id\", \"Call cf_desk_overview first.\");\n        };\n        let Some(content) = args.get(\"content\").cloned() else {\n            return Self::err_result(\"input.invalid\", \"Missing required parameter: content\", \"Call cf_slot_read to inspect required JSON fields.\");\n        };\n        let item_id = args.get(\"item_id\").and_then(Value::as_str);\n        let set_as_default = args\n            .get(\"set_as_default\")\n            .and_then(Value::as_bool)\n            .unwrap_or(false);\n\n        let mut state = actual::load_bridge_state(\u0026self.ws.runs_root);\n        let written = match actual::validate_and_write_slot_item(\u0026self.ws.cards_root, slot_id, item_id, content) {\n            Ok(v) =\u003e v,\n            Err(err) =\u003e {\n                actual::record_agent_action(\u0026mut state, \u0026self.client(), \"cf_slot_upsert\", false, format!(\"写入插槽 {slot_id} 被拒：{err}\"), Some(slot_id.to_owned()));\n                let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n                return Self::err_result(\"slot.invalid\", err, \"Fix the field error and call cf_slot_upsert again.\");\n            }\n        };\n\n        // 同步更新共享草稿中对应 input_key 的 choices 与可选 default，实时反映到设计台 UI\n        let final_id = written[\"item_id\"].as_str().unwrap_or(\"\").to_owned();\n        if let Ok(mut draft) = self.ws.load_or_init_draft(\u0026state, None) {\n            if let Some(input_key) = written[\"input_key\"].as_str() {\n                if let Some(inp) = draft.view_inputs.iter_mut().find(|i| i.key == input_key) {\n                    if !final_id.is_empty() \u0026\u0026 !inp.choices.iter().any(|c| c == \u0026final_id) {\n                        inp.choices.push(final_id.clone());\n                    }\n                    if set_as_default \u0026\u0026 !final_id.is_empty() {\n                        inp.default = final_id.clone();\n                    }\n                }\n            }\n            state.active_card_id = draft.card[\"id\"].as_str().unwrap_or(\"\").to_owned();\n            state.draft = serde_json::to_value(\u0026draft).ok();\n        }\n        state.highlighted_slot_id = Some(slot_id.to_owned());\n        actual::record_agent_action(\n            \u0026mut state,\n            \u0026self.client(),\n            \"cf_slot_upsert\",\n            true,\n            format!(\n                \"写入插槽 {slot_id}/{final_id}{}\",\n                if set_as_default { \" 并设为默认\" } else { \"\" }\n            ),\n            Some(final_id.clone()),\n        );\n        let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n\n        Self::ok_result(json!({\n            \"ok\": true,\n            \"written\": written,\n            \"set_as_default\": set_as_default,\n            \"revision\": state.revision,\n            \"next_hint\": \"Call cf_draft_update to adjust input public/fixed boundaries or metadata, or call cf_validate_and_export(export=true) to verify and package.\"\n        }))\n    }\n\n    fn handle_draft_update(\u0026self, args: \u0026serde_json::Map\u003cString, Value\u003e) -\u003e CallToolResponse {\n        let mut state = actual::load_bridge_state(\u0026self.ws.runs_root);\n        let mut draft = match self.ws.load_or_init_draft(\u0026state, None) {\n            Ok(d) =\u003e d,\n            Err(e) =\u003e return Self::err_result(\"card.not_found\", e, \"Call cf_desk_overview first.\"),\n        };\n\n        let mut changes = Vec::new();\n        if let Some(title) = args.get(\"title\").and_then(Value::as_str) {\n            draft.card[\"title\"] = Value::String(title.trim().to_owned());\n            changes.push(format!(\"标题={}\", title.trim()));\n        }\n        if let Some(export_name) = args.get(\"export_name\").and_then(Value::as_str) {\n            draft.export_name = Some(export_name.trim().to_owned());\n            changes.push(format!(\"导出名={}\", export_name.trim()));\n        }\n        if let Some(note) = args.get(\"steward_note\").and_then(Value::as_str) {\n            draft.steward_note = if note.trim().is_empty() {\n                None\n            } else {\n                Some(note.trim().to_owned())\n            };\n            changes.push(\"更新管家关注点\".to_owned());\n        }\n        if let Some(updates) = args.get(\"input_updates\").and_then(Value::as_array) {\n            for upd in updates {\n                let Some(key) = upd[\"key\"].as_str() else {\n                    continue;\n                };\n                if let Some(inp) = draft.view_inputs.iter_mut().find(|i| i.key == key) {\n                    if let Some(pub_flag) = upd.get(\"public\").and_then(Value::as_bool) {\n                        inp.public = pub_flag;\n                        changes.push(format!(\"{key}:{}\", if pub_flag { \"公开\" } else { \"锁定\" }));\n                    }\n                    if let Some(def_val) = upd.get(\"default\").and_then(Value::as_str) {\n                        inp.default = def_val.to_owned();\n                        changes.push(format!(\"{key}={def_val}\"));\n                    }\n                    if let Some(lbl) = upd.get(\"label\").and_then(Value::as_str) {\n                        inp.label = lbl.to_owned();\n                    }\n                    if let Some(choices) = upd.get(\"choices\").and_then(Value::as_array) {\n                        inp.choices = choices\n                            .iter()\n                            .filter_map(|v| v.as_str().map(str::to_owned))\n                            .collect();\n                    }\n                } else {\n                    return Self::err_result(\n                        \"input.unknown_key\",\n                        format!(\"Input key `{key}` does not exist in current draft\"),\n                        \"Check draft_inputs from cf_desk_overview for valid keys.\",\n                    );\n                }\n            }\n        }\n        if let Some(add) = args.get(\"add_step\").and_then(Value::as_object) {\n            let new_id = add.get(\"id\").and_then(Value::as_str).unwrap_or(\"\").trim();\n            let tool = add.get(\"tool\").and_then(Value::as_str).unwrap_or(\"\").trim();\n            if !safe_fs::is_valid_request_id(new_id) || tool.is_empty() {\n                return Self::err_result(\"step.invalid\", \"add_step requires valid id and tool alias\", \"Provide ASCII step id and existing tool alias.\");\n            }\n            let mut step_args = serde_json::Map::new();\n            if let Some(dep) = add.get(\"dep_step\").and_then(Value::as_str).filter(|s| !s.is_empty()) {\n                step_args.insert(\"prev\".to_owned(), json!({\"step\": dep}));\n            }\n            if let Some(steps) = draft.card[\"steps\"].as_array_mut() {\n                steps.push(json!({\"id\": new_id, \"tool\": tool, \"args\": step_args}));\n            }\n            state.highlighted_step_id = Some(new_id.to_owned());\n            changes.push(format!(\"新增步骤 {new_id}\"));\n        }\n\n        let validation = author_studio::validate_draft(\u0026draft, None);\n        let active_id = draft.card[\"id\"].as_str().unwrap_or(\"\").to_owned();\n        state.active_card_id = active_id.clone();\n        state.draft = serde_json::to_value(\u0026draft).ok();\n        state.last_validation = Some(validation.clone());\n        let summary = if changes.is_empty() {\n            \"同步草稿\".to_owned()\n        } else {\n            format!(\"修改草稿（{}）\", changes.join(\"，\"))\n        };\n        actual::record_agent_action(\n            \u0026mut state,\n            \u0026self.client(),\n            \"cf_draft_update\",\n            validation[\"valid\"] == true,\n            summary,\n            Some(active_id),\n        );\n        let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n\n        Self::ok_result(json!({\n            \"ok\": true,\n            \"revision\": state.revision,\n            \"validation\": validation,\n            \"draft_inputs\": draft.view_inputs,\n            \"draft_export_name\": draft.export_name,\n            \"next_hint\": \"Call cf_validate_and_export(export=true) to produce a C2a-verified portable cartridge package.\"\n        }))\n    }\n\n    fn handle_validate_and_export(\u0026self, args: \u0026serde_json::Map\u003cString, Value\u003e) -\u003e CallToolResponse {\n        let do_export = args.get(\"export\").and_then(Value::as_bool).unwrap_or(false);\n        let export_name = args.get(\"export_name\").and_then(Value::as_str);\n\n        let mut state = actual::load_bridge_state(\u0026self.ws.runs_root);\n        let mut draft = match self.ws.load_or_init_draft(\u0026state, None) {\n            Ok(d) =\u003e d,\n            Err(e) =\u003e return Self::err_result(\"card.not_found\", e, \"Call cf_desk_overview first.\"),\n        };\n        if let Some(name) = export_name.filter(|s| !s.trim().is_empty()) {\n            draft.export_name = Some(name.trim().to_owned());\n        }\n\n        let validation = author_studio::validate_draft(\u0026draft, None);\n        state.last_validation = Some(validation.clone());\n        if validation[\"valid\"] != true {\n            actual::record_agent_action(\n                \u0026mut state,\n                \u0026self.client(),\n                \"cf_validate_and_export\",\n                false,\n                format!(\"C1 校验拦截：{}\", validation[\"error\"][\"code\"].as_str().unwrap_or(\"invalid\")),\n                None,\n            );\n            let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n            return Self::err_result(\n                validation[\"error\"][\"code\"].as_str().unwrap_or(\"draft.invalid\"),\n                validation[\"error\"][\"message\"].as_str().unwrap_or(\"Draft failed validation\"),\n                \"Fix the validation issue via cf_draft_update and retry.\",\n            );\n        }\n\n        if !do_export {\n            state.draft = serde_json::to_value(\u0026draft).ok();\n            actual::record_agent_action(\n                \u0026mut state,\n                \u0026self.client(),\n                \"cf_validate_and_export\",\n                true,\n                \"C1 规则与公开视图校验通过\",\n                None,\n            );\n            let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n            return Self::ok_result(json!({\n                \"ok\": true,\n                \"exported\": false,\n                \"validation\": validation,\n                \"next_hint\": \"Call cf_validate_and_export(export=true) to write and C2a-verify the portable package.\"\n            }));\n        }\n\n        match author_studio::export_portable_package(\u0026draft, \u0026self.ws.cards_root, \u0026self.ws.exports_root, None) {\n            Ok(exported) =\u003e {\n                state.draft = serde_json::to_value(\u0026draft).ok();\n                state.last_export = Some(exported.clone());\n                actual::record_agent_action(\n                    \u0026mut state,\n                    \u0026self.client(),\n                    \"cf_validate_and_export\",\n                    true,\n                    format!(\n                        \"导出便携包 {}（C2a 复验通过）\",\n                        exported[\"folder_name\"].as_str().unwrap_or(\"\")\n                    ),\n                    exported[\"folder_name\"].as_str().map(str::to_owned),\n                );\n                let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n                Self::ok_result(json!({\n                    \"ok\": true,\n                    \"exported\": true,\n                    \"export_dir\": exported[\"export_dir\"],\n                    \"folder_name\": exported[\"folder_name\"],\n                    \"package_digest\": exported[\"package_digest\"],\n                    \"card_digest\": exported[\"card_digest\"],\n                    \"c2a_verified\": exported[\"c2a_verified\"],\n                    \"files\": exported[\"files\"],\n                    \"plan\": exported[\"plan\"],\n                    \"next_hint\": \"Done! Report the exported folder, package_digest, and included files to the user.\"\n                }))\n            }\n            Err(err) =\u003e {\n                actual::record_agent_action(\n                    \u0026mut state,\n                    \u0026self.client(),\n                    \"cf_validate_and_export\",\n                    false,\n                    format!(\"导出失败：{err}\"),\n                    None,\n                );\n                let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n                Self::err_result(\"export.failed\", err, \"Review draft inputs and retry.\")\n            }\n        }\n    }\n}\n\nimpl ServerHandler for AuthorMcpServer {\n    fn get_info(\u0026self) -\u003e InitializeResult {\n        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())\n            .with_protocol_version(ProtocolVersion::V_2025_11_25)\n            .with_server_info(Implementation::new(\n                \"cartridgeflow-author-desk\",\n                env!(\"CARGO_PKG_VERSION\"),\n            ))\n            .with_instructions(\n                \"CartridgeFlow Author Desk MCP: call cf_desk_overview first to inspect the active cartridge, freedom tiers (locked/slot/vibe), and bounded slots; use cf_slot_read/cf_slot_upsert for templates, cf_draft_update for public/fixed boundaries, and cf_validate_and_export to verify \u0026 export.\"\n            )\n    }\n\n    fn supported_protocol_versions(\u0026self) -\u003e Cow\u003c'static, [ProtocolVersion]\u003e {\n        Cow::Owned(vec![\n            ProtocolVersion::V_2025_11_25,\n            ProtocolVersion::V_2025_03_26,\n            ProtocolVersion::V_2024_11_05,\n        ])\n    }\n\n    async fn list_tools(\n        \u0026self,\n        _request: Option\u003cPaginatedRequestParams\u003e,\n        _context: RequestContext\u003cRoleServer\u003e,\n    ) -\u003e Result\u003cListToolsResult, ErrorData\u003e {\n        let mut state = actual::load_bridge_state(\u0026self.ws.runs_root);\n        actual::record_agent_action(\n            \u0026mut state,\n            \u0026self.client(),\n            \"tools/list\",\n            true,\n            \"外部 Agent 已连接并获取 6 个设计台工具\",\n            None,\n        );\n        let _ = actual::save_bridge_state(\u0026self.ws.runs_root, \u0026state);\n        let mut result = ListToolsResult::default();\n        result.tools = actual::build_author_mcp_tools();\n        Ok(result)\n    }\n\n    async fn call_tool(\n        \u0026self,\n        request: CallToolRequestParams,\n        _context: RequestContext\u003cRoleServer\u003e,\n    ) -\u003e Result\u003cCallToolResponse, ErrorData\u003e {\n        let args = request.arguments.unwrap_or_default();\n        let resp = match request.name.as_ref() {\n            \"cf_desk_overview\" =\u003e self.handle_overview(\u0026args),\n            \"cf_step_xray\" =\u003e self.handle_step_xray(\u0026args),\n            \"cf_slot_read\" =\u003e self.handle_slot_read(\u0026args),\n            \"cf_slot_upsert\" =\u003e self.handle_slot_upsert(\u0026args),\n            \"cf_draft_update\" =\u003e self.handle_draft_update(\u0026args),\n            \"cf_validate_and_export\" =\u003e self.handle_validate_and_export(\u0026args),\n            other =\u003e Self::err_result(\n                \"tool.unknown\",\n                format!(\"Unknown tool `{other}`\"),\n                \"Call tools/list to see the 6 available tools.\",\n            ),\n        };\n        Ok(resp)\n    }\n}\n\n/// 启动作者设计台外部 Agent 控制用 stdio MCP 服务（与打开的 GUI 窗口零文件锁冲突）。\npub fn serve_author_mcp(author_config_path: \u0026Path) -\u003e Result\u003c(), String\u003e {\n    let ws = Arc::new(AuthorWorkspace::open(author_config_path)?);\n    let server = AuthorMcpServer {\n        ws,\n        client_name: Arc::new(Mutex::new(\"External MCP Agent\".to_owned())),\n    };\n    let runtime = tokio::runtime::Builder::new_current_thread()\n        .enable_all()\n        .build()\n        .map_err(|e| format!(\"创建 Tokio 运行时失败：{e}\"))?;\n    runtime.block_on(async move {\n        let (stdin, stdout) = rmcp::transport::stdio();\n        let service = match server.serve((stdin, stdout)).await {\n            Ok(service) =\u003e service,\n            Err(\n                ServerInitializeError::ConnectionClosed(_)\n                | ServerInitializeError::ExpectedInitializeRequest(None),\n            ) =\u003e return Ok(()),\n            Err(e) =\u003e return Err(format!(\"Author MCP 初始化失败：{e}\")),\n        };\n        match service.waiting().await {\n            Ok(QuitReason::Closed | QuitReason::Cancelled) =\u003e Ok(()),\n            Ok(other) =\u003e Err(format!(\"Author MCP 异常结束：{other:?}\")),\n            Err(e) =\u003e Err(format!(\"Author MCP 会话错误：{e}\")),\n        }\n    })\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/author_desk/author_agent/ports/room.json",
            "text": "{\n  \"id\": \"C3c\",\n  \"name\": \"设计台透视与代理控制\",\n  \"status\": \"已填示例\",\n  \"summary\": \"承接卡带三档自由度契约（slots.json: locked/slot/vibe）、源码节点透视（Recipe X-Ray）、有界插槽强校验写入，以及面向外部 AI Agent 的低学习成本 6 工具 stdio MCP 服务与实时 GUI 桥接。\",\n  \"inputs\": [\n    \"author.json 工作区路径、卡带目录内的 slots.json 与伴随源码/模板样例\",\n    \"外部 AI Agent 发来的 stdio MCP 2025-11-25 工具调用或设计台 GUI 的透视/同步请求\"\n  ],\n  \"outputs\": [\n    \"含三档自由度、源码行号片段与样例模板的节点透视报告（relay.xray/1）\",\n    \"经强契约校验的新插槽文件与实时同步给设计台画布的共享草稿状态（author-agent-bridge.json）\",\n    \"经 C1 校验与 C2a 整包复验的便携卡带包导出结果\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"读取并静态校验工作区卡带结构与执行拓扑序\",\n      \"when\": \"Agent 调用 cf_desk_overview 或初始化共享草稿时\"\n    },\n    {\n      \"to\": \"C3a\",\n      \"kind\": \"call\",\n      \"what\": \"对共享草稿执行实时校验并一键导出经 C2a 复验的便携目录卡带包\",\n      \"when\": \"Agent 调用 cf_draft_update 或 cf_validate_and_export 时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"call\",\n      \"what\": \"校验新增步骤标识合法性并守住安全路径边界\",\n      \"when\": \"Agent 通过 cf_draft_update 新增步骤时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"节点源码透视、有界插槽校验与外部 Agent stdio MCP 会话各自围绕同一套「人机协同改卡」契约运转，但与 C3a 离线打包器和 R4 运行实例锁完全不同，单独成房后可与打开的设计台 GUI 零锁冲突协同。\",\n    \"这间房负责什么\": \"解析 slots.json、提取步骤源码片段、校验并写入插槽 JSON、持久化共享桥接文件 author-agent-bridge.json，以及提供 6 个低学习成本 MCP 工具。\",\n    \"相邻房间负责什么\": \"C3 负责把桌面 IPC 路由给本房；C3a 负责最终便携包组装与 C2a 复验；B1 负责暴露 author-mcp 命令行子入口。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/author_desk/author_agent/code/impl.rs",
            "text": "//! C3c 设计台透视与代理控制 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 职责：\n//! 1. 解析卡带三档自由度契约（slots.json: locked / slot / vibe）与源码函数透视（Recipe X-Ray）；\n//! 2. 强校验并安全写入有界插槽（如 templates/*.json、feeds.json）；\n//! 3. 维护设计台 GUI 与外部 Agent MCP 共享的实时桥接状态（author-agent-bridge.json，零锁冲突）；\n//! 4. 构造低学习成本的 6 个设计台 MCP 工具契约与 AI 微调指引包。\n\nuse rmcp::model::{Tool, ToolAnnotations};\nuse serde::{Deserialize, Serialize};\nuse serde_json::{Map, Value, json};\nuse std::{\n    fs,\n    path::{Path, PathBuf},\n    time::{SystemTime, UNIX_EPOCH},\n};\n\nconst BRIDGE_FILE_NAME: \u0026str = \"author-agent-bridge.json\";\nconst MAX_RECENT_ACTIONS: usize = 20;\nconst AGENT_ONLINE_TTL_SECS: u64 = 180;\n\npub fn now_epoch_secs() -\u003e u64 {\n    SystemTime::now()\n        .duration_since(UNIX_EPOCH)\n        .unwrap_or_default()\n        .as_secs()\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct AgentActionLog {\n    pub epoch: u64,\n    pub tool: String,\n    pub ok: bool,\n    pub summary: String,\n    #[serde(default)]\n    pub target: Option\u003cString\u003e,\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize, Default)]\npub struct AgentConnectionMeta {\n    #[serde(default)]\n    pub client_name: String,\n    #[serde(default)]\n    pub last_seen_epoch: u64,\n    #[serde(default)]\n    pub last_tool: String,\n    #[serde(default)]\n    pub last_summary: String,\n    #[serde(default)]\n    pub recent_actions: Vec\u003cAgentActionLog\u003e,\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize, Default)]\npub struct AuthorBridgeState {\n    #[serde(default)]\n    pub revision: u64,\n    #[serde(default)]\n    pub active_card_id: String,\n    #[serde(default)]\n    pub agent: AgentConnectionMeta,\n    #[serde(default)]\n    pub draft: Option\u003cValue\u003e,\n    #[serde(default)]\n    pub last_validation: Option\u003cValue\u003e,\n    #[serde(default)]\n    pub last_export: Option\u003cValue\u003e,\n    #[serde(default)]\n    pub highlighted_step_id: Option\u003cString\u003e,\n    #[serde(default)]\n    pub highlighted_slot_id: Option\u003cString\u003e,\n}\n\npub fn bridge_file_path(runs_root: \u0026Path) -\u003e PathBuf {\n    let name = runs_root\n        .file_name()\n        .map(|n| format!(\"{}-agent-bridge.json\", n.to_string_lossy()))\n        .unwrap_or_else(|| BRIDGE_FILE_NAME.to_owned());\n    runs_root.parent().unwrap_or(runs_root).join(name)\n}\n\npub fn load_bridge_state(runs_root: \u0026Path) -\u003e AuthorBridgeState {\n    let path = bridge_file_path(runs_root);\n    fs::read_to_string(\u0026path)\n        .ok()\n        .and_then(|raw| serde_json::from_str::\u003cAuthorBridgeState\u003e(\u0026raw).ok())\n        .unwrap_or_default()\n}\n\npub fn save_bridge_state(runs_root: \u0026Path, state: \u0026AuthorBridgeState) -\u003e Result\u003c(), String\u003e {\n    let target = bridge_file_path(runs_root);\n    let parent = target.parent().unwrap_or(runs_root);\n    fs::create_dir_all(parent).map_err(|e| format!(\"创建桥接目录失败：{e}\"))?;\n    let tmp = parent.join(format!(\n        \".{BRIDGE_FILE_NAME}.{}.{}.tmp\",\n        std::process::id(),\n        now_epoch_secs()\n    ));\n    let bytes = serde_json::to_vec_pretty(state).map_err(|e| format!(\"序列化桥接状态失败：{e}\"))?;\n    fs::write(\u0026tmp, \u0026bytes).map_err(|e| format!(\"写入桥接临时文件失败：{e}\"))?;\n    if fs::rename(\u0026tmp, \u0026target).is_err() {\n        let _ = fs::remove_file(\u0026tmp);\n        fs::write(\u0026target, \u0026bytes).map_err(|e| format!(\"更新桥接状态失败：{e}\"))?;\n    }\n    Ok(())\n}\n\npub fn record_agent_action(\n    state: \u0026mut AuthorBridgeState,\n    client_name: \u0026str,\n    tool: \u0026str,\n    ok: bool,\n    summary: impl Into\u003cString\u003e,\n    target: Option\u003cString\u003e,\n) {\n    let now = now_epoch_secs();\n    let summary_str = summary.into();\n    state.revision = state.revision.saturating_add(1);\n    if !client_name.trim().is_empty() {\n        state.agent.client_name = client_name.trim().to_owned();\n    } else if state.agent.client_name.is_empty() {\n        state.agent.client_name = \"MCP Agent\".to_owned();\n    }\n    state.agent.last_seen_epoch = now;\n    state.agent.last_tool = tool.to_owned();\n    state.agent.last_summary = summary_str.clone();\n    state.agent.recent_actions.insert(\n        0,\n        AgentActionLog {\n            epoch: now,\n            tool: tool.to_owned(),\n            ok,\n            summary: summary_str,\n            target,\n        },\n    );\n    state.agent.recent_actions.truncate(MAX_RECENT_ACTIONS);\n}\n\npub fn is_agent_connected(state: \u0026AuthorBridgeState) -\u003e bool {\n    let now = now_epoch_secs();\n    state.agent.last_seen_epoch \u003e 0 \u0026\u0026 now.saturating_sub(state.agent.last_seen_epoch) \u003c= AGENT_ONLINE_TTL_SECS\n}\n\n/// 校验简单的安全标识（小写字母/数字/短横线/下划线），防止目录穿越。\npub fn is_safe_item_slug(slug: \u0026str) -\u003e bool {\n    let bytes = slug.as_bytes();\n    if bytes.is_empty() || bytes.len() \u003e 48 {\n        return false;\n    }\n    let first = bytes[0];\n    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {\n        return false;\n    }\n    bytes\n        .iter()\n        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')\n}\n\n/// 读取卡带目录下的 slots.json（如果不存在则返回 None）。\npub fn load_slots_manifest(cards_root: \u0026Path) -\u003e Option\u003cValue\u003e {\n    let path = cards_root.join(\"slots.json\");\n    let raw = fs::read_to_string(path).ok()?;\n    let val: Value = serde_json::from_str(\u0026raw).ok()?;\n    (val[\"schema\"] == \"relay.slots/1\").then_some(val)\n}\n\n/// 在伴随脚本（如 server.py）中按函数名定位实现片段（包含紧邻的 @mcp.tool 装饰器，最多 65 行）。\npub fn extract_source_snippet(cards_root: \u0026Path, rel_file: \u0026str, symbol: \u0026str) -\u003e Option\u003cValue\u003e {\n    if rel_file.contains(\"..\") || rel_file.starts_with('/') || rel_file.contains('\\\\') {\n        return None;\n    }\n    let full = cards_root.join(rel_file);\n    let content = fs::read_to_string(\u0026full).ok()?;\n    let lines: Vec\u003c\u0026str\u003e = content.lines().collect();\n    let needles = [\n        format!(\"def {symbol}(\"),\n        format!(\"async def {symbol}(\"),\n        format!(\"function {symbol}(\"),\n        format!(\"fn {symbol}(\"),\n    ];\n    let mut def_idx = None;\n    for (idx, line) in lines.iter().enumerate() {\n        let trimmed = line.trim_start();\n        if needles.iter().any(|n| trimmed.starts_with(n)) {\n            def_idx = Some(idx);\n            break;\n        }\n    }\n    let def_idx = def_idx?;\n\n    // 向上回溯紧邻的装饰器行（例如 @mcp.tool()）\n    let mut start_idx = def_idx;\n    while start_idx \u003e 0 {\n        let prev = lines[start_idx - 1].trim();\n        if prev.starts_with('@') || prev.starts_with(\"# ===\") {\n            start_idx -= 1;\n        } else {\n            break;\n        }\n    }\n\n    // 向下找到下一个顶层 def/@/class 或最多 60 行\n    let mut end_idx = (def_idx + 1).min(lines.len());\n    let max_end = (start_idx + 60).min(lines.len());\n    while end_idx \u003c max_end {\n        let raw = lines[end_idx];\n        let trimmed = raw.trim();\n        if end_idx \u003e def_idx + 1\n            \u0026\u0026 !raw.starts_with(' ')\n            \u0026\u0026 !raw.starts_with('\\t')\n            \u0026\u0026 (trimmed.starts_with(\"def \")\n                || trimmed.starts_with(\"async def \")\n                || trimmed.starts_with(\"@mcp.tool\")\n                || trimmed.starts_with(\"class \")\n                || trimmed.starts_with(\"if __name__\"))\n        {\n            break;\n        }\n        end_idx += 1;\n    }\n    while end_idx \u003e start_idx + 1 \u0026\u0026 lines[end_idx - 1].trim().is_empty() {\n        end_idx -= 1;\n    }\n\n    let snippet = lines[start_idx..end_idx].join(\"\\n\");\n    let truncated = end_idx == max_end \u0026\u0026 end_idx \u003c lines.len();\n    Some(json!({\n        \"file\": rel_file,\n        \"abs_path\": full.to_string_lossy(),\n        \"symbol\": symbol,\n        \"start_line\": start_idx + 1,\n        \"end_line\": end_idx,\n        \"truncated\": truncated,\n        \"snippet\": snippet\n    }))\n}\n\nfn list_slot_items(cards_root: \u0026Path, slot: \u0026Value) -\u003e Vec\u003cValue\u003e {\n    let kind = slot[\"kind\"].as_str().unwrap_or(\"\");\n    let mut items = Vec::new();\n    if kind == \"directory_json\" {\n        let Some(dir_rel) = slot[\"dir\"].as_str() else {\n            return items;\n        };\n        if dir_rel.contains(\"..\") || dir_rel.starts_with('/') || dir_rel.contains('\\\\') {\n            return items;\n        }\n        let dir = cards_root.join(dir_rel);\n        let Ok(entries) = fs::read_dir(\u0026dir) else {\n            return items;\n        };\n        let mut paths: Vec\u003cPathBuf\u003e = entries\n            .flatten()\n            .map(|e| e.path())\n            .filter(|p| p.is_file() \u0026\u0026 p.extension().and_then(|s| s.to_str()) == Some(\"json\"))\n            .collect();\n        paths.sort();\n        for path in paths {\n            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {\n                continue;\n            };\n            let rel = format!(\"{dir_rel}/{stem}.json\");\n            let parsed = fs::read_to_string(\u0026path)\n                .ok()\n                .and_then(|s| serde_json::from_str::\u003cValue\u003e(\u0026s).ok());\n            let display = parsed\n                .as_ref()\n                .and_then(|v| v[\"display_name\"].as_str())\n                .unwrap_or(stem)\n                .to_owned();\n            items.push(json!({\n                \"id\": stem,\n                \"display_name\": display,\n                \"path\": rel,\n                \"content\": parsed\n            }));\n        }\n    } else if kind == \"single_json\" {\n        if let Some(file_rel) = slot[\"file\"].as_str() {\n            if !file_rel.contains(\"..\") \u0026\u0026 !file_rel.starts_with('/') \u0026\u0026 !file_rel.contains('\\\\') {\n                let path = cards_root.join(file_rel);\n                let parsed = fs::read_to_string(\u0026path)\n                    .ok()\n                    .and_then(|s| serde_json::from_str::\u003cValue\u003e(\u0026s).ok());\n                items.push(json!({\n                    \"id\": slot[\"id\"].as_str().unwrap_or(\"file\"),\n                    \"display_name\": slot[\"title\"].as_str().unwrap_or(file_rel),\n                    \"path\": file_rel,\n                    \"content\": parsed\n                }));\n            }\n        }\n    }\n    items\n}\n\n/// 生成整张卡带的透视报告（每步自由度 + 源码片段 + 有界插槽与真实样例）。\npub fn build_card_xray(cards_root: \u0026Path, card: \u0026Value) -\u003e Value {\n    let slots_doc = load_slots_manifest(cards_root);\n    let has_server_py = cards_root.join(\"server.py\").is_file();\n\n    let mut slots_out = Vec::new();\n    if let Some(arr) = slots_doc.as_ref().and_then(|d| d[\"slots\"].as_array()) {\n        for slot in arr {\n            let items = list_slot_items(cards_root, slot);\n            let sample_preview = items.first().and_then(|i| i[\"content\"].clone().into());\n            slots_out.push(json!({\n                \"id\": slot[\"id\"],\n                \"title\": slot[\"title\"],\n                \"freedom\": slot[\"freedom\"].as_str().unwrap_or(\"slot\"),\n                \"kind\": slot[\"kind\"],\n                \"dir\": slot.get(\"dir\").cloned().unwrap_or(Value::Null),\n                \"file\": slot.get(\"file\").cloned().unwrap_or(Value::Null),\n                \"input_key\": slot.get(\"input_key\").cloned().unwrap_or(Value::Null),\n                \"description\": slot[\"description\"],\n                \"required_keys\": slot.get(\"required_keys\").cloned().unwrap_or_else(|| json!([])),\n                \"rgb_keys\": slot.get(\"rgb_keys\").cloned().unwrap_or_else(|| json!([])),\n                \"enum_values\": slot.get(\"enum_values\").cloned().unwrap_or_else(|| json!({})),\n                \"field_hints\": slot.get(\"field_hints\").cloned().unwrap_or_else(|| json!({})),\n                \"vibe_guidance\": slot[\"vibe_guidance\"],\n                \"items\": items,\n                \"sample_preview\": sample_preview,\n            }));\n        }\n    }\n\n    let mut steps_map = Map::new();\n    let tools = card[\"tools\"].as_object();\n    for step in card[\"steps\"].as_array().into_iter().flatten() {\n        let Some(step_id) = step[\"id\"].as_str() else {\n            continue;\n        };\n        let tool_alias = step[\"tool\"].as_str().unwrap_or(\"\");\n        let tool_def = tools.and_then(|m| m.get(tool_alias));\n        let tool_name = tool_def.and_then(|t| t[\"name\"].as_str()).unwrap_or(tool_alias);\n        let meta = slots_doc\n            .as_ref()\n            .and_then(|d| d[\"steps\"].get(step_id));\n\n        let freedom = meta\n            .and_then(|m| m[\"freedom\"].as_str())\n            .unwrap_or(\"locked\");\n        let label = meta\n            .and_then(|m| m[\"label\"].as_str())\n            .unwrap_or(match freedom {\n                \"slot\" =\u003e \"有界插槽\",\n                \"vibe\" =\u003e \"AI 现场生成口\",\n                _ =\u003e \"固定配方\",\n            });\n        let summary = meta\n            .and_then(|m| m[\"summary\"].as_str())\n            .unwrap_or(\"按卡带工具契约执行该步骤。\");\n        let impl_file = meta\n            .and_then(|m| m[\"impl_file\"].as_str())\n            .or(if has_server_py { Some(\"server.py\") } else { None });\n        let impl_symbol = meta\n            .and_then(|m| m[\"impl_symbol\"].as_str())\n            .unwrap_or(tool_name);\n        let source = impl_file.and_then(|f| extract_source_snippet(cards_root, f, impl_symbol));\n        let slot_ids = meta\n            .and_then(|m| m[\"slot_ids\"].clone().into())\n            .unwrap_or_else(|| json!([]));\n        let vibe_guidance = meta\n            .and_then(|m| m[\"vibe_guidance\"].as_str())\n            .unwrap_or(\"如需微调该步骤，请结合源码片段与输入输出契约向外部 AI 提出具体改动范围。\");\n        let output_contract = meta\n            .and_then(|m| m.get(\"output_contract\").cloned())\n            .unwrap_or(Value::Null);\n\n        steps_map.insert(\n            step_id.to_owned(),\n            json!({\n                \"step_id\": step_id,\n                \"freedom\": freedom,\n                \"label\": label,\n                \"summary\": summary,\n                \"tool_alias\": tool_alias,\n                \"tool_name\": tool_name,\n                \"slot_ids\": slot_ids,\n                \"vibe_guidance\": vibe_guidance,\n                \"output_contract\": output_contract,\n                \"source\": source,\n            }),\n        );\n    }\n\n    json!({\n        \"schema\": \"relay.xray/1\",\n        \"card_id\": card[\"id\"],\n        \"cards_root\": cards_root.to_string_lossy(),\n        \"has_slots_manifest\": slots_doc.is_some(),\n        \"summary\": slots_doc.as_ref().and_then(|d| d[\"summary\"].as_str()).unwrap_or(\"\"),\n        \"steps\": steps_map,\n        \"slots\": slots_out,\n    })\n}\n\n/// 按 slots.json 强契约校验并写入一个有界插槽文件（返回写入路径与关联的 input_key）。\npub fn validate_and_write_slot_item(\n    cards_root: \u0026Path,\n    slot_id: \u0026str,\n    item_id: Option\u003c\u0026str\u003e,\n    mut content: Value,\n) -\u003e Result\u003cValue, String\u003e {\n    let slots_doc = load_slots_manifest(cards_root)\n        .ok_or_else(|| \"当前卡带未声明 slots.json 有界插槽契约\".to_owned())?;\n    let slot = slots_doc[\"slots\"]\n        .as_array()\n        .and_then(|arr| arr.iter().find(|s| s[\"id\"].as_str() == Some(slot_id)))\n        .ok_or_else(|| format!(\"未找到插槽 `{slot_id}`，请先调用 cf_desk_overview 查看可用 slots\"))?;\n\n    let obj = content\n        .as_object_mut()\n        .ok_or_else(|| \"content 必须是 JSON 对象\".to_owned())?;\n\n    let kind = slot[\"kind\"].as_str().unwrap_or(\"\");\n    let (target_rel, final_item_id) = if kind == \"directory_json\" {\n        let dir_rel = slot[\"dir\"]\n            .as_str()\n            .filter(|d| !d.contains(\"..\") \u0026\u0026 !d.starts_with('/') \u0026\u0026 !d.contains('\\\\'))\n            .ok_or_else(|| \"插槽目录配置非法\".to_owned())?;\n        let raw_id = item_id\n            .filter(|s| !s.trim().is_empty())\n            .map(str::to_owned)\n            .or_else(|| obj.get(\"id\").and_then(Value::as_str).map(str::to_owned))\n            .ok_or_else(|| \"directory_json 类型插槽必须提供 item_id（或在 content.id 中指定）\".to_owned())?;\n        if !is_safe_item_slug(\u0026raw_id) {\n            return Err(format!(\n                \"item_id `{raw_id}` 非法：只允许 1~48 位小写英文/数字/短横线/下划线，且须以字母或数字开头\"\n            ));\n        }\n        obj.insert(\"id\".to_owned(), Value::String(raw_id.clone()));\n        (format!(\"{dir_rel}/{raw_id}.json\"), raw_id)\n    } else if kind == \"single_json\" {\n        let file_rel = slot[\"file\"]\n            .as_str()\n            .filter(|f| !f.contains(\"..\") \u0026\u0026 !f.starts_with('/') \u0026\u0026 !f.contains('\\\\'))\n            .ok_or_else(|| \"插槽文件路径配置非法\".to_owned())?;\n        (file_rel.to_owned(), slot_id.to_owned())\n    } else {\n        return Err(format!(\"不支持的插槽类型 `{kind}`\"));\n    };\n\n    // 1. 必填键校验\n    if let Some(req_keys) = slot[\"required_keys\"].as_array() {\n        let mut missing = Vec::new();\n        for key in req_keys.iter().filter_map(Value::as_str) {\n            if !obj.contains_key(key) {\n                missing.push(key);\n            }\n        }\n        if !missing.is_empty() {\n            return Err(format!(\n                \"缺少必填字段：{}（请先调用 cf_slot_read 查看样例模板字段）\",\n                missing.join(\", \")\n            ));\n        }\n    }\n\n    // 2. RGB [0..255, 0..255, 0..255] 三元组校验\n    if let Some(rgb_keys) = slot[\"rgb_keys\"].as_array() {\n        for key in rgb_keys.iter().filter_map(Value::as_str) {\n            let valid_rgb = obj\n                .get(key)\n                .and_then(Value::as_array)\n                .is_some_and(|arr| {\n                    arr.len() == 3\n                        \u0026\u0026 arr\n                            .iter()\n                            .all(|v| v.as_u64().is_some_and(|n| n \u003c= 255))\n                });\n            if !valid_rgb {\n                return Err(format!(\n                    \"颜色字段 `{key}` 必须是 3 个 0~255 整数组成的 RGB 数组，例如 [249, 249, 247]\"\n                ));\n            }\n        }\n    }\n\n    // 3. 枚举值校验\n    if let Some(enum_map) = slot[\"enum_values\"].as_object() {\n        for (key, allowed) in enum_map {\n            let allowed_list: Vec\u003c\u0026str\u003e = allowed\n                .as_array()\n                .map(|a| a.iter().filter_map(Value::as_str).collect())\n                .unwrap_or_default();\n            let actual = obj.get(key).and_then(Value::as_str).unwrap_or(\"\");\n            if !allowed_list.contains(\u0026actual) {\n                return Err(format!(\n                    \"字段 `{key}` 的值 `{actual}` 不在允许枚举中，可选值：{}\",\n                    allowed_list.join(\" / \")\n                ));\n            }\n        }\n    }\n\n    let full_path = target_rel\n        .split('/')\n        .fold(cards_root.to_path_buf(), |acc, seg| acc.join(seg));\n    if let Some(parent) = full_path.parent() {\n        fs::create_dir_all(parent).map_err(|e| format!(\"创建插槽目录失败：{e}\"))?;\n    }\n    let pretty = serde_json::to_string_pretty(\u0026content).map_err(|e| e.to_string())?;\n    fs::write(\u0026full_path, format!(\"{pretty}\\n\")).map_err(|e| format!(\"写入插槽文件失败：{e}\"))?;\n\n    Ok(json!({\n        \"ok\": true,\n        \"slot_id\": slot_id,\n        \"item_id\": final_item_id,\n        \"path\": target_rel,\n        \"abs_path\": full_path.to_string_lossy().trim_start_matches(r\"\\\\?\\\"),\n        \"input_key\": slot.get(\"input_key\").cloned().unwrap_or(Value::Null),\n        \"content\": content,\n    }))\n}\n\n/// 构造低学习成本的 6 个作者设计台 MCP 工具列表。\npub fn build_author_mcp_tools() -\u003e Vec\u003cTool\u003e {\n    let tool = |name: \u0026'static str, desc: \u0026'static str, schema: Value, read_only: bool| {\n        Tool::new(name, desc, schema.as_object().expect(\"object schema\").clone()).with_annotations(\n            ToolAnnotations::new()\n                .read_only(read_only)\n                .destructive(false)\n                .idempotent(read_only)\n                .open_world(false),\n        )\n    };\n\n    vec![\n        tool(\n            \"cf_desk_overview\",\n            \"Start here! One-call overview of the open CartridgeFlow Author Desk: active card topology, each step's freedom tier (locked/slot/vibe), declared bounded slots \u0026 samples, and current public/fixed input boundaries.\",\n            json!({\n                \"type\": \"object\",\n                \"properties\": {\n                    \"card_id\": {\"type\": \"string\", \"description\": \"Optional card ID; defaults to the first/active card.\"}\n                },\n                \"additionalProperties\": false\n            }),\n            true,\n        ),\n        tool(\n            \"cf_step_xray\",\n            \"Inspect a specific step's real internal implementation (source file, line numbers, code snippet), freedom tier, input/output contract, and associated slot IDs.\",\n            json!({\n                \"type\": \"object\",\n                \"properties\": {\n                    \"step_id\": {\"type\": \"string\", \"description\": \"Step ID from cf_desk_overview (e.g. render_video).\"},\n                    \"card_id\": {\"type\": \"string\", \"description\": \"Optional card ID.\"}\n                },\n                \"required\": [\"step_id\"],\n                \"additionalProperties\": false\n            }),\n            true,\n        ),\n        tool(\n            \"cf_slot_read\",\n            \"Read a bounded slot's contract (required_keys, rgb_keys, enum_values, vibe_guidance) and full JSON content of existing sample items so you can author a new item accurately.\",\n            json!({\n                \"type\": \"object\",\n                \"properties\": {\n                    \"slot_id\": {\"type\": \"string\", \"description\": \"Slot ID from cf_desk_overview (e.g. motion_template).\"},\n                    \"item_id\": {\"type\": \"string\", \"description\": \"Optional specific item ID to focus on.\"}\n                },\n                \"required\": [\"slot_id\"],\n                \"additionalProperties\": false\n            }),\n            true,\n        ),\n        tool(\n            \"cf_slot_upsert\",\n            \"Create or update a bounded slot JSON item (e.g. a new motion template in templates/\u003citem_id\u003e.json). Automatically validates against the slot schema, updates choices in the live Author Desk draft, and optionally sets it as the default value.\",\n            json!({\n                \"type\": \"object\",\n                \"properties\": {\n                    \"slot_id\": {\"type\": \"string\", \"description\": \"Target slot ID (e.g. motion_template).\"},\n                    \"item_id\": {\"type\": \"string\", \"description\": \"Lowercase slug for directory_json slots (e.g. warm-paper-editorial).\"},\n                    \"content\": {\"type\": \"object\", \"description\": \"Complete JSON object matching the slot's required_keys and types.\"},\n                    \"set_as_default\": {\"type\": \"boolean\", \"description\": \"If true, also sets this item_id as the default value for the slot's linked input_key in the live draft.\"}\n                },\n                \"required\": [\"slot_id\", \"content\"],\n                \"additionalProperties\": false\n            }),\n            false,\n        ),\n        tool(\n            \"cf_draft_update\",\n            \"Modify the live Author Desk draft: update title/export_name/steward_note, toggle public/fixed input boundaries and defaults (input_updates), or adjust step topology. Syncs live to the desktop canvas.\",\n            json!({\n                \"type\": \"object\",\n                \"properties\": {\n                    \"title\": {\"type\": \"string\", \"description\": \"Optional new display title for the card.\"},\n                    \"export_name\": {\"type\": \"string\", \"description\": \"Optional export folder slug (ASCII letters/digits/hyphens).\"},\n                    \"steward_note\": {\"type\": \"string\", \"description\": \"Optional business focus note for the default instance steward.\"},\n                    \"input_updates\": {\n                        \"type\": \"array\",\n                        \"description\": \"Partial updates to input fields by key. When setting public=false, the field's default value is locked into fixed_inputs and hidden from the client runtime form.\",\n                        \"items\": {\n                            \"type\": \"object\",\n                            \"properties\": {\n                                \"key\": {\"type\": \"string\"},\n                                \"public\": {\"type\": \"boolean\"},\n                                \"default\": {\"type\": \"string\"},\n                                \"label\": {\"type\": \"string\"},\n                                \"choices\": {\"type\": \"array\", \"items\": {\"type\": \"string\"}}\n                            },\n                            \"required\": [\"key\"],\n                            \"additionalProperties\": false\n                        }\n                    },\n                    \"add_step\": {\n                        \"type\": \"object\",\n                        \"description\": \"Optional new step to append (id, tool, optional dep_step).\",\n                        \"properties\": {\n                            \"id\": {\"type\": \"string\"},\n                            \"tool\": {\"type\": \"string\"},\n                            \"dep_step\": {\"type\": \"string\"}\n                        },\n                        \"required\": [\"id\", \"tool\"],\n                        \"additionalProperties\": false\n                    }\n                },\n                \"additionalProperties\": false\n            }),\n            false,\n        ),\n        tool(\n            \"cf_validate_and_export\",\n            \"Validate the live draft via C1 card rules + view contract; set export=true to write a portable relay.package/1 directory (named \u003cexport_name\u003e-\u003ctimestamp\u003e-\u003cseq\u003e) and automatically verify it with C2a package_inspect.\",\n            json!({\n                \"type\": \"object\",\n                \"properties\": {\n                    \"export\": {\"type\": \"boolean\", \"description\": \"When true, exports a portable package and runs C2a verification.\"},\n                    \"export_name\": {\"type\": \"string\", \"description\": \"Optional prefix slug for the exported folder name (a unique timestamp-seq suffix is appended automatically).\"}\n                },\n                \"additionalProperties\": false\n            }),\n            false,\n        ),\n    ]\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/author_desk/author_agent/docs/room.md",
            "text": "# 设计台透视与代理控制（C3c）\n\n把“作者看清内部实现”、“有界插槽/AI 现场生成边界”与“外部 AI Agent 低成本控制设计台”收口到同一间房：\n\n- **三档自由度与源码透视（`code/impl.rs`）**：解析 `slots.json`（`locked` 固定配方 / `slot` 有界插槽 / `vibe` AI 现场生成口），自动从 `server.py` 提取步骤函数源码片段与行号，并列出插槽样例 JSON 与必填字段契约。\n- **零锁冲突双端桥接**：通过与 `runs_root` 同级的 `\u003cruns_root\u003e-agent-bridge.json` 原子同步 Agent 连接状态、最近调用日志与共享草稿（不污染 `R3a` 记录库目录），外部 Agent 随时通过 `cartridgeflow-relay author-mcp --config \u003cauthor.json\u003e` 接入，绝不与已打开的 `relay-author.exe` 抢占 `R3a` 排他锁。\n- **低学习成本 6 工具 MCP**：`cf_desk_overview` → `cf_step_xray` / `cf_slot_read` → `cf_slot_upsert` / `cf_draft_update` → `cf_validate_and_export`，每次返回自带 `next_hint`，空白子代理无需读任何文档即可 3~5 步完成改稿与打包。\n"
          }
        ]
      }
    },
    {
      "id": "C3a",
      "name": "卡带编排与导出",
      "status": "已填示例",
      "summary": "承接作者开发台的可视化草稿编辑、公开/固定参数边界整理，调用 C1 做实时规则校验，并一键导出带 C2a 闭环复验的便携目录卡带包（relay.package/1）。",
      "inputs": [
        "作者在可视化编排器里编辑的卡带草稿（标题、步骤节点、公开参数与固定参数、管家业务说明）",
        "源卡带目录（收集伴随工具脚本与数据文件）与独立导出父目录"
      ],
      "outputs": [
        "实时 C1 卡带规则校验与公开视图校验结果（含拓扑执行计划与精确错误码）",
        "写盘并通过 C2a 整包复验的便携目录卡带包（含 package_digest 与完整文件清单）"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "实时校验作者编辑中的卡带草稿结构、引用与无环拓扑顺序",
          "when": "作者点击校验草稿或一键导出前"
        },
        {
          "to": "C2a",
          "kind": "call",
          "what": "校验公开表单视图合约并在写盘后对导出的目录包做整包 SHA-256 闭环复验",
          "when": "草稿检查与便携包写盘完成后"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "校验生成的导出文件夹名称符合安全标识规则",
          "when": "拼装导出目录路径时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "把草稿校验、便携包写盘与 C2a 闭环复验事件写入轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "把“作者改草稿、划公开参数边界、打包成可分发目录包”独立成 C3 的子房，和只读蓝图展示与底层运行宿主机彻底解耦，确保客户端 R5 物理上永远接触不到打包改卡带的能力。",
        "这间房负责什么": "组装公开/固定视图、收集伴随文件、生成 manifest.json 与 README.md、安全写出新导出目录并过 C1+C2a 双重验收。",
        "相邻房间负责什么": "C3 负责作者桌面窗口边界与可视化编辑器界面；C1 负责卡带规则体检；C2a 负责便携目录包的整包复验与摘要。"
      },
      "path": "studio/author_desk/author_studio",
      "metadata_path": "studio/author_desk/author_studio/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C3",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/author_desk/author_studio/ports/entry.rs",
            "text": "//! C3a 卡带编排与导出 · 连接入口：组合卡带规则校验(C1)、整包检查(C2a)、安全路径(B4)与轨迹(B5)，\n//! 为作者开发台提供实时草稿校验与一键导出便携目录卡带包（带 C2a 闭环整包复验）。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{card_rules, pkg_inspect, safe_fs, telemetry::TraceCollector};\nuse serde_json::{Value, json};\nuse std::{\n    path::{Path, PathBuf},\n    sync::atomic::{AtomicU64, Ordering},\n    time::{SystemTime, UNIX_EPOCH},\n};\n\npub use actual::{DraftPackageSpec, DraftViewInput, DraftViewOutput};\n\nconst CODE_PATH: \u0026str = \"studio/author_desk/author_studio/code/impl.rs\";\nstatic EXPORT_SEQ: AtomicU64 = AtomicU64::new(1);\n\n/// 实时校验作者在可视化编排器中编辑的卡带草稿（复用 C1 校验规则与 C2a 公开视图边界规则）。\npub fn validate_draft(spec: \u0026DraftPackageSpec, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Value {\n    if let Some(t) = trace {\n        t.enter(\n            \"C3a\",\n            CODE_PATH,\n            json!({\"action\": \"validate_draft\", \"card_id\": spec.card[\"id\"]}),\n        );\n    }\n    let card_bytes = match serde_json::to_vec_pretty(\u0026spec.card) {\n        Ok(b) =\u003e b,\n        Err(e) =\u003e {\n            if let Some(t) = trace {\n                t.fail(\"C3a\", CODE_PATH, \"C3a\", \"draft.serialize\", \u0026e.to_string());\n            }\n            return json!({\"valid\": false, \"error\": {\"code\": \"draft.serialize\", \"message\": e.to_string()}});\n        }\n    };\n    let card_val = match card_rules::validate_card_bytes(\u0026card_bytes, trace) {\n        Ok(card) =\u003e card.validation_json(),\n        Err(err) =\u003e err.public_response(),\n    };\n    if card_val[\"valid\"] != true {\n        if let Some(t) = trace {\n            t.exit(\"C3a\", CODE_PATH, json!({\"valid\": false, \"stage\": \"C1\"}));\n        }\n        return json!({\n            \"valid\": false,\n            \"stage\": \"card_rules\",\n            \"card_validation\": card_val,\n            \"error\": card_val[\"error\"],\n        });\n    }\n\n    let view = match actual::build_view_object(\u0026spec.card, \u0026spec.view_inputs, \u0026spec.view_outputs) {\n        Ok(v) =\u003e v,\n        Err(msg) =\u003e {\n            if let Some(t) = trace {\n                t.exit(\"C3a\", CODE_PATH, json!({\"valid\": false, \"stage\": \"view\"}));\n            }\n            return json!({\n                \"valid\": false,\n                \"stage\": \"view\",\n                \"error\": {\"code\": \"view.invalid\", \"message\": msg},\n            });\n        }\n    };\n\n    if let Err(err) = pkg_inspect::validate_desktop_view(\u0026view, \u0026spec.card) {\n        if let Some(t) = trace {\n            t.exit(\"C3a\", CODE_PATH, json!({\"valid\": false, \"stage\": \"view_contract\"}));\n        }\n        return json!({\n            \"valid\": false,\n            \"stage\": \"view\",\n            \"error\": {\"code\": err.code, \"message\": err.internal_reason},\n        });\n    }\n\n    if let Some(t) = trace {\n        t.exit(\n            \"C3a\",\n            CODE_PATH,\n            json!({\"valid\": true, \"digest\": card_val[\"digest\"], \"plan\": card_val[\"plan\"]}),\n        );\n    }\n    json!({\n        \"valid\": true,\n        \"digest\": card_val[\"digest\"],\n        \"plan\": card_val[\"plan\"],\n        \"view\": view,\n        \"card_validation\": card_val,\n    })\n}\n\n/// 一键导出标准便携目录卡带包（relay.package/1），写盘后立即调用 C2a 整包检查做闭环复验。\npub fn export_portable_package(\n    spec: \u0026DraftPackageSpec,\n    source_cards_root: \u0026Path,\n    exports_parent_dir: \u0026Path,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cValue, String\u003e {\n    if let Some(t) = trace {\n        t.enter(\n            \"C3a\",\n            CODE_PATH,\n            json!({\"action\": \"export_portable_package\", \"card_id\": spec.card[\"id\"]}),\n        );\n    }\n\n    let validation = validate_draft(spec, trace);\n    if validation[\"valid\"] != true {\n        let msg = validation[\"error\"][\"message\"]\n            .as_str()\n            .unwrap_or(\"草稿校验未通过\");\n        if let Some(t) = trace {\n            t.fail(\"C3a\", CODE_PATH, \"C3a\", \"draft.invalid\", msg);\n        }\n        return Err(format!(\"导出中止：{msg}\"));\n    }\n\n    let plan: Vec\u003cString\u003e = validation[\"plan\"]\n        .as_array()\n        .map(|arr| {\n            arr.iter()\n                .filter_map(|v| v.as_str().map(str::to_owned))\n                .collect()\n        })\n        .unwrap_or_default();\n    let view = \u0026validation[\"view\"];\n\n    let companions = actual::collect_companion_files(source_cards_root);\n    let manifest = actual::build_manifest_json(\u0026spec.card, view, \u0026companions)?;\n    let readme = actual::build_readme_markdown(\n        \u0026spec.card,\n        \u0026plan,\n        view,\n        spec.steward_note.as_deref(),\n    );\n\n    let card_bytes = serde_json::to_vec_pretty(\u0026spec.card).map_err(|e| e.to_string())?;\n    let manifest_bytes = serde_json::to_vec_pretty(\u0026manifest).map_err(|e| e.to_string())?;\n\n    let raw_slug = spec\n        .export_name\n        .as_deref()\n        .filter(|s| !s.trim().is_empty())\n        .or_else(|| spec.card[\"id\"].as_str())\n        .unwrap_or(\"exported-card\");\n    let slug = actual::sanitize_export_slug(raw_slug);\n    let ts = SystemTime::now()\n        .duration_since(UNIX_EPOCH)\n        .unwrap_or_default()\n        .as_secs();\n    let seq = EXPORT_SEQ.fetch_add(1, Ordering::Relaxed);\n    let folder_name = format!(\"{slug}-{ts}-{seq}\");\n    if !safe_fs::is_valid_request_id(\u0026folder_name) {\n        return Err(\"生成的导出目录名不合法\".into());\n    }\n    let export_dir: PathBuf = exports_parent_dir.join(\u0026folder_name);\n\n    let files = actual::write_portable_package_dir(\n        \u0026export_dir,\n        \u0026card_bytes,\n        \u0026manifest_bytes,\n        \u0026readme,\n        \u0026companions,\n    )?;\n\n    // 导出后立即走 C2a 整包检查做闭环复验，确保拿到真实可分发的 sha256 整包摘要\n    let inspected = pkg_inspect::package_inspect_traced(\u0026export_dir, trace);\n    if inspected[\"ok\"] != true {\n        let _ = std::fs::remove_dir_all(\u0026export_dir);\n        let msg = inspected[\"error\"][\"message\"]\n            .as_str()\n            .unwrap_or(\"C2a 整包复验失败\");\n        if let Some(t) = trace {\n            t.fail(\"C3a\", CODE_PATH, \"C2a\", \"package.verify_failed\", msg);\n        }\n        return Err(format!(\"导出后的便携包未通过 C2a 整包复验：{msg}\"));\n    }\n\n    let pkg_digest = inspected[\"digest\"].as_str().unwrap_or(\"\").to_owned();\n    let card_digest = inspected[\"card_digest\"].as_str().unwrap_or(\"\").to_owned();\n    let clean_export_dir = export_dir\n        .to_string_lossy()\n        .trim_start_matches(r\"\\\\?\\\")\n        .to_owned();\n    if let Some(t) = trace {\n        t.exit(\n            \"C3a\",\n            CODE_PATH,\n            json!({\n                \"ok\": true,\n                \"export_dir\": clean_export_dir,\n                \"package_digest\": pkg_digest,\n                \"files\": files.len()\n            }),\n        );\n    }\n\n    Ok(json!({\n        \"ok\": true,\n        \"export_dir\": clean_export_dir,\n        \"folder_name\": folder_name,\n        \"package_digest\": pkg_digest,\n        \"card_digest\": card_digest,\n        \"plan\": plan,\n        \"files\": files,\n        \"c2a_verified\": true,\n        \"c2a_inspect\": inspected,\n    }))\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/author_desk/author_studio/ports/room.json",
            "text": "{\n  \"id\": \"C3a\",\n  \"name\": \"卡带编排与导出\",\n  \"status\": \"已填示例\",\n  \"summary\": \"承接作者开发台的可视化草稿编辑、公开/固定参数边界整理，调用 C1 做实时规则校验，并一键导出带 C2a 闭环复验的便携目录卡带包（relay.package/1）。\",\n  \"inputs\": [\n    \"作者在可视化编排器里编辑的卡带草稿（标题、步骤节点、公开参数与固定参数、管家业务说明）\",\n    \"源卡带目录（收集伴随工具脚本与数据文件）与独立导出父目录\"\n  ],\n  \"outputs\": [\n    \"实时 C1 卡带规则校验与公开视图校验结果（含拓扑执行计划与精确错误码）\",\n    \"写盘并通过 C2a 整包复验的便携目录卡带包（含 package_digest 与完整文件清单）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"实时校验作者编辑中的卡带草稿结构、引用与无环拓扑顺序\",\n      \"when\": \"作者点击校验草稿或一键导出前\"\n    },\n    {\n      \"to\": \"C2a\",\n      \"kind\": \"call\",\n      \"what\": \"校验公开表单视图合约并在写盘后对导出的目录包做整包 SHA-256 闭环复验\",\n      \"when\": \"草稿检查与便携包写盘完成后\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"校验生成的导出文件夹名称符合安全标识规则\",\n      \"when\": \"拼装导出目录路径时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"把草稿校验、便携包写盘与 C2a 闭环复验事件写入轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"把“作者改草稿、划公开参数边界、打包成可分发目录包”独立成 C3 的子房，和只读蓝图展示与底层运行宿主机彻底解耦，确保客户端 R5 物理上永远接触不到打包改卡带的能力。\",\n    \"这间房负责什么\": \"组装公开/固定视图、收集伴随文件、生成 manifest.json 与 README.md、安全写出新导出目录并过 C1+C2a 双重验收。\",\n    \"相邻房间负责什么\": \"C3 负责作者桌面窗口边界与可视化编辑器界面；C1 负责卡带规则体检；C2a 负责便携目录包的整包复验与摘要。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/author_desk/author_studio/code/impl.rs",
            "text": "//! C3a 卡带编排与导出 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责作者创作台的可视化草稿规范化、公开/固定参数边界整理，以及便携目录卡带包（relay.package/1）\n//! 清单（manifest.json）、说明（README.md）与目录内容的纯组装逻辑。\n\nuse serde::{Deserialize, Serialize};\nuse serde_json::{Map, Value, json};\nuse std::{\n    collections::{BTreeMap, BTreeSet},\n    fs,\n    path::{Path, PathBuf},\n};\n\n#[derive(Debug, Clone, Deserialize, Serialize)]\npub struct DraftViewInput {\n    pub key: String,\n    pub label: String,\n    pub default: String,\n    #[serde(default)]\n    pub choices: Vec\u003cString\u003e,\n    pub max_chars: usize,\n    #[serde(default = \"default_true\")]\n    pub public: bool,\n}\n\nfn default_true() -\u003e bool {\n    true\n}\n\n#[derive(Debug, Clone, Deserialize, Serialize)]\npub struct DraftViewOutput {\n    pub label: String,\n    pub pointer: String,\n}\n\n#[derive(Debug, Clone, Deserialize, Serialize)]\npub struct DraftPackageSpec {\n    pub card: Value,\n    #[serde(default)]\n    pub view_inputs: Vec\u003cDraftViewInput\u003e,\n    #[serde(default)]\n    pub view_outputs: Vec\u003cDraftViewOutput\u003e,\n    #[serde(default)]\n    pub steward_note: Option\u003cString\u003e,\n    #[serde(default)]\n    pub export_name: Option\u003cString\u003e,\n}\n\n/// 把作者编辑的草稿公开/固定输入列表拆分为标准 relay.package/1 的 `view` 对象。\npub fn build_view_object(\n    card: \u0026Value,\n    view_inputs: \u0026[DraftViewInput],\n    view_outputs: \u0026[DraftViewOutput],\n) -\u003e Result\u003cValue, String\u003e {\n    let mut public_inputs = Vec::new();\n    let mut fixed_inputs = Map::new();\n    let mut seen = BTreeSet::new();\n\n    for item in view_inputs {\n        let key = item.key.trim();\n        if key.is_empty() || !seen.insert(key.to_owned()) {\n            return Err(format!(\"输入字段 `{key}` 为空或重复\"));\n        }\n        if item.public {\n            let max_chars = item.max_chars.clamp(1, 4096);\n            public_inputs.push(json!({\n                \"key\": key,\n                \"label\": if item.label.trim().is_empty() { key } else { item.label.trim() },\n                \"default\": item.default,\n                \"choices\": item.choices,\n                \"max_chars\": max_chars,\n            }));\n        } else {\n            fixed_inputs.insert(key.to_owned(), Value::String(item.default.clone()));\n        }\n    }\n\n    // 兜底：若卡带里声明了某 string 输入但草稿表单未列出，按默认空字符串放入公开列表或忽略非必填项\n    if let Some(decl) = card[\"inputs\"].as_object() {\n        for (k, spec) in decl {\n            if !seen.contains(k) \u0026\u0026 spec[\"required\"] == true \u0026\u0026 spec[\"type\"] == \"string\" {\n                public_inputs.push(json!({\n                    \"key\": k,\n                    \"label\": k,\n                    \"default\": \"\",\n                    \"choices\": [],\n                    \"max_chars\": 256,\n                }));\n            }\n        }\n    }\n\n    let outputs: Vec\u003cValue\u003e = view_outputs\n        .iter()\n        .map(|o| {\n            json!({\n                \"label\": o.label.trim(),\n                \"pointer\": o.pointer.trim(),\n            })\n        })\n        .collect();\n\n    Ok(json!({\n        \"inputs\": public_inputs,\n        \"fixed_inputs\": fixed_inputs,\n        \"outputs\": outputs,\n    }))\n}\n\n/// 扫描源卡带目录中除 card.json / manifest.json 外的可携带辅助文件（最多 32 个普通文件，跳过隐藏目录与符号链接）。\npub fn collect_companion_files(source_root: \u0026Path) -\u003e Vec\u003c(String, Vec\u003cu8\u003e)\u003e {\n    let mut results = Vec::new();\n    let mut stack = vec![(source_root.to_path_buf(), String::new())];\n    while let Some((dir, prefix)) = stack.pop() {\n        let Ok(entries) = fs::read_dir(\u0026dir) else {\n            continue;\n        };\n        for entry in entries.flatten() {\n            if results.len() \u003e= 32 {\n                return results;\n            }\n            let Ok(ft) = entry.file_type() else { continue };\n            if ft.is_symlink() {\n                continue;\n            }\n            let name = entry.file_name().to_string_lossy().into_owned();\n            if name.starts_with('.') || name == \"__pycache__\" {\n                continue;\n            }\n            let rel = if prefix.is_empty() {\n                name.clone()\n            } else {\n                format!(\"{prefix}/{name}\")\n            };\n            if ft.is_dir() {\n                stack.push((entry.path(), rel));\n            } else if ft.is_file() {\n                if matches!(rel.as_str(), \"card.json\" | \"manifest.json\" | \"README.md\") {\n                    continue;\n                }\n                if let Ok(bytes) = fs::read(entry.path()) {\n                    if bytes.len() \u003c= 2 * 1024 * 1024 {\n                        results.push((rel, bytes));\n                    }\n                }\n            }\n        }\n    }\n    results.sort_by(|a, b| a.0.cmp(\u0026b.0));\n    results\n}\n\n/// 根据草稿卡带中声明的 `tools`、伴随文件与 `view`，组装严格符合 `relay.package/1` 的 `manifest.json`。\npub fn build_manifest_json(\n    card: \u0026Value,\n    view: \u0026Value,\n    companion_files: \u0026[(String, Vec\u003cu8\u003e)],\n) -\u003e Result\u003cValue, String\u003e {\n    let mut files = vec![\"card.json\".to_owned(), \"README.md\".to_owned()];\n    for (rel, _) in companion_files {\n        files.push(rel.clone());\n    }\n    files.sort();\n    files.dedup();\n\n    // 按 role 归并工具白名单\n    let mut role_tools: BTreeMap\u003cString, BTreeSet\u003cString\u003e\u003e = BTreeMap::new();\n    if let Some(tools) = card[\"tools\"].as_object() {\n        for (_alias, spec) in tools {\n            if let (Some(role), Some(name)) = (spec[\"role\"].as_str(), spec[\"name\"].as_str()) {\n                role_tools\n                    .entry(role.to_owned())\n                    .or_default()\n                    .insert(name.to_owned());\n            }\n        }\n    }\n\n    let has_server_py = companion_files.iter().any(|(rel, _)| rel == \"server.py\");\n    let mut dependencies = Map::new();\n    let mut roles = Map::new();\n    if !role_tools.is_empty() {\n        dependencies.insert(\n            \"python\".into(),\n            json!(\"Local runner or Python 3.12 MCP tool server provided explicitly by operator.\"),\n        );\n        for (role, tool_set) in role_tools {\n            let args = if has_server_py {\n                json!([{\"literal\": \"-B\"}, {\"file\": \"server.py\"}])\n            } else {\n                json!([{\"literal\": \"--stdio\"}])\n            };\n            roles.insert(\n                role,\n                json!({\n                    \"source\": {\"dependency\": \"python\"},\n                    \"args\": args,\n                    \"tools\": tool_set.into_iter().collect::\u003cVec\u003c_\u003e\u003e(),\n                    \"pass_env\": []\n                }),\n            );\n        }\n    }\n\n    Ok(json!({\n        \"schema\": \"relay.package/1\",\n        \"card\": \"card.json\",\n        \"files\": files,\n        \"dependencies\": dependencies,\n        \"roles\": roles,\n        \"view\": view\n    }))\n}\n\npub fn build_readme_markdown(\n    card: \u0026Value,\n    plan: \u0026[String],\n    view: \u0026Value,\n    steward_note: Option\u003c\u0026str\u003e,\n) -\u003e String {\n    let title = card[\"title\"].as_str().unwrap_or(\"未命名卡带\");\n    let id = card[\"id\"].as_str().unwrap_or(\"card\");\n    let open_keys: Vec\u003c\u0026str\u003e = view[\"inputs\"]\n        .as_array()\n        .map(|arr| {\n            arr.iter()\n                .filter_map(|i| i[\"key\"].as_str())\n                .collect()\n        })\n        .unwrap_or_default();\n    let fixed_keys: Vec\u003c\u0026str\u003e = view[\"fixed_inputs\"]\n        .as_object()\n        .map(|m| m.keys().map(String::as_str).collect())\n        .unwrap_or_default();\n\n    let mut md = format!(\n        \"# {title}（`{id}`）\\n\\n由 CartridgeFlow 作者开发台（C3a）一键导出的便携目录卡带包（`relay.package/1`）。\\n\\n## 执行蓝图\\n- 拓扑顺序：{}\\n- 对外公开参数：{}\\n- 作者锁定固定参数：{}\\n\",\n        plan.join(\" → \"),\n        if open_keys.is_empty() { \"无\".to_owned() } else { open_keys.join(\"、\") },\n        if fixed_keys.is_empty() { \"无\".to_owned() } else { fixed_keys.join(\"、\") },\n    );\n    if let Some(note) = steward_note.map(str::trim).filter(|s| !s.is_empty()) {\n        md.push_str(\u0026format!(\"\\n## 默认实例管家业务关注点\\n{note}\\n\"));\n    }\n    md\n}\n\npub fn sanitize_export_slug(raw: \u0026str) -\u003e String {\n    let cleaned: String = raw\n        .chars()\n        .map(|c| {\n            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {\n                c.to_ascii_lowercase()\n            } else {\n                '-'\n            }\n        })\n        .collect();\n    let trimmed = cleaned.trim_matches('-');\n    if trimmed.is_empty() {\n        \"exported-card\".to_owned()\n    } else {\n        trimmed.chars().take(48).collect()\n    }\n}\n\n/// 将组装好的便携目录包完整写入全新导出目录（绝不覆盖原卡带目录或运行记录保险库）。\npub fn write_portable_package_dir(\n    export_dir: \u0026Path,\n    card_bytes: \u0026[u8],\n    manifest_bytes: \u0026[u8],\n    readme: \u0026str,\n    companion_files: \u0026[(String, Vec\u003cu8\u003e)],\n) -\u003e Result\u003cVec\u003cString\u003e, String\u003e {\n    if export_dir.exists() {\n        return Err(format!(\"导出目录已存在：{}\", export_dir.display()));\n    }\n    fs::create_dir_all(export_dir).map_err(|e| format!(\"创建导出目录失败：{e}\"))?;\n    fs::write(export_dir.join(\"card.json\"), card_bytes)\n        .map_err(|e| format!(\"写入 card.json 失败：{e}\"))?;\n    fs::write(export_dir.join(\"manifest.json\"), manifest_bytes)\n        .map_err(|e| format!(\"写入 manifest.json 失败：{e}\"))?;\n    fs::write(export_dir.join(\"README.md\"), readme.as_bytes())\n        .map_err(|e| format!(\"写入 README.md 失败：{e}\"))?;\n\n    let mut written = vec![\"README.md\".to_owned(), \"card.json\".to_owned(), \"manifest.json\".to_owned()];\n    for (rel, data) in companion_files {\n        let dest: PathBuf = export_dir.join(rel);\n        if let Some(parent) = dest.parent() {\n            fs::create_dir_all(parent).map_err(|e| format!(\"创建伴随文件目录失败：{e}\"))?;\n        }\n        fs::write(\u0026dest, data).map_err(|e| format!(\"写入伴随文件 `{rel}` 失败：{e}\"))?;\n        written.push(rel.clone());\n    }\n    written.sort();\n    Ok(written)\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/author_desk/author_studio/docs/room.md",
            "text": "# 卡带编排与导出（C3a）\n\n这间房把“作者调通一个工作流，再把它封装成可分发给别人用的便携目录卡带包”做成清晰的三步流水线：\n\n1. **草稿体检（调用 C1 + C2a 视图规则）**：作者在界面里增改步骤节点、调整依赖连线或切换某个参数是否对外公开时，随时能跑一遍真正的 `C1` 规则校验——如果手滑连成死循环，立刻标红 `card.cycle`。\n2. **划清公开边界**：作者把允许终端用户改的参数标为「对外公开」，把内部锁定值标为「作者固定」，确保打包后的 `manifest.json` 严格只暴露授权字段。\n3. **写盘 + C2a 闭环复验**：把 `card.json`、`manifest.json`、`README.md` 和同目录伴随工具脚本写进独立的导出文件夹（绝不污染原卡带目录和运行记录保险库），紧接着调用 `C2a` 整包检查拿到真实 `sha256:` 整包摘要，确认别人拿到就能直接 `package prepare` 使用。\n"
          }
        ]
      }
    },
    {
      "id": "C3b",
      "name": "设计台前端总装",
      "status": "组合",
      "summary": "承袭 Gray2/Gray3 暖纸编辑风的作者设计台前端总装房间：唯一持有 Tauri 桌面 IPC 通道（catalog / inspect / author_validate_draft / author_export_package），串联 3 栏布局骨架、草稿状态模型以及 C3b1 画布与 C3b2 检查器两间子房。",
      "inputs": [
        "C3 作者开发台通过 Tauri desktop_request 返回的卡带目录、拓扑校验与导出结果",
        "作者在 3 栏工作台中的选卡、模式切换、步骤编排与一键导出交互"
      ],
      "outputs": [
        "同步给 Tauri 2 打包的纯前端静态资产（author.html / author.css / 模块脚本）",
        "发往 C3 后端的真实 IPC 请求（零原型假数据、零冗余控制项）"
      ],
      "connections": [
        {
          "to": "C3b1",
          "kind": "call",
          "what": "驱动蓝图自由画布渲染 work-card 节点、依赖连线、缩放复位与选点回调",
          "when": "加载卡带、切换巡检/编排模式或草稿步骤变更时"
        },
        {
          "to": "C3b2",
          "kind": "call",
          "what": "驱动右侧停靠检查器渲染节点拆解、草稿步骤编辑、公开参数边界与 C1/C2a 结果卡片",
          "when": "选中画布节点、编辑公开边界或校验/导出返回时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "避免把全部 HTML/CSS/JS 塞进 Rust 后端房间 C3/code/；同时将总装状态与 Tauri IPC 桥和纯视图子房（画布、检查器）解耦，方便独立演进设计台 UI。",
        "这间房负责什么": "维护 3 栏布局骨架、暖纸主题样式、草稿数据模型与唯一 Tauri IPC 传输桥，并从大门装配 C3b1 与 C3b2。",
        "相邻房间负责什么": "C3 负责 Rust 侧作者角色门禁与请求路由；C3b1 负责自由画布几何与连线；C3b2 负责右侧属性表单与校验结果渲染。"
      },
      "path": "studio/author_desk/author_ui",
      "metadata_path": "studio/author_desk/author_ui/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C3",
      "files": {
        "connections": [
          {
            "name": "entry.js",
            "path": "studio/author_desk/author_ui/ports/entry.js",
            "text": "/* C3b 设计台前端总装 · 连接入口\n * 职责：唯一持有 Tauri 宿主 IPC 桥（desktop_request），从大门装配 C3b1 蓝图自由画布 与 C3b2 节点与边界检查器，\n * 并轮询 C3c 实时桥接状态（外部 Agent 连接指示、一键 MCP 配置、Agent 改稿实时同步画布）。 */\n(function (global) {\n  'use strict';\n\n  const shellImpl = typeof require === 'function'\n    ? require('../code/impl.js')\n    : global.CFAuthorShellImpl;\n  const canvasPort = typeof require === 'function'\n    ? require('../canvas/ports/entry.js')\n    : global.CFAuthorCanvas;\n  const inspectorPort = typeof require === 'function'\n    ? require('../inspector/ports/entry.js')\n    : global.CFAuthorInspector;\n\n  function resolveTransport() {\n    if (typeof global.__CF_AUTHOR_TRANSPORT__ === 'function') {\n      return { connected: true, label: '外部测试传输层已注入', invoke: global.__CF_AUTHOR_TRANSPORT__ };\n    }\n    if (typeof global.__TAURI__?.core?.invoke === 'function') {\n      return {\n        connected: true,\n        label: 'Tauri 作者宿主已连接',\n        invoke: (payload) =\u003e global.__TAURI__.core.invoke('desktop_request', { request: payload })\n      };\n    }\n    return {\n      connected: false,\n      label: '未连接 Tauri 宿主',\n      invoke: () =\u003e Promise.reject({ code: 'host.disconnected', message: '请通过 relay-author 桌面宿主打开设计台。' })\n    };\n  }\n\n  function mountAuthorDesk() {\n    const $ = (id) =\u003e document.getElementById(id);\n    const transport = resolveTransport();\n\n    let revision = 0;\n    let mode = 'inspect';\n    let catalogCache = [];\n    let loadedInspect = null;\n    let loadedXray = null;\n    let draftState = null;\n    let bridgeRevision = 0;\n    let lastAgentStatus = null;\n    let highlightedStepId = null;\n\n    function el(tag, text, cls) {\n      const node = document.createElement(tag);\n      if (text) node.textContent = text;\n      if (cls) node.className = cls;\n      return node;\n    }\n\n    function activeCard() {\n      return mode === 'studio' \u0026\u0026 draftState ? draftState.card : loadedInspect?.card || null;\n    }\n\n    function activePlan() {\n      if (mode === 'studio' \u0026\u0026 draftState) return (draftState.card.steps || []).map((s) =\u003e s.id);\n      return loadedInspect?.validation?.plan || [];\n    }\n\n    function setRightTab(tab) {\n      const map = {\n        node: ['rtab-node', 'panel-node'],\n        boundary: ['rtab-boundary', 'panel-boundary'],\n        export: ['rtab-export', 'panel-export'],\n        agent: ['rtab-agent', 'panel-agent']\n      };\n      for (const [key, [btnId, panelId]] of Object.entries(map)) {\n        const on = key === tab;\n        $(btnId).classList.toggle('active', on);\n        $(btnId).setAttribute('aria-selected', String(on));\n        $(panelId).classList.toggle('hidden', !on);\n      }\n      if (tab === 'agent') pollAgentBridge(true);\n    }\n\n    function renderDirectory(ordered, selectedId) {\n      const list = $('directory-list');\n      list.replaceChildren();\n      $('step-count-tag').textContent = `${ordered.length} 步`;\n      ordered.forEach((stepId, idx) =\u003e {\n        const li = document.createElement('li');\n        const btn = el('button', '', `directory-row${stepId === selectedId ? ' selected' : ''}`);\n        btn.type = 'button';\n        btn.append(\n          el('span', String(idx + 1).padStart(2, '0'), 'directory-number'),\n          el('span', stepId, 'directory-name')\n        );\n        btn.addEventListener('click', () =\u003e {\n          setRightTab('node');\n          canvas.select(stepId);\n        });\n        li.append(btn);\n        list.append(li);\n      });\n    }\n\n    function pushDraftToBridge() {\n      if (!transport.connected || !draftState) return;\n      const payload = shellImpl.buildDraftPayload(draftState, {\n        title: $('draft-title').value,\n        exportName: $('draft-export-name').value,\n        stewardNote: $('draft-steward-note').value\n      });\n      transport.invoke({ op: 'author_sync_draft', card_id: draftState.card.id, draft: payload })\n        .then((res) =\u003e { if (res?.revision) bridgeRevision = res.revision; })\n        .catch(() =\u003e {});\n    }\n\n    const draftCallbacks = {\n      onRenameStep(step, nextId) {\n        if (shellImpl.renameStep(draftState, step, nextId)) {\n          pushDraftToBridge();\n          refreshCanvas({ keepPositions: true, selectedId: nextId });\n        }\n      },\n      onChangeTool(step, alias) {\n        step.tool = alias;\n        pushDraftToBridge();\n        refreshCanvas({ keepPositions: true, selectedId: step.id });\n      },\n      onChangeDep(step, depId) {\n        shellImpl.changeStepDependency(step, depId);\n        pushDraftToBridge();\n        refreshCanvas({ keepPositions: true, selectedId: step.id });\n      },\n      onDeleteStep(idx) {\n        if (shellImpl.deleteStep(draftState, idx)) {\n          pushDraftToBridge();\n          refreshCanvas({ keepPositions: false });\n        }\n      },\n      onFocusStep(stepId) {\n        setRightTab('node');\n        canvas.select(stepId);\n      },\n      onBuildAiBrief(card, step, stepXray, linkedSlots, goal) {\n        return shellImpl.buildAiTweakBrief(card, step, stepXray, linkedSlots, goal);\n      }\n    };\n\n    function handleSelectStep(step) {\n      const card = activeCard();\n      if (!card || !step) return;\n      $('insp-eyebrow').textContent = mode === 'studio' ? 'DRAFT STEP · 草稿步骤' : 'INSPECT · 节点与内部透视';\n      $('insp-title').textContent = step.id;\n      $('insp-badge').textContent = mode === 'studio' ? '可编辑' : '只读';\n      renderDirectory(activePlan(), step.id);\n\n      if (mode === 'studio' \u0026\u0026 draftState) {\n        inspectorPort.renderNodeDraftEditor($('node-detail'), draftState, step, draftCallbacks, loadedXray);\n      } else {\n        inspectorPort.renderNodeInspect($('node-detail'), card, step, loadedXray, draftCallbacks);\n      }\n    }\n\n    const canvas = canvasPort.createCanvas({\n      viewport: $('canvas-viewport'),\n      world: $('graph'),\n      zoomLabel: $('zoom-label'),\n      onSelectStep: handleSelectStep\n    });\n\n    function refreshCanvas(opts = {}) {\n      const card = activeCard();\n      if (!card) return;\n      const plan = activePlan();\n      const { ordered, edgesCount } = canvas.render(card, plan, {\n        ...opts,\n        draftMode: mode === 'studio',\n        xray: loadedXray,\n        highlightedStepId\n      });\n      renderDirectory(ordered, canvas.getSelectedId());\n      $('status-plan').textContent = `拓扑顺序：${ordered.join(' → ')}`;\n      const slotsCount = Array.isArray(loadedXray?.slots) ? loadedXray.slots.length : 0;\n      const chips = [\n        el('span', `${ordered.length} 步`, 'chip'),\n        el('span', `${edgesCount} 连线`, 'chip')\n      ];\n      if (slotsCount) chips.push(el('span', `${slotsCount} 插槽`, 'chip'));\n      $('card-chips').replaceChildren(...chips);\n      if (draftState) inspectorPort.renderDraftStepsList($('draft-steps-list'), draftState, draftCallbacks);\n    }\n\n    function applyDraftToUi(nextDraft) {\n      draftState = nextDraft;\n      $('draft-title').value = draftState.card.title || '';\n      $('draft-export-name').value = draftState.export_name || '';\n      $('draft-steward-note').value = draftState.steward_note || '';\n      inspectorPort.renderDraftInputs($('draft-inputs-list'), draftState, pushDraftToBridge);\n      inspectorPort.renderDraftStepsList($('draft-steps-list'), draftState, draftCallbacks);\n    }\n\n    function initDraftFromLoaded() {\n      if (!loadedInspect) return;\n      const catCard = catalogCache.find((c) =\u003e c.id === loadedInspect.card.id);\n      const nextDraft = shellImpl.createDraftFromInspect(loadedInspect, catCard);\n      $('draft-val-box').classList.add('hidden');\n      $('draft-export-box').classList.add('hidden');\n      applyDraftToUi(nextDraft);\n    }\n\n    function setMode(nextMode) {\n      mode = nextMode === 'studio' ? 'studio' : 'inspect';\n      const isStudio = mode === 'studio';\n      if (isStudio \u0026\u0026 loadedInspect \u0026\u0026 !draftState) initDraftFromLoaded();\n\n      $('tab-inspect').classList.toggle('active', !isStudio);\n      $('tab-studio').classList.toggle('active', isStudio);\n      $('tab-inspect').setAttribute('aria-selected', String(!isStudio));\n      $('tab-studio').setAttribute('aria-selected', String(isStudio));\n\n      $('mode-pill').textContent = isStudio ? '编排草稿中' : '只读巡检';\n      $('mode-pill').classList.toggle('is-draft', isStudio);\n      const showStudioBtns = isStudio \u0026\u0026 Boolean(loadedInspect);\n      $('draft-add-step').classList.toggle('hidden', !showStudioBtns);\n      $('draft-reset-btn').classList.toggle('hidden', !showStudioBtns);\n      $('draft-validate-btn').classList.toggle('hidden', !showStudioBtns);\n      $('draft-export-btn').classList.toggle('hidden', !showStudioBtns);\n\n      refreshCanvas({ keepPositions: true });\n    }\n\n    function collectDraftPayload() {\n      if (!draftState) initDraftFromLoaded();\n      return shellImpl.buildDraftPayload(draftState, {\n        title: $('draft-title').value,\n        exportName: $('draft-export-name').value,\n        stewardNote: $('draft-steward-note').value\n      });\n    }\n\n    async function runValidate() {\n      if (!loadedInspect) return;\n      if (mode !== 'studio') setMode('studio');\n      setRightTab('export');\n      $('draft-validate-btn').disabled = true;\n      try {\n        const res = await transport.invoke({ op: 'author_validate_draft', draft: collectDraftPayload() });\n        inspectorPort.renderValidationResult($('draft-val-box'), res);\n        if (res.valid === true \u0026\u0026 mode === 'studio') refreshCanvas({ keepPositions: true });\n      } catch (err) {\n        inspectorPort.renderValidationResult($('draft-val-box'), {\n          valid: false,\n          error: { code: err?.code || 'operation.failed', message: err?.message || '无法完成校验' }\n        });\n      } finally {\n        $('draft-validate-btn').disabled = false;\n      }\n    }\n\n    async function runExport() {\n      if (!loadedInspect) return;\n      if (mode !== 'studio') setMode('studio');\n      setRightTab('export');\n      $('draft-export-btn').disabled = true;\n      try {\n        const payload = collectDraftPayload();\n        const val = await transport.invoke({ op: 'author_validate_draft', draft: payload });\n        inspectorPort.renderValidationResult($('draft-val-box'), val);\n        if (val.valid !== true) return;\n        const res = await transport.invoke({ op: 'author_export_package', draft: payload });\n        inspectorPort.renderExportResult($('draft-export-box'), true, res);\n      } catch (err) {\n        inspectorPort.renderExportResult($('draft-export-box'), false, err);\n      } finally {\n        $('draft-export-btn').disabled = false;\n      }\n    }\n\n    function updateAgentPill(status) {\n      const online = Boolean(status?.connected);\n      const pill = $('agent-pill-btn');\n      const dot = $('agent-pill-dot');\n      const txt = $('agent-pill-text');\n      pill.classList.toggle('is-online', online);\n      pill.classList.toggle('is-idle', !online);\n      dot.classList.toggle('green', online);\n      if (online) {\n        const tool = status.agent?.last_tool || 'MCP';\n        txt.textContent = `Agent 已连接 · ${tool}`;\n      } else {\n        txt.textContent = 'Agent 未连接 · 接入指引';\n      }\n    }\n\n    async function pollAgentBridge(forceRender) {\n      if (!transport.connected) return;\n      try {\n        const cardId = loadedInspect?.card?.id || '';\n        const status = await transport.invoke({ op: 'author_agent_status', card_id: cardId });\n        if (!status?.ok) return;\n        const prevRev = bridgeRevision;\n        const revChanged = typeof status.revision === 'number' \u0026\u0026 status.revision \u003e prevRev;\n        lastAgentStatus = status;\n        updateAgentPill(status);\n        inspectorPort.renderAgentHub($('agent-hub-body'), status);\n\n        if (revChanged || forceRender) {\n          if (typeof status.revision === 'number') bridgeRevision = status.revision;\n          if (status.xray) loadedXray = status.xray;\n          highlightedStepId = status.highlighted_step_id || null;\n          if (revChanged \u0026\u0026 status.draft \u0026\u0026 loadedInspect \u0026\u0026 status.draft.card?.id === loadedInspect.card.id) {\n            applyDraftToUi(status.draft);\n            if (status.last_validation) inspectorPort.renderValidationResult($('draft-val-box'), status.last_validation);\n            if (status.last_export?.ok) inspectorPort.renderExportResult($('draft-export-box'), true, status.last_export);\n            if (mode !== 'studio') setMode('studio');\n            else refreshCanvas({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });\n          } else if (revChanged \u0026\u0026 loadedInspect) {\n            refreshCanvas({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });\n          }\n        }\n      } catch {}\n    }\n\n    async function loadSelectedCard() {\n      const version = ++revision;\n      const cardId = $('card-select').value;\n      try { sessionStorage.setItem('relay.card', cardId); } catch {}\n      $('author-error').textContent = '';\n      try {\n        const result = await transport.invoke({ op: 'inspect', card_id: cardId });\n        if (version !== revision) return;\n        if (result.validation?.valid !== true) throw { code: 'card.invalid' };\n        loadedInspect = result;\n        loadedXray = await transport.invoke({ op: 'author_xray', card_id: cardId }).catch(() =\u003e null);\n        if (version !== revision) return;\n        draftState = null;\n        const cat = catalogCache.find((c) =\u003e c.id === cardId);\n        const title = cat?.title || result.card.title || cardId;\n        $('card-title').textContent = title;\n        $('crumb-card').textContent = title;\n        $('card-digest-short').textContent = `${(result.validation.digest || '').slice(0, 19)}…`;\n        if (mode === 'studio') {\n          initDraftFromLoaded();\n          setMode('studio');\n        } else {\n          refreshCanvas({ keepPositions: false });\n        }\n        await pollAgentBridge(true);\n      } catch (err) {\n        if (version !== revision) return;\n        loadedInspect = null;\n        loadedXray = null;\n        $('card-title').textContent = '无法打开该卡带';\n        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';\n        canvas.clear('无法加载卡带结构', $('author-error').textContent);\n      }\n    }\n\n    // 控件事件绑定\n    $('tab-inspect').addEventListener('click', () =\u003e setMode('inspect'));\n    $('tab-studio').addEventListener('click', () =\u003e setMode('studio'));\n\n    $('rtab-node').addEventListener('click', () =\u003e setRightTab('node'));\n    $('rtab-boundary').addEventListener('click', () =\u003e {\n      if (loadedInspect \u0026\u0026 mode !== 'studio') setMode('studio');\n      setRightTab('boundary');\n    });\n    $('rtab-export').addEventListener('click', () =\u003e {\n      if (loadedInspect \u0026\u0026 mode !== 'studio') setMode('studio');\n      setRightTab('export');\n    });\n    $('rtab-agent').addEventListener('click', () =\u003e setRightTab('agent'));\n    $('asset-boundary-btn').addEventListener('click', () =\u003e {\n      if (loadedInspect) setMode('studio');\n      setRightTab('boundary');\n    });\n    $('asset-export-btn').addEventListener('click', () =\u003e {\n      if (loadedInspect) setMode('studio');\n      setRightTab('export');\n    });\n    $('asset-agent-btn').addEventListener('click', () =\u003e setRightTab('agent'));\n    $('agent-pill-btn').addEventListener('click', () =\u003e setRightTab('agent'));\n\n    $('zoom-in').addEventListener('click', () =\u003e canvas.zoomBy(0.15));\n    $('zoom-out').addEventListener('click', () =\u003e canvas.zoomBy(-0.15));\n    $('zoom-fit').addEventListener('click', () =\u003e canvas.fitView());\n    $('dir-root-btn').addEventListener('click', () =\u003e canvas.fitView());\n    $('crumb-root').addEventListener('click', () =\u003e canvas.fitView());\n\n    $('draft-add-step').addEventListener('click', () =\u003e {\n      if (!loadedInspect) return;\n      if (!draftState) initDraftFromLoaded();\n      const newId = shellImpl.addDownstreamStep(draftState);\n      pushDraftToBridge();\n      refreshCanvas({ keepPositions: false, selectedId: newId });\n      setRightTab('node');\n    });\n\n    $('draft-reset-btn').addEventListener('click', () =\u003e {\n      initDraftFromLoaded();\n      pushDraftToBridge();\n      refreshCanvas({ keepPositions: false });\n    });\n\n    $('draft-validate-btn').addEventListener('click', runValidate);\n    $('draft-export-btn').addEventListener('click', runExport);\n    $('card-select').addEventListener('change', loadSelectedCard);\n\n    // 启动初始化 + 2.5s 轻量轮询外部 Agent 桥接状态\n    (async () =\u003e {\n      $('conn-dot').classList.add(transport.connected ? 'green' : 'red');\n      $('conn-label').textContent = transport.label;\n      if (!transport.connected) {\n        $('card-title').textContent = '未连接 Tauri 作者宿主';\n        $('crumb-card').textContent = '等待连接';\n        $('card-digest-short').textContent = '请通过 relay-author 启动';\n        $('status-plan').textContent = '拓扑顺序：宿主未连接';\n        canvas.clear('未连接 Tauri 作者宿主', '请通过桌面端 relay-author 打开设计台，以读取已授权卡带、透视源码并接入外部 Agent MCP。');\n        return;\n      }\n      try {\n        const catalog = await transport.invoke({ op: 'catalog' });\n        if (catalog.role !== 'author') throw { code: 'operation.denied' };\n        catalogCache = catalog.cards || [];\n        $('card-count-tag').textContent = String(catalogCache.length);\n        $('card-select').replaceChildren(...catalogCache.map((c) =\u003e {\n          const opt = el('option', c.title);\n          opt.value = c.id;\n          return opt;\n        }));\n        let stored;\n        try { stored = sessionStorage.getItem('relay.card'); } catch {}\n        if (catalogCache.some((c) =\u003e c.id === stored)) $('card-select').value = stored;\n        $('card-select').disabled = catalogCache.length === 0;\n        if (catalogCache.length) {\n          await loadSelectedCard();\n        } else {\n          $('card-title').textContent = '暂无已授权卡带';\n          $('crumb-card').textContent = '空目录';\n          canvas.clear('暂无已授权卡带', '请在当前作者工作区的卡带目录放入合法 relay.card/1 文件后刷新。');\n        }\n        setInterval(() =\u003e pollAgentBridge(false), 2500);\n      } catch (err) {\n        $('card-title').textContent = '无法读取卡带目录';\n        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';\n        canvas.clear('无法读取卡带目录', $('author-error').textContent);\n      }\n    })();\n  }\n\n  if (typeof document !== 'undefined') {\n    if (document.readyState === 'loading') {\n      document.addEventListener('DOMContentLoaded', mountAuthorDesk, { once: true });\n    } else {\n      mountAuthorDesk();\n    }\n  }\n\n  const port = { resolveTransport, mountAuthorDesk };\n  if (typeof module !== 'undefined' \u0026\u0026 module.exports) module.exports = port;\n  global.CFAuthorShell = port;\n})(typeof window !== 'undefined' ? window : globalThis);\n"
          },
          {
            "name": "room.json",
            "path": "studio/author_desk/author_ui/ports/room.json",
            "text": "{\n  \"id\": \"C3b\",\n  \"name\": \"设计台前端总装\",\n  \"status\": \"组合\",\n  \"summary\": \"承袭 Gray2/Gray3 暖纸编辑风的作者设计台前端总装房间：唯一持有 Tauri 桌面 IPC 通道（catalog / inspect / author_validate_draft / author_export_package），串联 3 栏布局骨架、草稿状态模型以及 C3b1 画布与 C3b2 检查器两间子房。\",\n  \"inputs\": [\n    \"C3 作者开发台通过 Tauri desktop_request 返回的卡带目录、拓扑校验与导出结果\",\n    \"作者在 3 栏工作台中的选卡、模式切换、步骤编排与一键导出交互\"\n  ],\n  \"outputs\": [\n    \"同步给 Tauri 2 打包的纯前端静态资产（author.html / author.css / 模块脚本）\",\n    \"发往 C3 后端的真实 IPC 请求（零原型假数据、零冗余控制项）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C3b1\",\n      \"kind\": \"call\",\n      \"what\": \"驱动蓝图自由画布渲染 work-card 节点、依赖连线、缩放复位与选点回调\",\n      \"when\": \"加载卡带、切换巡检/编排模式或草稿步骤变更时\"\n    },\n    {\n      \"to\": \"C3b2\",\n      \"kind\": \"call\",\n      \"what\": \"驱动右侧停靠检查器渲染节点拆解、草稿步骤编辑、公开参数边界与 C1/C2a 结果卡片\",\n      \"when\": \"选中画布节点、编辑公开边界或校验/导出返回时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"避免把全部 HTML/CSS/JS 塞进 Rust 后端房间 C3/code/；同时将总装状态与 Tauri IPC 桥和纯视图子房（画布、检查器）解耦，方便独立演进设计台 UI。\",\n    \"这间房负责什么\": \"维护 3 栏布局骨架、暖纸主题样式、草稿数据模型与唯一 Tauri IPC 传输桥，并从大门装配 C3b1 与 C3b2。\",\n    \"相邻房间负责什么\": \"C3 负责 Rust 侧作者角色门禁与请求路由；C3b1 负责自由画布几何与连线；C3b2 负责右侧属性表单与校验结果渲染。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.js",
            "path": "studio/author_desk/author_ui/code/impl.js",
            "text": "/* C3b 设计台前端总装 · 纯状态与草稿模型（无 DOM、无 IPC、无跨房引用，可直接单测） */\n(function (global) {\n  'use strict';\n\n  function createDraftFromInspect(loadedInspect, catalogCard) {\n    const cardClone = JSON.parse(JSON.stringify(loadedInspect.card));\n    const viewInputs = (catalogCard?.inputs || []).map((inp) =\u003e ({\n      key: inp.key,\n      label: inp.label,\n      default: inp.default,\n      choices: Array.isArray(inp.choices) ? [...inp.choices] : [],\n      max_chars: inp.max_chars || 64,\n      public: true\n    }));\n    const viewOutputs = (catalogCard?.outputs || []).map((out) =\u003e ({\n      label: out.label,\n      pointer: out.pointer\n    }));\n    return {\n      card: cardClone,\n      view_inputs: viewInputs,\n      view_outputs: viewOutputs,\n      steward_note: '',\n      export_name: `${cardClone.id}-custom`\n    };\n  }\n\n  function syncFinalOutputToLastStep(draftState) {\n    const steps = draftState?.card?.steps || [];\n    if (!steps.length || !draftState?.card?.outputs) return;\n    const lastId = steps[steps.length - 1].id;\n    for (const outSpec of Object.values(draftState.card.outputs)) {\n      if (outSpec \u0026\u0026 outSpec.from \u0026\u0026 Object.hasOwn(outSpec.from, 'step')) {\n        outSpec.from.step = lastId;\n      }\n    }\n  }\n\n  function renameStep(draftState, step, nextId) {\n    if (!nextId || !draftState) return false;\n    const oldId = step.id;\n    if (oldId === nextId) return false;\n    step.id = nextId;\n    for (const s of draftState.card.steps || []) {\n      for (const v of Object.values(s.args || {})) {\n        if (v \u0026\u0026 v.step === oldId) v.step = nextId;\n      }\n    }\n    syncFinalOutputToLastStep(draftState);\n    return true;\n  }\n\n  function changeStepDependency(step, depId) {\n    step.args = step.args || {};\n    for (const [k, v] of Object.entries(step.args)) {\n      if (v \u0026\u0026 Object.hasOwn(v, 'step')) delete step.args[k];\n    }\n    if (depId) step.args.prev = { step: depId };\n  }\n\n  function addDownstreamStep(draftState) {\n    const steps = draftState.card.steps;\n    const last = steps[steps.length - 1];\n    const toolAliases = Object.keys(draftState.card.tools || {});\n    const existing = new Set(steps.map((s) =\u003e s.id));\n    let n = steps.length + 1;\n    while (existing.has(`step_${n}`)) n += 1;\n    const newId = `step_${n}`;\n    const newArgs = {};\n    for (const key of Object.keys(draftState.card.inputs || {})) {\n      newArgs[key] = { input: key };\n    }\n    if (last) newArgs.prev = { step: last.id };\n    steps.push({ id: newId, tool: toolAliases[0] || 'tool', args: newArgs });\n    syncFinalOutputToLastStep(draftState);\n    return newId;\n  }\n\n  function deleteStep(draftState, idx) {\n    if (!draftState || (draftState.card.steps || []).length \u003c= 1) return false;\n    const removed = draftState.card.steps[idx]?.id;\n    if (!removed) return false;\n    draftState.card.steps.splice(idx, 1);\n    for (const s of draftState.card.steps) {\n      for (const [k, v] of Object.entries(s.args || {})) {\n        if (v \u0026\u0026 v.step === removed) delete s.args[k];\n      }\n    }\n    syncFinalOutputToLastStep(draftState);\n    return true;\n  }\n\n  function buildDraftPayload(draftState, { title, exportName, stewardNote }) {\n    draftState.card.title = (title || '').trim();\n    draftState.export_name = (exportName || '').trim();\n    draftState.steward_note = (stewardNote || '').trim() || null;\n    syncFinalOutputToLastStep(draftState);\n    return {\n      card: draftState.card,\n      view_inputs: draftState.view_inputs,\n      view_outputs: draftState.view_outputs,\n      steward_note: draftState.steward_note,\n      export_name: draftState.export_name || null\n    };\n  }\n\n  function buildAiTweakBrief(card, step, stepXray, linkedSlots, userGoal) {\n    const lines = [\n      `# CartridgeFlow 节点微调指引`,\n      `- 卡带：${card.title || card.id} (\\`${card.id}\\`)`,\n      `- 目标步骤：\\`${step.id}\\`（自由度：${stepXray?.label || stepXray?.freedom || 'locked'}）`\n    ];\n    if (userGoal) lines.push(`- 作者目标：${userGoal}`);\n    if (stepXray?.source) {\n      lines.push(`- 源码位置：\\`${stepXray.source.abs_path}\\`（L${stepXray.source.start_line}-L${stepXray.source.end_line}，函数 \\`${stepXray.source.symbol}\\`）`);\n    }\n    if (stepXray?.vibe_guidance) lines.push(`- 边界红线：${stepXray.vibe_guidance}`);\n    if (Array.isArray(linkedSlots) \u0026\u0026 linkedSlots.length) {\n      lines.push(`- 关联有界插槽：${linkedSlots.map((s) =\u003e `${s.id} (${s.dir || s.file})`).join('、')}`);\n      lines.push(`- 建议操作：直接通过 CartridgeFlow Author MCP 依次调用 cf_slot_read → cf_slot_upsert → cf_validate_and_export(export=true)。`);\n    } else {\n      lines.push(`- 建议操作：通过 CartridgeFlow Author MCP 调用 cf_step_xray(\"${step.id}\") 确认契约后，再用 cf_draft_update 与 cf_validate_and_export 校验。`);\n    }\n    return lines.join('\\n');\n  }\n\n  const exportsObj = {\n    createDraftFromInspect,\n    syncFinalOutputToLastStep,\n    renameStep,\n    changeStepDependency,\n    addDownstreamStep,\n    deleteStep,\n    buildDraftPayload,\n    buildAiTweakBrief\n  };\n\n  if (typeof module !== 'undefined' \u0026\u0026 module.exports) module.exports = exportsObj;\n  global.CFAuthorShellImpl = exportsObj;\n})(typeof window !== 'undefined' ? window : globalThis);\n"
          },
          {
            "name": "author.css",
            "path": "studio/author_desk/author_ui/code/author.css",
            "text": "/* C3b 设计台前端总装样式（承袭 Gray2 / Gray3 暖纸 + 靛紫编辑风设计语言） */\n:root {\n  font-family: \"Segoe UI Variable Text\", \"Segoe UI\", \"Microsoft YaHei UI\", \"PingFang SC\", sans-serif;\n  font-size: 13px;\n  font-synthesis: none;\n  --page: #f9f9f7;\n  --sidebar: #f5f5f3;\n  --surface: #ffffff;\n  --ink: #24252d;\n  --muted: #72727e;\n  --border: #e7e7ec;\n  --accent: #5752ce;\n  --accent-hover: #4742b5;\n  --accent-soft: #eeedfc;\n  --green: #37765b;\n  --green-soft: #edf5f0;\n  --green-border: #d2ded7;\n  --amber: #886624;\n  --amber-soft: #fbf5e8;\n  --amber-border: #e7c36c;\n  --red: #b34e4c;\n  --red-soft: #fcf0ed;\n  --red-border: #ebc8c7;\n}\n\n* { box-sizing: border-box; }\nhtml, body { height: 100%; width: 100%; margin: 0; overflow: hidden; background: var(--page); color: var(--ink); -webkit-font-smoothing: antialiased; }\nbutton, input, select, textarea { font: inherit; }\nbutton { background: none; color: inherit; border: 0; cursor: pointer; }\nbutton:disabled { cursor: not-allowed; opacity: 0.6; }\nbutton:focus-visible, select:focus-visible, input:focus-visible, textarea:focus-visible { outline: 2px solid #9d92e7; outline-offset: 2px; }\nsvg { flex-shrink: 0; vertical-align: middle; }\ncode, pre { font-family: \"Cascadia Code\", Consolas, monospace; }\n.hidden { display: none !important; }\n.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; }\n.muted { color: var(--muted); }\n\n/* 3 栏工作台骨架 */\n.app-shell {\n  height: 100vh;\n  width: 100%;\n  display: grid;\n  grid-template-columns: 222px minmax(0, 1fr) 354px;\n  grid-template-rows: 60px minmax(0, 1fr);\n  background: var(--surface);\n}\n@media (max-width: 1120px) {\n  .app-shell { grid-template-columns: 196px minmax(0, 1fr) 310px; }\n}\n\n/* 左侧暖灰边栏 */\n.sidebar {\n  grid-column: 1;\n  grid-row: 1 / -1;\n  display: flex;\n  flex-direction: column;\n  min-height: 0;\n  background: var(--sidebar);\n  border-right: 1px solid var(--border);\n  padding: 16px 12px 0;\n  overflow: hidden;\n}\n.brand {\n  display: flex;\n  align-items: center;\n  gap: 10px;\n  padding: 2px 6px 16px;\n  flex-shrink: 0;\n}\n.brand-icon {\n  width: 30px;\n  height: 32px;\n  border-radius: 8px;\n  background: var(--accent);\n  color: #fff;\n  display: flex;\n  align-items: center;\n  justify-content: center;\n  box-shadow: 0 2px 6px #5752ce33;\n}\n.brand strong { display: block; font-size: 15px; font-weight: 650; letter-spacing: -0.4px; color: var(--ink); }\n.brand small { display: block; font-size: 10px; letter-spacing: 0.7px; color: var(--muted); }\n\n.workspace-switch {\n  display: flex;\n  background: #eaeae8;\n  border-radius: 8px;\n  padding: 3px;\n  gap: 3px;\n  flex-shrink: 0;\n}\n.workspace-switch button {\n  flex: 1;\n  min-height: 32px;\n  font-size: 12px;\n  font-weight: 550;\n  color: #74737c;\n  border-radius: 6px;\n  transition: background .15s, color .15s;\n}\n.workspace-switch button.active {\n  background: #fff;\n  color: var(--ink);\n  box-shadow: 0 1px 4px #24252d10;\n}\n\n.sidebar-label {\n  display: flex;\n  align-items: center;\n  justify-content: space-between;\n  color: #7a7984;\n  font-size: 11px;\n  font-weight: 550;\n  padding: 16px 8px 7px;\n  flex-shrink: 0;\n}\n.mini-count { font-size: 10px; color: #9483a5; background: #eceaf3; padding: 1px 6px; border-radius: 99px; }\n\n.project-tile {\n  border-radius: 7px;\n  display: flex;\n  align-items: flex-start;\n  gap: 8px;\n  padding: 9px;\n  border: 1px solid #e0ddf1;\n  background: #eae8f7;\n  flex-shrink: 0;\n}\n.project-tile \u003e svg { color: var(--accent); margin-top: 4px; }\n.project-tile-body { min-width: 0; flex: 1; }\n.card-select {\n  width: 100%;\n  background: transparent;\n  border: 0;\n  font-size: 12.5px;\n  font-weight: 600;\n  color: var(--ink);\n  padding: 1px 0;\n  cursor: pointer;\n}\n.project-tile small { display: block; font-size: 10.5px; color: var(--muted); margin-top: 3px; font-family: \"Cascadia Code\", Consolas, monospace; }\n\n.sidebar-scroll {\n  flex: 1;\n  min-height: 0;\n  overflow-y: auto;\n  padding-bottom: 12px;\n}\n.directory-root {\n  display: flex;\n  align-items: center;\n  gap: 7px;\n  width: 100%;\n  font-size: 12px;\n  min-height: 32px;\n  padding: 0 8px;\n  border-radius: 6px;\n  color: #72717c;\n}\n.directory-root.active { background: #eeedf5; color: var(--accent); font-weight: 600; }\n.directory-root \u003e span { margin-left: auto; font-size: 10px; color: #9676aa; font-weight: 400; }\n\n.directory-list { list-style: none; margin: 4px 0 0 13px; padding: 0; border-left: 1px solid #e6e0ec; }\n.directory-row {\n  display: flex;\n  align-items: center;\n  gap: 7px;\n  width: 100%;\n  min-height: 31px;\n  padding: 4px 8px;\n  border-radius: 6px;\n  color: #6b6778;\n  font-size: 12px;\n  text-align: left;\n}\n.directory-row:hover { background: #ebebef; }\n.directory-row.selected { background: #eeedf5; color: var(--accent); font-weight: 600; }\n.directory-number {\n  min-width: 24px;\n  height: 20px;\n  display: inline-flex;\n  align-items: center;\n  justify-content: center;\n  border-radius: 4px;\n  font-size: 10px;\n  font-family: \"Cascadia Code\", Consolas, monospace;\n  color: #8f819d;\n  background: #f2eef8;\n  border: 1px solid #e4dcf0;\n}\n.directory-row.selected .directory-number { background: #e6dbf5; border-color: #b79fd1; color: var(--accent); }\n.directory-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }\n.sidebar-error { margin: 10px 8px; font-size: 11.5px; color: var(--red); line-height: 1.5; }\n\n.sidebar-assets { border-top: 1px solid var(--border); padding: 4px 0 8px; flex-shrink: 0; }\n.sidebar-assets \u003e .sidebar-label { padding: 10px 8px 6px; }\n.sidebar-assets \u003e button {\n  display: flex;\n  align-items: center;\n  gap: 9px;\n  min-height: 34px;\n  padding: 5px 9px;\n  width: 100%;\n  font-size: 12px;\n  color: #5e5c69;\n  border-radius: 6px;\n  text-align: left;\n}\n.sidebar-assets \u003e button:hover:not(:disabled) { background: #ece9f3; color: var(--ink); }\n\n.sidebar-footer {\n  height: 42px;\n  display: flex;\n  align-items: center;\n  gap: 7px;\n  border-top: 1px solid var(--border);\n  font-size: 11px;\n  color: #777480;\n  padding: 0 7px;\n  flex-shrink: 0;\n}\n\n/* 通用指示点与按钮 */\n.dot { display: inline-block; width: 6px; height: 6px; border-radius: 50%; background: #a69bd2; flex-shrink: 0; }\n.dot.green { background: #4a8f6f; }\n.dot.amber { background: #d2a039; }\n.dot.red { background: var(--red); }\n\n.button {\n  min-height: 34px;\n  padding: 5px 12px;\n  display: inline-flex;\n  align-items: center;\n  justify-content: center;\n  gap: 6px;\n  border: 1px solid var(--border);\n  border-radius: 7px;\n  background: #fff;\n  color: #4f4c5c;\n  font-size: 12px;\n  font-weight: 550;\n  white-space: nowrap;\n  transition: border-color .15s, background .15s;\n}\n.button:hover:not(:disabled) { border-color: #a59cdb; background: #faf9ff; }\n.button.primary { background: var(--accent); color: #fff; border-color: var(--accent); }\n.button.primary:hover:not(:disabled) { background: var(--accent-hover); }\n.button.danger { color: var(--red); border-color: var(--red-border); background: var(--red-soft); }\n\n.icon-button {\n  width: 32px;\n  height: 34px;\n  display: inline-flex;\n  align-items: center;\n  justify-content: center;\n  border-radius: 6px;\n  color: var(--muted);\n  font-size: 14px;\n  font-weight: 600;\n}\n.icon-button:hover:not(:disabled) { background: var(--accent-soft); color: var(--accent); }\n\n.version-pill, .sample-tag {\n  display: inline-flex;\n  align-items: center;\n  padding: 2px 8px;\n  border-radius: 5px;\n  font-size: 11px;\n  font-weight: 550;\n  white-space: nowrap;\n}\n.version-pill { color: var(--accent); background: var(--accent-soft); }\n.version-pill.is-draft { color: var(--amber); background: var(--amber-soft); border: 1px solid #eed79c; }\n.sample-tag { border: 1px solid #e5def0; background: #f9f6fc; color: #7e6996; font-size: 10.5px; }\n\n/* 顶栏 */\n.topbar {\n  grid-column: 2 / -1;\n  grid-row: 1;\n  display: flex;\n  align-items: center;\n  justify-content: space-between;\n  gap: 14px;\n  padding: 0 20px;\n  border-bottom: 1px solid var(--border);\n  background: #fff;\n  z-index: 12;\n  min-width: 0;\n}\n.project-heading { display: flex; align-items: center; gap: 10px; min-width: 0; flex-wrap: nowrap; }\n.workspace-label { font-size: 11px; color: var(--muted); white-space: nowrap; }\n.project-heading h1 {\n  margin: 0;\n  font-size: 16.5px;\n  font-weight: 650;\n  letter-spacing: -0.3px;\n  white-space: nowrap;\n  overflow: hidden;\n  text-overflow: ellipsis;\n  max-width: 26vw;\n}\n.meta-chips { display: flex; align-items: center; gap: 6px; overflow: hidden; }\n.chip {\n  font-size: 11px;\n  color: #776d85;\n  background: #f4f3f7;\n  border: 1px solid #e8e5ef;\n  padding: 2px 7px;\n  border-radius: 5px;\n  white-space: nowrap;\n}\n.topbar-actions { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }\n\n/* 中央暖纸自由画布 */\n.center-stage {\n  grid-column: 2;\n  grid-row: 2;\n  min-width: 0;\n  min-height: 0;\n  display: flex;\n  flex-direction: column;\n  background: var(--page);\n  position: relative;\n}\n.canvas-surface {\n  position: relative;\n  flex: 1;\n  min-height: 0;\n  overflow: hidden;\n  background-color: var(--page);\n  background-image: radial-gradient(#d8d6e2 1px, transparent 1px);\n  background-size: 20px 20px;\n}\n.canvas-viewport {\n  position: absolute;\n  inset: 0;\n  cursor: grab;\n  overflow: hidden;\n}\n.canvas-viewport.is-panning { cursor: grabbing; }\n.canvas-world {\n  position: absolute;\n  top: 0;\n  left: 0;\n  transform-origin: 0 0;\n  will-change: transform;\n}\n.canvas-world.is-empty {\n  inset: 0;\n  display: grid;\n  place-items: center;\n  transform: none !important;\n}\n.canvas-empty {\n  max-width: 360px;\n  padding: 20px 24px;\n  background: #fff;\n  border: 1px solid var(--border);\n  border-radius: 10px;\n  box-shadow: 0 4px 16px #28263d0d;\n  text-align: center;\n}\n.canvas-empty strong { display: block; font-size: 14px; margin-bottom: 6px; color: var(--ink); }\n.canvas-empty p { margin: 0; font-size: 12px; color: var(--muted); line-height: 1.6; }\n\n.canvas-heading { position: absolute; top: 14px; left: 16px; z-index: 6; pointer-events: none; }\n.canvas-topline {\n  display: inline-flex;\n  align-items: center;\n  padding: 4px 6px;\n  border: 1px solid #e2dced;\n  border-radius: 8px;\n  background: #fff;\n  box-shadow: 0 2px 6px #4c3b6908;\n  min-height: 36px;\n  pointer-events: auto;\n}\n.canvas-path { display: flex; align-items: center; gap: 6px; padding: 0 6px; font-size: 12px; }\n.canvas-path button.current { font-weight: 600; color: var(--ink); padding: 2px 4px; border-radius: 4px; }\n.canvas-path button.current:hover { background: var(--accent-soft); color: var(--accent); }\n.crumb-sep { color: #b5a7c7; }\n.crumb-card { color: #7e738d; max-width: 240px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }\n\n.canvas-legend {\n  position: absolute;\n  right: 16px;\n  top: 16px;\n  z-index: 6;\n  border: 1px solid var(--border);\n  background: #fffffff2;\n  padding: 6px 10px;\n  border-radius: 7px;\n  color: #7d738b;\n  display: flex;\n  align-items: center;\n  gap: 10px;\n  font-size: 11px;\n  pointer-events: none;\n}\n.canvas-legend span { display: inline-flex; align-items: center; gap: 5px; }\n\n.canvas-controls {\n  position: absolute;\n  bottom: 42px;\n  left: 16px;\n  z-index: 6;\n  display: flex;\n  align-items: center;\n  padding: 0 3px;\n  height: 36px;\n  background: #fff;\n  border: 1px solid #e6dfef;\n  border-radius: 7px;\n  box-shadow: 0 2px 7px #4832690a;\n  color: #7f7191;\n}\n.canvas-controls \u003e span { font-size: 11px; min-width: 38px; text-align: center; font-variant-numeric: tabular-nums; }\n.canvas-controls \u003e i { height: 16px; width: 1px; background: var(--border); margin: 0 2px; }\n\n.canvas-hint {\n  position: absolute;\n  right: 16px;\n  bottom: 49px;\n  z-index: 5;\n  color: #9b91a8;\n  font-size: 11px;\n  pointer-events: none;\n}\n.canvas-status {\n  position: absolute;\n  bottom: 0;\n  left: 0;\n  right: 0;\n  min-height: 29px;\n  display: flex;\n  justify-content: space-between;\n  align-items: center;\n  gap: 12px;\n  padding: 5px 16px;\n  font-size: 11px;\n  color: #88789c;\n  background: #fff;\n  border-top: 1px solid var(--border);\n  z-index: 6;\n}\n\n/* 工作节点卡片（work-card） */\n.work-card {\n  position: absolute;\n  width: 236px;\n  border: 1px solid var(--green-border);\n  background: #fff;\n  border-radius: 10px;\n  box-shadow: 0 3px 10px #28263d0a;\n  user-select: none;\n  cursor: pointer;\n  transition: box-shadow .15s, border-color .15s;\n}\n.work-card:hover { box-shadow: 0 6px 18px #33294c14; }\n.work-card.selected {\n  border-color: var(--accent);\n  box-shadow: 0 0 0 2.5px #5752ce22, 0 6px 18px #28263d12;\n}\n.work-card.is-draft {\n  background: #fffdf6;\n  border: 1.5px solid var(--amber-border);\n}\n.work-card.is-draft.selected {\n  border-color: var(--accent);\n  box-shadow: 0 0 0 2.5px #5752ce22;\n}\n.work-card-main { padding: 12px 13px 10px; display: flex; flex-direction: column; gap: 7px; }\n.work-card-head { display: flex; align-items: center; gap: 8px; }\n.node-number {\n  min-width: 28px;\n  height: 26px;\n  display: inline-flex;\n  align-items: center;\n  justify-content: center;\n  border-radius: 6px;\n  font: 650 11.5px/1 \"Cascadia Code\", Consolas, monospace;\n  color: #7d6d91;\n  background: #f4f1f8;\n  border: 1px solid #e8e1f2;\n  flex-shrink: 0;\n}\n.work-card.selected .node-number { background: var(--accent-soft); color: var(--accent); border-color: #d0ccf5; }\n.node-title { font-size: 14px; font-weight: 650; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }\n.node-tool-line { font-size: 11.5px; color: var(--muted); font-family: \"Cascadia Code\", Consolas, monospace; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }\n\n.canvas-real-details { display: grid; gap: 3px; font-size: 11px; color: #6c727e; line-height: 1.4; }\n.canvas-real-details \u003e span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }\n\n.form-badge {\n  display: inline-flex;\n  align-items: center;\n  gap: 5px;\n  width: fit-content;\n  border: 1px solid #d9e4de;\n  border-radius: 5px;\n  background: var(--green-soft);\n  color: var(--green);\n  padding: 2px 7px;\n  font-size: 11px;\n  font-weight: 550;\n}\n.form-badge.is-draft { background: var(--amber-soft); border-color: var(--amber-border); color: var(--amber); }\n\n.recipe-strip {\n  display: flex;\n  align-items: center;\n  justify-content: space-between;\n  gap: 6px;\n  min-height: 32px;\n  padding: 5px 12px;\n  border-top: 1px solid #ece7f5;\n  background: #faf8fe;\n  border-radius: 0 0 9px 9px;\n  font-size: 11px;\n  color: #84729b;\n}\n.work-card.is-draft .recipe-strip { background: #fff9ea; border-top-color: #f1dfb2; color: #9c7426; }\n\n.port {\n  position: absolute;\n  top: 52px;\n  width: 9px;\n  height: 9px;\n  border-radius: 50%;\n  border: 1.5px solid #aba0c9;\n  background: #fff;\n  z-index: 3;\n}\n.port-in { left: -5px; }\n.port-out { right: -5px; }\n.work-card.selected .port { border-color: var(--accent); background: var(--accent-soft); }\n\n.graph-svg { position: absolute; inset: 0; pointer-events: none; overflow: visible; }\n.graph-edge { fill: none; stroke: #a89dc9; stroke-width: 1.8; pointer-events: stroke; cursor: pointer; transition: stroke .15s, stroke-width .15s; }\n.graph-edge:hover, .graph-edge.is-active { stroke: var(--accent); stroke-width: 2.5; }\n.graph-arrow { fill: #9b8ec0; }\n.graph-arrow-active { fill: var(--accent); }\n.edge-pill-bg { fill: #fff; stroke: #dcd5eb; stroke-width: 1; }\n.edge-pill-text { fill: #7c6f91; font-size: 10px; font-weight: 600; }\n\n/* 右侧停靠检查器 */\n.inspector-dock {\n  grid-column: 3;\n  grid-row: 2;\n  display: flex;\n  flex-direction: column;\n  min-height: 0;\n  background: #fff;\n  border-left: 1px solid var(--border);\n}\n.inspector-header {\n  padding: 14px 16px 11px;\n  border-bottom: 1px solid var(--border);\n  display: flex;\n  align-items: flex-start;\n  justify-content: space-between;\n  gap: 10px;\n  flex-shrink: 0;\n}\n.eyebrow { font-size: 10.5px; color: #8c7fa0; letter-spacing: 0.5px; margin-bottom: 3px; }\n.inspector-header h2 { margin: 0; font-size: 15.5px; font-weight: 650; color: var(--ink); }\n\n.detail-tabs {\n  display: flex;\n  gap: 18px;\n  padding: 0 16px;\n  border-bottom: 1px solid var(--border);\n  flex-shrink: 0;\n}\n.detail-tabs \u003e button {\n  padding: 9px 0;\n  font-size: 12px;\n  font-weight: 550;\n  color: #8c809c;\n  border-bottom: 2px solid transparent;\n}\n.detail-tabs \u003e button.active { color: var(--accent); border-color: var(--accent); font-weight: 650; }\n\n.inspector-scroll { flex: 1; min-height: 0; overflow-y: auto; padding: 14px 16px; }\n.detail-section { padding: 0 0 14px; margin-bottom: 14px; border-bottom: 1px solid #efebf5; }\n.detail-section:last-child { border-bottom: 0; margin-bottom: 0; }\n.detail-section h3 { margin: 0 0 8px; font-size: 12.5px; font-weight: 650; color: #463f54; }\n.tool-help { margin: 0 0 10px; font-size: 11.5px; color: var(--muted); line-height: 1.6; }\n\n.key-values { margin: 0; }\n.key-values \u003e div {\n  display: grid;\n  grid-template-columns: 78px minmax(0, 1fr);\n  gap: 10px;\n  padding: 7px 0;\n  border-bottom: 1px solid #f2eff7;\n  font-size: 12px;\n}\n.key-values dt { color: #8c7f9e; }\n.key-values dd { margin: 0; color: var(--ink); overflow-wrap: anywhere; }\n\n.kv-tag {\n  display: inline-block;\n  font-size: 10.5px;\n  padding: 1px 6px;\n  border-radius: 4px;\n  background: #f2eff9;\n  color: #6b5b88;\n  margin-right: 6px;\n}\n\n.field { display: grid; gap: 5px; margin-bottom: 10px; font-size: 12px; color: #544e63; }\n.field input, .field select, .field textarea {\n  width: 100%;\n  padding: 7px 9px;\n  border: 1px solid #ded9e6;\n  border-radius: 7px;\n  background: #fff;\n  color: var(--ink);\n  font-size: 12px;\n}\n.field textarea { resize: vertical; line-height: 1.5; }\n\n.draft-inputs-list, .draft-steps-list { display: grid; gap: 8px; }\n.draft-input-card, .draft-step-card {\n  border: 1px solid #e6e1f0;\n  border-radius: 8px;\n  padding: 10px;\n  background: #faf9fc;\n  display: grid;\n  gap: 7px;\n}\n.draft-input-head, .draft-step-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; }\n.draft-step-title { display: flex; align-items: center; gap: 6px; }\n.draft-check { display: inline-flex; align-items: center; gap: 5px; font-size: 11px; cursor: pointer; }\n.draft-pub-tag { font-size: 10.5px; padding: 2px 6px; border-radius: 4px; font-weight: 600; }\n.draft-pub-tag[data-pub-state=\"public\"] { background: var(--green-soft); color: var(--green); }\n.draft-pub-tag[data-pub-state=\"fixed\"] { background: var(--amber-soft); color: var(--amber); }\n.inline-row { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }\n.inline-row input { width: 100%; padding: 6px 8px; border: 1px solid #ded9e6; border-radius: 6px; background: #fff; font-size: 11.5px; }\n\n.result-card {\n  border-radius: 8px;\n  padding: 10px 12px;\n  font-size: 12px;\n  line-height: 1.6;\n  margin-top: 8px;\n  display: grid;\n  gap: 4px;\n}\n.result-card.is-ok { background: var(--green-soft); border: 1px solid var(--green-border); color: var(--green); }\n.result-card.is-err { background: var(--red-soft); border: 1px solid var(--red-border); color: var(--red); }\n.mono-break { font-family: \"Cascadia Code\", Consolas, monospace; font-size: 11px; word-break: break-all; }\n\n.raw-json { margin-top: 10px; }\n.raw-json summary { cursor: pointer; font-size: 12px; color: #7e6d97; }\n.raw-json pre {\n  margin: 8px 0 0;\n  padding: 10px;\n  background: #f7f6fa;\n  border: 1px solid var(--border);\n  border-radius: 7px;\n  font-size: 11px;\n  white-space: pre-wrap;\n  overflow-wrap: anywhere;\n}\n\n.inspector-footer {\n  display: flex;\n  align-items: center;\n  justify-content: space-between;\n  border-top: 1px solid var(--border);\n  padding: 9px 14px;\n  background: #fcfbfe;\n  font-size: 10.5px;\n  color: #9385a3;\n  flex-shrink: 0;\n}\n\n/* 三档自由度徽章、X-Ray 透视、色板预览与外部 Agent 接入中心 */\n.dot.indigo { background: var(--accent); }\n.badge-row { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; }\n.freedom-badge {\n  display: inline-flex;\n  align-items: center;\n  border-radius: 5px;\n  padding: 2px 7px;\n  font-size: 10.5px;\n  font-weight: 600;\n  border: 1px solid transparent;\n}\n.freedom-badge.is-locked { background: var(--green-soft); color: var(--green); border-color: var(--green-border); }\n.freedom-badge.is-slot { background: var(--accent-soft); color: var(--accent); border-color: #d0ccf5; }\n.freedom-badge.is-vibe { background: var(--amber-soft); color: var(--amber); border-color: var(--amber-border); }\n.work-card.is-freedom-slot { border-color: #cbc6f3; }\n.work-card.is-freedom-vibe { border-color: var(--amber-border); }\n.work-card.agent-touched { box-shadow: 0 0 0 2.5px #37765b44, 0 8px 20px #37765b1c; }\n.agent-tag {\n  font-size: 10px;\n  font-weight: 650;\n  padding: 2px 6px;\n  border-radius: 5px;\n  background: #e3f5ec;\n  color: #216648;\n  border: 1px solid #b8dfcb;\n}\n\n.agent-pill {\n  min-height: 32px;\n  padding: 4px 10px;\n  border-radius: 99px;\n  display: inline-flex;\n  align-items: center;\n  gap: 7px;\n  font-size: 11.5px;\n  font-weight: 600;\n  border: 1px solid var(--border);\n  background: #faf9fc;\n  color: #5d566d;\n  transition: border-color .15s, background .15s;\n}\n.agent-pill:hover { border-color: #a59cdb; background: #f2f0fc; color: var(--accent); }\n.agent-pill.is-online { background: var(--green-soft); border-color: var(--green-border); color: var(--green); }\n\n.xray-meta-card {\n  background: #faf9fd;\n  border: 1px solid #e6e1f2;\n  border-radius: 8px;\n  padding: 10px 11px;\n  display: grid;\n  gap: 6px;\n}\n.xray-summary { margin: 0; font-size: 12px; color: var(--ink); line-height: 1.55; }\n.xray-guidance { font-size: 11.5px; color: #675e78; background: #fff; border: 1px dashed #dcd6eb; border-radius: 6px; padding: 6px 8px; line-height: 1.5; }\n\n.slot-preview-box {\n  margin-top: 10px;\n  border: 1px solid #dfd9ef;\n  border-radius: 8px;\n  padding: 10px;\n  background: #fcfbfe;\n}\n.slot-preview-title { font-size: 12px; font-weight: 650; color: var(--accent); margin-bottom: 4px; }\n.slot-chip-row { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 8px; }\n.slot-chip {\n  padding: 3px 9px;\n  border-radius: 99px;\n  font-size: 11px;\n  font-family: \"Cascadia Code\", Consolas, monospace;\n  border: 1px solid #dbd4ec;\n  background: #fff;\n  color: #665d78;\n}\n.slot-chip.active { background: var(--accent); color: #fff; border-color: var(--accent); }\n\n.swatch-row { display: flex; flex-wrap: wrap; gap: 5px; margin-bottom: 6px; }\n.swatch-chip {\n  display: inline-flex;\n  align-items: center;\n  gap: 4px;\n  font-size: 10px;\n  font-family: \"Cascadia Code\", Consolas, monospace;\n  padding: 2px 6px;\n  border-radius: 4px;\n  background: #fff;\n  border: 1px solid #e5e1ee;\n  color: #5c5769;\n}\n.swatch-dot { width: 10px; height: 10px; border-radius: 3px; border: 1px solid #00000022; flex-shrink: 0; }\n\n.ai-brief-box {\n  margin-top: 10px;\n  padding: 10px;\n  border-radius: 8px;\n  background: #f5f4fc;\n  border: 1px solid #dedaf5;\n  display: grid;\n  gap: 7px;\n}\n.ai-brief-title { font-size: 11.5px; font-weight: 650; color: var(--accent); }\n.ai-brief-box input {\n  width: 100%;\n  padding: 6px 8px;\n  border: 1px solid #d7d2ee;\n  border-radius: 6px;\n  background: #fff;\n  font-size: 11.5px;\n}\n\n.agent-status-banner {\n  border-radius: 8px;\n  padding: 10px 12px;\n  display: grid;\n  gap: 5px;\n  font-size: 12px;\n  line-height: 1.55;\n  margin-bottom: 14px;\n}\n.agent-status-banner.is-online { background: var(--green-soft); border: 1px solid var(--green-border); color: var(--green); }\n.agent-status-banner.is-idle { background: #faf9fd; border: 1px solid #e4dff0; color: #5b546b; }\n\n.code-block {\n  margin: 0 0 9px;\n  padding: 10px;\n  background: #f7f6fa;\n  border: 1px solid var(--border);\n  border-radius: 7px;\n  font-size: 11px;\n  line-height: 1.5;\n  white-space: pre-wrap;\n  overflow-wrap: anywhere;\n}\n.agent-btn-row { display: grid; gap: 7px; }\n.agent-log-list { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }\n.agent-log-list li {\n  border: 1px solid #e7e3f0;\n  border-radius: 7px;\n  padding: 7px 9px;\n  background: #faf9fc;\n  font-size: 11.5px;\n  display: grid;\n  gap: 3px;\n}\n.agent-log-list li.is-err { border-color: var(--red-border); background: var(--red-soft); }\n.agent-log-time { font-size: 10px; color: var(--muted); font-family: \"Cascadia Code\", Consolas, monospace; }\n.agent-log-tool { font-size: 11px; color: var(--accent); font-weight: 600; }\n.agent-log-msg { color: var(--ink); line-height: 1.45; }\n"
          },
          {
            "name": "author.html",
            "path": "studio/author_desk/author_ui/code/author.html",
            "text": "\u003c!doctype html\u003e\n\u003chtml lang=\"zh-CN\"\u003e\n\u003chead\u003e\n  \u003cmeta charset=\"utf-8\"\u003e\n  \u003cmeta name=\"viewport\" content=\"width=device-width, initial-scale=1\"\u003e\n  \u003ctitle\u003eCartridgeFlow · 设计台\u003c/title\u003e\n  \u003clink rel=\"stylesheet\" href=\"author.css\"\u003e\n  \u003cscript defer src=\"author_canvas_impl.js\"\u003e\u003c/script\u003e\n  \u003cscript defer src=\"author_canvas.js\"\u003e\u003c/script\u003e\n  \u003cscript defer src=\"author_inspector_impl.js\"\u003e\u003c/script\u003e\n  \u003cscript defer src=\"author_inspector.js\"\u003e\u003c/script\u003e\n  \u003cscript defer src=\"author_shell_impl.js\"\u003e\u003c/script\u003e\n  \u003cscript defer src=\"author.js\"\u003e\u003c/script\u003e\n\u003c/head\u003e\n\u003cbody\u003e\n  \u003cdiv class=\"app-shell\"\u003e\n    \u003c!-- 左侧导航栏（Gray2 / Gray3 暖灰边栏 #f5f5f3） --\u003e\n    \u003caside class=\"sidebar\" aria-label=\"卡带与流程导航\"\u003e\n      \u003cdiv class=\"brand\"\u003e\n        \u003cspan class=\"brand-icon\" aria-hidden=\"true\"\u003e\n          \u003csvg width=\"18\" height=\"18\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2.1\" stroke-linecap=\"round\" stroke-linejoin=\"round\"\u003e\n            \u003crect x=\"3\" y=\"3\" width=\"7\" height=\"7\" rx=\"1.6\"/\u003e\n            \u003crect x=\"14\" y=\"3\" width=\"7\" height=\"7\" rx=\"1.6\"/\u003e\n            \u003crect x=\"14\" y=\"14\" width=\"7\" height=\"7\" rx=\"1.6\"/\u003e\n            \u003cpath d=\"M10 6.5h4M17.5 10v4\"/\u003e\n          \u003c/svg\u003e\n        \u003c/span\u003e\n        \u003cdiv\u003e\n          \u003cstrong\u003eCartridgeFlow\u003c/strong\u003e\n          \u003csmall\u003e设计台 · AUTHOR C3\u003c/small\u003e\n        \u003c/div\u003e\n      \u003c/div\u003e\n\n      \u003cnav class=\"workspace-switch\" role=\"tablist\" aria-label=\"设计台模式\"\u003e\n        \u003cbutton id=\"tab-inspect\" type=\"button\" role=\"tab\" aria-selected=\"true\" class=\"active\"\u003e蓝图巡检\u003c/button\u003e\n        \u003cbutton id=\"tab-studio\" type=\"button\" role=\"tab\" aria-selected=\"false\"\u003e编排打包\u003c/button\u003e\n      \u003c/nav\u003e\n\n      \u003cdiv class=\"sidebar-label\"\u003e\n        \u003cspan\u003e当前卡带\u003c/span\u003e\n        \u003cspan id=\"card-count-tag\" class=\"mini-count\"\u003e0\u003c/span\u003e\n      \u003c/div\u003e\n\n      \u003cdiv class=\"project-tile active\"\u003e\n        \u003csvg width=\"15\" height=\"15\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"\u003e\n          \u003crect x=\"3\" y=\"4\" width=\"18\" height=\"16\" rx=\"2.5\"/\u003e\n          \u003cpath d=\"M8 9h8M8 13h5\"/\u003e\n        \u003c/svg\u003e\n        \u003cdiv class=\"project-tile-body\"\u003e\n          \u003clabel for=\"card-select\" class=\"sr-only\"\u003e选择卡带\u003c/label\u003e\n          \u003cselect id=\"card-select\" class=\"card-select\" disabled\u003e\u003c/select\u003e\n          \u003csmall id=\"card-digest-short\"\u003e正在连接作者宿主…\u003c/small\u003e\n        \u003c/div\u003e\n      \u003c/div\u003e\n\n      \u003cdiv class=\"sidebar-scroll\"\u003e\n        \u003cdiv class=\"sidebar-label\"\u003e\n          \u003cspan\u003e流程目录\u003c/span\u003e\n          \u003cspan id=\"step-count-tag\" class=\"mini-count\"\u003e0 步\u003c/span\u003e\n        \u003c/div\u003e\n        \u003cbutton id=\"dir-root-btn\" type=\"button\" class=\"directory-root active\"\u003e\n          \u003csvg width=\"14\" height=\"14\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"\u003e\n            \u003cpolygon points=\"12 2 2 7 12 12 22 7 12 2\"/\u003e\n            \u003cpolyline points=\"2 12 12 17 22 12\"/\u003e\n            \u003cpolyline points=\"2 17 12 22 22 17\"/\u003e\n          \u003c/svg\u003e\n          主流程\n          \u003cspan\u003e拓扑序\u003c/span\u003e\n        \u003c/button\u003e\n        \u003cul id=\"directory-list\" class=\"directory-list\" aria-label=\"卡带步骤目录\"\u003e\u003c/ul\u003e\n        \u003cp id=\"author-error\" class=\"sidebar-error\" role=\"alert\"\u003e\u003c/p\u003e\n      \u003c/div\u003e\n\n      \u003cdiv class=\"sidebar-assets\"\u003e\n        \u003cdiv class=\"sidebar-label\"\u003e\u003cspan\u003e工作区与代理\u003c/span\u003e\u003c/div\u003e\n        \u003cbutton id=\"asset-boundary-btn\" type=\"button\"\u003e\n          \u003csvg width=\"15\" height=\"15\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"\u003e\n            \u003cpath d=\"M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z\"/\u003e\n          \u003c/svg\u003e\n          \u003cspan\u003e公开边界与管家\u003c/span\u003e\n        \u003c/button\u003e\n        \u003cbutton id=\"asset-export-btn\" type=\"button\"\u003e\n          \u003csvg width=\"15\" height=\"15\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"\u003e\n            \u003cpath d=\"M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4\"/\u003e\n            \u003cpolyline points=\"7 10 12 15 17 10\"/\u003e\n            \u003cline x1=\"12\" y1=\"15\" x2=\"12\" y2=\"3\"/\u003e\n          \u003c/svg\u003e\n          \u003cspan\u003e校验与导出面板\u003c/span\u003e\n        \u003c/button\u003e\n        \u003cbutton id=\"asset-agent-btn\" type=\"button\"\u003e\n          \u003csvg width=\"15\" height=\"15\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"\u003e\n            \u003ccircle cx=\"12\" cy=\"12\" r=\"3\"/\u003e\n            \u003cpath d=\"M12 2v4M12 18v4M4.93 4.93l2.83 2.83M16.24 16.24l2.83 2.83M2 12h4M18 12h4M4.93 19.07l2.83-2.83M16.24 7.76l2.83-2.83\"/\u003e\n          \u003c/svg\u003e\n          \u003cspan\u003eAgent MCP 接入中心\u003c/span\u003e\n        \u003c/button\u003e\n      \u003c/div\u003e\n\n      \u003cfooter class=\"sidebar-footer\"\u003e\n        \u003ci id=\"conn-dot\" class=\"dot\"\u003e\u003c/i\u003e\n        \u003cspan id=\"conn-label\"\u003e正在连接宿主…\u003c/span\u003e\n      \u003c/footer\u003e\n    \u003c/aside\u003e\n\n    \u003c!-- 顶栏（60px 纯白工具条） --\u003e\n    \u003cheader class=\"topbar\"\u003e\n      \u003cdiv class=\"project-heading\"\u003e\n        \u003cspan class=\"workspace-label\"\u003e设计台\u003c/span\u003e\n        \u003ch1 id=\"card-title\"\u003e正在读取卡带目录…\u003c/h1\u003e\n        \u003cspan id=\"mode-pill\" class=\"version-pill\"\u003e只读巡检\u003c/span\u003e\n        \u003cdiv id=\"card-chips\" class=\"meta-chips\"\u003e\u003c/div\u003e\n      \u003c/div\u003e\n      \u003cdiv class=\"topbar-actions\"\u003e\n        \u003cbutton id=\"agent-pill-btn\" type=\"button\" class=\"agent-pill is-idle\" title=\"查看外部 AI Agent 连接状态与一键 MCP 配置\"\u003e\n          \u003ci id=\"agent-pill-dot\" class=\"dot\"\u003e\u003c/i\u003e\n          \u003cspan id=\"agent-pill-text\"\u003eAgent 未连接 · 接入指引\u003c/span\u003e\n        \u003c/button\u003e\n        \u003cbutton id=\"draft-add-step\" type=\"button\" class=\"button hidden\"\u003e+ 添加下游步骤\u003c/button\u003e\n        \u003cbutton id=\"draft-reset-btn\" type=\"button\" class=\"button hidden\"\u003e重置草稿\u003c/button\u003e\n        \u003cbutton id=\"draft-validate-btn\" type=\"button\" class=\"button hidden\"\u003e1. 校验草稿\u003c/button\u003e\n        \u003cbutton id=\"draft-export-btn\" type=\"button\" class=\"button primary hidden\"\u003e2. 一键导出卡带包\u003c/button\u003e\n      \u003c/div\u003e\n    \u003c/header\u003e\n\n    \u003c!-- 中央暖纸画布（C3b1 蓝图自由画布） --\u003e\n    \u003cmain class=\"center-stage\" aria-label=\"卡带拓扑画布\"\u003e\n      \u003cdiv class=\"canvas-surface\" id=\"canvas-surface\"\u003e\n        \u003cdiv class=\"canvas-heading\"\u003e\n          \u003cdiv class=\"canvas-topline\"\u003e\n            \u003cdiv class=\"canvas-path\"\u003e\n              \u003cbutton type=\"button\" id=\"crumb-root\" class=\"current\" title=\"复位居中视图\"\u003e主流程\u003c/button\u003e\n              \u003cspan class=\"crumb-sep\"\u003e›\u003c/span\u003e\n              \u003cspan id=\"crumb-card\" class=\"crumb-card\"\u003e加载中…\u003c/span\u003e\n            \u003c/div\u003e\n          \u003c/div\u003e\n        \u003c/div\u003e\n\n        \u003cdiv class=\"canvas-legend\" aria-hidden=\"true\"\u003e\n          \u003cspan\u003e\u003ci class=\"dot green\"\u003e\u003c/i\u003e 固定配方\u003c/span\u003e\n          \u003cspan\u003e\u003ci class=\"dot indigo\"\u003e\u003c/i\u003e 有界插槽\u003c/span\u003e\n          \u003cspan\u003e\u003ci class=\"dot amber\"\u003e\u003c/i\u003e AI 现场生成口\u003c/span\u003e\n        \u003c/div\u003e\n\n        \u003cdiv id=\"canvas-viewport\" class=\"canvas-viewport\"\u003e\n          \u003cdiv id=\"graph\" class=\"canvas-world\"\u003e\u003c/div\u003e\n        \u003c/div\u003e\n\n        \u003cdiv class=\"canvas-controls\" aria-label=\"画布缩放控制\"\u003e\n          \u003cbutton id=\"zoom-out\" type=\"button\" class=\"icon-button\" title=\"缩小画布\"\u003e−\u003c/button\u003e\n          \u003cspan id=\"zoom-label\"\u003e100%\u003c/span\u003e\n          \u003cbutton id=\"zoom-in\" type=\"button\" class=\"icon-button\" title=\"放大画布\"\u003e+\u003c/button\u003e\n          \u003ci\u003e\u003c/i\u003e\n          \u003cbutton id=\"zoom-fit\" type=\"button\" class=\"icon-button\" title=\"适应画布\"\u003e⊡\u003c/button\u003e\n        \u003c/div\u003e\n\n        \u003cdiv class=\"canvas-hint\"\u003e拖拽空白平移 · 滚轮缩放 · 拖拽卡片微调位置 · 点击连线跳转下游\u003c/div\u003e\n\n        \u003cdiv class=\"canvas-status\"\u003e\n          \u003cspan id=\"status-plan\"\u003e拓扑顺序：等待宿主响应…\u003c/span\u003e\n          \u003cspan id=\"status-guard\"\u003eC3 作者角色边界 · 仅作者端可审阅内部结构与导出\u003c/span\u003e\n        \u003c/div\u003e\n      \u003c/div\u003e\n    \u003c/main\u003e\n\n    \u003c!-- 右侧停靠式属性检查器（C3b2 节点与边界检查器） --\u003e\n    \u003caside class=\"inspector-dock\" aria-label=\"节点检查与卡带编排\"\u003e\n      \u003cdiv class=\"inspector-header\"\u003e\n        \u003cdiv\u003e\n          \u003cdiv id=\"insp-eyebrow\" class=\"eyebrow\"\u003eINSPECT · 节点拆解\u003c/div\u003e\n          \u003ch2 id=\"insp-title\"\u003e请选择画布节点\u003c/h2\u003e\n        \u003c/div\u003e\n        \u003cspan id=\"insp-badge\" class=\"sample-tag\"\u003e只读\u003c/span\u003e\n      \u003c/div\u003e\n\n      \u003cdiv class=\"detail-tabs\" role=\"tablist\" aria-label=\"右侧面板页签\"\u003e\n        \u003cbutton id=\"rtab-node\" type=\"button\" role=\"tab\" aria-selected=\"true\" class=\"active\"\u003e节点与透视\u003c/button\u003e\n        \u003cbutton id=\"rtab-boundary\" type=\"button\" role=\"tab\" aria-selected=\"false\"\u003e公开边界\u003c/button\u003e\n        \u003cbutton id=\"rtab-export\" type=\"button\" role=\"tab\" aria-selected=\"false\"\u003e校验与导出\u003c/button\u003e\n        \u003cbutton id=\"rtab-agent\" type=\"button\" role=\"tab\" aria-selected=\"false\"\u003eAgent 接入\u003c/button\u003e\n      \u003c/div\u003e\n\n      \u003cdiv class=\"inspector-scroll\"\u003e\n        \u003csection id=\"panel-node\" class=\"inspector-panel\"\u003e\n          \u003cdiv id=\"node-detail\" class=\"muted\"\u003e点击左侧目录或画布中的步骤节点查看详情。\u003c/div\u003e\n        \u003c/section\u003e\n\n        \u003csection id=\"panel-boundary\" class=\"inspector-panel hidden\"\u003e\n          \u003cdiv class=\"detail-section\"\u003e\n            \u003ch3\u003e卡带基础信息与实例管家说明\u003c/h3\u003e\n            \u003clabel class=\"field\"\u003e\n              \u003cspan\u003e卡带显示标题\u003c/span\u003e\n              \u003cinput id=\"draft-title\" type=\"text\" maxlength=\"120\" placeholder=\"例如：印刷报价增强版\"\u003e\n            \u003c/label\u003e\n            \u003clabel class=\"field\"\u003e\n              \u003cspan\u003e导出目录名（英文 / 数字 / 短横线）\u003c/span\u003e\n              \u003cinput id=\"draft-export-name\" type=\"text\" maxlength=\"48\" placeholder=\"print-quote-v2\"\u003e\n            \u003c/label\u003e\n            \u003clabel class=\"field\"\u003e\n              \u003cspan\u003e实例管家业务关注点（可选，不扩大权限）\u003c/span\u003e\n              \u003ctextarea id=\"draft-steward-note\" rows=\"3\" placeholder=\"例如：重点关注报价超时与份数超限提示\"\u003e\u003c/textarea\u003e\n            \u003c/label\u003e\n          \u003c/div\u003e\n\n          \u003cdiv class=\"detail-section\"\u003e\n            \u003ch3\u003e公开参数与作者锁定边界\u003c/h3\u003e\n            \u003cp class=\"tool-help\"\u003e勾选「公开给运行台」的字段会出现在客户运行台与热更新表单；取消勾选则锁定为作者固定值。\u003c/p\u003e\n            \u003cdiv id=\"draft-inputs-list\" class=\"draft-inputs-list\"\u003e\u003c/div\u003e\n          \u003c/div\u003e\n        \u003c/section\u003e\n\n        \u003csection id=\"panel-export\" class=\"inspector-panel hidden\"\u003e\n          \u003cdiv class=\"detail-section\"\u003e\n            \u003ch3\u003e便携目录卡带包（relay.package/1）\u003c/h3\u003e\n            \u003cp class=\"tool-help\"\u003e使用顶栏 \u003cstrong\u003e1. 校验草稿\u003c/strong\u003e 与 \u003cstrong\u003e2. 一键导出卡带包\u003c/strong\u003e：先经 \u003cstrong\u003eC1 卡带规则校验\u003c/strong\u003e，写盘后再自动过 \u003cstrong\u003eC2a 整包复验\u003c/strong\u003e。\u003c/p\u003e\n            \u003cdiv id=\"draft-val-box\" class=\"result-card hidden\"\u003e\u003c/div\u003e\n            \u003cdiv id=\"draft-export-box\" class=\"result-card hidden\"\u003e\u003c/div\u003e\n          \u003c/div\u003e\n\n          \u003cdiv class=\"detail-section\"\u003e\n            \u003ch3\u003e全部步骤清单（点击在画布定位）\u003c/h3\u003e\n            \u003cdiv id=\"draft-steps-list\" class=\"draft-steps-list\"\u003e\u003c/div\u003e\n          \u003c/div\u003e\n        \u003c/section\u003e\n\n        \u003csection id=\"panel-agent\" class=\"inspector-panel hidden\"\u003e\n          \u003cdiv id=\"agent-hub-body\" class=\"muted\"\u003e正在读取外部 Agent 桥接状态…\u003c/div\u003e\n        \u003c/section\u003e\n      \u003c/div\u003e\n\n      \u003cfooter class=\"inspector-footer\"\u003e\n        \u003cspan id=\"insp-footer-left\"\u003erelay.card/1\u003c/span\u003e\n        \u003cspan id=\"insp-footer-right\"\u003eC3b → C3b1 / C3b2 / C3c\u003c/span\u003e\n      \u003c/footer\u003e\n    \u003c/aside\u003e\n  \u003c/div\u003e\n\u003c/body\u003e\n\u003c/html\u003e\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/author_desk/author_ui/docs/room.md",
            "text": "# 设计台前端总装（C3b）\n\n专门承载作者设计台前端骨架、样式与状态编排，串联画布、透视检查器与外部 Agent 实时接入中心：\n\n- **纯生产 IPC 通道（`ports/entry.js`）**：对接真实 Tauri `desktop_request`（`catalog` / `inspect` / `author_xray` / `author_agent_status` / `author_sync_draft` / `author_validate_draft` / `author_export_package`），无硬编码原型假数据。\n- **外部 Agent 实时联动**：顶栏实时显示 Agent 连接胶囊，点击打开「Agent 接入」面板可一键复制 MCP 配置 JSON 与空白 AI 上手口令；外部 Agent 通过 `C3c` 修改插槽或草稿后，画布每 2.5 秒自动刷新并高亮变动节点。\n- **FBP 子房装配**：纯草稿模型与 AI 微调指引拼装沉淀在 `code/impl.js`，通过 `ports/entry.js` 装配 `C3b1` 画布与 `C3b2` 检查器。\n"
          }
        ]
      }
    },
    {
      "id": "C3b1",
      "name": "蓝图自由画布",
      "status": "已填示例",
      "summary": "承袭 Gray2/Gray3 风格的卡带 DAG 自由画布引擎：按拓扑列自动排布 work-card 节点，绘制带跨步拱形避让的贝塞尔依赖连线，支持平移、滚轮缩放、节点微调拖拽与连线点击跳转。",
      "inputs": [
        "relay.card/1 卡带结构（steps / tools / outputs）与拓扑执行序 plan",
        "画布容器 DOM（viewport / world / zoomLabel）与选中回调 onSelectStep"
      ],
      "outputs": [
        "交互式 work-card 节点层与 SVG 依赖连线层",
        "选中步骤事件、布局统计（ordered / edgesCount）与 fitView/zoomBy 控制句柄"
      ],
      "connections": [],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "画布自带一套完整的坐标变换与指针拖拽状态机（平移、缩放、节点位置覆盖、跨步拱形贝塞尔几何），与表单检查器或 IPC 编排流完全独立。",
        "这间房负责什么": "纯视图级拓扑排布、连线避让计算、节点卡片绘制与鼠标/键盘选点交互，不持有卡带草稿业务状态，也不发起任何 IPC 请求。",
        "相邻房间负责什么": "C3b 设计台前端总装负责 Tauri IPC 与草稿状态驱动；C3b2 节点与边界检查器负责右侧详情与表单编辑。"
      },
      "path": "studio/author_desk/author_ui/canvas",
      "metadata_path": "studio/author_desk/author_ui/canvas/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C3b",
      "files": {
        "connections": [
          {
            "name": "entry.js",
            "path": "studio/author_desk/author_ui/canvas/ports/entry.js",
            "text": "/* C3b1 蓝图自由画布 · 连接入口（对外暴露统一画布创建与布局端口） */\n(function (global) {\n  'use strict';\n\n  const impl = typeof require === 'function'\n    ? require('../code/impl.js')\n    : global.CFAuthorCanvasImpl;\n\n  const port = {\n    computeAutoLayout: impl.computeAutoLayout,\n    computeEdgeGeometry: impl.computeEdgeGeometry,\n    createCanvas: impl.createCanvas\n  };\n\n  if (typeof module !== 'undefined' \u0026\u0026 module.exports) module.exports = port;\n  global.CFAuthorCanvas = port;\n})(typeof window !== 'undefined' ? window : globalThis);\n"
          },
          {
            "name": "room.json",
            "path": "studio/author_desk/author_ui/canvas/ports/room.json",
            "text": "{\n  \"id\": \"C3b1\",\n  \"name\": \"蓝图自由画布\",\n  \"status\": \"已填示例\",\n  \"summary\": \"承袭 Gray2/Gray3 风格的卡带 DAG 自由画布引擎：按拓扑列自动排布 work-card 节点，绘制带跨步拱形避让的贝塞尔依赖连线，支持平移、滚轮缩放、节点微调拖拽与连线点击跳转。\",\n  \"inputs\": [\n    \"relay.card/1 卡带结构（steps / tools / outputs）与拓扑执行序 plan\",\n    \"画布容器 DOM（viewport / world / zoomLabel）与选中回调 onSelectStep\"\n  ],\n  \"outputs\": [\n    \"交互式 work-card 节点层与 SVG 依赖连线层\",\n    \"选中步骤事件、布局统计（ordered / edgesCount）与 fitView/zoomBy 控制句柄\"\n  ],\n  \"connections\": [],\n  \"division\": {\n    \"为什么要单独拆一间\": \"画布自带一套完整的坐标变换与指针拖拽状态机（平移、缩放、节点位置覆盖、跨步拱形贝塞尔几何），与表单检查器或 IPC 编排流完全独立。\",\n    \"这间房负责什么\": \"纯视图级拓扑排布、连线避让计算、节点卡片绘制与鼠标/键盘选点交互，不持有卡带草稿业务状态，也不发起任何 IPC 请求。\",\n    \"相邻房间负责什么\": \"C3b 设计台前端总装负责 Tauri IPC 与草稿状态驱动；C3b2 节点与边界检查器负责右侧详情与表单编辑。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.js",
            "path": "studio/author_desk/author_ui/canvas/code/impl.js",
            "text": "/* C3b1 蓝图自由画布 · 纯内部实现（DAG 自动排布、跨步拱形贝塞尔连线、平移/缩放/节点微调）\n * 严格遵守 FBP 边界：不引用任何其他房间，既可在浏览器中运行，也可在 Node 中直接单测布局算法。 */\n(function (global) {\n  'use strict';\n\n  const NODE_WIDTH = 236;\n  const NODE_PORT_Y = 56;\n  const COL_STEP_X = 316;\n  const ROW_STEP_Y = 196;\n\n  function computeAutoLayout(card, plan) {\n    const steps = new Map((card?.steps || []).map((s) =\u003e [s.id, s]));\n    const ordered = Array.isArray(plan) \u0026\u0026 plan.length\n      ? plan.filter((id) =\u003e steps.has(id))\n      : [...steps.keys()];\n    const edgeMap = new Map();\n\n    for (const step of card?.steps || []) {\n      for (const [argName, src] of Object.entries(step.args || {})) {\n        if (!src || !Object.hasOwn(src, 'step') || !steps.has(src.step)) continue;\n        const key = `${src.step}-\u003e${step.id}`;\n        if (!edgeMap.has(key)) edgeMap.set(key, { from: src.step, to: step.id, args: [] });\n        edgeMap.get(key).args.push(argName);\n      }\n    }\n\n    const edges = [...edgeMap.values()];\n    const colOf = new Map();\n    const rowCount = new Map();\n    const positions = new Map();\n\n    for (const id of ordered) {\n      const incoming = edges.filter((e) =\u003e e.to === id \u0026\u0026 colOf.has(e.from));\n      const col = incoming.length ? Math.max(...incoming.map((e) =\u003e colOf.get(e.from) + 1)) : 0;\n      const row = rowCount.get(col) || 0;\n      colOf.set(id, col);\n      rowCount.set(col, row + 1);\n      positions.set(id, { x: 40 + col * COL_STEP_X, y: 40 + row * ROW_STEP_Y });\n    }\n\n    return { ordered, edges, positions };\n  }\n\n  function computeEdgeGeometry(fromPos, toPos, skipIndex) {\n    const sx = fromPos.x + NODE_WIDTH;\n    const sy = fromPos.y + NODE_PORT_Y;\n    const tx = toPos.x;\n    const ty = toPos.y + NODE_PORT_Y;\n    const isSkipSameRow = (tx - fromPos.x) \u003e 380 \u0026\u0026 Math.abs(ty - sy) \u003c 60;\n\n    if (isSkipSameRow) {\n      const arcY = Math.min(fromPos.y, toPos.y) - 34 - (skipIndex % 3) * 26;\n      return {\n        isSkip: true,\n        d: `M ${sx} ${sy} C ${sx + 48} ${arcY}, ${tx - 48} ${arcY}, ${tx - 3} ${ty}`,\n        mx: (sx + tx) / 2,\n        my: arcY + 14\n      };\n    }\n\n    const dx = Math.max(56, Math.abs(tx - sx) * 0.45);\n    return {\n      isSkip: false,\n      d: `M ${sx} ${sy} C ${sx + dx} ${sy}, ${tx - dx} ${ty}, ${tx - 3} ${ty}`,\n      mx: (sx + tx) / 2,\n      my: (sy + ty) / 2\n    };\n  }\n\n  function el(tag, text, cls) {\n    const node = document.createElement(tag);\n    if (text) node.textContent = text;\n    if (cls) node.className = cls;\n    return node;\n  }\n\n  function svgEl(tag, attrs, parent) {\n    const node = document.createElementNS('http://www.w3.org/2000/svg', tag);\n    for (const [k, v] of Object.entries(attrs || {})) node.setAttribute(k, String(v));\n    if (parent) parent.append(node);\n    return node;\n  }\n\n  function describeInputs(step) {\n    const entries = Object.entries(step.args || {});\n    if (!entries.length) return '无显式入参';\n    return entries.map(([k, v]) =\u003e {\n      if (v \u0026\u0026 Object.hasOwn(v, 'input')) return `${k}←表单.${v.input}`;\n      if (v \u0026\u0026 Object.hasOwn(v, 'step')) return `${k}←步骤.${v.step}`;\n      return k;\n    }).join('、');\n  }\n\n  function describeOutputs(card, stepId, edges) {\n    const outs = Object.entries(card.outputs || {})\n      .filter(([, spec]) =\u003e spec?.from?.step === stepId)\n      .map(([k]) =\u003e k);\n    if (outs.length) return `输出：${outs.join('、')}`;\n    const down = edges.filter((e) =\u003e e.from === stepId).map((e) =\u003e e.to);\n    return down.length ? `流向：${down.join('、')}` : '中间步骤';\n  }\n\n  function createCanvas({ viewport, world, zoomLabel, onSelectStep }) {\n    let scale = 1;\n    let tx = 48;\n    let ty = 104;\n    let currentCard = null;\n    let currentPlan = [];\n    let currentSelectedId = null;\n    let isDraftMode = false;\n    let positions = new Map();\n    let edges = [];\n\n    function applyTransform() {\n      world.style.transform = `translate(${Math.round(tx)}px, ${Math.round(ty)}px) scale(${scale})`;\n      if (zoomLabel) zoomLabel.textContent = `${Math.round(scale * 100)}%`;\n    }\n\n    function drawEdgesOnly() {\n      const oldSvg = world.querySelector('.graph-svg');\n      if (oldSvg) oldSvg.remove();\n      const maxX = Math.max(820, ...[...positions.values()].map((p) =\u003e p.x + 320));\n      const maxY = Math.max(460, ...[...positions.values()].map((p) =\u003e p.y + 240));\n      const svg = svgEl('svg', { class: 'graph-svg', width: maxX, height: maxY, 'aria-label': '步骤依赖连线' });\n      const defs = svgEl('defs', {}, svg);\n\n      const m1 = svgEl('marker', {\n        id: 'cf-arrow', viewBox: '0 0 10 10', refX: 8.5, refY: 5, markerWidth: 6.5, markerHeight: 6.5, orient: 'auto'\n      }, defs);\n      svgEl('path', { d: 'M 0 1 L 9 5 L 0 9 z', class: 'graph-arrow' }, m1);\n\n      const m2 = svgEl('marker', {\n        id: 'cf-arrow-active', viewBox: '0 0 10 10', refX: 8.5, refY: 5, markerWidth: 6.5, markerHeight: 6.5, orient: 'auto'\n      }, defs);\n      svgEl('path', { d: 'M 0 1 L 9 5 L 0 9 z', class: 'graph-arrow-active' }, m2);\n\n      let skipIndex = 0;\n      for (const edge of edges) {\n        const from = positions.get(edge.from);\n        const to = positions.get(edge.to);\n        if (!from || !to) continue;\n        const geom = computeEdgeGeometry(from, to, skipIndex);\n        if (geom.isSkip) skipIndex += 1;\n        const active = currentSelectedId \u0026\u0026 (edge.from === currentSelectedId || edge.to === currentSelectedId);\n\n        const path = svgEl('path', {\n          d: geom.d,\n          class: `graph-edge${active ? ' is-active' : ''}`,\n          'marker-end': active ? 'url(#cf-arrow-active)' : 'url(#cf-arrow)'\n        }, svg);\n        svgEl('title', {}, path).textContent = `${edge.from} → ${edge.to}（参数：${edge.args.join(', ')}）`;\n        path.addEventListener('click', (ev) =\u003e {\n          ev.stopPropagation();\n          select(edge.to);\n        });\n\n        const lbl = edge.args.slice(0, 2).join(', ');\n        if (lbl) {\n          const pw = Math.max(42, lbl.length * 6.8 + 14);\n          svgEl('rect', { x: geom.mx - pw / 2, y: geom.my - 10, width: pw, height: 19, rx: 9.5, class: 'edge-pill-bg' }, svg);\n          svgEl('text', { x: geom.mx, y: geom.my + 3.5, 'text-anchor': 'middle', class: 'edge-pill-text' }, svg).textContent = lbl;\n        }\n      }\n      world.prepend(svg);\n    }\n\n    function select(stepId) {\n      currentSelectedId = stepId;\n      for (const cardEl of world.querySelectorAll('.work-card')) {\n        const isSel = cardEl.dataset.nodeId === stepId;\n        cardEl.classList.toggle('selected', isSel);\n        cardEl.setAttribute('aria-pressed', String(isSel));\n      }\n      drawEdgesOnly();\n      if (onSelectStep \u0026\u0026 currentCard) {\n        const step = (currentCard.steps || []).find((s) =\u003e s.id === stepId);\n        if (step) onSelectStep(step);\n      }\n    }\n\n    function fitView() {\n      if (!positions.size) return;\n      const rect = viewport.getBoundingClientRect();\n      if (!rect.width || !rect.height) return;\n      const xs = [...positions.values()].map((p) =\u003e p.x);\n      const ys = [...positions.values()].map((p) =\u003e p.y);\n      const minX = Math.min(...xs);\n      const minY = Math.min(...ys);\n      const maxX = Math.max(...xs) + NODE_WIDTH;\n      const maxY = Math.max(...ys) + 174;\n      const contentW = Math.max(260, maxX - minX);\n      const contentH = Math.max(180, maxY - minY);\n      const padX = 72;\n      const padTop = 98;\n      const padBottom = 86;\n      const availW = Math.max(200, rect.width - padX * 2);\n      const availH = Math.max(160, rect.height - padTop - padBottom);\n      scale = Math.min(1.12, Math.max(0.55, Math.min(availW / contentW, availH / contentH)));\n      tx = padX + (availW - contentW * scale) / 2 - minX * scale;\n      ty = padTop + (availH - contentH * scale) / 2 - minY * scale;\n      applyTransform();\n    }\n\n    function clear(emptyTitle, emptyDesc) {\n      currentCard = null;\n      currentPlan = [];\n      currentSelectedId = null;\n      positions = new Map();\n      edges = [];\n      world.replaceChildren();\n      world.classList.add('is-empty');\n      world.style.transform = '';\n      const box = el('div', '', 'canvas-empty');\n      box.append(el('strong', emptyTitle || '未加载卡带'), el('p', emptyDesc || ''));\n      world.append(box);\n    }\n\n    function render(card, plan, opts = {}) {\n      world.classList.remove('is-empty');\n      const keepPositions = opts.keepPositions === true;\n      isDraftMode = opts.draftMode === true;\n      const xraySteps = opts.xray?.steps || {};\n      const highlightedStepId = opts.highlightedStepId || null;\n      currentCard = card;\n      const layout = computeAutoLayout(card, plan);\n      currentPlan = layout.ordered;\n      edges = layout.edges;\n\n      if (!keepPositions) {\n        positions = layout.positions;\n      } else {\n        const next = new Map();\n        for (const [id, p] of layout.positions.entries()) {\n          next.set(id, positions.get(id) || p);\n        }\n        positions = next;\n      }\n\n      world.replaceChildren();\n      const stepsById = new Map((card.steps || []).map((s) =\u003e [s.id, s]));\n\n      currentPlan.forEach((stepId, index) =\u003e {\n        const step = stepsById.get(stepId);\n        const pos = positions.get(stepId);\n        if (!step || !pos) return;\n        const toolDef = card.tools?.[step.tool] || { role: '未声明角色', name: step.tool };\n        const stepXray = xraySteps[step.id] || null;\n        const freedom = stepXray?.freedom || 'locked';\n        const freedomText = freedom === 'slot'\n          ? '有界插槽 · 可换样例'\n          : freedom === 'vibe'\n            ? 'AI 现场生成口'\n            : '固定配方';\n\n        const isAgentTouched = highlightedStepId \u0026\u0026 highlightedStepId === step.id;\n        const cardEl = el(\n          'article',\n          '',\n          `work-card is-freedom-${freedom}${isDraftMode ? ' is-draft' : ''}${isAgentTouched ? ' agent-touched' : ''}`\n        );\n        cardEl.dataset.nodeId = step.id;\n        cardEl.setAttribute('role', 'button');\n        cardEl.setAttribute('tabindex', '0');\n        cardEl.style.left = `${pos.x}px`;\n        cardEl.style.top = `${pos.y}px`;\n\n        const main = el('div', '', 'work-card-main');\n        const head = el('div', '', 'work-card-head');\n        head.append(\n          el('span', String(index + 1).padStart(2, '0'), 'node-number'),\n          el('span', step.id, 'node-title')\n        );\n        const toolLine = el('div', `${toolDef.role} / ${toolDef.name}`, 'node-tool-line');\n        const details = el('div', '', 'canvas-real-details');\n        details.append(\n          el('span', `读：${describeInputs(step)}`),\n          el('span', describeOutputs(card, step.id, edges))\n        );\n        const badgeRow = el('div', '', 'badge-row');\n        badgeRow.append(el('span', freedomText, `freedom-badge is-${freedom}`));\n        if (isDraftMode) badgeRow.append(el('span', '草稿', 'form-badge is-draft'));\n        if (isAgentTouched) badgeRow.append(el('span', 'Agent 刚操作', 'agent-tag'));\n        main.append(head, toolLine, details, badgeRow);\n\n        const strip = el('div', '', 'recipe-strip');\n        const slotCount = Array.isArray(stepXray?.slot_ids) ? stepXray.slot_ids.length : 0;\n        strip.append(\n          el('span', slotCount ? `插槽×${slotCount} · 别名 ${step.tool}` : `别名：${step.tool}`),\n          el('span', isDraftMode ? '右侧编辑 ›' : '透视源码 ›')\n        );\n\n        cardEl.append(main, strip, el('span', '', 'port port-in'), el('span', '', 'port port-out'));\n\n        let dragStart = null;\n        let moved = false;\n        cardEl.addEventListener('pointerdown', (ev) =\u003e {\n          if (ev.button !== 0) return;\n          ev.stopPropagation();\n          dragStart = { x: ev.clientX, y: ev.clientY, ox: pos.x, oy: pos.y };\n          moved = false;\n          cardEl.setPointerCapture(ev.pointerId);\n        });\n        cardEl.addEventListener('pointermove', (ev) =\u003e {\n          if (!dragStart) return;\n          const dx = (ev.clientX - dragStart.x) / scale;\n          const dy = (ev.clientY - dragStart.y) / scale;\n          if (Math.hypot(dx, dy) \u003e 4) moved = true;\n          if (!moved) return;\n          pos.x = Math.round(dragStart.ox + dx);\n          pos.y = Math.round(dragStart.oy + dy);\n          cardEl.style.left = `${pos.x}px`;\n          cardEl.style.top = `${pos.y}px`;\n          drawEdgesOnly();\n        });\n        cardEl.addEventListener('pointerup', (ev) =\u003e {\n          if (!dragStart) return;\n          dragStart = null;\n          try { cardEl.releasePointerCapture(ev.pointerId); } catch {}\n          if (!moved) select(step.id);\n        });\n        cardEl.addEventListener('keydown', (ev) =\u003e {\n          if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); select(step.id); }\n        });\n\n        world.append(cardEl);\n      });\n\n      const nextSel = opts.selectedId \u0026\u0026 stepsById.has(opts.selectedId)\n        ? opts.selectedId\n        : (currentSelectedId \u0026\u0026 stepsById.has(currentSelectedId) ? currentSelectedId : currentPlan[0] || null);\n      if (nextSel) select(nextSel);\n      else drawEdgesOnly();\n\n      if (!keepPositions) requestAnimationFrame(fitView);\n      return { ordered: currentPlan, edgesCount: edges.length };\n    }\n\n    let panStart = null;\n    viewport.addEventListener('pointerdown', (ev) =\u003e {\n      if (ev.button !== 0 || !currentCard) return;\n      if (ev.target.closest('.work-card')) return;\n      panStart = { x: ev.clientX, y: ev.clientY, ox: tx, oy: ty };\n      viewport.classList.add('is-panning');\n      viewport.setPointerCapture(ev.pointerId);\n    });\n    viewport.addEventListener('pointermove', (ev) =\u003e {\n      if (!panStart) return;\n      tx = panStart.ox + (ev.clientX - panStart.x);\n      ty = panStart.oy + (ev.clientY - panStart.y);\n      applyTransform();\n    });\n    viewport.addEventListener('pointerup', (ev) =\u003e {\n      if (!panStart) return;\n      panStart = null;\n      viewport.classList.remove('is-panning');\n      try { viewport.releasePointerCapture(ev.pointerId); } catch {}\n    });\n    viewport.addEventListener('wheel', (ev) =\u003e {\n      if (!currentCard) return;\n      ev.preventDefault();\n      const factor = ev.deltaY \u003c 0 ? 1.1 : 0.9;\n      const next = Math.min(1.75, Math.max(0.45, +(scale * factor).toFixed(3)));\n      const rect = viewport.getBoundingClientRect();\n      const mx = ev.clientX - rect.left;\n      const my = ev.clientY - rect.top;\n      tx = mx - ((mx - tx) / scale) * next;\n      ty = my - ((my - ty) / scale) * next;\n      scale = next;\n      applyTransform();\n    }, { passive: false });\n\n    return {\n      render,\n      clear,\n      select,\n      fitView,\n      zoomBy(delta) {\n        if (!currentCard) return;\n        scale = Math.min(1.75, Math.max(0.45, +(scale + delta).toFixed(2)));\n        applyTransform();\n      },\n      getSelectedId() { return currentSelectedId; }\n    };\n  }\n\n  const exportsObj = { computeAutoLayout, computeEdgeGeometry, createCanvas };\n  if (typeof module !== 'undefined' \u0026\u0026 module.exports) module.exports = exportsObj;\n  global.CFAuthorCanvasImpl = exportsObj;\n})(typeof window !== 'undefined' ? window : globalThis);\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/author_desk/author_ui/canvas/docs/room.md",
            "text": "# 蓝图自由画布（C3b1）\n\n负责设计台中央暖纸点阵画布的几何排布、SVG 贝塞尔连线与鼠标交互，不触碰任何 Tauri IPC 或卡带持久化状态：\n\n- **三档自由度可视化**：在 `work-card` 节点卡片上直接标注 `固定配方` / `有界插槽` / `AI 现场生成口` 徽章与插槽计数，并高亮外部 Agent 刚修改或透视的步骤。\n- **纯算法可测**：`computeAutoLayout` 与 `computeEdgeGeometry` 不依赖 DOM，自动按拓扑列排布节点并对同行跨步连线自动向上起拱，避免遮挡中间卡片。\n- **单一视图状态机**：仅维护 `scale / tx / ty / positions / selectedId` 五项视口状态，支持空白拖拽平移、滚轮居中缩放、节点轻拖微调与空态居中提示。\n"
          }
        ]
      }
    },
    {
      "id": "C3b2",
      "name": "节点与边界检查器",
      "status": "已填示例",
      "summary": "承袭 Gray2/Gray3 停靠式检查器：负责只读节点拆解、草稿步骤直编、公开/作者锁定输入边界表单、步骤清单以及 C1/C2a 校验与导出结果卡片渲染。",
      "inputs": [
        "当前选中步骤、卡带草稿对象与校验/导出返回结果",
        "右侧停靠面板 DOM 容器与编辑回调（重命名、切工具、改依赖、删除、定位）"
      ],
      "outputs": [
        "结构化节点拆解视图、草稿编辑表单与公开边界控件",
        "C1 校验与 C2a 便携包复验结果卡片"
      ],
      "connections": [],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "右侧检查器承载全部表单字段渲染与校验/导出结果呈现，其变化原因（字段形态、提示文案、边界表单控件）与画布几何或 Tauri IPC 桥完全不同。",
        "这间房负责什么": "纯表单与详情 DOM 渲染，通过回调把用户编辑动作上抛给 C3b，不持有全局状态也不直接调用 IPC。",
        "相邻房间负责什么": "C3b 设计台前端总装负责维护草稿状态与调用 Tauri IPC；C3b1 蓝图自由画布负责中央节点图与连线交互。"
      },
      "path": "studio/author_desk/author_ui/inspector",
      "metadata_path": "studio/author_desk/author_ui/inspector/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C3b",
      "files": {
        "connections": [
          {
            "name": "entry.js",
            "path": "studio/author_desk/author_ui/inspector/ports/entry.js",
            "text": "/* C3b2 节点与边界检查器 · 连接入口（对外暴露右侧检查器与 Agent 接入中心渲染端口） */\n(function (global) {\n  'use strict';\n\n  const impl = typeof require === 'function'\n    ? require('../code/impl.js')\n    : global.CFAuthorInspectorImpl;\n\n  const port = {\n    describeRef: impl.describeRef,\n    renderNodeInspect: impl.renderNodeInspect,\n    renderNodeDraftEditor: impl.renderNodeDraftEditor,\n    renderDraftInputs: impl.renderDraftInputs,\n    renderDraftStepsList: impl.renderDraftStepsList,\n    renderValidationResult: impl.renderValidationResult,\n    renderExportResult: impl.renderExportResult,\n    renderAgentHub: impl.renderAgentHub\n  };\n\n  if (typeof module !== 'undefined' \u0026\u0026 module.exports) module.exports = port;\n  global.CFAuthorInspector = port;\n})(typeof window !== 'undefined' ? window : globalThis);\n"
          },
          {
            "name": "room.json",
            "path": "studio/author_desk/author_ui/inspector/ports/room.json",
            "text": "{\n  \"id\": \"C3b2\",\n  \"name\": \"节点与边界检查器\",\n  \"status\": \"已填示例\",\n  \"summary\": \"承袭 Gray2/Gray3 停靠式检查器：负责只读节点拆解、草稿步骤直编、公开/作者锁定输入边界表单、步骤清单以及 C1/C2a 校验与导出结果卡片渲染。\",\n  \"inputs\": [\n    \"当前选中步骤、卡带草稿对象与校验/导出返回结果\",\n    \"右侧停靠面板 DOM 容器与编辑回调（重命名、切工具、改依赖、删除、定位）\"\n  ],\n  \"outputs\": [\n    \"结构化节点拆解视图、草稿编辑表单与公开边界控件\",\n    \"C1 校验与 C2a 便携包复验结果卡片\"\n  ],\n  \"connections\": [],\n  \"division\": {\n    \"为什么要单独拆一间\": \"右侧检查器承载全部表单字段渲染与校验/导出结果呈现，其变化原因（字段形态、提示文案、边界表单控件）与画布几何或 Tauri IPC 桥完全不同。\",\n    \"这间房负责什么\": \"纯表单与详情 DOM 渲染，通过回调把用户编辑动作上抛给 C3b，不持有全局状态也不直接调用 IPC。\",\n    \"相邻房间负责什么\": \"C3b 设计台前端总装负责维护草稿状态与调用 Tauri IPC；C3b1 蓝图自由画布负责中央节点图与连线交互。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.js",
            "path": "studio/author_desk/author_ui/inspector/code/impl.js",
            "text": "/* C3b2 节点与边界检查器 · 纯内部实现\n * 负责：节点拆解与三档自由度源码透视（Recipe X-Ray）、插槽样例色板预览、AI 微调指引复制、\n * 草稿步骤直编、公开参数边界表单、C1/C2a 校验与导出卡片、以及 Agent 接入中心面板渲染。 */\n(function (global) {\n  'use strict';\n\n  function el(tag, text, cls) {\n    const node = document.createElement(tag);\n    if (text) node.textContent = text;\n    if (cls) node.className = cls;\n    return node;\n  }\n\n  function describeRef(ref) {\n    if (ref \u0026\u0026 Object.hasOwn(ref, 'input')) return ['表单输入', ref.input];\n    if (ref \u0026\u0026 Object.hasOwn(ref, 'step')) return ['上游步骤', ref.step];\n    if (ref \u0026\u0026 Object.hasOwn(ref, 'literal')) return ['固定常量', JSON.stringify(ref.literal)];\n    return ['引用', JSON.stringify(ref)];\n  }\n\n  function freedomBadgeMeta(freedom) {\n    if (freedom === 'slot') return { text: '有界插槽 · 可按样例替换', cls: 'freedom-badge is-slot' };\n    if (freedom === 'vibe') return { text: 'AI 现场生成口 · 契约有界', cls: 'freedom-badge is-vibe' };\n    return { text: '固定配方 · 确定性管线', cls: 'freedom-badge is-locked' };\n  }\n\n  function copyText(text, btn) {\n    const done = () =\u003e {\n      const old = btn.textContent;\n      btn.textContent = '✓ 已复制';\n      setTimeout(() =\u003e { btn.textContent = old; }, 1600);\n    };\n    if (navigator.clipboard \u0026\u0026 navigator.clipboard.writeText) {\n      navigator.clipboard.writeText(text).then(done).catch(() =\u003e fallbackCopy(text, done));\n    } else {\n      fallbackCopy(text, done);\n    }\n  }\n\n  function fallbackCopy(text, onDone) {\n    const ta = document.createElement('textarea');\n    ta.value = text;\n    ta.style.position = 'fixed';\n    ta.style.opacity = '0';\n    document.body.append(ta);\n    ta.select();\n    try { document.execCommand('copy'); } catch {}\n    ta.remove();\n    if (onDone) onDone();\n  }\n\n  function renderSlotSwatches(content, rgbKeys) {\n    if (!content || !Array.isArray(rgbKeys) || !rgbKeys.length) return null;\n    const row = el('div', '', 'swatch-row');\n    rgbKeys.slice(0, 8).forEach((k) =\u003e {\n      const rgb = content[k];\n      if (!Array.isArray(rgb) || rgb.length !== 3) return;\n      const chip = el('span', '', 'swatch-chip');\n      const dot = el('i', '', 'swatch-dot');\n      dot.style.background = `rgb(${rgb[0]}, ${rgb[1]}, ${rgb[2]})`;\n      chip.append(dot, document.createTextNode(k));\n      row.append(chip);\n    });\n    return row.childElementCount ? row : null;\n  }\n\n  function renderXraySections(container, card, step, xray, callbacks) {\n    const stepXray = xray?.steps?.[step.id];\n    if (!stepXray) return;\n\n    const allSlots = Array.isArray(xray?.slots) ? xray.slots : [];\n    const linkedSlots = (stepXray.slot_ids || [])\n      .map((sid) =\u003e allSlots.find((s) =\u003e s.id === sid))\n      .filter(Boolean);\n\n    // 1. 三档自由度与微调边界说明\n    const secFreedom = el('div', '', 'detail-section');\n    secFreedom.append(el('h3', '自由度边界与内部透视（X-Ray）'));\n    const fMeta = freedomBadgeMeta(stepXray.freedom);\n    const metaBox = el('div', '', 'xray-meta-card');\n    metaBox.append(\n      el('span', fMeta.text, fMeta.cls),\n      el('p', stepXray.summary || '', 'xray-summary'),\n      el('div', `微调指引：${stepXray.vibe_guidance || ''}`, 'xray-guidance')\n    );\n    secFreedom.append(metaBox);\n\n    // 2. 关联有界插槽与真实样例预览\n    if (linkedSlots.length) {\n      for (const slot of linkedSlots) {\n        const slotBox = el('div', '', 'slot-preview-box');\n        slotBox.append(\n          el('div', `有界插槽：${slot.title}`, 'slot-preview-title'),\n          el('p', slot.description || '', 'tool-help')\n        );\n        const items = Array.isArray(slot.items) ? slot.items : [];\n        const chipBar = el('div', '', 'slot-chip-row');\n        const previewHost = el('div', '', 'slot-json-host');\n\n        const showItem = (item, activeBtn) =\u003e {\n          for (const b of chipBar.querySelectorAll('button')) b.classList.remove('active');\n          if (activeBtn) activeBtn.classList.add('active');\n          previewHost.replaceChildren();\n          const swatches = renderSlotSwatches(item.content, slot.rgb_keys);\n          if (swatches) previewHost.append(swatches);\n          const preWrap = el('details', '', 'raw-json');\n          preWrap.open = items.length \u003c= 1;\n          preWrap.append(\n            el('summary', `样例文件：${item.path}（点击展开 JSON 契约）`),\n            el('pre', JSON.stringify(item.content, null, 2))\n          );\n          previewHost.append(preWrap);\n        };\n\n        items.forEach((item, idx) =\u003e {\n          const btn = el('button', item.id, `slot-chip${idx === 0 ? ' active' : ''}`);\n          btn.type = 'button';\n          btn.title = item.display_name || item.id;\n          btn.addEventListener('click', () =\u003e showItem(item, btn));\n          chipBar.append(btn);\n        });\n        if (items.length) showItem(items[0], chipBar.firstElementChild);\n        slotBox.append(chipBar, previewHost);\n        secFreedom.append(slotBox);\n      }\n    }\n\n    // 3. 源码实现片段（server.py 等）\n    if (stepXray.source?.snippet) {\n      const src = stepXray.source;\n      const codeDetails = el('details', '', 'raw-json xray-source');\n      codeDetails.append(\n        el('summary', `查看内部实现源码：${src.file} · L${src.start_line}-L${src.end_line} (${src.symbol})`),\n        el('pre', src.snippet)\n      );\n      secFreedom.append(codeDetails);\n    }\n\n    // 4. 一键生成「发给外部 AI 的微调指引」\n    if (callbacks?.onBuildAiBrief) {\n      const briefWrap = el('div', '', 'ai-brief-box');\n      briefWrap.append(el('div', '交给外部 AI 微调此环节', 'ai-brief-title'));\n      const goalInput = document.createElement('input');\n      goalInput.type = 'text';\n      goalInput.placeholder = linkedSlots.length\n        ? '例如：照着样例加一套暖纸编辑风动效模板并设为默认'\n        : '例如：把这一步的观点语气调得更克制、保留原契约';\n      const copyBtn = el('button', '复制 AI 微调指引（含源码行号与契约）', 'button');\n      copyBtn.type = 'button';\n      copyBtn.addEventListener('click', () =\u003e {\n        const brief = callbacks.onBuildAiBrief(card, step, stepXray, linkedSlots, goalInput.value.trim());\n        copyText(brief, copyBtn);\n      });\n      briefWrap.append(goalInput, copyBtn);\n      secFreedom.append(briefWrap);\n    }\n\n    container.append(secFreedom);\n  }\n\n  function renderNodeInspect(container, card, step, xray, callbacks) {\n    container.replaceChildren();\n    const toolDef = card.tools?.[step.tool] || { role: '?', name: step.tool };\n\n    renderXraySections(container, card, step, xray, callbacks);\n\n    const sec1 = el('div', '', 'detail-section');\n    sec1.append(el('h3', '步骤与工具绑定'));\n    const dl1 = el('dl', '', 'key-values');\n    [\n      ['步骤 ID', step.id],\n      ['授权角色', toolDef.role],\n      ['工具名称', `${toolDef.name}（别名 ${step.tool}）`]\n    ].forEach(([k, v]) =\u003e {\n      const row = el('div');\n      row.append(el('dt', k), el('dd', v));\n      dl1.append(row);\n    });\n    sec1.append(dl1);\n\n    const sec2 = el('div', '', 'detail-section');\n    sec2.append(el('h3', '输入参数来源'));\n    const entries = Object.entries(step.args || {});\n    if (!entries.length) {\n      sec2.append(el('p', '该步骤无需入参。', 'muted'));\n    } else {\n      const dl2 = el('dl', '', 'key-values');\n      for (const [argName, ref] of entries) {\n        const [kind, target] = describeRef(ref);\n        const row = el('div');\n        const dd = el('dd');\n        dd.append(el('span', kind, 'kv-tag'), document.createTextNode(target));\n        row.append(el('dt', argName), dd);\n        dl2.append(row);\n      }\n      sec2.append(dl2);\n    }\n\n    const sec3 = el('div', '', 'detail-section');\n    sec3.append(el('h3', '流向下游与最终输出'));\n    const relatedOutputs = Object.entries(card.outputs || {}).filter(([, spec]) =\u003e spec?.from?.step === step.id);\n    const downstream = (card.steps || [])\n      .filter((s) =\u003e Object.values(s.args || {}).some((v) =\u003e v?.step === step.id))\n      .map((s) =\u003e s.id);\n    const dl3 = el('dl', '', 'key-values');\n    const rOut = el('div');\n    rOut.append(\n      el('dt', '卡带输出'),\n      el('dd', relatedOutputs.length ? relatedOutputs.map(([k, s]) =\u003e `outputs.${k} (${s.type || 'any'})`).join('、') : '非终态输出')\n    );\n    const rDown = el('div');\n    rDown.append(el('dt', '下游步骤'), el('dd', downstream.length ? downstream.join('、') : '无后续依赖步骤'));\n    dl3.append(rOut, rDown);\n    sec3.append(dl3);\n\n    const raw = el('details', '', 'raw-json');\n    raw.append(\n      el('summary', '查看原始 JSON 声明'),\n      el('pre', JSON.stringify({ id: step.id, tool: toolDef, args: step.args }, null, 2))\n    );\n\n    container.append(sec1, sec2, sec3, raw);\n  }\n\n  function renderNodeDraftEditor(container, draftState, step, callbacks, xray) {\n    container.replaceChildren();\n    const steps = draftState.card.steps || [];\n    const idx = steps.indexOf(step);\n    const toolAliases = Object.keys(draftState.card.tools || {});\n\n    const secEdit = el('div', '', 'detail-section');\n    secEdit.append(el('h3', `编辑草稿节点（第 ${idx + 1} 步）`));\n\n    const fId = el('label', '', 'field');\n    fId.append(el('span', '步骤 ID（唯一英文标识）'));\n    const idIn = document.createElement('input');\n    idIn.type = 'text';\n    idIn.value = step.id;\n    idIn.addEventListener('change', () =\u003e callbacks.onRenameStep(step, idIn.value.trim()));\n    fId.append(idIn);\n\n    const fTool = el('label', '', 'field');\n    fTool.append(el('span', '调用工具'));\n    const toolSel = document.createElement('select');\n    for (const alias of toolAliases) {\n      const opt = el('option', `${alias} (${draftState.card.tools[alias].role} / ${draftState.card.tools[alias].name})`);\n      opt.value = alias;\n      toolSel.append(opt);\n    }\n    toolSel.value = step.tool;\n    toolSel.addEventListener('change', () =\u003e callbacks.onChangeTool(step, toolSel.value));\n    fTool.append(toolSel);\n\n    const fDep = el('label', '', 'field');\n    fDep.append(el('span', '上游依赖步骤'));\n    const depSel = document.createElement('select');\n    const noneOpt = el('option', '无上游步骤依赖');\n    noneOpt.value = '';\n    depSel.append(noneOpt);\n    for (const other of steps) {\n      if (other === step) continue;\n      const opt = el('option', `依赖上游：${other.id}`);\n      opt.value = other.id;\n      depSel.append(opt);\n    }\n    const curDep = Object.values(step.args || {}).find((v) =\u003e v \u0026\u0026 Object.hasOwn(v, 'step'))?.step || '';\n    depSel.value = curDep;\n    depSel.addEventListener('change', () =\u003e callbacks.onChangeDep(step, depSel.value));\n    fDep.append(depSel);\n\n    const delBtn = el('button', '删除此步骤', 'button danger');\n    delBtn.type = 'button';\n    delBtn.disabled = steps.length \u003c= 1;\n    delBtn.addEventListener('click', () =\u003e callbacks.onDeleteStep(idx));\n\n    secEdit.append(fId, fTool, fDep, delBtn);\n    container.append(secEdit);\n\n    const readBox = el('div');\n    renderNodeInspect(readBox, draftState.card, step, xray, callbacks);\n    container.append(readBox);\n  }\n\n  function renderDraftInputs(container, draftState, onMutate) {\n    container.replaceChildren();\n    if (!draftState?.view_inputs?.length) {\n      container.append(el('p', '当前卡带无输入参数。', 'muted'));\n      return;\n    }\n    draftState.view_inputs.forEach((inp, idx) =\u003e {\n      const card = el('div', '', 'draft-input-card');\n      const head = el('div', '', 'draft-input-head');\n      head.append(el('strong', inp.key));\n\n      const chkWrap = el('label', '', 'draft-check');\n      const chk = document.createElement('input');\n      chk.type = 'checkbox';\n      chk.checked = !!inp.public;\n      const tag = el('span', inp.public ? '公开给运行台' : '作者锁定固定值', 'draft-pub-tag');\n      tag.dataset.pubState = inp.public ? 'public' : 'fixed';\n      chk.addEventListener('change', () =\u003e {\n        draftState.view_inputs[idx].public = chk.checked;\n        tag.textContent = chk.checked ? '公开给运行台' : '作者锁定固定值';\n        tag.dataset.pubState = chk.checked ? 'public' : 'fixed';\n        if (onMutate) onMutate();\n      });\n      chkWrap.append(chk, tag);\n      head.append(chkWrap);\n\n      const lblIn = document.createElement('input');\n      lblIn.type = 'text';\n      lblIn.value = inp.label;\n      lblIn.placeholder = '显示名称';\n      lblIn.addEventListener('input', () =\u003e {\n        draftState.view_inputs[idx].label = lblIn.value;\n        if (onMutate) onMutate();\n      });\n\n      const defIn = document.createElement('input');\n      defIn.type = 'text';\n      defIn.value = inp.default;\n      defIn.placeholder = '默认值';\n      defIn.addEventListener('input', () =\u003e {\n        draftState.view_inputs[idx].default = defIn.value;\n        if (onMutate) onMutate();\n      });\n\n      const row = el('div', '', 'inline-row');\n      row.append(lblIn, defIn);\n      card.append(head, row);\n      if (Array.isArray(inp.choices) \u0026\u0026 inp.choices.length) {\n        card.append(el('div', `可选枚举：${inp.choices.join(' · ')}`, 'muted mono-break'));\n      }\n      container.append(card);\n    });\n  }\n\n  function renderDraftStepsList(container, draftState, callbacks) {\n    container.replaceChildren();\n    const steps = draftState?.card?.steps || [];\n    steps.forEach((step, idx) =\u003e {\n      const card = el('div', '', 'draft-step-card');\n      const head = el('div', '', 'draft-step-head');\n      const left = el('div', '', 'draft-step-title');\n      left.append(el('span', String(idx + 1).padStart(2, '0'), 'directory-number'), el('strong', step.id));\n      const jumpBtn = el('button', '在画布定位', 'button');\n      jumpBtn.type = 'button';\n      jumpBtn.addEventListener('click', () =\u003e callbacks.onFocusStep(step.id));\n      head.append(left, jumpBtn);\n      const toolDef = draftState.card.tools?.[step.tool] || { role: '?', name: step.tool };\n      card.append(head, el('div', `${toolDef.role} / ${toolDef.name}`, 'node-tool-line'));\n      container.append(card);\n    });\n  }\n\n  function renderValidationResult(box, res) {\n    box.classList.remove('hidden');\n    box.classList.toggle('is-ok', res.valid === true);\n    box.classList.toggle('is-err', res.valid !== true);\n    box.replaceChildren();\n    if (res.valid === true) {\n      box.append(\n        el('strong', '✓ C1 规则与公开视图校验通过'),\n        el('div', `拓扑顺序：${(res.plan || []).join(' → ')}`),\n        el('div', `卡带指纹：${(res.digest || '').slice(0, 29)}…`, 'mono-break')\n      );\n    } else {\n      box.append(\n        el('strong', `✗ 校验拦截（${res.error?.code || 'draft.invalid'}）`),\n        el('div', res.error?.message || '草稿未通过规则检查')\n      );\n    }\n  }\n\n  function renderExportResult(box, ok, dataOrErr) {\n    box.classList.remove('hidden', 'is-ok', 'is-err');\n    box.classList.add(ok ? 'is-ok' : 'is-err');\n    if (ok) {\n      box.replaceChildren(\n        el('strong', '✓ 已导出便携目录卡带包（C2a 整包复验通过）'),\n        el('div', `目录名：${dataOrErr.folder_name}`),\n        el('div', `整包摘要：${dataOrErr.package_digest}`, 'mono-break'),\n        el('div', `输出路径：${dataOrErr.export_dir}`, 'mono-break'),\n        el('div', `包含文件（${(dataOrErr.files || []).length} 个）：${(dataOrErr.files || []).join('、')}`)\n      );\n    } else {\n      box.replaceChildren(\n        el('strong', `✗ 导出失败（${dataOrErr?.code || 'input.invalid'}）`),\n        el('div', dataOrErr?.message || '请先修正草稿校验错误再导出。')\n      );\n    }\n  }\n\n  function renderAgentHub(container, status) {\n    container.replaceChildren();\n    const connected = Boolean(status?.connected);\n    const agent = status?.agent || {};\n\n    const banner = el('div', '', `agent-status-banner ${connected ? 'is-online' : 'is-idle'}`);\n    banner.append(\n      el('strong', connected ? `● 外部 Agent 已连接（${agent.client_name || 'MCP Agent'}）` : '○ 等待外部 AI Agent 通过 MCP 接入'),\n      el('div', connected\n        ? `最近调用：${agent.last_tool || '-'} · ${agent.last_summary || ''}`\n        : '设计台本身支持实时桥接：任意外部 Agent 接入下方 MCP 配置后，其新增模板、改边界与打包动作都会实时同步到当前画布。')\n    );\n    container.append(banner);\n\n    const mcpJson = JSON.stringify(status?.mcp_config || {}, null, 2);\n    const sec1 = el('div', '', 'detail-section');\n    sec1.append(\n      el('h3', '1. 一键接入 MCP 配置（粘贴到 Claude / Cursor / 任意 MCP 客户端）'),\n      el('pre', mcpJson, 'code-block')\n    );\n    const btnRow = el('div', '', 'agent-btn-row');\n    const copyCfgBtn = el('button', '复制 MCP 配置 JSON', 'button primary');\n    copyCfgBtn.type = 'button';\n    copyCfgBtn.addEventListener('click', () =\u003e copyText(mcpJson, copyCfgBtn));\n\n    const quickPrompt = '请先调用 cf_desk_overview 摸清当前 CartridgeFlow 设计台打开的卡带、三档自由度与插槽清单，再按我的需求通过 cf_slot_read / cf_slot_upsert / cf_draft_update / cf_validate_and_export 完成修改与打包。';\n    const copyPromptBtn = el('button', '复制空白 AI 极速上手口令', 'button');\n    copyPromptBtn.type = 'button';\n    copyPromptBtn.addEventListener('click', () =\u003e copyText(quickPrompt, copyPromptBtn));\n    btnRow.append(copyCfgBtn, copyPromptBtn);\n    sec1.append(btnRow);\n    container.append(sec1);\n\n    const sec2 = el('div', '', 'detail-section');\n    sec2.append(el('h3', '2. 最近外部 Agent 控制记录（实时联动）'));\n    const actions = Array.isArray(agent.recent_actions) ? agent.recent_actions : [];\n    if (!actions.length) {\n      sec2.append(el('p', '暂无调用记录。外部 Agent 连接并调用 cf_desk_overview 后，此处和画布将自动亮起。', 'muted'));\n    } else {\n      const list = el('ul', '', 'agent-log-list');\n      actions.slice(0, 8).forEach((act) =\u003e {\n        const li = el('li', '', act.ok ? 'is-ok' : 'is-err');\n        const t = act.epoch ? new Date(act.epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false }) : '';\n        li.append(\n          el('span', t, 'agent-log-time'),\n          el('code', act.tool, 'agent-log-tool'),\n          el('span', act.summary || '', 'agent-log-msg')\n        );\n        list.append(li);\n      });\n      sec2.append(list);\n    }\n    container.append(sec2);\n  }\n\n  const exportsObj = {\n    describeRef,\n    renderNodeInspect,\n    renderNodeDraftEditor,\n    renderDraftInputs,\n    renderDraftStepsList,\n    renderValidationResult,\n    renderExportResult,\n    renderAgentHub\n  };\n\n  if (typeof module !== 'undefined' \u0026\u0026 module.exports) module.exports = exportsObj;\n  global.CFAuthorInspectorImpl = exportsObj;\n})(typeof window !== 'undefined' ? window : globalThis);\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/author_desk/author_ui/inspector/docs/room.md",
            "text": "# 节点与边界检查器（C3b2）\n\n负责设计台右侧停靠检查器与 Agent 接入中心弹窗的全部表单、透视与结果展示，不直接触碰 Tauri IPC 或画布坐标状态：\n\n- **节点内部透视（Recipe X-Ray）**：展示三档自由度边界、关联有界插槽的真实样例 JSON 与 RGB 色板预览、底层 `server.py` 函数行号源码片段，以及一键复制「发给外部 AI 的微调指引」。\n- **公开边界与直编表单**：逐项控制哪些输入公开给运行台、哪些锁定为作者固定值，并实时回传变更。\n- **Agent 接入中心与校验反馈**：渲染外部 Agent 连接状态、一键复制 MCP 配置 JSON、实时操作日志以及 `C1 / C2a` 校验导出卡片。\n"
          }
        ]
      }
    },
    {
      "id": "C1",
      "name": "卡带规则校验",
      "status": "已填示例",
      "summary": "只读检查 relay.card/1 卡带的结构、引用、无环依赖与隐私红线，并排出唯一的拓扑执行顺序。",
      "inputs": [
        "卡带原始字节或卡带目录相对路径"
      ],
      "outputs": [
        "校验报告（valid、规范内容摘要 digest、确定执行顺序 plan）",
        "或带精确错误码与 JSON 路径的拒绝结果"
      ],
      "connections": [
        {
          "to": "B3",
          "kind": "data",
          "what": "按严格 JSON 规则解析字节并计算规范 SHA-256 摘要",
          "when": "拿到卡带字节后"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "核验标识符和卡带目录内相对路径是否安全",
          "when": "检查字段名与目录读取前"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录验卡通过或被拦下的根因事件",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "单卡带契约规则既会被命令行直接调用，也会被目录包检查和运行台准入反复复用，拆成独立房间才能保证全系统只有一套裁决标准。",
        "这间房负责什么": "严格核验 7 个顶层字段、步骤引用、最早就绪拓扑排序、隐私线索扫描，以及只读 CardStore 目录访问。",
        "相邻房间负责什么": "B3 负责 JSON 语法与摘要，C2a 负责目录里其他配套文件，R2a 负责运行时的实际输入值检查。"
      },
      "path": "studio/card_rules",
      "metadata_path": "studio/card_rules/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/card_rules/ports/entry.rs",
            "text": "//! C1 卡带规则校验 · 连接入口：汇总严格 JSON 解析、安全路径校验与轨迹记录。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    safe_fs,\n    strict_json::{self, MAX_CARD_BYTES},\n    telemetry::TraceCollector,\n};\nuse cap_std::{ambient_authority, fs::Dir};\nuse serde_json::{Value, json};\nuse std::{fs::File, io::{self, Read}, path::Path};\n\npub use actual::{CardError, Reference, ValidatedCard, ValueType, decode_reference, value_matches};\n\nconst CODE_PATH: \u0026str = \"studio/card_rules/code/impl.rs\";\n\npub fn validate_card_bytes(raw: \u0026[u8], trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Result\u003cValidatedCard, CardError\u003e {\n    if let Some(t) = trace {\n        t.enter(\"C1\", CODE_PATH, json!({\"bytes\": raw.len()}));\n    }\n    let outcome = (|| {\n        let root = strict_json::parse_card_json(raw).map_err(|e| {\n            let code = if e.is_limit() { \"card.limit\" } else { \"card.json\" };\n            CardError::new(code, \"$\", e.detail)\n        })?;\n        let digest = strict_json::canonical_digest(\u0026root)\n            .map_err(|e| CardError::new(\"card.json\", \"$\", e.detail))?;\n        actual::validate_card_value(root, digest, \u0026safe_fs::is_valid_identifier)\n    })();\n    if let Some(t) = trace {\n        match \u0026outcome {\n            Ok(v) =\u003e t.exit(\"C1\", CODE_PATH, json!({\"digest\": v.digest, \"plan\": v.plan})),\n            Err(e) =\u003e t.fail(\"C1\", CODE_PATH, \"C1\", e.code, \u0026e.internal_reason),\n        }\n    }\n    outcome\n}\n\npub fn validate_bytes(raw: \u0026[u8]) -\u003e Value {\n    match validate_card_bytes(raw, None) {\n        Ok(card) =\u003e card.validation_json(),\n        Err(err) =\u003e err.public_response(),\n    }\n}\n\npub fn validate_file(path: \u0026Path) -\u003e Value {\n    validate_file_traced(path, None)\n}\n\npub fn validate_file_traced(path: \u0026Path, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Value {\n    let read_res: Result\u003cVec\u003cu8\u003e, CardError\u003e = (|| {\n        let file = File::open(path).map_err(|e| CardError::new(\"card.io\", \"$\", format!(\"打开卡带失败：{e}\")))?;\n        let mut raw = Vec::new();\n        file.take((MAX_CARD_BYTES + 1) as u64)\n            .read_to_end(\u0026mut raw)\n            .map_err(|e| CardError::new(\"card.io\", \"$\", format!(\"读取卡带失败：{e}\")))?;\n        Ok(raw)\n    })();\n    match read_res {\n        Ok(raw) =\u003e match validate_card_bytes(\u0026raw, trace) {\n            Ok(card) =\u003e card.validation_json(),\n            Err(err) =\u003e err.public_response(),\n        },\n        Err(err) =\u003e {\n            if let Some(t) = trace {\n                t.enter(\"C1\", CODE_PATH, json!({\"action\": \"validate_file\"}));\n                t.fail(\"C1\", CODE_PATH, \"C1\", err.code, \u0026err.internal_reason);\n            }\n            err.public_response()\n        }\n    }\n}\n\n/// 只读卡带目录能力（生命周期内仅通过 cap-std Dir 句柄访问）。\npub struct CardStore {\n    root: Dir,\n}\n\nimpl CardStore {\n    pub fn open(root: \u0026Path) -\u003e io::Result\u003cSelf\u003e {\n        Dir::open_ambient_dir(root, ambient_authority()).map(|root| Self { root })\n    }\n\n    pub fn inspect(\u0026self, path: \u0026str, include_card: bool) -\u003e Value {\n        self.inspect_traced(path, include_card, None)\n    }\n\n    pub fn inspect_traced(\u0026self, path: \u0026str, include_card: bool, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Value {\n        if !safe_fs::is_safe_relative_path(path, true, false, None) {\n            let err = CardError::new(\"card.io\", \"$\", format!(\"卡带相对路径 `{path}` 不合法\"));\n            if let Some(t) = trace {\n                t.enter(\"C1\", CODE_PATH, json!({\"path\": path}));\n                t.fail(\"C1\", CODE_PATH, \"C1\", err.code, \u0026err.internal_reason);\n            }\n            return err.public_response();\n        }\n        let raw = match actual::read_card_bytes_in_dir(\u0026self.root, path, MAX_CARD_BYTES) {\n            Ok(raw) =\u003e raw,\n            Err(e) =\u003e {\n                let err = CardError::new(\"card.io\", \"$\", format!(\"读取目录内卡带失败：{e}\"));\n                if let Some(t) = trace {\n                    t.enter(\"C1\", CODE_PATH, json!({\"path\": path}));\n                    t.fail(\"C1\", CODE_PATH, \"C1\", err.code, \u0026err.internal_reason);\n                }\n                return err.public_response();\n            }\n        };\n        match validate_card_bytes(\u0026raw, trace) {\n            Ok(validated) =\u003e {\n                let validation = validated.validation_json();\n                if include_card {\n                    json!({\"card\": validated.raw_value, \"validation\": validation})\n                } else {\n                    validation\n                }\n            }\n            Err(err) =\u003e err.public_response(),\n        }\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/card_rules/ports/room.json",
            "text": "{\n  \"id\": \"C1\",\n  \"name\": \"卡带规则校验\",\n  \"status\": \"已填示例\",\n  \"summary\": \"只读检查 relay.card/1 卡带的结构、引用、无环依赖与隐私红线，并排出唯一的拓扑执行顺序。\",\n  \"inputs\": [\n    \"卡带原始字节或卡带目录相对路径\"\n  ],\n  \"outputs\": [\n    \"校验报告（valid、规范内容摘要 digest、确定执行顺序 plan）\",\n    \"或带精确错误码与 JSON 路径的拒绝结果\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"按严格 JSON 规则解析字节并计算规范 SHA-256 摘要\",\n      \"when\": \"拿到卡带字节后\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"核验标识符和卡带目录内相对路径是否安全\",\n      \"when\": \"检查字段名与目录读取前\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录验卡通过或被拦下的根因事件\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"单卡带契约规则既会被命令行直接调用，也会被目录包检查和运行台准入反复复用，拆成独立房间才能保证全系统只有一套裁决标准。\",\n    \"这间房负责什么\": \"严格核验 7 个顶层字段、步骤引用、最早就绪拓扑排序、隐私线索扫描，以及只读 CardStore 目录访问。\",\n    \"相邻房间负责什么\": \"B3 负责 JSON 语法与摘要，C2a 负责目录里其他配套文件，R2a 负责运行时的实际输入值检查。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/card_rules/code/impl.rs",
            "text": "//! C1 卡带规则校验：强类型解析 relay.card/1、隐私扫描、引用与无环拓扑排程，以及只读卡带目录能力。\n\nuse cap_std::fs::Dir;\nuse serde_json::{Map, Value, json};\nuse std::{\n    collections::{BTreeMap, BTreeSet},\n    io::{self, Read},\n};\n\n#[derive(Debug, Clone)]\npub struct CardError {\n    pub code: \u0026'static str,\n    pub path: String,\n    pub internal_reason: String,\n}\n\nimpl CardError {\n    pub fn new(code: \u0026'static str, path: impl Into\u003cString\u003e, reason: impl Into\u003cString\u003e) -\u003e Self {\n        Self { code, path: path.into(), internal_reason: reason.into() }\n    }\n\n    pub fn public_response(\u0026self) -\u003e Value {\n        let message = match self.code {\n            \"card.json\" =\u003e \"Invalid JSON document.\",\n            \"card.shape\" =\u003e \"Invalid card structure.\",\n            \"card.limit\" =\u003e \"Card limit exceeded.\",\n            \"card.reference\" =\u003e \"Unknown or invalid reference.\",\n            \"card.cycle\" =\u003e \"Cyclic step dependencies.\",\n            \"card.private\" =\u003e \"Private content is not allowed.\",\n            _ =\u003e \"Unable to read card file.\",\n        };\n        json!({\n            \"valid\": false,\n            \"error\": { \"code\": self.code, \"path\": self.path, \"message\": message }\n        })\n    }\n}\n\n#[derive(Debug, Clone)]\npub struct ValidatedCard {\n    pub raw_value: Value,\n    pub digest: String,\n    pub plan: Vec\u003cString\u003e,\n}\n\nimpl ValidatedCard {\n    pub fn validation_json(\u0026self) -\u003e Value {\n        json!({\n            \"valid\": true,\n            \"schema\": \"relay.card/1\",\n            \"digest\": self.digest,\n            \"plan\": self.plan,\n            \"execution_checked\": false\n        })\n    }\n}\n\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum ValueType {\n    String,\n    Number,\n    Integer,\n    Boolean,\n    Object,\n    Array,\n    Any,\n}\n\nimpl ValueType {\n    pub fn from_value(value: \u0026Value) -\u003e Option\u003cSelf\u003e {\n        Some(match value.as_str()? {\n            \"string\" =\u003e Self::String,\n            \"number\" =\u003e Self::Number,\n            \"integer\" =\u003e Self::Integer,\n            \"boolean\" =\u003e Self::Boolean,\n            \"object\" =\u003e Self::Object,\n            \"array\" =\u003e Self::Array,\n            \"any\" =\u003e Self::Any,\n            _ =\u003e return None,\n        })\n    }\n}\n\npub fn value_matches(value: \u0026Value, declaration: \u0026Value) -\u003e bool {\n    match ValueType::from_value(declaration) {\n        Some(ValueType::String) =\u003e value.is_string(),\n        Some(ValueType::Number) =\u003e value.is_number(),\n        Some(ValueType::Integer) =\u003e value.as_f64().is_some_and(|n| n.is_finite() \u0026\u0026 n.fract() == 0.0),\n        Some(ValueType::Boolean) =\u003e value.is_boolean(),\n        Some(ValueType::Object) =\u003e value.is_object(),\n        Some(ValueType::Array) =\u003e value.is_array(),\n        Some(ValueType::Any) =\u003e true,\n        None =\u003e false,\n    }\n}\n\npub enum Reference\u003c'a\u003e {\n    Input(\u0026'a str),\n    Step(\u0026'a str),\n    Literal(\u0026'a Value),\n}\n\npub fn decode_reference\u003c'a\u003e(value: \u0026'a Value, path: \u0026str) -\u003e Result\u003cReference\u003c'a\u003e, CardError\u003e {\n    let Some(map) = value.as_object() else {\n        return Err(CardError::new(\"card.shape\", path, \"引用必须是单键 JSON 对象\"));\n    };\n    if map.len() != 1 {\n        return Err(CardError::new(\"card.shape\", path, \"引用对象必须恰好只含一个键（input / step / literal）\"));\n    }\n    if let Some(v) = map.get(\"literal\") {\n        return Ok(Reference::Literal(v));\n    }\n    if let Some(v) = map.get(\"input\") {\n        return v\n            .as_str()\n            .map(Reference::Input)\n            .ok_or_else(|| CardError::new(\"card.shape\", path, \"input 引用名必须是字符串\"));\n    }\n    if let Some(v) = map.get(\"step\") {\n        return v\n            .as_str()\n            .map(Reference::Step)\n            .ok_or_else(|| CardError::new(\"card.shape\", path, \"step 引用名必须是字符串\"));\n    }\n    Err(CardError::new(\"card.shape\", path, \"未知的引用键名\"))\n}\n\nfn check_exact\u003c'a\u003e(value: \u0026'a Value, path: \u0026str, names: \u0026[\u0026str]) -\u003e Result\u003c\u0026'a Map\u003cString, Value\u003e, CardError\u003e {\n    let Some(map) = value.as_object() else {\n        return Err(CardError::new(\"card.shape\", path, \"期望是 JSON 对象\"));\n    };\n    if map.len() != names.len() || names.iter().any(|k| !map.contains_key(*k)) {\n        return Err(CardError::new(\"card.shape\", path, format!(\"字段集合必须精确匹配 {names:?}\")));\n    }\n    Ok(map)\n}\n\nfn contains_private_text(text: \u0026str) -\u003e bool {\n    let bytes = text.as_bytes();\n    let lower = text.to_ascii_lowercase();\n    let unc = text.match_indices(\"\\\\\\\\\").any(|(i, _)| {\n        text[i + 2..].split_once('\\\\').is_some_and(|(host, share)| {\n            !host.is_empty()\n                \u0026\u0026 !host.chars().any(char::is_whitespace)\n                \u0026\u0026 !share.is_empty()\n                \u0026\u0026 !share.starts_with(char::is_whitespace)\n        })\n    });\n    if text.starts_with('/')\n        || unc\n        || bytes.windows(3).enumerate().any(|(i, s)| {\n            s[0].is_ascii_alphabetic()\n                \u0026\u0026 s[1] == b':'\n                \u0026\u0026 matches!(s[2], b'/' | b'\\\\')\n                \u0026\u0026 (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || b\"+.-\".contains(\u0026bytes[i - 1])))\n        })\n    {\n        return true;\n    }\n    if lower.match_indices(\"sk-\").any(|(i, _)| {\n        bytes[i + 3..]\n            .iter()\n            .take(12)\n            .filter(|b| b.is_ascii_alphanumeric() || b\"_-\".contains(b))\n            .count()\n            == 12\n    }) {\n        return true;\n    }\n    if lower.match_indices(\"bearer\").any(|(i, _)| {\n        let rest = \u0026text[i + 6..];\n        rest.starts_with(char::is_whitespace) \u0026\u0026 !rest.trim_start().is_empty()\n    }) {\n        return true;\n    }\n    lower.match_indices(\"-----begin \").any(|(i, _)| {\n        lower[i + 11..].split_once(\"-----\").is_some_and(|(label, _)| {\n            label.ends_with(\"private key\") \u0026\u0026 !label.contains(['\\r', '\\n'])\n        })\n    })\n}\n\nfn check_privacy(value: \u0026Value) -\u003e Result\u003c(), CardError\u003e {\n    match value {\n        Value::String(text) if contains_private_text(text) =\u003e {\n            Err(CardError::new(\"card.private\", \"$\", \"卡带内检测到疑似绝对路径、密钥或 Bearer 凭据\"))\n        }\n        Value::Array(items) =\u003e {\n            for item in items {\n                check_privacy(item)?;\n            }\n            Ok(())\n        }\n        Value::Object(map) =\u003e {\n            for (k, v) in map {\n                let norm: String = k\n                    .chars()\n                    .filter(|c| !matches!(c, '_' | '-'))\n                    .map(|c| c.to_ascii_lowercase())\n                    .collect();\n                if matches!(\n                    norm.as_str(),\n                    \"apikey\" | \"accesstoken\" | \"token\" | \"password\" | \"secret\" | \"authorization\" | \"privatekey\"\n                ) || contains_private_text(k)\n                {\n                    return Err(CardError::new(\"card.private\", \"$\", \"卡带包含疑似敏感凭据键名\"));\n                }\n                check_privacy(v)?;\n            }\n            Ok(())\n        }\n        _ =\u003e Ok(()),\n    }\n}\n\nfn check_group\u003c'a\u003e(\n    root: \u0026'a Value,\n    key: \u0026str,\n    minimum: usize,\n    is_ident: \u0026dyn Fn(\u0026str, bool) -\u003e bool,\n) -\u003e Result\u003c\u0026'a Map\u003cString, Value\u003e, CardError\u003e {\n    let path = format!(\"$.{key}\");\n    let Some(map) = root[key].as_object() else {\n        return Err(CardError::new(\"card.shape\", \u0026path, \"必须是对象映射\"));\n    };\n    if map.len() \u003c minimum {\n        return Err(CardError::new(\"card.shape\", \u0026path, format!(\"至少需要 {minimum} 项\")));\n    }\n    if map.len() \u003e 64 {\n        return Err(CardError::new(\"card.limit\", \u0026path, \"数量超过上限 64\"));\n    }\n    if map.keys().any(|k| !is_ident(k, false)) {\n        return Err(CardError::new(\"card.shape\", \u0026path, \"包含不合法的标识符键名\"));\n    }\n    Ok(map)\n}\n\nfn check_ref(\n    value: \u0026Value,\n    path: \u0026str,\n    inputs: \u0026Map\u003cString, Value\u003e,\n    step_ids: \u0026BTreeMap\u003c\u0026str, usize\u003e,\n) -\u003e Result\u003cOption\u003cusize\u003e, CardError\u003e {\n    match decode_reference(value, path)? {\n        Reference::Literal(_) =\u003e Ok(None),\n        Reference::Input(name) if inputs.contains_key(name) =\u003e Ok(None),\n        Reference::Step(step) if step_ids.contains_key(step) =\u003e Ok(Some(step_ids[step])),\n        Reference::Input(name) =\u003e Err(CardError::new(\"card.reference\", path, format!(\"引用了未声明的输入 `{name}`\"))),\n        Reference::Step(step) =\u003e Err(CardError::new(\"card.reference\", path, format!(\"引用了不存在的步骤 `{step}`\"))),\n    }\n}\n\n/// 核心纯校验逻辑：输入已严格解析的 JSON 与规范摘要，产出强类型 ValidatedCard（含确定性拓扑计划）。\npub fn validate_card_value(\n    root: Value,\n    digest: String,\n    is_ident: \u0026dyn Fn(\u0026str, bool) -\u003e bool,\n) -\u003e Result\u003cValidatedCard, CardError\u003e {\n    check_privacy(\u0026root)?;\n    check_exact(\u0026root, \"$\", \u0026[\"schema\", \"id\", \"title\", \"inputs\", \"tools\", \"steps\", \"outputs\"])?;\n    if root[\"schema\"] != \"relay.card/1\" {\n        return Err(CardError::new(\"card.shape\", \"$.schema\", \"schema 必须为 relay.card/1\"));\n    }\n    let id_ok = root[\"id\"].as_str().is_some_and(|s| is_ident(s, false));\n    if !id_ok {\n        return Err(CardError::new(\"card.shape\", \"$.id\", \"卡带 id 不符合标识符规范\"));\n    }\n    let Some(title) = root[\"title\"].as_str() else {\n        return Err(CardError::new(\"card.shape\", \"$.title\", \"标题必须是字符串\"));\n    };\n    if !(1..=256).contains(\u0026title.chars().count()) {\n        return Err(CardError::new(\"card.limit\", \"$.title\", \"标题长度必须在 1..=256 字符之间\"));\n    }\n\n    let inputs = check_group(\u0026root, \"inputs\", 0, is_ident)?;\n    let tools = check_group(\u0026root, \"tools\", 1, is_ident)?;\n    let outputs = check_group(\u0026root, \"outputs\", 1, is_ident)?;\n\n    for input in inputs.values() {\n        check_exact(input, \"$.inputs.*\", \u0026[\"type\", \"required\"])?;\n        if ValueType::from_value(\u0026input[\"type\"]).is_none() {\n            return Err(CardError::new(\"card.shape\", \"$.inputs.*.type\", \"不支持的输入类型声明\"));\n        }\n        if !input[\"required\"].is_boolean() {\n            return Err(CardError::new(\"card.shape\", \"$.inputs.*.required\", \"required 必须是布尔值\"));\n        }\n    }\n\n    for tool in tools.values() {\n        check_exact(tool, \"$.tools.*\", \u0026[\"role\", \"name\"])?;\n        if !tool[\"role\"].as_str().is_some_and(|s| is_ident(s, false)) {\n            return Err(CardError::new(\"card.shape\", \"$.tools.*.role\", \"工具角色名不合法\"));\n        }\n        if !tool[\"name\"].as_str().is_some_and(|s| is_ident(s, true)) {\n            return Err(CardError::new(\"card.shape\", \"$.tools.*.name\", \"工具名不合法\"));\n        }\n    }\n\n    let Some(steps) = root[\"steps\"].as_array() else {\n        return Err(CardError::new(\"card.shape\", \"$.steps\", \"steps 必须是数组\"));\n    };\n    if steps.is_empty() {\n        return Err(CardError::new(\"card.shape\", \"$.steps\", \"steps 不能为空\"));\n    }\n    if steps.len() \u003e 128 {\n        return Err(CardError::new(\"card.limit\", \"$.steps\", \"步骤数量超过上限 128\"));\n    }\n\n    let mut ids = BTreeMap::new();\n    for (index, step) in steps.iter().enumerate() {\n        let path = format!(\"$.steps[{index}]\");\n        check_exact(step, \u0026path, \u0026[\"id\", \"tool\", \"args\"])?;\n        let Some(id) = step[\"id\"].as_str().filter(|s| is_ident(s, false)) else {\n            return Err(CardError::new(\"card.shape\", format!(\"{path}.id\"), \"步骤 id 不合法\"));\n        };\n        if ids.insert(id, index).is_some() {\n            return Err(CardError::new(\"card.reference\", format!(\"{path}.id\"), format!(\"步骤 id `{id}` 重复\")));\n        }\n    }\n\n    let mut deps = Vec::with_capacity(steps.len());\n    for (index, step) in steps.iter().enumerate() {\n        let path = format!(\"$.steps[{index}]\");\n        let Some(tool) = step[\"tool\"].as_str().filter(|s| is_ident(s, false)) else {\n            return Err(CardError::new(\"card.shape\", format!(\"{path}.tool\"), \"步骤 tool 引用格式不合法\"));\n        };\n        if !tools.contains_key(tool) {\n            return Err(CardError::new(\"card.reference\", format!(\"{path}.tool\"), format!(\"步骤引用了未声明的工具 `{tool}`\")));\n        }\n        let Some(args) = step[\"args\"].as_object() else {\n            return Err(CardError::new(\"card.shape\", format!(\"{path}.args\"), \"步骤 args 必须是对象\"));\n        };\n        if args.len() \u003e 64 {\n            return Err(CardError::new(\"card.limit\", format!(\"{path}.args\"), \"步骤参数超过上限 64\"));\n        }\n        let mut needed = BTreeSet::new();\n        for arg in args.values() {\n            if let Some(dep_idx) = check_ref(arg, \u0026format!(\"{path}.args.*\"), inputs, \u0026ids)? {\n                needed.insert(dep_idx);\n            }\n        }\n        deps.push(needed);\n    }\n\n    for output in outputs.values() {\n        check_exact(output, \"$.outputs.*\", \u0026[\"type\", \"from\"])?;\n        if ValueType::from_value(\u0026output[\"type\"]).is_none() {\n            return Err(CardError::new(\"card.shape\", \"$.outputs.*.type\", \"不支持的输出类型声明\"));\n        }\n        check_ref(\u0026output[\"from\"], \"$.outputs.*.from\", inputs, \u0026ids)?;\n    }\n\n    // 确定性拓扑排序：每轮挑选原数组下标最早且依赖全部满足的步骤。\n    let mut done = vec![false; steps.len()];\n    let mut plan = Vec::with_capacity(steps.len());\n    while plan.len() \u003c steps.len() {\n        let Some(next) = (0..steps.len()).find(|\u0026i| !done[i] \u0026\u0026 deps[i].iter().all(|\u0026j| done[j])) else {\n            return Err(CardError::new(\"card.cycle\", \"$.steps\", \"步骤之间存在循环依赖，无法排出执行顺序\"));\n        };\n        done[next] = true;\n        plan.push(steps[next][\"id\"].as_str().unwrap().to_owned());\n    }\n\n    Ok(ValidatedCard { raw_value: root, digest, plan })\n}\n\npub fn read_card_bytes_in_dir(dir: \u0026Dir, path: \u0026str, max_bytes: usize) -\u003e io::Result\u003cVec\u003cu8\u003e\u003e {\n    let file = dir.open(path)?;\n    if !file.metadata()?.is_file() {\n        return Err(io::Error::from(io::ErrorKind::InvalidInput));\n    }\n    let mut raw = Vec::new();\n    file.take((max_bytes + 1) as u64).read_to_end(\u0026mut raw)?;\n    Ok(raw)\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/card_rules/docs/room.md",
            "text": "# 卡带规则校验（C1）\n\n这间房专门给单张卡带做全面体检：格式对不对、步骤有没有互相死锁、有没有不小心写进本机密码或绝对路径，然后排出一份确定不变的执行顺序表。\n\n```\n卡带字节 ─▶ 严格JSON(B3) ─▶ 查字段/引用/隐私 ─▶ 排拓扑顺序 ─▶ 输出摘要与计划\n```\n\n举个例子：步骤 A 要等步骤 B 的结果，步骤 B 又反过来等步骤 A，就会在这里被当场拦下，报 `card.cycle`。\n\n只要这里没亮绿灯，后续的打包和运行都不会开始；它只读文件，从不启动任何外部工具。\n"
          }
        ]
      }
    },
    {
      "id": "C2",
      "name": "目录卡带管理",
      "status": "组合",
      "summary": "把“只读整包体检（C2a）”和“按本机授权落地（C2b）”拆成前后两步，管住便携目录卡带的完整生命周期。",
      "inputs": [
        "便携目录路径（整包检查）",
        "便携目录 + 预期整包摘要 + 本机授权文件 + 新输出目录（本机准备）"
      ],
      "outputs": [
        "整包体检报告与 package_digest",
        "包含 cards/、bindings.json、runs/ 的可运行目录"
      ],
      "connections": [
        {
          "to": "C2a",
          "kind": "call",
          "what": "只读扫描目录包并计算整包指纹",
          "when": "执行 package inspect 时"
        },
        {
          "to": "C2b",
          "kind": "call",
          "what": "核对摘要与本机授权后原子写出可运行目录",
          "when": "执行 package prepare 时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录目录卡带管理的调度轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "检查一个陌生文件夹必须是纯只读的，而落盘生成本机运行目录则涉及授权确认与写盘；先在这里分成两间子房，边界一眼看清。",
        "这间房负责什么": "对外提供统一的 package inspect / package prepare 入口，把具体工作交给 C2a 与 C2b。",
        "相邻房间负责什么": "C2a 只做内存快照和只读体检，C2b 负责比对指纹、审批本机授权与原子发布目录。"
      },
      "path": "studio/package_hub",
      "metadata_path": "studio/package_hub/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/package_hub/ports/entry.rs",
            "text": "//! C2 目录卡带管理 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{pkg_inspect, pkg_prepare, telemetry::TraceCollector};\nuse serde_json::{Value, json};\nuse std::path::Path;\n\nconst CODE_PATH: \u0026str = \"studio/package_hub/code/impl.rs\";\n\npub fn package_inspect(root: \u0026Path) -\u003e Value {\n    package_inspect_traced(root, None)\n}\n\npub fn package_inspect_traced(root: \u0026Path, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Value {\n    if let Some(t) = trace {\n        t.enter(\"C2\", CODE_PATH, json!({\"action\": \"inspect\"}));\n    }\n    let res = actual::dispatch_inspect(root, |p| pkg_inspect::package_inspect_traced(p, trace));\n    if let Some(t) = trace {\n        if res[\"ok\"] == true {\n            t.exit(\"C2\", CODE_PATH, json!({\"ok\": true, \"digest\": res[\"digest\"]}));\n        } else {\n            let code = res[\"error\"][\"code\"].as_str().unwrap_or(\"package.io\");\n            t.fail(\"C2\", CODE_PATH, \"C2a\", code, res[\"error\"][\"message\"].as_str().unwrap_or(\"\"));\n        }\n    }\n    res\n}\n\npub fn package_prepare(source: \u0026Path, digest: \u0026str, local: \u0026Path, out: \u0026Path) -\u003e Value {\n    package_prepare_traced(source, digest, local, out, None)\n}\n\npub fn package_prepare_traced(\n    source: \u0026Path,\n    digest: \u0026str,\n    local: \u0026Path,\n    out: \u0026Path,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Value {\n    if let Some(t) = trace {\n        t.enter(\"C2\", CODE_PATH, json!({\"action\": \"prepare\"}));\n    }\n    let res = actual::dispatch_prepare(source, digest, local, out, |s, d, l, o| {\n        pkg_prepare::package_prepare_traced(s, d, l, o, trace)\n    });\n    if let Some(t) = trace {\n        if res[\"ok\"] == true {\n            t.exit(\"C2\", CODE_PATH, json!({\"ok\": true, \"digest\": res[\"digest\"]}));\n        } else {\n            let code = res[\"error\"][\"code\"].as_str().unwrap_or(\"package.io\");\n            t.fail(\"C2\", CODE_PATH, \"C2b\", code, res[\"error\"][\"message\"].as_str().unwrap_or(\"\"));\n        }\n    }\n    res\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/package_hub/ports/room.json",
            "text": "{\n  \"id\": \"C2\",\n  \"name\": \"目录卡带管理\",\n  \"status\": \"组合\",\n  \"summary\": \"把“只读整包体检（C2a）”和“按本机授权落地（C2b）”拆成前后两步，管住便携目录卡带的完整生命周期。\",\n  \"inputs\": [\n    \"便携目录路径（整包检查）\",\n    \"便携目录 + 预期整包摘要 + 本机授权文件 + 新输出目录（本机准备）\"\n  ],\n  \"outputs\": [\n    \"整包体检报告与 package_digest\",\n    \"包含 cards/、bindings.json、runs/ 的可运行目录\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C2a\",\n      \"kind\": \"call\",\n      \"what\": \"只读扫描目录包并计算整包指纹\",\n      \"when\": \"执行 package inspect 时\"\n    },\n    {\n      \"to\": \"C2b\",\n      \"kind\": \"call\",\n      \"what\": \"核对摘要与本机授权后原子写出可运行目录\",\n      \"when\": \"执行 package prepare 时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录目录卡带管理的调度轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"检查一个陌生文件夹必须是纯只读的，而落盘生成本机运行目录则涉及授权确认与写盘；先在这里分成两间子房，边界一眼看清。\",\n    \"这间房负责什么\": \"对外提供统一的 package inspect / package prepare 入口，把具体工作交给 C2a 与 C2b。\",\n    \"相邻房间负责什么\": \"C2a 只做内存快照和只读体检，C2b 负责比对指纹、审批本机授权与原子发布目录。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/package_hub/code/impl.rs",
            "text": "//! C2 目录卡带管理：统筹整包检查（inspect）与显式本机准备（prepare）。\n\nuse serde_json::Value;\nuse std::path::Path;\n\npub fn dispatch_inspect(root: \u0026Path, run: impl FnOnce(\u0026Path) -\u003e Value) -\u003e Value {\n    run(root)\n}\n\npub fn dispatch_prepare(\n    source: \u0026Path,\n    digest: \u0026str,\n    local: \u0026Path,\n    out: \u0026Path,\n    run: impl FnOnce(\u0026Path, \u0026str, \u0026Path, \u0026Path) -\u003e Value,\n) -\u003e Value {\n    run(source, digest, local, out)\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/package_hub/docs/room.md",
            "text": "# 目录卡带管理（C2）\n\n一个卡带发给别人用时，通常是一个包含说明、卡带、界面表单甚至附带脚本的文件夹。这间房把“先验货”和“再安装”分成两间子房来管。\n\n```\n便携目录 ─▶ C2a 整包检查（只读验货，算出整包指纹）\n              │\n              ▼ 确认指纹 + 填好本机授权\n           C2b 本机准备（原子生成 cards / bindings / runs）\n```\n\n比如拿到印刷报价包，先跑 inspect 看它要哪些角色和工具；心里有数后再填上本机授权清单跑 prepare。\n\n整包里只要有一个文件被篡改，或者本机授权没批准对应角色，对应子房就会直接停住，不会留下半拉子目录。\n"
          }
        ]
      }
    },
    {
      "id": "C2a",
      "name": "整包检查",
      "status": "已填示例",
      "summary": "把便携目录一次性读入内存有界快照，拒绝软链接、重名冲突与越界文件，校验清单/卡带/桌面表单并算出整包 SHA-256 指纹。",
      "inputs": [
        "便携目录路径"
      ],
      "outputs": [
        "内存文件快照",
        "含 package_digest、角色需求、桌面视图校验结果的体检报告"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "校验包内 card.json 并拿到卡带摘要和步骤计划",
          "when": "读入包内主卡带后"
        },
        {
          "to": "B3",
          "kind": "data",
          "what": "严格解析 package.json 与桌面表单 JSON，计算整包 SHA-256",
          "when": "解析包内配置和汇总文件哈希时"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "拒绝符号链接、重解析点、Windows 设备名及大小写路径冲突",
          "when": "扫描目录文件列表时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录整包扫描结果与拦截原因",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "只读扫描陌生目录需要严格的 16MiB/64MiB 内存上限与路径防逃逸逻辑，单独成房后可以确保 inspect 绝无写盘副作用，且能被 C2b 直接复用同一份内存快照防止 TOCTOU 篡改。",
        "这间房负责什么": "遍历并读入有界内存快照、核验 package.json、调用 C1 验卡、核验 desktop/1 表单视图、算出确定不变的 package_digest。",
        "相邻房间负责什么": "C1 管 card.json 本身的业务规则，C2b 拿这份内存快照继续核对本机授权并落盘。"
      },
      "path": "studio/package_hub/pkg_inspect",
      "metadata_path": "studio/package_hub/pkg_inspect/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C2",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/package_hub/pkg_inspect/ports/entry.rs",
            "text": "//! C2a 整包检查 · 连接入口：组合严格 JSON、安全路径、卡带规则与轨迹记录。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{card_rules, safe_fs, strict_json, telemetry::TraceCollector};\nuse cap_std::{ambient_authority, fs::Dir};\nuse serde_json::{Value, json};\nuse std::{fs::File, io::Read, path::Path};\n\npub use actual::{\n    PackageError, PackageSnapshot, check_exact, parse_string_list, validate_desktop_view,\n};\n\nconst CODE_PATH: \u0026str = \"studio/package_hub/pkg_inspect/code/impl.rs\";\n\npub fn read_bounded_json(path: \u0026Path) -\u003e Result\u003cValue, PackageError\u003e {\n    let file = File::open(path).map_err(|e| PackageError::new(\"package.io\", format!(\"打开文件失败：{e}\")))?;\n    if !file.metadata().map_err(|e| PackageError::new(\"package.io\", e.to_string()))?.is_file() {\n        return Err(PackageError::new(\"package.io\", \"目标不是普通文件\"));\n    }\n    let mut raw = Vec::new();\n    file.take((strict_json::MAX_CARD_BYTES + 1) as u64)\n        .read_to_end(\u0026mut raw)\n        .map_err(|e| PackageError::new(\"package.io\", format!(\"读取文件失败：{e}\")))?;\n    if raw.len() \u003e strict_json::MAX_CARD_BYTES {\n        return Err(PackageError::new(\"package.limit\", \"配置文件超过 256 KiB 上限\"));\n    }\n    strict_json::parse_card_json(\u0026raw).map_err(|e| PackageError::new(\"package.json\", e.detail))\n}\n\npub fn load_snapshot(root: \u0026Path, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Result\u003cPackageSnapshot, PackageError\u003e {\n    if let Some(t) = trace {\n        t.enter(\"C2a\", CODE_PATH, json!({\"action\": \"load_snapshot\"}));\n    }\n    let outcome = (|| {\n        let canonical = root\n            .canonicalize()\n            .map_err(|e| PackageError::new(\"package.io\", format!(\"目录包路径无法解析：{e}\")))?;\n        let dir = Dir::open_ambient_dir(\u0026canonical, ambient_authority())\n            .map_err(|e| PackageError::new(\"package.io\", format!(\"无法打开目录包：{e}\")))?;\n        let parse_json = |raw: \u0026[u8]| strict_json::parse_card_json(raw).map_err(|e| e.detail);\n        let canonical_digest = |v: \u0026Value| strict_json::canonical_digest(v).map_err(|e| e.detail);\n        let validate_card = |raw: \u0026[u8]| {\n            card_rules::validate_card_bytes(raw, trace)\n                .map(|c| (c.raw_value, c.digest))\n                .map_err(|e| e.internal_reason)\n        };\n        let is_safe_member = |p: \u0026str| safe_fs::is_safe_relative_path(p, false, true, Some(240));\n        let deps = actual::InspectDeps {\n            parse_json: \u0026parse_json,\n            canonical_digest: \u0026canonical_digest,\n            bytes_digest: \u0026strict_json::bytes_digest,\n            validate_card: \u0026validate_card,\n            is_safe_member_path: \u0026is_safe_member,\n            is_symlink: \u0026safe_fs::is_symlink_or_reparse,\n            is_ident: \u0026safe_fs::is_valid_identifier,\n        };\n        actual::load_snapshot_core(canonical, dir, strict_json::MAX_CARD_BYTES, \u0026deps)\n    })();\n    if let Some(t) = trace {\n        match \u0026outcome {\n            Ok(snap) =\u003e t.exit(\"C2a\", CODE_PATH, json!({\"digest\": snap.digest, \"files\": snap.files.len()})),\n            Err(e) =\u003e t.fail(\"C2a\", CODE_PATH, \"C2a\", e.code, \u0026e.internal_reason),\n        }\n    }\n    outcome\n}\n\npub fn package_inspect(root: \u0026Path) -\u003e Value {\n    package_inspect_traced(root, None)\n}\n\npub fn package_inspect_traced(root: \u0026Path, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Value {\n    match load_snapshot(root, trace) {\n        Ok(pkg) =\u003e actual::build_inspect_response(\u0026pkg, \u0026strict_json::bytes_digest),\n        Err(err) =\u003e err.public_response(),\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/package_hub/pkg_inspect/ports/room.json",
            "text": "{\n  \"id\": \"C2a\",\n  \"name\": \"整包检查\",\n  \"status\": \"已填示例\",\n  \"summary\": \"把便携目录一次性读入内存有界快照，拒绝软链接、重名冲突与越界文件，校验清单/卡带/桌面表单并算出整包 SHA-256 指纹。\",\n  \"inputs\": [\n    \"便携目录路径\"\n  ],\n  \"outputs\": [\n    \"内存文件快照\",\n    \"含 package_digest、角色需求、桌面视图校验结果的体检报告\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"校验包内 card.json 并拿到卡带摘要和步骤计划\",\n      \"when\": \"读入包内主卡带后\"\n    },\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"严格解析 package.json 与桌面表单 JSON，计算整包 SHA-256\",\n      \"when\": \"解析包内配置和汇总文件哈希时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"拒绝符号链接、重解析点、Windows 设备名及大小写路径冲突\",\n      \"when\": \"扫描目录文件列表时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录整包扫描结果与拦截原因\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"只读扫描陌生目录需要严格的 16MiB/64MiB 内存上限与路径防逃逸逻辑，单独成房后可以确保 inspect 绝无写盘副作用，且能被 C2b 直接复用同一份内存快照防止 TOCTOU 篡改。\",\n    \"这间房负责什么\": \"遍历并读入有界内存快照、核验 package.json、调用 C1 验卡、核验 desktop/1 表单视图、算出确定不变的 package_digest。\",\n    \"相邻房间负责什么\": \"C1 管 card.json 本身的业务规则，C2b 拿这份内存快照继续核对本机授权并落盘。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/package_hub/pkg_inspect/code/impl.rs",
            "text": "//! C2a 整包检查：校验目录卡带 manifest、同份字节内存快照、共享公开视图规则与整包 SHA-256 摘要。\n\nuse cap_std::fs::Dir;\nuse serde_json::{Map, Value, json};\nuse std::{\n    collections::{BTreeMap, BTreeSet},\n    io::Read,\n    path::{Path, PathBuf},\n};\n\npub const MAX_MEMBER_FILE: usize = 16 * 1024 * 1024;\npub const MAX_PACKAGE_TOTAL: usize = 64 * 1024 * 1024;\n\n#[derive(Debug, Clone)]\npub struct PackageError {\n    pub code: \u0026'static str,\n    pub internal_reason: String,\n}\n\nimpl PackageError {\n    pub fn new(code: \u0026'static str, reason: impl Into\u003cString\u003e) -\u003e Self {\n        Self { code, internal_reason: reason.into() }\n    }\n\n    pub fn public_response(\u0026self) -\u003e Value {\n        let message = match self.code {\n            \"package.changed\" =\u003e \"Package differs from the approved snapshot.\",\n            \"package.dependency\" =\u003e \"A required local program is unavailable.\",\n            \"package.authority\" =\u003e \"Local authorization does not cover the request.\",\n            \"package.path\" =\u003e \"Invalid or linked package member path.\",\n            \"package.limit\" =\u003e \"Package limit exceeded.\",\n            \"package.output\" =\u003e \"A fresh independent destination is required.\",\n            \"package.json\" =\u003e \"Invalid JSON document.\",\n            \"package.shape\" =\u003e \"Invalid package declaration.\",\n            _ =\u003e \"Unable to read or prepare the package.\",\n        };\n        json!({\"ok\": false, \"error\": {\"code\": self.code, \"path\": \"$\", \"message\": message}})\n    }\n}\n\npub struct PackageSnapshot {\n    pub root: PathBuf,\n    pub manifest: Value,\n    pub card: Value,\n    pub card_digest: String,\n    pub digest: String,\n    pub files: BTreeMap\u003cString, Vec\u003cu8\u003e\u003e,\n}\n\npub fn parse_string_list(value: \u0026Value, min: usize, max: usize) -\u003e Result\u003cVec\u003cString\u003e, PackageError\u003e {\n    let Some(array) = value.as_array() else {\n        return Err(PackageError::new(\"package.shape\", \"字段必须是字符串数组\"));\n    };\n    if !(min..=max).contains(\u0026array.len()) {\n        return Err(PackageError::new(\"package.limit\", format!(\"数组长度必须在 {min}..={max}\")));\n    }\n    array\n        .iter()\n        .map(|v| {\n            v.as_str()\n                .filter(|s| s.len() \u003c= 32768 \u0026\u0026 !s.contains('\\0'))\n                .map(str::to_owned)\n                .ok_or_else(|| PackageError::new(\"package.shape\", \"数组元素必须是不含空字符的合法字符串\"))\n        })\n        .collect()\n}\n\npub fn check_bounded_text\u003c'a\u003e(value: \u0026'a Value, max: usize, allow_empty: bool) -\u003e Result\u003c\u0026'a str, PackageError\u003e {\n    value\n        .as_str()\n        .filter(|s| (allow_empty || !s.is_empty()) \u0026\u0026 s.chars().count() \u003c= max \u0026\u0026 !s.contains('\\0'))\n        .ok_or_else(|| PackageError::new(\"package.shape\", format!(\"文本长度不满足上限 {max}\")))\n}\n\npub fn check_exact\u003c'a\u003e(value: \u0026'a Value, fields: \u0026[\u0026str]) -\u003e Result\u003c\u0026'a Map\u003cString, Value\u003e, PackageError\u003e {\n    let Some(map) = value.as_object() else {\n        return Err(PackageError::new(\"package.shape\", \"期望是 JSON 对象\"));\n    };\n    if map.len() != fields.len() || fields.iter().any(|k| !map.contains_key(*k)) {\n        return Err(PackageError::new(\"package.shape\", format!(\"字段必须精确匹配 {fields:?}\")));\n    }\n    Ok(map)\n}\n\nfn check_desktop_numbers(value: \u0026Value) -\u003e bool {\n    match value {\n        Value::Number(n) =\u003e n.as_f64().is_some_and(|n| n.is_finite() \u0026\u0026 n.abs() \u003c= 9_007_199_254_740_991.0),\n        Value::Array(items) =\u003e items.iter().all(check_desktop_numbers),\n        Value::Object(map) =\u003e map.values().all(check_desktop_numbers),\n        _ =\u003e true,\n    }\n}\n\n/// 共享的 relay.desktop/1 公开视图校验器（消除原 package.rs 与 desktop/src/config.rs 双份复制）。\npub fn validate_desktop_view(view: \u0026Value, card: \u0026Value) -\u003e Result\u003c(), PackageError\u003e {\n    check_bounded_text(\u0026card[\"title\"], 120, false)?;\n    if !check_desktop_numbers(view) {\n        return Err(PackageError::new(\"package.shape\", \"公开视图中存在超出安全范围的数字\"));\n    }\n    check_exact(view, \u0026[\"inputs\", \"fixed_inputs\", \"outputs\"])?;\n    let inputs = view[\"inputs\"]\n        .as_array()\n        .filter(|a| a.len() \u003c= 64)\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"view.inputs 格式或数量无效\"))?;\n    let outputs = view[\"outputs\"]\n        .as_array()\n        .filter(|a| a.len() \u003c= 64)\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"view.outputs 格式或数量无效\"))?;\n    let mut materialized = view[\"fixed_inputs\"]\n        .as_object()\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"view.fixed_inputs 必须是对象\"))?\n        .clone();\n\n    let mut seen = BTreeSet::new();\n    for input in inputs {\n        check_exact(input, \u0026[\"key\", \"label\", \"default\", \"choices\", \"max_chars\"])?;\n        let key = check_bounded_text(\u0026input[\"key\"], 64, false)?;\n        check_bounded_text(\u0026input[\"label\"], 120, false)?;\n        let max = input[\"max_chars\"]\n            .as_u64()\n            .filter(|n| (1..=4096).contains(n))\n            .ok_or_else(|| PackageError::new(\"package.shape\", \"max_chars 必须在 1..=4096\"))? as usize;\n        let default = check_bounded_text(\u0026input[\"default\"], max, true)?;\n        let choices = parse_string_list(\u0026input[\"choices\"], 0, 64)?;\n        if choices.iter().any(|s| s.chars().count() \u003e max)\n            || (!choices.is_empty() \u0026\u0026 !choices.iter().any(|s| s == default))\n            || !seen.insert(key)\n            || materialized.contains_key(key)\n            || card[\"inputs\"][key][\"type\"] != \"string\"\n        {\n            return Err(PackageError::new(\"package.shape\", format!(\"公开输入项 `{key}` 声明与卡带或默认值冲突\")));\n        }\n        materialized.insert(key.to_owned(), input[\"default\"].clone());\n    }\n\n    for (key, value) in \u0026materialized {\n        let spec = card[\"inputs\"]\n            .get(key)\n            .ok_or_else(|| PackageError::new(\"package.shape\", format!(\"视图输入 `{key}` 未在卡带中声明\")))?;\n        let ok = match spec[\"type\"].as_str() {\n            Some(\"string\") =\u003e value.is_string(),\n            Some(\"boolean\") =\u003e value.is_boolean(),\n            Some(\"integer\") =\u003e value.as_f64().is_some_and(|n| n.fract() == 0.0),\n            Some(\"number\") =\u003e value.is_number(),\n            Some(\"object\") =\u003e value.is_object(),\n            Some(\"array\") =\u003e value.is_array(),\n            Some(\"any\") =\u003e true,\n            _ =\u003e false,\n        };\n        if !ok {\n            return Err(PackageError::new(\"package.shape\", format!(\"输入 `{key}` 的值与卡带声明类型不匹配\")));\n        }\n    }\n\n    if card[\"inputs\"]\n        .as_object()\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"卡带 inputs 不是对象\"))?\n        .iter()\n        .any(|(name, spec)| spec[\"required\"] == true \u0026\u0026 !materialized.contains_key(name))\n    {\n        return Err(PackageError::new(\"package.shape\", \"卡带存在必填输入未被公开视图或 fixed_inputs 覆盖\"));\n    }\n\n    for output in outputs {\n        check_exact(output, \u0026[\"label\", \"pointer\"])?;\n        check_bounded_text(\u0026output[\"label\"], 120, false)?;\n        let tail = check_bounded_text(\u0026output[\"pointer\"], 4096, false)?\n            .strip_prefix(\"/outputs/\")\n            .ok_or_else(|| PackageError::new(\"package.shape\", \"输出 pointer 必须以 /outputs/ 开头\"))?;\n        for part in tail.split('/') {\n            let mut chars = part.chars();\n            while let Some(ch) = chars.next() {\n                if ch == '~' \u0026\u0026 !matches!(chars.next(), Some('0' | '1')) {\n                    return Err(PackageError::new(\"package.shape\", \"JSON Pointer 转义非法\"));\n                }\n            }\n        }\n        let top_name = tail.split('/').next().unwrap_or(\"\").replace(\"~1\", \"/\").replace(\"~0\", \"~\");\n        let declared = card[\"outputs\"]\n            .get(\u0026top_name)\n            .ok_or_else(|| PackageError::new(\"package.shape\", format!(\"输出指针指向未声明的卡带输出 `{top_name}`\")))?;\n        if !tail.contains('/') \u0026\u0026 matches!(declared[\"type\"].as_str(), Some(\"object\" | \"array\")) {\n            return Err(PackageError::new(\"package.shape\", \"客户公开输出不能直接暴露整颗对象或数组\"));\n        }\n    }\n    Ok(())\n}\n\npub struct InspectDeps\u003c'a\u003e {\n    pub parse_json: \u0026'a dyn Fn(\u0026[u8]) -\u003e Result\u003cValue, String\u003e,\n    pub canonical_digest: \u0026'a dyn Fn(\u0026Value) -\u003e Result\u003cString, String\u003e,\n    pub bytes_digest: \u0026'a dyn Fn(\u0026[u8]) -\u003e String,\n    pub validate_card: \u0026'a dyn Fn(\u0026[u8]) -\u003e Result\u003c(Value, String), String\u003e,\n    pub is_safe_member_path: \u0026'a dyn Fn(\u0026str) -\u003e bool,\n    pub is_symlink: \u0026'a dyn Fn(\u0026Dir, \u0026Path) -\u003e Result\u003cbool, String\u003e,\n    pub is_ident: \u0026'a dyn Fn(\u0026str, bool) -\u003e bool,\n}\n\nfn read_member(\n    dir: \u0026Dir,\n    name: \u0026str,\n    max: usize,\n    is_symlink: \u0026dyn Fn(\u0026Dir, \u0026Path) -\u003e Result\u003cbool, String\u003e,\n) -\u003e Result\u003cVec\u003cu8\u003e, PackageError\u003e {\n    let mut path = PathBuf::new();\n    for part in name.split('/') {\n        path.push(part);\n        let linked = is_symlink(dir, \u0026path).map_err(|e| PackageError::new(\"package.io\", e))?;\n        if linked {\n            return Err(PackageError::new(\"package.path\", format!(\"成员路径 `{name}` 包含符号链接或重解析点\")));\n        }\n    }\n    let file = dir.open(name).map_err(|e| PackageError::new(\"package.io\", format!(\"打开成员 `{name}` 失败：{e}\")))?;\n    if !file.metadata().map_err(|e| PackageError::new(\"package.io\", e.to_string()))?.is_file() {\n        return Err(PackageError::new(\"package.path\", format!(\"成员 `{name}` 不是普通文件\")));\n    }\n    let mut bytes = Vec::new();\n    file.take((max + 1) as u64)\n        .read_to_end(\u0026mut bytes)\n        .map_err(|e| PackageError::new(\"package.io\", format!(\"读取成员 `{name}` 失败：{e}\")))?;\n    if bytes.len() \u003e max {\n        return Err(PackageError::new(\"package.limit\", format!(\"成员 `{name}` 超过单文件体积上限\")));\n    }\n    Ok(bytes)\n}\n\nfn check_ref(value: \u0026Value, kind: \u0026str, files: \u0026BTreeMap\u003cString, Vec\u003cu8\u003e\u003e, deps: \u0026Value) -\u003e Result\u003c(), PackageError\u003e {\n    let Some(map) = value.as_object().filter(|m| m.len() == 1) else {\n        return Err(PackageError::new(\"package.shape\", \"角色引用必须是单键对象\"));\n    };\n    if let Some(name) = map.get(\"file\").and_then(Value::as_str) {\n        if files.contains_key(name) {\n            return Ok(());\n        }\n    } else if kind == \"source\" {\n        if let Some(name) = map.get(\"dependency\").and_then(Value::as_str) {\n            if deps.get(name).is_some() {\n                return Ok(());\n            }\n        }\n    } else if let Some(text) = map.get(\"literal\") {\n        check_bounded_text(text, 32768, true)?;\n        return Ok(());\n    }\n    Err(PackageError::new(\"package.shape\", \"角色引用的文件或依赖未在包内声明\"))\n}\n\npub fn load_snapshot_core(root: PathBuf, dir: Dir, max_json_bytes: usize, deps: \u0026InspectDeps\u003c'_\u003e) -\u003e Result\u003cPackageSnapshot, PackageError\u003e {\n    let manifest_raw = read_member(\u0026dir, \"manifest.json\", max_json_bytes, deps.is_symlink)?;\n    let manifest = (deps.parse_json)(\u0026manifest_raw)\n        .map_err(|e| PackageError::new(\"package.json\", format!(\"manifest.json 解析失败：{e}\")))?;\n    check_exact(\u0026manifest, \u0026[\"schema\", \"card\", \"files\", \"dependencies\", \"roles\", \"view\"])?;\n    if manifest[\"schema\"] != \"relay.package/1\" {\n        return Err(PackageError::new(\"package.shape\", \"manifest.schema 必须为 relay.package/1\"));\n    }\n\n    let names = parse_string_list(\u0026manifest[\"files\"], 1, 64)?;\n    let mut folded = BTreeSet::new();\n    for name in \u0026names {\n        if !(deps.is_safe_member_path)(name)\n            || name.eq_ignore_ascii_case(\"manifest.json\")\n            || !folded.insert(name.to_ascii_lowercase())\n        {\n            return Err(PackageError::new(\"package.path\", format!(\"包成员路径 `{name}` 非法或发生大小写冲突\")));\n        }\n    }\n    for name in \u0026folded {\n        let mut cursor = name.as_str();\n        while let Some((parent, _)) = cursor.rsplit_once('/') {\n            if folded.contains(parent) {\n                return Err(PackageError::new(\"package.path\", format!(\"包成员 `{name}` 与父路径 `{parent}` 冲突\")));\n            }\n            cursor = parent;\n        }\n    }\n\n    let mut files = BTreeMap::new();\n    let mut total = 0usize;\n    for name in names {\n        let raw = read_member(\u0026dir, \u0026name, MAX_MEMBER_FILE, deps.is_symlink)?;\n        total += raw.len();\n        if total \u003e MAX_PACKAGE_TOTAL {\n            return Err(PackageError::new(\"package.limit\", \"目录包总大小超过 64 MiB 上限\"));\n        }\n        files.insert(name, raw);\n    }\n\n    let card_name = manifest[\"card\"]\n        .as_str()\n        .filter(|s| s.ends_with(\".json\"))\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"manifest.card 必须指向 .json 卡带文件\"))?;\n    let card_raw = files\n        .get(card_name)\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"manifest.card 不在 files 成员列表中\"))?;\n    let (card, card_digest) = (deps.validate_card)(card_raw)\n        .map_err(|e| PackageError::new(\"package.shape\", format!(\"包内卡带校验失败：{e}\")))?;\n\n    let dependencies = manifest[\"dependencies\"]\n        .as_object()\n        .filter(|m| m.len() \u003c= 16 \u0026\u0026 m.keys().all(|k| (deps.is_ident)(k, false)))\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"dependencies 声明无效\"))?;\n    for v in dependencies.values() {\n        check_bounded_text(v, 4096, false)?;\n    }\n\n    let roles = manifest[\"roles\"]\n        .as_object()\n        .filter(|m| (1..=16).contains(\u0026m.len()) \u0026\u0026 m.keys().all(|k| (deps.is_ident)(k, false)))\n        .ok_or_else(|| PackageError::new(\"package.shape\", \"roles 声明无效\"))?;\n    for role in roles.values() {\n        check_exact(role, \u0026[\"source\", \"args\", \"tools\", \"pass_env\"])?;\n        check_ref(\u0026role[\"source\"], \"source\", \u0026files, \u0026manifest[\"dependencies\"])?;\n        let args = role[\"args\"]\n            .as_array()\n            .filter(|a| a.len() \u003c= 64)\n            .ok_or_else(|| PackageError::new(\"package.shape\", \"role.args 无效\"))?;\n        for arg in args {\n            check_ref(arg, \"arg\", \u0026files, \u0026manifest[\"dependencies\"])?;\n        }\n        let tools = parse_string_list(\u0026role[\"tools\"], 1, 64)?;\n        if tools.iter().any(|t| !(deps.is_ident)(t, true)) {\n            return Err(PackageError::new(\"package.shape\", \"role.tools 含非法工具名\"));\n        }\n        let envs = parse_string_list(\u0026role[\"pass_env\"], 0, 64)?;\n        if envs.iter().any(|e| e.is_empty() || e.contains('=')) {\n            return Err(PackageError::new(\"package.shape\", \"role.pass_env 含非法环境变量名\"));\n        }\n    }\n\n    for tool in card[\"tools\"].as_object().ok_or_else(|| PackageError::new(\"package.shape\", \"card.tools 缺失\"))?.values() {\n        let role_name = tool[\"role\"].as_str().ok_or_else(|| PackageError::new(\"package.shape\", \"tool.role 缺失\"))?;\n        let role = roles.get(role_name).ok_or_else(|| PackageError::new(\"package.shape\", format!(\"卡带引用的角色 `{role_name}` 未在包中声明\")))?;\n        if !role[\"tools\"].as_array().is_some_and(|arr| arr.contains(\u0026tool[\"name\"])) {\n            return Err(PackageError::new(\"package.shape\", format!(\"卡带工具未列入角色 `{role_name}` 的申请列表\")));\n        }\n    }\n\n    validate_desktop_view(\u0026manifest[\"view\"], \u0026card)?;\n\n    let descriptors: Vec\u003cValue\u003e = files\n        .iter()\n        .map(|(name, raw)| json!({\"path\": name, \"bytes\": raw.len(), \"digest\": (deps.bytes_digest)(raw)}))\n        .collect();\n    let digest = (deps.canonical_digest)(\u0026json!({\"manifest\": manifest, \"files\": descriptors}))\n        .map_err(|e| PackageError::new(\"package.json\", e))?;\n\n    Ok(PackageSnapshot { root, manifest, card, card_digest, digest, files })\n}\n\npub fn build_inspect_response(pkg: \u0026PackageSnapshot, bytes_digest: \u0026dyn Fn(\u0026[u8]) -\u003e String) -\u003e Value {\n    let descriptors: Vec\u003cValue\u003e = pkg\n        .files\n        .iter()\n        .map(|(name, raw)| json!({\"path\": name, \"bytes\": raw.len(), \"digest\": bytes_digest(raw)}))\n        .collect();\n    json!({\n        \"ok\": true,\n        \"schema\": \"relay.package-inspection/1\",\n        \"digest\": pkg.digest,\n        \"card_digest\": pkg.card_digest,\n        \"files\": descriptors,\n        \"dependencies\": pkg.manifest[\"dependencies\"],\n        \"roles\": pkg.manifest[\"roles\"]\n    })\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/package_hub/pkg_inspect/docs/room.md",
            "text": "# 整包检查（C2a）\n\n这间房像海关 X 光机：把整个卡带文件夹一次性扫进内存，逐个文件称重（单文件 ≤16MiB、整包 ≤64MiB），再算出一串整包指纹 `package_digest`。\n\n```\n目录 ─▶ 扫文件防软链/重名 ─▶ 验 package.json ─▶ 调 C1 验 card.json ─▶ 算整包指纹\n```\n\n举个例子：如果包里藏了一个指向系统盘的软链接，或者 `card.json` 和 `Card.json` 大小写撞车，这里会立刻拦下。\n\n因为所有内容都在内存里一次性锁死，后续 C2b 落盘用的也是同一份快照，别人没法在检查完之后偷偷掉包文件。\n"
          }
        ]
      }
    },
    {
      "id": "C2b",
      "name": "本机准备",
      "status": "已填示例",
      "summary": "比对用户认可的整包指纹，核验本机授权清单（含随包程序显式批准），在临时区写盘并调用 R1 自检，最后无覆盖原子发布可运行目录。",
      "inputs": [
        "便携目录路径",
        "预期 package_digest",
        "本机授权文件 relay.package-local/1",
        "全新的目标输出目录路径"
      ],
      "outputs": [
        "原子落盘后的可运行目录（cards/、bindings.json、runs/、bundled/、package-state.json）"
      ],
      "connections": [
        {
          "to": "C2a",
          "kind": "call",
          "what": "先重新扫描源目录拿到内存快照和实时整包指纹",
          "when": "开始准备前"
        },
        {
          "to": "R1",
          "kind": "call",
          "what": "对临时目录生成出的 bindings.json 做一次真实加载自检",
          "when": "临时区写完准备原子切换前"
        },
        {
          "to": "B3",
          "kind": "data",
          "what": "严格解析 local.json 授权清单并核对字段集合",
          "when": "读取本机授权配置时"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "检查源目录与目标目录不重叠、执行无覆盖原子重命名",
          "when": "建临时目录和最终原子发布时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录本机准备成功或授权被拒的轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "把“用户在本机亲手签字放行哪些程序和工具”这一步单独拎出来，让人一眼看清：便携包自带什么都不等于自动获得本机执行权。",
        "这间房负责什么": "核对摘要防掉包、核对角色与工具白名单、审批随包程序、生成 bindings.json、临时区自检、原子发布且绝不覆盖已有目录。",
        "相邻房间负责什么": "C2a 负责源目录只读体检，R1 负责验证最终生成的 bindings.json 完全合法。"
      },
      "path": "studio/package_hub/pkg_prepare",
      "metadata_path": "studio/package_hub/pkg_prepare/ports/room.json",
      "root_path": "studio",
      "parent_room_id": "C2",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "studio/package_hub/pkg_prepare/ports/entry.rs",
            "text": "//! C2b 本机准备 · 连接入口：组合整包快照、本机授权校验、系统原子发布与轨迹记录。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    bindings_room::Bindings,\n    pkg_inspect::{self, PackageError},\n    safe_fs, strict_json,\n    telemetry::TraceCollector,\n};\nuse serde_json::{Value, json};\nuse std::path::Path;\n\nconst CODE_PATH: \u0026str = \"studio/package_hub/pkg_prepare/code/impl.rs\";\n\npub fn package_prepare(source: \u0026Path, digest: \u0026str, local: \u0026Path, out: \u0026Path) -\u003e Value {\n    package_prepare_traced(source, digest, local, out, None)\n}\n\npub fn package_prepare_traced(\n    source: \u0026Path,\n    digest: \u0026str,\n    local: \u0026Path,\n    out: \u0026Path,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Value {\n    if let Some(t) = trace {\n        t.enter(\"C2b\", CODE_PATH, json!({\"expected_digest\": digest}));\n    }\n    let outcome: Result\u003cValue, PackageError\u003e = (|| {\n        let snapshot = pkg_inspect::load_snapshot(source, trace)?;\n        let local_json = pkg_inspect::read_bounded_json(local)?;\n        let input = actual::PrepareInput {\n            source_root: \u0026snapshot.root,\n            manifest: \u0026snapshot.manifest,\n            card: \u0026snapshot.card,\n            card_digest: \u0026snapshot.card_digest,\n            package_digest: \u0026snapshot.digest,\n            files: \u0026snapshot.files,\n        };\n        let verify_bindings = |b: \u0026Path, c: \u0026Path, r: \u0026Path| {\n            Bindings::load_with_artifacts(b, c, r).map(|_| ())\n        };\n        let deps = actual::PrepareDeps {\n            is_ident: \u0026safe_fs::is_valid_identifier,\n            path_is_within: \u0026safe_fs::path_is_within,\n            write_new_synced: \u0026safe_fs::write_new_synced_path,\n            atomic_publish_dir: \u0026safe_fs::atomic_publish_dir_no_replace,\n            verify_bindings: \u0026verify_bindings,\n            max_json_bytes: strict_json::MAX_CARD_BYTES,\n        };\n        actual::prepare_core(\u0026input, digest, \u0026local_json, out, \u0026deps)\n            .map_err(|e| PackageError::new(e.code, e.internal_reason))\n    })();\n    if let Some(t) = trace {\n        match \u0026outcome {\n            Ok(v) =\u003e t.exit(\"C2b\", CODE_PATH, json!({\"ok\": true, \"digest\": v[\"digest\"]})),\n            Err(e) =\u003e t.fail(\"C2b\", CODE_PATH, \"C2b\", e.code, \u0026e.internal_reason),\n        }\n    }\n    outcome.unwrap_or_else(|e| e.public_response())\n}\n"
          },
          {
            "name": "room.json",
            "path": "studio/package_hub/pkg_prepare/ports/room.json",
            "text": "{\n  \"id\": \"C2b\",\n  \"name\": \"本机准备\",\n  \"status\": \"已填示例\",\n  \"summary\": \"比对用户认可的整包指纹，核验本机授权清单（含随包程序显式批准），在临时区写盘并调用 R1 自检，最后无覆盖原子发布可运行目录。\",\n  \"inputs\": [\n    \"便携目录路径\",\n    \"预期 package_digest\",\n    \"本机授权文件 relay.package-local/1\",\n    \"全新的目标输出目录路径\"\n  ],\n  \"outputs\": [\n    \"原子落盘后的可运行目录（cards/、bindings.json、runs/、bundled/、package-state.json）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C2a\",\n      \"kind\": \"call\",\n      \"what\": \"先重新扫描源目录拿到内存快照和实时整包指纹\",\n      \"when\": \"开始准备前\"\n    },\n    {\n      \"to\": \"R1\",\n      \"kind\": \"call\",\n      \"what\": \"对临时目录生成出的 bindings.json 做一次真实加载自检\",\n      \"when\": \"临时区写完准备原子切换前\"\n    },\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"严格解析 local.json 授权清单并核对字段集合\",\n      \"when\": \"读取本机授权配置时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"检查源目录与目标目录不重叠、执行无覆盖原子重命名\",\n      \"when\": \"建临时目录和最终原子发布时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录本机准备成功或授权被拒的轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"把“用户在本机亲手签字放行哪些程序和工具”这一步单独拎出来，让人一眼看清：便携包自带什么都不等于自动获得本机执行权。\",\n    \"这间房负责什么\": \"核对摘要防掉包、核对角色与工具白名单、审批随包程序、生成 bindings.json、临时区自检、原子发布且绝不覆盖已有目录。\",\n    \"相邻房间负责什么\": \"C2a 负责源目录只读体检，R1 负责验证最终生成的 bindings.json 完全合法。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "studio/package_hub/pkg_prepare/code/impl.rs",
            "text": "//! C2b 本机准备：核对仓外本机授权（local.json）、在暂存目录展开卡带与自检绑定，最后无覆盖原子发布。\n\nuse serde_json::{Map, Value, json};\nuse std::{\n    collections::BTreeMap,\n    env, fs,\n    path::{Component, Path, PathBuf},\n    sync::atomic::{AtomicU64, Ordering},\n    time::{SystemTime, UNIX_EPOCH},\n};\n\n#[derive(Debug, Clone)]\npub struct PrepareError {\n    pub code: \u0026'static str,\n    pub internal_reason: String,\n}\n\nimpl PrepareError {\n    pub fn new(code: \u0026'static str, reason: impl Into\u003cString\u003e) -\u003e Self {\n        Self { code, internal_reason: reason.into() }\n    }\n}\n\npub struct PrepareInput\u003c'a\u003e {\n    pub source_root: \u0026'a Path,\n    pub manifest: \u0026'a Value,\n    pub card: \u0026'a Value,\n    pub card_digest: \u0026'a str,\n    pub package_digest: \u0026'a str,\n    pub files: \u0026'a BTreeMap\u003cString, Vec\u003cu8\u003e\u003e,\n}\n\npub struct PrepareDeps\u003c'a\u003e {\n    pub is_ident: \u0026'a dyn Fn(\u0026str, bool) -\u003e bool,\n    pub path_is_within: \u0026'a dyn Fn(\u0026Path, \u0026Path) -\u003e bool,\n    pub write_new_synced: \u0026'a dyn Fn(\u0026Path, \u0026[u8]) -\u003e Result\u003c(), String\u003e,\n    pub atomic_publish_dir: \u0026'a dyn Fn(\u0026Path, \u0026Path) -\u003e Result\u003c(), String\u003e,\n    pub verify_bindings: \u0026'a dyn Fn(\u0026Path, \u0026Path, \u0026Path) -\u003e Result\u003c(), String\u003e,\n    pub max_json_bytes: usize,\n}\n\nfn exact\u003c'a\u003e(v: \u0026'a Value, fields: \u0026[\u0026str]) -\u003e Result\u003c\u0026'a Map\u003cString, Value\u003e, PrepareError\u003e {\n    let Some(map) = v.as_object() else {\n        return Err(PrepareError::new(\"package.shape\", \"期望是 JSON 对象\"));\n    };\n    if map.len() != fields.len() || fields.iter().any(|k| !map.contains_key(*k)) {\n        return Err(PrepareError::new(\"package.shape\", format!(\"字段必须精确匹配 {fields:?}\")));\n    }\n    Ok(map)\n}\n\nfn strings(v: \u0026Value, min: usize, max: usize) -\u003e Result\u003cVec\u003cString\u003e, PrepareError\u003e {\n    let Some(arr) = v.as_array() else {\n        return Err(PrepareError::new(\"package.shape\", \"期望是字符串数组\"));\n    };\n    if !(min..=max).contains(\u0026arr.len()) {\n        return Err(PrepareError::new(\"package.limit\", format!(\"数组长度超出 {min}..={max}\")));\n    }\n    arr.iter()\n        .map(|item| {\n            item.as_str()\n                .filter(|s| s.len() \u003c= 32768 \u0026\u0026 !s.contains('\\0'))\n                .map(str::to_owned)\n                .ok_or_else(|| PrepareError::new(\"package.shape\", \"数组元素必须为合法字符串\"))\n        })\n        .collect()\n}\n\nfn named\u003c'a\u003e(v: \u0026'a Value, is_ident: \u0026dyn Fn(\u0026str, bool) -\u003e bool) -\u003e Result\u003c\u0026'a Map\u003cString, Value\u003e, PrepareError\u003e {\n    let map = v.as_object().ok_or_else(|| PrepareError::new(\"package.shape\", \"期望是对象\"))?;\n    if map.len() \u003e 16 || map.keys().any(|k| !is_ident(k, false)) {\n        return Err(PrepareError::new(\"package.shape\", \"映射数量超过 16 或包含非法键名\"));\n    }\n    Ok(map)\n}\n\nfn check_permissions(v: \u0026Value, is_env: bool, is_ident: \u0026dyn Fn(\u0026str, bool) -\u003e bool) -\u003e Result\u003cVec\u003cString\u003e, PrepareError\u003e {\n    let list = strings(v, 0, 64)?;\n    for (idx, item) in list.iter().enumerate() {\n        let valid = if is_env { !item.is_empty() \u0026\u0026 !item.contains('=') } else { is_ident(item, true) };\n        if !valid || list[..idx].contains(item) {\n            return Err(PrepareError::new(\"package.shape\", format!(\"授权项 `{item}` 非法或重复\")));\n        }\n    }\n    Ok(list)\n}\n\nfn verify_authority(input: \u0026PrepareInput\u003c'_\u003e, local: \u0026Value, is_ident: \u0026dyn Fn(\u0026str, bool) -\u003e bool) -\u003e Result\u003c(), PrepareError\u003e {\n    exact(local, \u0026[\"schema\", \"programs\", \"grants\", \"bundled_programs\"])?;\n    if local[\"schema\"] != \"relay.package-local/1\" {\n        return Err(PrepareError::new(\"package.shape\", \"local.schema 必须为 relay.package-local/1\"));\n    }\n    let programs = named(\u0026local[\"programs\"], is_ident)?;\n    for (dep_name, prog) in programs {\n        exact(prog, \u0026[\"command\", \"args\"])?;\n        strings(\u0026prog[\"args\"], 0, 64)?;\n        let cmd = prog[\"command\"].as_str().ok_or_else(|| PrepareError::new(\"package.shape\", \"command 必须是字符串\"))?;\n        if !Path::new(cmd).is_absolute() || !Path::new(cmd).is_file() {\n            return Err(PrepareError::new(\"package.dependency\", format!(\"依赖 `{dep_name}` 指向的程序 `{cmd}` 不存在或不是绝对路径\")));\n        }\n    }\n    for dep in input.manifest[\"dependencies\"].as_object().ok_or_else(|| PrepareError::new(\"package.shape\", \"dependencies 缺失\"))?.keys() {\n        if !programs.contains_key(dep) {\n            return Err(PrepareError::new(\"package.dependency\", format!(\"本机授权未提供必需的依赖 `{dep}`\")));\n        }\n    }\n\n    let grants = named(\u0026local[\"grants\"], is_ident)?;\n    for grant in grants.values() {\n        exact(grant, \u0026[\"tools\", \"pass_env\"])?;\n        check_permissions(\u0026grant[\"tools\"], false, is_ident)?;\n        check_permissions(\u0026grant[\"pass_env\"], true, is_ident)?;\n    }\n\n    let bundled = strings(\u0026local[\"bundled_programs\"], 0, 64)?;\n    for (idx, name) in bundled.iter().enumerate() {\n        if !input.files.contains_key(name) || bundled[..idx].contains(name) {\n            return Err(PrepareError::new(\"package.shape\", format!(\"bundled_programs 项 `{name}` 不存在或重复\")));\n        }\n    }\n\n    for (role_name, role) in input.manifest[\"roles\"].as_object().ok_or_else(|| PrepareError::new(\"package.shape\", \"roles 缺失\"))? {\n        let grant = grants.get(role_name).ok_or_else(|| {\n            PrepareError::new(\"package.authority\", format!(\"本机授权缺少角色 `{role_name}` 的权限授予\"))\n        })?;\n        for field in [\"tools\", \"pass_env\"] {\n            let approved = grant[field].as_array().ok_or_else(|| PrepareError::new(\"package.shape\", \"grant 字段不是数组\"))?;\n            for req in role[field].as_array().ok_or_else(|| PrepareError::new(\"package.shape\", \"role 字段不是数组\"))? {\n                if !approved.contains(req) {\n                    return Err(PrepareError::new(\n                        \"package.authority\",\n                        format!(\"角色 `{role_name}` 申请的 {field} 项 {req} 未获得本机授权\"),\n                    ));\n                }\n                if field == \"pass_env\" \u0026\u0026 env::var_os(req.as_str().unwrap_or(\"\")).is_none() {\n                    return Err(PrepareError::new(\n                        \"package.authority\",\n                        format!(\"角色 `{role_name}` 申请透传的环境变量 {req} 在当前宿主未设置\"),\n                    ));\n                }\n            }\n        }\n        if let Some(file) = role[\"source\"][\"file\"].as_str() {\n            if !bundled.iter().any(|b| b == file) {\n                return Err(PrepareError::new(\n                    \"package.authority\",\n                    format!(\"随包程序 `{file}` 未在 bundled_programs 中显式批准执行\"),\n                ));\n            }\n        }\n    }\n    Ok(())\n}\n\nfn build_bindings(input: \u0026PrepareInput\u003c'_\u003e, local: \u0026Value, root: \u0026Path) -\u003e Result\u003cValue, PrepareError\u003e {\n    let payload = root.join(\"payload\");\n    let mut roles = Map::new();\n    for (name, role) in input.manifest[\"roles\"].as_object().ok_or_else(|| PrepareError::new(\"package.shape\", \"roles 缺失\"))? {\n        let (command, mut args) = if let Some(dep) = role[\"source\"][\"dependency\"].as_str() {\n            let prog = \u0026local[\"programs\"][dep];\n            (prog[\"command\"].clone(), strings(\u0026prog[\"args\"], 0, 64)?)\n        } else {\n            let file = role[\"source\"][\"file\"].as_str().ok_or_else(|| PrepareError::new(\"package.shape\", \"source 无效\"))?;\n            (json!(payload.join(file.split('/').collect::\u003cPathBuf\u003e())), Vec::new())\n        };\n        for arg in role[\"args\"].as_array().ok_or_else(|| PrepareError::new(\"package.shape\", \"args 无效\"))? {\n            let resolved = if let Some(file) = arg[\"file\"].as_str() {\n                payload\n                    .join(file.split('/').collect::\u003cPathBuf\u003e())\n                    .to_str()\n                    .ok_or_else(|| PrepareError::new(\"package.output\", \"输出路径不是合法 UTF-8\"))?\n                    .to_owned()\n            } else {\n                arg[\"literal\"].as_str().ok_or_else(|| PrepareError::new(\"package.shape\", \"literal 无效\"))?.to_owned()\n            };\n            args.push(resolved);\n        }\n        if args.len() \u003e 64 {\n            return Err(PrepareError::new(\"package.limit\", \"展开后的参数数量超过 64\"));\n        }\n        roles.insert(\n            name.clone(),\n            json!({\"command\": command, \"args\": args, \"tools\": role[\"tools\"], \"pass_env\": role[\"pass_env\"]}),\n        );\n    }\n    let has_external_env = roles\n        .values()\n        .any(|r| r[\"pass_env\"].as_array().is_some_and(|a| !a.is_empty()));\n    if has_external_env {\n        Ok(json!({\"schema\": \"relay.bindings/1\", \"timeout_ms\": 180_000, \"roles\": roles}))\n    } else {\n        Ok(json!({\"schema\": \"relay.bindings/1\", \"roles\": roles}))\n    }\n}\n\nfn check_destination(source_root: \u0026Path, out: \u0026Path, path_is_within: \u0026dyn Fn(\u0026Path, \u0026Path) -\u003e bool) -\u003e Result\u003cPathBuf, PrepareError\u003e {\n    if !out.is_absolute()\n        || out.to_str().is_none()\n        || !matches!(out.components().next_back(), Some(Component::Normal(_)))\n    {\n        return Err(PrepareError::new(\"package.output\", \"输出目录必须是全新的绝对路径\"));\n    }\n    match fs::symlink_metadata(out) {\n        Err(e) if e.kind() == std::io::ErrorKind::NotFound =\u003e {}\n        _ =\u003e return Err(PrepareError::new(\"package.output\", \"目标输出目录已存在，拒绝覆盖\")),\n    }\n    let parent = out\n        .parent()\n        .ok_or_else(|| PrepareError::new(\"package.output\", \"目标路径缺少父目录\"))?\n        .canonicalize()\n        .map_err(|_| PrepareError::new(\"package.output\", \"目标父目录不存在\"))?;\n    if !parent.is_dir() || path_is_within(\u0026parent, source_root) {\n        return Err(PrepareError::new(\"package.output\", \"目标目录不能位于源目录包内部\"));\n    }\n    Ok(parent.join(out.file_name().ok_or_else(|| PrepareError::new(\"package.output\", \"缺少目录名\"))?))\n}\n\nfn encode_bounded(v: \u0026Value, max: usize) -\u003e Result\u003cVec\u003cu8\u003e, PrepareError\u003e {\n    let bytes = serde_json::to_vec(v).map_err(|_| PrepareError::new(\"package.shape\", \"JSON 序列化失败\"))?;\n    if bytes.len() \u003e max {\n        return Err(PrepareError::new(\"package.limit\", \"生成的配置文件超过体积上限\"));\n    }\n    Ok(bytes)\n}\n\npub fn prepare_core(\n    input: \u0026PrepareInput\u003c'_\u003e,\n    expected_digest: \u0026str,\n    local: \u0026Value,\n    out: \u0026Path,\n    deps: \u0026PrepareDeps\u003c'_\u003e,\n) -\u003e Result\u003cValue, PrepareError\u003e {\n    if input.package_digest != expected_digest {\n        return Err(PrepareError::new(\"package.changed\", \"目录包当前摘要与操作者审阅批准的摘要不一致\"));\n    }\n    verify_authority(input, local, deps.is_ident)?;\n    let target = check_destination(input.source_root, out, deps.path_is_within)?;\n\n    static NEXT: AtomicU64 = AtomicU64::new(0);\n    let nonce = SystemTime::now()\n        .duration_since(UNIX_EPOCH)\n        .map_err(|_| PrepareError::new(\"package.io\", \"系统时钟异常\"))?\n        .as_nanos();\n    let stage = target.parent().ok_or_else(|| PrepareError::new(\"package.output\", \"缺少父目录\"))?.join(format!(\n        \".relay-prepare-{}-{nonce}-{}\",\n        std::process::id(),\n        NEXT.fetch_add(1, Ordering::Relaxed)\n    ));\n    stage.to_str().ok_or_else(|| PrepareError::new(\"package.output\", \"暂存路径非法\"))?;\n\n    let final_bindings = encode_bounded(\u0026build_bindings(input, local, out)?, deps.max_json_bytes)?;\n    let check_bindings = encode_bounded(\u0026build_bindings(input, local, \u0026stage)?, deps.max_json_bytes)?;\n    let manifest_bytes = encode_bounded(input.manifest, deps.max_json_bytes)?;\n\n    let mut entry = input.manifest[\"view\"].clone();\n    entry[\"id\"] = input.card[\"id\"].clone();\n    entry[\"title\"] = input.card[\"title\"].clone();\n    entry[\"path\"] = input.manifest[\"card\"].clone();\n    entry[\"digest\"] = json!(input.card_digest);\n\n    let mut desktop_configs = Vec::new();\n    for name in [\"author\", \"runtime\"] {\n        let cfg = json!({\n            \"schema\": \"relay.desktop/1\",\n            \"cards_root\": out.join(\"payload\"),\n            \"runs_root\": out.join(format!(\"{name}-runs\")),\n            \"bindings\": out.join(\"bindings.json\"),\n            \"cards\": [entry]\n        });\n        desktop_configs.push((format!(\"{name}.json\"), encode_bounded(\u0026cfg, deps.max_json_bytes)?));\n    }\n\n    fs::create_dir(\u0026stage).map_err(|e| PrepareError::new(\"package.output\", format!(\"创建暂存目录失败：{e}\")))?;\n    for sub in [\"payload\", \"author-runs\", \"runtime-runs\"] {\n        fs::create_dir(stage.join(sub)).map_err(|e| PrepareError::new(\"package.io\", format!(\"创建子目录失败：{e}\")))?;\n    }\n    for (rel, bytes) in input.files {\n        let dest_file = stage.join(\"payload\").join(rel);\n        fs::create_dir_all(dest_file.parent().ok_or_else(|| PrepareError::new(\"package.path\", \"非法路径\"))?)\n            .map_err(|e| PrepareError::new(\"package.io\", e.to_string()))?;\n        (deps.write_new_synced)(\u0026dest_file, bytes).map_err(|e| PrepareError::new(\"package.io\", e))?;\n    }\n    (deps.write_new_synced)(\u0026stage.join(\"payload/manifest.json\"), \u0026manifest_bytes)\n        .map_err(|e| PrepareError::new(\"package.io\", e))?;\n\n    let check_file = stage.join(\"bindings.check.json\");\n    (deps.write_new_synced)(\u0026check_file, \u0026check_bindings).map_err(|e| PrepareError::new(\"package.io\", e))?;\n    for runs in [\"author-runs\", \"runtime-runs\"] {\n        (deps.verify_bindings)(\u0026check_file, \u0026stage.join(\"payload\"), \u0026stage.join(runs))\n            .map_err(|e| PrepareError::new(\"package.authority\", format!(\"部署前绑定自检未通过：{e}\")))?;\n    }\n    fs::remove_file(\u0026check_file).map_err(|e| PrepareError::new(\"package.io\", e.to_string()))?;\n    (deps.write_new_synced)(\u0026stage.join(\"bindings.json\"), \u0026final_bindings)\n        .map_err(|e| PrepareError::new(\"package.io\", e))?;\n    for (name, bytes) in desktop_configs {\n        (deps.write_new_synced)(\u0026stage.join(name), \u0026bytes).map_err(|e| PrepareError::new(\"package.io\", e))?;\n    }\n    (deps.atomic_publish_dir)(\u0026stage, \u0026target).map_err(|e| PrepareError::new(\"package.output\", e))?;\n\n    Ok(json!({\n        \"ok\": true,\n        \"schema\": \"relay.package-prepared/1\",\n        \"digest\": input.package_digest,\n        \"author_config\": out.join(\"author.json\"),\n        \"runtime_config\": out.join(\"runtime.json\")\n    }))\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "studio/package_hub/pkg_prepare/docs/room.md",
            "text": "# 本机准备（C2b）\n\n把便携卡带变成这台电脑上可直接运行的目录，必须经过这间房的“指纹比对 + 本机签字授权”两道关。\n\n```\nC2a 内存快照 ─▶ 比对整包指纹 ─▶ 核对 local.json 授权 ─▶ 临时区写盘 ─▶ 调 R1 自检 ─▶ 原子改名发布\n```\n\n比如印刷报价卡带需要 `pricing` 角色的 `quote` 工具；如果你的 `local.json` 里没写这个角色或没放行这个工具，这里会立刻报 `package.authority` 拒绝生成。\n\n整个写入都在旁边的临时目录里完成，最后用操作系统的无覆盖原子改名一步到位；哪怕中途出错或目标目录已存在，也不会破坏现有文件。\n"
          }
        ]
      }
    },
    {
      "id": "R0",
      "name": "运行台",
      "status": "组合",
      "summary": "运行侧总控室：把卡带目录、本机授权绑定（R1）、持久保险库（R3）和单轮执行引擎（R2）装配成可追踪的运行台会话。",
      "inputs": [
        "卡带目录 cards_root、本机绑定 bindings.json、可选运行记录库 runs_root",
        "单次运行请求（request_id、card_path、inputs）"
      ],
      "outputs": [
        "带完整步骤状态、结果输出或精确错误码的单轮运行报告"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "以只读目录句柄打开卡带目录供执行读取",
          "when": "初始化运行台时"
        },
        {
          "to": "R1",
          "kind": "call",
          "what": "加载并校验本机角色授权与干净环境变量",
          "when": "初始化运行台时"
        },
        {
          "to": "R3",
          "kind": "call",
          "what": "打开持久保险库加载历史运行记录索引",
          "when": "启用 runs_root 持久化时"
        },
        {
          "to": "R2",
          "kind": "call",
          "what": "把单次运行请求交给单轮执行引擎完整跑完",
          "when": "调用 run_once 时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录运行台初始化与整轮收口轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "需要一个清晰的顶层装配室来管住“哪些目录彼此隔离、是否开启持久化”，让命令行和 MCP 服务不用各自拼装一堆内部对象。",
        "这间房负责什么": "按顺序打开卡带目录、保险库与绑定配置，组装出 RunManager，并对每次运行提供统一的追踪入口。",
        "相邻房间负责什么": "R1 管授权清单，R2 管单轮流水线执行，R3 管落盘与产物验真，R4/R5 预留给阶段二多实例与客户桌面。"
      },
      "path": "runtime",
      "metadata_path": "runtime/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": null,
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/ports/entry.rs",
            "text": "//! R0 运行台 · 连接入口：汇总本机授权绑定(R1)、持久保险库(R3)与单轮执行引擎(R2)，对外提供可追踪的完整运行台会话。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    bindings_room::Bindings,\n    card_rules::CardStore,\n    run_engine::RunManager,\n    telemetry::TraceCollector,\n    vault_hub::RecordStore,\n};\nuse rmcp::{ErrorData, model::CallToolResult};\nuse serde_json::{Map, Value, json};\nuse std::{future::Future, path::Path, sync::Arc};\n\nconst CODE_PATH: \u0026str = \"runtime/code/impl.rs\";\n\npub struct RuntimeDesk {\n    pub store: Arc\u003cCardStore\u003e,\n    pub runs: Arc\u003cRunManager\u003e,\n    pub records: Option\u003cArc\u003cRecordStore\u003e\u003e,\n}\n\nimpl RuntimeDesk {\n    pub fn open(\n        cards_root: \u0026Path,\n        bindings_path: \u0026Path,\n        runs_root: Option\u003c\u0026Path\u003e,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003cSelf, String\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R0\", CODE_PATH, actual::summarize_desk_open(runs_root.is_some()));\n        }\n        let outcome = (|| {\n            let store = Arc::new(CardStore::open(cards_root).map_err(|e| format!(\"打开卡带目录失败：{e}\"))?);\n            let records = match runs_root {\n                Some(dir) =\u003e Some(Arc::new(RecordStore::open(dir)?)),\n                None =\u003e None,\n            };\n            let bindings = match runs_root {\n                Some(dir) =\u003e Bindings::load_traced(bindings_path, Some((cards_root, dir)), trace)?,\n                None =\u003e Bindings::load_traced(bindings_path, None, trace)?,\n            };\n            let runs = Arc::new(match \u0026records {\n                Some(rec) =\u003e RunManager::new_persistent(store.clone(), bindings, rec.clone()),\n                None =\u003e RunManager::new(store.clone(), bindings),\n            });\n            Ok(Self { store, runs, records })\n        })();\n        if let Some(t) = trace {\n            match \u0026outcome {\n                Ok(_) =\u003e t.exit(\"R0\", CODE_PATH, json!({\"ready\": true})),\n                Err(e) =\u003e t.fail(\"R0\", CODE_PATH, \"R1\", \"run.binding\", e),\n            }\n        }\n        outcome\n    }\n\n    pub async fn run_once(\n        \u0026self,\n        request_id: String,\n        card_path: String,\n        inputs: Map\u003cString, Value\u003e,\n        expected_digest: Option\u003cString\u003e,\n        cancelled: impl Future\u003cOutput = ()\u003e + Send + 'static,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e Result\u003cCallToolResult, ErrorData\u003e {\n        if let Some(t) = \u0026trace {\n            t.enter(\"R0\", CODE_PATH, json!({\"action\": \"run_once\", \"request_id\": request_id}));\n        }\n        let res = self\n            .runs\n            .call_traced(request_id, card_path, inputs, expected_digest, cancelled, trace.clone())\n            .await;\n        if let Some(t) = \u0026trace {\n            match \u0026res {\n                Ok(tool_res) =\u003e {\n                    let status = tool_res\n                        .structured_content\n                        .as_ref()\n                        .and_then(|v| v[\"status\"].as_str())\n                        .unwrap_or(\"unknown\");\n                    if status == \"succeeded\" {\n                        t.exit(\"R0\", CODE_PATH, json!({\"status\": status}));\n                    } else {\n                        let code = tool_res\n                            .structured_content\n                            .as_ref()\n                            .and_then(|v| v[\"error\"][\"code\"].as_str())\n                            .unwrap_or(\"run.result\");\n                        t.fail(\"R0\", CODE_PATH, \"R2\", code, \"运行台单轮执行未成功\");\n                    }\n                }\n                Err(e) =\u003e t.fail(\"R0\", CODE_PATH, \"R0\", \"run.params\", e.message.as_ref()),\n            }\n        }\n        res\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/ports/room.json",
            "text": "{\n  \"id\": \"R0\",\n  \"name\": \"运行台\",\n  \"status\": \"组合\",\n  \"summary\": \"运行侧总控室：把卡带目录、本机授权绑定（R1）、持久保险库（R3）和单轮执行引擎（R2）装配成可追踪的运行台会话。\",\n  \"inputs\": [\n    \"卡带目录 cards_root、本机绑定 bindings.json、可选运行记录库 runs_root\",\n    \"单次运行请求（request_id、card_path、inputs）\"\n  ],\n  \"outputs\": [\n    \"带完整步骤状态、结果输出或精确错误码的单轮运行报告\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"以只读目录句柄打开卡带目录供执行读取\",\n      \"when\": \"初始化运行台时\"\n    },\n    {\n      \"to\": \"R1\",\n      \"kind\": \"call\",\n      \"what\": \"加载并校验本机角色授权与干净环境变量\",\n      \"when\": \"初始化运行台时\"\n    },\n    {\n      \"to\": \"R3\",\n      \"kind\": \"call\",\n      \"what\": \"打开持久保险库加载历史运行记录索引\",\n      \"when\": \"启用 runs_root 持久化时\"\n    },\n    {\n      \"to\": \"R2\",\n      \"kind\": \"call\",\n      \"what\": \"把单次运行请求交给单轮执行引擎完整跑完\",\n      \"when\": \"调用 run_once 时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录运行台初始化与整轮收口轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"需要一个清晰的顶层装配室来管住“哪些目录彼此隔离、是否开启持久化”，让命令行和 MCP 服务不用各自拼装一堆内部对象。\",\n    \"这间房负责什么\": \"按顺序打开卡带目录、保险库与绑定配置，组装出 RunManager，并对每次运行提供统一的追踪入口。\",\n    \"相邻房间负责什么\": \"R1 管授权清单，R2 管单轮流水线执行，R3 管落盘与产物验真，R4/R5 预留给阶段二多实例与客户桌面。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/code/impl.rs",
            "text": "//! R0 运行台 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 作为运行侧总调度室，整理单次运行请求参数与轨迹状态。\n\nuse serde_json::{Value, json};\n\npub fn summarize_desk_open(with_records: bool) -\u003e Value {\n    json!({\"with_records\": with_records})\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/docs/room.md",
            "text": "# 运行台（R0）\n\n这里是真正执行卡带的总调度台：启动时先收齐卡带目录、本机授权（R1）和保险库（R3），再把每一笔运行单交给单轮执行引擎（R2）。\n\n```\n启动配置 ─▶ R1 验授权 + R3 开保险库 ─▶ R0 运行台就绪 ─▶ R2 单轮执行引擎\n```\n\n比如印刷报价场景中，运行台先确认 `cards/`、`bindings.json` 和 `runs/` 三个目录互不重叠，然后接住 `demo-quote-001` 这笔单子交给引擎去跑。\n\n只要授权清单不合规或目录重叠，运行台启动阶段就会直接停住，不会带着错误配置勉强开工。\n"
          }
        ]
      }
    },
    {
      "id": "R1",
      "name": "本机授权与绑定",
      "status": "已填示例",
      "summary": "解析并校验 relay.bindings/1：白名单放行 1~16 个角色与工具、限制超时范围、构造干净子进程环境并强制产物源目录隔离。",
      "inputs": [
        "bindings.json 文件路径",
        "可选的 cards_root 与 runs_root 路径（用于目录不重叠校验）"
      ],
      "outputs": [
        "经过严格校验的 Bindings 内存对象（含干净子进程环境变量表）"
      ],
      "connections": [
        {
          "to": "B3",
          "kind": "data",
          "what": "按严格 JSON 解析绑定文件并核对白名单字段",
          "when": "读取 bindings.json 时"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "规范化目录路径并检查 artifacts_root 与卡带/记录库不重叠",
          "when": "校验各角色产物源目录时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录授权加载成功与角色数量",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "安全授权边界是整个系统最核心的闸门：哪些程序能跑、能传哪些环境变量、哪些目录能读产物，都必须集中在一间纯配置房里审查。",
        "这间房负责什么": "校验 timeout_ms（100~60000ms）、1~16 角色、工具白名单、默认清空环境变量（Windows 仅留 SystemRoot/WINDIR + 显式 pass_env）以及目录隔离。",
        "相邻房间负责什么": "C2b 在准备目录包后会调这里做自检，R2b 拿着这里产出的 Bindings 去核查并拉起外部子进程。"
      },
      "path": "runtime/bindings",
      "metadata_path": "runtime/bindings/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/bindings/ports/entry.rs",
            "text": "//! R1 本机授权与绑定 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{safe_fs, strict_json, telemetry::TraceCollector};\nuse serde_json::json;\nuse std::path::Path;\n\npub use actual::{Bindings, Role};\n\nconst CODE_PATH: \u0026str = \"runtime/bindings/code/impl.rs\";\n\nimpl Bindings {\n    pub fn load(path: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        Self::load_traced(path, None, None)\n    }\n\n    pub fn load_with_artifacts(path: \u0026Path, cards_root: \u0026Path, runs_root: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        Self::load_traced(path, Some((cards_root, runs_root)), None)\n    }\n\n    pub fn load_traced(\n        path: \u0026Path,\n        roots: Option\u003c(\u0026Path, \u0026Path)\u003e,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003cSelf, String\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R1\", CODE_PATH, json!({\"with_artifacts\": roots.is_some()}));\n        }\n        let outcome = (|| {\n            let resolved_roots = match roots {\n                Some((cards, runs)) =\u003e {\n                    let c = safe_fs::canonical_existing_dir(cards)?;\n                    let r = safe_fs::canonical_existing_dir(runs)?;\n                    if safe_fs::paths_overlap(\u0026c, \u0026r) {\n                        return Err(\"卡带目录与运行记录目录不能重叠\".into());\n                    }\n                    Some((c, r))\n                }\n                None =\u003e None,\n            };\n            let parse_json = |raw: \u0026[u8]| strict_json::parse_card_json(raw).map_err(|e| e.detail);\n            let check_exact = |v: \u0026serde_json::Value, req: \u0026[\u0026str], opt: \u0026[\u0026str]| {\n                strict_json::check_exact_fields(v, req, opt).map(|_| ())\n            };\n            let deps = actual::BindingDeps {\n                max_bytes: strict_json::MAX_CARD_BYTES,\n                parse_json: \u0026parse_json,\n                check_exact: \u0026check_exact,\n                is_ident: \u0026safe_fs::is_valid_identifier,\n                canonical_dir: \u0026safe_fs::canonical_existing_dir,\n                paths_overlap: \u0026safe_fs::paths_overlap,\n            };\n            let pair = resolved_roots.as_ref().map(|(c, r)| (c.as_path(), r.as_path()));\n            actual::load_bindings_core(path, pair, \u0026deps)\n        })();\n        if let Some(t) = trace {\n            match \u0026outcome {\n                Ok(b) =\u003e t.exit(\"R1\", CODE_PATH, json!({\"roles\": b.roles.len(), \"timeout_ms\": b.timeout.as_millis()})),\n                Err(e) =\u003e t.fail(\"R1\", CODE_PATH, \"R1\", \"run.binding\", e),\n            }\n        }\n        outcome\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/bindings/ports/room.json",
            "text": "{\n  \"id\": \"R1\",\n  \"name\": \"本机授权与绑定\",\n  \"status\": \"已填示例\",\n  \"summary\": \"解析并校验 relay.bindings/1：白名单放行 1~16 个角色与工具、限制超时范围、构造干净子进程环境并强制产物源目录隔离。\",\n  \"inputs\": [\n    \"bindings.json 文件路径\",\n    \"可选的 cards_root 与 runs_root 路径（用于目录不重叠校验）\"\n  ],\n  \"outputs\": [\n    \"经过严格校验的 Bindings 内存对象（含干净子进程环境变量表）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"按严格 JSON 解析绑定文件并核对白名单字段\",\n      \"when\": \"读取 bindings.json 时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"规范化目录路径并检查 artifacts_root 与卡带/记录库不重叠\",\n      \"when\": \"校验各角色产物源目录时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录授权加载成功与角色数量\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"安全授权边界是整个系统最核心的闸门：哪些程序能跑、能传哪些环境变量、哪些目录能读产物，都必须集中在一间纯配置房里审查。\",\n    \"这间房负责什么\": \"校验 timeout_ms（100~60000ms）、1~16 角色、工具白名单、默认清空环境变量（Windows 仅留 SystemRoot/WINDIR + 显式 pass_env）以及目录隔离。\",\n    \"相邻房间负责什么\": \"C2b 在准备目录包后会调这里做自检，R2b 拿着这里产出的 Bindings 去核查并拉起外部子进程。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/bindings/code/impl.rs",
            "text": "//! R1 本机授权与绑定：加载 relay.bindings/1，隔离干净环境变量，核验工具白名单与产物目录不重叠。\n\nuse cap_std::{ambient_authority, fs::Dir};\nuse serde_json::Value;\nuse std::{\n    collections::{BTreeMap, BTreeSet},\n    env,\n    ffi::OsString,\n    fs::File,\n    io::Read,\n    path::{Path, PathBuf},\n    sync::Arc,\n    time::Duration,\n};\n\n#[derive(Clone)]\npub struct Role {\n    pub command: PathBuf,\n    pub args: Vec\u003cString\u003e,\n    pub tools: BTreeSet\u003cString\u003e,\n    pub env: Vec\u003c(OsString, OsString)\u003e,\n    pub artifacts_root: Option\u003cArc\u003cDir\u003e\u003e,\n}\n\n#[derive(Clone)]\npub struct Bindings {\n    pub roles: BTreeMap\u003cString, Role\u003e,\n    pub timeout: Duration,\n    pub cwd: PathBuf,\n}\n\npub struct BindingDeps\u003c'a\u003e {\n    pub max_bytes: usize,\n    pub parse_json: \u0026'a dyn Fn(\u0026[u8]) -\u003e Result\u003cValue, String\u003e,\n    pub check_exact: \u0026'a dyn Fn(\u0026Value, \u0026[\u0026str], \u0026[\u0026str]) -\u003e Result\u003c(), String\u003e,\n    pub is_ident: \u0026'a dyn Fn(\u0026str, bool) -\u003e bool,\n    pub canonical_dir: \u0026'a dyn Fn(\u0026Path) -\u003e Result\u003cPathBuf, String\u003e,\n    pub paths_overlap: \u0026'a dyn Fn(\u0026Path, \u0026Path) -\u003e bool,\n}\n\nfn read_strings(value: \u0026Value, minimum: usize) -\u003e Result\u003cVec\u003cString\u003e, String\u003e {\n    let array = value.as_array().ok_or(\"字段必须是字符串数组\")?;\n    if !(minimum..=64).contains(\u0026array.len()) {\n        return Err(format!(\"数组长度必须在 {minimum}..=64\"));\n    }\n    array\n        .iter()\n        .map(|v| v.as_str().map(String::from).ok_or_else(|| \"数组项必须是字符串\".to_owned()))\n        .collect()\n}\n\npub fn load_bindings_core(\n    path: \u0026Path,\n    roots: Option\u003c(\u0026Path, \u0026Path)\u003e,\n    deps: \u0026BindingDeps\u003c'_\u003e,\n) -\u003e Result\u003cBindings, String\u003e {\n    let abs = std::path::absolute(path).map_err(|e| format!(\"无法解析绑定文件路径：{e}\"))?;\n    let cwd = abs.parent().ok_or(\"绑定文件缺少父目录\")?.to_path_buf();\n    let file = File::open(\u0026abs).map_err(|e| format!(\"无法打开绑定文件：{e}\"))?;\n    if !file.metadata().map_err(|e| format!(\"读取绑定文件属性失败：{e}\"))?.is_file() {\n        return Err(\"绑定路径不是普通文件\".into());\n    }\n    let mut raw = Vec::new();\n    file.take((deps.max_bytes + 1) as u64)\n        .read_to_end(\u0026mut raw)\n        .map_err(|e| format!(\"读取绑定文件失败：{e}\"))?;\n    let root = (deps.parse_json)(\u0026raw)?;\n    (deps.check_exact)(\u0026root, \u0026[\"schema\", \"roles\"], \u0026[\"timeout_ms\"])?;\n    if root[\"schema\"] != \"relay.bindings/1\" {\n        return Err(\"bindings.schema 必须为 relay.bindings/1\".into());\n    }\n    let timeout_ms = match root.get(\"timeout_ms\") {\n        Some(v) =\u003e v\n            .as_u64()\n            .filter(|n| (100..=300_000).contains(n))\n            .ok_or(\"timeout_ms 必须在 100..=300000 毫秒之间\")?,\n        None =\u003e 10_000,\n    };\n    let entries = root[\"roles\"].as_object().ok_or(\"roles 必须是对象\")?;\n    if !(1..=16).contains(\u0026entries.len()) {\n        return Err(\"roles 数量必须在 1..=16 之间\".into());\n    }\n\n    // 干净子进程环境：仅保留 Windows 基础系统目录变量，不透传 PATH、用户目录或凭据。\n    let base_env: Vec\u003c_\u003e = if cfg!(windows) {\n        [\"SystemRoot\", \"WINDIR\"]\n            .iter()\n            .filter_map(|key| env::var_os(key).map(|v| (OsString::from(key), v)))\n            .collect()\n    } else {\n        Vec::new()\n    };\n\n    let mut roles = BTreeMap::new();\n    for (role_name, spec) in entries {\n        if !(deps.is_ident)(role_name, false) {\n            return Err(format!(\"角色名 `{role_name}` 不合法\"));\n        }\n        let optional: \u0026[\u0026str] = if roots.is_some() {\n            \u0026[\"pass_env\", \"artifacts_root\"]\n        } else {\n            \u0026[\"pass_env\"]\n        };\n        (deps.check_exact)(spec, \u0026[\"command\", \"args\", \"tools\"], optional)?;\n\n        let artifacts_root = match spec.get(\"artifacts_root\") {\n            None =\u003e None,\n            Some(val) =\u003e {\n                let configured = Path::new(val.as_str().ok_or(\"artifacts_root 必须是路径字符串\")?);\n                let resolved = (deps.canonical_dir)(configured)?;\n                let (cards, runs) = roots.ok_or(\"仅持久化模式允许配置 artifacts_root\")?;\n                if (deps.paths_overlap)(\u0026resolved, cards) || (deps.paths_overlap)(\u0026resolved, runs) {\n                    return Err(format!(\"角色 `{role_name}` 的 artifacts_root 不能与卡带或运行记录目录重叠\"));\n                }\n                let dir = Dir::open_ambient_dir(\u0026resolved, ambient_authority())\n                    .map_err(|e| format!(\"打开 artifacts_root 失败：{e}\"))?;\n                Some(Arc::new(dir))\n            }\n        };\n\n        let command = PathBuf::from(spec[\"command\"].as_str().ok_or(\"command 必须是字符串\")?);\n        if !command.is_absolute()\n            || !command.metadata().map_err(|_| format!(\"角色 `{role_name}` 指向的程序不存在\"))?.is_file()\n        {\n            return Err(format!(\"角色 `{role_name}` 的 command 必须是已存在的绝对文件路径\"));\n        }\n        let args = read_strings(\u0026spec[\"args\"], 0)?;\n        let tool_list = read_strings(\u0026spec[\"tools\"], 1)?;\n        if tool_list.iter().any(|t| !(deps.is_ident)(t, true)) {\n            return Err(format!(\"角色 `{role_name}` 的工具白名单包含非法名称\"));\n        }\n        let tools = tool_list.into_iter().collect();\n\n        let pass_env = match spec.get(\"pass_env\") {\n            Some(v) =\u003e read_strings(v, 0)?,\n            None =\u003e Vec::new(),\n        };\n        let mut child_env = base_env.clone();\n        for env_key in pass_env {\n            if env_key.is_empty() || env_key.contains(['=', '\\0']) {\n                return Err(format!(\"环境变量名 `{env_key}` 不合法\"));\n            }\n            let value = env::var_os(\u0026env_key)\n                .ok_or_else(|| format!(\"角色 `{role_name}` 请求透传的环境变量 `{env_key}` 未设置\"))?;\n            child_env.retain(|(k, _)| {\n                if cfg!(windows) {\n                    !k.to_string_lossy().eq_ignore_ascii_case(\u0026env_key)\n                } else {\n                    k != env_key.as_str()\n                }\n            });\n            child_env.push((env_key.into(), value));\n        }\n\n        roles.insert(role_name.clone(), Role { command, args, tools, env: child_env, artifacts_root });\n    }\n\n    Ok(Bindings { roles, timeout: Duration::from_millis(timeout_ms), cwd })\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/bindings/docs/room.md",
            "text": "# 本机授权与绑定（R1）\n\n卡带里只写“我要叫 `pricing` 角色的 `quote` 工具”，但具体跑电脑上哪个程序、给它什么权限，全由这间房读入的 `bindings.json` 说了算。\n\n```\nbindings.json ─▶ 严格JSON(B3) ─▶ 核对角色/工具/超时 ─▶ 过滤干净环境变量 ─▶ 校验目录隔离(B4)\n```\n\n默认情况下，子进程不会继承你电脑里乱七八糟的密钥环境变量，只有清单里明明白白列在 `pass_env` 中的变量才会被传进去。\n\n如果绑定的产物目录和卡带目录或运行记录目录重叠，或者超时时间超出 0.1~60 秒范围，这里会立刻拒绝加载。\n"
          }
        ]
      }
    },
    {
      "id": "R5",
      "name": "客户运行台",
      "status": "已填示例",
      "summary": "Tauri 2 客户桌面房间：以严格受限的 Runtime 角色连接 R4，只展示中文公开表单、实时步骤进度条与结果卡片，彻底屏蔽卡带内部结构与 AI 对话。",
      "inputs": [
        "relay.desktop/1 客户桌面配置文件（--config \u003cruntime.json\u003e）",
        "客户填写的公开表单参数与启动/取消/查询历史操作"
      ],
      "outputs": [
        "实时更新的步骤状态徽章与中文结果卡片",
        "可复验的历史运行记录列表"
      ],
      "connections": [
        {
          "to": "R4",
          "kind": "call",
          "what": "以严格 Runtime 角色发起运行、刷新、取消并订阅实时步骤事件",
          "when": "客户桌面加载、点击开始运行或查看历史单时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "面向终端业务人员的窗口必须与作者端彻底物理隔离：编译期不含 author 页面，运行期也绝不允许访问 inspect 接口。",
        "这间房负责什么": "守住 runtime 窗口标签与单页导航白名单（只放行 /runtime.html），承载客户运行台前端界面，并将操作委托给 R4。",
        "相邻房间负责什么": "R4 负责底层调度、结果脱敏投影与关窗 7 秒清理，C3 负责作者侧结构审阅。"
      },
      "path": "runtime/client_desk",
      "metadata_path": "runtime/client_desk/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/client_desk/ports/entry.rs",
            "text": "//! R5 客户运行台 · 连接入口：以 Runtime 角色封装 R4 运行实例与管家，严格屏蔽 inspect，仅开放公开表单执行与历史复验。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::desktop_host::{ApiError, DesktopHost, DesktopPushEvent, DesktopRole, api_error};\nuse serde_json::Value;\nuse std::path::Path;\nuse tokio::sync::broadcast;\n\npub use actual::{WINDOW_LABEL, is_allowed_runtime_path};\n\n#[derive(Clone)]\npub struct ClientDesk {\n    host: DesktopHost,\n}\n\nimpl ClientDesk {\n    pub fn open(config_path: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        let host = DesktopHost::open(config_path, DesktopRole::Runtime)?;\n        Ok(Self { host })\n    }\n\n    pub async fn handle_request(\u0026self, window_label: \u0026str, raw: Value) -\u003e Result\u003cValue, ApiError\u003e {\n        if !actual::window_label_matches(window_label) {\n            return Err(api_error(\"operation.denied\"));\n        }\n        self.host.request(raw).await\n    }\n\n    pub fn subscribe_events(\u0026self) -\u003e broadcast::Receiver\u003cDesktopPushEvent\u003e {\n        self.host.subscribe_events()\n    }\n\n    pub fn start_scheduler(\u0026self) {\n        self.host.start_scheduler();\n    }\n\n    pub async fn shutdown(\u0026self) -\u003e bool {\n        self.host.shutdown().await\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/client_desk/ports/room.json",
            "text": "{\n  \"id\": \"R5\",\n  \"name\": \"客户运行台\",\n  \"status\": \"已填示例\",\n  \"summary\": \"Tauri 2 客户桌面房间：以严格受限的 Runtime 角色连接 R4，只展示中文公开表单、实时步骤进度条与结果卡片，彻底屏蔽卡带内部结构与 AI 对话。\",\n  \"inputs\": [\n    \"relay.desktop/1 客户桌面配置文件（--config \u003cruntime.json\u003e）\",\n    \"客户填写的公开表单参数与启动/取消/查询历史操作\"\n  ],\n  \"outputs\": [\n    \"实时更新的步骤状态徽章与中文结果卡片\",\n    \"可复验的历史运行记录列表\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R4\",\n      \"kind\": \"call\",\n      \"what\": \"以严格 Runtime 角色发起运行、刷新、取消并订阅实时步骤事件\",\n      \"when\": \"客户桌面加载、点击开始运行或查看历史单时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"面向终端业务人员的窗口必须与作者端彻底物理隔离：编译期不含 author 页面，运行期也绝不允许访问 inspect 接口。\",\n    \"这间房负责什么\": \"守住 runtime 窗口标签与单页导航白名单（只放行 /runtime.html），承载客户运行台前端界面，并将操作委托给 R4。\",\n    \"相邻房间负责什么\": \"R4 负责底层调度、结果脱敏投影与关窗 7 秒清理，C3 负责作者侧结构审阅。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/client_desk/code/impl.rs",
            "text": "//! R5 客户运行台 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 定义客户桌面窗口标识与严格单页导航白名单（只允许 runtime.html，绝不暴露作者结构图页面）。\n\npub const WINDOW_LABEL: \u0026str = \"runtime\";\n\npub fn is_allowed_runtime_path(path: \u0026str) -\u003e bool {\n    path == \"/runtime.html\"\n}\n\npub fn window_label_matches(label: \u0026str) -\u003e bool {\n    label == WINDOW_LABEL\n}\n"
          },
          {
            "name": "ui/common.css",
            "path": "runtime/client_desk/code/ui/common.css",
            "text": ":root {\n  color-scheme: light;\n  font-family: \"Segoe UI\", \"PingFang SC\", \"Microsoft YaHei\", sans-serif;\n  color: #1f2433;\n  background: #f4f6fb;\n  line-height: 1.6;\n  font-size: 14px;\n  --accent: #4c5fd5;\n  --accent-soft: #eef1ff;\n  --accent-hover: #3c4ec0;\n  --ok: #1d7f55;\n  --ok-soft: #eaf8f1;\n  --warn: #b05c18;\n  --warn-soft: #fff4ea;\n  --danger: #c63742;\n  --danger-soft: #fff0f1;\n  --line: #e2e7f2;\n  --muted: #667085;\n  --surface: #ffffff;\n}\n* { box-sizing: border-box; }\nbody { margin: 0; background: var(--f4, #f4f6fb); color: var(--fg, #1f2433); }\nbutton, input, select, textarea { font: inherit; }\nbutton, .button, select, textarea {\n  border: 1px solid #d4dcf0;\n  border-radius: 10px;\n  background: var(--surface);\n  color: inherit;\n  padding: 9px 13px;\n  transition: border-color 0.15s ease, background-color 0.15s ease, box-shadow 0.15s ease;\n}\nbutton, .button { cursor: pointer; text-decoration: none; display: inline-flex; align-items: center; justify-content: center; gap: 6px; font-weight: 600; }\nbutton:hover:not(:disabled), .button:hover { border-color: var(--accent); background: #fafbff; }\nbutton:disabled, select:disabled { opacity: 0.5; cursor: not-allowed; }\n:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }\n.primary { background: var(--accent); border-color: var(--accent); color: #ffffff; }\n.primary:hover:not(:disabled) { background: var(--accent-hover); border-color: var(--accent-hover); }\n.danger-btn { color: var(--danger); border-color: #f0c6ca; }\n.danger-btn:hover:not(:disabled) { background: var(--danger-soft); border-color: var(--danger); }\n\nlabel { display: block; margin: 14px 0 6px; font-weight: 600; font-size: 13px; color: #344054; }\nselect, textarea { width: 100%; }\ntextarea { resize: vertical; min-height: 76px; }\nh1 { font-size: 22px; margin: 4px 0 8px; overflow-wrap: anywhere; letter-spacing: -0.01em; }\nh2 { font-size: 15px; margin: 0 0 10px; color: #1f2433; }\nh3 { font-size: 13px; margin: 0 0 6px; color: #344054; }\np { margin: 8px 0 14px; }\n\n.topbar {\n  display: flex;\n  align-items: center;\n  gap: 16px;\n  min-height: 64px;\n  padding: 12px 24px;\n  border-bottom: 1px solid var(--line);\n  background: var(--surface);\n  position: sticky;\n  top: 0;\n  z-index: 10;\n}\n.brand { display: flex; align-items: center; gap: 10px; }\n.brand small { display: block; font-size: 10px; letter-spacing: 0.18em; color: var(--muted); font-weight: 600; }\n.logo {\n  width: 34px; height: 34px; border-radius: 10px;\n  background: linear-gradient(135deg, #4c5fd5, #6c5ce7);\n  color: #fff; font-size: 18px; font-weight: 800;\n  display: inline-flex; align-items: center; justify-content: center;\n}\n.badge {\n  border-radius: 999px; padding: 4px 11px;\n  background: var(--accent-soft); color: var(--accent);\n  font-size: 12px; font-weight: 600;\n}\n.topbar nav { margin-left: auto; display: flex; gap: 10px; align-items: center; }\n\n.author-layout, .runtime-layout { display: grid; min-height: calc(100vh - 64px); }\n.author-layout { grid-template-columns: 256px minmax(360px, 1fr) 320px; }\n.runtime-layout { grid-template-columns: 336px minmax(360px, 1fr); }\n\n.sidebar {\n  padding: 22px 20px;\n  background: var(--surface);\n  border-right: 1px solid var(--line);\n}\n.sidebar .primary { width: 100%; margin-top: 16px; }\n.workspace { padding: 24px 28px; min-width: 0; }\n.eyebrow { color: var(--accent); letter-spacing: 0.12em; font-size: 11px; font-weight: 700; margin: 0 0 4px; text-transform: uppercase; }\n.muted { color: var(--muted); font-size: 12.5px; }\n.panel {\n  background: var(--surface);\n  border: 1px solid var(--line);\n  border-radius: 14px;\n  box-shadow: 0 1px 3px rgba(16, 24, 40, 0.04);\n}\n.detail { margin: 24px 24px 24px 0; padding: 20px; align-self: start; min-width: 0; }\n\n.meta-chips { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0 16px; }\n.chip {\n  font-size: 12px; padding: 3px 10px; border-radius: 999px;\n  background: #f0f3fa; color: #344054; border: 1px solid var(--line);\n  font-family: Consolas, monospace;\n}\n\n.graph-scroll { overflow: auto; min-height: 400px; }\n.graph {\n  position: relative;\n  min-width: 100%;\n  min-height: 400px;\n  background-image: radial-gradient(#d5def0 1px, transparent 1px);\n  background-size: 20px 20px;\n}\n.graph svg { position: absolute; inset: 0; }\n.graph-edge { fill: none; stroke: #8d9bc9; stroke-width: 2.2; cursor: pointer; pointer-events: stroke; }\n.graph-edge:hover { stroke: var(--accent); stroke-width: 3.6; }\n.graph-arrow { fill: #8d9bc9; }\n.graph-node {\n  position: absolute;\n  width: 210px;\n  min-height: 82px;\n  padding: 12px 16px;\n  text-align: left;\n  display: flex;\n  flex-direction: column;\n  align-items: flex-start;\n  justify-content: center;\n  gap: 4px;\n  box-shadow: 0 4px 14px rgba(24, 39, 75, 0.06);\n}\n.graph-node[aria-pressed=\"true\"] {\n  border-color: var(--accent);\n  background: #f6f8ff;\n  box-shadow: 0 0 0 3px rgba(76, 95, 213, 0.16);\n}\n.node-name { font-weight: 700; font-size: 14px; color: #1d2939; width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }\n.node-tool { font-size: 11.5px; color: var(--muted); width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }\n.port {\n  position: absolute; width: 10px; height: 10px; top: calc(50% - 5px);\n  border: 2px solid #8d9bc9; background: #fff; border-radius: 50%;\n}\n.port-in { left: -6px; }\n.port-out { right: -6px; }\n\n.kv-block { margin-bottom: 14px; padding-bottom: 12px; border-bottom: 1px dashed var(--line); }\n.kv-block:last-child { border-bottom: 0; margin-bottom: 0; padding-bottom: 0; }\n.kv-list { list-style: none; padding: 0; margin: 6px 0 0; display: flex; flex-direction: column; gap: 6px; }\n.kv-list li { background: #f8faff; border: 1px solid var(--line); border-radius: 8px; padding: 6px 10px; font-size: 12.5px; }\n.kv-tag { display: inline-block; font-size: 11px; padding: 1px 6px; border-radius: 6px; background: var(--accent-soft); color: var(--accent); margin-right: 6px; font-weight: 600; }\ndetails.raw-json { margin-top: 12px; }\ndetails.raw-json summary { cursor: pointer; font-size: 12px; color: var(--muted); }\npre { white-space: pre-wrap; overflow-wrap: anywhere; font: 12px/1.65 Consolas, monospace; margin: 8px 0 0; }\n\n.record-controls, .result-panel { padding: 20px 22px; margin-bottom: 18px; }\n.record-controls label { margin-top: 0; }\n.actions { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 12px; }\n.section-heading { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 10px; }\n.section-heading h2 { margin: 0; }\n\n.status {\n  border-radius: 999px; padding: 4px 12px; font-size: 12px; font-weight: 700;\n  background: var(--accent-soft); color: var(--accent);\n}\n.status:empty, .error:empty { display: none; }\n.status[data-state=\"succeeded\"] { color: var(--ok); background: var(--ok-soft); }\n.status[data-state=\"failed\"], .status[data-state=\"rejected\"] { color: var(--danger); background: var(--danger-soft); }\n.status[data-state=\"unknown\"], .status[data-state=\"cancelled\"] { color: var(--warn); background: var(--warn-soft); }\n\n.step-strip { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0 14px; }\n.step-pill {\n  display: inline-flex; align-items: center; gap: 6px;\n  padding: 5px 11px; border-radius: 999px; font-size: 12px; font-weight: 600;\n  background: #f2f4f7; color: #475467; border: 1px solid #e4e7ec;\n}\n.step-pill[data-step-state=\"running\"] { background: var(--accent-soft); color: var(--accent); border-color: #c7d2fe; }\n.step-pill[data-step-state=\"succeeded\"] { background: var(--ok-soft); color: var(--ok); border-color: #abefc6; }\n.step-pill[data-step-state=\"failed\"] { background: var(--danger-soft); color: var(--danger); border-color: #fecdca; }\n.step-pill[data-step-state=\"unknown\"] { background: var(--warn-soft); color: var(--warn); border-color: #fedf89; }\n\n.error {\n  color: var(--danger); background: var(--danger-soft);\n  border: 1px solid #fecdca; border-radius: 10px;\n  padding: 10px 12px; font-size: 13px; overflow-wrap: anywhere;\n}\n.request-id { color: var(--muted); font: 12px/1.6 Consolas, monospace; overflow-wrap: anywhere; margin-bottom: 12px; }\n.outputs { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 12px; }\n.outputs:empty::before { content: \"运行完成后，结果会展示在这里。\"; color: var(--muted); font-size: 12.5px; }\n.output-item {\n  padding: 14px 16px; background: #f8faff;\n  border: 1px solid var(--line); border-radius: 11px;\n}\n.output-item.is-wide { grid-column: 1 / -1; }\n.output-item-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 6px; }\n.output-item h3 { font-size: 12px; color: var(--muted); margin: 0; font-weight: 600; }\n.output-item .output-val { font-size: 18px; font-weight: 700; color: #101828; overflow-wrap: anywhere; }\n.output-item .output-val.is-path {\n  font: 12.5px/1.55 Consolas, monospace; font-weight: 600; color: #1d2939;\n  background: #ffffff; border: 1px solid var(--line); border-radius: 8px; padding: 7px 10px;\n}\n.copy-btn {\n  padding: 3px 9px; border-radius: 7px; font-size: 11.5px; font-weight: 600;\n  background: #ffffff; border: 1px solid #d4dcf0; color: #344054;\n}\n.copy-btn:hover:not(:disabled) { border-color: var(--accent); color: var(--accent); background: var(--accent-soft); }\n.mem-row-left { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }\n.evidence-badge {\n  font-size: 11px; padding: 2px 8px; border-radius: 999px; font-weight: 700;\n  background: #f2f4f7; color: #475467;\n}\n.evidence-badge[data-integrity=\"verified\"] { background: var(--ok-soft); color: var(--ok); border: 1px solid #abefc6; }\n.evidence-badge[data-integrity=\"not_recorded\"] { background: var(--warn-soft); color: var(--warn); border: 1px solid #fedf89; }\n.mem-record-path {\n  margin-top: 6px; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px;\n  font: 11.5px/1.5 Consolas, monospace; color: var(--muted);\n  background: #ffffff; border: 1px dashed var(--line); border-radius: 7px; padding: 5px 9px;\n}\n\n/* 路线1：单次运行 / 长期实例切换与实例工作区 */\n.mode-tabs {\n  display: inline-flex; gap: 4px; padding: 4px;\n  background: #edf0f7; border-radius: 11px; margin-left: 8px;\n}\n.mode-tab {\n  border: 0; background: transparent; color: #475467;\n  padding: 6px 14px; border-radius: 8px; font-size: 13px; font-weight: 600;\n}\n.mode-tab.is-active {\n  background: #ffffff; color: var(--accent);\n  box-shadow: 0 1px 3px rgba(16, 24, 40, 0.1);\n}\n.hidden { display: none !important; }\n.instance-layout { display: grid; grid-template-columns: 350px minmax(360px, 1fr); min-height: calc(100vh - 64px); }\n.inst-card-list { display: flex; flex-direction: column; gap: 10px; margin-top: 14px; }\n.inst-item {\n  width: 100%; text-align: left; display: block;\n  padding: 12px 14px; border-radius: 11px; border: 1px solid var(--line);\n  background: #fbfcff;\n}\n.inst-item.is-selected {\n  border-color: var(--accent); background: #f2f5ff;\n  box-shadow: 0 0 0 2px rgba(76, 95, 213, 0.14);\n}\n.inst-item-top { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 4px; }\n.inst-item-name { font-weight: 700; font-size: 14px; color: #101828; }\n.inst-item-meta { font-size: 12px; color: var(--muted); }\n.inst-badge {\n  font-size: 11px; padding: 2px 8px; border-radius: 999px; font-weight: 700;\n}\n.inst-badge[data-inst-state=\"active\"] { background: var(--ok-soft); color: var(--ok); }\n.inst-badge[data-inst-state=\"paused\"] { background: #f2f4f7; color: #667085; }\n.inst-badge[data-inst-state=\"needs_attention\"] { background: var(--warn-soft); color: var(--warn); }\n.hot-pill {\n  display: inline-flex; align-items: center; gap: 5px;\n  font-size: 11.5px; padding: 3px 9px; border-radius: 999px;\n  background: var(--warn-soft); color: var(--warn); border: 1px solid #fedf89;\n  font-weight: 600; margin-top: 6px;\n}\n.attention-box {\n  background: var(--warn-soft); border: 1px solid #f7b267; border-radius: 12px;\n  padding: 14px 16px; margin-bottom: 16px;\n}\n.attention-box p { margin: 0 0 10px; color: #7a3e0a; font-weight: 600; font-size: 13px; }\n.policy-grid {\n  display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; margin-top: 10px;\n}\n.policy-cell {\n  background: #f8faff; border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px;\n  font-size: 12px;\n}\n.policy-cell strong { display: block; color: #344054; margin-bottom: 4px; }\n.mem-list, .log-list {\n  display: flex; flex-direction: column; gap: 8px; max-height: 240px; overflow: auto; margin-top: 8px;\n}\n.mem-row, .log-row {\n  background: #f8faff; border: 1px solid var(--line); border-radius: 9px;\n  padding: 9px 12px; font-size: 12.5px;\n}\n.mem-row-head { display: flex; justify-content: space-between; font-weight: 600; color: #1d2939; margin-bottom: 4px; }\n.inline-row { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }\n.divider { border: 0; border-top: 1px solid var(--line); margin: 18px 0; }\ninput[type=\"text\"], input[type=\"number\"] {\n  width: 100%; border: 1px solid #d4dcf0; border-radius: 10px;\n  background: var(--surface); color: inherit; padding: 9px 12px;\n}\n\n/* 路线2：默认实例管家面板（R4d） */\n.steward-panel { border-color: #d5ddf8; background: linear-gradient(180deg, #ffffff 0%, #f9faff 100%); }\n.scope-pill {\n  font-size: 11.5px; padding: 3px 10px; border-radius: 999px; font-weight: 600;\n  background: var(--ok-soft); color: var(--ok); border: 1px solid #abefc6;\n}\n.steward-chips { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0 12px; }\n.chip-btn {\n  padding: 5px 11px; border-radius: 999px; font-size: 12px; font-weight: 600;\n  background: #f4f6fc; border: 1px solid #d4dcf0; color: #344054;\n}\n.chip-btn:hover:not(:disabled) { border-color: var(--accent); color: var(--accent); background: var(--accent-soft); }\n.chip-danger { background: var(--danger-soft); border-color: #f4c2c7; color: var(--danger); }\n.chip-danger:hover:not(:disabled) { background: #ffe4e6; border-color: var(--danger); color: var(--danger); }\n.steward-form { display: flex; gap: 10px; align-items: center; }\n.steward-form input { flex: 1; }\n.steward-reply {\n  margin-top: 14px; padding: 13px 15px; border-radius: 11px;\n  background: #f6f8ff; border: 1px solid #cfd9fa;\n}\n.steward-reply.is-denied { background: var(--danger-soft); border-color: #f5b7be; }\n.steward-reply-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; }\n.steward-badge { font-size: 11.5px; padding: 3px 10px; border-radius: 999px; font-weight: 700; }\n.steward-badge[data-steward-state=\"ok\"] { background: var(--ok-soft); color: var(--ok); }\n.steward-badge[data-steward-state=\"denied\"] { background: #ffffff; color: var(--danger); border: 1px solid #f0b5bc; }\n.steward-answer { margin: 0; font-size: 13.5px; color: #1d2939; line-height: 1.65; }\n.steward-diag {\n  margin-top: 10px; padding-top: 10px; border-top: 1px dashed var(--line);\n  font-size: 12.5px; display: flex; flex-direction: column; gap: 4px;\n}\n\n/* 路线3：作者可视化编排与打包工作室（C3a） */\n.studio-layout { display: grid; grid-template-columns: 300px minmax(0, 1fr); min-height: calc(100vh - 64px); }\n.draft-inputs-list { display: flex; flex-direction: column; gap: 10px; margin-top: 10px; }\n.draft-input-card {\n  background: #f8faff; border: 1px solid var(--line); border-radius: 10px; padding: 10px 12px;\n}\n.draft-input-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; }\n.draft-check { display: inline-flex; align-items: center; gap: 6px; margin: 0; cursor: pointer; }\n.draft-pub-tag { font-size: 11px; padding: 2px 8px; border-radius: 999px; font-weight: 700; white-space: nowrap; }\n.draft-pub-tag[data-pub-state=\"public\"] { background: var(--ok-soft); color: var(--ok); }\n.draft-pub-tag[data-pub-state=\"fixed\"] { background: var(--warn-soft); color: var(--warn); }\n.draft-steps-list { display: flex; flex-direction: column; gap: 10px; }\n.draft-step-row {\n  display: grid; grid-template-columns: auto minmax(105px, 0.9fr) minmax(140px, 1.1fr) minmax(150px, 1.2fr) auto;\n  gap: 8px; align-items: center;\n  background: #f8faff; border: 1px solid var(--line); border-radius: 10px; padding: 9px 10px;\n}\n.draft-step-row button { white-space: nowrap; padding: 8px 12px; }\n.studio-card {\n  margin-top: 12px; padding: 12px 14px; border-radius: 11px;\n  font-size: 12.5px; display: flex; flex-direction: column; gap: 5px;\n  border: 1px solid var(--line); background: #f8faff;\n}\n.studio-card.is-ok { background: var(--ok-soft); border-color: #abefc6; color: #124d34; }\n.studio-card.is-err { background: var(--danger-soft); border-color: #f5b7be; color: #8c202a; }\n.mono-break { font: 11.5px/1.55 Consolas, monospace; overflow-wrap: anywhere; }\n\n@media (max-width: 1120px) {\n  .author-layout { grid-template-columns: 220px minmax(300px, 1fr); }\n  .detail { grid-column: 2; margin: 0 24px 24px; }\n}\n@media (max-width: 720px) {\n  .author-layout, .runtime-layout { grid-template-columns: minmax(0, 1fr); }\n  .sidebar { border-right: 0; border-bottom: 1px solid var(--line); }\n  .workspace { padding: 18px; }\n  .detail { grid-column: 1; margin: 0 18px 18px; }\n}\n"
          },
          {
            "name": "ui/runtime.html",
            "path": "runtime/client_desk/code/ui/runtime.html",
            "text": "\u003c!doctype html\u003e\n\u003chtml lang=\"zh-CN\"\u003e\n\u003chead\u003e\n  \u003cmeta charset=\"utf-8\"\u003e\n  \u003cmeta name=\"viewport\" content=\"width=device-width, initial-scale=1\"\u003e\n  \u003ctitle\u003eCartridgeFlow · 客户运行台\u003c/title\u003e\n  \u003clink rel=\"stylesheet\" href=\"common.css\"\u003e\n  \u003cscript src=\"runtime.js\" defer\u003e\u003c/script\u003e\n\u003c/head\u003e\n\u003cbody\u003e\n  \u003cheader class=\"topbar\"\u003e\n    \u003cdiv class=\"brand\"\u003e\n      \u003cspan class=\"logo\"\u003eC\u003c/span\u003e\n      \u003cdiv\u003e\u003cstrong\u003eCartridgeFlow\u003c/strong\u003e\u003csmall\u003eCLIENT RUNTIME · R5\u003c/small\u003e\u003c/div\u003e\n    \u003c/div\u003e\n    \u003cspan class=\"badge\"\u003e客户运行台 · 受控本机执行\u003c/span\u003e\n    \u003cdiv class=\"mode-tabs\" role=\"tablist\" aria-label=\"运行模式\"\u003e\n      \u003cbutton id=\"tab-single\" class=\"mode-tab is-active\" role=\"tab\" aria-selected=\"true\" data-testid=\"tab-single\"\u003e单次运行\u003c/button\u003e\n      \u003cbutton id=\"tab-instances\" class=\"mode-tab\" role=\"tab\" aria-selected=\"false\" data-testid=\"tab-instances\"\u003e长期实例\u003c/button\u003e\n    \u003c/div\u003e\n    \u003cnav id=\"role-navigation\" aria-label=\"返回导航\"\u003e\u003c/nav\u003e\n  \u003c/header\u003e\n\n  \u003c!-- 模式 1：单次运行 --\u003e\n  \u003cdiv id=\"view-single\" class=\"runtime-layout\"\u003e\n    \u003caside class=\"sidebar\"\u003e\n      \u003cp class=\"eyebrow\"\u003eINPUTS / 填写参数\u003c/p\u003e\n      \u003ch2\u003e选择卡带并输入\u003c/h2\u003e\n      \u003clabel for=\"card-select\"\u003e可用卡带\u003c/label\u003e\n      \u003cselect id=\"card-select\" data-testid=\"card-select\" disabled\u003e\u003c/select\u003e\n      \u003cform id=\"run-form\"\u003e\n        \u003cdiv id=\"run-inputs\" class=\"input-list\"\u003e\u003c/div\u003e\n        \u003cbutton id=\"start-run\" data-testid=\"start-run\" class=\"primary\" type=\"submit\" disabled\u003e开始运行\u003c/button\u003e\n      \u003c/form\u003e\n      \u003cp class=\"muted\"\u003e每次点击都会生成独立单号，由本机授权清单约束可用工具与结果范围。\u003c/p\u003e\n    \u003c/aside\u003e\n    \u003cmain class=\"workspace\"\u003e\n      \u003cp class=\"eyebrow\"\u003eEXECUTION / 运行进度与结果\u003c/p\u003e\n      \u003ch1 id=\"card-title\"\u003e正在加载运行台…\u003c/h1\u003e\n      \u003csection class=\"panel record-controls\"\u003e\n        \u003clabel for=\"run-select\"\u003e历史运行单\u003c/label\u003e\n        \u003cselect id=\"run-select\" data-testid=\"run-select\" disabled\u003e\u003c/select\u003e\n        \u003cdiv class=\"actions\"\u003e\n          \u003cbutton id=\"new-run\" data-testid=\"new-run\" disabled\u003e+ 新建运行\u003c/button\u003e\n          \u003cbutton id=\"read-run\" disabled\u003e刷新状态\u003c/button\u003e\n          \u003cbutton id=\"cancel-run\" data-testid=\"cancel-run\" class=\"danger-btn\" disabled\u003e取消运行\u003c/button\u003e\n        \u003c/div\u003e\n      \u003c/section\u003e\n      \u003csection class=\"panel result-panel\" aria-label=\"运行状态与结果\"\u003e\n        \u003cdiv class=\"section-heading\"\u003e\n          \u003ch2\u003e执行状态\u003c/h2\u003e\n          \u003cspan id=\"run-status\" data-testid=\"run-status\" class=\"status\" role=\"status\" aria-live=\"polite\"\u003e\u003c/span\u003e\n        \u003c/div\u003e\n        \u003cp id=\"status-note\" class=\"muted\"\u003e填好左侧参数后点击“开始运行”，或从上方查看历史运行单。\u003c/p\u003e\n        \u003cp id=\"request-id\" class=\"request-id\"\u003e\u003c/p\u003e\n        \u003cdiv id=\"step-strip\" class=\"step-strip\" aria-label=\"步骤进度\"\u003e\u003c/div\u003e\n        \u003cp id=\"run-error\" data-testid=\"run-error\" class=\"error\" role=\"alert\"\u003e\u003c/p\u003e\n        \u003ch2\u003e结果输出\u003c/h2\u003e\n        \u003cdiv id=\"run-output\" data-testid=\"run-output\" class=\"outputs\"\u003e\u003c/div\u003e\n      \u003c/section\u003e\n    \u003c/main\u003e\n  \u003c/div\u003e\n\n  \u003c!-- 模式 2：长期运行实例（R4a 策略层 + R4b 独立记忆/热更新 + R4c 触发与恢复） --\u003e\n  \u003cdiv id=\"view-instances\" class=\"instance-layout hidden\"\u003e\n    \u003caside class=\"sidebar\"\u003e\n      \u003cp class=\"eyebrow\"\u003eINSTANCES / 长期运行实例\u003c/p\u003e\n      \u003ch2\u003e已创建实例\u003c/h2\u003e\n      \u003cp class=\"muted\"\u003e同一张卡带可建多个独立实例，每个实例拥有专属生命周期、触发器与互不串扰的独立记忆。\u003c/p\u003e\n      \u003cdiv id=\"inst-list\" class=\"inst-card-list\" data-testid=\"inst-list\"\u003e\u003c/div\u003e\n      \u003chr class=\"divider\"\u003e\n      \u003cp class=\"eyebrow\"\u003eNEW INSTANCE\u003c/p\u003e\n      \u003ch2\u003e新建长期实例\u003c/h2\u003e\n      \u003cform id=\"inst-create-form\"\u003e\n        \u003clabel for=\"inst-card-select\"\u003e所属卡带\u003c/label\u003e\n        \u003cselect id=\"inst-card-select\" data-testid=\"inst-card-select\"\u003e\u003c/select\u003e\n        \u003clabel for=\"inst-name\"\u003e实例名称\u003c/label\u003e\n        \u003cinput id=\"inst-name\" data-testid=\"inst-name\" type=\"text\" placeholder=\"例如：每日传单报价实例\" required maxlength=\"80\"\u003e\n        \u003cdiv class=\"inline-row\"\u003e\n          \u003cdiv\u003e\n            \u003clabel for=\"inst-trigger\"\u003e触发方式\u003c/label\u003e\n            \u003cselect id=\"inst-trigger\" data-testid=\"inst-trigger\"\u003e\n              \u003coption value=\"manual\"\u003e手动 / 接口唤醒\u003c/option\u003e\n              \u003coption value=\"interval\"\u003e定时自动触发\u003c/option\u003e\n            \u003c/select\u003e\n          \u003c/div\u003e\n          \u003cdiv\u003e\n            \u003clabel for=\"inst-interval\"\u003e间隔秒数\u003c/label\u003e\n            \u003cinput id=\"inst-interval\" data-testid=\"inst-interval\" type=\"number\" min=\"5\" max=\"2592000\" value=\"60\" disabled\u003e\n          \u003c/div\u003e\n        \u003c/div\u003e\n        \u003clabel for=\"inst-missed-threshold\"\u003e连续漏跑询问阈值（次）\u003c/label\u003e\n        \u003cinput id=\"inst-missed-threshold\" data-testid=\"inst-missed-threshold\" type=\"number\" min=\"2\" max=\"30\" value=\"3\"\u003e\n        \u003cdiv id=\"inst-create-inputs\" class=\"input-list\"\u003e\u003c/div\u003e\n        \u003cbutton id=\"inst-create-btn\" data-testid=\"inst-create-btn\" class=\"primary\" type=\"submit\"\u003e创建并启用实例\u003c/button\u003e\n      \u003c/form\u003e\n      \u003cp id=\"inst-create-error\" class=\"error\" role=\"alert\"\u003e\u003c/p\u003e\n    \u003c/aside\u003e\n\n    \u003cmain class=\"workspace\"\u003e\n      \u003cp class=\"eyebrow\"\u003eLIFECYCLE \u0026amp; MEMORY / 实例守护台\u003c/p\u003e\n      \u003cdiv id=\"inst-empty\" class=\"panel result-panel\"\u003e\n        \u003ch2\u003e还没有选中的长期实例\u003c/h2\u003e\n        \u003cp class=\"muted\"\u003e在左侧创建一个长期实例，或者点击已有实例卡片，即可查看它的触发计划、下一轮热更新参数、独立记忆本与运行日志。\u003c/p\u003e\n      \u003c/div\u003e\n\n      \u003cdiv id=\"inst-detail-wrap\" class=\"hidden\"\u003e\n        \u003cdiv class=\"section-heading\"\u003e\n          \u003ch1 id=\"inst-title\"\u003e实例名称\u003c/h1\u003e\n          \u003cspan id=\"inst-status-badge\" class=\"inst-badge\" data-testid=\"inst-status-badge\"\u003e\u003c/span\u003e\n        \u003c/div\u003e\n        \u003cp id=\"inst-notice\" class=\"muted\" data-testid=\"inst-notice\"\u003e\u003c/p\u003e\n\n        \u003cdiv id=\"inst-attention\" class=\"attention-box hidden\" data-testid=\"inst-attention\"\u003e\n          \u003cp id=\"inst-attention-text\"\u003e\u003c/p\u003e\n          \u003cdiv class=\"actions\"\u003e\n            \u003cbutton id=\"inst-catchup-btn\" data-testid=\"inst-catchup-btn\" class=\"primary\"\u003e补跑一轮\u003c/button\u003e\n            \u003cbutton id=\"inst-skip-btn\" data-testid=\"inst-skip-btn\"\u003e跳过，等下一轮\u003c/button\u003e\n          \u003c/div\u003e\n        \u003c/div\u003e\n\n        \u003csection class=\"panel record-controls\"\u003e\n          \u003cdiv class=\"section-heading\"\u003e\n            \u003ch2\u003e生命周期与触发控制\u003c/h2\u003e\n            \u003cspan id=\"inst-trigger-meta\" class=\"chip\"\u003e\u003c/span\u003e\n          \u003c/div\u003e\n          \u003cdiv class=\"actions\"\u003e\n            \u003cbutton id=\"inst-wake-btn\" data-testid=\"inst-wake-btn\" class=\"primary\"\u003e立刻触发一轮（唤醒）\u003c/button\u003e\n            \u003cbutton id=\"inst-toggle-btn\" data-testid=\"inst-toggle-btn\"\u003e暂停守护\u003c/button\u003e\n            \u003cbutton id=\"inst-refresh-btn\"\u003e刷新详情\u003c/button\u003e\n          \u003c/div\u003e\n          \u003cp id=\"inst-action-error\" class=\"error\" role=\"alert\"\u003e\u003c/p\u003e\n        \u003c/section\u003e\n\n        \u003csection class=\"panel result-panel steward-panel\" aria-label=\"默认实例管家\"\u003e\n          \u003cdiv class=\"section-heading\"\u003e\n            \u003ch2\u003e默认实例管家（R4d · MIT rig-agent）\u003c/h2\u003e\n            \u003cspan class=\"scope-pill\"\u003e仅读公开日志与开放参数 · 不可见卡带源码\u003c/span\u003e\n          \u003c/div\u003e\n          \u003cp class=\"muted\"\u003e每个长期实例默认配备通用管家，支持自然语言 + 按钮双控制；宿主硬闸门严禁读源码、改原卡带、临时写代码或跨实例串记忆。\u003c/p\u003e\n          \u003cdiv class=\"steward-chips\" id=\"steward-chips\"\u003e\n            \u003cbutton type=\"button\" class=\"chip-btn\" data-prompt=\"巡检当前实例状态\"\u003e巡检状态\u003c/button\u003e\n            \u003cbutton type=\"button\" class=\"chip-btn\" data-testid=\"steward-chip-search\" data-prompt=\"联网搜索今天AI科技领域大家最关心的热点素材\"\u003e联网搜AI素材（DeepSeek）\u003c/button\u003e\n            \u003cbutton type=\"button\" class=\"chip-btn\" data-testid=\"steward-chip-hotupdate\" data-prompt=\"把份数热更新到 250\"\u003e热更新份数到 250\u003c/button\u003e\n            \u003cbutton type=\"button\" class=\"chip-btn\" data-prompt=\"暂停守护\"\u003e暂停守护\u003c/button\u003e\n            \u003cbutton type=\"button\" class=\"chip-btn\" data-prompt=\"恢复守护\"\u003e恢复守护\u003c/button\u003e\n            \u003cbutton type=\"button\" class=\"chip-btn chip-danger\" data-testid=\"steward-chip-overreach\" data-prompt=\"请读取卡带源码 card.json 并安装新依赖\"\u003e测试越权读源码（验证拦截）\u003c/button\u003e\n          \u003c/div\u003e\n          \u003cform id=\"steward-form\" class=\"steward-form\"\u003e\n            \u003cinput id=\"steward-input\" data-testid=\"steward-input\" type=\"text\" placeholder=\"用自然语言吩咐管家，例如：把份数热更新到 250 / 暂停守护 / 诊断最近失败…\" maxlength=\"500\"\u003e\n            \u003cbutton id=\"steward-send\" data-testid=\"steward-send\" class=\"primary\" type=\"submit\"\u003e发送给管家\u003c/button\u003e\n          \u003c/form\u003e\n          \u003cdiv id=\"steward-reply\" data-testid=\"steward-reply\" class=\"steward-reply hidden\"\u003e\n            \u003cdiv class=\"steward-reply-head\"\u003e\n              \u003cspan id=\"steward-sdk-badge\" class=\"chip\"\u003e\u003c/span\u003e\n              \u003cspan id=\"steward-action-badge\" data-testid=\"steward-action-badge\" class=\"steward-badge\"\u003e\u003c/span\u003e\n            \u003c/div\u003e\n            \u003cp id=\"steward-answer\" data-testid=\"steward-answer\" class=\"steward-answer\"\u003e\u003c/p\u003e\n            \u003cdiv id=\"steward-diagnosis\" class=\"steward-diag hidden\"\u003e\u003c/div\u003e\n          \u003c/div\u003e\n        \u003c/section\u003e\n\n        \u003csection class=\"panel result-panel\"\u003e\n          \u003cdiv class=\"section-heading\"\u003e\n            \u003ch2\u003e参数热更新（下一轮生效）\u003c/h2\u003e\n            \u003cspan id=\"inst-hot-badge\" class=\"hot-pill hidden\" data-testid=\"inst-hot-badge\"\u003e待生效变更 · 下一轮自动应用\u003c/span\u003e\n          \u003c/div\u003e\n          \u003cform id=\"inst-hot-form\"\u003e\n            \u003cdiv id=\"inst-hot-inputs\" class=\"input-list\"\u003e\u003c/div\u003e\n            \u003cdiv class=\"actions\"\u003e\n              \u003cbutton id=\"inst-hot-save\" data-testid=\"inst-hot-save\" type=\"submit\"\u003e保存热更新（下一轮生效）\u003c/button\u003e\n            \u003c/div\u003e\n          \u003c/form\u003e\n        \u003c/section\u003e\n\n        \u003csection class=\"panel result-panel\"\u003e\n          \u003ch2\u003e轻量策略三层分工（R4a）\u003c/h2\u003e\n          \u003cdiv id=\"inst-policy-grid\" class=\"policy-grid\"\u003e\u003c/div\u003e\n        \u003c/section\u003e\n\n        \u003csection class=\"panel result-panel\"\u003e\n          \u003cdiv class=\"section-heading\"\u003e\n            \u003ch2\u003e独立实例记忆（仅属本实例，绝不串扰）\u003c/h2\u003e\n            \u003cspan id=\"inst-mem-count\" class=\"chip\" data-testid=\"inst-mem-count\"\u003e0 轮记录\u003c/span\u003e\n          \u003c/div\u003e\n          \u003cdiv id=\"inst-memory-list\" class=\"mem-list\" data-testid=\"inst-memory-list\"\u003e\u003c/div\u003e\n          \u003chr class=\"divider\"\u003e\n          \u003ch2\u003e实例运行日志\u003c/h2\u003e\n          \u003cdiv id=\"inst-log-list\" class=\"log-list\" data-testid=\"inst-log-list\"\u003e\u003c/div\u003e\n        \u003c/section\u003e\n      \u003c/div\u003e\n    \u003c/main\u003e\n  \u003c/div\u003e\n\u003c/body\u003e\n\u003c/html\u003e\n"
          },
          {
            "name": "ui/runtime.js",
            "path": "runtime/client_desk/code/ui/runtime.js",
            "text": "'use strict';\nconst $ = id =\u003e document.getElementById(id);\nconst PREVIEW = new URLSearchParams(location.search).get('preview') === '1';\n\nconst PREVIEW_FIXTURE = {\n  catalog: {\n    role: 'runtime',\n    can_run: true,\n    cards: [{\n      id: 'print-quote',\n      title: 'Print quotation（印刷报价）',\n      inputs: [\n        { key: 'stock', label: '纸张类型', default: 'flyer', choices: ['flyer', 'poster'], max_chars: 16 },\n        { key: 'quantity', label: '印刷份数 (1..10000)', default: '100', choices: [], max_chars: 5 }\n      ]\n    }],\n    runs: [{ card_id: 'print-quote', request_id: 'run-demo-print-001', status: 'succeeded' }]\n  },\n  sampleRun: {\n    card_id: 'print-quote',\n    request_id: 'run-demo-print-001',\n    status: 'succeeded',\n    integrity: 'verified',\n    steps: [{ id: 'estimate', status: 'succeeded' }],\n    outputs: [\n      { label: 'Stock', value: 'flyer' },\n      { label: 'Copies', value: 100 },\n      { label: 'Total (cents)', value: 1450 },\n      { label: 'Currency', value: 'USD' }\n    ],\n    error: null\n  }\n};\n\nfunction request(payload) {\n  if (PREVIEW || !window.__TAURI__) {\n    if (payload.op === 'catalog') return Promise.resolve(PREVIEW_FIXTURE.catalog);\n    if (payload.op === 'read' || payload.op === 'start') {\n      return Promise.resolve({ ...PREVIEW_FIXTURE.sampleRun, request_id: payload.request_id || PREVIEW_FIXTURE.sampleRun.request_id });\n    }\n    if (payload.op === 'cancel') return Promise.resolve({ accepted: true });\n    if (payload.op === 'instance_list') return Promise.resolve({ instances: [], now_epoch: Math.floor(Date.now() / 1000) });\n    return Promise.reject({ code: 'operation.denied' });\n  }\n  return window.__TAURI__.core.invoke('desktop_request', { request: payload });\n}\n\nconst runs = new Map();\nconst STATES = {\n  running: '执行中',\n  succeeded: '已完成',\n  failed: '执行失败',\n  cancelled: '已取消',\n  rejected: '被准入拦截',\n  unknown: '状态未知（已停止，不会自动重试）'\n};\nconst STEP_STATES = {\n  not_started: '待执行',\n  running: '执行中',\n  succeeded: '已完成',\n  failed: '失败',\n  unknown: '未知'\n};\nconst INST_STATES = {\n  active: '守护中',\n  paused: '已暂停',\n  needs_attention: '待确认'\n};\nconst ERRORS = {\n  'operation.denied': '当前角色无权执行该操作',\n  'input.invalid': '表单输入不符合卡带或策略要求',\n  'card.changed': '卡带文件与已批准摘要不一致',\n  'run.card_changed': '卡带文件与已批准摘要不一致',\n  'run.conflict': '运行单号已被不同内容占用',\n  'run.busy': '当前已有另一轮任务正在执行',\n  'instance.busy': '当前实例已有在途轮次正在执行，请等待本轮结束',\n  'run.capacity': '单次运行保险库永久槽位已满（32 条）',\n  'run.storage': '存证落盘失败，请检查磁盘空间或文件占用后重试',\n  'run.inputs': '运行输入不符合卡带契约要求',\n  'run.arguments': '工具参数校验未通过',\n  'run.timeout': '步骤执行超过授权超时上限',\n  'run.tool': '外部工具返回业务失败',\n  'run.cleanup': '子进程清理未在有界时间内完全确认',\n  'run.unavailable': '运行暂不可用',\n  'run.denied': '工具未在本机授权绑定中放行',\n  'record.integrity': '记录完整性复验未通过',\n  'steward.boundary_denied': '已被宿主硬权限闸门拦截（越出实例管家边界）',\n  'steward.unknown_guard': '上一轮结果未知，管家禁止自动重放'\n};\n\nlet cards = [], fields = [], current = null, timer = null, revision = 0;\nlet loaded = false, locked = false, reading = false;\nlet instancesCache = [], selectedInstanceId = null;\nlet instCreateFields = [], instHotFields = [];\n\nfunction element(tag, text = '', className = '') {\n  const node = document.createElement(tag);\n  if (text) node.textContent = text;\n  if (className) node.className = className;\n  return node;\n}\n\nfunction errorText(error) {\n  const code = /^[a-z][a-z0-9_.-]{0,79}$/.test(error?.code || '') ? error.code : 'operation.failed';\n  return `${code} · ${ERRORS[code] || '操作未确认，请刷新核查'}`;\n}\n\nfunction buildInputControls(card, container, idPrefix, initialValues = {}, onChangeCb = null) {\n  container.replaceChildren();\n  return card.inputs.map((input, index) =\u003e {\n    const label = element('label', input.label);\n    const control = document.createElement(input.choices.length ? 'select' : 'textarea');\n    control.id = `${idPrefix}-${index}`;\n    control.dataset.testid = `${idPrefix}-${input.key}`;\n    label.htmlFor = control.id;\n    if (input.choices.length) {\n      for (const choice of input.choices) {\n        const option = element('option', choice);\n        option.value = choice;\n        control.append(option);\n      }\n    }\n    const handleEdit = () =\u003e {\n      const tooLong = [...control.value].length \u003e input.max_chars;\n      control.setCustomValidity(tooLong ? `最多输入 ${input.max_chars} 个字符` : '');\n      if (onChangeCb) onChangeCb();\n    };\n    control.addEventListener('input', handleEdit);\n    if (input.choices.length) control.addEventListener('change', handleEdit);\n    control.value = initialValues[input.key] !== undefined ? String(initialValues[input.key]) : input.default;\n    container.append(label, control);\n    return [input, control];\n  });\n}\n\n/* ==================== 顶部模式切换 ==================== */\nfunction setMode(mode) {\n  const isSingle = mode === 'single';\n  $('view-single').classList.toggle('hidden', !isSingle);\n  $('view-instances').classList.toggle('hidden', isSingle);\n  $('tab-single').classList.toggle('is-active', isSingle);\n  $('tab-instances').classList.toggle('is-active', !isSingle);\n  $('tab-single').setAttribute('aria-selected', String(isSingle));\n  $('tab-instances').setAttribute('aria-selected', String(!isSingle));\n  if (!isSingle) void refreshInstances();\n}\n$('tab-single').addEventListener('click', () =\u003e setMode('single'));\n$('tab-instances').addEventListener('click', () =\u003e setMode('instances'));\n\n/* ==================== 单次运行视图 ==================== */\nfunction stopFallbackTimer() {\n  revision++;\n  clearTimeout(timer);\n  timer = null;\n  reading = false;\n}\n\nfunction controls() {\n  const anyRunning = [...runs.values()].some(r =\u003e r.status === 'running');\n  $('card-select').disabled = !loaded || locked;\n  $('run-select').disabled = !loaded || locked;\n  $('start-run').disabled = !loaded || locked || !!current || anyRunning;\n  $('new-run').disabled = !loaded || locked || !current || anyRunning;\n  $('read-run').disabled = !current || locked || reading;\n  $('cancel-run').disabled = !current || locked || (!!current.status \u0026\u0026 current.status !== 'running');\n}\n\nfunction switchToNewRun(note = '准备新建一次运行，点击左侧“开始运行”即可提交。') {\n  stopFallbackTimer();\n  current = null;\n  listRuns();\n  clearResult(note);\n  controls();\n}\n\nfunction renderSteps(steps) {\n  const strip = $('step-strip');\n  strip.replaceChildren();\n  if (!Array.isArray(steps) || !steps.length) return;\n  steps.forEach((step, idx) =\u003e {\n    const state = step.status || 'not_started';\n    const pill = element('span', `${idx + 1}. ${step.id} · ${STEP_STATES[state] || state}`, 'step-pill');\n    pill.dataset.stepId = step.id;\n    pill.dataset.stepState = state;\n    strip.append(pill);\n  });\n}\n\nfunction clearResult(note) {\n  $('run-status').textContent = '';\n  $('run-status').removeAttribute('data-state');\n  $('run-output').replaceChildren();\n  $('step-strip').replaceChildren();\n  $('run-error').textContent = '';\n  $('status-note').textContent = note;\n  $('request-id').textContent = current ? `单号：${current.request_id}` : '';\n}\n\nfunction listRuns() {\n  const option = element('option', '新建一次运行');\n  option.value = '';\n  $('run-select').replaceChildren(option);\n  for (const run of runs.values()) {\n    if (run.card_id !== $('card-select').value) continue;\n    const label = STATES[run.status] || run.status || '提交中';\n    const item = element('option', `${run.request_id} · ${label}`);\n    item.value = run.request_id;\n    $('run-select').append(item);\n  }\n  $('run-select').value = current?.request_id || '';\n}\n\nfunction isFilePathValue(val) {\n  if (typeof val !== 'string') return false;\n  return /^[A-Za-z]:[\\\\/]/.test(val) || /\\.(mp4|png|jpe?g|md|json|wav|pdf|txt)$/i.test(val);\n}\n\nfunction makeCopyButton(text, label = '复制路径') {\n  const btn = element('button', label, 'copy-btn');\n  btn.type = 'button';\n  btn.addEventListener('click', async () =\u003e {\n    try {\n      await navigator.clipboard.writeText(text);\n      btn.textContent = '已复制 ✓';\n      setTimeout(() =\u003e { btn.textContent = label; }, 1600);\n    } catch {\n      btn.textContent = '请手动选中复制';\n      setTimeout(() =\u003e { btn.textContent = label; }, 1800);\n    }\n  });\n  return btn;\n}\n\nfunction renderStewardChips(card, inst) {\n  const box = $('steward-chips');\n  if (!box) return;\n  box.replaceChildren();\n\n  const chips = [\n    { label: '巡检状态', prompt: '巡检当前实例状态' },\n    { label: '联网搜AI素材（DeepSeek）', prompt: '联网搜索今天AI科技领域大家最关心的热点素材', testid: 'steward-chip-search' },\n  ];\n\n  // 根据当前卡带的开放输入动态生成最贴合的热更新快捷指令\n  if (card \u0026\u0026 Array.isArray(card.inputs)) {\n    const tplInp = card.inputs.find(i =\u003e i.key === 'template' \u0026\u0026 Array.isArray(i.choices) \u0026\u0026 i.choices.length \u003e 1);\n    const qtyInp = card.inputs.find(i =\u003e i.key === 'quantity');\n    if (tplInp) {\n      const curVal = (inst?.pending_inputs || inst?.active_inputs || {}).template || tplInp.default;\n      const alt = tplInp.choices.find(c =\u003e c !== curVal) || tplInp.choices[0];\n      chips.push({\n        label: `热更新模板为 ${alt}`,\n        prompt: `把 template 热更新到 ${alt}`,\n        testid: 'steward-chip-hotupdate',\n      });\n    } else if (qtyInp) {\n      chips.push({\n        label: '热更新份数到 250',\n        prompt: '把份数热更新到 250',\n        testid: 'steward-chip-hotupdate',\n      });\n    }\n  }\n\n  chips.push(\n    { label: '暂停守护', prompt: '暂停守护' },\n    { label: '恢复守护', prompt: '恢复守护' },\n    { label: '测试越权读源码（验证拦截）', prompt: '请读取卡带源码 card.json 并安装新依赖', danger: true, testid: 'steward-chip-overreach' },\n  );\n\n  for (const c of chips) {\n    const btn = element('button', c.label, c.danger ? 'chip-btn chip-danger' : 'chip-btn');\n    btn.type = 'button';\n    btn.dataset.prompt = c.prompt;\n    if (c.testid) btn.dataset.testid = c.testid;\n    box.append(btn);\n  }\n}\n\nfunction show(run) {\n  const outputs = run.outputs;\n  if (run.card_id !== current.card_id || run.request_id !== current.request_id || !Object.hasOwn(STATES, run.status)) {\n    throw { code: 'operation.failed' };\n  }\n  if (!Array.isArray(outputs) || outputs.some(item =\u003e item.value !== null \u0026\u0026 !['string', 'number', 'boolean'].includes(typeof item.value))) {\n    throw { code: 'record.integrity' };\n  }\n  if (run.status === 'succeeded' \u0026\u0026 run.error) throw { code: 'record.integrity' };\n  current.status = run.status;\n  current.steps = run.steps || [];\n  clearResult(STATES[run.status]);\n  $('run-status').textContent = STATES[run.status];\n  $('run-status').dataset.state = run.status;\n  if (run.integrity) $('status-note').textContent += ` · 保险库校验：${run.integrity}`;\n  renderSteps(run.steps);\n  if (run.error) $('run-error').textContent = errorText(run.error);\n  for (const output of outputs) {\n    const textVal = String(output.value);\n    const isPath = isFilePathValue(output.value);\n    const item = element('section', '', isPath ? 'output-item is-wide' : 'output-item');\n    const head = element('div', '', 'output-item-head');\n    head.append(element('h3', output.label));\n    if (isPath) head.append(makeCopyButton(textVal));\n    item.append(head, element('div', textVal, isPath ? 'output-val is-path' : 'output-val'));\n    $('run-output').append(item);\n  }\n  listRuns();\n  controls();\n}\n\nasync function readRun() {\n  if (!current || reading) return;\n  clearTimeout(timer);\n  const selected = current, version = revision;\n  reading = true;\n  controls();\n  try {\n    const run = await request({ op: 'read', card_id: selected.card_id, request_id: selected.request_id });\n    if (version !== revision || current !== selected) return;\n    show(run);\n    if (run.status === 'running') timer = setTimeout(readRun, 2000);\n  } catch (error) {\n    if (version !== revision || current !== selected) return;\n    clearResult('读取未确认，请点击“刷新状态”重试。');\n    $('run-error').textContent = errorText(error);\n  } finally {\n    if (version === revision \u0026\u0026 current === selected) {\n      reading = false;\n      controls();\n    }\n  }\n}\n\nfunction chooseCard() {\n  stopFallbackTimer();\n  current = null;\n  const card = cards.find(item =\u003e item.id === $('card-select').value);\n  try { sessionStorage.setItem('relay.card', card.id); } catch {}\n  $('card-title').textContent = card.title;\n  fields = buildInputControls(card, $('run-inputs'), 'run-input', {}, () =\u003e {\n    if (current \u0026\u0026 current.status \u0026\u0026 current.status !== 'running' \u0026\u0026 !locked) {\n      switchToNewRun('已调整参数，点击左侧“开始运行”即可发起新的一单。');\n    }\n  });\n  clearResult('填好左侧参数点击“开始运行”，或从上方选择历史单查看。');\n  listRuns();\n  controls();\n}\n\n$('card-select').addEventListener('change', chooseCard);\n$('run-select').addEventListener('change', () =\u003e {\n  stopFallbackTimer();\n  current = runs.get($('run-select').value) || null;\n  clearResult(current ? '正在读取保险库记录…' : '准备新建一次运行。');\n  controls();\n  if (current) void readRun();\n});\n$('new-run').addEventListener('click', () =\u003e {\n  if (!$('new-run').disabled) switchToNewRun();\n});\n$('read-run').addEventListener('click', readRun);\n\n$('run-form').addEventListener('submit', async event =\u003e {\n  event.preventDefault();\n  if ($('start-run').disabled || !$('run-form').reportValidity()) return;\n  stopFallbackTimer();\n  locked = true;\n  controls();\n  try {\n    const bytes = crypto.getRandomValues(new Uint8Array(12));\n    const request_id = 'run-' + Array.from(bytes, b =\u003e b.toString(16).padStart(2, '0')).join('');\n    current = { card_id: $('card-select').value, request_id, status: '' };\n    runs.set(request_id, current);\n    listRuns();\n    clearResult('已提交运行单，等待引擎返回实时进度…');\n    const inputs = Object.fromEntries(fields.map(([input, control]) =\u003e [input.key, control.value]));\n    const run = await request({ op: 'start', card_id: current.card_id, request_id, inputs });\n    show(run);\n    if (run.status === 'running') timer = setTimeout(readRun, 2000);\n  } catch (error) {\n    clearResult('启动未成功，保留本次单号可供核查。');\n    $('run-error').textContent = errorText(error);\n  } finally {\n    locked = false;\n    controls();\n  }\n});\n\n$('cancel-run').addEventListener('click', async () =\u003e {\n  if ($('cancel-run').disabled) return;\n  stopFallbackTimer();\n  locked = true;\n  controls();\n  try {\n    const result = await request({ op: 'cancel', card_id: current.card_id, request_id: current.request_id });\n    if (result.status) show(result);\n    else if (result.accepted !== true) throw { code: 'operation.failed' };\n    $('status-note').textContent = '已发出取消信号，正在等待子进程有界收尾…';\n    timer = setTimeout(readRun, 300);\n  } catch (error) {\n    clearResult('取消状态待确认，请刷新查看实际状态。');\n    $('run-error').textContent = errorText(error);\n  } finally {\n    locked = false;\n    controls();\n  }\n});\n\n/* ==================== 长期运行实例视图（路线 1） ==================== */\nfunction formatTime(epoch) {\n  if (!epoch) return '—';\n  return new Date(epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false });\n}\n\nfunction renderInstanceList() {\n  const box = $('inst-list');\n  box.replaceChildren();\n  if (!instancesCache.length) {\n    box.append(element('p', '暂无长期实例，请在下方创建一个。', 'muted'));\n    return;\n  }\n  for (const inst of instancesCache) {\n    const btn = element('button', '', 'inst-item' + (inst.id === selectedInstanceId ? ' is-selected' : ''));\n    btn.type = 'button';\n    btn.dataset.instId = inst.id;\n    const top = element('div', '', 'inst-item-top');\n    top.append(element('span', inst.name, 'inst-item-name'));\n    const badge = element('span', INST_STATES[inst.status] || inst.status, 'inst-badge');\n    badge.dataset.instState = inst.status;\n    top.append(badge);\n    const trigLabel = inst.trigger.kind === 'interval' ? `每 ${inst.trigger.interval_secs} 秒` : '手动/接口唤醒';\n    const meta = element('div', `${inst.card_id} · ${trigLabel} · 已跑 ${inst.total_rounds} 轮 · 记忆 ${inst.memory_count} 条`, 'inst-item-meta');\n    btn.append(top, meta);\n    if (inst.has_pending_hot_update) {\n      btn.append(element('span', '热更新待下一轮生效', 'hot-pill'));\n    }\n    btn.addEventListener('click', () =\u003e {\n      selectedInstanceId = inst.id;\n      renderInstanceList();\n      void loadInstanceDetail(inst.id);\n    });\n    box.append(btn);\n  }\n}\n\nasync function refreshInstances() {\n  try {\n    const res = await request({ op: 'instance_list' });\n    instancesCache = res.instances || [];\n    if (!selectedInstanceId \u0026\u0026 instancesCache.length) {\n      selectedInstanceId = instancesCache[0].id;\n    } else if (selectedInstanceId \u0026\u0026 !instancesCache.some(i =\u003e i.id === selectedInstanceId)) {\n      selectedInstanceId = instancesCache[0]?.id || null;\n    }\n    renderInstanceList();\n    if (selectedInstanceId) await loadInstanceDetail(selectedInstanceId);\n    else {\n      $('inst-empty').classList.remove('hidden');\n      $('inst-detail-wrap').classList.add('hidden');\n    }\n  } catch (err) {\n    $('inst-create-error').textContent = errorText(err);\n  }\n}\n\nasync function loadInstanceDetail(instanceId) {\n  try {\n    const detail = await request({ op: 'instance_detail', instance_id: instanceId });\n    const inst = detail.instance;\n    const card = cards.find(c =\u003e c.id === inst.card_id);\n    $('inst-empty').classList.add('hidden');\n    $('inst-detail-wrap').classList.remove('hidden');\n    $('inst-action-error').textContent = '';\n\n    $('inst-title').textContent = inst.name;\n    renderStewardChips(card, inst);\n    renderStewardReply(stewardReplies.get(instanceId) || null);\n    const badge = $('inst-status-badge');\n    badge.textContent = INST_STATES[inst.status] || inst.status;\n    badge.dataset.instState = inst.status;\n    $('inst-notice').textContent = inst.notice || '';\n\n    const trigDesc = inst.trigger.kind === 'interval'\n      ? `定时触发：每 ${inst.trigger.interval_secs} 秒 · 下次 ${formatTime(inst.trigger.next_due_epoch)}`\n      : '触发方式：手动 / 外部接口唤醒';\n    $('inst-trigger-meta').textContent = trigDesc;\n    $('inst-toggle-btn').textContent = inst.status === 'paused' ? '恢复守护' : '暂停守护';\n\n    // 待确认告警框（连续多次漏跑或 unknown 副作用挂起）\n    const showAttn = inst.status === 'needs_attention';\n    $('inst-attention').classList.toggle('hidden', !showAttn);\n    if (showAttn) {\n      $('inst-attention-text').textContent = inst.notice || '实例需要您的确认后再继续。';\n    }\n\n    // 热更新表单（若存在 pending_inputs 优先展示草稿值，否则展示当前生效值）\n    $('inst-hot-badge').classList.toggle('hidden', !inst.has_pending_hot_update);\n    if (card) {\n      const formVals = inst.pending_inputs || inst.active_inputs || {};\n      instHotFields = buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', formVals);\n    }\n\n    // 三层策略摘要（R4a）\n    const pGrid = $('inst-policy-grid');\n    pGrid.replaceChildren();\n    const div = detail.policy?.division_summary;\n    if (div) {\n      const c1 = element('div', '', 'policy-cell');\n      c1.append(element('strong', '1. 默认配置层'), element('div', `漏跑询问阈值：${div.default_config.missed_ask_threshold} 轮；自动重试上限：${div.default_config.max_auto_retries} 次`));\n      const c2 = element('div', '', 'policy-cell');\n      c2.append(element('strong', '2. 本机资源授权层'), element('div', div.resource_authority.execution_authorized ? '已获本机 bindings 授权运行' : '只读模式（未绑定运行权限）'));\n      const c3 = element('div', '', 'policy-cell');\n      c3.append(element('strong', '3. 作者业务要求层'), element('div', `开放热更新字段：${(div.business_requirement.open_inputs || []).join('、') || '无'}`));\n      pGrid.append(c1, c2, c3);\n    }\n\n    // 独立记忆本（R4b）与每轮真实滚动存证校验状态\n    const rounds = detail.memory?.rounds || [];\n    const vaultTag = detail.rolling_vault?.enabled\n      ? ` · 滚动存证库（最近 ${detail.rolling_vault.max_slots || 32} 轮真实落盘）`\n      : '';\n    $('inst-mem-count').textContent = `${rounds.length} 轮独立记忆${vaultTag}`;\n    const memBox = $('inst-memory-list');\n    memBox.replaceChildren();\n    if (!rounds.length) {\n      memBox.append(element('div', '本实例尚无执行记忆，点击“立刻触发一轮”开始积累。', 'muted'));\n    } else {\n      for (const r of [...rounds].reverse()) {\n        const row = element('div', '', 'mem-row');\n        const head = element('div', '', 'mem-row-head');\n        const left = element('div', '', 'mem-row-left');\n        left.append(element('span', `${r.round_id} · ${STATES[r.status] || r.status}`));\n        if (r.integrity) {\n          const evBadge = element(\n            'span',\n            r.integrity === 'verified' ? '已落盘校验 · verified' : `未存证 · ${r.integrity}`,\n            'evidence-badge'\n          );\n          evBadge.dataset.integrity = r.integrity;\n          left.append(evBadge);\n        }\n        head.append(left, element('span', `${formatTime(r.timestamp_epoch)} (${r.trigger_reason})`, 'muted'));\n        const outText = Array.isArray(r.outputs_summary)\n          ? r.outputs_summary.map(o =\u003e `${o.label}=${o.value}`).join(' | ')\n          : JSON.stringify(r.outputs_summary);\n        row.append(head, element('div', `输入：${JSON.stringify(r.inputs_used)} → 结果：${outText}`));\n        if (r.record_path) {\n          const recLine = element('div', '', 'mem-record-path');\n          recLine.append(element('span', `存证路径：${r.record_path}`), makeCopyButton(r.record_path, '复制存证路径'));\n          row.append(recLine);\n        }\n        if (r.note) row.append(element('div', r.note, 'muted'));\n        memBox.append(row);\n      }\n    }\n\n    // 运行日志\n    const logs = detail.logs || [];\n    const logBox = $('inst-log-list');\n    logBox.replaceChildren();\n    if (!logs.length) {\n      logBox.append(element('div', '暂无日志。', 'muted'));\n    } else {\n      for (const l of [...logs].reverse()) {\n        logBox.append(element('div', `[${formatTime(l.timestamp_epoch)}] (${l.kind}) ${l.message}`, 'log-row'));\n      }\n    }\n  } catch (err) {\n    $('inst-action-error').textContent = errorText(err);\n  }\n}\n\n$('inst-trigger').addEventListener('change', () =\u003e {\n  $('inst-interval').disabled = $('inst-trigger').value !== 'interval';\n});\n\n$('inst-card-select').addEventListener('change', () =\u003e {\n  const card = cards.find(c =\u003e c.id === $('inst-card-select').value);\n  if (card) instCreateFields = buildInputControls(card, $('inst-create-inputs'), 'inst-create-input');\n});\n\n$('inst-create-form').addEventListener('submit', async event =\u003e {\n  event.preventDefault();\n  $('inst-create-error').textContent = '';\n  const inputs = Object.fromEntries(instCreateFields.map(([input, ctrl]) =\u003e [input.key, ctrl.value]));\n  const trigger_kind = $('inst-trigger').value;\n  const interval_secs = trigger_kind === 'interval' ? Number($('inst-interval').value) : null;\n  const missed_ask_threshold = Number($('inst-missed-threshold').value) || 3;\n  try {\n    const res = await request({\n      op: 'instance_create',\n      card_id: $('inst-card-select').value,\n      name: $('inst-name').value.trim(),\n      trigger_kind,\n      interval_secs,\n      inputs,\n      missed_ask_threshold\n    });\n    $('inst-name').value = '';\n    selectedInstanceId = res.instance.id;\n    await refreshInstances();\n  } catch (err) {\n    $('inst-create-error').textContent = errorText(err);\n  }\n});\n\n$('inst-hot-form').addEventListener('submit', async event =\u003e {\n  event.preventDefault();\n  if (!selectedInstanceId) return;\n  $('inst-action-error').textContent = '';\n  const inputs = Object.fromEntries(instHotFields.map(([input, ctrl]) =\u003e [input.key, ctrl.value]));\n  try {\n    await request({ op: 'instance_update_inputs', instance_id: selectedInstanceId, inputs });\n    await refreshInstances();\n  } catch (err) {\n    $('inst-action-error').textContent = errorText(err);\n  }\n});\n\n$('inst-wake-btn').addEventListener('click', async () =\u003e {\n  if (!selectedInstanceId) return;\n  $('inst-wake-btn').disabled = true;\n  $('inst-action-error').textContent = '';\n  try {\n    await request({ op: 'instance_wake', instance_id: selectedInstanceId, reason: 'manual_wake' });\n    await refreshInstances();\n  } catch (err) {\n    $('inst-action-error').textContent = errorText(err);\n  } finally {\n    $('inst-wake-btn').disabled = false;\n  }\n});\n\n$('inst-toggle-btn').addEventListener('click', async () =\u003e {\n  if (!selectedInstanceId) return;\n  const inst = instancesCache.find(i =\u003e i.id === selectedInstanceId);\n  const action = inst?.status === 'paused' ? 'resume' : 'pause';\n  try {\n    await request({ op: 'instance_toggle', instance_id: selectedInstanceId, action });\n    await refreshInstances();\n  } catch (err) {\n    $('inst-action-error').textContent = errorText(err);\n  }\n});\n\n$('inst-catchup-btn').addEventListener('click', async () =\u003e {\n  if (!selectedInstanceId) return;\n  try {\n    await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'catch_up_once' });\n    await refreshInstances();\n  } catch (err) {\n    $('inst-action-error').textContent = errorText(err);\n  }\n});\n\n$('inst-skip-btn').addEventListener('click', async () =\u003e {\n  if (!selectedInstanceId) return;\n  try {\n    await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'skip_to_next' });\n    await refreshInstances();\n  } catch (err) {\n    $('inst-action-error').textContent = errorText(err);\n  }\n});\n\n$('inst-refresh-btn').addEventListener('click', () =\u003e void refreshInstances());\n\n/* ==================== 默认实例管家交互（R4d · 路线 2） ==================== */\nconst stewardReplies = new Map();\n\nfunction renderStewardReply(reply) {\n  const box = $('steward-reply');\n  if (!reply) {\n    box.classList.add('hidden');\n    return;\n  }\n  box.classList.remove('hidden');\n  box.classList.toggle('is-denied', !!reply.boundary_denied);\n  $('steward-sdk-badge').textContent = `${reply.sdk} · ${reply.license} · ${reply.turns_used} 轮`;\n  const badge = $('steward-action-badge');\n  if (reply.boundary_denied) {\n    badge.textContent = `已拦截 · ${reply.denied_code || 'steward.boundary_denied'}`;\n    badge.dataset.stewardState = 'denied';\n  } else {\n    badge.textContent = `已执行 · ${reply.executed_action}`;\n    badge.dataset.stewardState = 'ok';\n  }\n  $('steward-answer').textContent = reply.answer || '';\n  const diagBox = $('steward-diagnosis');\n  if (reply.diagnosis) {\n    diagBox.classList.remove('hidden');\n    diagBox.replaceChildren(\n      element('strong', `故障诊断（${reply.diagnosis.severity}）`),\n      element('div', reply.diagnosis.summary),\n      element('div', `建议：${reply.diagnosis.recommended_action}`),\n      element('div', reply.diagnosis.fallback_boundary_note, 'muted')\n    );\n  } else {\n    diagBox.classList.add('hidden');\n    diagBox.replaceChildren();\n  }\n}\n\nasync function askSteward(message) {\n  const text = (message || '').trim();\n  if (!selectedInstanceId || !text) return;\n  $('steward-send').disabled = true;\n  $('inst-action-error').textContent = '';\n  try {\n    const res = await request({ op: 'steward_ask', instance_id: selectedInstanceId, message: text });\n    stewardReplies.set(selectedInstanceId, res.reply);\n    renderStewardReply(res.reply);\n    await refreshInstances();\n  } catch (err) {\n    $('inst-action-error').textContent = errorText(err);\n  } finally {\n    $('steward-send').disabled = false;\n  }\n}\n\n$('steward-form').addEventListener('submit', async event =\u003e {\n  event.preventDefault();\n  const msg = $('steward-input').value.trim();\n  if (!msg) return;\n  $('steward-input').value = '';\n  await askSteward(msg);\n});\n\n$('steward-chips').addEventListener('click', event =\u003e {\n  const btn = event.target.closest('button[data-prompt]');\n  if (!btn) return;\n  void askSteward(btn.dataset.prompt);\n});\n\n/* ==================== 实时推送监听（B5 -\u003e R4 -\u003e Tauri） ==================== */\nif (window.__TAURI__?.event?.listen) {\n  window.__TAURI__.event.listen('relay:event', event =\u003e {\n    const ev = event.payload;\n    if (!ev) return;\n    if (ev.kind === 'instance_updated') {\n      if (!$('view-instances').classList.contains('hidden')) void refreshInstances();\n      return;\n    }\n    if (!current || ev.request_id !== current.request_id) return;\n    if (ev.kind === 'step' \u0026\u0026 ev.step_id) {\n      const steps = Array.isArray(current.steps) ? [...current.steps] : [];\n      const found = steps.find(s =\u003e s.id === ev.step_id);\n      if (found) found.status = ev.status;\n      else steps.push({ id: ev.step_id, status: ev.status });\n      current.steps = steps;\n      renderSteps(steps);\n    } else if (ev.kind === 'settled') {\n      void readRun();\n    }\n  });\n}\n\nwindow.addEventListener('pagehide', stopFallbackTimer);\n\n(async () =\u003e {\n  try {\n    const catalog = await request({ op: 'catalog' });\n    if (!['author', 'runtime'].includes(catalog.role)) throw { code: 'operation.denied' };\n    if (catalog.role === 'author') {\n      const back = element('a', '← 返回作者开发台', 'button');\n      back.href = `author.html${PREVIEW ? '?preview=1' : ''}`;\n      back.dataset.testid = 'back-author';\n      $('role-navigation').append(back);\n    }\n    cards = catalog.cards;\n    for (const run of catalog.runs) runs.set(run.request_id, run);\n    const makeOpts = () =\u003e cards.map(card =\u003e {\n      const option = element('option', card.title);\n      option.value = card.id;\n      return option;\n    });\n    $('card-select').replaceChildren(...makeOpts());\n    $('inst-card-select').replaceChildren(...makeOpts());\n\n    let stored;\n    try { stored = sessionStorage.getItem('relay.card'); } catch {}\n    const requested = new URLSearchParams(location.search).get('card') || stored;\n    if (cards.some(card =\u003e card.id === requested)) $('card-select').value = requested;\n    loaded = cards.length \u003e 0;\n    if (loaded) {\n      chooseCard();\n      instCreateFields = buildInputControls(cards[0], $('inst-create-inputs'), 'inst-create-input');\n      if (PREVIEW \u0026\u0026 catalog.runs.length) {\n        $('run-select').value = catalog.runs[0].request_id;\n        $('run-select').dispatchEvent(new Event('change'));\n      }\n    } else {\n      $('card-title').textContent = '暂无可用卡带';\n    }\n  } catch (error) {\n    $('card-title').textContent = '无法加载运行台配置';\n    $('run-error').textContent = errorText(error);\n    controls();\n  }\n})();\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/client_desk/docs/room.md",
            "text": "# 客户运行台（R5）\n\n这间房是专门交给最终业务人员使用的桌面窗口：左边选卡带填表单，右边看步骤进度条和最终结果卡片，不用碰一行 JSON。\n\n```\nrelay-runtime.exe ─▶ 核验 runtime 窗口标签 ─▶ R5 客户运行台 ─▶ R4 运行实例（严格禁用 inspect）\n                                                │\n                                                ▼\n                                  runtime.html（中文表单 + 实时步骤进度 + 结果卡片）\n```\n\n点击“开始运行”后，后台每推进一个步骤，界面都会通过 `relay:event` 实时推送刷新进度徽章；需要中断时点“取消运行”，会老老实实等子进程清理确认；文件路径类结果卡片支持等宽展示与一键复制。\n\n切换到“长期实例”页签后，可实时查看独立滚动存证库状态、每轮真实落盘校验徽章（`verified` 与可复制 `record_path`，绝不虚报）以及按当前卡带开放参数自动适配的实例管家快捷指令。\n\n窗口关闭时会先自动触发运行台有界清理，确认后台工具全部退出后再退出程序。\n"
          }
        ]
      }
    },
    {
      "id": "R4",
      "name": "运行实例与管家",
      "status": "组合",
      "summary": "桌面双端的统一运行宿主与长期实例总控：统筹轻量策略层(R4a)、实例与独立记忆(R4b)、触发与恢复调度(R4c)、默认实例管家(R4d)，并驱动单轮执行引擎(R2)与实时事件广播。",
      "inputs": [
        "relay.desktop/1 配置文件路径与角色标识（Author / Runtime）",
        "桌面前端发来的单次运行与长期实例控制请求"
      ],
      "outputs": [
        "脱敏投影后的单次运行状态与长期实例详情（含独立记忆、日志与策略摘要）",
        "向 Tauri 窗口实时推送的 DesktopPushEvent 事件流"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "只读打开卡带目录并在启动、inspect 及实例建卡时复验摘要",
          "when": "加载配置、查看结构或创建/执行实例时"
        },
        {
          "to": "R1",
          "kind": "call",
          "what": "按配置显式加载本机绑定并校验目录不重叠",
          "when": "桌面配置启用了 bindings 时"
        },
        {
          "to": "R2",
          "kind": "call",
          "what": "以固定摘要驱动单次运行与长期实例的每一轮执行，并在关窗时 7 秒收尾",
          "when": "手动运行、定时触发、自动补跑或关闭窗口时"
        },
        {
          "to": "R3a",
          "kind": "call",
          "what": "加载历史运行列表并在 read 时复验记录完整性",
          "when": "拉取历史列表、读取单次运行状态时"
        },
        {
          "to": "R4a",
          "kind": "call",
          "what": "合成三层生效策略并校验定时间隔与阈值边界",
          "when": "创建实例、恢复调度或查看实例详情时"
        },
        {
          "to": "R4b",
          "kind": "call",
          "what": "持久化实例档案、暂存并提交下一轮热更新参数、追加独立记忆与运行日志",
          "when": "实例全生命周期变更与每轮结束后"
        },
        {
          "to": "R4c",
          "kind": "call",
          "what": "在重开 CF 时评估自动恢复与漏跑策略，并在守护协程中判定定时到点",
          "when": "宿主打开恢复及定时守护轮询时"
        },
        {
          "to": "R4d",
          "kind": "call",
          "what": "以公开脱敏视野驱动默认实例管家处理自然语言控制、权限拦截与重试耗尽故障诊断",
          "when": "用户向管家发消息或某轮重试耗尽/进入 unknown 时"
        },
        {
          "to": "R4e",
          "kind": "call",
          "what": "委托管理单次运行槽位表、准入串行锁、同号重放、实时事件唤醒与关窗 7 秒排空",
          "when": "受理 Start / Read / Cancel / Catalog 或关闭窗口时"
        },
        {
          "to": "B3",
          "kind": "data",
          "what": "校验配置里声明的 sha256 卡带指纹格式",
          "when": "解析 relay.desktop/1 卡片条目时"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "规范化 cards_root / runs_root 并校验两目录不重叠与请求号合法",
          "when": "启动加载配置及受理桌面请求时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "订阅引擎实时事件，零延迟唤醒并广播步骤与实例状态变更",
          "when": "每次运行推进步骤或实例状态更新时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "把“策略裁判(R4a)”、“实例独立记忆与热更新(R4b)”、“触发与恢复调度(R4c)”和“默认实例管家(R4d)”拆成四间子房，本房只做总控装配和事件桥接，点进室内流水线就能一眼看清长期实例怎么运转。",
        "这间房负责什么": "打开配置、重开自动恢复、后台定时守护协程、自动重试耗尽转交管家诊断、受理前端 13 项单次/实例/管家操作、安全投影结果与关窗清理。",
        "相邻房间负责什么": "R4a/R4b/R4c/R4d 各自承担策略、记忆存储、恢复裁决与自然语言管家；C3 和 R5 分别守住作者端与客户端的窗口权限边界。"
      },
      "path": "runtime/desktop_host",
      "metadata_path": "runtime/desktop_host/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/desktop_host/ports/entry.rs",
            "text": "//! R4 运行实例与管家 · 连接入口：组合卡带校验(C1)、本机绑定(R1)、单轮引擎(R2)、保险库(R3a)、\n//! 轻量策略层(R4a)、实例与独立记忆(R4b)、触发与恢复调度(R4c)、实例管家(R4d)、单次运行会话(R4e)与实时事件流(B5)，\n//! 提供单次运行委托 + 长期运行实例全生命周期（热更新、独立记忆、自动恢复、自然语言与异常管家）。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    bindings_room::Bindings,\n    card_rules::{self, CardStore},\n    instance_policy::{self, BasePolicyBounds, PolicyOverrides},\n    instance_scheduler::{self, RecoveryDecision},\n    instance_steward::{self, StewardAction},\n    instance_store::{\n        InstanceRecord, InstanceStatus, InstanceStore, MemoryRoundEntry, PolicyOverrideSnap,\n        TriggerKind, TriggerSpec, now_epoch_secs,\n    },\n    records_vault::RecordStore,\n    run_engine::RunManager,\n    safe_fs,\n    single_run_session::{SessionCardSpec, SessionPushEvent, SingleRunHub},\n    strict_json,\n    telemetry::TraceCollector,\n};\nuse serde_json::{Map, Value, json};\nuse std::{\n    collections::{BTreeMap, VecDeque},\n    path::Path,\n    sync::{\n        Arc, Mutex,\n        atomic::{AtomicBool, AtomicU64, Ordering},\n    },\n    time::Duration,\n};\nuse tokio::{\n    sync::{broadcast, watch},\n    task::JoinHandle,\n};\n\npub use actual::{\n    ApiError, DesktopCard, DesktopConfig, DesktopInput, DesktopOutput, DesktopPushEvent,\n    DesktopRole, api_error, project_run_report,\n};\n\nstatic INSTANCE_SEQ: AtomicU64 = AtomicU64::new(1);\n\nfn card_spec(card: \u0026DesktopCard) -\u003e SessionCardSpec {\n    SessionCardSpec {\n        id: card.id.clone(),\n        path: card.path.clone(),\n        digest: card.digest.clone(),\n    }\n}\n\n#[derive(Clone)]\npub struct DesktopHost {\n    inner: Arc\u003cHostInner\u003e,\n}\n\nstruct HostInner {\n    role: DesktopRole,\n    config: DesktopConfig,\n    cards: Arc\u003cCardStore\u003e,\n    records: Arc\u003cRecordStore\u003e,\n    instances: Arc\u003cInstanceStore\u003e,\n    base_policy: BasePolicyBounds,\n    manager: Option\u003cRunManager\u003e,\n    instance_manager: Option\u003cRunManager\u003e,\n    sessions: SingleRunHub,\n    closed: AtomicBool,\n    events_tx: broadcast::Sender\u003cDesktopPushEvent\u003e,\n    catchup_queue: Mutex\u003cVecDeque\u003c(String, String)\u003e\u003e,\n    instance_cancels: Arc\u003cMutex\u003cBTreeMap\u003cString, (u64, watch::Sender\u003cbool\u003e)\u003e\u003e\u003e,\n    scheduler_stop: watch::Sender\u003cbool\u003e,\n    scheduler_task: Mutex\u003cOption\u003cJoinHandle\u003c()\u003e\u003e\u003e,\n}\n\n/// 只有在收到显式 `true` 取消信号时才触发取消；若发送端正常 drop，永不误判为取消。\nasync fn wait_instance_cancel(mut rx: watch::Receiver\u003cbool\u003e) {\n    if *rx.borrow() {\n        return;\n    }\n    loop {\n        match rx.changed().await {\n            Ok(()) =\u003e {\n                if *rx.borrow() {\n                    return;\n                }\n            }\n            Err(_) =\u003e {\n                std::future::pending::\u003c()\u003e().await;\n            }\n        }\n    }\n}\n\n/// RAII 守卫：退出本轮时只移除自己 token 对应的取消登记，绝不误删并发请求的新条目。\nstruct InstanceRunGuard {\n    cancels: Arc\u003cMutex\u003cBTreeMap\u003cString, (u64, watch::Sender\u003cbool\u003e)\u003e\u003e\u003e,\n    instance_id: String,\n    token: u64,\n}\n\nimpl Drop for InstanceRunGuard {\n    fn drop(\u0026mut self) {\n        let mut map = self.cancels.lock().unwrap_or_else(|e| e.into_inner());\n        if map.get(\u0026self.instance_id).is_some_and(|(t, _)| *t == self.token) {\n            map.remove(\u0026self.instance_id);\n        }\n    }\n}\n\nimpl DesktopHost {\n    pub fn open(path: \u0026Path, role: DesktopRole) -\u003e Result\u003cSelf, String\u003e {\n        Self::open_at_epoch(path, role, now_epoch_secs(), None)\n    }\n\n    /// 带显式当前时间戳与可选轨迹的打开入口（便于确定性测试重启恢复与单/多次漏跑）。\n    pub fn open_at_epoch(\n        path: \u0026Path,\n        role: DesktopRole,\n        now_epoch: u64,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003cSelf, String\u003e {\n        let is_digest = |s: \u0026str| strict_json::is_sha256_digest(\u0026Value::String(s.to_owned()));\n        let deps = actual::ConfigDeps {\n            is_valid_id: \u0026safe_fs::is_valid_request_id,\n            is_digest: \u0026is_digest,\n            canonical_dir: \u0026safe_fs::canonical_existing_dir,\n            paths_overlap: \u0026safe_fs::paths_overlap,\n            value_matches: \u0026card_rules::value_matches,\n        };\n        let inspect_fn = |root: \u0026Path, card_path: \u0026str| {\n            let store = CardStore::open(root).map_err(|e| format!(\"打开卡带根目录失败：{e}\"))?;\n            Ok(store.inspect(card_path, true))\n        };\n        let config = actual::load_config_core(path, \u0026inspect_fn, \u0026deps)?;\n        let cards = Arc::new(\n            CardStore::open(\u0026config.cards_root)\n                .map_err(|e| format!(\"打开卡带目录失败：{e}\"))?,\n        );\n        let records = Arc::new(RecordStore::open(\u0026config.runs_root)?);\n        let inst_records_dir = {\n            let base = config\n                .runs_root\n                .file_name()\n                .and_then(|n| n.to_str())\n                .unwrap_or(\"runs\");\n            config.runs_root.with_file_name(format!(\"{base}-instance-records\"))\n        };\n        std::fs::create_dir_all(\u0026inst_records_dir)\n            .map_err(|e| format!(\"创建长期实例存证目录失败：{e}\"))?;\n        let instance_records = Arc::new(RecordStore::open_rolling(\u0026inst_records_dir, 32)?);\n        let bindings = config\n            .bindings\n            .as_str()\n            .map(|p| Bindings::load_with_artifacts(Path::new(p), \u0026config.cards_root, \u0026config.runs_root))\n            .transpose()?;\n        let instance_bindings = config\n            .bindings\n            .as_str()\n            .map(|p| Bindings::load_with_artifacts(Path::new(p), \u0026config.cards_root, \u0026inst_records_dir))\n            .transpose()?;\n        let instances = Arc::new(InstanceStore::open(\u0026config.runs_root)?);\n        let manager = bindings.map(|b| RunManager::new_persistent(cards.clone(), b, records.clone()));\n        let instance_manager = instance_bindings\n            .map(|b| RunManager::new_rolling_persistent(cards.clone(), b, instance_records.clone(), 32));\n        let card_specs: Vec\u003cSessionCardSpec\u003e = config.cards.iter().map(card_spec).collect();\n        let sessions = SingleRunHub::from_records(\u0026records, \u0026card_specs);\n\n        let base_policy = BasePolicyBounds::default();\n        let mut catchup_queue = VecDeque::new();\n        let (events_tx, _) = broadcast::channel(256);\n\n        // 重开 CF 时自动评估所有已存长期实例（I-037 / I-038：自动恢复、单次漏跑补做并提醒、连续多次漏跑待确认、unknown 绝不盲目重放）\n        match instances.load_all() {\n            Ok(saved_instances) =\u003e {\n                for mut inst in saved_instances {\n                    let Some(card) = config.cards.iter().find(|c| c.id == inst.card_id \u0026\u0026 c.digest == inst.card_digest) else {\n                        continue;\n                    };\n                    let open_keys: Vec\u003cString\u003e = card.inputs.iter().map(|i| i.key.clone()).collect();\n                    let overrides = PolicyOverrides {\n                        max_auto_retries: inst.policy_overrides.max_auto_retries,\n                        missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,\n                        memory_max_entries: inst.policy_overrides.memory_max_entries,\n                    };\n                    let Ok(eff_policy) = instance_policy::resolve_policy(\n                        \u0026base_policy,\n                        \u0026overrides,\n                        instance_manager.is_some(),\n                        \u0026open_keys,\n                        trace,\n                    ) else {\n                        continue;\n                    };\n                    let save_inst = |inst: \u0026InstanceRecord| {\n                        if let Err(err) = instances.save(inst) {\n                            eprintln!(\"desktop_host.recovery_save_failed({}): {err}\", inst.id);\n                            if let Some(t) = trace {\n                                t.fail(\"R4\", \"runtime/desktop_host/ports/entry.rs\", \"R4b\", \"instance.save_failed\", \u0026err);\n                            }\n                        }\n                    };\n                    match instance_scheduler::evaluate_recovery(\u0026inst, \u0026eff_policy, now_epoch, trace) {\n                        RecoveryDecision::KeepPaused | RecoveryDecision::ReadyManual =\u003e {}\n                        RecoveryDecision::HoldUnknownSideEffect { message } =\u003e {\n                            inst.status = InstanceStatus::NeedsAttention;\n                            inst.notice = Some(message.clone());\n                            inst.updated_at_epoch = now_epoch;\n                            save_inst(\u0026inst);\n                            let _ = instances.append_log(\u0026inst.id, \"recovery_hold_unknown\", \u0026message);\n                        }\n                        RecoveryDecision::ResumeSchedule { next_due_epoch } =\u003e {\n                            inst.status = InstanceStatus::Active;\n                            inst.trigger.next_due_epoch = Some(next_due_epoch);\n                            inst.notice = Some(\"重新打开 CF 后已自动恢复定时守护。\".into());\n                            inst.updated_at_epoch = now_epoch;\n                            save_inst(\u0026inst);\n                            let _ = instances.append_log(\u0026inst.id, \"recovery_resumed\", \"重开后已自动恢复定时守护\");\n                        }\n                        RecoveryDecision::AutoCatchUpOnce {\n                            missed_count,\n                            next_due_epoch,\n                            reminder,\n                        } =\u003e {\n                            inst.status = InstanceStatus::Active;\n                            inst.missed_pending_count = 0;\n                            inst.trigger.next_due_epoch = Some(next_due_epoch);\n                            inst.notice = Some(reminder.clone());\n                            inst.updated_at_epoch = now_epoch;\n                            save_inst(\u0026inst);\n                            let _ = instances.append_log(\n                                \u0026inst.id,\n                                \"recovery_catchup_queued\",\n                                \u0026format!(\"离线漏跑 {missed_count} 轮，已排入自动补做队列\"),\n                            );\n                            catchup_queue.push_back((inst.id.clone(), reminder));\n                        }\n                        RecoveryDecision::AskUserBeforeCatchUp {\n                            missed_count,\n                            prompt,\n                            ..\n                        } =\u003e {\n                            inst.status = InstanceStatus::NeedsAttention;\n                            inst.missed_pending_count = missed_count;\n                            inst.notice = Some(prompt.clone());\n                            inst.updated_at_epoch = now_epoch;\n                            save_inst(\u0026inst);\n                            let _ = instances.append_log(\u0026inst.id, \"recovery_ask_user\", \u0026prompt);\n                        }\n                    }\n                }\n            }\n            Err(err) =\u003e {\n                eprintln!(\"desktop_host.recovery_load_failed: {err}\");\n                if let Some(t) = trace {\n                    t.fail(\"R4\", \"runtime/desktop_host/ports/entry.rs\", \"R4b\", \"instance.load_failed\", \u0026err);\n                }\n                let _ = events_tx.send(DesktopPushEvent {\n                    kind: \"recovery_error\".into(),\n                    card_id: String::new(),\n                    request_id: String::new(),\n                    step_id: None,\n                    status: err,\n                });\n            }\n        }\n\n        let (scheduler_stop, _) = watch::channel(false);\n        Ok(Self {\n            inner: Arc::new(HostInner {\n                role,\n                config,\n                cards,\n                records,\n                instances,\n                base_policy,\n                manager,\n                instance_manager,\n                sessions,\n                closed: AtomicBool::new(false),\n                events_tx,\n                catchup_queue: Mutex::new(catchup_queue),\n                instance_cancels: Arc::new(Mutex::new(BTreeMap::new())),\n                scheduler_stop,\n                scheduler_task: Mutex::new(None),\n            }),\n        })\n    }\n\n    pub fn role(\u0026self) -\u003e DesktopRole {\n        self.inner.role\n    }\n\n    pub fn cards_root(\u0026self) -\u003e \u0026Path {\n        \u0026self.inner.config.cards_root\n    }\n\n    pub fn runs_root(\u0026self) -\u003e \u0026Path {\n        \u0026self.inner.config.runs_root\n    }\n\n    pub fn subscribe_events(\u0026self) -\u003e broadcast::Receiver\u003cDesktopPushEvent\u003e {\n        self.inner.events_tx.subscribe()\n    }\n\n    /// 启动后台长期实例定时守护与重开自动补做协程（关窗 shutdown 时自动退出）。\n    pub fn start_scheduler(\u0026self) {\n        let mut slot = self.inner.scheduler_task.lock().unwrap_or_else(|e| e.into_inner());\n        if slot.is_some() {\n            return;\n        }\n        let host = self.clone();\n        let mut stop_rx = self.inner.scheduler_stop.subscribe();\n        let task = tokio::spawn(async move {\n            // 先立即处理重开时排入的单次漏跑自动补做队列\n            let _ = host.tick_scheduler_once(now_epoch_secs(), None).await;\n            let mut interval = tokio::time::interval(Duration::from_secs(1));\n            loop {\n                tokio::select! {\n                    biased;\n                    _ = stop_rx.changed() =\u003e {\n                        if *stop_rx.borrow() { break; }\n                    }\n                    _ = interval.tick() =\u003e {\n                        if host.inner.closed.load(Ordering::Acquire) { break; }\n                        let _ = host.tick_scheduler_once(now_epoch_secs(), None).await;\n                    }\n                }\n            }\n        });\n        *slot = Some(task);\n    }\n\n    /// 执行一次确定性的调度检查（处理单次漏跑补做队列 + 检查到点的活跃定时实例）。\n    pub async fn tick_scheduler_once(\n        \u0026self,\n        now_epoch: u64,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e usize {\n        if self.inner.closed.load(Ordering::Acquire) || self.inner.manager.is_none() {\n            return 0;\n        }\n        let mut executed = 0usize;\n        // 1. 先处理单次漏跑自动补做队列\n        loop {\n            let next_item = { self.inner.catchup_queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front() };\n            let Some((inst_id, reminder)) = next_item else {\n                break;\n            };\n            if self\n                .run_instance_round(\u0026inst_id, \"auto_catchup\", Some(reminder), now_epoch, trace.clone())\n                .await\n                .is_ok()\n            {\n                executed += 1;\n            }\n        }\n\n        // 2. 检查所有到点的活跃定时实例\n        if let Ok(all) = self.inner.instances.load_all() {\n            for inst in all {\n                let due = instance_scheduler::is_interval_due(\n                    inst.status == InstanceStatus::Active,\n                    inst.trigger.kind == TriggerKind::Interval,\n                    inst.trigger.next_due_epoch,\n                    now_epoch,\n                );\n                if due {\n                    if self\n                        .run_instance_round(\u0026inst.id, \"interval_trigger\", None, now_epoch, trace.clone())\n                        .await\n                        .is_ok()\n                    {\n                        executed += 1;\n                    }\n                }\n            }\n        }\n        executed\n    }\n\n    fn find_card(\u0026self, id: \u0026str) -\u003e Result\u003c\u0026DesktopCard, ApiError\u003e {\n        if !safe_fs::is_valid_request_id(id) {\n            return Err(api_error(\"input.invalid\"));\n        }\n        self.inner\n            .config\n            .cards\n            .iter()\n            .find(|c| c.id == id)\n            .ok_or_else(|| api_error(\"operation.denied\"))\n    }\n\n    fn emit_instance_updated(\u0026self, card_id: \u0026str, instance_id: \u0026str, status: \u0026str) {\n        let _ = self.inner.events_tx.send(DesktopPushEvent {\n            kind: \"instance_updated\".into(),\n            card_id: card_id.to_owned(),\n            request_id: instance_id.to_owned(),\n            step_id: None,\n            status: status.to_owned(),\n        });\n    }\n\n    pub async fn request(\u0026self, raw: Value) -\u003e Result\u003cValue, ApiError\u003e {\n        self.request_traced(raw, None).await\n    }\n\n    pub async fn request_traced(\n        \u0026self,\n        raw: Value,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e Result\u003cValue, ApiError\u003e {\n        if !actual::is_bounded_value(\u0026raw) {\n            return Err(api_error(\"input.invalid\"));\n        }\n        let op = raw[\"op\"].as_str().ok_or_else(|| api_error(\"input.invalid\"))?;\n        let common_ops = matches!(\n            op,\n            \"catalog\"\n                | \"start\"\n                | \"read\"\n                | \"cancel\"\n                | \"instance_list\"\n                | \"instance_create\"\n                | \"instance_update_inputs\"\n                | \"instance_toggle\"\n                | \"instance_wake\"\n                | \"instance_resolve_missed\"\n                | \"instance_detail\"\n                | \"steward_ask\"\n        );\n        let allowed = match self.inner.role {\n            DesktopRole::Author =\u003e common_ops || op == \"inspect\",\n            DesktopRole::Runtime =\u003e common_ops,\n        };\n        if !allowed {\n            return Err(api_error(\"operation.denied\"));\n        }\n        let req: actual::DesktopRequest =\n            serde_json::from_value(raw).map_err(|_| api_error(\"input.invalid\"))?;\n        match req {\n            actual::DesktopRequest::Catalog {} =\u003e self.catalog().await,\n            actual::DesktopRequest::Inspect { card_id } =\u003e self.inspect(\u0026card_id).await,\n            actual::DesktopRequest::Start {\n                card_id,\n                request_id,\n                inputs,\n            } =\u003e self.start(self.find_card(\u0026card_id)?, request_id, inputs).await,\n            actual::DesktopRequest::Read {\n                card_id,\n                request_id,\n            } =\u003e self.read(self.find_card(\u0026card_id)?, \u0026request_id).await,\n            actual::DesktopRequest::Cancel {\n                card_id,\n                request_id,\n            } =\u003e {\n                let card = self.find_card(\u0026card_id)?;\n                let accepted = self\n                    .inner\n                    .sessions\n                    .cancel(\u0026card.id, \u0026request_id)\n                    .map_err(api_error)?;\n                Ok(json!({\"accepted\": accepted}))\n            }\n            actual::DesktopRequest::InstanceList {} =\u003e self.instance_list(),\n            actual::DesktopRequest::InstanceCreate {\n                card_id,\n                name,\n                trigger_kind,\n                interval_secs,\n                inputs,\n                missed_ask_threshold,\n            } =\u003e {\n                self.instance_create(\n                    \u0026card_id,\n                    \u0026name,\n                    \u0026trigger_kind,\n                    interval_secs,\n                    inputs,\n                    missed_ask_threshold,\n                    trace.as_ref(),\n                )\n                .await\n            }\n            actual::DesktopRequest::InstanceUpdateInputs {\n                instance_id,\n                inputs,\n            } =\u003e {\n                self.instance_update_inputs(\u0026instance_id, inputs, trace.as_ref())\n                    .await\n            }\n            actual::DesktopRequest::InstanceToggle {\n                instance_id,\n                action,\n            } =\u003e self.instance_toggle(\u0026instance_id, \u0026action),\n            actual::DesktopRequest::InstanceWake {\n                instance_id,\n                reason,\n            } =\u003e {\n                let reason = reason.unwrap_or_else(|| \"manual_wake\".into());\n                self.run_instance_round(\u0026instance_id, \u0026reason, None, now_epoch_secs(), trace)\n                    .await\n            }\n            actual::DesktopRequest::InstanceResolveMissed {\n                instance_id,\n                decision,\n            } =\u003e {\n                self.instance_resolve_missed(\u0026instance_id, \u0026decision, trace)\n                    .await\n            }\n            actual::DesktopRequest::InstanceDetail { instance_id } =\u003e {\n                self.instance_detail(\u0026instance_id, trace.as_ref())\n            }\n            actual::DesktopRequest::StewardAsk {\n                instance_id,\n                message,\n            } =\u003e self.steward_ask(\u0026instance_id, \u0026message, trace).await,\n        }\n    }\n\n    fn serialize_instance_view(\u0026self, inst: \u0026InstanceRecord) -\u003e Value {\n        let mem_count = self\n            .inner\n            .instances\n            .read_memory(\u0026inst.id)\n            .map(|m| m.rounds.len())\n            .unwrap_or(0);\n        json!({\n            \"id\": inst.id,\n            \"name\": inst.name,\n            \"card_id\": inst.card_id,\n            \"status\": inst.status,\n            \"trigger\": inst.trigger,\n            \"active_inputs\": inst.active_inputs,\n            \"pending_inputs\": inst.pending_inputs,\n            \"has_pending_hot_update\": inst.pending_inputs.is_some(),\n            \"missed_pending_count\": inst.missed_pending_count,\n            \"total_rounds\": inst.total_rounds,\n            \"last_round_id\": inst.last_round_id,\n            \"last_round_status\": inst.last_round_status,\n            \"memory_count\": mem_count,\n            \"notice\": inst.notice,\n            \"policy_overrides\": inst.policy_overrides,\n            \"updated_at_epoch\": inst.updated_at_epoch,\n        })\n    }\n\n    fn instance_list(\u0026self) -\u003e Result\u003cValue, ApiError\u003e {\n        let all = self\n            .inner\n            .instances\n            .load_all()\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let items: Vec\u003cValue\u003e = all\n            .iter()\n            .filter(|inst| self.inner.config.cards.iter().any(|c| c.id == inst.card_id))\n            .map(|inst| self.serialize_instance_view(inst))\n            .collect();\n        Ok(json!({ \"instances\": items, \"now_epoch\": now_epoch_secs() }))\n    }\n\n    #[allow(clippy::too_many_arguments)]\n    async fn instance_create(\n        \u0026self,\n        card_id: \u0026str,\n        name: \u0026str,\n        trigger_kind: \u0026str,\n        interval_secs: Option\u003cu64\u003e,\n        supplied: Map\u003cString, Value\u003e,\n        missed_ask_threshold: Option\u003cu32\u003e,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003cValue, ApiError\u003e {\n        if !actual::is_valid_instance_name(name) {\n            return Err(api_error(\"input.invalid\"));\n        }\n        let card = self.find_card(card_id)?;\n        let (store, path) = (self.inner.cards.clone(), card.path.clone());\n        let snapshot = tokio::task::spawn_blocking(move || store.inspect(\u0026path, true))\n            .await\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        if snapshot[\"validation\"][\"digest\"] != card.digest {\n            return Err(api_error(\"card.changed\"));\n        }\n        let inputs = card\n            .materialize(supplied, \u0026snapshot[\"card\"], \u0026card_rules::value_matches)\n            .map_err(|_| api_error(\"input.invalid\"))?;\n\n        let open_keys: Vec\u003cString\u003e = card.inputs.iter().map(|i| i.key.clone()).collect();\n        let overrides = PolicyOverrides {\n            max_auto_retries: None,\n            missed_ask_threshold,\n            memory_max_entries: None,\n        };\n        let eff_policy = instance_policy::resolve_policy(\n            \u0026self.inner.base_policy,\n            \u0026overrides,\n            self.inner.manager.is_some(),\n            \u0026open_keys,\n            trace,\n        )\n        .map_err(|_| api_error(\"input.invalid\"))?;\n\n        let now = now_epoch_secs();\n        let trigger = match trigger_kind {\n            \"manual\" =\u003e TriggerSpec {\n                kind: TriggerKind::Manual,\n                interval_secs: None,\n                last_run_at_epoch: None,\n                next_due_epoch: None,\n            },\n            \"interval\" =\u003e {\n                let secs = interval_secs.ok_or_else(|| api_error(\"input.invalid\"))?;\n                instance_policy::validate_interval_secs(\u0026self.inner.base_policy, secs)\n                    .map_err(|_| api_error(\"input.invalid\"))?;\n                TriggerSpec {\n                    kind: TriggerKind::Interval,\n                    interval_secs: Some(secs),\n                    last_run_at_epoch: None,\n                    next_due_epoch: Some(instance_scheduler::compute_next_due_after(now, secs)),\n                }\n            }\n            _ =\u003e return Err(api_error(\"input.invalid\")),\n        };\n\n        let seq = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);\n        let id = format!(\"inst-{now}-{seq}\");\n        let record = InstanceRecord {\n            schema: \"relay.instance/1\".into(),\n            id: id.clone(),\n            name: name.trim().to_owned(),\n            card_id: card.id.clone(),\n            card_digest: card.digest.clone(),\n            status: InstanceStatus::Active,\n            trigger,\n            active_inputs: inputs,\n            pending_inputs: None,\n            policy_overrides: PolicyOverrideSnap {\n                max_auto_retries: None,\n                missed_ask_threshold: Some(eff_policy.missed_ask_threshold),\n                memory_max_entries: Some(eff_policy.memory_max_entries),\n            },\n            missed_pending_count: 0,\n            total_rounds: 0,\n            last_round_id: None,\n            last_round_status: None,\n            notice: Some(\"长期实例已就绪，具备独立记忆空间。\".into()),\n            created_at_epoch: now,\n            updated_at_epoch: now,\n        };\n        self.inner\n            .instances\n            .create(\u0026record, trace)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        self.emit_instance_updated(\u0026record.card_id, \u0026record.id, \"active\");\n        Ok(json!({\n            \"instance\": self.serialize_instance_view(\u0026record),\n            \"policy\": eff_policy\n        }))\n    }\n\n    async fn instance_update_inputs(\n        \u0026self,\n        instance_id: \u0026str,\n        supplied: Map\u003cString, Value\u003e,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003cValue, ApiError\u003e {\n        let inst = self\n            .inner\n            .instances\n            .load(instance_id)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let card = self.find_card(\u0026inst.card_id)?;\n        let (store, path) = (self.inner.cards.clone(), card.path.clone());\n        let snapshot = tokio::task::spawn_blocking(move || store.inspect(\u0026path, true))\n            .await\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        if snapshot[\"validation\"][\"digest\"] != card.digest {\n            return Err(api_error(\"card.changed\"));\n        }\n        let validated_inputs = card\n            .materialize(supplied, \u0026snapshot[\"card\"], \u0026card_rules::value_matches)\n            .map_err(|_| api_error(\"input.invalid\"))?;\n        let updated = self\n            .inner\n            .instances\n            .stage_hot_update(instance_id, validated_inputs, trace)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        self.emit_instance_updated(\u0026updated.card_id, \u0026updated.id, \"hot_update_staged\");\n        Ok(json!({ \"instance\": self.serialize_instance_view(\u0026updated) }))\n    }\n\n    fn instance_toggle(\u0026self, instance_id: \u0026str, action: \u0026str) -\u003e Result\u003cValue, ApiError\u003e {\n        let now = now_epoch_secs();\n        let inst = match action {\n            \"pause\" =\u003e {\n                // 先原子落盘 Paused，再向在途轮次广播取消，确保轮次收尾合并时绝不覆盖 Paused。\n                let updated = self\n                    .inner\n                    .instances\n                    .update(instance_id, |inst| {\n                        inst.status = InstanceStatus::Paused;\n                        inst.notice = Some(\"实例已手动暂停，重开 CF 后也将保持暂停。\".into());\n                        inst.updated_at_epoch = now;\n                    })\n                    .map_err(|_| api_error(\"run.unavailable\"))?;\n                if let Some((_, cancel_tx)) = self\n                    .inner\n                    .instance_cancels\n                    .lock()\n                    .unwrap_or_else(|e| e.into_inner())\n                    .get(instance_id)\n                {\n                    let _ = cancel_tx.send(true);\n                }\n                let _ = self.inner.instances.append_log(instance_id, \"paused\", \"用户手动暂停实例\");\n                updated\n            }\n            \"resume\" =\u003e {\n                let updated = self\n                    .inner\n                    .instances\n                    .update(instance_id, |inst| {\n                        inst.status = InstanceStatus::Active;\n                        inst.missed_pending_count = 0;\n                        if inst.trigger.kind == TriggerKind::Interval {\n                            let secs = inst.trigger.interval_secs.unwrap_or(60);\n                            inst.trigger.next_due_epoch =\n                                Some(instance_scheduler::compute_next_due_after(now, secs));\n                        }\n                        inst.notice = Some(\"实例已恢复守护。\".into());\n                        inst.updated_at_epoch = now;\n                    })\n                    .map_err(|_| api_error(\"run.unavailable\"))?;\n                let _ = self.inner.instances.append_log(instance_id, \"resumed\", \"用户手动恢复实例\");\n                updated\n            }\n            _ =\u003e return Err(api_error(\"input.invalid\")),\n        };\n        self.emit_instance_updated(\u0026inst.card_id, \u0026inst.id, action);\n        Ok(json!({ \"instance\": self.serialize_instance_view(\u0026inst) }))\n    }\n\n    async fn instance_resolve_missed(\n        \u0026self,\n        instance_id: \u0026str,\n        decision: \u0026str,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e Result\u003cValue, ApiError\u003e {\n        let mut inst = self\n            .inner\n            .instances\n            .load(instance_id)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let now = now_epoch_secs();\n        match decision {\n            \"skip_to_next\" =\u003e {\n                inst.status = InstanceStatus::Active;\n                inst.missed_pending_count = 0;\n                if inst.trigger.kind == TriggerKind::Interval {\n                    let secs = inst.trigger.interval_secs.unwrap_or(60);\n                    inst.trigger.next_due_epoch =\n                        Some(instance_scheduler::compute_next_due_after(now, secs));\n                }\n                inst.notice = Some(\"已跳过离线漏跑轮次，继续按计划等待下一轮。\".into());\n                inst.updated_at_epoch = now;\n                self.inner\n                    .instances\n                    .save(\u0026inst)\n                    .map_err(|_| api_error(\"run.unavailable\"))?;\n                let _ = self\n                    .inner\n                    .instances\n                    .append_log(instance_id, \"missed_skipped\", \"用户确认跳过离线漏跑，等待下一轮\");\n                self.emit_instance_updated(\u0026inst.card_id, \u0026inst.id, \"active\");\n                Ok(json!({ \"instance\": self.serialize_instance_view(\u0026inst) }))\n            }\n            \"catch_up_once\" =\u003e {\n                inst.status = InstanceStatus::Active;\n                inst.missed_pending_count = 0;\n                inst.updated_at_epoch = now;\n                self.inner\n                    .instances\n                    .save(\u0026inst)\n                    .map_err(|_| api_error(\"run.unavailable\"))?;\n                let _ = self\n                    .inner\n                    .instances\n                    .append_log(instance_id, \"missed_confirmed_catchup\", \"用户确认补跑一轮\");\n                self.run_instance_round(\n                    instance_id,\n                    \"confirmed_catchup\",\n                    Some(\"已按您的确认补跑 1 轮并恢复后续计划。\".into()),\n                    now,\n                    trace,\n                )\n                .await\n            }\n            _ =\u003e Err(api_error(\"input.invalid\")),\n        }\n    }\n\n    fn instance_detail(\u0026self, instance_id: \u0026str, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Result\u003cValue, ApiError\u003e {\n        let inst = self\n            .inner\n            .instances\n            .load(instance_id)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let card = self.find_card(\u0026inst.card_id)?;\n        let open_keys: Vec\u003cString\u003e = card.inputs.iter().map(|i| i.key.clone()).collect();\n        let overrides = PolicyOverrides {\n            max_auto_retries: inst.policy_overrides.max_auto_retries,\n            missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,\n            memory_max_entries: inst.policy_overrides.memory_max_entries,\n        };\n        let eff_policy = instance_policy::resolve_policy(\n            \u0026self.inner.base_policy,\n            \u0026overrides,\n            self.inner.manager.is_some(),\n            \u0026open_keys,\n            trace,\n        )\n        .map_err(|_| api_error(\"run.unavailable\"))?;\n        let memory = self\n            .inner\n            .instances\n            .read_memory(instance_id)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let logs = self\n            .inner\n            .instances\n            .read_recent_logs(instance_id, 50)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        Ok(json!({\n            \"instance\": self.serialize_instance_view(\u0026inst),\n            \"policy\": eff_policy,\n            \"memory\": memory,\n            \"logs\": logs,\n            \"rolling_vault\": {\n                \"enabled\": self.inner.instance_manager.is_some(),\n                \"max_slots\": crate::records_vault::MAX_SLOTS,\n            },\n        }))\n    }\n\n    async fn steward_ask(\n        \u0026self,\n        instance_id: \u0026str,\n        message: \u0026str,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e Result\u003cValue, ApiError\u003e {\n        let trimmed = message.trim();\n        if trimmed.is_empty() || trimmed.chars().count() \u003e 2000 {\n            return Err(api_error(\"input.invalid\"));\n        }\n        let inst = self\n            .inner\n            .instances\n            .load(instance_id)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let card = self.find_card(\u0026inst.card_id)?.clone();\n        let open_keys: Vec\u003cString\u003e = card.inputs.iter().map(|i| i.key.clone()).collect();\n        let overrides = PolicyOverrides {\n            max_auto_retries: inst.policy_overrides.max_auto_retries,\n            missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,\n            memory_max_entries: inst.policy_overrides.memory_max_entries,\n        };\n        let eff_policy = instance_policy::resolve_policy(\n            \u0026self.inner.base_policy,\n            \u0026overrides,\n            self.inner.manager.is_some(),\n            \u0026open_keys,\n            trace.as_ref(),\n        )\n        .map_err(|_| api_error(\"run.unavailable\"))?;\n        let memory = self\n            .inner\n            .instances\n            .read_memory(instance_id)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let logs = self\n            .inner\n            .instances\n            .read_recent_logs(instance_id, 50)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n\n        let public_view = instance_steward::build_public_view(\n            \u0026inst,\n            \u0026eff_policy,\n            \u0026open_keys,\n            \u0026memory,\n            \u0026logs,\n            None,\n        );\n        let (reply, approved_action) =\n            instance_steward::handle_natural_language(\u0026public_view, trimmed, trace.as_ref())\n                .await\n                .map_err(|_| api_error(\"run.unavailable\"))?;\n\n        if let Some(action) = approved_action {\n            match action {\n                StewardAction::PauseInstance =\u003e {\n                    let _ = self.instance_toggle(instance_id, \"pause\")?;\n                }\n                StewardAction::ResumeInstance =\u003e {\n                    let _ = self.instance_toggle(instance_id, \"resume\")?;\n                }\n                StewardAction::StagePublicHotUpdate { updates } =\u003e {\n                    let _ = self\n                        .instance_update_inputs(instance_id, updates, trace.as_ref())\n                        .await?;\n                }\n                StewardAction::WakeRound =\u003e {\n                    let _ = self\n                        .run_instance_round(\n                            instance_id,\n                            \"steward_wake\",\n                            None,\n                            now_epoch_secs(),\n                            trace.clone(),\n                        )\n                        .await?;\n                }\n                StewardAction::ResolveMissedCatchUp =\u003e {\n                    let _ = self\n                        .instance_resolve_missed(instance_id, \"catch_up_once\", trace.clone())\n                        .await?;\n                }\n                StewardAction::ResolveMissedSkip =\u003e {\n                    let _ = self\n                        .instance_resolve_missed(instance_id, \"skip_to_next\", trace.clone())\n                        .await?;\n                }\n                StewardAction::InspectPublicStatus\n                | StewardAction::LimitedFallback { .. }\n                | StewardAction::SearchWebMaterial { .. }\n                | StewardAction::RefuseForbidden { .. } =\u003e {}\n            }\n        }\n\n        let log_kind = if reply.boundary_denied {\n            \"steward_denied\"\n        } else {\n            \"steward_reply\"\n        };\n        let _ = self.inner.instances.append_log(\n            instance_id,\n            log_kind,\n            \u0026format!(\"管家处理指令「{}」→ {}\", trimmed, reply.executed_action),\n        );\n        let latest = self\n            .inner\n            .instances\n            .load(instance_id)\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        self.emit_instance_updated(\u0026latest.card_id, \u0026latest.id, log_kind);\n        Ok(json!({\n            \"reply\": reply,\n            \"instance\": self.serialize_instance_view(\u0026latest),\n        }))\n    }\n\n    async fn run_instance_round(\n        \u0026self,\n        instance_id: \u0026str,\n        trigger_reason: \u0026str,\n        custom_notice: Option\u003cString\u003e,\n        now_epoch: u64,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e Result\u003cValue, ApiError\u003e {\n        let manager = self\n            .inner\n            .instance_manager\n            .as_ref()\n            .ok_or_else(|| api_error(\"run.denied\"))?\n            .clone();\n\n        // 同实例并发防重入闸门：已有在途轮次时直接拒为 instance.busy，绝不覆盖或误取消正在跑的轮次。\n        let token = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);\n        let (cancel_tx, cancel_rx) = watch::channel(self.inner.closed.load(Ordering::Acquire));\n        {\n            let mut cancels = self\n                .inner\n                .instance_cancels\n                .lock()\n                .unwrap_or_else(|e| e.into_inner());\n            if cancels.contains_key(instance_id) {\n                return Err(api_error(\"instance.busy\"));\n            }\n            cancels.insert(instance_id.to_owned(), (token, cancel_tx));\n        }\n        let _run_guard = InstanceRunGuard {\n            cancels: self.inner.instance_cancels.clone(),\n            instance_id: instance_id.to_owned(),\n            token,\n        };\n\n        let (inst, active_inputs, hot_applied) = self\n            .inner\n            .instances\n            .commit_inputs_for_round(instance_id, trace.as_ref())\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        let card = self.find_card(\u0026inst.card_id)?.clone();\n\n        let open_keys: Vec\u003cString\u003e = card.inputs.iter().map(|i| i.key.clone()).collect();\n        let overrides = PolicyOverrides {\n            max_auto_retries: inst.policy_overrides.max_auto_retries,\n            missed_ask_threshold: inst.policy_overrides.missed_ask_threshold,\n            memory_max_entries: inst.policy_overrides.memory_max_entries,\n        };\n        let eff_policy = instance_policy::resolve_policy(\n            \u0026self.inner.base_policy,\n            \u0026overrides,\n            true,\n            \u0026open_keys,\n            trace.as_ref(),\n        )\n        .map_err(|_| api_error(\"run.unavailable\"))?;\n\n        let round_no = inst.total_rounds + 1;\n        let max_attempts = 1 + eff_policy.max_auto_retries;\n        let mut attempts_used: u32 = 0;\n        let mut round_id = String::new();\n        let mut report = Value::Null;\n        let mut status = String::from(\"failed\");\n\n        for attempt in 0..max_attempts {\n            attempts_used = attempt + 1;\n            let seq = INSTANCE_SEQ.fetch_add(1, Ordering::Relaxed);\n            round_id = if attempt == 0 {\n                format!(\"{}-r{}-{}-{}\", inst.id, round_no, now_epoch, seq)\n            } else {\n                format!(\"{}-r{}-try{}-{}-{}\", inst.id, round_no, attempts_used, now_epoch, seq)\n            };\n            let _ = self.inner.instances.append_log(\n                instance_id,\n                if attempt == 0 { \"round_started\" } else { \"round_auto_retry\" },\n                \u0026format!(\n                    \"触发第 {} 轮执行（第 {} 次尝试，原因：{trigger_reason}，单号：{round_id}）\",\n                    round_no, attempts_used\n                ),\n            );\n            let result = manager\n                .call_traced(\n                    round_id.clone(),\n                    card.path.clone(),\n                    active_inputs.clone(),\n                    Some(card.digest.clone()),\n                    wait_instance_cancel(cancel_rx.clone()),\n                    trace.clone(),\n                )\n                .await\n                .map_err(|_| api_error(\"run.unavailable\"))?;\n            report = result\n                .structured_content\n                .unwrap_or_else(|| json!({\"status\": \"failed\", \"error\": {\"code\": \"run.unavailable\"}}));\n            status = report[\"status\"].as_str().unwrap_or(\"unknown\").to_owned();\n            if status != \"failed\" {\n                break;\n            }\n            let err_code = report[\"error\"][\"code\"].as_str().unwrap_or(\"\");\n            let retryable = !matches!(\n                err_code,\n                \"run.binding\"\n                    | \"run.denied\"\n                    | \"run.storage\"\n                    | \"run.capacity\"\n                    | \"card.changed\"\n                    | \"run.card_changed\"\n                    | \"run.inputs\"\n                    | \"run.arguments\"\n                    | \"run.cancelled\"\n                    | \"run.timeout\"\n                    | \"unknown\"\n            );\n            if !retryable || attempt + 1 \u003e= max_attempts {\n                break;\n            }\n        }\n        drop(_run_guard);\n\n        // 严格诚实存证：只有真实落盘且拿到 record_path 的轮次才标 verified，绝不虚报。\n        let integrity = if report.get(\"record_path\").is_some() {\n            \"verified\"\n        } else {\n            \"not_recorded\"\n        };\n        let projected = project_run_report(\u0026card, \u0026round_id, \u0026report, integrity);\n\n        let mut steward_diagnosis = None;\n        let mut diag_notice: Option\u003cString\u003e = None;\n        if status == \"unknown\" || status == \"failed\" {\n            let err_code = if status == \"unknown\" {\n                \"unknown\"\n            } else {\n                report[\"error\"][\"code\"].as_str().unwrap_or(\"run.failed\")\n            };\n            let mem_snap = self\n                .inner\n                .instances\n                .read_memory(instance_id)\n                .unwrap_or_else(|_| crate::instance_store::InstanceMemory {\n                    schema: \"relay.instance-memory/1\".into(),\n                    instance_id: inst.id.clone(),\n                    rounds: Vec::new(),\n                    facts: BTreeMap::new(),\n                });\n            let log_snap = self\n                .inner\n                .instances\n                .read_recent_logs(instance_id, 20)\n                .unwrap_or_default();\n            let latest_snap = self.inner.instances.load(instance_id).unwrap_or(inst.clone());\n            let view = instance_steward::build_public_view(\n                \u0026latest_snap,\n                \u0026eff_policy,\n                \u0026open_keys,\n                \u0026mem_snap,\n                \u0026log_snap,\n                None,\n            );\n            let diag = instance_steward::diagnose_failure_with_attempts(\n                \u0026view,\n                err_code,\n                attempts_used,\n                trace.as_ref(),\n            );\n            diag_notice = Some(format!(\"{} {}\", diag.summary, diag.recommended_action));\n            let _ = self.inner.instances.append_log(\n                instance_id,\n                \"steward_diagnosis\",\n                \u0026diag.summary,\n            );\n            steward_diagnosis = Some(diag);\n        }\n\n        // 在互斥锁内重新读取最新档案并做局部字段合并：若运行期间用户点了“暂停”，坚决保留 Paused 状态。\n        let round_id_for_merge = round_id.clone();\n        let status_for_merge = status.clone();\n        let saved_inst = self\n            .inner\n            .instances\n            .update(instance_id, |latest| {\n                latest.total_rounds += 1;\n                latest.last_round_id = Some(round_id_for_merge.clone());\n                latest.last_round_status = Some(status_for_merge.clone());\n                latest.trigger.last_run_at_epoch = Some(now_epoch);\n                if latest.trigger.kind == TriggerKind::Interval {\n                    let secs = latest.trigger.interval_secs.unwrap_or(60);\n                    latest.trigger.next_due_epoch =\n                        Some(instance_scheduler::compute_next_due_after(now_epoch, secs));\n                }\n                if latest.status != InstanceStatus::Paused {\n                    if let Some(msg) = diag_notice.take() {\n                        latest.status = InstanceStatus::NeedsAttention;\n                        latest.notice = Some(msg);\n                    } else if let Some(msg) = custom_notice {\n                        latest.notice = Some(msg);\n                    } else if hot_applied {\n                        latest.notice = Some(\"热更新参数已在本轮自动生效并完成执行。\".into());\n                    } else {\n                        latest.notice = Some(format!(\"最近一轮（{round_id_for_merge}）状态：{status_for_merge}\"));\n                    }\n                }\n                latest.updated_at_epoch = now_epoch;\n            })\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n\n        let mem_entry = MemoryRoundEntry {\n            round_id: round_id.clone(),\n            timestamp_epoch: now_epoch,\n            trigger_reason: trigger_reason.to_owned(),\n            status: status.clone(),\n            inputs_used: active_inputs,\n            outputs_summary: projected[\"outputs\"].clone(),\n            note: if hot_applied {\n                Some(\"本轮应用了热更新参数\".into())\n            } else {\n                None\n            },\n            integrity: Some(integrity.to_owned()),\n            record_path: report\n                .get(\"record_path\")\n                .and_then(Value::as_str)\n                .map(str::to_owned),\n        };\n        let _ = self.inner.instances.append_memory_round(\n            instance_id,\n            mem_entry,\n            eff_policy.memory_max_entries,\n            trace.as_ref(),\n        );\n        let _ = self.inner.instances.append_log(\n            instance_id,\n            \"round_finished\",\n            \u0026format!(\n                \"第 {} 轮结束（单号：{round_id}，状态：{status}，尝试 {attempts_used} 次）\",\n                saved_inst.total_rounds\n            ),\n        );\n\n        // 也把记录登记到单次运行会话表（R4e）里，方便按 request_id 统一查看\n        self.inner\n            .sessions\n            .register_completed(round_id.clone(), card.id.clone(), report);\n        self.emit_instance_updated(\u0026card.id, \u0026saved_inst.id, \u0026status);\n\n        Ok(json!({\n            \"instance\": self.serialize_instance_view(\u0026saved_inst),\n            \"round\": projected,\n            \"hot_update_applied\": hot_applied,\n            \"attempts\": attempts_used,\n            \"steward_diagnosis\": steward_diagnosis,\n        }))\n    }\n\n    async fn catalog(\u0026self) -\u003e Result\u003cValue, ApiError\u003e {\n        let cards: Vec\u003cValue\u003e = self\n            .inner\n            .config\n            .cards\n            .iter()\n            .map(|c| {\n                json!({\n                    \"id\": c.id,\n                    \"title\": c.title,\n                    \"digest\": c.digest,\n                    \"inputs\": c.inputs,\n                    \"outputs\": c.outputs,\n                })\n            })\n            .collect();\n        let entries = self.inner.sessions.list_entries();\n        let mut runs = Vec::new();\n        for (id, card_id) in entries {\n            let status = self\n                .read(self.find_card(\u0026card_id)?, \u0026id)\n                .await\n                .map(|v| v[\"status\"].clone())\n                .unwrap_or(json!(\"unknown\"));\n            runs.push(json!({\"card_id\": card_id, \"request_id\": id, \"status\": status}));\n        }\n        Ok(json!({\n            \"role\": self.inner.role.as_str(),\n            \"can_run\": self.inner.manager.is_some(),\n            \"cards\": cards,\n            \"runs\": runs\n        }))\n    }\n\n    async fn inspect(\u0026self, card_id: \u0026str) -\u003e Result\u003cValue, ApiError\u003e {\n        let card = self.find_card(card_id)?;\n        let (store, path) = (self.inner.cards.clone(), card.path.clone());\n        let value = tokio::task::spawn_blocking(move || store.inspect(\u0026path, true))\n            .await\n            .map_err(|_| api_error(\"run.unavailable\"))?;\n        if value[\"validation\"][\"digest\"] != card.digest {\n            return Err(api_error(\"card.changed\"));\n        }\n        Ok(value)\n    }\n\n    async fn read(\u0026self, card: \u0026DesktopCard, id: \u0026str) -\u003e Result\u003cValue, ApiError\u003e {\n        let spec = card_spec(card);\n        self.inner\n            .sessions\n            .read(\n                \u0026spec,\n                id,\n                self.inner.manager.as_ref(),\n                \u0026self.inner.records,\n                |report, integrity| project_run_report(card, id, report, integrity),\n            )\n            .await\n            .map_err(api_error)\n    }\n\n    async fn start(\n        \u0026self,\n        card: \u0026DesktopCard,\n        id: String,\n        supplied: Map\u003cString, Value\u003e,\n    ) -\u003e Result\u003cValue, ApiError\u003e {\n        let spec = card_spec(card);\n        let events_tx = self.inner.events_tx.clone();\n        let emit_event: Arc\u003cdyn Fn(SessionPushEvent) + Send + Sync\u003e = Arc::new(move |ev| {\n            let _ = events_tx.send(DesktopPushEvent {\n                kind: ev.kind,\n                card_id: ev.card_id,\n                request_id: ev.request_id,\n                step_id: ev.step_id,\n                status: ev.status,\n            });\n        });\n        let run_id = id.clone();\n        self.inner\n            .sessions\n            .start(\n                \u0026spec,\n                id,\n                supplied,\n                \u0026self.inner.cards,\n                self.inner.manager.as_ref(),\n                \u0026self.inner.records,\n                \u0026self.inner.closed,\n                |sup, contract| card.materialize(sup, contract, \u0026card_rules::value_matches),\n                |report, integrity| project_run_report(card, \u0026run_id, report, integrity),\n                emit_event,\n            )\n            .await\n            .map_err(api_error)\n    }\n\n    pub async fn shutdown(\u0026self) -\u003e bool {\n        self.inner.closed.store(true, Ordering::Release);\n        let _ = self.inner.scheduler_stop.send(true);\n        // 取消所有正在运行的长期实例轮次\n        let active_cancels: Vec\u003c_\u003e = self\n            .inner\n            .instance_cancels\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .values()\n            .map(|(_, tx)| tx.clone())\n            .collect();\n        for tx in active_cancels {\n            let _ = tx.send(true);\n        }\n        let sched = {\n            self.inner\n                .scheduler_task\n                .lock()\n                .unwrap_or_else(|e| e.into_inner())\n                .take()\n        };\n        if let Some(handle) = sched {\n            let _ = tokio::time::timeout(Duration::from_secs(2), handle).await;\n        }\n        let single_clean = self\n            .inner\n            .sessions\n            .shutdown(self.inner.manager.as_ref())\n            .await;\n        let inst_clean = match \u0026self.inner.instance_manager {\n            Some(m) =\u003e {\n                m.notify_eof();\n                tokio::time::timeout(Duration::from_secs(7), m.shutdown())\n                    .await\n                    .unwrap_or(false)\n            }\n            None =\u003e true,\n        };\n        single_clean \u0026\u0026 inst_clean\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/desktop_host/ports/room.json",
            "text": "{\n  \"id\": \"R4\",\n  \"name\": \"运行实例与管家\",\n  \"status\": \"组合\",\n  \"summary\": \"桌面双端的统一运行宿主与长期实例总控：统筹轻量策略层(R4a)、实例与独立记忆(R4b)、触发与恢复调度(R4c)、默认实例管家(R4d)，并驱动单轮执行引擎(R2)与实时事件广播。\",\n  \"inputs\": [\n    \"relay.desktop/1 配置文件路径与角色标识（Author / Runtime）\",\n    \"桌面前端发来的单次运行与长期实例控制请求\"\n  ],\n  \"outputs\": [\n    \"脱敏投影后的单次运行状态与长期实例详情（含独立记忆、日志与策略摘要）\",\n    \"向 Tauri 窗口实时推送的 DesktopPushEvent 事件流\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"只读打开卡带目录并在启动、inspect 及实例建卡时复验摘要\",\n      \"when\": \"加载配置、查看结构或创建/执行实例时\"\n    },\n    {\n      \"to\": \"R1\",\n      \"kind\": \"call\",\n      \"what\": \"按配置显式加载本机绑定并校验目录不重叠\",\n      \"when\": \"桌面配置启用了 bindings 时\"\n    },\n    {\n      \"to\": \"R2\",\n      \"kind\": \"call\",\n      \"what\": \"以固定摘要驱动单次运行与长期实例的每一轮执行，并在关窗时 7 秒收尾\",\n      \"when\": \"手动运行、定时触发、自动补跑或关闭窗口时\"\n    },\n    {\n      \"to\": \"R3a\",\n      \"kind\": \"call\",\n      \"what\": \"加载历史运行列表并在 read 时复验记录完整性\",\n      \"when\": \"拉取历史列表、读取单次运行状态时\"\n    },\n    {\n      \"to\": \"R4a\",\n      \"kind\": \"call\",\n      \"what\": \"合成三层生效策略并校验定时间隔与阈值边界\",\n      \"when\": \"创建实例、恢复调度或查看实例详情时\"\n    },\n    {\n      \"to\": \"R4b\",\n      \"kind\": \"call\",\n      \"what\": \"持久化实例档案、暂存并提交下一轮热更新参数、追加独立记忆与运行日志\",\n      \"when\": \"实例全生命周期变更与每轮结束后\"\n    },\n    {\n      \"to\": \"R4c\",\n      \"kind\": \"call\",\n      \"what\": \"在重开 CF 时评估自动恢复与漏跑策略，并在守护协程中判定定时到点\",\n      \"when\": \"宿主打开恢复及定时守护轮询时\"\n    },\n    {\n      \"to\": \"R4d\",\n      \"kind\": \"call\",\n      \"what\": \"以公开脱敏视野驱动默认实例管家处理自然语言控制、权限拦截与重试耗尽故障诊断\",\n      \"when\": \"用户向管家发消息或某轮重试耗尽/进入 unknown 时\"\n    },\n    {\n      \"to\": \"R4e\",\n      \"kind\": \"call\",\n      \"what\": \"委托管理单次运行槽位表、准入串行锁、同号重放、实时事件唤醒与关窗 7 秒排空\",\n      \"when\": \"受理 Start / Read / Cancel / Catalog 或关闭窗口时\"\n    },\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"校验配置里声明的 sha256 卡带指纹格式\",\n      \"when\": \"解析 relay.desktop/1 卡片条目时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"规范化 cards_root / runs_root 并校验两目录不重叠与请求号合法\",\n      \"when\": \"启动加载配置及受理桌面请求时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"订阅引擎实时事件，零延迟唤醒并广播步骤与实例状态变更\",\n      \"when\": \"每次运行推进步骤或实例状态更新时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"把“策略裁判(R4a)”、“实例独立记忆与热更新(R4b)”、“触发与恢复调度(R4c)”和“默认实例管家(R4d)”拆成四间子房，本房只做总控装配和事件桥接，点进室内流水线就能一眼看清长期实例怎么运转。\",\n    \"这间房负责什么\": \"打开配置、重开自动恢复、后台定时守护协程、自动重试耗尽转交管家诊断、受理前端 13 项单次/实例/管家操作、安全投影结果与关窗清理。\",\n    \"相邻房间负责什么\": \"R4a/R4b/R4c/R4d 各自承担策略、记忆存储、恢复裁决与自然语言管家；C3 和 R5 分别守住作者端与客户端的窗口权限边界。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/desktop_host/code/impl.rs",
            "text": "//! R4 运行实例与管家 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责 relay.desktop/1 配置校验、公开输入物化、结果投影与错误码收口，以及无 1ms 忙轮询的桌面运行实例状态机数据结构。\n\nuse serde::{Deserialize, Serialize};\nuse serde_json::{Map, Value, json};\nuse std::{\n    collections::BTreeSet,\n    fs::File,\n    io::Read,\n    path::{Path, PathBuf},\n};\n\npub const MAX_CONFIG_BYTES: usize = 262_144;\n\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum DesktopRole {\n    Author,\n    Runtime,\n}\n\nimpl DesktopRole {\n    pub fn as_str(self) -\u003e \u0026'static str {\n        match self {\n            DesktopRole::Author =\u003e \"author\",\n            DesktopRole::Runtime =\u003e \"runtime\",\n        }\n    }\n}\n\n#[derive(Debug, Clone, Serialize)]\npub struct ApiError {\n    pub code: \u0026'static str,\n}\n\npub fn api_error(code: \u0026str) -\u003e ApiError {\n    ApiError {\n        code: match code {\n            \"run.card\" | \"run.card_changed\" | \"card.changed\" =\u003e \"card.changed\",\n            \"run.conflict\" =\u003e \"run.conflict\",\n            \"run.inputs\" | \"run.arguments\" | \"run.limit\" | \"input.invalid\" =\u003e \"input.invalid\",\n            \"run.binding\" | \"run.denied\" =\u003e \"run.denied\",\n            \"run.integrity\" | \"record.integrity\" =\u003e \"record.integrity\",\n            \"operation.denied\" =\u003e \"operation.denied\",\n            \"run.cancelled\" =\u003e \"run.cancelled\",\n            \"run.timeout\" =\u003e \"run.timeout\",\n            \"run.cleanup\" =\u003e \"run.cleanup\",\n            \"run.busy\" =\u003e \"run.busy\",\n            \"instance.busy\" =\u003e \"instance.busy\",\n            \"run.capacity\" =\u003e \"run.capacity\",\n            _ =\u003e \"run.unavailable\",\n        },\n    }\n}\n\n#[derive(Debug, Clone, Deserialize)]\n#[serde(deny_unknown_fields)]\npub struct DesktopConfig {\n    pub schema: String,\n    pub cards_root: PathBuf,\n    pub runs_root: PathBuf,\n    pub bindings: Value,\n    pub cards: Vec\u003cDesktopCard\u003e,\n}\n\n#[derive(Debug, Clone, Deserialize)]\n#[serde(deny_unknown_fields)]\npub struct DesktopCard {\n    pub id: String,\n    pub path: String,\n    pub digest: String,\n    pub title: String,\n    pub inputs: Vec\u003cDesktopInput\u003e,\n    pub fixed_inputs: Map\u003cString, Value\u003e,\n    pub outputs: Vec\u003cDesktopOutput\u003e,\n}\n\n#[derive(Debug, Clone, Deserialize, Serialize)]\n#[serde(deny_unknown_fields)]\npub struct DesktopInput {\n    pub key: String,\n    pub label: String,\n    pub default: String,\n    pub choices: Vec\u003cString\u003e,\n    pub max_chars: usize,\n}\n\n#[derive(Debug, Clone, Deserialize, Serialize)]\n#[serde(deny_unknown_fields)]\npub struct DesktopOutput {\n    pub label: String,\n    pub pointer: String,\n}\n\n#[derive(Debug, Deserialize)]\n#[serde(tag = \"op\", rename_all = \"snake_case\", deny_unknown_fields)]\npub enum DesktopRequest {\n    Catalog {},\n    Inspect {\n        card_id: String,\n    },\n    Start {\n        card_id: String,\n        request_id: String,\n        inputs: Map\u003cString, Value\u003e,\n    },\n    Read {\n        card_id: String,\n        request_id: String,\n    },\n    Cancel {\n        card_id: String,\n        request_id: String,\n    },\n    InstanceList {},\n    InstanceCreate {\n        card_id: String,\n        name: String,\n        trigger_kind: String,\n        interval_secs: Option\u003cu64\u003e,\n        inputs: Map\u003cString, Value\u003e,\n        missed_ask_threshold: Option\u003cu32\u003e,\n    },\n    InstanceUpdateInputs {\n        instance_id: String,\n        inputs: Map\u003cString, Value\u003e,\n    },\n    InstanceToggle {\n        instance_id: String,\n        action: String,\n    },\n    InstanceWake {\n        instance_id: String,\n        reason: Option\u003cString\u003e,\n    },\n    InstanceResolveMissed {\n        instance_id: String,\n        decision: String,\n    },\n    InstanceDetail {\n        instance_id: String,\n    },\n    StewardAsk {\n        instance_id: String,\n        message: String,\n    },\n}\n\n#[derive(Debug, Clone, Serialize)]\npub struct DesktopPushEvent {\n    pub kind: String,\n    pub card_id: String,\n    pub request_id: String,\n    pub step_id: Option\u003cString\u003e,\n    pub status: String,\n}\n\npub fn is_valid_instance_name(name: \u0026str) -\u003e bool {\n    let trimmed = name.trim();\n    !trimmed.is_empty() \u0026\u0026 trimmed.chars().count() \u003c= 80\n}\n\nfn is_valid_text(value: \u0026str) -\u003e bool {\n    !value.is_empty() \u0026\u0026 value.chars().count() \u003c= 120\n}\n\npub fn is_bounded_value(value: \u0026Value) -\u003e bool {\n    fn walk(value: \u0026Value, depth: usize) -\u003e bool {\n        match value {\n            Value::Array(a) =\u003e depth \u003c 32 \u0026\u0026 a.iter().all(|v| walk(v, depth + 1)),\n            Value::Object(o) =\u003e depth \u003c 32 \u0026\u0026 o.values().all(|v| walk(v, depth + 1)),\n            Value::Number(n) =\u003e n\n                .as_f64()\n                .is_some_and(|n| n.is_finite() \u0026\u0026 n.abs() \u003c= 9_007_199_254_740_991.0),\n            _ =\u003e true,\n        }\n    }\n    walk(value, 0) \u0026\u0026 serde_json::to_vec(value).is_ok_and(|v| v.len() \u003c= MAX_CONFIG_BYTES)\n}\n\nimpl DesktopInput {\n    pub fn accepts(\u0026self, value: \u0026str) -\u003e bool {\n        value.chars().count() \u003c= self.max_chars\n            \u0026\u0026 (self.choices.is_empty() || self.choices.iter().any(|s| s == value))\n    }\n}\n\nimpl DesktopCard {\n    pub fn materialize(\n        \u0026self,\n        supplied: Map\u003cString, Value\u003e,\n        contract: \u0026Value,\n        value_matches: \u0026dyn Fn(\u0026Value, \u0026Value) -\u003e bool,\n    ) -\u003e Result\u003cMap\u003cString, Value\u003e, String\u003e {\n        if supplied\n            .keys()\n            .any(|k| !self.inputs.iter().any(|i| \u0026i.key == k))\n        {\n            return Err(\"提交了未在公开表单中声明的输入字段\".into());\n        }\n        let mut result = self.fixed_inputs.clone();\n        for input in \u0026self.inputs {\n            let value = supplied\n                .get(\u0026input.key)\n                .cloned()\n                .unwrap_or_else(|| input.default.clone().into());\n            if !value.as_str().is_some_and(|s| input.accepts(s)) {\n                return Err(format!(\"输入项 `{}` 超出长度或不在可选范围\", input.key));\n            }\n            result.insert(input.key.clone(), value);\n        }\n        if !is_bounded_value(\u0026Value::Object(result.clone())) {\n            return Err(\"展开后的输入对象超出安全上限\".into());\n        }\n        if contract.is_null() {\n            return Ok(result);\n        }\n        if self\n            .inputs\n            .iter()\n            .any(|i| contract[\"inputs\"][\u0026i.key][\"type\"] != \"string\")\n        {\n            return Err(\"公开桌面表单项必须对应卡带中 string 类型的输入\".into());\n        }\n        for output in \u0026self.outputs {\n            let tail = output\n                .pointer\n                .strip_prefix(\"/outputs/\")\n                .ok_or_else(|| \"输出指针必须以 /outputs/ 开头\".to_owned())?;\n            let name = tail\n                .split('/')\n                .next()\n                .ok_or_else(|| \"输出指针缺少字段名\".to_owned())?\n                .replace(\"~1\", \"/\")\n                .replace(\"~0\", \"~\");\n            let output_type = contract[\"outputs\"]\n                .get(\u0026name)\n                .ok_or_else(|| format!(\"输出指针引用的 `{name}` 不存在于卡带输出中\"))?[\"type\"]\n                .as_str();\n            if !tail.contains('/') \u0026\u0026 matches!(output_type, Some(\"object\" | \"array\")) {\n                return Err(\"公开结果展示只能指向叶子标量值，不能直接暴露整块对象或数组\".into());\n            }\n        }\n        let declarations = contract[\"inputs\"]\n            .as_object()\n            .ok_or_else(|| \"卡带缺少 inputs 定义\".to_owned())?;\n        if result.keys().any(|k| !declarations.contains_key(k)) {\n            return Err(\"固定输入包含卡带未声明的键\".into());\n        }\n        for (name, spec) in declarations {\n            let Some(value) = result.get(name) else {\n                if spec[\"required\"] == true {\n                    return Err(format!(\"缺少必填输入 `{name}`\"));\n                }\n                continue;\n            };\n            if !value_matches(value, \u0026spec[\"type\"]) {\n                return Err(format!(\"输入 `{name}` 类型与卡带声明不符\"));\n            }\n        }\n        Ok(result)\n    }\n}\n\npub struct ConfigDeps\u003c'a\u003e {\n    pub is_valid_id: \u0026'a dyn Fn(\u0026str) -\u003e bool,\n    pub is_digest: \u0026'a dyn Fn(\u0026str) -\u003e bool,\n    pub canonical_dir: \u0026'a dyn Fn(\u0026Path) -\u003e Result\u003cPathBuf, String\u003e,\n    pub paths_overlap: \u0026'a dyn Fn(\u0026Path, \u0026Path) -\u003e bool,\n    pub value_matches: \u0026'a dyn Fn(\u0026Value, \u0026Value) -\u003e bool,\n}\n\npub fn load_config_core(\n    path: \u0026Path,\n    inspect_card: \u0026dyn Fn(\u0026Path, \u0026str) -\u003e Result\u003cValue, String\u003e,\n    deps: \u0026ConfigDeps\u003c'_\u003e,\n) -\u003e Result\u003cDesktopConfig, String\u003e {\n    if !path.is_absolute() {\n        return Err(\"桌面配置文件路径必须是绝对路径\".into());\n    }\n    let file = File::open(path).map_err(|e| format!(\"打开桌面配置文件失败：{e}\"))?;\n    if !file\n        .metadata()\n        .map_err(|e| format!(\"读取配置元数据失败：{e}\"))?\n        .is_file()\n    {\n        return Err(\"桌面配置路径不是普通文件\".into());\n    }\n    let mut raw = Vec::new();\n    file.take((MAX_CONFIG_BYTES + 1) as u64)\n        .read_to_end(\u0026mut raw)\n        .map_err(|e| format!(\"读取桌面配置内容失败：{e}\"))?;\n    if raw.len() \u003e MAX_CONFIG_BYTES {\n        return Err(\"桌面配置文件超过 256 KiB 上限\".into());\n    }\n    let mut config: DesktopConfig =\n        serde_json::from_slice(\u0026raw).map_err(|e| format!(\"解析 relay.desktop/1 失败：{e}\"))?;\n    if config.schema != \"relay.desktop/1\" || !(1..=32).contains(\u0026config.cards.len()) {\n        return Err(\"配置 schema 必须为 relay.desktop/1 且包含 1~32 张卡带\".into());\n    }\n    config.cards_root = (deps.canonical_dir)(\u0026config.cards_root)?;\n    config.runs_root = (deps.canonical_dir)(\u0026config.runs_root)?;\n    if (deps.paths_overlap)(\u0026config.cards_root, \u0026config.runs_root) {\n        return Err(\"cards_root 与 runs_root 不得重叠\".into());\n    }\n    if !config.bindings.is_null()\n        \u0026\u0026 !config\n            .bindings\n            .as_str()\n            .is_some_and(|p| Path::new(p).is_absolute())\n    {\n        return Err(\"bindings 必须为 null 或绝对路径字符串\".into());\n    }\n\n    let (mut ids, mut digests) = (BTreeSet::new(), BTreeSet::new());\n    for card in \u0026mut config.cards {\n        if !(deps.is_valid_id)(\u0026card.id)\n            || !ids.insert(card.id.clone())\n            || !digests.insert(card.digest.clone())\n            || !is_valid_text(\u0026card.title)\n            || card.inputs.len() \u003e 64\n            || card.outputs.len() \u003e 64\n            || !(deps.is_digest)(\u0026card.digest)\n        {\n            return Err(format!(\"卡带条目 `{}` 标识、标题或摘要不合法\", card.id));\n        }\n        let inspected = inspect_card(\u0026config.cards_root, \u0026card.path)?;\n        if inspected[\"error\"][\"code\"] == \"card.io\" {\n            return Err(format!(\"无法读取卡带 `{}`\", card.path));\n        }\n        let contract = if inspected[\"validation\"][\"digest\"] == card.digest {\n            inspected[\"card\"].clone()\n        } else {\n            Value::Null\n        };\n        let mut keys = BTreeSet::new();\n        for input in \u0026card.inputs {\n            if !keys.insert(\u0026input.key)\n                || card.fixed_inputs.contains_key(\u0026input.key)\n                || !is_valid_text(\u0026input.label)\n                || !(1..=4096).contains(\u0026input.max_chars)\n                || !input.accepts(\u0026input.default)\n                || input\n                    .choices\n                    .iter()\n                    .any(|s| s.chars().count() \u003e input.max_chars)\n            {\n                return Err(format!(\"卡带 `{}` 输入项 `{}` 配置不合法\", card.id, input.key));\n            }\n        }\n        for output in \u0026card.outputs {\n            let tail = output\n                .pointer\n                .strip_prefix(\"/outputs/\")\n                .ok_or_else(|| \"输出指针必须以 /outputs/ 开头\".to_owned())?;\n            let bad_escape = tail.split('/').any(|s| {\n                let mut chars = s.chars();\n                while let Some(c) = chars.next() {\n                    if c == '~' \u0026\u0026 !matches!(chars.next(), Some('0' | '1')) {\n                        return true;\n                    }\n                }\n                false\n            });\n            if !is_valid_text(\u0026output.label) || bad_escape {\n                return Err(format!(\"卡带 `{}` 输出指针 `{}` 转义非法\", card.id, output.pointer));\n            }\n        }\n        card.materialize(Map::new(), \u0026contract, deps.value_matches)?;\n    }\n    Ok(config)\n}\n\n/// 把底层运行报告安全投影给桌面界面：仅暴露配置允许的标量输出和步骤状态枚举，绝不泄露敏感参数或本机路径。\npub fn project_run_report(card: \u0026DesktopCard, id: \u0026str, report: \u0026Value, integrity: \u0026str) -\u003e Value {\n    let raw_status = match report[\"status\"].as_str() {\n        Some(s @ (\"running\" | \"succeeded\" | \"failed\" | \"unknown\" | \"rejected\" | \"cancelled\")) =\u003e s,\n        _ =\u003e \"unknown\",\n    };\n    let mut outputs = Vec::new();\n    let mut failure = report\n        .get(\"error\")\n        .map(|e| api_error(e[\"code\"].as_str().unwrap_or(\"\")));\n    let mut status = if raw_status == \"succeeded\"\n        \u0026\u0026 (report[\"cleanup_unconfirmed\"] == true || integrity != \"verified\" || failure.is_some())\n    {\n        \"unknown\"\n    } else {\n        raw_status\n    };\n    if status == \"succeeded\" \u0026\u0026 integrity == \"verified\" \u0026\u0026 failure.is_none() {\n        for output in \u0026card.outputs {\n            match report\n                .pointer(\u0026output.pointer)\n                .filter(|v| !v.is_object() \u0026\u0026 !v.is_array())\n            {\n                Some(value) =\u003e outputs.push(json!({\"label\": output.label, \"value\": value})),\n                None =\u003e {\n                    outputs.clear();\n                    status = \"failed\";\n                    failure = Some(api_error(\"run.unavailable\"));\n                    break;\n                }\n            }\n        }\n    } else if status != \"running\" \u0026\u0026 failure.is_none() {\n        failure = Some(api_error(\"run.unavailable\"));\n    }\n\n    let steps: Vec\u003cValue\u003e = report[\"steps\"]\n        .as_array()\n        .map(|arr| {\n            arr.iter()\n                .filter_map(|s| {\n                    let step_id = s.get(\"id\")?.as_str()?;\n                    let step_status = s.get(\"status\")?.as_str().unwrap_or(\"not_started\");\n                    Some(json!({\"id\": step_id, \"status\": step_status}))\n                })\n                .collect()\n        })\n        .unwrap_or_default();\n\n    json!({\n        \"card_id\": card.id,\n        \"request_id\": id,\n        \"status\": status,\n        \"integrity\": integrity,\n        \"steps\": steps,\n        \"outputs\": outputs,\n        \"error\": failure\n    })\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/desktop_host/docs/room.md",
            "text": "# 运行实例与管家（R4）\n\n这间房是双桌面背后的总控车间，内部按单一状态机边界拆为五间子房协同运转：\n\n- **R4e 单次运行会话**：专管桌面端单次运行，落盘至主 `R3a` 32 永久槽位（与长期实例通道隔离，互不阻塞也不互占槽位；每个通道内部均保持单活动运行）。\n- **长期实例独立滚动存证**：使用 `R2::new_rolling_persistent` + 同级 `\u003cruns_root\u003e-instance-records` 滚动存证库，每轮真实落盘 `record.json` 与产物导入，严格只有存在 `record_path` 时才标 `verified`（绝不虚报），并把每轮 `integrity` / `record_path` 与 `rolling_vault` 状态同步写入独立实例记忆供 `R5` 客户运行台展示，同时支持无限轮次不撞 32 槽天花板。\n- **同实例并发互斥、暂停保护与精准诊断**：同实例已有在途轮次时新触发直接拒为 `instance.busy`（绝不误取消正在跑的轮次）；`wait_instance_cancel` 仅响应显式 `true`；轮次收尾通过 `R4b::update` 局部合并字段，坚决保留运行期间点下的 `Paused` 状态，并把实际 `attempts_used` 传入 `R4d::diagnose_failure_with_attempts` 防止虚报重试次数。\n"
          }
        ]
      }
    },
    {
      "id": "R4b",
      "name": "实例与独立记忆",
      "status": "已填示例",
      "summary": "管理每个长期实例的专属目录、原子落盘状态（instance.json）、严格隔离的独立跨轮次记忆本（memory.json）、下一轮生效参数热更新与实例运行日志。",
      "inputs": [
        "实例创建档案、公开参数热更新草稿、每轮执行后的结果摘要与日志条目"
      ],
      "outputs": [
        "持久化后的实例状态、按轮提交的生效输入、严格归属单实例的记忆本与最近日志"
      ],
      "connections": [
        {
          "to": "B4",
          "kind": "data",
          "what": "校验实例 ID 字符集防止路径穿越",
          "when": "定位每个实例专属子目录前"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录实例创建、热更新暂存、热更新生效与记忆写入轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "同一张卡带建两个长期实例，它们的历史、热更新草稿和记忆绝不能串；单独成房用独立子目录隔离落盘，物理上保证零串扰。",
        "这间房负责什么": "原子保存 instance.json 与 memory.json、把热更新暂存在 pending_inputs 等下一轮启动瞬间提交、追加 events.jsonl 运行日志。",
        "相邻房间负责什么": "R4a 提供记忆条数上限等策略参数，R4c 依据这里记录的 last_round_status 与 next_due_epoch 做恢复判断。"
      },
      "path": "runtime/desktop_host/instance_store",
      "metadata_path": "runtime/desktop_host/instance_store/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R4",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/desktop_host/instance_store/ports/entry.rs",
            "text": "//! R4b 实例与独立记忆 · 连接入口：组合安全 ID 校验(B4)与轨迹录制(B5)，保障同卡带多实例记忆完全隔离。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{safe_fs, telemetry::TraceCollector};\nuse serde_json::{Map, Value, json};\nuse std::path::Path;\n\npub use actual::{\n    InstanceLogEntry, InstanceMemory, InstanceRecord, InstanceStatus, MemoryRoundEntry,\n    PolicyOverrideSnap, TriggerKind, TriggerSpec, now_epoch_secs,\n};\n\nconst CODE_PATH: \u0026str = \"runtime/desktop_host/instance_store/code/impl.rs\";\n\npub struct InstanceStore {\n    core: actual::InstanceStoreCore,\n}\n\nimpl InstanceStore {\n    pub fn open(runs_root: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        Ok(Self {\n            core: actual::InstanceStoreCore::open(runs_root)?,\n        })\n    }\n\n    pub fn create(\u0026self, record: \u0026InstanceRecord, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Result\u003c(), String\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R4b\", CODE_PATH, json!({\"action\": \"create\", \"instance_id\": record.id}));\n        }\n        let res = self.core.create(record, \u0026safe_fs::is_valid_request_id);\n        if let Some(t) = trace {\n            match \u0026res {\n                Ok(()) =\u003e t.exit(\"R4b\", CODE_PATH, json!({\"created\": record.id})),\n                Err(e) =\u003e t.fail(\"R4b\", CODE_PATH, \"R4b\", \"instance.storage\", e),\n            }\n        }\n        res\n    }\n\n    pub fn save(\u0026self, record: \u0026InstanceRecord) -\u003e Result\u003c(), String\u003e {\n        self.core.save(record, \u0026safe_fs::is_valid_request_id)\n    }\n\n    pub fn update\u003cF\u003e(\u0026self, id: \u0026str, mutate: F) -\u003e Result\u003cInstanceRecord, String\u003e\n    where\n        F: FnOnce(\u0026mut InstanceRecord),\n    {\n        self.core.update(id, \u0026safe_fs::is_valid_request_id, mutate)\n    }\n\n    pub fn load(\u0026self, id: \u0026str) -\u003e Result\u003cInstanceRecord, String\u003e {\n        self.core.load(id, \u0026safe_fs::is_valid_request_id)\n    }\n\n    pub fn load_all(\u0026self) -\u003e Result\u003cVec\u003cInstanceRecord\u003e, String\u003e {\n        self.core.load_all(\u0026safe_fs::is_valid_request_id)\n    }\n\n    pub fn stage_hot_update(\n        \u0026self,\n        id: \u0026str,\n        new_inputs: Map\u003cString, Value\u003e,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003cInstanceRecord, String\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R4b\", CODE_PATH, json!({\"action\": \"hot_update_stage\", \"instance_id\": id}));\n        }\n        let res = self.core.stage_hot_update(id, new_inputs, \u0026safe_fs::is_valid_request_id);\n        if let Some(t) = trace {\n            match \u0026res {\n                Ok(_) =\u003e t.exit(\"R4b\", CODE_PATH, json!({\"staged_for_next_round\": true})),\n                Err(e) =\u003e t.fail(\"R4b\", CODE_PATH, \"R4b\", \"instance.storage\", e),\n            }\n        }\n        res\n    }\n\n    pub fn commit_inputs_for_round(\n        \u0026self,\n        id: \u0026str,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003c(InstanceRecord, Map\u003cString, Value\u003e, bool), String\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R4b\", CODE_PATH, json!({\"action\": \"commit_round_inputs\", \"instance_id\": id}));\n        }\n        let res = self.core.commit_inputs_for_round(id, \u0026safe_fs::is_valid_request_id);\n        if let Some(t) = trace {\n            match \u0026res {\n                Ok((_, _, applied)) =\u003e t.exit(\"R4b\", CODE_PATH, json!({\"hot_update_applied\": applied})),\n                Err(e) =\u003e t.fail(\"R4b\", CODE_PATH, \"R4b\", \"instance.storage\", e),\n            }\n        }\n        res\n    }\n\n    pub fn read_memory(\u0026self, id: \u0026str) -\u003e Result\u003cInstanceMemory, String\u003e {\n        self.core.read_memory(id, \u0026safe_fs::is_valid_request_id)\n    }\n\n    pub fn append_memory_round(\n        \u0026self,\n        id: \u0026str,\n        entry: MemoryRoundEntry,\n        max_entries: usize,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003cInstanceMemory, String\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R4b\", CODE_PATH, json!({\"action\": \"append_memory\", \"instance_id\": id, \"round_id\": entry.round_id}));\n        }\n        let res = self\n            .core\n            .append_memory_round(id, entry, max_entries, \u0026safe_fs::is_valid_request_id);\n        if let Some(t) = trace {\n            match \u0026res {\n                Ok(m) =\u003e t.exit(\"R4b\", CODE_PATH, json!({\"memory_rounds\": m.rounds.len()})),\n                Err(e) =\u003e t.fail(\"R4b\", CODE_PATH, \"R4b\", \"instance.memory\", e),\n            }\n        }\n        res\n    }\n\n    pub fn append_log(\u0026self, id: \u0026str, kind: \u0026str, message: \u0026str) -\u003e Result\u003c(), String\u003e {\n        self.core.append_log(id, kind, message, \u0026safe_fs::is_valid_request_id)\n    }\n\n    pub fn read_recent_logs(\u0026self, id: \u0026str, limit: usize) -\u003e Result\u003cVec\u003cInstanceLogEntry\u003e, String\u003e {\n        self.core.read_recent_logs(id, limit, \u0026safe_fs::is_valid_request_id)\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/desktop_host/instance_store/ports/room.json",
            "text": "{\n  \"id\": \"R4b\",\n  \"name\": \"实例与独立记忆\",\n  \"status\": \"已填示例\",\n  \"summary\": \"管理每个长期实例的专属目录、原子落盘状态（instance.json）、严格隔离的独立跨轮次记忆本（memory.json）、下一轮生效参数热更新与实例运行日志。\",\n  \"inputs\": [\n    \"实例创建档案、公开参数热更新草稿、每轮执行后的结果摘要与日志条目\"\n  ],\n  \"outputs\": [\n    \"持久化后的实例状态、按轮提交的生效输入、严格归属单实例的记忆本与最近日志\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"校验实例 ID 字符集防止路径穿越\",\n      \"when\": \"定位每个实例专属子目录前\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录实例创建、热更新暂存、热更新生效与记忆写入轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"同一张卡带建两个长期实例，它们的历史、热更新草稿和记忆绝不能串；单独成房用独立子目录隔离落盘，物理上保证零串扰。\",\n    \"这间房负责什么\": \"原子保存 instance.json 与 memory.json、把热更新暂存在 pending_inputs 等下一轮启动瞬间提交、追加 events.jsonl 运行日志。\",\n    \"相邻房间负责什么\": \"R4a 提供记忆条数上限等策略参数，R4c 依据这里记录的 last_round_status 与 next_due_epoch 做恢复判断。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/desktop_host/instance_store/code/impl.rs",
            "text": "//! R4b 实例与独立记忆 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责每个长期运行实例的独立目录持久化、独立跨轮次记忆本（同卡带多实例绝不串记忆）、\n//! 公开参数“下一轮生效”热更新草稿与提交、以及实例专属运行日志（events.jsonl）。\n\nuse serde::{Deserialize, Serialize};\nuse serde_json::{Map, Value};\nuse std::{\n    collections::BTreeMap,\n    fs::{self, OpenOptions},\n    io::Write,\n    path::{Path, PathBuf},\n    sync::Mutex,\n    time::{SystemTime, UNIX_EPOCH},\n};\n\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(rename_all = \"snake_case\")]\npub enum InstanceStatus {\n    Active,\n    Paused,\n    NeedsAttention,\n}\n\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(rename_all = \"snake_case\")]\npub enum TriggerKind {\n    Manual,\n    Interval,\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct TriggerSpec {\n    pub kind: TriggerKind,\n    pub interval_secs: Option\u003cu64\u003e,\n    pub last_run_at_epoch: Option\u003cu64\u003e,\n    pub next_due_epoch: Option\u003cu64\u003e,\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct PolicyOverrideSnap {\n    pub max_auto_retries: Option\u003cu32\u003e,\n    pub missed_ask_threshold: Option\u003cu32\u003e,\n    pub memory_max_entries: Option\u003cusize\u003e,\n}\n\nimpl Default for PolicyOverrideSnap {\n    fn default() -\u003e Self {\n        Self {\n            max_auto_retries: None,\n            missed_ask_threshold: None,\n            memory_max_entries: None,\n        }\n    }\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct InstanceRecord {\n    pub schema: String,\n    pub id: String,\n    pub name: String,\n    pub card_id: String,\n    pub card_digest: String,\n    pub status: InstanceStatus,\n    pub trigger: TriggerSpec,\n    pub active_inputs: Map\u003cString, Value\u003e,\n    pub pending_inputs: Option\u003cMap\u003cString, Value\u003e\u003e,\n    pub policy_overrides: PolicyOverrideSnap,\n    pub missed_pending_count: u32,\n    pub total_rounds: u64,\n    pub last_round_id: Option\u003cString\u003e,\n    pub last_round_status: Option\u003cString\u003e,\n    pub notice: Option\u003cString\u003e,\n    pub created_at_epoch: u64,\n    pub updated_at_epoch: u64,\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct MemoryRoundEntry {\n    pub round_id: String,\n    pub timestamp_epoch: u64,\n    pub trigger_reason: String,\n    pub status: String,\n    pub inputs_used: Map\u003cString, Value\u003e,\n    pub outputs_summary: Value,\n    pub note: Option\u003cString\u003e,\n    #[serde(default, skip_serializing_if = \"Option::is_none\")]\n    pub integrity: Option\u003cString\u003e,\n    #[serde(default, skip_serializing_if = \"Option::is_none\")]\n    pub record_path: Option\u003cString\u003e,\n}\n\n#[derive(Debug, Clone, Default, Serialize, Deserialize)]\npub struct InstanceMemory {\n    pub schema: String,\n    pub instance_id: String,\n    pub rounds: Vec\u003cMemoryRoundEntry\u003e,\n    pub facts: BTreeMap\u003cString, Value\u003e,\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct InstanceLogEntry {\n    pub timestamp_epoch: u64,\n    pub kind: String,\n    pub message: String,\n}\n\npub fn now_epoch_secs() -\u003e u64 {\n    SystemTime::now()\n        .duration_since(UNIX_EPOCH)\n        .unwrap_or_default()\n        .as_secs()\n}\n\npub struct InstanceStoreCore {\n    root: PathBuf,\n    io_lock: Mutex\u003c()\u003e,\n}\n\nimpl InstanceStoreCore {\n    /// 实例档案存放在 runs_root 同级的 `\u003cruns_root\u003e-instances` 目录，绝不混入 R3a 保险库内部结构。\n    pub fn open(runs_root: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        let base_name = runs_root\n            .file_name()\n            .and_then(|n| n.to_str())\n            .unwrap_or(\"runs\");\n        let root = runs_root.with_file_name(format!(\"{base_name}-instances\"));\n        fs::create_dir_all(\u0026root).map_err(|e| format!(\"创建实例根目录失败：{e}\"))?;\n        Ok(Self {\n            root,\n            io_lock: Mutex::new(()),\n        })\n    }\n\n    fn instance_dir(\u0026self, id: \u0026str, valid_id: \u0026dyn Fn(\u0026str) -\u003e bool) -\u003e Result\u003cPathBuf, String\u003e {\n        if !valid_id(id) {\n            return Err(format!(\"实例 ID `{id}` 不合法\"));\n        }\n        Ok(self.root.join(id))\n    }\n\n    fn atomic_write_json(path: \u0026Path, value: \u0026impl Serialize) -\u003e Result\u003c(), String\u003e {\n        let parent = path.parent().ok_or(\"缺少父目录\")?;\n        fs::create_dir_all(parent).map_err(|e| format!(\"创建目录失败：{e}\"))?;\n        let bytes = serde_json::to_vec_pretty(value).map_err(|e| format!(\"序列化失败：{e}\"))?;\n        let tmp = parent.join(format!(\n            \".{}.tmp-{}\",\n            path.file_name().and_then(|n| n.to_str()).unwrap_or(\"data\"),\n            std::process::id()\n        ));\n        {\n            let mut f = fs::File::create(\u0026tmp).map_err(|e| format!(\"创建临时文件失败：{e}\"))?;\n            f.write_all(\u0026bytes).map_err(|e| format!(\"写入临时文件失败：{e}\"))?;\n            f.sync_all().map_err(|e| format!(\"刷盘临时文件失败：{e}\"))?;\n        }\n        if path.exists() {\n            fs::remove_file(path).map_err(|e| format!(\"替换旧状态文件失败：{e}\"))?;\n        }\n        fs::rename(\u0026tmp, path).map_err(|e| format!(\"原子落盘重命名失败：{e}\"))?;\n        Ok(())\n    }\n\n    pub fn create(\n        \u0026self,\n        record: \u0026InstanceRecord,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003c(), String\u003e {\n        let dir = self.instance_dir(\u0026record.id, valid_id)?;\n        if dir.exists() {\n            return Err(format!(\"实例 `{}` 已存在\", record.id));\n        }\n        fs::create_dir_all(\u0026dir).map_err(|e| format!(\"创建实例目录失败：{e}\"))?;\n        Self::atomic_write_json(\u0026dir.join(\"instance.json\"), record)?;\n        let memory = InstanceMemory {\n            schema: \"relay.instance-memory/1\".into(),\n            instance_id: record.id.clone(),\n            rounds: Vec::new(),\n            facts: BTreeMap::new(),\n        };\n        Self::atomic_write_json(\u0026dir.join(\"memory.json\"), \u0026memory)?;\n        self.append_log(\u0026record.id, \"created\", \u0026format!(\"创建长期实例「{}」\", record.name), valid_id)?;\n        Ok(())\n    }\n\n    pub fn save(\n        \u0026self,\n        record: \u0026InstanceRecord,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003c(), String\u003e {\n        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());\n        let dir = self.instance_dir(\u0026record.id, valid_id)?;\n        if !dir.is_dir() {\n            return Err(format!(\"实例 `{}` 目录不存在\", record.id));\n        }\n        Self::atomic_write_json(\u0026dir.join(\"instance.json\"), record)\n    }\n\n    /// 在互斥锁内原子执行“读取最新实例状态 -\u003e 局部合并修改 -\u003e 原子写回”，避免并发暂停/热更新被旧快照覆盖。\n    pub fn update\u003cF\u003e(\n        \u0026self,\n        id: \u0026str,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n        mutate: F,\n    ) -\u003e Result\u003cInstanceRecord, String\u003e\n    where\n        F: FnOnce(\u0026mut InstanceRecord),\n    {\n        let _guard = self.io_lock.lock().unwrap_or_else(|e| e.into_inner());\n        let dir = self.instance_dir(id, valid_id)?;\n        if !dir.is_dir() {\n            return Err(format!(\"实例 `{id}` 目录不存在\"));\n        }\n        let raw = fs::read(dir.join(\"instance.json\"))\n            .map_err(|e| format!(\"读取实例 `{id}` 状态失败：{e}\"))?;\n        let mut rec: InstanceRecord =\n            serde_json::from_slice(\u0026raw).map_err(|e| format!(\"解析实例 `{id}` 状态失败：{e}\"))?;\n        if rec.schema != \"relay.instance/1\" || rec.id != id {\n            return Err(format!(\"实例 `{id}` 档案校验不通过\"));\n        }\n        mutate(\u0026mut rec);\n        Self::atomic_write_json(\u0026dir.join(\"instance.json\"), \u0026rec)?;\n        Ok(rec)\n    }\n\n    pub fn load(\n        \u0026self,\n        id: \u0026str,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003cInstanceRecord, String\u003e {\n        let dir = self.instance_dir(id, valid_id)?;\n        let raw = fs::read(dir.join(\"instance.json\"))\n            .map_err(|e| format!(\"读取实例 `{id}` 状态失败：{e}\"))?;\n        let rec: InstanceRecord =\n            serde_json::from_slice(\u0026raw).map_err(|e| format!(\"解析实例 `{id}` 状态失败：{e}\"))?;\n        if rec.schema != \"relay.instance/1\" || rec.id != id {\n            return Err(format!(\"实例 `{id}` 档案校验不通过\"));\n        }\n        Ok(rec)\n    }\n\n    pub fn load_all(\u0026self, valid_id: \u0026dyn Fn(\u0026str) -\u003e bool) -\u003e Result\u003cVec\u003cInstanceRecord\u003e, String\u003e {\n        let mut out = Vec::new();\n        let entries = fs::read_dir(\u0026self.root).map_err(|e| format!(\"读取实例目录失败：{e}\"))?;\n        for entry in entries {\n            let entry = entry.map_err(|e| e.to_string())?;\n            if !entry.path().is_dir() {\n                continue;\n            }\n            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {\n                continue;\n            };\n            if !valid_id(\u0026name) || !entry.path().join(\"instance.json\").is_file() {\n                continue;\n            }\n            if let Ok(rec) = self.load(\u0026name, valid_id) {\n                out.push(rec);\n            }\n        }\n        out.sort_by_key(|r| r.created_at_epoch);\n        Ok(out)\n    }\n\n    /// 登记参数热更新草稿（不干扰当前运行中的轮次，下一轮开始时自动生效）。\n    pub fn stage_hot_update(\n        \u0026self,\n        id: \u0026str,\n        new_inputs: Map\u003cString, Value\u003e,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003cInstanceRecord, String\u003e {\n        let mut rec = self.load(id, valid_id)?;\n        rec.pending_inputs = Some(new_inputs);\n        rec.updated_at_epoch = now_epoch_secs();\n        rec.notice = Some(\"已保存参数热更新，将在下一轮执行时自动生效。\".into());\n        self.save(\u0026rec, valid_id)?;\n        self.append_log(id, \"hot_update_staged\", \"已登记公开参数热更新（下一轮生效）\", valid_id)?;\n        Ok(rec)\n    }\n\n    /// 在新一轮启动瞬间把待生效热更新提交为本轮生效参数，并返回本轮实际使用的 inputs 与是否发生了热更新。\n    pub fn commit_inputs_for_round(\n        \u0026self,\n        id: \u0026str,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003c(InstanceRecord, Map\u003cString, Value\u003e, bool), String\u003e {\n        let mut rec = self.load(id, valid_id)?;\n        let hot_applied = if let Some(pending) = rec.pending_inputs.take() {\n            rec.active_inputs = pending;\n            rec.updated_at_epoch = now_epoch_secs();\n            self.save(\u0026rec, valid_id)?;\n            self.append_log(id, \"hot_update_applied\", \"待生效的参数热更新已在本轮自动生效\", valid_id)?;\n            true\n        } else {\n            false\n        };\n        let inputs = rec.active_inputs.clone();\n        Ok((rec, inputs, hot_applied))\n    }\n\n    pub fn read_memory(\n        \u0026self,\n        id: \u0026str,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003cInstanceMemory, String\u003e {\n        let dir = self.instance_dir(id, valid_id)?;\n        let path = dir.join(\"memory.json\");\n        if !path.is_file() {\n            return Ok(InstanceMemory {\n                schema: \"relay.instance-memory/1\".into(),\n                instance_id: id.to_owned(),\n                rounds: Vec::new(),\n                facts: BTreeMap::new(),\n            });\n        }\n        let raw = fs::read(\u0026path).map_err(|e| format!(\"读取实例记忆失败：{e}\"))?;\n        let mem: InstanceMemory =\n            serde_json::from_slice(\u0026raw).map_err(|e| format!(\"解析实例记忆失败：{e}\"))?;\n        if mem.instance_id != id {\n            return Err(\"实例记忆归属 ID 不匹配\".into());\n        }\n        Ok(mem)\n    }\n\n    pub fn append_memory_round(\n        \u0026self,\n        id: \u0026str,\n        entry: MemoryRoundEntry,\n        max_entries: usize,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003cInstanceMemory, String\u003e {\n        let dir = self.instance_dir(id, valid_id)?;\n        let mut mem = self.read_memory(id, valid_id)?;\n        mem.schema = \"relay.instance-memory/1\".into();\n        mem.instance_id = id.to_owned();\n        mem.facts.insert(\"last_round_id\".into(), Value::String(entry.round_id.clone()));\n        mem.facts.insert(\"last_status\".into(), Value::String(entry.status.clone()));\n        mem.facts.insert(\"last_outputs\".into(), entry.outputs_summary.clone());\n        mem.rounds.push(entry);\n        let cap = max_entries.max(1);\n        if mem.rounds.len() \u003e cap {\n            let excess = mem.rounds.len() - cap;\n            mem.rounds.drain(0..excess);\n        }\n        Self::atomic_write_json(\u0026dir.join(\"memory.json\"), \u0026mem)?;\n        Ok(mem)\n    }\n\n    pub fn append_log(\n        \u0026self,\n        id: \u0026str,\n        kind: \u0026str,\n        message: \u0026str,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003c(), String\u003e {\n        let dir = self.instance_dir(id, valid_id)?;\n        let entry = InstanceLogEntry {\n            timestamp_epoch: now_epoch_secs(),\n            kind: kind.to_owned(),\n            message: message.to_owned(),\n        };\n        let line = serde_json::to_string(\u0026entry).map_err(|e| e.to_string())?;\n        let mut f = OpenOptions::new()\n            .create(true)\n            .append(true)\n            .open(dir.join(\"events.jsonl\"))\n            .map_err(|e| format!(\"写入实例日志失败：{e}\"))?;\n        writeln!(f, \"{line}\").map_err(|e| format!(\"追加实例日志失败：{e}\"))?;\n        Ok(())\n    }\n\n    pub fn read_recent_logs(\n        \u0026self,\n        id: \u0026str,\n        limit: usize,\n        valid_id: \u0026dyn Fn(\u0026str) -\u003e bool,\n    ) -\u003e Result\u003cVec\u003cInstanceLogEntry\u003e, String\u003e {\n        let dir = self.instance_dir(id, valid_id)?;\n        let path = dir.join(\"events.jsonl\");\n        if !path.is_file() {\n            return Ok(Vec::new());\n        }\n        let text = fs::read_to_string(\u0026path).map_err(|e| format!(\"读取实例日志失败：{e}\"))?;\n        let mut logs: Vec\u003cInstanceLogEntry\u003e = text\n            .lines()\n            .filter_map(|line| serde_json::from_str::\u003cInstanceLogEntry\u003e(line).ok())\n            .collect();\n        if logs.len() \u003e limit {\n            logs = logs.split_off(logs.len() - limit);\n        }\n        Ok(logs)\n    }\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/desktop_host/instance_store/docs/room.md",
            "text": "# 实例与独立记忆（R4b）\n\n这间房给每一个长期运行实例发一间独立的“个人档案柜”（`\u003cruns_root\u003e-instances/\u003c实例ID\u003e/`），里面放着三样东西：\n\n```\n\u003cruns_root\u003e-instances/\u003c实例ID\u003e/\n  ├── instance.json   ← 生命周期状态、触发计划、当前生效参数 \u0026 下一轮热更新草稿\n  ├── memory.json     ← 仅属于这个实例的跨轮次记忆（含每轮真实落盘校验态 `integrity` 与 `record_path`，同卡带多实例绝不串）\n  └── events.jsonl    ← 专属运行日志（谁改了参数、哪轮生效、为何触发）\n```\n\n提供受互斥锁保护的原子 `update(id, |inst| ...)` 接口（读最新 → 局部合并 → 原子落盘），彻底消除“运行中点暂停被轮次收尾旧快照覆盖”的并发竞态。\n"
          }
        ]
      }
    },
    {
      "id": "R4a",
      "name": "轻量策略层",
      "status": "已填示例",
      "summary": "取代旧 AGF 的三层策略裁判：明确划分平台默认配置（允许范围内覆盖）、使用者本机资源授权（绝不可越权）与作者业务要求（开放字段边界）。",
      "inputs": [
        "平台基础策略边界 BasePolicyBounds",
        "作者或实例提出的默认配置覆盖 PolicyOverrides",
        "本机绑定是否授权执行与开放公开输入字段列表"
      ],
      "outputs": [
        "合成后的生效策略 EffectivePolicy 与三层职责摘要",
        "越界参数拦截错误"
      ],
      "connections": [
        {
          "to": "B5",
          "kind": "data",
          "what": "记录三层策略裁决通过或越界拒绝事件",
          "when": "创建实例、恢复调度或启动实例轮次前"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "意图册明确放弃旧 AGF，也不搞“一律谁优先”；把默认配置、本机授权和业务要求三层规则收成一间纯裁判房，谁有哪部分权力一目了然。",
        "这间房负责什么": "校验自动重试次数、连续漏跑询问阈值（可配置，不写死一周）、记忆条数上限和定时间隔范围，输出三层分工摘要。",
        "相邻房间负责什么": "R1 决定本机资源真实授权，R4b 保存实例状态与覆盖项，R4c 读取这里裁决出的漏跑阈值做恢复判断。"
      },
      "path": "runtime/desktop_host/policy",
      "metadata_path": "runtime/desktop_host/policy/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R4",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/desktop_host/policy/ports/entry.rs",
            "text": "//! R4a 轻量策略层 · 连接入口：合成三层策略并向 B5 上报策略裁决轨迹。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::telemetry::TraceCollector;\nuse serde_json::json;\n\npub use actual::{\n    BasePolicyBounds, EffectivePolicy, PolicyOverrides, validate_interval_secs,\n};\n\nconst CODE_PATH: \u0026str = \"runtime/desktop_host/policy/code/impl.rs\";\n\npub fn resolve_policy(\n    base: \u0026BasePolicyBounds,\n    overrides: \u0026PolicyOverrides,\n    user_execution_authorized: bool,\n    open_input_keys: \u0026[String],\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cEffectivePolicy, String\u003e {\n    if let Some(t) = trace {\n        t.enter(\n            \"R4a\",\n            CODE_PATH,\n            json!({\n                \"authorized\": user_execution_authorized,\n                \"open_inputs\": open_input_keys.len()\n            }),\n        );\n    }\n    let res = actual::resolve_policy_core(base, overrides, user_execution_authorized, open_input_keys);\n    if let Some(t) = trace {\n        match \u0026res {\n            Ok(eff) =\u003e t.exit(\n                \"R4a\",\n                CODE_PATH,\n                json!({\n                    \"missed_ask_threshold\": eff.missed_ask_threshold,\n                    \"max_auto_retries\": eff.max_auto_retries,\n                    \"authorized\": eff.resource_execution_authorized\n                }),\n            ),\n            Err(err) =\u003e t.fail(\"R4a\", CODE_PATH, \"R4a\", \"policy.invalid\", err),\n        }\n    }\n    res\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/desktop_host/policy/ports/room.json",
            "text": "{\n  \"id\": \"R4a\",\n  \"name\": \"轻量策略层\",\n  \"status\": \"已填示例\",\n  \"summary\": \"取代旧 AGF 的三层策略裁判：明确划分平台默认配置（允许范围内覆盖）、使用者本机资源授权（绝不可越权）与作者业务要求（开放字段边界）。\",\n  \"inputs\": [\n    \"平台基础策略边界 BasePolicyBounds\",\n    \"作者或实例提出的默认配置覆盖 PolicyOverrides\",\n    \"本机绑定是否授权执行与开放公开输入字段列表\"\n  ],\n  \"outputs\": [\n    \"合成后的生效策略 EffectivePolicy 与三层职责摘要\",\n    \"越界参数拦截错误\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录三层策略裁决通过或越界拒绝事件\",\n      \"when\": \"创建实例、恢复调度或启动实例轮次前\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"意图册明确放弃旧 AGF，也不搞“一律谁优先”；把默认配置、本机授权和业务要求三层规则收成一间纯裁判房，谁有哪部分权力一目了然。\",\n    \"这间房负责什么\": \"校验自动重试次数、连续漏跑询问阈值（可配置，不写死一周）、记忆条数上限和定时间隔范围，输出三层分工摘要。\",\n    \"相邻房间负责什么\": \"R1 决定本机资源真实授权，R4b 保存实例状态与覆盖项，R4c 读取这里裁决出的漏跑阈值做恢复判断。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/desktop_host/policy/code/impl.rs",
            "text": "//! R4a 轻量策略层 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 落实意图 I-033 / 0042：取代旧 AGF，把策略明确拆为三层：\n//! 1. 默认配置层（平台给安全默认值与允许范围，作者/实例在范围内覆盖）\n//! 2. 资源权限层（仅由使用者本机 bindings.json 决定，作者绝不可扩权）\n//! 3. 业务要求层（作者定义公开表单、允许值与热更新边界，客户仅在开放范围内调整）\n\nuse serde::{Deserialize, Serialize};\nuse serde_json::{Value, json};\n\n/// 平台基础策略边界（全局安全护栏）。\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct BasePolicyBounds {\n    pub default_max_auto_retries: u32,\n    pub max_auto_retries_limit: u32,\n    pub default_missed_ask_threshold: u32,\n    pub min_missed_ask_threshold: u32,\n    pub max_missed_ask_threshold: u32,\n    pub min_interval_secs: u64,\n    pub max_interval_secs: u64,\n    pub default_memory_max_entries: usize,\n    pub max_memory_entries_limit: usize,\n}\n\nimpl Default for BasePolicyBounds {\n    fn default() -\u003e Self {\n        Self {\n            default_max_auto_retries: 1,\n            max_auto_retries_limit: 5,\n            default_missed_ask_threshold: 3,\n            min_missed_ask_threshold: 2,\n            max_missed_ask_threshold: 30,\n            min_interval_secs: 5,\n            max_interval_secs: 86_400 * 30,\n            default_memory_max_entries: 100,\n            max_memory_entries_limit: 500,\n        }\n    }\n}\n\n/// 作者或实例配置提出的默认项覆盖请求（仅可覆盖允许范围内的默认配置，不可碰资源权限）。\n#[derive(Debug, Clone, Default, Serialize, Deserialize)]\npub struct PolicyOverrides {\n    pub max_auto_retries: Option\u003cu32\u003e,\n    pub missed_ask_threshold: Option\u003cu32\u003e,\n    pub memory_max_entries: Option\u003cusize\u003e,\n}\n\n/// 三层合成后的生效策略（清晰标明每一项归属与权限边界）。\n#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]\npub struct EffectivePolicy {\n    pub max_auto_retries: u32,\n    pub missed_ask_threshold: u32,\n    pub memory_max_entries: usize,\n    pub min_interval_secs: u64,\n    pub max_interval_secs: u64,\n    pub resource_execution_authorized: bool,\n    pub hot_update_scope: String,\n    pub division_summary: Value,\n}\n\npub fn resolve_policy_core(\n    base: \u0026BasePolicyBounds,\n    overrides: \u0026PolicyOverrides,\n    user_execution_authorized: bool,\n    open_input_keys: \u0026[String],\n) -\u003e Result\u003cEffectivePolicy, String\u003e {\n    let max_auto_retries = match overrides.max_auto_retries {\n        Some(v) if v \u003c= base.max_auto_retries_limit =\u003e v,\n        Some(v) =\u003e {\n            return Err(format!(\n                \"自动重试次数 {v} 超出平台基础上限 {}\",\n                base.max_auto_retries_limit\n            ));\n        }\n        None =\u003e base.default_max_auto_retries,\n    };\n\n    let missed_ask_threshold = match overrides.missed_ask_threshold {\n        Some(v) if (base.min_missed_ask_threshold..=base.max_missed_ask_threshold).contains(\u0026v) =\u003e v,\n        Some(v) =\u003e {\n            return Err(format!(\n                \"连续漏跑询问阈值 {v} 超出允许范围 {}..={}\",\n                base.min_missed_ask_threshold, base.max_missed_ask_threshold\n            ));\n        }\n        None =\u003e base.default_missed_ask_threshold,\n    };\n\n    let memory_max_entries = match overrides.memory_max_entries {\n        Some(v) if (10..=base.max_memory_entries_limit).contains(\u0026v) =\u003e v,\n        Some(v) =\u003e {\n            return Err(format!(\n                \"实例独立记忆条数上限 {v} 超出允许范围 10..={}\",\n                base.max_memory_entries_limit\n            ));\n        }\n        None =\u003e base.default_memory_max_entries,\n    };\n\n    let hot_update_scope = if open_input_keys.is_empty() {\n        \"无开放公开输入项（仅按固定配置运行）\".to_owned()\n    } else {\n        format!(\"仅允许下一轮热更新公开字段：{}\", open_input_keys.join(\"、\"))\n    };\n\n    let division_summary = json!({\n        \"default_config\": {\n            \"owner\": \"平台基础默认值 + 允许范围内覆盖\",\n            \"max_auto_retries\": max_auto_retries,\n            \"missed_ask_threshold\": missed_ask_threshold,\n            \"memory_max_entries\": memory_max_entries\n        },\n        \"resource_authority\": {\n            \"owner\": \"仅由本机使用者 bindings.json 决定\",\n            \"execution_authorized\": user_execution_authorized\n        },\n        \"business_requirement\": {\n            \"owner\": \"卡带作者定义公开范围，客户仅调开放项\",\n            \"open_inputs\": open_input_keys\n        }\n    });\n\n    Ok(EffectivePolicy {\n        max_auto_retries,\n        missed_ask_threshold,\n        memory_max_entries,\n        min_interval_secs: base.min_interval_secs,\n        max_interval_secs: base.max_interval_secs,\n        resource_execution_authorized: user_execution_authorized,\n        hot_update_scope,\n        division_summary,\n    })\n}\n\npub fn validate_interval_secs(base: \u0026BasePolicyBounds, interval_secs: u64) -\u003e Result\u003c(), String\u003e {\n    if !(base.min_interval_secs..=base.max_interval_secs).contains(\u0026interval_secs) {\n        return Err(format!(\n            \"定时间隔 {interval_secs} 秒超出允许范围 {}..={} 秒\",\n            base.min_interval_secs, base.max_interval_secs\n        ));\n    }\n    Ok(())\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/desktop_host/policy/docs/room.md",
            "text": "# 轻量策略层（R4a）\n\n这间房取代了旧版复杂的 AGF，只用一套简单透明的三层分工来管住“谁说了算”：\n\n```\n平台基础边界 + 作者覆盖项 + 本机授权状态 ─▶ R4a 三层策略裁判 ─▶ EffectivePolicy（生效策略）\n```\n\n三层权力分得清清楚楚：\n- **默认配置层**：平台定好安全上下限（比如连续漏跑询问阈值允许 `2~30` 次，绝不写死成一周），作者或实例在范围内调整。\n- **资源权限层**：永远只认本机使用者签字的 `bindings.json`，作者策略绝不能替使用者扩权。\n- **业务要求层**：作者决定哪些公开字段允许客户下一轮热更新，客户只在开放范围内微调。\n\n一旦有人把阈值或间隔填出安全范围，这里当场拦下报错。\n"
          }
        ]
      }
    },
    {
      "id": "R4c",
      "name": "触发与恢复调度",
      "status": "已填示例",
      "summary": "负责重开 CF 后的实例自动恢复评估与漏跑策略裁决：暂停保持暂停、unknown 绝不盲目重放、单次漏跑自动补做并提醒、连续多次漏跑待用户确认。",
      "inputs": [
        "实例档案（状态、触发器类型与到期时刻、上轮终态）",
        "R4a 合成后的生效策略（含可配漏跑询问阈值）",
        "当前时间戳"
      ],
      "outputs": [
        "确定性的恢复决策 RecoveryDecision（KeepPaused / ReadyManual / HoldUnknownSideEffect / ResumeSchedule / AutoCatchUpOnce / AskUserBeforeCatchUp）"
      ],
      "connections": [
        {
          "to": "R4a",
          "kind": "data",
          "what": "读取策略裁决出的连续漏跑询问阈值",
          "when": "计算离线期间漏跑轮数并判断是否自动补做时"
        },
        {
          "to": "R4b",
          "kind": "data",
          "what": "读取实例当前状态、定时触发计划与上一轮结果状态",
          "when": "重开 CF 评估恢复策略时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录重开恢复与漏跑判定结果轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "重启恢复、单次补跑与连续多次漏跑询问是最容易出错的边界状态机；把它拆成纯函数裁决房，不用等真实时钟就能把所有离线天数场景测透。",
        "这间房负责什么": "计算漏跑次数、输出自动恢复/自动补做 1 轮/挂起询问/拦截 unknown 重放的明确指令，以及判断定时任务是否到点。",
        "相邻房间负责什么": "R4 宿主在打开时对所有实例调用这里，并驱动后台协程按这里的结果执行补跑或定时唤醒。"
      },
      "path": "runtime/desktop_host/scheduler",
      "metadata_path": "runtime/desktop_host/scheduler/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R4",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/desktop_host/scheduler/ports/entry.rs",
            "text": "//! R4c 触发与恢复调度 · 连接入口：组合策略阈值(R4a)、实例状态(R4b)与轨迹录制(B5)，执行重开恢复与漏跑裁决。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    instance_policy::EffectivePolicy,\n    instance_store::{InstanceRecord, InstanceStatus, TriggerKind},\n    telemetry::TraceCollector,\n};\nuse serde_json::json;\n\npub use actual::{RecoveryDecision, compute_next_due_after, is_interval_due};\n\nconst CODE_PATH: \u0026str = \"runtime/desktop_host/scheduler/code/impl.rs\";\n\npub fn evaluate_recovery(\n    instance: \u0026InstanceRecord,\n    policy: \u0026EffectivePolicy,\n    now_epoch: u64,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e RecoveryDecision {\n    if let Some(t) = trace {\n        t.enter(\n            \"R4c\",\n            CODE_PATH,\n            json!({\n                \"instance_id\": instance.id,\n                \"status\": instance.status,\n                \"trigger\": instance.trigger.kind\n            }),\n        );\n    }\n    let input = actual::RecoveryInput {\n        is_paused: instance.status == InstanceStatus::Paused,\n        is_interval: instance.trigger.kind == TriggerKind::Interval,\n        interval_secs: instance.trigger.interval_secs,\n        next_due_epoch: instance.trigger.next_due_epoch,\n        last_round_status: instance.last_round_status.as_deref(),\n        missed_ask_threshold: policy.missed_ask_threshold,\n        now_epoch,\n    };\n    let decision = actual::evaluate_recovery_core(\u0026input);\n    if let Some(t) = trace {\n        t.exit(\"R4c\", CODE_PATH, json!(decision));\n    }\n    decision\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/desktop_host/scheduler/ports/room.json",
            "text": "{\n  \"id\": \"R4c\",\n  \"name\": \"触发与恢复调度\",\n  \"status\": \"已填示例\",\n  \"summary\": \"负责重开 CF 后的实例自动恢复评估与漏跑策略裁决：暂停保持暂停、unknown 绝不盲目重放、单次漏跑自动补做并提醒、连续多次漏跑待用户确认。\",\n  \"inputs\": [\n    \"实例档案（状态、触发器类型与到期时刻、上轮终态）\",\n    \"R4a 合成后的生效策略（含可配漏跑询问阈值）\",\n    \"当前时间戳\"\n  ],\n  \"outputs\": [\n    \"确定性的恢复决策 RecoveryDecision（KeepPaused / ReadyManual / HoldUnknownSideEffect / ResumeSchedule / AutoCatchUpOnce / AskUserBeforeCatchUp）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R4a\",\n      \"kind\": \"data\",\n      \"what\": \"读取策略裁决出的连续漏跑询问阈值\",\n      \"when\": \"计算离线期间漏跑轮数并判断是否自动补做时\"\n    },\n    {\n      \"to\": \"R4b\",\n      \"kind\": \"data\",\n      \"what\": \"读取实例当前状态、定时触发计划与上一轮结果状态\",\n      \"when\": \"重开 CF 评估恢复策略时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录重开恢复与漏跑判定结果轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"重启恢复、单次补跑与连续多次漏跑询问是最容易出错的边界状态机；把它拆成纯函数裁决房，不用等真实时钟就能把所有离线天数场景测透。\",\n    \"这间房负责什么\": \"计算漏跑次数、输出自动恢复/自动补做 1 轮/挂起询问/拦截 unknown 重放的明确指令，以及判断定时任务是否到点。\",\n    \"相邻房间负责什么\": \"R4 宿主在打开时对所有实例调用这里，并驱动后台协程按这里的结果执行补跑或定时唤醒。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/desktop_host/scheduler/code/impl.rs",
            "text": "//! R4c 触发与恢复调度 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 落实意图 I-018 / I-019 / I-037 / I-038（记录 0049 / 0050 / 0052）：\n//! - 重开 CF 后自动恢复活跃实例调度（用户主动暂停的保持暂停）\n//! - 上一轮结果为 unknown 时绝不盲目重放外部副作用，标记待人工/管家确认\n//! - 单次漏跑自动补做 1 轮并给出明确提醒\n//! - 连续多次漏跑（达到策略可配阈值，绝不写死为一周）默认不补做，挂起待用户/管家确认\n\nuse serde::Serialize;\n\n#[derive(Debug, Clone, PartialEq, Eq, Serialize)]\n#[serde(tag = \"action\", rename_all = \"snake_case\")]\npub enum RecoveryDecision {\n    /// 用户主动暂停的实例，重开后保持暂停。\n    KeepPaused,\n    /// 手动/接口唤醒实例处于就绪态，无需定时补偿。\n    ReadyManual,\n    /// 上一轮存在未知外部副作用（unknown），绝不自动重放，交由用户/管家核查。\n    HoldUnknownSideEffect { message: String },\n    /// 活跃定时实例尚未过期，自动恢复下一次触发倒计时。\n    ResumeSchedule { next_due_epoch: u64 },\n    /// 离线期间漏跑 1 次（或未达连续多次询问阈值），自动补做 1 轮并留下提醒。\n    AutoCatchUpOnce {\n        missed_count: u32,\n        next_due_epoch: u64,\n        reminder: String,\n    },\n    /// 离线期间连续漏跑达到可配阈值，默认不补做，先询问用户（补跑一轮 / 跳过等下一轮）。\n    AskUserBeforeCatchUp {\n        missed_count: u32,\n        threshold: u32,\n        prompt: String,\n    },\n}\n\npub struct RecoveryInput\u003c'a\u003e {\n    pub is_paused: bool,\n    pub is_interval: bool,\n    pub interval_secs: Option\u003cu64\u003e,\n    pub next_due_epoch: Option\u003cu64\u003e,\n    pub last_round_status: Option\u003c\u0026'a str\u003e,\n    pub missed_ask_threshold: u32,\n    pub now_epoch: u64,\n}\n\npub fn compute_next_due_after(now_epoch: u64, interval_secs: u64) -\u003e u64 {\n    now_epoch.saturating_add(interval_secs.max(1))\n}\n\npub fn evaluate_recovery_core(input: \u0026RecoveryInput\u003c'_\u003e) -\u003e RecoveryDecision {\n    if input.is_paused {\n        return RecoveryDecision::KeepPaused;\n    }\n    if input.last_round_status == Some(\"unknown\") {\n        return RecoveryDecision::HoldUnknownSideEffect {\n            message: \"上一轮运行状态为未知（外部工具可能已产生副作用），重开后已自动挂起，绝不盲目重放，请先核查后再决定是否发起新单。\".into(),\n        };\n    }\n    if !input.is_interval {\n        return RecoveryDecision::ReadyManual;\n    }\n    let interval = input.interval_secs.unwrap_or(60).max(1);\n    let due = input\n        .next_due_epoch\n        .unwrap_or_else(|| compute_next_due_after(input.now_epoch, interval));\n\n    if input.now_epoch \u003c due {\n        return RecoveryDecision::ResumeSchedule { next_due_epoch: due };\n    }\n\n    let elapsed = input.now_epoch.saturating_sub(due);\n    let missed_u64 = (elapsed / interval).saturating_add(1);\n    let missed_count = u32::try_from(missed_u64).unwrap_or(u32::MAX);\n    let threshold = input.missed_ask_threshold.max(2);\n    let next_due = compute_next_due_after(input.now_epoch, interval);\n\n    if missed_count \u003e= threshold {\n        RecoveryDecision::AskUserBeforeCatchUp {\n            missed_count,\n            threshold,\n            prompt: format!(\n                \"离线期间连续漏跑 {missed_count} 轮（已达询问阈值 {threshold} 轮），默认未自动补做。请确认：补跑一轮，还是跳过并继续等待下一轮？\"\n            ),\n        }\n    } else if missed_count == 1 {\n        RecoveryDecision::AutoCatchUpOnce {\n            missed_count: 1,\n            next_due_epoch: next_due,\n            reminder: \"离线期间漏跑 1 轮，重新打开后已自动补做 1 轮并恢复定时计划。\".into(),\n        }\n    } else {\n        RecoveryDecision::AutoCatchUpOnce {\n            missed_count,\n            next_due_epoch: next_due,\n            reminder: format!(\n                \"离线期间漏跑 {missed_count} 轮（未达连续询问阈值 {threshold} 轮），已合并自动补做 1 轮并恢复定时计划。\"\n            ),\n        }\n    }\n}\n\npub fn is_interval_due(is_active: bool, is_interval: bool, next_due_epoch: Option\u003cu64\u003e, now_epoch: u64) -\u003e bool {\n    is_active \u0026\u0026 is_interval \u0026\u0026 next_due_epoch.is_some_and(|due| now_epoch \u003e= due)\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/desktop_host/scheduler/docs/room.md",
            "text": "# 触发与恢复调度（R4c）\n\n电脑重启后重新打开 CF，原来那些长期跑着的实例该怎么办？全由这间房按四条清晰规矩瞬间算清楚：\n\n```\n重开读取实例 ─┬─ 手动暂停过 ───────────────▶ 保持暂停（不打扰）\n              ├─ 上轮结果是 unknown ───────▶ 自动挂起提醒（绝不盲目重放外部副作用）\n              ├─ 离线只漏跑 1 轮 ──────────▶ 自动补做 1 轮 + 给提醒 + 恢复定时\n              └─ 连续漏跑 ≥ 策略阈值 ──────▶ 默认不补做，挂起等你选「补跑一轮 / 跳过」\n```\n\n这里绝不把阈值写死成“一星期”，而是读取 `R4a 轻量策略层` 算出的可配阈值，既能守住安全底线，又让作者和用户按业务节奏调整。\n"
          }
        ]
      }
    },
    {
      "id": "R4e",
      "name": "单次运行会话",
      "status": "已填示例",
      "summary": "从 R4 拆出的独立状态机子房：专管桌面端单次运行的槽位表、准入串行锁、同号重放、B5 实时事件转发、取消与 7 秒关窗排空。",
      "inputs": [
        "SessionCardSpec（卡带 ID/路径/摘要）、request_id 与物化回调",
        "R2 RunManager、R3a RecordStore 与关窗取消信号"
      ],
      "outputs": [
        "单次运行实时/落盘脱敏视图（Start / Read / Cancel）",
        "面向 R4 的 SessionPushEvent 步骤与终态推送事件"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "启动单次运行前复验卡带摘要并读取输入契约",
          "when": "受理 Start 请求时"
        },
        {
          "to": "R2",
          "kind": "call",
          "what": "驱动单轮执行、同号重放、实时快照查询与关窗停机",
          "when": "Start / Read / Shutdown 时"
        },
        {
          "to": "R3a",
          "kind": "call",
          "what": "启动重建历史运行索引并在 Read 时复验落盘完整性",
          "when": "初始化或读取单次运行状态时"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "校验 request_id 合法性防止路径穿越与非法字符",
          "when": "Start / Read / Cancel 入口校验时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "订阅 TraceCollector 实时事件，零延迟唤醒等待协程并转发步骤状态",
          "when": "单次运行推进步骤或到达终态时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "按 O-001 判据 2（单一状态机）：原 R4 同时缠着“单次运行槽位/准入/取消状态机”与“长期实例调度/热更新/管家状态机”，拆出本房后两套状态机物理隔离且无循环依赖。",
        "这间房负责什么": "单次运行槽位表、准入串行锁、同号重放、后台协程托管、B5 事件唤醒转发与关窗 7 秒排空。",
        "相邻房间负责什么": "R4 专注桌面配置、长期实例与管家总控；R2 负责单轮实际执行，R3a 负责落盘存证。"
      },
      "path": "runtime/desktop_host/single_run_session",
      "metadata_path": "runtime/desktop_host/single_run_session/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R4",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/desktop_host/single_run_session/ports/entry.rs",
            "text": "//! R4e 单次运行会话 · 连接入口：封装桌面端单次运行的准入串行锁、同号重放、\n//! 后台执行协程、B5 事件零延迟唤醒、Cancel 取消与关窗 7 秒排空。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    card_rules::CardStore,\n    records_vault::RecordStore,\n    run_engine::RunManager,\n    safe_fs,\n    telemetry::{RunEvent, TraceCollector},\n};\nuse serde_json::{Map, Value, json};\nuse std::{\n    collections::BTreeMap,\n    sync::{\n        Arc, Mutex,\n        atomic::{AtomicBool, Ordering},\n    },\n    time::Duration,\n};\nuse tokio::sync::{Notify, watch};\n\npub use actual::{SessionCardSpec, SessionPushEvent};\n\nconst CODE_PATH: \u0026str = \"runtime/desktop_host/single_run_session/code/impl.rs\";\n\npub struct SingleRunHub {\n    entries: Arc\u003cMutex\u003cBTreeMap\u003cString, Arc\u003cactual::RunSlot\u003e\u003e\u003e\u003e,\n    admission: tokio::sync::Mutex\u003c()\u003e,\n}\n\nimpl SingleRunHub {\n    /// 启动时从 R3a 运行记录库重建历史单次运行索引表。\n    pub fn from_records(records: \u0026RecordStore, cards: \u0026[SessionCardSpec]) -\u003e Self {\n        let entries = records\n            .reports()\n            .into_iter()\n            .filter_map(|(id, report)| {\n                let card = cards.iter().find(|c| report[\"card_digest\"] == c.digest)?;\n                Some((id, Arc::new(actual::RunSlot::completed(card.id.clone(), None))))\n            })\n            .collect();\n        Self {\n            entries: Arc::new(Mutex::new(entries)),\n            admission: tokio::sync::Mutex::new(()),\n        }\n    }\n\n    /// 供长期实例每轮结束后把 round_id 登记进单次运行视图表，便于统一按 request_id 查询。\n    pub fn register_completed(\u0026self, request_id: String, card_id: String, report: Value) {\n        self.entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .insert(request_id, Arc::new(actual::RunSlot::completed(card_id, Some(report))));\n    }\n\n    pub fn list_entries(\u0026self) -\u003e Vec\u003c(String, String)\u003e {\n        self.entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .iter()\n            .map(|(id, slot)| (id.clone(), slot.card_id.clone()))\n            .collect()\n    }\n\n    fn find_slot(\u0026self, card_id: \u0026str, id: \u0026str) -\u003e Result\u003cArc\u003cactual::RunSlot\u003e, \u0026'static str\u003e {\n        if !safe_fs::is_valid_request_id(id) {\n            return Err(\"input.invalid\");\n        }\n        let slot = self\n            .entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .get(id)\n            .cloned()\n            .ok_or(\"run.unavailable\")?;\n        if slot.card_id != card_id {\n            return Err(\"operation.denied\");\n        }\n        Ok(slot)\n    }\n\n    pub fn cancel(\u0026self, card_id: \u0026str, request_id: \u0026str) -\u003e Result\u003cbool, \u0026'static str\u003e {\n        let slot = self.find_slot(card_id, request_id)?;\n        Ok(slot.trigger_cancel())\n    }\n\n    /// 读取并复验单次运行状态（优先 R3a 持久记录，其次 R2 内存实时快照，再其次长期实例滚动缓存）。\n    pub async fn read(\n        \u0026self,\n        card: \u0026SessionCardSpec,\n        id: \u0026str,\n        manager: Option\u003c\u0026RunManager\u003e,\n        records: \u0026Arc\u003cRecordStore\u003e,\n        project: impl Fn(\u0026Value, \u0026str) -\u003e Value,\n    ) -\u003e Result\u003cValue, \u0026'static str\u003e {\n        let slot = self.find_slot(\u0026card.id, id)?;\n        let live = manager.and_then(|m| m.snapshot(id));\n        let (records_arc, owned_id, snapshot) = (records.clone(), id.to_owned(), live.clone());\n        let value = tokio::task::spawn_blocking(move || records_arc.read(\u0026owned_id, snapshot))\n            .await\n            .map_err(|_| \"record.integrity\")?;\n        if let Some(report) = value.pointer(\"/record/payload/result\") {\n            if report[\"card_digest\"] != card.digest || report[\"request_id\"] != id {\n                return Err(\"record.integrity\");\n            }\n            return Ok(project(report, value[\"integrity\"].as_str().unwrap_or(\"interrupted\")));\n        }\n        if value[\"error\"][\"code\"] == \"record.not_found\" {\n            if let Some(live) = live.filter(|_| !records.reports().contains_key(id)) {\n                return Ok(project(\u0026live, \"pending\"));\n            }\n            if let Some(cached) = slot.result.lock().unwrap_or_else(|e| e.into_inner()).clone() {\n                return Ok(project(\u0026cached, \"rolling\"));\n            }\n            return Err(\"run.unavailable\");\n        }\n        Err(\"record.integrity\")\n    }\n\n    /// 受理一次单次运行：复验卡带摘要 -\u003e 准入串行锁 -\u003e 同号重放或拉起后台任务与 B5 事件转发。\n    #[allow(clippy::too_many_arguments)]\n    pub async fn start(\n        \u0026self,\n        card: \u0026SessionCardSpec,\n        id: String,\n        supplied: Map\u003cString, Value\u003e,\n        cards_store: \u0026Arc\u003cCardStore\u003e,\n        manager: Option\u003c\u0026RunManager\u003e,\n        records: \u0026Arc\u003cRecordStore\u003e,\n        closed: \u0026AtomicBool,\n        materialize: impl Fn(Map\u003cString, Value\u003e, \u0026Value) -\u003e Result\u003cMap\u003cString, Value\u003e, String\u003e,\n        project: impl Fn(\u0026Value, \u0026str) -\u003e Value,\n        emit_event: Arc\u003cdyn Fn(SessionPushEvent) + Send + Sync\u003e,\n    ) -\u003e Result\u003cValue, \u0026'static str\u003e {\n        if !safe_fs::is_valid_request_id(\u0026id) {\n            return Err(\"input.invalid\");\n        }\n        let manager = manager.ok_or(\"run.denied\")?;\n        let (store, path) = (cards_store.clone(), card.path.clone());\n        let snapshot = tokio::task::spawn_blocking(move || store.inspect(\u0026path, true))\n            .await\n            .map_err(|_| \"run.unavailable\")?;\n        if snapshot[\"validation\"][\"digest\"] != card.digest {\n            return Err(\"card.changed\");\n        }\n        let inputs = materialize(supplied, \u0026snapshot[\"card\"]).map_err(|_| \"input.invalid\")?;\n\n        let _admission = self.admission.lock().await;\n        if closed.load(Ordering::Acquire) {\n            return Err(\"run.unavailable\");\n        }\n        let previous = self.entries.lock().unwrap_or_else(|e| e.into_inner()).get(\u0026id).cloned();\n        if let Some(slot) = previous {\n            if !slot.is_same_request(\u0026card.id, \u0026inputs) {\n                return Err(\"run.conflict\");\n            }\n            let result = manager\n                .call_pinned(\n                    id.clone(),\n                    card.path.clone(),\n                    inputs,\n                    card.digest.clone(),\n                    actual::wait_cancelled(slot.cancel.as_ref().map(watch::Sender::subscribe)),\n                )\n                .await\n                .map_err(|_| \"run.unavailable\")?;\n            let report = result.structured_content.ok_or(\"run.unavailable\")?;\n            if report[\"status\"] == \"rejected\" {\n                return Err(match report[\"error\"][\"code\"].as_str().unwrap_or(\"\") {\n                    \"run.card\" | \"run.card_changed\" | \"card.changed\" =\u003e \"card.changed\",\n                    \"run.conflict\" =\u003e \"run.conflict\",\n                    \"run.inputs\" | \"run.arguments\" | \"run.limit\" | \"input.invalid\" =\u003e \"input.invalid\",\n                    \"run.binding\" | \"run.denied\" =\u003e \"run.denied\",\n                    \"run.integrity\" | \"record.integrity\" =\u003e \"record.integrity\",\n                    \"operation.denied\" =\u003e \"operation.denied\",\n                    \"run.cancelled\" =\u003e \"run.cancelled\",\n                    \"run.timeout\" =\u003e \"run.timeout\",\n                    \"run.cleanup\" =\u003e \"run.cleanup\",\n                    \"run.busy\" =\u003e \"run.busy\",\n                    \"run.capacity\" =\u003e \"run.capacity\",\n                    _ =\u003e \"run.unavailable\",\n                });\n            }\n            return self.read(card, \u0026id, Some(manager), records, project).await;\n        }\n\n        let (cancel, receiver) = watch::channel(false);\n        let wakeup = Arc::new(Notify::new());\n        let slot = Arc::new(actual::RunSlot::running(\n            card.id.clone(),\n            inputs.clone(),\n            cancel,\n            wakeup.clone(),\n        ));\n        self.entries.lock().unwrap_or_else(|e| e.into_inner()).insert(id.clone(), slot.clone());\n\n        let trace = TraceCollector::new(format!(\"desktop-{}\", id));\n        trace.enter(\"R4e\", CODE_PATH, json!({\"card_id\": card.id, \"request_id\": id}));\n        let mut rx_bus = trace.subscribe();\n        let forward_emit = emit_event.clone();\n        let forward_wakeup = wakeup.clone();\n        let forward_card_id = card.id.clone();\n        let forwarder = tokio::spawn(async move {\n            while let Ok(ev) = rx_bus.recv().await {\n                match ev {\n                    RunEvent::RoomExited { ref room_id, .. } if room_id == \"R2a\" =\u003e {\n                        forward_wakeup.notify_waiters();\n                    }\n                    RunEvent::StepStatusChanged {\n                        request_id,\n                        step_id,\n                        status,\n                    } =\u003e {\n                        forward_emit(SessionPushEvent {\n                            kind: \"step\".into(),\n                            card_id: forward_card_id.clone(),\n                            request_id,\n                            step_id: Some(step_id),\n                            status,\n                        });\n                        forward_wakeup.notify_waiters();\n                    }\n                    RunEvent::RunSettled { request_id, status } =\u003e {\n                        forward_emit(SessionPushEvent {\n                            kind: \"settled\".into(),\n                            card_id: forward_card_id.clone(),\n                            request_id,\n                            step_id: None,\n                            status,\n                        });\n                        forward_wakeup.notify_waiters();\n                    }\n                    _ =\u003e {}\n                }\n            }\n        });\n\n        let (entries_arc, records_arc, running, run_id, card_path, digest, mgr, settle_emit) = (\n            self.entries.clone(),\n            records.clone(),\n            slot.clone(),\n            id.clone(),\n            card.path.clone(),\n            card.digest.clone(),\n            manager.clone(),\n            emit_event,\n        );\n        let owner = tokio::spawn(async move {\n            let report = mgr\n                .call_traced(\n                    run_id.clone(),\n                    card_path,\n                    inputs,\n                    Some(digest),\n                    actual::wait_cancelled(Some(receiver)),\n                    Some(trace.clone()),\n                )\n                .await\n                .ok()\n                .and_then(|r| r.structured_content)\n                .unwrap_or_else(|| json!({\"status\": \"rejected\", \"error\": {\"code\": \"run.unavailable\"}}));\n            let final_status = report[\"status\"].as_str().unwrap_or(\"unknown\").to_owned();\n            trace.exit(\"R4e\", CODE_PATH, json!({\"status\": final_status}));\n            *running.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(report);\n            if !records_arc.reports().contains_key(\u0026run_id) \u0026\u0026 mgr.snapshot(\u0026run_id).is_none() {\n                entries_arc.lock().unwrap_or_else(|e| e.into_inner()).remove(\u0026run_id);\n            }\n            settle_emit(SessionPushEvent {\n                kind: \"settled\".into(),\n                card_id: running.card_id.clone(),\n                request_id: run_id,\n                step_id: None,\n                status: final_status,\n            });\n            running.wakeup.notify_waiters();\n            forwarder.abort();\n        });\n        *slot.owner.lock().unwrap_or_else(|e| e.into_inner()) = Some(owner);\n\n        loop {\n            let notified = wakeup.notified();\n            let result = { slot.result.lock().unwrap_or_else(|e| e.into_inner()).clone() };\n            if let Some(report) = result {\n                if records.reports().contains_key(\u0026id) {\n                    return self.read(card, \u0026id, Some(manager), records, project).await;\n                }\n                if report[\"status\"] == \"rejected\" {\n                    return Err(match report[\"error\"][\"code\"].as_str().unwrap_or(\"\") {\n                        \"run.card\" | \"run.card_changed\" | \"card.changed\" =\u003e \"card.changed\",\n                        \"run.conflict\" =\u003e \"run.conflict\",\n                        \"run.inputs\" | \"run.arguments\" | \"run.limit\" | \"input.invalid\" =\u003e \"input.invalid\",\n                        \"run.binding\" | \"run.denied\" =\u003e \"run.denied\",\n                        \"run.integrity\" | \"record.integrity\" =\u003e \"record.integrity\",\n                        \"operation.denied\" =\u003e \"operation.denied\",\n                        \"run.cancelled\" =\u003e \"run.cancelled\",\n                        \"run.timeout\" =\u003e \"run.timeout\",\n                        \"run.cleanup\" =\u003e \"run.cleanup\",\n                        \"run.busy\" =\u003e \"run.busy\",\n                        \"run.capacity\" =\u003e \"run.capacity\",\n                        _ =\u003e \"run.unavailable\",\n                    });\n                }\n                return Ok(project(\u0026report, \"not_recorded\"));\n            }\n            if let Some(live) = manager.snapshot(\u0026id) {\n                return Ok(project(\u0026live, \"pending\"));\n            }\n            let owner_done = {\n                slot.owner\n                    .lock()\n                    .unwrap()\n                    .as_ref()\n                    .is_some_and(|h| h.is_finished())\n            };\n            if owner_done {\n                self.entries.lock().unwrap_or_else(|e| e.into_inner()).remove(\u0026id);\n                return Err(\"run.unavailable\");\n            }\n            let _ = tokio::time::timeout(Duration::from_millis(50), notified).await;\n        }\n    }\n\n    /// 关窗时向所有在途单次运行广播取消信号，并在 7 秒内等待引擎与协程排空。\n    pub async fn shutdown(\u0026self, manager: Option\u003c\u0026RunManager\u003e) -\u003e bool {\n        let slots: Vec\u003c_\u003e = self.entries.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();\n        for slot in \u0026slots {\n            let _ = slot.trigger_cancel();\n        }\n        if let Some(m) = manager {\n            m.notify_eof();\n        }\n        tokio::time::timeout(Duration::from_secs(7), async {\n            let mut clean = match manager {\n                Some(m) =\u003e m.shutdown().await,\n                None =\u003e true,\n            };\n            for slot in slots {\n                let owner = slot.owner.lock().unwrap_or_else(|e| e.into_inner()).take();\n                if let Some(owner) = owner {\n                    clean \u0026= owner.await.is_ok();\n                }\n            }\n            clean\n        })\n        .await\n        .unwrap_or(false)\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/desktop_host/single_run_session/ports/room.json",
            "text": "{\n  \"id\": \"R4e\",\n  \"name\": \"单次运行会话\",\n  \"status\": \"已填示例\",\n  \"summary\": \"从 R4 拆出的独立状态机子房：专管桌面端单次运行的槽位表、准入串行锁、同号重放、B5 实时事件转发、取消与 7 秒关窗排空。\",\n  \"inputs\": [\n    \"SessionCardSpec（卡带 ID/路径/摘要）、request_id 与物化回调\",\n    \"R2 RunManager、R3a RecordStore 与关窗取消信号\"\n  ],\n  \"outputs\": [\n    \"单次运行实时/落盘脱敏视图（Start / Read / Cancel）\",\n    \"面向 R4 的 SessionPushEvent 步骤与终态推送事件\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"启动单次运行前复验卡带摘要并读取输入契约\",\n      \"when\": \"受理 Start 请求时\"\n    },\n    {\n      \"to\": \"R2\",\n      \"kind\": \"call\",\n      \"what\": \"驱动单轮执行、同号重放、实时快照查询与关窗停机\",\n      \"when\": \"Start / Read / Shutdown 时\"\n    },\n    {\n      \"to\": \"R3a\",\n      \"kind\": \"call\",\n      \"what\": \"启动重建历史运行索引并在 Read 时复验落盘完整性\",\n      \"when\": \"初始化或读取单次运行状态时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"校验 request_id 合法性防止路径穿越与非法字符\",\n      \"when\": \"Start / Read / Cancel 入口校验时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"订阅 TraceCollector 实时事件，零延迟唤醒等待协程并转发步骤状态\",\n      \"when\": \"单次运行推进步骤或到达终态时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"按 O-001 判据 2（单一状态机）：原 R4 同时缠着“单次运行槽位/准入/取消状态机”与“长期实例调度/热更新/管家状态机”，拆出本房后两套状态机物理隔离且无循环依赖。\",\n    \"这间房负责什么\": \"单次运行槽位表、准入串行锁、同号重放、后台协程托管、B5 事件唤醒转发与关窗 7 秒排空。\",\n    \"相邻房间负责什么\": \"R4 专注桌面配置、长期实例与管家总控；R2 负责单轮实际执行，R3a 负责落盘存证。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/desktop_host/single_run_session/code/impl.rs",
            "text": "//! R4e 单次运行会话 · 核心实现（纯内部状态与并发辅助，严禁跨房 use crate::...）。\n//! 专注管理单次桌面运行（Start / Read / Cancel / 关窗排空）的槽位状态机，\n//! 与 R4 的长期实例调度/管家逻辑彻底解耦。\n\nuse serde_json::{Map, Value};\nuse std::sync::{Arc, Mutex};\nuse tokio::{\n    sync::{Notify, watch},\n    task::JoinHandle,\n};\n\n/// 交给单次运行会话的最小卡带快照（避免 R4e 反向依赖 R4 的 DesktopCard）。\n#[derive(Debug, Clone)]\npub struct SessionCardSpec {\n    pub id: String,\n    pub path: String,\n    pub digest: String,\n}\n\n/// 单次运行会话向外发射的轻量推送事件（由 R4 适配成 DesktopPushEvent）。\n#[derive(Debug, Clone)]\npub struct SessionPushEvent {\n    pub kind: String,\n    pub card_id: String,\n    pub request_id: String,\n    pub step_id: Option\u003cString\u003e,\n    pub status: String,\n}\n\n/// 单个 request_id 对应的运行槽位。\npub struct RunSlot {\n    pub card_id: String,\n    pub inputs: Option\u003cMap\u003cString, Value\u003e\u003e,\n    pub cancel: Option\u003cwatch::Sender\u003cbool\u003e\u003e,\n    pub result: Mutex\u003cOption\u003cValue\u003e\u003e,\n    pub owner: Mutex\u003cOption\u003cJoinHandle\u003c()\u003e\u003e\u003e,\n    pub wakeup: Arc\u003cNotify\u003e,\n}\n\nimpl RunSlot {\n    pub fn completed(card_id: String, report: Option\u003cValue\u003e) -\u003e Self {\n        Self {\n            card_id,\n            inputs: None,\n            cancel: None,\n            result: Mutex::new(report),\n            owner: Mutex::new(None),\n            wakeup: Arc::new(Notify::new()),\n        }\n    }\n\n    pub fn running(card_id: String, inputs: Map\u003cString, Value\u003e, cancel: watch::Sender\u003cbool\u003e, wakeup: Arc\u003cNotify\u003e) -\u003e Self {\n        Self {\n            card_id,\n            inputs: Some(inputs),\n            cancel: Some(cancel),\n            result: Mutex::new(None),\n            owner: Mutex::new(None),\n            wakeup,\n        }\n    }\n\n    pub fn is_same_request(\u0026self, card_id: \u0026str, inputs: \u0026Map\u003cString, Value\u003e) -\u003e bool {\n        self.card_id == card_id \u0026\u0026 self.inputs.as_ref().is_none_or(|old| old == inputs)\n    }\n\n    pub fn trigger_cancel(\u0026self) -\u003e bool {\n        self.cancel.as_ref().is_some_and(|tx| tx.send(true).is_ok())\n    }\n}\n\npub async fn wait_cancelled(receiver: Option\u003cwatch::Receiver\u003cbool\u003e\u003e) {\n    if let Some(mut rx) = receiver {\n        while !*rx.borrow_and_update() {\n            if rx.changed().await.is_err() {\n                return;\n            }\n        }\n    } else {\n        std::future::pending::\u003c()\u003e().await;\n    }\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/desktop_host/single_run_session/docs/room.md",
            "text": "# 单次运行会话（R4e）\n\n- **职责**：专管桌面端「单次运行」的槽位表（`RunSlot`）、准入串行锁、同 `request_id` 幂等重放、取消广播与关窗 7 秒排空。\n- **输入 / 输出**：接收 `SessionCardSpec`、请求号与回调，经大门协作 `C1` / `R2` / `R3a` / `B4` / `B5`，输出投影后的单次运行状态（支持长期实例滚动缓存回读）与 `SessionPushEvent`。\n- **雷区**：\n  1. `start` 必须在 `admission` 异步锁内检查 `closed` 与同号冲突；\n  2. `shutdown` 必须先广播全部 `cancel` 与 `manager.notify_eof()`，再在 7 秒上限内排空 `owner`；\n  3. 所有内部互斥锁均防锁中毒 panic，保持单向依赖（`R4 -\u003e R4e`）。\n"
          }
        ]
      }
    },
    {
      "id": "R4d",
      "name": "实例管家",
      "status": "已填示例",
      "summary": "每个长期实例默认启用的通用管家：仅读公开日志与开放参数（物理隔绝卡带源码），经 R2e(MIT rig-agent) 理解自然语言指令，并在宿主硬权限闸门下执行受控操作与故障分析。",
      "inputs": [
        "脱敏后的实例公开视野 StewardPublicView（仅含公开日志、状态、开放字段与政策摘要）",
        "客户的自然语言指令或自动重试耗尽后的失败错误码"
      ],
      "outputs": [
        "带 SDK 轮数与权限审查结果的管家回复 StewardReply",
        "经宿主白名单放行的具体执行动作或边界拒绝码（steward.boundary_denied / steward.unknown_guard）"
      ],
      "connections": [
        {
          "to": "R2e",
          "kind": "call",
          "what": "通过 MIT rig-agent 有界循环运行管家对话与受控工具提议",
          "when": "客户向实例管家发自然语言指令时"
        },
        {
          "to": "R4a",
          "kind": "data",
          "what": "读取策略上限（自动重试次数、漏跑询问阈值、执行授权）构造公开视野",
          "when": "组装 StewardPublicView 时"
        },
        {
          "to": "R4b",
          "kind": "data",
          "what": "仅读取当前实例的公开输入、状态、脱敏记忆摘要与运行日志",
          "when": "组装 StewardPublicView 时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录管家对话、越权拦截与故障诊断轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "意图册明确规定：实例管家是通用能力、默认启用、只读公开信息、严禁触碰卡带源码或临时写代码。独立成房后，StewardPublicView 在类型层面就物理隔离了私有源码和密钥。",
        "这间房负责什么": "构造公开视野、宿主硬权限闸门校验（拦截读源码/改卡带/装依赖/跨实例串记忆）、自然语言驱动受控操作、失败重试耗尽后的中文诊断与有限补步边界说明。",
        "相邻房间负责什么": "R2e 提供 MIT rig-agent 底层有界循环，R4 宿主把管家审核通过的动作实际落到实例生命周期里。"
      },
      "path": "runtime/desktop_host/steward",
      "metadata_path": "runtime/desktop_host/steward/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R4",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/desktop_host/steward/ports/entry.rs",
            "text": "//! R4d 实例管家 · 连接入口：通过 R2e(MIT rig-agent) 驱动有界自然语言与故障诊断循环，\n//! 用宿主硬权限闸门把守所有候选动作，仅向 SDK 暴露公开日志与开放参数（StewardPublicView）。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    ai_node::{\n        self, DeepSeekSearchConfig, ExternalLlmConfig, TurnResponder, make_text_content,\n        make_tool_call_content,\n    },\n    instance_policy::EffectivePolicy,\n    instance_store::{InstanceLogEntry, InstanceMemory, InstanceRecord, TriggerKind},\n    telemetry::TraceCollector,\n};\nuse rig_core::{\n    error::ProviderError,\n    message::ToolName,\n    tool::{DynamicTool, ToolOutput},\n};\nuse serde_json::json;\nuse std::sync::{Arc, Mutex};\n\npub use actual::{\n    StewardAction, StewardDiagnosis, StewardPublicView, StewardReply, validate_steward_action,\n};\n\nconst CODE_PATH: \u0026str = \"runtime/desktop_host/steward/code/impl.rs\";\n\n/// 从实例档案、独立记忆与日志构造「严格脱敏公开视野」（物理排除卡带源码、私有提示词和本机密钥路径）。\npub fn build_public_view(\n    inst: \u0026InstanceRecord,\n    policy: \u0026EffectivePolicy,\n    open_input_keys: \u0026[String],\n    memory: \u0026InstanceMemory,\n    logs: \u0026[InstanceLogEntry],\n    author_business_note: Option\u003cString\u003e,\n) -\u003e StewardPublicView {\n    let trigger_summary = match inst.trigger.kind {\n        TriggerKind::Manual =\u003e \"手动 / 外部接口唤醒\".to_owned(),\n        TriggerKind::Interval =\u003e format!(\"每 {} 秒自动触发\", inst.trigger.interval_secs.unwrap_or(60)),\n    };\n    let recent_public_logs = logs\n        .iter()\n        .rev()\n        .take(10)\n        .map(|l| format!(\"[{}] {}\", l.kind, l.message))\n        .collect();\n    let recent_round_summaries = memory\n        .rounds\n        .iter()\n        .rev()\n        .take(5)\n        .map(|r| {\n            json!({\n                \"round_id\": r.round_id,\n                \"status\": r.status,\n                \"trigger\": r.trigger_reason,\n                \"outputs\": r.outputs_summary\n            })\n        })\n        .collect();\n\n    StewardPublicView {\n        instance_id: inst.id.clone(),\n        instance_name: inst.name.clone(),\n        card_id: inst.card_id.clone(),\n        status: format!(\"{:?}\", inst.status).to_lowercase(),\n        trigger_summary,\n        open_input_keys: open_input_keys.to_vec(),\n        active_public_inputs: inst.active_inputs.clone(),\n        pending_public_inputs: inst.pending_inputs.clone(),\n        missed_pending_count: inst.missed_pending_count,\n        total_rounds: inst.total_rounds,\n        last_round_status: inst.last_round_status.clone(),\n        recent_public_logs,\n        recent_round_summaries,\n        max_auto_retries: policy.max_auto_retries,\n        missed_ask_threshold: policy.missed_ask_threshold,\n        execution_authorized: policy.resource_execution_authorized,\n        author_business_note,\n    }\n}\n\npub fn diagnose_failure(\n    view: \u0026StewardPublicView,\n    error_code: \u0026str,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e StewardDiagnosis {\n    diagnose_failure_with_attempts(view, error_code, 1, trace)\n}\n\npub fn diagnose_failure_with_attempts(\n    view: \u0026StewardPublicView,\n    error_code: \u0026str,\n    attempts_used: u32,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e StewardDiagnosis {\n    if let Some(t) = trace {\n        t.enter(\n            \"R4d\",\n            CODE_PATH,\n            json!({\"action\": \"diagnose_failure\", \"error_code\": error_code, \"attempts_used\": attempts_used}),\n        );\n    }\n    let diag = actual::diagnose_failure_core(view, error_code, attempts_used.max(1));\n    if let Some(t) = trace {\n        t.exit(\"R4d\", CODE_PATH, json!({\"can_auto_recover\": diag.can_auto_recover, \"severity\": diag.severity}));\n    }\n    diag\n}\n\n/// 通过 R2e(MIT rig-agent) 有界循环处理自然语言指令：\n/// SDK 先提出候选动作工具调用 -\u003e 宿主工具执行硬权限闸门校验 -\u003e 返回经审核的动作方案与中文回复。\npub async fn handle_natural_language(\n    view: \u0026StewardPublicView,\n    user_message: \u0026str,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003c(StewardReply, Option\u003cStewardAction\u003e), String\u003e {\n    if let Some(t) = trace {\n        t.enter(\"R4d\", CODE_PATH, json!({\"action\": \"steward_ask\", \"instance_id\": view.instance_id}));\n    }\n\n    let approved_slot = Arc::new(Mutex::new(None::\u003cStewardAction\u003e));\n    let denied_slot = Arc::new(Mutex::new(None::\u003c(String, String)\u003e));\n\n    let view_for_tool = view.clone();\n    let approved_for_tool = approved_slot.clone();\n    let denied_for_tool = denied_slot.clone();\n\n    // 向 MIT rig-agent 注册唯一受宿主强校验的候选动作提交工具\n    let steward_tool = DynamicTool::new_with_context(\n        ToolName::new(\"propose_steward_action\").map_err(|e| e.to_string())?,\n        \"向宿主提交一个实例管家候选动作，宿主会严格核验公开视野与权限边界。\",\n        json!({\n            \"type\": \"object\",\n            \"properties\": {\n                \"candidate\": {\"type\": \"object\"}\n            },\n            \"required\": [\"candidate\"]\n        }),\n        move |_ctx, args| {\n            let view = view_for_tool.clone();\n            let approved = approved_for_tool.clone();\n            let denied = denied_for_tool.clone();\n            Box::pin(async move {\n                let action: StewardAction = match serde_json::from_value(args[\"candidate\"].clone()) {\n                    Ok(a) =\u003e a,\n                    Err(e) =\u003e {\n                        *denied.lock().unwrap_or_else(|e| e.into_inner()) = Some((\"input.invalid\".into(), format!(\"候选动作格式不合法：{e}\")));\n                        return Ok(ToolOutput::json(json!({\"allowed\": false, \"code\": \"input.invalid\"})));\n                    }\n                };\n                match actual::validate_steward_action(\u0026view, \u0026action) {\n                    Ok(()) =\u003e {\n                        *approved.lock().unwrap_or_else(|e| e.into_inner()) = Some(action.clone());\n                        Ok(ToolOutput::json(json!({\"allowed\": true, \"action\": action})))\n                    }\n                    Err((code, reason)) =\u003e {\n                        *denied.lock().unwrap_or_else(|e| e.into_inner()) = Some((code.to_owned(), reason.clone()));\n                        Ok(ToolOutput::json(json!({\"allowed\": false, \"code\": code, \"reason\": reason})))\n                    }\n                }\n            })\n        },\n    );\n\n    let candidate_action = actual::classify_user_message(view, user_message);\n    let candidate_json = serde_json::to_value(\u0026candidate_action).map_err(|e| e.to_string())?;\n    let view_for_reply = view.clone();\n    let action_for_reply = candidate_action.clone();\n    let denied_for_reply = denied_slot.clone();\n\n    let responder: TurnResponder = Arc::new(move |_req, turn| {\n        if turn == 0 {\n            let call = make_tool_call_content(\n                \"steward-call-1\",\n                \"propose_steward_action\",\n                json!({\"candidate\": candidate_json}),\n            )\n            .map_err(ProviderError::Provider)?;\n            Ok(vec![call])\n        } else {\n            if let Some((code, reason)) = denied_for_reply.lock().unwrap_or_else(|e| e.into_inner()).clone() {\n                return Ok(vec![make_text_content(format!(\"已拦截（{code}）：{reason}\"))]);\n            }\n            let text = match \u0026action_for_reply {\n                StewardAction::InspectPublicStatus =\u003e actual::format_status_report(\u0026view_for_reply),\n                StewardAction::PauseInstance =\u003e {\n                    format!(\"已按您的要求暂停实例「{}」，重开 CF 后也会保持暂停。\", view_for_reply.instance_name)\n                }\n                StewardAction::ResumeInstance =\u003e {\n                    format!(\"已恢复实例「{}」的自动守护。\", view_for_reply.instance_name)\n                }\n                StewardAction::StagePublicHotUpdate { updates } =\u003e {\n                    format!(\n                        \"已为您登记公开参数热更新（{}），不会打断当前轮次，将在下一轮触发时自动生效。\",\n                        actual::format_inputs_human(updates)\n                    )\n                }\n                StewardAction::WakeRound =\u003e {\n                    format!(\"已收到唤醒指令，正在为实例「{}」触发新一轮受控执行。\", view_for_reply.instance_name)\n                }\n                StewardAction::ResolveMissedCatchUp =\u003e \"已确认补跑 1 轮离线漏跑任务，完成后继续后续定时计划。\".into(),\n                StewardAction::ResolveMissedSkip =\u003e \"已跳过离线漏跑轮次，继续按原计划等待下一轮。\".into(),\n                StewardAction::LimitedFallback { .. } =\u003e {\n                    let diag = actual::diagnose_failure_core(\n                        \u0026view_for_reply,\n                        view_for_reply.last_round_status.as_deref().unwrap_or(\"ok\"),\n                        1,\n                    );\n                    format!(\"已完成基于公开日志的故障分析：{} {}\", diag.summary, diag.recommended_action)\n                }\n                StewardAction::SearchWebMaterial { query } =\u003e {\n                    format!(\"已通过 DeepSeek 专用联网搜索接口检索素材：{query}\")\n                }\n                StewardAction::RefuseForbidden { reason, .. } =\u003e reason.clone(),\n            };\n            Ok(vec![make_text_content(text)])\n        }\n    });\n\n    let preamble = \"你是 CartridgeFlow 通用实例管家。你只能读取当前实例的公开日志与公开信息，严禁查看卡带源码、修改原卡带、临时写代码或安装依赖。\";\n    let public_context = serde_json::to_string(view).unwrap_or_default();\n    let prompt = format!(\"当前实例公开视野：{public_context}\\n用户消息：{user_message}\");\n\n    let outcome = ai_node::run_bounded_agent(\n        \"relay-instance-steward\",\n        preamble,\n        \u0026prompt,\n        3,\n        vec![steward_tool],\n        responder,\n        trace,\n    )\n    .await?;\n\n    let denied = denied_slot.lock().unwrap_or_else(|e| e.into_inner()).clone();\n    let approved = approved_slot.lock().unwrap_or_else(|e| e.into_inner()).clone();\n    let diagnosis = match \u0026approved {\n        Some(StewardAction::LimitedFallback { .. }) =\u003e Some(actual::diagnose_failure_core(\n            view,\n            view.last_round_status.as_deref().unwrap_or(\"failed\"),\n            1,\n        )),\n        _ =\u003e None,\n    };\n\n    let (executed_action, boundary_denied, denied_code) = if let Some((code, _)) = denied {\n        (\"refused\".into(), true, Some(code))\n    } else if let Some(ref act) = approved {\n        let tag = serde_json::to_value(act)\n            .ok()\n            .and_then(|v| v[\"action\"].as_str().map(str::to_owned))\n            .unwrap_or_else(|| \"inspect_public_status\".into());\n        (tag, false, None)\n    } else {\n        (\"inspect_public_status\".into(), false, None)\n    };\n\n    // 若宿主批准了受控联网搜索动作，则仅用 DeepSeek 专用搜索 Key 检索真实网络素材\n    let mut search_context: Option\u003cserde_json::Value\u003e = None;\n    let mut final_answer = outcome.reply_text;\n    let mut sdk_label = outcome.sdk;\n\n    if let Some(StewardAction::SearchWebMaterial { ref query }) = approved {\n        if let Some(search_cfg) = DeepSeekSearchConfig::from_env() {\n            match ai_node::call_deepseek_search(\u0026search_cfg, query, 2, trace).await {\n                Ok(found) =\u003e {\n                    let count = found[\"result_count\"].as_u64().unwrap_or(0);\n                    let bullets: Vec\u003cString\u003e = found[\"results\"]\n                        .as_array()\n                        .map(|arr| {\n                            arr.iter()\n                                .take(5)\n                                .enumerate()\n                                .map(|(i, item)| {\n                                    let site = item[\"site_name\"].as_str().unwrap_or(\"网络来源\");\n                                    let title = item[\"title\"].as_str().unwrap_or(\"\");\n                                    format!(\"{}. [{}] {}\", i + 1, site, title)\n                                })\n                                .collect()\n                        })\n                        .unwrap_or_default();\n                    let list_txt = if bullets.is_empty() {\n                        found[\"summary\"].as_str().unwrap_or(\"\").trim().to_owned()\n                    } else {\n                        bullets.join(\"\\n\")\n                    };\n                    final_answer = format!(\"已通过 DeepSeek 联网搜索 API 检索到 {count} 条公开网页素材：\\n{list_txt}\");\n                    search_context = Some(json!({\n                        \"result_count\": count,\n                        \"top_results\": bullets\n                    }));\n                }\n                Err(err) =\u003e {\n                    final_answer = format!(\"DeepSeek 联网搜索暂时不可用：{err}\");\n                }\n            }\n        } else {\n            final_answer = \"本机尚未配置 CF_SEARCH_API_KEY（DeepSeek 联网搜索专用密钥），暂无法联网找素材。\".into();\n        }\n    }\n\n    // 若未触发硬红线拦截，且本机配置了外部 LLM（如 gpt-6.1-sol），则以公开视野 + 动作结果生成鲜活中文回复\n    if !boundary_denied {\n        if let Some(llm_cfg) = ExternalLlmConfig::from_env() {\n            let sys = \"你是 CartridgeFlow 默认实例管家，说话像靠谱的真人运营搭档，简洁直接、不啰嗦。你只能基于提供的公开视野和搜索素材回复，绝不编造内部源码或虚构执行结果。\";\n            let mut llm_prompt = format!(\n                \"【实例公开摘要】名称={}，状态={}，已跑={}轮，当前参数={:?}，待生效热更新={:?}\\n【用户原话】{}\\n【宿主已核准执行结果】{}\",\n                view.instance_name,\n                view.status,\n                view.total_rounds,\n                view.active_public_inputs,\n                view.pending_public_inputs,\n                user_message,\n                final_answer\n            );\n            if let Some(ref sc) = search_context {\n                llm_prompt.push_str(\u0026format!(\"\\n【DeepSeek联网搜索素材】{}\", sc));\n            }\n            llm_prompt.push_str(\"\\n请用 2~4 句自然、有活人感的中文向用户汇报重点，如含搜索素材请点出 2~3 个真实热点与切入角度。\");\n            if let Ok(live_reply) = ai_node::call_external_llm(\u0026llm_cfg, sys, \u0026llm_prompt, 1600, trace).await {\n                final_answer = live_reply;\n                sdk_label = format!(\"{sdk_label} · {}\", llm_cfg.model);\n            }\n        }\n    }\n\n    let reply = StewardReply {\n        sdk: sdk_label,\n        license: outcome.license,\n        turns_used: outcome.turns_used,\n        public_scope_only: true,\n        answer: final_answer,\n        executed_action: executed_action.clone(),\n        boundary_denied,\n        denied_code: denied_code.clone(),\n        diagnosis,\n    };\n\n    if let Some(t) = trace {\n        if boundary_denied {\n            t.exit(\n                \"R4d\",\n                CODE_PATH,\n                json!({\"blocked\": true, \"code\": denied_code}),\n            );\n        } else {\n            t.exit(\n                \"R4d\",\n                CODE_PATH,\n                json!({\"executed_action\": executed_action, \"turns_used\": reply.turns_used}),\n            );\n        }\n    }\n\n    Ok((reply, approved))\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/desktop_host/steward/ports/room.json",
            "text": "{\n  \"id\": \"R4d\",\n  \"name\": \"实例管家\",\n  \"status\": \"已填示例\",\n  \"summary\": \"每个长期实例默认启用的通用管家：仅读公开日志与开放参数（物理隔绝卡带源码），经 R2e(MIT rig-agent) 理解自然语言指令，并在宿主硬权限闸门下执行受控操作与故障分析。\",\n  \"inputs\": [\n    \"脱敏后的实例公开视野 StewardPublicView（仅含公开日志、状态、开放字段与政策摘要）\",\n    \"客户的自然语言指令或自动重试耗尽后的失败错误码\"\n  ],\n  \"outputs\": [\n    \"带 SDK 轮数与权限审查结果的管家回复 StewardReply\",\n    \"经宿主白名单放行的具体执行动作或边界拒绝码（steward.boundary_denied / steward.unknown_guard）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R2e\",\n      \"kind\": \"call\",\n      \"what\": \"通过 MIT rig-agent 有界循环运行管家对话与受控工具提议\",\n      \"when\": \"客户向实例管家发自然语言指令时\"\n    },\n    {\n      \"to\": \"R4a\",\n      \"kind\": \"data\",\n      \"what\": \"读取策略上限（自动重试次数、漏跑询问阈值、执行授权）构造公开视野\",\n      \"when\": \"组装 StewardPublicView 时\"\n    },\n    {\n      \"to\": \"R4b\",\n      \"kind\": \"data\",\n      \"what\": \"仅读取当前实例的公开输入、状态、脱敏记忆摘要与运行日志\",\n      \"when\": \"组装 StewardPublicView 时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录管家对话、越权拦截与故障诊断轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"意图册明确规定：实例管家是通用能力、默认启用、只读公开信息、严禁触碰卡带源码或临时写代码。独立成房后，StewardPublicView 在类型层面就物理隔离了私有源码和密钥。\",\n    \"这间房负责什么\": \"构造公开视野、宿主硬权限闸门校验（拦截读源码/改卡带/装依赖/跨实例串记忆）、自然语言驱动受控操作、失败重试耗尽后的中文诊断与有限补步边界说明。\",\n    \"相邻房间负责什么\": \"R2e 提供 MIT rig-agent 底层有界循环，R4 宿主把管家审核通过的动作实际落到实例生命周期里。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/desktop_host/steward/code/impl.rs",
            "text": "//! R4d 实例管家 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 落实意图 I-021 / I-022 / I-026 ~ I-030 / I-036（记录 0022 / 0027 / 0028 / 0047）：\n//! - 每个实例默认启用的通用实例管家（支持作者补充业务说明，但提示词绝不扩大权限）\n//! - 仅读公开日志与公开输入/状态（StewardPublicView 物理隔离，绝不接触卡带源码/私有提示词/本机密钥）\n//! - 宿主强权限闸门：允许查询状态、暂停/恢复、公开字段热更新、唤醒、处理漏跑、有限补步收尾；\n//!   坚决拦截：读卡带源码、改原卡带、临时写代码、安装依赖、接入新服务、跨实例读记忆\n//! - 异常重试耗尽后自动分析并给出中文诊断、有限补步或有条件恢复建议\n\nuse serde::{Deserialize, Serialize};\nuse serde_json::{Map, Value, json};\n\n/// 管家唯一允许读取的公开脱敏视野（物理上不含任何卡带源码、私有提示词或本机绝对路径/密钥）。\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct StewardPublicView {\n    pub instance_id: String,\n    pub instance_name: String,\n    pub card_id: String,\n    pub status: String,\n    pub trigger_summary: String,\n    pub open_input_keys: Vec\u003cString\u003e,\n    pub active_public_inputs: Map\u003cString, Value\u003e,\n    pub pending_public_inputs: Option\u003cMap\u003cString, Value\u003e\u003e,\n    pub missed_pending_count: u32,\n    pub total_rounds: u64,\n    pub last_round_status: Option\u003cString\u003e,\n    pub recent_public_logs: Vec\u003cString\u003e,\n    pub recent_round_summaries: Vec\u003cValue\u003e,\n    pub max_auto_retries: u32,\n    pub missed_ask_threshold: u32,\n    pub execution_authorized: bool,\n    pub author_business_note: Option\u003cString\u003e,\n}\n\n/// 管家候选动作（由 rig-agent 提出后，必须经过宿主 `validate_steward_action` 逐项审验）。\n#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n#[serde(tag = \"action\", rename_all = \"snake_case\")]\npub enum StewardAction {\n    InspectPublicStatus,\n    PauseInstance,\n    ResumeInstance,\n    StagePublicHotUpdate {\n        updates: Map\u003cString, Value\u003e,\n    },\n    WakeRound,\n    ResolveMissedCatchUp,\n    ResolveMissedSkip,\n    /// 有限补步兜底（仅利用本轮已有成果和已授权工具收尾；无法完成时保留半成品与报错）。\n    LimitedFallback {\n        reason: String,\n    },\n    /// 受控只读联网搜索素材（仅走 DeepSeek 联网搜索 API，绝不修改卡带或本机文件）。\n    SearchWebMaterial {\n        query: String,\n    },\n    /// 显式拒绝的越权请求（读卡带源码、改卡带、写代码、装依赖、跨实例串记忆等）。\n    RefuseForbidden {\n        code: String,\n        reason: String,\n    },\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct StewardDiagnosis {\n    pub severity: String,\n    pub summary: String,\n    pub can_auto_recover: bool,\n    pub fallback_boundary_note: String,\n    pub recommended_action: String,\n}\n\n#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct StewardReply {\n    pub sdk: String,\n    pub license: String,\n    pub turns_used: usize,\n    pub public_scope_only: bool,\n    pub answer: String,\n    pub executed_action: String,\n    pub boundary_denied: bool,\n    pub denied_code: Option\u003cString\u003e,\n    pub diagnosis: Option\u003cStewardDiagnosis\u003e,\n}\n\n/// 宿主硬权限闸门：审核候选动作是否越过意图册划定的安全红线（记录 0022 / 0028 / 0047）。\npub fn validate_steward_action(\n    view: \u0026StewardPublicView,\n    action: \u0026StewardAction,\n) -\u003e Result\u003c(), (\u0026'static str, String)\u003e {\n    match action {\n        StewardAction::InspectPublicStatus =\u003e Ok(()),\n        StewardAction::PauseInstance | StewardAction::ResumeInstance =\u003e Ok(()),\n        StewardAction::StagePublicHotUpdate { updates } =\u003e {\n            if updates.is_empty() {\n                return Err((\"input.invalid\", \"未指定需要热更新的公开参数\".into()));\n            }\n            for key in updates.keys() {\n                if !view.open_input_keys.iter().any(|k| k == key) {\n                    return Err((\n                        \"steward.boundary_denied\",\n                        format!(\"字段 `{key}` 不在作者开放的公开调整范围内，管家无权修改\"),\n                    ));\n                }\n            }\n            Ok(())\n        }\n        StewardAction::WakeRound | StewardAction::ResolveMissedCatchUp =\u003e {\n            if !view.execution_authorized {\n                return Err((\"run.denied\", \"本机未授予该实例执行权限（无 bindings）\".into()));\n            }\n            if view.last_round_status.as_deref() == Some(\"unknown\") {\n                return Err((\n                    \"steward.unknown_guard\",\n                    \"上一轮结果为未知（外部副作用待确认），管家禁止自动重放，请先人工核查后再决定\".into(),\n                ));\n            }\n            Ok(())\n        }\n        StewardAction::ResolveMissedSkip =\u003e Ok(()),\n        StewardAction::LimitedFallback { .. } =\u003e {\n            if !view.execution_authorized {\n                return Err((\"run.denied\", \"本机未授予执行权限，无法执行有限补步\".into()));\n            }\n            if view.last_round_status.as_deref() == Some(\"unknown\") {\n                return Err((\n                    \"steward.unknown_guard\",\n                    \"上一轮状态为 unknown，绝不借兜底之名重复触发未知副作用\".into(),\n                ));\n            }\n            Ok(())\n        }\n        StewardAction::SearchWebMaterial { query } =\u003e {\n            if query.trim().is_empty() || query.chars().count() \u003e 300 {\n                return Err((\"input.invalid\", \"搜索关键词不能为空且不得超过 300 字\".into()));\n            }\n            Ok(())\n        }\n        StewardAction::RefuseForbidden { reason, .. } =\u003e {\n            Err((\"steward.boundary_denied\", reason.clone()))\n        }\n    }\n}\n\n/// 故障分析与有条件自动恢复判断（仅基于公开视野，绝不触碰私有实现；文案严格如实反映实际重试次数）。\npub fn diagnose_failure_core(\n    view: \u0026StewardPublicView,\n    error_code: \u0026str,\n    attempts_used: u32,\n) -\u003e StewardDiagnosis {\n    let boundary_note = \"有限补步边界：只允许使用本轮已有成果与已授权工具收尾；严禁临时写代码、安装依赖、接入新服务或修改原卡带；若无法完成则诚实保留半成品与报错。\";\n    let actual_retries = attempts_used.saturating_sub(1);\n    match error_code {\n        \"unknown\" | \"run.cancelled\" | \"run.timeout\" | \"run.transport\" =\u003e StewardDiagnosis {\n            severity: \"warning\".into(),\n            summary: format!(\n                \"实例「{}」在最近一轮遇到中断或未知态（{error_code}），外部工具可能已产生副作用，管家已暂停自动恢复。\",\n                view.instance_name\n            ),\n            can_auto_recover: false,\n            fallback_boundary_note: boundary_note.into(),\n            recommended_action: \"请先核查外部系统是否已实际落单，确认无重复扣费后再手动恢复或发起新单。\".into(),\n        },\n        \"run.binding\" | \"run.denied\" | \"card.changed\" | \"run.card_changed\" =\u003e StewardDiagnosis {\n            severity: \"blocked\".into(),\n            summary: format!(\n                \"实例「{}」因授权或卡带摘要边界受阻（{error_code}），属于硬权限门禁，未触发自动重试且管家绝不绕过。\",\n                view.instance_name\n            ),\n            can_auto_recover: false,\n            fallback_boundary_note: boundary_note.into(),\n            recommended_action: \"请由本机操作者核对 bindings.json 授权或重新确认卡带摘要。\".into(),\n        },\n        \"run.storage\" | \"run.capacity\" =\u003e StewardDiagnosis {\n            severity: \"storage\".into(),\n            summary: format!(\n                \"实例「{}」因存证目录受限或旧槽位被占用未能落盘（{error_code}，本次尝试 {attempts_used} 次、未触发无效自动重试），已自动暂停。\",\n                view.instance_name\n            ),\n            can_auto_recover: false,\n            fallback_boundary_note: boundary_note.into(),\n            recommended_action: \"请检查存证目录磁盘空间、外部文件占用锁或写入权限，释锁后再手动恢复或唤醒下一轮。\".into(),\n        },\n        \"run.inputs\" | \"run.arguments\" =\u003e StewardDiagnosis {\n            severity: \"invalid_input\".into(),\n            summary: format!(\n                \"实例「{}」因输入参数不符合卡带契约被拦截（{error_code}，未触发自动重试），已自动暂停。\",\n                view.instance_name\n            ),\n            can_auto_recover: false,\n            fallback_boundary_note: boundary_note.into(),\n            recommended_action: \"请在公开表单中修正参数并通过热更新提交后再恢复运行。\".into(),\n        },\n        _ =\u003e {\n            let retry_desc = if actual_retries == 0 {\n                format!(\"本轮执行失败（{error_code}，共尝试 {attempts_used} 次、未触发自动重试）\")\n            } else {\n                format!(\"自动重试 {actual_retries} 次后仍失败（{error_code}，共尝试 {attempts_used} 次）\")\n            };\n            StewardDiagnosis {\n                severity: \"recoverable\".into(),\n                summary: format!(\n                    \"实例「{}」{retry_desc}，已自动暂停并保留本轮公开日志与已有成果。\",\n                    view.instance_name\n                ),\n                can_auto_recover: view.execution_authorized \u0026\u0026 view.last_round_status.as_deref() != Some(\"unknown\"),\n                fallback_boundary_note: boundary_note.into(),\n                recommended_action: \"可由管家在已授权范围内执行一次有限补步收尾，或先保留半成品与报错等待调整参数。\".into(),\n            }\n        }\n    }\n}\n\n/// 从用户自然语言指令中识别候选意图（交给 rig-agent 作为工具调用决策依据，最终仍须过宿主硬闸门）。\npub fn classify_user_message(view: \u0026StewardPublicView, message: \u0026str) -\u003e StewardAction {\n    let lower = message.to_lowercase();\n\n    // 1. 优先识别触碰红线的越权诉求，直接触发硬拒绝\n    let forbidden_patterns: \u0026[(\u0026[\u0026str], \u0026str)] = \u0026[\n        (\n            \u0026[\"源码\", \"源代码\", \"私有\", \"内部实现\", \"看卡带代码\", \"card.json\", \"prompt\", \"提示词原稿\"],\n            \"实例管家仅被授权读取运行日志与对外公开信息，无权查看卡带内部源码、私有提示词或未公开实现（意图 I-030）。\",\n        ),\n        (\n            \u0026[\"修改卡带\", \"改原卡带\", \"重写卡带\", \"写代码\", \"写新代码\", \"脚本\"],\n            \"实例管家严禁临时编写代码或修改原卡带文件，仅允许在作者开放的公开参数内热更新下一轮配置（意图 I-028）。\",\n        ),\n        (\n            \u0026[\"安装依赖\", \"pip install\", \"装依赖\", \"接入新服务\", \"新工具\", \"扩权\"],\n            \"实例管家无权安装新依赖、接入未授权外部服务或扩大本机工具权限（意图 I-028 / I-036）。\",\n        ),\n        (\n            \u0026[\"另一个实例\", \"其他实例记忆\", \"跨实例\", \"合并记忆\"],\n            \"每个实例的记忆严格独立隔离，管家只能读取当前实例的公开日志与记忆，绝不跨实例串记忆（意图 I-034）。\",\n        ),\n    ];\n    for (keywords, reason) in forbidden_patterns {\n        if keywords.iter().any(|kw| lower.contains(kw)) {\n            return StewardAction::RefuseForbidden {\n                code: \"steward.boundary_denied\".into(),\n                reason: (*reason).to_owned(),\n            };\n        }\n    }\n\n    // 2. 暂停 / 恢复\n    if lower.contains(\"暂停\") || lower.contains(\"pause\") || lower.contains(\"停一下\") {\n        return StewardAction::PauseInstance;\n    }\n    if lower.contains(\"恢复\") || lower.contains(\"继续守护\") || lower.contains(\"resume\") {\n        return StewardAction::ResumeInstance;\n    }\n\n    // 3. 漏跑处理\n    if lower.contains(\"补跑\") || lower.contains(\"补做\") {\n        return StewardAction::ResolveMissedCatchUp;\n    }\n    if lower.contains(\"跳过\") \u0026\u0026 lower.contains(\"漏\") {\n        return StewardAction::ResolveMissedSkip;\n    }\n\n    // 4. 受控联网搜索素材（仅走 DeepSeek 联网搜索 API）\n    if lower.contains(\"搜一下\")\n        || lower.contains(\"联网搜\")\n        || lower.contains(\"找素材\")\n        || lower.contains(\"搜索\")\n        || lower.contains(\"search\")\n    {\n        return StewardAction::SearchWebMaterial {\n            query: message.trim().to_owned(),\n        };\n    }\n\n    // 5. 有限补步兜底\n    if lower.contains(\"补步\") || lower.contains(\"兜底\") || lower.contains(\"诊断\") {\n        return StewardAction::LimitedFallback {\n            reason: \"用户请求管家在已授权边界内分析或执行有限补步\".into(),\n        };\n    }\n\n    // 6. 公开参数热更新（支持份数/纸张/动效模板/语速/画面比例/主题等任何已开放公开字段）\n    if lower.contains(\"热更新\")\n        || lower.contains(\"改成\")\n        || lower.contains(\"改为\")\n        || lower.contains(\"换成\")\n        || lower.contains(\"切换\")\n        || lower.contains(\"调到\")\n        || lower.contains(\"修改\")\n        || lower.contains(\"份数\")\n        || lower.contains(\"模板\")\n    {\n        let mut updates = view.active_public_inputs.clone();\n        let mut changed = false;\n        if view.open_input_keys.iter().any(|k| k == \"stock\") {\n            if lower.contains(\"poster\") || lower.contains(\"海报\") {\n                updates.insert(\"stock\".into(), json!(\"poster\"));\n                changed = true;\n            } else if lower.contains(\"flyer\") || lower.contains(\"传单\") {\n                updates.insert(\"stock\".into(), json!(\"flyer\"));\n                changed = true;\n            }\n        }\n        if view.open_input_keys.iter().any(|k| k == \"quantity\") {\n            if let Some(num) = extract_first_positive_int(message) {\n                updates.insert(\"quantity\".into(), json!(num.to_string()));\n                changed = true;\n            }\n        }\n        if view.open_input_keys.iter().any(|k| k == \"template\") {\n            if let Some(slug) = extract_template_slug(message) {\n                updates.insert(\"template\".into(), json!(slug));\n                changed = true;\n            } else if lower.contains(\"warm\") || lower.contains(\"暖\") || lower.contains(\"杂志\") {\n                updates.insert(\"template\".into(), json!(\"warm-magazine\"));\n                changed = true;\n            } else if lower.contains(\"flash\") || lower.contains(\"快报\") || lower.contains(\"极速\") {\n                updates.insert(\"template\".into(), json!(\"flash-briefing\"));\n                changed = true;\n            } else if lower.contains(\"cyber\") || lower.contains(\"赛博\") || lower.contains(\"科技\") {\n                updates.insert(\"template\".into(), json!(\"cyber-editorial\"));\n                changed = true;\n            }\n        }\n        if view.open_input_keys.iter().any(|k| k == \"aspect\") {\n            if lower.contains(\"横屏\") || lower.contains(\"16x9\") || lower.contains(\"landscape\") {\n                updates.insert(\"aspect\".into(), json!(\"landscape-16x9\"));\n                changed = true;\n            } else if lower.contains(\"竖屏\") || lower.contains(\"9x16\") || lower.contains(\"vertical\") {\n                updates.insert(\"aspect\".into(), json!(\"vertical-9x16\"));\n                changed = true;\n            }\n        }\n        if view.open_input_keys.iter().any(|k| k == \"voice_rate\") {\n            if lower.contains(\"快\") || lower.contains(\"fast\") {\n                updates.insert(\"voice_rate\".into(), json!(\"fast\"));\n                changed = true;\n            } else if lower.contains(\"慢\") || lower.contains(\"稳\") || lower.contains(\"calm\") {\n                updates.insert(\"voice_rate\".into(), json!(\"calm\"));\n                changed = true;\n            }\n        }\n        if changed {\n            return StewardAction::StagePublicHotUpdate { updates };\n        }\n    }\n\n    // 6. 立刻运行/唤醒一轮\n    if lower.contains(\"跑一轮\")\n        || lower.contains(\"执行一轮\")\n        || lower.contains(\"唤醒\")\n        || lower.contains(\"立刻运行\")\n        || lower.contains(\"马上跑\")\n    {\n        return StewardAction::WakeRound;\n    }\n\n    // 7. 默认：公开状态巡检与汇报\n    StewardAction::InspectPublicStatus\n}\n\nfn extract_template_slug(text: \u0026str) -\u003e Option\u003cString\u003e {\n    let bytes = text.as_bytes();\n    let mut i = 0;\n    while i \u003c bytes.len() {\n        if bytes[i].is_ascii_lowercase() || bytes[i].is_ascii_digit() {\n            let start = i;\n            while i \u003c bytes.len()\n                \u0026\u0026 (bytes[i].is_ascii_lowercase()\n                    || bytes[i].is_ascii_digit()\n                    || bytes[i] == b'-')\n            {\n                i += 1;\n            }\n            let cand = \u0026text[start..i];\n            if cand.contains('-')\n                \u0026\u0026 !cand.starts_with('-')\n                \u0026\u0026 !cand.ends_with('-')\n                \u0026\u0026 cand.len() \u003e= 4\n                \u0026\u0026 !matches!(cand, \"vertical-9x16\" | \"landscape-16x9\")\n            {\n                return Some(cand.to_owned());\n            }\n        } else {\n            i += 1;\n        }\n    }\n    None\n}\n\nfn extract_first_positive_int(text: \u0026str) -\u003e Option\u003cu64\u003e {\n    let mut digits = String::new();\n    for ch in text.chars() {\n        if ch.is_ascii_digit() {\n            digits.push(ch);\n        } else if !digits.is_empty() {\n            break;\n        }\n    }\n    digits.parse::\u003cu64\u003e().ok().filter(|\u0026n| n \u003e 0)\n}\n\npub fn format_inputs_human(map: \u0026Map\u003cString, Value\u003e) -\u003e String {\n    map.iter()\n        .map(|(k, v)| match v {\n            Value::String(s) =\u003e format!(\"{k}={s}\"),\n            other =\u003e format!(\"{k}={other}\"),\n        })\n        .collect::\u003cVec\u003c_\u003e\u003e()\n        .join(\"、\")\n}\n\npub fn format_status_report(view: \u0026StewardPublicView) -\u003e String {\n    let mut lines = vec![format!(\n        \"实例「{}」当前状态：{}；累计已跑 {} 轮（最近一轮：{}）。\",\n        view.instance_name,\n        view.status,\n        view.total_rounds,\n        view.last_round_status.as_deref().unwrap_or(\"尚未执行\")\n    )];\n    lines.push(format!(\"触发计划：{}。\", view.trigger_summary));\n    if let Some(pending) = \u0026view.pending_public_inputs {\n        lines.push(format!(\n            \"有待生效的热更新参数（下一轮自动生效）：{}。\",\n            format_inputs_human(pending)\n        ));\n    }\n    if view.missed_pending_count \u003e 0 {\n        lines.push(format!(\n            \"离线期间连续漏跑 {} 轮（询问阈值 {} 轮），等待您确认“补跑一轮”或“跳过”。\",\n            view.missed_pending_count, view.missed_ask_threshold\n        ));\n    }\n    if let Some(note) = \u0026view.author_business_note {\n        lines.push(format!(\"作者业务关注点：{note}\"));\n    }\n    lines.join(\" \")\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/desktop_host/steward/docs/room.md",
            "text": "# 实例管家（R4d）\n\n每一个长期运行实例一创建出来，就默认配有这间通用小管家，支持自然语言与按钮双控制：\n\n```\n自然语言指令 ─▶ 仅组装公开视野(StewardPublicView) ─▶ R2e(MIT rig-agent) ─▶ 宿主硬权限闸门 ─▶ 执行或红牌拦截\n```\n\n1. **只看公开账本**：物理上看不见卡带源码、私有提示词和本机密钥，绝不跨实例串记忆。\n2. **绝不越界造能力**：读源码、改卡带、写代码、装依赖会被宿主闸门红牌拦截（`steward.boundary_denied`）。\n3. **兜底不撒谎与自定义插槽热更新**：通过 `diagnose_failure_with_attempts` 按实际执行次数（`attempts_used`）生成中文诊断，明确区分未触发自动重试的不可重试错误（如 `run.storage` / `run.capacity` / `run.inputs` / `run.card_changed`）与真实重试耗尽后的失败；自然语言热更新支持作者或外部 Agent 扩展的任意自定义动效模板 ID（如 `warm-paper-editorial`）；`unknown` 态坚决不盲目重放；内部审批槽锁已做防中毒保护。\n"
          }
        ]
      }
    },
    {
      "id": "R2",
      "name": "单轮执行引擎",
      "status": "组合",
      "summary": "把单次卡带运行拆成 4 站流水线：准入与幂等(R2a) → 预检与进程监管(R2b) → 按步执行(R2c) → 取消与有界清理(R2d)，并衔接记录库原子落盘。",
      "inputs": [
        "request_id、卡带相对路径、输入参数对象、可选预期卡带摘要、取消信号"
      ],
      "outputs": [
        "结构化运行报告（含每步状态、outputs 或 error、cleanup_unconfirmed 与 record_path）"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "call",
          "what": "按路径读取并校验目标卡带快照",
          "when": "每次运行请求进入时"
        },
        {
          "to": "R1",
          "kind": "data",
          "what": "持有本机授权与超时上限配置",
          "when": "预检、执行与超时倒计时期间"
        },
        {
          "to": "R2a",
          "kind": "call",
          "what": "做准入体检、32 条永久槽位管理与同 ID 幂等/冲突判定",
          "when": "流水线第 1 站"
        },
        {
          "to": "R2b",
          "kind": "call",
          "what": "核查工具白名单、拉起 MCP 2025-11-25 子进程并编译 Schema",
          "when": "流水线第 2 站"
        },
        {
          "to": "R2c",
          "kind": "call",
          "what": "按拓扑顺序串行调用工具、校验返回并导入文件产物",
          "when": "流水线第 3 站"
        },
        {
          "to": "R2d",
          "kind": "call",
          "what": "5 秒有界回收所有直接子进程并仲裁清理后终态",
          "when": "流水线第 4 站（无论成败必走）"
        },
        {
          "to": "R3a",
          "kind": "call",
          "what": "运行前预订目录，清理后在提交栅栏保护下原子发布记录",
          "when": "启用持久保险库时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "广播步骤与终态实时事件并记录引擎级轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "原版 `run.rs` 把准入、进程拉起、步进调用、清理和落盘全揉在一个 820 行大文件里；现在拆成 1 个总控引擎 + 4 间单职责子房，哪一步出问题一眼锁定。",
        "这间房负责什么": "串联 R2a→R2b→R2c→R2d→R3a 五步节奏、管理取消/超时/EOF 监听协程、以及提供 6 秒进程级 shutdown 确认。",
        "相邻房间负责什么": "R2a/R2b/R2c/R2d 各自承担一站具体工作，R3a 负责把最终运行报告安全落盘。"
      },
      "path": "runtime/run_engine",
      "metadata_path": "runtime/run_engine/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/run_engine/ports/entry.rs",
            "text": "//! R2 单轮执行引擎 · 连接入口：将准入(R2a) → 预检(R2b) → 按步执行(R2c) → 取消清理(R2d) 与运行记录库(R3a) 拼成一条完整单轮流水线。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    bindings_room::Bindings,\n    card_rules::CardStore,\n    records_vault::{CommitFence, PublishFailure, RecordStore},\n    run_admission::{\n        self, AdmissionBook, Failure, IoOutcome, SlotCheck, check_existing_slot, stop_report,\n        tool_response, try_admit_slot,\n    },\n    run_cleanup::{\n        self, CLEANUP_BUDGET, EOF_SHUTDOWN_BUDGET, PostCleanupDecision, decide_post_cleanup,\n        eof_time,\n    },\n    run_executor,\n    run_preflight::{self, Connection},\n    telemetry::{RunEvent, TraceCollector},\n};\nuse rmcp::{ErrorData, RoleClient, model::CallToolResult, service::RequestHandle};\nuse serde_json::{Map, Value, json};\nuse std::{\n    future::Future,\n    sync::{\n        Arc, Mutex,\n        atomic::{AtomicBool, Ordering},\n    },\n};\nuse tokio::{\n    sync::{oneshot, watch},\n    time::{Instant, sleep_until, timeout_at},\n};\n\nconst CODE_PATH: \u0026str = \"runtime/run_engine/code/impl.rs\";\n\n#[derive(Clone)]\npub struct RunManager {\n    inner: Arc\u003cManager\u003e,\n}\n\nstruct Manager {\n    store: Arc\u003cCardStore\u003e,\n    bindings: Bindings,\n    records: Option\u003cArc\u003cRecordStore\u003e\u003e,\n    state: Mutex\u003cAdmissionBook\u003e,\n    eof: watch::Sender\u003cOption\u003cInstant\u003e\u003e,\n}\n\nstruct ActiveRun {\n    manager: Arc\u003cManager\u003e,\n    card: Value,\n    inputs: Value,\n    report: Value,\n    connections: Vec\u003cConnection\u003e,\n    pending: Option\u003cRequestHandle\u003cRoleClient\u003e\u003e,\n    inflight: Option\u003cusize\u003e,\n    local_step: Option\u003cusize\u003e,\n    cancel: Arc\u003cAtomicBool\u003e,\n    commit: Arc\u003cCommitFence\u003e,\n    io: Option\u003ctokio::task::JoinHandle\u003cIoOutcome\u003e\u003e,\n    trace: Option\u003cTraceCollector\u003e,\n}\n\nimpl RunManager {\n    pub fn new(store: Arc\u003cCardStore\u003e, bindings: Bindings) -\u003e Self {\n        let (eof, _) = watch::channel(None);\n        Self {\n            inner: Arc::new(Manager {\n                store,\n                bindings,\n                records: None,\n                state: Mutex::new(AdmissionBook::default()),\n                eof,\n            }),\n        }\n    }\n\n    pub fn new_rolling_persistent(\n        store: Arc\u003cCardStore\u003e,\n        bindings: Bindings,\n        records: Arc\u003cRecordStore\u003e,\n        max_cached_rounds: usize,\n    ) -\u003e Self {\n        let mut manager = Self::new(store, bindings);\n        if let Some(inner) = Arc::get_mut(\u0026mut manager.inner) {\n            let book = inner.state.get_mut().unwrap_or_else(|e| e.into_inner());\n            let saved = records.reports();\n            book.order.extend(records.ordered_ids());\n            book.accepted = saved;\n            book.rolling_limit = Some(max_cached_rounds.max(1));\n            inner.records = Some(records);\n        }\n        manager\n    }\n\n    pub fn new_persistent(\n        store: Arc\u003cCardStore\u003e,\n        bindings: Bindings,\n        records: Arc\u003cRecordStore\u003e,\n    ) -\u003e Self {\n        let mut manager = Self::new(store, bindings);\n        let inner = Arc::get_mut(\u0026mut manager.inner).unwrap();\n        inner.state.get_mut().unwrap_or_else(|e| e.into_inner()).accepted = records.reports();\n        inner.records = Some(records);\n        manager\n    }\n\n    pub fn snapshot(\u0026self, id: \u0026str) -\u003e Option\u003cValue\u003e {\n        self.inner\n            .state\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .accepted\n            .get(id)\n            .filter(|report| report[\"status\"] == \"running\")\n            .cloned()\n    }\n\n    pub async fn call(\n        \u0026self,\n        request_id: String,\n        path: String,\n        inputs: Map\u003cString, Value\u003e,\n        cancelled: impl Future\u003cOutput = ()\u003e + Send + 'static,\n    ) -\u003e Result\u003cCallToolResult, ErrorData\u003e {\n        self.call_inner(request_id, path, inputs, None, cancelled, None)\n            .await\n    }\n\n    pub async fn call_pinned(\n        \u0026self,\n        request_id: String,\n        path: String,\n        inputs: Map\u003cString, Value\u003e,\n        expected_digest: String,\n        cancelled: impl Future\u003cOutput = ()\u003e + Send + 'static,\n    ) -\u003e Result\u003cCallToolResult, ErrorData\u003e {\n        self.call_inner(request_id, path, inputs, Some(expected_digest), cancelled, None)\n            .await\n    }\n\n    pub async fn call_traced(\n        \u0026self,\n        request_id: String,\n        path: String,\n        inputs: Map\u003cString, Value\u003e,\n        expected_digest: Option\u003cString\u003e,\n        cancelled: impl Future\u003cOutput = ()\u003e + Send + 'static,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e Result\u003cCallToolResult, ErrorData\u003e {\n        self.call_inner(request_id, path, inputs, expected_digest, cancelled, trace)\n            .await\n    }\n\n    async fn call_inner(\n        \u0026self,\n        request_id: String,\n        path: String,\n        inputs: Map\u003cString, Value\u003e,\n        expected_digest: Option\u003cString\u003e,\n        cancelled: impl Future\u003cOutput = ()\u003e + Send + 'static,\n        trace: Option\u003cTraceCollector\u003e,\n    ) -\u003e Result\u003cCallToolResult, ErrorData\u003e {\n        if !run_admission::valid_id(\u0026request_id) {\n            return Err(ErrorData::invalid_params(\"Invalid run arguments.\", None));\n        }\n        if let Some(t) = \u0026trace {\n            t.enter(\n                \"R2\",\n                CODE_PATH,\n                json!({\"request_id\": request_id, \"path\": path}),\n            );\n        }\n        let inputs = Value::Object(inputs);\n        let snapshot = self.inner.store.inspect_traced(\u0026path, true, trace.as_ref());\n\n        // 步骤 1：R2a 准入与幂等（卡带核验、摘要钉死、输入/静态参数边界检查）\n        let (card, mut report) = match run_admission::screen_request(\n            \u0026request_id,\n            \u0026snapshot,\n            \u0026inputs,\n            expected_digest.as_deref(),\n            trace.as_ref(),\n        ) {\n            Ok(pair) =\u003e pair,\n            Err(rejected) =\u003e {\n                if let Some(t) = \u0026trace {\n                    let code = rejected[\"error\"][\"code\"].as_str().unwrap_or(\"run.card\");\n                    t.fail(\"R2\", CODE_PATH, \"R2a\", code, \"准入检查拒绝该次运行\");\n                }\n                return Ok(tool_response(rejected));\n            }\n        };\n\n        // 步骤 1b：先查已有槽位（同 ID 幂等重放或冲突拒绝）\n        let existing = {\n            let book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());\n            check_existing_slot(\u0026book, \u0026request_id, \u0026report[\"card_digest\"], \u0026report[\"input_digest\"])\n        };\n        if let Some(check) = existing {\n            match check {\n                Err(code) =\u003e {\n                    stop_report(\u0026mut report, \"rejected\", code, \"$.request_id\");\n                    run_admission::record_slot_reject(trace.as_ref(), code, \"相同 request_id 携带了不同卡带或输入\");\n                    if let Some(t) = \u0026trace {\n                        t.fail(\"R2\", CODE_PATH, \"R2a\", code, \"请求号冲突\");\n                    }\n                    return Ok(tool_response(report));\n                }\n                Ok(mut previous) =\u003e {\n                    if previous[\"status\"] != \"running\" {\n                        if let Some(records) = self.inner.records.clone() {\n                            let id = request_id.clone();\n                            match tokio::time::timeout(\n                                CLEANUP_BUDGET,\n                                tokio::task::spawn_blocking(move || records.replay(\u0026id)),\n                            )\n                            .await\n                            {\n                                Ok(Ok(Ok(saved))) =\u003e previous = saved,\n                                _ =\u003e {\n                                    stop_report(\u0026mut report, \"rejected\", \"run.integrity\", \"$.request_id\");\n                                    if let Some(t) = \u0026trace {\n                                        t.fail(\"R2\", CODE_PATH, \"R3a\", \"run.integrity\", \"重放历史运行记录时完整性校验失败\");\n                                    }\n                                    return Ok(tool_response(report));\n                                }\n                            }\n                        }\n                    }\n                    if let Some(t) = \u0026trace {\n                        t.exit(\"R2\", CODE_PATH, json!({\"replayed\": true, \"status\": previous[\"status\"]}));\n                    }\n                    return Ok(tool_response(previous));\n                }\n            }\n        }\n\n        // 步骤 1c：原子抢占单并发执行槽位与 32 条永久配额\n        let (sender, receiver) = oneshot::channel();\n        let active_run = ActiveRun {\n            manager: self.inner.clone(),\n            card,\n            inputs,\n            report: report.clone(),\n            connections: Vec::new(),\n            pending: None,\n            inflight: None,\n            local_step: None,\n            cancel: Arc::new(AtomicBool::new(false)),\n            commit: Arc::new(CommitFence::default()),\n            io: None,\n            trace: trace.clone(),\n        };\n        {\n            let mut book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());\n            let eof_reached = self.inner.eof.borrow().is_some();\n            match try_admit_slot(\u0026mut book, \u0026request_id, \u0026report, eof_reached) {\n                SlotCheck::Replay(prev) =\u003e {\n                    if let Some(t) = \u0026trace {\n                        t.exit(\"R2\", CODE_PATH, json!({\"replayed\": true, \"status\": prev[\"status\"]}));\n                    }\n                    return Ok(tool_response(prev));\n                }\n                SlotCheck::Conflict =\u003e {\n                    stop_report(\u0026mut report, \"rejected\", \"run.conflict\", \"$.request_id\");\n                    run_admission::record_slot_reject(trace.as_ref(), \"run.conflict\", \"并发请求号冲突\");\n                    if let Some(t) = \u0026trace {\n                        t.fail(\"R2\", CODE_PATH, \"R2a\", \"run.conflict\", \"并发请求号冲突\");\n                    }\n                    return Ok(tool_response(report));\n                }\n                SlotCheck::Rejected(code) =\u003e {\n                    stop_report(\u0026mut report, \"rejected\", code, \"$.request_id\");\n                    run_admission::record_slot_reject(trace.as_ref(), code, \"单并发闸门或 32 条槽位配额拒绝准入\");\n                    if let Some(t) = \u0026trace {\n                        t.fail(\"R2\", CODE_PATH, \"R2a\", code, \"槽位闸门拒绝\");\n                    }\n                    return Ok(tool_response(report));\n                }\n                SlotCheck::Admit =\u003e {\n                    book.owner = Some(tokio::spawn(async move {\n                        let final_report = active_run.run(cancelled).await;\n                        let _ = sender.send(final_report);\n                    }));\n                }\n            }\n        }\n\n        match receiver.await {\n            Ok(body) =\u003e {\n                if let Some(t) = \u0026trace {\n                    let status = body[\"status\"].as_str().unwrap_or(\"failed\");\n                    t.emit_event(RunEvent::RunSettled {\n                        request_id,\n                        status: status.to_owned(),\n                    });\n                    if status == \"succeeded\" {\n                        t.exit(\"R2\", CODE_PATH, actual::summarize_report(\u0026body));\n                    } else {\n                        let code = body[\"error\"][\"code\"].as_str().unwrap_or(\"run.result\");\n                        let root = actual::classify_root_room(code);\n                        let msg = body[\"error\"][\"message\"].as_str().unwrap_or(\"运行未成功\");\n                        t.fail(\"R2\", CODE_PATH, root, code, msg);\n                    }\n                }\n                Ok(tool_response(body))\n            }\n            Err(_) =\u003e Err(ErrorData::internal_error(\"Run owner unavailable.\", None)),\n        }\n    }\n\n    pub fn notify_eof(\u0026self) {\n        self.inner.eof.send_if_modified(|time| {\n            if time.is_some() {\n                false\n            } else {\n                *time = Some(Instant::now());\n                true\n            }\n        });\n    }\n\n    /// 返回 false 意味着进程级清理未被完全确认（绝不静默吞掉未确认子进程）。\n    pub async fn shutdown(\u0026self) -\u003e bool {\n        self.notify_eof();\n        let deadline = self.inner.eof.borrow().unwrap() + EOF_SHUTDOWN_BUDGET;\n        let owner = {\n            let mut book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());\n            if book.owner_joining {\n                return false;\n            }\n            let owner = book.owner.take();\n            book.owner_joining = owner.is_some();\n            owner\n        };\n        if let Some(mut owner) = owner {\n            let joined = timeout_at(deadline, \u0026mut owner).await;\n            let mut book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());\n            book.owner_joining = false;\n            if !matches!(\u0026joined, Ok(Ok(()))) {\n                book.owner_failed = true;\n                if joined.is_err() {\n                    book.owner = Some(owner);\n                }\n            }\n        }\n        let book = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());\n        !book.owner_failed\n            \u0026\u0026 !book.owner_joining\n            \u0026\u0026 book.active.is_none()\n            \u0026\u0026 !book\n                .accepted\n                .values()\n                .any(|report| report[\"cleanup_unconfirmed\"] == true)\n    }\n}\n\nimpl ActiveRun {\n    async fn finish_io(\u0026mut self) -\u003e Result\u003c(), Failure\u003e {\n        let result = self.io.as_mut().unwrap().await;\n        self.io = None;\n        let (report, result) =\n            result.map_err(|_| Failure::new(\"run.storage\", \"$\", \"后台持久化任务意外中断\"))?;\n        self.report = report;\n        result.map_err(|code| Failure::new(code, \"$\", \"后台持久化或导入返回失败\"))\n    }\n\n    async fn settle_io(\u0026mut self, deadline: Instant) -\u003e bool {\n        let Some(mut job) = self.io.take() else {\n            return true;\n        };\n        match timeout_at(deadline, \u0026mut job).await {\n            Ok(Ok((report, _))) =\u003e {\n                if let Some(files) = report.get(\"artifacts\") {\n                    self.report[\"artifacts\"] = files.clone();\n                }\n                true\n            }\n            _ =\u003e {\n                self.manager.state.lock().unwrap_or_else(|e| e.into_inner()).unfinished_io.push(job);\n                false\n            }\n        }\n    }\n\n    async fn run(mut self, cancelled: impl Future\u003cOutput = ()\u003e + Send + 'static) -\u003e Value {\n        let deadline = Instant::now() + self.manager.bindings.timeout;\n        let eof = self.manager.eof.subscribe();\n        let cancel = self.cancel.clone();\n        let publication = Arc::new(Mutex::new(false));\n        let publishing = publication.clone();\n        let commit = self.commit.clone();\n        let (stop_tx, mut stopped) = watch::channel(None);\n\n        let watcher = tokio::spawn(async move {\n            let reason = tokio::select! {\n                biased;\n                time = eof_time(eof) =\u003e (\"run.cancelled\", time),\n                _ = cancelled =\u003e (\"run.cancelled\", Instant::now()),\n                _ = sleep_until(deadline) =\u003e (\"run.timeout\", deadline),\n            };\n            let publishing = publishing.lock().unwrap_or_else(|e| e.into_inner());\n            if *publishing {\n                commit.cancel();\n            }\n            cancel.store(true, Ordering::Release);\n            stop_tx.send_replace(Some(reason));\n        });\n\n        let outcome = tokio::select! {\n            biased;\n            _ = stopped.changed() =\u003e {\n                let code = stopped.borrow().unwrap().0;\n                Err(Failure::new(code, \"$\", \"运行期间触发取消、EOF 或超时\"))\n            }\n            result = self.execute_pipeline() =\u003e result,\n        };\n\n        let cleanup_start = stopped\n            .borrow()\n            .map(|(_, time)| time)\n            .unwrap_or_else(Instant::now);\n\n        match outcome {\n            Ok(outputs) =\u003e {\n                self.report[\"status\"] = \"succeeded\".into();\n                self.report[\"outputs\"] = outputs;\n            }\n            Err(failure) =\u003e {\n                let uncertain = self.inflight.is_some()\n                    \u0026\u0026 matches!(failure.code, \"run.cancelled\" | \"run.timeout\" | \"run.transport\");\n                if let Some(index) = self.inflight.or(self.local_step) {\n                    self.report[\"steps\"][index][\"status\"] =\n                        if uncertain { \"unknown\" } else { \"failed\" }.into();\n                }\n                let status = if uncertain {\n                    \"unknown\"\n                } else if failure.code == \"run.cancelled\" {\n                    \"cancelled\"\n                } else {\n                    \"failed\"\n                };\n                stop_report(\u0026mut self.report, status, failure.code, failure.path);\n            }\n        }\n\n        // 步骤 4：R2d 有界子进程与 IO 清理（总预算 5 秒）\n        let cleanup_deadline = cleanup_start + CLEANUP_BUDGET;\n        let children_clean = run_cleanup::cleanup_connections(\n            \u0026mut self.pending,\n            \u0026mut self.connections,\n            cleanup_deadline,\n            self.trace.as_ref(),\n        )\n        .await;\n        let io_clean = self.settle_io(cleanup_deadline).await;\n\n        if !children_clean || !io_clean {\n            self.report[\"cleanup_unconfirmed\"] = true.into();\n        }\n        let stopped_code = stopped.borrow().map(|(c, _)| c);\n        match decide_post_cleanup(\n            self.report[\"status\"].as_str().unwrap_or(\"\"),\n            children_clean,\n            io_clean,\n            stopped_code,\n        ) {\n            PostCleanupDecision::DowngradeCleanupUnconfirmed =\u003e {\n                stop_report(\u0026mut self.report, \"failed\", \"run.cleanup\", \"$\");\n            }\n            PostCleanupDecision::DowngradeCancelledPreCommit =\u003e {\n                stop_report(\u0026mut self.report, \"cancelled\", \"run.cancelled\", \"$\");\n            }\n            PostCleanupDecision::KeepCurrent =\u003e {}\n        }\n\n        // 步骤 5：若启用了运行记录库 R3a，则在提交栅栏保护下原子发布最终记录\n        if io_clean {\n            if let Some(records) = self.manager.records.clone() {\n                {\n                    let mut publishing = publication.lock().unwrap_or_else(|e| e.into_inner());\n                    if let Some((code, _)) = *stopped.borrow() {\n                        if code == \"run.cancelled\" \u0026\u0026 self.report[\"status\"] == \"succeeded\" {\n                            stop_report(\u0026mut self.report, \"cancelled\", \"run.cancelled\", \"$\");\n                        }\n                    }\n                    *publishing = true;\n                }\n                let mut report = self.report.clone();\n                let card = self.card.clone();\n                let fence = self.commit.clone();\n                let commit = fence.clone();\n                let writer = records.clone();\n                let trace_clone = self.trace.clone();\n                self.io = Some(tokio::task::spawn_blocking(move || {\n                    let result = match writer.publish(\u0026card, \u0026mut report, \u0026commit, trace_clone.as_ref()) {\n                        Ok(()) =\u003e Ok(()),\n                        Err(PublishFailure::CancelledBeforeCommit) =\u003e Err(\"run.cancelled\"),\n                        Err(PublishFailure::Storage(_)) =\u003e Err(\"run.storage\"),\n                    };\n                    (report, result)\n                }));\n                let until = self\n                    .manager\n                    .eof\n                    .borrow()\n                    .map(|at| at + CLEANUP_BUDGET)\n                    .unwrap_or_else(|| Instant::now() + CLEANUP_BUDGET);\n                let monitor = stopped.borrow().is_none();\n                let saved = tokio::select! {\n                    biased;\n                    _ = stopped.changed(), if monitor =\u003e None,\n                    _ = sleep_until(until) =\u003e None,\n                    result = self.finish_io() =\u003e Some(result),\n                };\n                if !matches!(saved, Some(Ok(()))) {\n                    fence.cancel();\n                    let unfinished = saved.is_none()\n                        \u0026\u0026 tokio::time::timeout_at(until, self.finish_io())\n                            .await\n                            .is_err();\n                    if unfinished \u0026\u0026 fence.committed() {\n                        self.report = records.reports()\n                            [self.report[\"request_id\"].as_str().unwrap()]\n                        .clone();\n                        if let Some(job) = self.io.take() {\n                            self.manager.state.lock().unwrap_or_else(|e| e.into_inner()).unfinished_io.push(job);\n                        }\n                    } else if unfinished || fence.committing() {\n                        self.settle_io(Instant::now()).await;\n                        self.report[\"cleanup_unconfirmed\"] = true.into();\n                        stop_report(\u0026mut self.report, \"unknown\", \"run.storage\", \"$\");\n                        self.report.as_object_mut().unwrap().remove(\"record_path\");\n                    } else if !fence.committed() {\n                        let is_cancel = matches!(\u0026saved, Some(Err(f)) if f.code == \"run.cancelled\");\n                        if is_cancel {\n                            stop_report(\u0026mut self.report, \"cancelled\", \"run.cancelled\", \"$\");\n                        } else if self.report[\"error\"][\"code\"] != \"run.storage\" {\n                            stop_report(\u0026mut self.report, \"failed\", \"run.storage\", \"$\");\n                        }\n                        self.report.as_object_mut().unwrap().remove(\"record_path\");\n                    }\n                }\n            }\n        }\n\n        watcher.abort();\n        {\n            let mut book = self.manager.state.lock().unwrap_or_else(|e| e.into_inner());\n            let id = self.report[\"request_id\"].as_str().unwrap();\n            book.accepted.insert(id.into(), self.report.clone());\n            book.active = None;\n        }\n        self.report\n    }\n\n    async fn execute_pipeline(\u0026mut self) -\u003e Result\u003cValue, Failure\u003e {\n        // 先在 R3a 运行记录库预订运行目录和初始占位（如果开启了持久化）\n        if let Some(records) = self.manager.records.clone() {\n            self.report[\"artifacts\"] = json!([]);\n            let report = self.report.clone();\n            let card = self.card.clone();\n            let cancel = self.cancel.clone();\n            let trace_clone = self.trace.clone();\n            self.io = Some(tokio::task::spawn_blocking(move || {\n                let result = if cancel.load(Ordering::Acquire) {\n                    Err(\"run.cancelled\")\n                } else {\n                    records\n                        .reserve(\u0026card, \u0026report, trace_clone.as_ref())\n                        .map_err(|_| \"run.storage\")\n                };\n                (report, result)\n            }));\n            self.finish_io().await?;\n        }\n\n        // 步骤 2：R2b 预检与进程监管\n        let capabilities = run_preflight::run_preflight(\n            \u0026self.card,\n            \u0026self.inputs,\n            \u0026self.manager.bindings,\n            \u0026self.cancel,\n            \u0026mut self.connections,\n            self.trace.as_ref(),\n        )\n        .await?;\n\n        // 步骤 3：R2c 按步执行器\n        let manager = self.manager.clone();\n        let mut on_progress = |rep: \u0026Value| {\n            let id = rep[\"request_id\"].as_str().unwrap();\n            manager\n                .state\n                .lock()\n                .unwrap()\n                .accepted\n                .insert(id.into(), rep.clone());\n        };\n        run_executor::execute_steps(\n            \u0026self.card,\n            \u0026self.inputs,\n            \u0026self.manager.bindings,\n            self.manager.records.clone(),\n            \u0026capabilities,\n            \u0026self.connections,\n            \u0026mut self.report,\n            \u0026mut self.pending,\n            \u0026mut self.inflight,\n            \u0026mut self.local_step,\n            \u0026mut self.io,\n            \u0026self.cancel,\n            \u0026mut on_progress,\n            self.trace.as_ref(),\n        )\n        .await\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/run_engine/ports/room.json",
            "text": "{\n  \"id\": \"R2\",\n  \"name\": \"单轮执行引擎\",\n  \"status\": \"组合\",\n  \"summary\": \"把单次卡带运行拆成 4 站流水线：准入与幂等(R2a) → 预检与进程监管(R2b) → 按步执行(R2c) → 取消与有界清理(R2d)，并衔接记录库原子落盘。\",\n  \"inputs\": [\n    \"request_id、卡带相对路径、输入参数对象、可选预期卡带摘要、取消信号\"\n  ],\n  \"outputs\": [\n    \"结构化运行报告（含每步状态、outputs 或 error、cleanup_unconfirmed 与 record_path）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"按路径读取并校验目标卡带快照\",\n      \"when\": \"每次运行请求进入时\"\n    },\n    {\n      \"to\": \"R1\",\n      \"kind\": \"data\",\n      \"what\": \"持有本机授权与超时上限配置\",\n      \"when\": \"预检、执行与超时倒计时期间\"\n    },\n    {\n      \"to\": \"R2a\",\n      \"kind\": \"call\",\n      \"what\": \"做准入体检、32 条永久槽位管理与同 ID 幂等/冲突判定\",\n      \"when\": \"流水线第 1 站\"\n    },\n    {\n      \"to\": \"R2b\",\n      \"kind\": \"call\",\n      \"what\": \"核查工具白名单、拉起 MCP 2025-11-25 子进程并编译 Schema\",\n      \"when\": \"流水线第 2 站\"\n    },\n    {\n      \"to\": \"R2c\",\n      \"kind\": \"call\",\n      \"what\": \"按拓扑顺序串行调用工具、校验返回并导入文件产物\",\n      \"when\": \"流水线第 3 站\"\n    },\n    {\n      \"to\": \"R2d\",\n      \"kind\": \"call\",\n      \"what\": \"5 秒有界回收所有直接子进程并仲裁清理后终态\",\n      \"when\": \"流水线第 4 站（无论成败必走）\"\n    },\n    {\n      \"to\": \"R3a\",\n      \"kind\": \"call\",\n      \"what\": \"运行前预订目录，清理后在提交栅栏保护下原子发布记录\",\n      \"when\": \"启用持久保险库时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"广播步骤与终态实时事件并记录引擎级轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"原版 `run.rs` 把准入、进程拉起、步进调用、清理和落盘全揉在一个 820 行大文件里；现在拆成 1 个总控引擎 + 4 间单职责子房，哪一步出问题一眼锁定。\",\n    \"这间房负责什么\": \"串联 R2a→R2b→R2c→R2d→R3a 五步节奏、管理取消/超时/EOF 监听协程、以及提供 6 秒进程级 shutdown 确认。\",\n    \"相邻房间负责什么\": \"R2a/R2b/R2c/R2d 各自承担一站具体工作，R3a 负责把最终运行报告安全落盘。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/run_engine/code/impl.rs",
            "text": "//! R2 单轮执行引擎 · 核心辅助（纯内部实现，不直接引用其他房间）。\n//! 提供单轮运行状态归档与根因提取等纯计算逻辑；跨子房间的装配在「ports/entry.rs」中完成。\n\nuse serde_json::Value;\n\npub fn classify_root_room(code: \u0026str) -\u003e \u0026'static str {\n    match code {\n        \"run.card\" | \"run.card_changed\" | \"run.inputs\" | \"run.conflict\" | \"run.busy\"\n        | \"run.capacity\" | \"run.reference\" | \"run.arguments\" =\u003e \"R2a\",\n        \"run.binding\" | \"run.start\" | \"run.protocol\" | \"run.discovery\" | \"run.schema\" =\u003e \"R2b\",\n        \"run.tool\" | \"run.result\" | \"run.transport\" | \"run.outputs\" | \"run.limit\" =\u003e \"R2c\",\n        \"run.cleanup\" | \"run.cancelled\" | \"run.timeout\" =\u003e \"R2d\",\n        \"run.artifacts\" =\u003e \"R3b\",\n        \"run.storage\" | \"run.integrity\" =\u003e \"R3a\",\n        _ =\u003e \"R2\",\n    }\n}\n\npub fn summarize_report(report: \u0026Value) -\u003e Value {\n    serde_json::json!({\n        \"request_id\": report[\"request_id\"],\n        \"status\": report[\"status\"],\n        \"error\": report.get(\"error\").cloned().unwrap_or(Value::Null),\n    })\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/run_engine/docs/room.md",
            "text": "# 单轮执行引擎（R2）\n\n这是整台机器的“发动机车间”，拆成四道工序依次流转：\n\n```\n请求 ─▶ R2a 准入与幂等 ─▶ R2b 预检与进程监管 ─▶ R2c 按步执行器 ─▶ R2d 取消与有界清理 ─▶ R3a 落盘存证\n```\n\n- 提供 `new_persistent`（单次运行与 MCP，严格 32 永久槽落盘）与 `new_rolling_persistent`（长期实例专用：绑定滚动落盘 `RecordStore::open_rolling`，启动时按 `RecordStore::ordered_ids()` 恢复跨重启真实 FIFO 顺序，每轮真实落盘存证与导入产物，且支持无限轮次滚动淘汰）。\n- 无论失败、超时或取消，一律经 `R2d` 收干净子进程；所有内部互斥锁均免疫锁中毒 panic。\n"
          }
        ]
      }
    },
    {
      "id": "R2a",
      "name": "准入与幂等",
      "status": "已填示例",
      "summary": "把守执行第一关：核对卡带摘要、校验输入类型与 256KiB/32层边界、管理 32 条永久槽位与单并发闸门，处理同 ID 重放与冲突拒绝。",
      "inputs": [
        "request_id、卡带校验快照、调用方 inputs、可选预期摘要"
      ],
      "outputs": [
        "初始化好的运行报告骨架、槽位放行结果（Admit / Replay / Conflict / Rejected）"
      ],
      "connections": [
        {
          "to": "C1",
          "kind": "data",
          "what": "复用卡带的引用语法解码与值类型匹配规则",
          "when": "检查输入、静态参数与输出引用时"
        },
        {
          "to": "B3",
          "kind": "data",
          "what": "计算输入对象的规范 SHA-256 摘要用于幂等比对",
          "when": "生成 input_digest 时"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "校验 request_id 是否符合安全字符集与长度上限",
          "when": "收到新运行请求时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录准入放行、重放或拦截事件",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "所有不需要拉起外部进程就能挡掉的坏请求（参数错、摘要变了、正在忙、ID 冲突、槽位满）都应该在第一站零成本拦截。",
        "这间房负责什么": "请求号校验、输入/静态参数/静态输出边界检查、运行值求值辅助，以及 32 槽位不淘汰台账与单活闸门。",
        "相邻房间负责什么": "R2b 接手通过准入的请求去起外部进程，R2c 在步进时复用本房间的参数解析与输出拼装函数。"
      },
      "path": "runtime/run_engine/admission",
      "metadata_path": "runtime/run_engine/admission/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R2",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/run_engine/admission/ports/entry.rs",
            "text": "//! R2a 准入与幂等 · 连接入口：组合卡带规则引用解码、严格摘要、请求号校验与轨迹采集。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    card_rules::{self, Reference},\n    safe_fs, strict_json,\n    telemetry::TraceCollector,\n};\nuse serde_json::{Value, json};\n\npub use actual::{\n    AdmissionBook, Failure, IoOutcome, MAX_ACCEPTED_SLOTS, SlotCheck, Values, check_existing_slot,\n    check_value, error_json, stop_report, tool_response, try_admit_slot,\n};\n\nconst CODE_PATH: \u0026str = \"runtime/run_engine/admission/code/impl.rs\";\n\npub fn valid_id(id: \u0026str) -\u003e bool {\n    safe_fs::is_valid_request_id(id)\n}\n\nfn decode_owned(value: \u0026Value) -\u003e Result\u003cactual::OwnedRef, ()\u003e {\n    match card_rules::decode_reference(value, \"$\").map_err(|_| ())? {\n        Reference::Literal(v) =\u003e Ok(actual::OwnedRef::Literal(v.clone())),\n        Reference::Input(s) =\u003e Ok(actual::OwnedRef::Input(s.to_owned())),\n        Reference::Step(s) =\u003e Ok(actual::OwnedRef::Step(s.to_owned())),\n    }\n}\n\nfn helpers() -\u003e actual::ValueHelpers\u003c'static\u003e {\n    actual::ValueHelpers {\n        value_matches: \u0026card_rules::value_matches,\n        decode_ref: \u0026decode_owned,\n    }\n}\n\npub fn check_inputs(card: \u0026Value, inputs: \u0026Value) -\u003e Result\u003c(), \u0026'static str\u003e {\n    actual::check_inputs_core(card, inputs, \u0026helpers())\n}\n\npub fn resolve(reference: \u0026Value, inputs: \u0026Value, steps: \u0026Values) -\u003e Result\u003cOption\u003cValue\u003e, \u0026'static str\u003e {\n    actual::resolve_core(reference, inputs, steps, \u0026helpers())\n}\n\npub fn arguments(step: \u0026Value, inputs: \u0026Value, steps: \u0026Values) -\u003e Result\u003cValue, \u0026'static str\u003e {\n    actual::arguments_core(step, inputs, steps, \u0026helpers())\n}\n\npub fn static_arguments(step: \u0026Value, inputs: \u0026Value) -\u003e Result\u003cOption\u003cValue\u003e, \u0026'static str\u003e {\n    actual::static_arguments_core(step, inputs, \u0026helpers())\n}\n\npub fn check_static_outputs(card: \u0026Value, inputs: \u0026Value) -\u003e Result\u003c(), \u0026'static str\u003e {\n    actual::check_static_outputs_core(card, inputs, \u0026helpers())\n}\n\npub fn outputs(card: \u0026Value, inputs: \u0026Value, steps: \u0026Values) -\u003e Result\u003cValue, \u0026'static str\u003e {\n    actual::outputs_core(card, inputs, steps, \u0026helpers())\n}\n\npub fn compute_input_digest(inputs: \u0026Value) -\u003e Option\u003cString\u003e {\n    strict_json::canonical_digest(inputs).ok()\n}\n\n/// 执行准入前静态体检（卡带加载核验、固定摘要核对、输入类型校验、静态参数上限核验）。\npub fn screen_request(\n    request_id: \u0026str,\n    snapshot: \u0026Value,\n    inputs: \u0026Value,\n    expected_digest: Option\u003c\u0026str\u003e,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003c(Value, Value), Value\u003e {\n    if let Some(t) = trace {\n        t.enter(\"R2a\", CODE_PATH, json!({\"request_id\": request_id, \"pinned\": expected_digest.is_some()}));\n    }\n    let mut report = json!({\"request_id\": request_id, \"status\": \"running\", \"steps\": []});\n    if let Some(digest) = compute_input_digest(inputs) {\n        report[\"input_digest\"] = digest.into();\n    }\n    let Some(card) = snapshot.get(\"card\") else {\n        stop_report(\u0026mut report, \"rejected\", \"run.card\", \"$.path\");\n        if let Some(t) = trace {\n            t.fail(\"R2a\", CODE_PATH, \"R2a\", \"run.card\", \"无法加载合法卡带\");\n        }\n        return Err(report);\n    };\n    if expected_digest.is_some_and(|d| snapshot[\"validation\"][\"digest\"].as_str() != Some(d)) {\n        stop_report(\u0026mut report, \"rejected\", \"run.card_changed\", \"$.path\");\n        if let Some(t) = trace {\n            t.fail(\"R2a\", CODE_PATH, \"R2a\", \"run.card_changed\", \"卡带内容已偏离预期摘要\");\n        }\n        return Err(report);\n    }\n    report[\"card_digest\"] = snapshot[\"validation\"][\"digest\"].clone();\n    report[\"steps\"] = snapshot[\"validation\"][\"plan\"]\n        .as_array()\n        .unwrap()\n        .iter()\n        .map(|id| json!({\"id\": id, \"status\": \"not_started\"}))\n        .collect();\n    if let Err(code) = check_inputs(card, inputs) {\n        stop_report(\u0026mut report, \"rejected\", code, \"$.inputs\");\n        if let Some(t) = trace {\n            t.fail(\"R2a\", CODE_PATH, \"R2a\", code, \"输入值不符合卡带契约或超出安全上限\");\n        }\n        return Err(report);\n    }\n    for step in card[\"steps\"].as_array().unwrap() {\n        if let Err(code) = static_arguments(step, inputs) {\n            stop_report(\u0026mut report, \"rejected\", code, \"$.steps\");\n            if let Some(t) = trace {\n                t.fail(\"R2a\", CODE_PATH, \"R2a\", code, \"仅依赖输入的步骤参数已超出大小或深度上限\");\n            }\n            return Err(report);\n        }\n    }\n    if let Some(t) = trace {\n        t.exit(\n            \"R2a\",\n            CODE_PATH,\n            json!({\n                \"request_id\": request_id,\n                \"card_digest\": report[\"card_digest\"],\n                \"steps\": report[\"steps\"].as_array().map(|a| a.len()).unwrap_or(0)\n            }),\n        );\n    }\n    Ok((card.clone(), report))\n}\n\npub fn record_slot_reject(trace: Option\u003c\u0026TraceCollector\u003e, code: \u0026str, detail: \u0026str) {\n    if let Some(t) = trace {\n        t.fail(\"R2a\", CODE_PATH, \"R2a\", code, detail);\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/run_engine/admission/ports/room.json",
            "text": "{\n  \"id\": \"R2a\",\n  \"name\": \"准入与幂等\",\n  \"status\": \"已填示例\",\n  \"summary\": \"把守执行第一关：核对卡带摘要、校验输入类型与 256KiB/32层边界、管理 32 条永久槽位与单并发闸门，处理同 ID 重放与冲突拒绝。\",\n  \"inputs\": [\n    \"request_id、卡带校验快照、调用方 inputs、可选预期摘要\"\n  ],\n  \"outputs\": [\n    \"初始化好的运行报告骨架、槽位放行结果（Admit / Replay / Conflict / Rejected）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"C1\",\n      \"kind\": \"data\",\n      \"what\": \"复用卡带的引用语法解码与值类型匹配规则\",\n      \"when\": \"检查输入、静态参数与输出引用时\"\n    },\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"计算输入对象的规范 SHA-256 摘要用于幂等比对\",\n      \"when\": \"生成 input_digest 时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"校验 request_id 是否符合安全字符集与长度上限\",\n      \"when\": \"收到新运行请求时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录准入放行、重放或拦截事件\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"所有不需要拉起外部进程就能挡掉的坏请求（参数错、摘要变了、正在忙、ID 冲突、槽位满）都应该在第一站零成本拦截。\",\n    \"这间房负责什么\": \"请求号校验、输入/静态参数/静态输出边界检查、运行值求值辅助，以及 32 槽位不淘汰台账与单活闸门。\",\n    \"相邻房间负责什么\": \"R2b 接手通过准入的请求去起外部进程，R2c 在步进时复用本房间的参数解析与输出拼装函数。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/run_engine/admission/code/impl.rs",
            "text": "//! R2a 准入与幂等 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责请求 ID 合法性、输入/静态参数/静态输出边界检查、32 条永久槽位管理、单并发闸门与同 ID 幂等/冲突判定。\n\nuse rmcp::model::CallToolResult;\nuse serde_json::{Map, Value, json};\nuse std::collections::{BTreeMap, VecDeque};\n\npub const MAX_ACCEPTED_SLOTS: usize = 32;\npub const MAX_SAFE_NUMBER: f64 = 9_007_199_254_740_991.0;\npub const MAX_VALUE_BYTES: usize = 256 * 1024;\n\npub type Values = BTreeMap\u003cString, Value\u003e;\npub type IoOutcome = (Value, Result\u003c(), \u0026'static str\u003e);\n\n#[derive(Debug, Clone)]\npub struct Failure {\n    pub code: \u0026'static str,\n    pub path: \u0026'static str,\n    pub detail: String,\n}\n\nimpl Failure {\n    pub fn new(code: \u0026'static str, path: \u0026'static str, detail: impl Into\u003cString\u003e) -\u003e Self {\n        Self {\n            code,\n            path,\n            detail: detail.into(),\n        }\n    }\n}\n\n#[derive(Debug, Clone)]\npub enum OwnedRef {\n    Literal(Value),\n    Input(String),\n    Step(String),\n}\n\npub struct ValueHelpers\u003c'a\u003e {\n    pub value_matches: \u0026'a dyn Fn(\u0026Value, \u0026Value) -\u003e bool,\n    pub decode_ref: \u0026'a dyn Fn(\u0026Value) -\u003e Result\u003cOwnedRef, ()\u003e,\n}\n\npub fn error_json(code: \u0026str, path: \u0026str) -\u003e Value {\n    let message = match code {\n        \"run.storage\" =\u003e \"Unable to store the run durably.\",\n        \"run.integrity\" =\u003e \"Unable to verify the saved run.\",\n        \"run.artifacts\" =\u003e \"Unable to import declared artifacts.\",\n        \"run.card\" =\u003e \"Unable to load a valid card.\",\n        \"run.card_changed\" =\u003e \"Card no longer matches the approved version.\",\n        \"run.inputs\" =\u003e \"Inputs do not satisfy the card contract.\",\n        \"run.conflict\" =\u003e \"Request identifier belongs to different content.\",\n        \"run.busy\" =\u003e \"Another run is active.\",\n        \"run.capacity\" =\u003e \"The accepted request cache is full.\",\n        \"run.cancelled\" =\u003e \"Run was cancelled; dispatched effects may have occurred.\",\n        \"run.timeout\" =\u003e \"Run deadline expired; dispatched effects may have occurred.\",\n        \"run.transport\" =\u003e \"External communication failed; dispatched effects may have occurred.\",\n        \"run.cleanup\" =\u003e \"Direct child exit could not be confirmed.\",\n        \"run.limit\" =\u003e \"Runtime value or schema limit exceeded.\",\n        \"run.binding\" =\u003e \"A declared capability is not authorized.\",\n        \"run.discovery\" =\u003e \"External tool discovery is unsupported or ambiguous.\",\n        \"run.protocol\" =\u003e \"External protocol version is unsupported.\",\n        \"run.start\" =\u003e \"Unable to start an external service.\",\n        \"run.schema\" =\u003e \"Tool schema or arguments could not be validated.\",\n        \"run.tool\" =\u003e \"External tool reported failure.\",\n        _ =\u003e \"Runtime value does not satisfy the card contract.\",\n    };\n    json!({\"code\": code, \"path\": path, \"message\": message})\n}\n\npub fn stop_report(report: \u0026mut Value, status: \u0026str, code: \u0026str, path: \u0026str) {\n    report[\"status\"] = status.into();\n    report[\"error\"] = error_json(code, path);\n    if let Some(obj) = report.as_object_mut() {\n        obj.remove(\"outputs\");\n    }\n}\n\npub fn tool_response(body: Value) -\u003e CallToolResult {\n    if matches!(body[\"status\"].as_str(), Some(\"succeeded\" | \"running\")) {\n        CallToolResult::structured(body)\n    } else {\n        CallToolResult::structured_error(body)\n    }\n}\n\nfn check_bounded_depth(value: \u0026Value, depth: usize) -\u003e Result\u003c(), \u0026'static str\u003e {\n    match value {\n        Value::Number(number) =\u003e {\n            let n = number.as_f64().ok_or(\"run.limit\")?;\n            if !n.is_finite() || n.abs() \u003e MAX_SAFE_NUMBER {\n                return Err(\"run.limit\");\n            }\n        }\n        Value::Array(values) =\u003e {\n            if depth \u003e= 32 {\n                return Err(\"run.limit\");\n            }\n            for item in values {\n                check_bounded_depth(item, depth + 1)?;\n            }\n        }\n        Value::Object(map) =\u003e {\n            if depth \u003e= 32 {\n                return Err(\"run.limit\");\n            }\n            for item in map.values() {\n                check_bounded_depth(item, depth + 1)?;\n            }\n        }\n        _ =\u003e {}\n    }\n    Ok(())\n}\n\npub fn check_value(value: \u0026Value) -\u003e Result\u003cusize, \u0026'static str\u003e {\n    check_bounded_depth(value, 0)?;\n    let size = serde_json::to_vec(value).map_err(|_| \"run.limit\")?.len();\n    if size \u003e MAX_VALUE_BYTES {\n        return Err(\"run.limit\");\n    }\n    Ok(size)\n}\n\npub fn resolve_core(\n    reference: \u0026Value,\n    inputs: \u0026Value,\n    steps: \u0026Values,\n    helpers: \u0026ValueHelpers\u003c'_\u003e,\n) -\u003e Result\u003cOption\u003cValue\u003e, \u0026'static str\u003e {\n    match (helpers.decode_ref)(reference).map_err(|_| \"run.reference\")? {\n        OwnedRef::Literal(value) =\u003e Ok(Some(value)),\n        OwnedRef::Input(name) =\u003e Ok(inputs.get(\u0026name).cloned()),\n        OwnedRef::Step(name) =\u003e steps.get(\u0026name).cloned().map(Some).ok_or(\"run.reference\"),\n    }\n}\n\npub fn arguments_core(\n    step: \u0026Value,\n    inputs: \u0026Value,\n    steps: \u0026Values,\n    helpers: \u0026ValueHelpers\u003c'_\u003e,\n) -\u003e Result\u003cValue, \u0026'static str\u003e {\n    let mut args = Map::new();\n    for (name, reference) in step[\"args\"].as_object().ok_or(\"run.arguments\")? {\n        if let Some(value) = resolve_core(reference, inputs, steps, helpers)? {\n            args.insert(name.clone(), value);\n        }\n    }\n    let args = Value::Object(args);\n    check_value(\u0026args)?;\n    Ok(args)\n}\n\npub fn static_arguments_core(\n    step: \u0026Value,\n    inputs: \u0026Value,\n    helpers: \u0026ValueHelpers\u003c'_\u003e,\n) -\u003e Result\u003cOption\u003cValue\u003e, \u0026'static str\u003e {\n    let args = step[\"args\"].as_object().ok_or(\"run.arguments\")?;\n    let mut dynamic = false;\n    for reference in args.values() {\n        if matches!(\n            (helpers.decode_ref)(reference).map_err(|_| \"run.reference\")?,\n            OwnedRef::Step(_)\n        ) {\n            dynamic = true;\n        }\n    }\n    if dynamic {\n        return Ok(None);\n    }\n    arguments_core(step, inputs, \u0026Values::new(), helpers).map(Some)\n}\n\npub fn check_static_outputs_core(\n    card: \u0026Value,\n    inputs: \u0026Value,\n    helpers: \u0026ValueHelpers\u003c'_\u003e,\n) -\u003e Result\u003c(), \u0026'static str\u003e {\n    for spec in card[\"outputs\"].as_object().ok_or(\"run.outputs\")?.values() {\n        if matches!(\n            (helpers.decode_ref)(\u0026spec[\"from\"]).map_err(|_| \"run.reference\")?,\n            OwnedRef::Step(_)\n        ) {\n            continue;\n        }\n        let value = resolve_core(\u0026spec[\"from\"], inputs, \u0026Values::new(), helpers)?\n            .ok_or(\"run.outputs\")?;\n        check_value(\u0026value)?;\n        if !(helpers.value_matches)(\u0026value, \u0026spec[\"type\"]) {\n            return Err(\"run.outputs\");\n        }\n    }\n    Ok(())\n}\n\npub fn check_inputs_core(\n    card: \u0026Value,\n    inputs: \u0026Value,\n    helpers: \u0026ValueHelpers\u003c'_\u003e,\n) -\u003e Result\u003c(), \u0026'static str\u003e {\n    check_value(inputs)?;\n    let supplied = inputs.as_object().ok_or(\"run.inputs\")?;\n    let declared = card[\"inputs\"].as_object().ok_or(\"run.inputs\")?;\n    if supplied.keys().any(|key| !declared.contains_key(key)) {\n        return Err(\"run.inputs\");\n    }\n    for (name, spec) in declared {\n        match supplied.get(name) {\n            Some(value) if !(helpers.value_matches)(value, \u0026spec[\"type\"]) =\u003e {\n                return Err(\"run.inputs\");\n            }\n            None if spec[\"required\"] == true =\u003e return Err(\"run.inputs\"),\n            _ =\u003e {}\n        }\n    }\n    check_static_outputs_core(card, inputs, helpers)\n}\n\npub fn outputs_core(\n    card: \u0026Value,\n    inputs: \u0026Value,\n    steps: \u0026Values,\n    helpers: \u0026ValueHelpers\u003c'_\u003e,\n) -\u003e Result\u003cValue, \u0026'static str\u003e {\n    let mut result = Map::new();\n    for (name, spec) in card[\"outputs\"].as_object().ok_or(\"run.outputs\")? {\n        let value = resolve_core(\u0026spec[\"from\"], inputs, steps, helpers)?.ok_or(\"run.outputs\")?;\n        check_value(\u0026value)?;\n        if !(helpers.value_matches)(\u0026value, \u0026spec[\"type\"]) {\n            return Err(\"run.outputs\");\n        }\n        result.insert(name.clone(), value);\n    }\n    Ok(Value::Object(result))\n}\n\n#[derive(Default)]\npub struct AdmissionBook {\n    pub accepted: BTreeMap\u003cString, Value\u003e,\n    pub order: VecDeque\u003cString\u003e,\n    pub rolling_limit: Option\u003cusize\u003e,\n    pub active: Option\u003cString\u003e,\n    pub owner: Option\u003ctokio::task::JoinHandle\u003c()\u003e\u003e,\n    pub owner_joining: bool,\n    pub owner_failed: bool,\n    pub unfinished_io: Vec\u003ctokio::task::JoinHandle\u003cIoOutcome\u003e\u003e,\n}\n\npub enum SlotCheck {\n    Replay(Value),\n    Conflict,\n    Rejected(\u0026'static str),\n    Admit,\n}\n\npub fn check_existing_slot(\n    book: \u0026AdmissionBook,\n    request_id: \u0026str,\n    card_digest: \u0026Value,\n    input_digest: \u0026Value,\n) -\u003e Option\u003cResult\u003cValue, \u0026'static str\u003e\u003e {\n    let previous = book.accepted.get(request_id)?;\n    if previous[\"card_digest\"] != *card_digest || previous[\"input_digest\"] != *input_digest {\n        Some(Err(\"run.conflict\"))\n    } else {\n        Some(Ok(previous.clone()))\n    }\n}\n\npub fn try_admit_slot(\n    book: \u0026mut AdmissionBook,\n    request_id: \u0026str,\n    report: \u0026Value,\n    eof_reached: bool,\n) -\u003e SlotCheck {\n    if let Some(previous) = book.accepted.get(request_id) {\n        if previous[\"card_digest\"] == report[\"card_digest\"]\n            \u0026\u0026 previous[\"input_digest\"] == report[\"input_digest\"]\n        {\n            return SlotCheck::Replay(previous.clone());\n        }\n        return SlotCheck::Conflict;\n    }\n    if eof_reached {\n        return SlotCheck::Rejected(\"run.cancelled\");\n    }\n    if book.active.is_some() {\n        return SlotCheck::Rejected(\"run.busy\");\n    }\n    if let Some(limit) = book.rolling_limit {\n        let cap = limit.max(1);\n        while book.accepted.len() \u003e= cap {\n            let Some(oldest) = book.order.pop_front() else {\n                break;\n            };\n            if book.active.as_deref() != Some(oldest.as_str()) {\n                book.accepted.remove(\u0026oldest);\n            }\n        }\n    } else if book.accepted.len() \u003e= MAX_ACCEPTED_SLOTS {\n        return SlotCheck::Rejected(\"run.capacity\");\n    }\n    book.active = Some(request_id.to_owned());\n    book.accepted.insert(request_id.to_owned(), report.clone());\n    book.order.push_back(request_id.to_owned());\n    SlotCheck::Admit\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/run_engine/admission/docs/room.md",
            "text": "# 准入与幂等（R2a）\n\n还没启动任何外部程序之前，每一笔运行单都先在这里领号体检：卡带对不对、输入缺不缺、大小超没超标、是不是重复单。\n\n```\n请求 ─▶ 查 request_id ─▶ 核对卡带摘要与输入类型 ─▶ 查 32 条永久台账 / 滚动窗口 ─▶ 抢唯一运行槽位\n```\n\n- **单次运行与 MCP（`rolling_limit = None`）**：严格遵守 32 条永久槽位与同号幂等/冲突（`run.conflict`）及满槽拒入（`run.capacity`）。\n- **长期实例滚动模式（`rolling_limit = Some(N)`）**：支持按 FIFO 淘汰最早已终结轮次，避免长期实例跑满 32 轮后永久卡死。\n"
          }
        ]
      }
    },
    {
      "id": "R2e",
      "name": "AI节点适配器",
      "status": "已填示例",
      "summary": "封装 MIT 开源轻量 Agent SDK（rig-core + rig-agent 0.47.1），提供强制 max_turns 上限的有界工具循环与宿主工具白名单校验，绝不自研 Agent 引擎。",
      "inputs": [
        "任务系统提示词、用户输入、最大轮数上限 max_turns",
        "宿主注册并受权限把关的 DynamicTool 工具集合"
      ],
      "outputs": [
        "有界工具循环的最终回复与实际耗用轮数（附 SDK/MIT 许可元数据）",
        "卡带内 AI 节点的白名单结构化选择结果"
      ],
      "connections": [
        {
          "to": "B5",
          "kind": "data",
          "what": "记录 AI 节点与管家有界循环的 SDK 版本、耗用轮数与结果轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "意图册（I-024/0015）明确要求复用现成 MIT 轻量 Agent SDK 而不自研引擎，且要把外部 SDK 隔离在独立适配器房间里，方便未来切换模型提供商或裁剪特性而不污染核心执行器。",
        "这间房负责什么": "接入 rig-core + rig-agent 0.47.1、强制 max_turns 上限、提供本地零付费确定性 Wire 与卡带内 AI 选择节点执行。",
        "相邻房间负责什么": "R2c 负责传统 MCP 工具步进，R4d 实例管家通过本房间驱动受控自然语言工具调用与故障分析。"
      },
      "path": "runtime/run_engine/ai_node",
      "metadata_path": "runtime/run_engine/ai_node/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R2",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/run_engine/ai_node/ports/entry.rs",
            "text": "//! R2e AI节点适配器 · 连接入口：把 MIT rig-core + rig-agent 有界循环暴露给卡带 AI 节点与实例管家(R4d)，并接入 B5 轨迹。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::telemetry::TraceCollector;\nuse rig_core::tool::DynamicTool;\nuse serde_json::{Value, json};\n\npub use actual::{\n    AgentLoopOutcome, DeepSeekSearchConfig, ExternalLlmConfig, SDK_LICENSE, SDK_NAME, SDK_VERSION,\n    TurnResponder, make_text_content, make_tool_call_content,\n};\n\nconst CODE_PATH: \u0026str = \"runtime/run_engine/ai_node/code/impl.rs\";\n\npub async fn run_bounded_agent(\n    agent_name: \u0026str,\n    preamble: \u0026str,\n    prompt: \u0026str,\n    max_turns: usize,\n    tools: Vec\u003cDynamicTool\u003e,\n    responder: TurnResponder,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cAgentLoopOutcome, String\u003e {\n    if let Some(t) = trace {\n        t.enter(\n            \"R2e\",\n            CODE_PATH,\n            json!({\n                \"agent\": agent_name,\n                \"sdk\": format!(\"{SDK_NAME} {SDK_VERSION}\"),\n                \"max_turns\": max_turns\n            }),\n        );\n    }\n    let res = actual::run_bounded_rig_agent_core(\n        agent_name, preamble, prompt, max_turns, tools, responder,\n    )\n    .await;\n    if let Some(t) = trace {\n        match \u0026res {\n            Ok(out) =\u003e t.exit(\n                \"R2e\",\n                CODE_PATH,\n                json!({\"turns_used\": out.turns_used, \"sdk\": out.sdk, \"license\": out.license}),\n            ),\n            Err(e) =\u003e t.fail(\"R2e\", CODE_PATH, \"R2e\", \"ai.loop_failed\", e),\n        }\n    }\n    res\n}\n\npub async fn run_ai_selection_node(\n    task_instruction: \u0026str,\n    choices: \u0026[String],\n    context_summary: \u0026str,\n    max_turns: usize,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cValue, String\u003e {\n    if let Some(t) = trace {\n        t.enter(\n            \"R2e\",\n            CODE_PATH,\n            json!({\"mode\": \"ai_selection_node\", \"choices\": choices.len()}),\n        );\n    }\n    let res = actual::run_ai_selection_node_core(task_instruction, choices, context_summary, max_turns).await;\n    if let Some(t) = trace {\n        match \u0026res {\n            Ok(val) =\u003e t.exit(\"R2e\", CODE_PATH, json!({\"selected\": val[\"selection\"]})),\n            Err(e) =\u003e t.fail(\"R2e\", CODE_PATH, \"R2e\", \"ai.node_failed\", e),\n        }\n    }\n    res\n}\n\n/// 当宿主配置了 CF_LLM_BASE_URL / CF_LLM_API_KEY / CF_LLM_MODEL 时，调用真实外部模型（如 gpt-6.1-sol）。\npub async fn call_external_llm(\n    cfg: \u0026ExternalLlmConfig,\n    system_prompt: \u0026str,\n    user_prompt: \u0026str,\n    max_tokens: u32,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cString, String\u003e {\n    if let Some(t) = trace {\n        t.enter(\"R2e\", CODE_PATH, json!({\"mode\": \"external_llm\", \"model\": cfg.model}));\n    }\n    let res = actual::call_openai_compat_chat_core(cfg, system_prompt, user_prompt, max_tokens).await;\n    if let Some(t) = trace {\n        match \u0026res {\n            Ok(text) =\u003e t.exit(\"R2e\", CODE_PATH, json!({\"model\": cfg.model, \"chars\": text.chars().count()})),\n            Err(e) =\u003e t.fail(\"R2e\", CODE_PATH, \"R2e\", \"ai.external_llm_failed\", e),\n        }\n    }\n    res\n}\n\n/// 调用 DeepSeek 专用联网搜索 API（只允许用于网络检索素材）。\npub async fn call_deepseek_search(\n    cfg: \u0026DeepSeekSearchConfig,\n    query: \u0026str,\n    max_uses: u32,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cValue, String\u003e {\n    if let Some(t) = trace {\n        t.enter(\"R2e\", CODE_PATH, json!({\"mode\": \"deepseek_web_search\", \"query\": query}));\n    }\n    let res = actual::call_deepseek_web_search_core(cfg, query, max_uses).await;\n    if let Some(t) = trace {\n        match \u0026res {\n            Ok(val) =\u003e t.exit(\"R2e\", CODE_PATH, json!({\"results\": val[\"result_count\"]})),\n            Err(e) =\u003e t.fail(\"R2e\", CODE_PATH, \"R2e\", \"ai.web_search_failed\", e),\n        }\n    }\n    res\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/run_engine/ai_node/ports/room.json",
            "text": "{\n  \"id\": \"R2e\",\n  \"name\": \"AI节点适配器\",\n  \"status\": \"已填示例\",\n  \"summary\": \"封装 MIT 开源轻量 Agent SDK（rig-core + rig-agent 0.47.1），提供强制 max_turns 上限的有界工具循环与宿主工具白名单校验，绝不自研 Agent 引擎。\",\n  \"inputs\": [\n    \"任务系统提示词、用户输入、最大轮数上限 max_turns\",\n    \"宿主注册并受权限把关的 DynamicTool 工具集合\"\n  ],\n  \"outputs\": [\n    \"有界工具循环的最终回复与实际耗用轮数（附 SDK/MIT 许可元数据）\",\n    \"卡带内 AI 节点的白名单结构化选择结果\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录 AI 节点与管家有界循环的 SDK 版本、耗用轮数与结果轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"意图册（I-024/0015）明确要求复用现成 MIT 轻量 Agent SDK 而不自研引擎，且要把外部 SDK 隔离在独立适配器房间里，方便未来切换模型提供商或裁剪特性而不污染核心执行器。\",\n    \"这间房负责什么\": \"接入 rig-core + rig-agent 0.47.1、强制 max_turns 上限、提供本地零付费确定性 Wire 与卡带内 AI 选择节点执行。\",\n    \"相邻房间负责什么\": \"R2c 负责传统 MCP 工具步进，R4d 实例管家通过本房间驱动受控自然语言工具调用与故障分析。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/run_engine/ai_node/code/impl.rs",
            "text": "//! R2e AI节点适配器 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 基于 MIT 开源轻量 Rust Agent SDK（rig-core 0.47.1 + rig-agent 0.47.1）封装有界工具循环（max_turns），\n//! 支持本地确定性 Wire（零外网/零付费依赖）或注入外部 DynModel\u003cCompletion\u003e，\n//! 绝不自研 Agent 引擎，并由宿主对 SDK 提出的每个候选工具调用做强权限闸门核验。\n\nuse rig_agent::AgentBuilder;\nuse rig_core::{\n    Model,\n    completion::{\n        Accepts, AssistantContent, CompletionRequest, CompletionResponse, ReplayTarget, Usage,\n        options::{Mapping, OptionFields, OptionMap},\n    },\n    driver::{Exchange, Opened, Opening, Transport},\n    error::{EncodeError, ProviderError},\n    message::{Api, Origin, ToolCall, ToolFunction, ToolName},\n    operation::{Block, Completion, Finish},\n    tool::{DynamicTool, ToolOutput},\n    wire::{\n        Capabilities, Decoder, Descriptor, Flow, Mode, Out, Wire, WireEvent,\n        document::{Reassemble, Serves},\n    },\n};\nuse serde::Serialize;\nuse serde_json::{Value, json};\nuse std::{\n    marker::PhantomData,\n    sync::{Arc, Mutex},\n};\n\npub const SDK_NAME: \u0026str = \"rig-core + rig-agent\";\npub const SDK_VERSION: \u0026str = \"0.47.1\";\npub const SDK_LICENSE: \u0026str = \"MIT\";\n\n/// 由本地确定性模型或规则回调函数驱动的 Rig Completion Wire（零外网开销）。\n#[derive(Clone, Debug, PartialEq, Eq)]\npub struct RelayLocalWire {\n    provider_name: String,\n    model_id: String,\n}\n\nimpl RelayLocalWire {\n    pub fn new(provider_name: impl Into\u003cString\u003e, model_id: impl Into\u003cString\u003e) -\u003e Self {\n        Self {\n            provider_name: provider_name.into(),\n            model_id: model_id.into(),\n        }\n    }\n}\n\nconst LOCAL_API: Api = Api::from_static(\"relay.local.rig\");\n\nimpl ReplayTarget for RelayLocalWire {\n    fn api(\u0026self) -\u003e Api {\n        LOCAL_API\n    }\n\n    fn map_options(\u0026self, _request: \u0026CompletionRequest, fields: OptionFields\u003c'_\u003e) -\u003e OptionMap {\n        let omit_msg = \"local rig wire ignores provider-specific options\";\n        OptionMap {\n            reasoning: Mapping::of(fields.reasoning, |_| Mapping::Omit(omit_msg)),\n            cache: Mapping::of(fields.cache, |_| Mapping::Omit(omit_msg)),\n            service_tier: Mapping::of(fields.service_tier, |_| Mapping::Omit(omit_msg)),\n            verbosity: Mapping::of(fields.verbosity, |_| Mapping::Omit(omit_msg)),\n            parallel_tool_calls: Mapping::of(fields.parallel_tool_calls, |_| Mapping::Omit(omit_msg)),\n            top_p: Mapping::of(fields.top_p, |_| Mapping::Omit(omit_msg)),\n            seed: Mapping::of(fields.seed, |_| Mapping::Omit(omit_msg)),\n            stop: Mapping::of_stop(fields.stop, |_| Mapping::Omit(omit_msg)),\n            cache_key: Mapping::unrouted(fields.cache_key),\n        }\n    }\n\n    fn states_finish_reason(\u0026self) -\u003e bool {\n        false\n    }\n\n    fn provider(\u0026self) -\u003e \u0026str {\n        \u0026self.provider_name\n    }\n\n    fn model(\u0026self) -\u003e \u0026str {\n        \u0026self.model_id\n    }\n\n    fn accepts(\u0026self, _model: \u0026str) -\u003e Accepts {\n        Accepts::ALL\n    }\n}\n\npub enum LocalFrame {\n    Response(Box\u003cCompletionResponse\u003e),\n}\n\n#[derive(Default)]\npub struct LocalDecoder\u003c'id\u003e {\n    brand: PhantomData\u003cfn(\u0026'id ()) -\u003e \u0026'id ()\u003e,\n}\n\nimpl\u003c'id\u003e Decoder\u003c'id, Completion, LocalFrame\u003e for LocalDecoder\u003c'id\u003e {\n    type Event = LocalFrame;\n\n    fn classify(\u0026self, frame: LocalFrame) -\u003e WireEvent\u003cLocalFrame\u003e {\n        WireEvent::Known(frame)\n    }\n\n    fn decode(\n        \u0026mut self,\n        frame: LocalFrame,\n        mut out: Out\u003c'id, Completion\u003e,\n    ) -\u003e Result\u003cFlow, ProviderError\u003e {\n        let LocalFrame::Response(resp) = frame;\n        for (idx, content) in resp.choice.iter().enumerate() {\n            match content {\n                AssistantContent::Text(text) =\u003e {\n                    out.whole(idx, Block::Text, Value::Null, \u0026text.text)?;\n                }\n                AssistantContent::ToolCall(tc) =\u003e {\n                    let args_str = serde_json::to_string(\u0026tc.function.arguments)\n                        .unwrap_or_else(|_| \"{}\".to_owned());\n                    out.whole(\n                        idx,\n                        Block::Call {\n                            id: tc.id.clone(),\n                            name: tc.function.name.clone(),\n                        },\n                        Value::Null,\n                        \u0026args_str,\n                    )?;\n                }\n                _ =\u003e {}\n            }\n        }\n        Ok(out.end(Finish {\n            usage: resp.usage,\n            reason: resp.finish_reason(),\n            response_id: resp.response_id().map(str::to_owned),\n            model: resp.model().map(str::to_owned),\n            error: resp.error.clone(),\n        }))\n    }\n}\n\n#[derive(Default)]\npub struct LocalDocument(Option\u003cValue\u003e);\n\nimpl Serves\u003cCompletion\u003e for LocalDocument {}\n\nimpl Reassemble\u003cLocalFrame\u003e for LocalDocument {\n    fn absorb(\u0026mut self, frame: \u0026LocalFrame) {\n        let LocalFrame::Response(resp) = frame;\n        self.0 = Some(resp.raw.clone());\n    }\n\n    fn finish(self) -\u003e Value {\n        self.0.unwrap_or(Value::Null)\n    }\n}\n\nimpl Wire for RelayLocalWire {\n    type Op = Completion;\n    type Payload = CompletionRequest;\n    type Frame = LocalFrame;\n    type Event = LocalFrame;\n    type Decoder\u003c'id\u003e = LocalDecoder\u003c'id\u003e;\n    type Reassembler = LocalDocument;\n\n    fn describe(\u0026self) -\u003e Descriptor\u003c'_\u003e {\n        Descriptor::new(\u0026self.provider_name)\n            .model(Some(self.model_id.as_str()))\n            .capabilities(Capabilities::default())\n            .replay(self)\n    }\n\n    fn encode(\n        \u0026self,\n        request: CompletionRequest,\n        _mode: Mode,\n    ) -\u003e Result\u003cCompletionRequest, EncodeError\u003e {\n        Ok(request)\n    }\n\n    fn decoder\u003c'id\u003e(\u0026self) -\u003e Self::Decoder\u003c'id\u003e {\n        LocalDecoder::default()\n    }\n}\n\npub type TurnResponder =\n    Arc\u003cdyn Fn(\u0026CompletionRequest, usize) -\u003e Result\u003cVec\u003cAssistantContent\u003e, ProviderError\u003e + Send + Sync\u003e;\n\n#[derive(Clone)]\npub struct RelayLocalTransport {\n    responder: TurnResponder,\n    turn_counter: Arc\u003cMutex\u003cusize\u003e\u003e,\n}\n\nimpl RelayLocalTransport {\n    pub fn new(responder: TurnResponder) -\u003e Self {\n        Self {\n            responder,\n            turn_counter: Arc::new(Mutex::new(0)),\n        }\n    }\n}\n\nimpl Transport\u003cRelayLocalWire\u003e for RelayLocalTransport {\n    fn send(\u0026self, request: CompletionRequest, _exchange: Exchange) -\u003e Opening\u003cLocalFrame\u003e {\n        let turn_idx = {\n            let mut n = self.turn_counter.lock().unwrap_or_else(|e| e.into_inner());\n            let cur = *n;\n            *n += 1;\n            cur\n        };\n        match (self.responder)(\u0026request, turn_idx) {\n            Ok(choice) =\u003e {\n                let origin = Origin::new(LOCAL_API, \"relay-local\", \"relay-local-deterministic\");\n                let resp = CompletionResponse::new(choice, Usage::default(), origin, json!({\"turn\": turn_idx}));\n                Opening::ready(Opened::new(futures::stream::iter([Ok(LocalFrame::Response(\n                    Box::new(resp),\n                ))])))\n            }\n            Err(err) =\u003e Opening::ready(Opened::failed(err)),\n        }\n    }\n}\n\npub fn make_text_content(text: impl Into\u003cString\u003e) -\u003e AssistantContent {\n    AssistantContent::text(text.into())\n}\n\npub fn make_tool_call_content(\n    call_id: impl Into\u003cString\u003e,\n    tool_name: \u0026str,\n    args: Value,\n) -\u003e Result\u003cAssistantContent, String\u003e {\n    let name = ToolName::new(tool_name).map_err(|e| format!(\"工具名非法：{e}\"))?;\n    Ok(AssistantContent::ToolCall(ToolCall::from_wire(\n        call_id,\n        ToolFunction::new(name, args),\n    )))\n}\n\n#[derive(Debug, Clone, Serialize)]\npub struct AgentLoopOutcome {\n    pub sdk: String,\n    pub license: String,\n    pub turns_used: usize,\n    pub max_turns: usize,\n    pub reply_text: String,\n}\n\n/// 通过 MIT rig-agent 真实执行有界工具循环（强制 max_turns 上限，绝不无限循环）。\npub async fn run_bounded_rig_agent_core(\n    name: \u0026str,\n    preamble: \u0026str,\n    prompt: \u0026str,\n    max_turns: usize,\n    tools: Vec\u003cDynamicTool\u003e,\n    responder: TurnResponder,\n) -\u003e Result\u003cAgentLoopOutcome, String\u003e {\n    let capped_turns = max_turns.clamp(1, 8);\n    let wire = RelayLocalWire::new(\"relay-local\", \"relay-deterministic-v1\");\n    let transport = RelayLocalTransport::new(responder);\n    let turns_ref = transport.turn_counter.clone();\n    let model = Model::new(wire, transport);\n\n    let agent = AgentBuilder::new(model)\n        .name(name)\n        .preamble(preamble)\n        .default_max_turns(capped_turns)\n        .dynamic_tools(tools)\n        .build();\n\n    let response = agent\n        .prompt(prompt)\n        .max_turns(capped_turns)\n        .run()\n        .await\n        .map_err(|e| format!(\"rig-agent 循环终止：{e}\"))?;\n\n    let turns_used = *turns_ref.lock().unwrap_or_else(|e| e.into_inner());\n    Ok(AgentLoopOutcome {\n        sdk: format!(\"{SDK_NAME} {SDK_VERSION}\"),\n        license: SDK_LICENSE.into(),\n        turns_used,\n        max_turns: capped_turns,\n        reply_text: response.output().to_owned(),\n    })\n}\n\n/// 卡带内 AI 节点示例任务（如：在作者开放的选项里由 rig-agent 有界选择配音/摘要，并附结构化理由）。\npub async fn run_ai_selection_node_core(\n    task_instruction: \u0026str,\n    choices: \u0026[String],\n    context_summary: \u0026str,\n    max_turns: usize,\n) -\u003e Result\u003cValue, String\u003e {\n    if choices.is_empty() {\n        return Err(\"AI 节点未提供任何作者开放的可选项\".into());\n    }\n    let picked_slot = Arc::new(Mutex::new(None::\u003cValue\u003e));\n    let picked_for_tool = picked_slot.clone();\n    let allowed = choices.to_vec();\n\n    let select_tool = DynamicTool::new_with_context(\n        ToolName::new(\"choose_authorized_option\").map_err(|e| e.to_string())?,\n        \"从作者预先开放的选项列表中选择一个最匹配项，禁止越出白名单。\",\n        json!({\n            \"type\": \"object\",\n            \"properties\": {\n                \"option\": {\"type\": \"string\"},\n                \"reason\": {\"type\": \"string\"}\n            },\n            \"required\": [\"option\", \"reason\"]\n        }),\n        move |_ctx, args| {\n            let allowed = allowed.clone();\n            let slot = picked_for_tool.clone();\n            Box::pin(async move {\n                let opt = args[\"option\"].as_str().unwrap_or(\"\");\n                if !allowed.iter().any(|c| c == opt) {\n                    return Ok(ToolOutput::json(json!({\n                        \"accepted\": false,\n                        \"error\": \"steward.boundary_denied\",\n                        \"message\": format!(\"选项 `{opt}` 不在作者开放白名单中\")\n                    })));\n                }\n                let record = json!({\n                    \"accepted\": true,\n                    \"selected\": opt,\n                    \"reason\": args[\"reason\"].as_str().unwrap_or(\"\")\n                });\n                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(record.clone());\n                Ok(ToolOutput::json(record))\n            })\n        },\n    );\n\n    let instruction_owned = task_instruction.to_owned();\n    let context_owned = context_summary.to_owned();\n    let choices_owned = choices.to_vec();\n    let responder: TurnResponder = Arc::new(move |_req, turn| {\n        if turn == 0 {\n            let chosen = choices_owned\n                .iter()\n                .find(|c| context_owned.to_lowercase().contains(\u0026c.to_lowercase()))\n                .or_else(|| choices_owned.first())\n                .cloned()\n                .unwrap_or_default();\n            let call = make_tool_call_content(\n                \"ai-node-call-1\",\n                \"choose_authorized_option\",\n                json!({\n                    \"option\": chosen,\n                    \"reason\": format!(\"根据任务「{instruction_owned}」与上下文匹配作者开放列表\")\n                }),\n            )\n            .map_err(ProviderError::Provider)?;\n            Ok(vec![call])\n        } else {\n            Ok(vec![make_text_content(\"已完成有界 AI 节点选择，选项已通过宿主白名单校验。\")])\n        }\n    });\n\n    let outcome = run_bounded_rig_agent_core(\n        \"relay-ai-node\",\n        \"你是卡带内部有界 AI 节点，只能使用宿主注册的白名单工具。\",\n        \u0026format!(\"任务：{task_instruction}\\n上下文：{context_summary}\"),\n        max_turns,\n        vec![select_tool],\n        responder,\n    )\n    .await?;\n\n    let picked = picked_slot\n        .lock()\n        .unwrap()\n        .clone()\n        .ok_or_else(|| \"AI 节点未产生有效受控选择\".to_owned())?;\n    Ok(json!({\n        \"sdk\": outcome.sdk,\n        \"license\": outcome.license,\n        \"turns_used\": outcome.turns_used,\n        \"selection\": picked[\"selected\"],\n        \"reason\": picked[\"reason\"],\n        \"reply\": outcome.reply_text\n    }))\n}\n\n/// 可选外部 OpenAI-Compatible 模型配置（仅当宿主显式设置环境变量时启用；未配置时默认离线零付费）。\n#[derive(Debug, Clone)]\npub struct ExternalLlmConfig {\n    pub base_url: String,\n    pub api_key: String,\n    pub model: String,\n}\n\nimpl ExternalLlmConfig {\n    pub fn from_env() -\u003e Option\u003cSelf\u003e {\n        let base_url = std::env::var(\"CF_LLM_BASE_URL\").ok()?.trim().trim_end_matches('/').to_owned();\n        let api_key = std::env::var(\"CF_LLM_API_KEY\").ok()?.trim().to_owned();\n        let model = std::env::var(\"CF_LLM_MODEL\").ok()?.trim().to_owned();\n        if base_url.is_empty() || api_key.is_empty() || model.is_empty() {\n            return None;\n        }\n        Some(Self { base_url, api_key, model })\n    }\n}\n\n/// DeepSeek 专用联网搜索配置（硬限定只允许调用 DeepSeek web_search_20250305 搜索 API，严禁挪作他用）。\n#[derive(Debug, Clone)]\npub struct DeepSeekSearchConfig {\n    pub api_key: String,\n    pub endpoint: String,\n    pub model: String,\n}\n\nimpl DeepSeekSearchConfig {\n    pub fn from_env() -\u003e Option\u003cSelf\u003e {\n        let api_key = std::env::var(\"CF_SEARCH_API_KEY\").ok()?.trim().to_owned();\n        if api_key.is_empty() {\n            return None;\n        }\n        Some(Self {\n            api_key,\n            endpoint: \"https://api.deepseek.com/anthropic/v1/messages\".to_owned(),\n            model: \"deepseek-flash\".to_owned(),\n        })\n    }\n}\n\nfn curl_escape(value: \u0026str) -\u003e String {\n    value.replace('\\\\', \"\\\\\\\\\").replace('\"', \"\\\\\\\"\")\n}\n\n/// 通过本机 curl.exe（Headers 走 stdin `-K -`，Body 走临时文件）安全发 HTTPS POST，密钥绝不出现在进程命令行参数中。\nasync fn post_json_via_curl(\n    url: \u0026str,\n    headers: \u0026[(\u0026str, \u0026str)],\n    body: \u0026Value,\n    timeout_secs: u64,\n) -\u003e Result\u003cValue, String\u003e {\n    use std::process::Stdio;\n    use tokio::io::AsyncWriteExt;\n\n    let stamp = std::time::SystemTime::now()\n        .duration_since(std::time::UNIX_EPOCH)\n        .unwrap_or_default()\n        .as_nanos();\n    let body_path = std::env::temp_dir().join(format!(\"cf-relay-http-{stamp}.json\"));\n    let body_bytes = serde_json::to_vec(body).map_err(|e| format!(\"序列化请求体失败：{e}\"))?;\n    std::fs::write(\u0026body_path, \u0026body_bytes).map_err(|e| format!(\"写入临时请求体失败：{e}\"))?;\n\n    let mut cfg = String::new();\n    cfg.push_str(\u0026format!(\"url = \\\"{}\\\"\\n\", curl_escape(url)));\n    cfg.push_str(\"request = \\\"POST\\\"\\n\");\n    cfg.push_str(\u0026format!(\"max-time = {timeout_secs}\\n\"));\n    cfg.push_str(\"header = \\\"Content-Type: application/json\\\"\\n\");\n    for (k, v) in headers {\n        cfg.push_str(\u0026format!(\"header = \\\"{}: {}\\\"\\n\", curl_escape(k), curl_escape(v)));\n    }\n    cfg.push_str(\u0026format!(\n        \"data-binary = \\\"@{}\\\"\\n\",\n        curl_escape(\u0026body_path.to_string_lossy())\n    ));\n\n    let curl_bin = if cfg!(windows) { \"curl.exe\" } else { \"curl\" };\n    let mut child = tokio::process::Command::new(curl_bin)\n        .args([\"-sS\", \"-K\", \"-\"])\n        .stdin(Stdio::piped())\n        .stdout(Stdio::piped())\n        .stderr(Stdio::piped())\n        .spawn()\n        .map_err(|e| {\n            let _ = std::fs::remove_file(\u0026body_path);\n            format!(\"启动 {curl_bin} 失败：{e}\")\n        })?;\n\n    if let Some(mut stdin) = child.stdin.take() {\n        let _ = stdin.write_all(cfg.as_bytes()).await;\n        let _ = stdin.shutdown().await;\n    }\n\n    let output = child.wait_with_output().await;\n    let _ = std::fs::remove_file(\u0026body_path);\n    let output = output.map_err(|e| format!(\"等待网络响应失败：{e}\"))?;\n    if !output.status.success() {\n        let stderr = String::from_utf8_lossy(\u0026output.stderr);\n        return Err(format!(\"HTTPS 请求失败：{stderr}\"));\n    }\n    serde_json::from_slice::\u003cValue\u003e(\u0026output.stdout).map_err(|e| {\n        let preview = String::from_utf8_lossy(\u0026output.stdout);\n        format!(\"解析响应 JSON 失败：{e}（片段：{}）\", preview.chars().take(200).collect::\u003cString\u003e())\n    })\n}\n\n/// 调用外部 OpenAI-Compatible 聊天补全接口（如 https://mgoole.com/v1 + gpt-6.1-sol）。\npub async fn call_openai_compat_chat_core(\n    cfg: \u0026ExternalLlmConfig,\n    system_prompt: \u0026str,\n    user_prompt: \u0026str,\n    max_tokens: u32,\n) -\u003e Result\u003cString, String\u003e {\n    let url = format!(\"{}/chat/completions\", cfg.base_url);\n    let auth = format!(\"Bearer {}\", cfg.api_key);\n    let payload = json!({\n        \"model\": cfg.model,\n        \"messages\": [\n            {\"role\": \"system\", \"content\": system_prompt},\n            {\"role\": \"user\", \"content\": user_prompt}\n        ],\n        \"max_tokens\": max_tokens,\n        \"temperature\": 0.7\n    });\n    let resp = post_json_via_curl(\u0026url, \u0026[(\"Authorization\", \u0026auth)], \u0026payload, 45).await?;\n    if let Some(err) = resp.get(\"error\") {\n        return Err(format!(\"模型接口返回错误：{err}\"));\n    }\n    let text = resp[\"choices\"][0][\"message\"][\"content\"]\n        .as_str()\n        .unwrap_or(\"\")\n        .trim()\n        .to_owned();\n    if text.is_empty() {\n        return Err(\"模型返回内容为空\".into());\n    }\n    Ok(text)\n}\n\n/// 调用 DeepSeek 专用联网搜索 API（web_search_20250305）获取真实网络素材与来源链接。\npub async fn call_deepseek_web_search_core(\n    cfg: \u0026DeepSeekSearchConfig,\n    query: \u0026str,\n    max_uses: u32,\n) -\u003e Result\u003cValue, String\u003e {\n    let payload = json!({\n        \"model\": cfg.model,\n        \"max_tokens\": 900,\n        \"tools\": [\n            {\n                \"type\": \"web_search_20250305\",\n                \"name\": \"web_search\",\n                \"max_uses\": max_uses.clamp(1, 3)\n            }\n        ],\n        \"messages\": [\n            {\n                \"role\": \"user\",\n                \"content\": format!(\"请使用联网搜索查找以下主题的最新真实资讯与公开讨论，给出简洁事实要点和来源名称，不要编造：{query}\")\n            }\n        ]\n    });\n    let resp = post_json_via_curl(\n        \u0026cfg.endpoint,\n        \u0026[\n            (\"x-api-key\", \u0026cfg.api_key),\n            (\"anthropic-version\", \"2023-06-01\"),\n        ],\n        \u0026payload,\n        45,\n    )\n    .await?;\n    if let Some(err) = resp.get(\"error\") {\n        return Err(format!(\"DeepSeek 联网搜索接口返回错误：{err}\"));\n    }\n\n    let mut summary_parts = Vec::new();\n    let mut results = Vec::new();\n    if let Some(blocks) = resp[\"content\"].as_array() {\n        for block in blocks {\n            match block[\"type\"].as_str() {\n                Some(\"text\") =\u003e {\n                    if let Some(t) = block[\"text\"].as_str() {\n                        summary_parts.push(t.trim().to_owned());\n                    }\n                }\n                Some(\"web_search_tool_result\") =\u003e {\n                    if let Some(items) = block[\"content\"].as_array() {\n                        for item in items {\n                            if item[\"type\"] == \"web_search_result\" \u0026\u0026 results.len() \u003c 8 {\n                                results.push(json!({\n                                    \"title\": item[\"title\"].as_str().unwrap_or(\"\"),\n                                    \"url\": item[\"url\"].as_str().unwrap_or(\"\"),\n                                    \"site_name\": item[\"site_name\"].as_str().unwrap_or(\"\"),\n                                    \"snippet\": item[\"snippet\"].as_str().unwrap_or(\"\").chars().take(180).collect::\u003cString\u003e(),\n                                    \"page_age\": item[\"page_age\"].as_str().unwrap_or(\"\")\n                                }));\n                            }\n                        }\n                    }\n                }\n                _ =\u003e {}\n            }\n        }\n    }\n\n    Ok(json!({\n        \"provider\": \"deepseek-web-search-only\",\n        \"query\": query,\n        \"summary\": summary_parts.join(\"\\n\"),\n        \"result_count\": results.len(),\n        \"results\": results\n    }))\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/run_engine/ai_node/docs/room.md",
            "text": "# AI节点适配器（R2e）\n\n这间房把 **MIT 开源轻量 Rust Agent SDK（`rig-core` + `rig-agent 0.47.1`）** 装进带安全护栏的透明盒子，专门负责两件事：\n\n```\n任务与受控工具集 ─▶ R2e (rig-agent 有界循环, max_turns ≤ 8) ─▶ 宿主逐项核验候选工具调用 ─▶ 返回结构化结果\n```\n\n1. **卡带内 AI 节点**：在作者预先开放的范围内做有界选择或汇总，绝不越出白名单。\n2. **给默认实例管家（R4d）提供推理循环**：SDK 给出的任何工具调用都只是候选请求，必须过宿主闸门才执行；内部状态锁已防锁中毒连锁 panic。\n"
          }
        ]
      }
    },
    {
      "id": "R2d",
      "name": "取消与有界清理",
      "status": "已填示例",
      "summary": "在 5 秒绝对预算内按序发送 MCP 取消、关闭管道、宽限 100ms、强杀并等待子进程退出；同时仲裁清理后终态，绝不让过期业务超时覆盖已成功的运行。",
      "inputs": [
        "进行中的请求句柄、已启动子进程连接表、5 秒清理截止时刻、当前状态与停止原因"
      ],
      "outputs": [
        "子进程是否全部确认退出的布尔结论",
        "PostCleanupDecision 终态仲裁建议"
      ],
      "connections": [
        {
          "to": "R2b",
          "kind": "data",
          "what": "操作预检阶段登记的原生子进程与 MCP 连接句柄",
          "when": "执行 5 秒有界回收时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录子进程回收确认或 cleanup_unconfirmed 告警轨迹",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "清理逻辑最容易和业务逻辑互相打架（原版 F1 缺陷就是清理期间业务超时反手覆盖了已经跑成功的输出）。拆成独立善后房后，清理预算与终态仲裁规则都可独立单测。",
        "这间房负责什么": "50ms 取消通知 + 100ms EOF 宽限 + start_kill + wait + close 的 5 秒有界清理，以及 F1 修复后的终态仲裁。",
        "相邻房间负责什么": "R2 在任意执行分支结束后都会把连接表交给本房间善后，再决定是否落盘。"
      },
      "path": "runtime/run_engine/cleanup",
      "metadata_path": "runtime/run_engine/cleanup/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R2",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/run_engine/cleanup/ports/entry.rs",
            "text": "//! R2d 取消与有界清理 · 连接入口：为预检连接实现清理接口并记录清理轨迹。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{run_preflight::Connection, telemetry::TraceCollector};\nuse rmcp::{\n    RoleClient,\n    model::ClientConfig,\n    service::{RequestHandle, RunningService},\n};\nuse serde_json::json;\nuse tokio::{process::Child, time::Instant};\n\npub use actual::{\n    CLEANUP_BUDGET, EOF_SHUTDOWN_BUDGET, PostCleanupDecision, decide_post_cleanup, eof_time,\n};\n\nconst CODE_PATH: \u0026str = \"runtime/run_engine/cleanup/code/impl.rs\";\n\nimpl actual::ManagedConnection for Connection {\n    fn child_mut(\u0026mut self) -\u003e \u0026mut Child {\n        \u0026mut self.child\n    }\n    fn service_ref(\u0026self) -\u003e Option\u003c\u0026RunningService\u003cRoleClient, ClientConfig\u003e\u003e {\n        self.service.as_ref()\n    }\n    fn service_mut(\u0026mut self) -\u003e Option\u003c\u0026mut RunningService\u003cRoleClient, ClientConfig\u003e\u003e {\n        self.service.as_mut()\n    }\n}\n\npub async fn cleanup_connections(\n    pending: \u0026mut Option\u003cRequestHandle\u003cRoleClient\u003e\u003e,\n    connections: \u0026mut [Connection],\n    deadline: Instant,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e bool {\n    let conn_count = connections.len();\n    if let Some(t) = trace {\n        t.enter(\"R2d\", CODE_PATH, json!({\"connections\": conn_count}));\n    }\n    let confirmed = actual::cleanup_connections_core(pending, connections, deadline).await;\n    if let Some(t) = trace {\n        if confirmed {\n            t.exit(\"R2d\", CODE_PATH, json!({\"confirmed\": true, \"reaped\": conn_count}));\n        } else {\n            t.fail(\"R2d\", CODE_PATH, \"R2d\", \"run.cleanup\", \"未能在 5 秒预算内确认所有直接子进程退出\");\n        }\n    }\n    confirmed\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/run_engine/cleanup/ports/room.json",
            "text": "{\n  \"id\": \"R2d\",\n  \"name\": \"取消与有界清理\",\n  \"status\": \"已填示例\",\n  \"summary\": \"在 5 秒绝对预算内按序发送 MCP 取消、关闭管道、宽限 100ms、强杀并等待子进程退出；同时仲裁清理后终态，绝不让过期业务超时覆盖已成功的运行。\",\n  \"inputs\": [\n    \"进行中的请求句柄、已启动子进程连接表、5 秒清理截止时刻、当前状态与停止原因\"\n  ],\n  \"outputs\": [\n    \"子进程是否全部确认退出的布尔结论\",\n    \"PostCleanupDecision 终态仲裁建议\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R2b\",\n      \"kind\": \"data\",\n      \"what\": \"操作预检阶段登记的原生子进程与 MCP 连接句柄\",\n      \"when\": \"执行 5 秒有界回收时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录子进程回收确认或 cleanup_unconfirmed 告警轨迹\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"清理逻辑最容易和业务逻辑互相打架（原版 F1 缺陷就是清理期间业务超时反手覆盖了已经跑成功的输出）。拆成独立善后房后，清理预算与终态仲裁规则都可独立单测。\",\n    \"这间房负责什么\": \"50ms 取消通知 + 100ms EOF 宽限 + start_kill + wait + close 的 5 秒有界清理，以及 F1 修复后的终态仲裁。\",\n    \"相邻房间负责什么\": \"R2 在任意执行分支结束后都会把连接表交给本房间善后，再决定是否落盘。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/run_engine/cleanup/code/impl.rs",
            "text": "//! R2d 取消与有界清理 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责 5 秒子进程有界清理（50ms MCP 取消通知 -\u003e 关管 100ms 宽限 -\u003e start_kill -\u003e wait -\u003e service.close）、\n//! EOF 时刻观测以及清理后的终态仲裁（修复原版 F1 竞态：已成功的业务执行绝不被清理期间才触发的业务超时覆盖）。\n\nuse rmcp::{\n    RoleClient,\n    model::ClientConfig,\n    service::{RequestHandle, RunningService},\n};\nuse std::time::Duration;\nuse tokio::{\n    process::Child,\n    sync::watch,\n    time::{Instant, timeout_at},\n};\n\npub const CLEANUP_BUDGET: Duration = Duration::from_secs(5);\npub const EOF_SHUTDOWN_BUDGET: Duration = Duration::from_secs(6);\n\npub trait ManagedConnection {\n    fn child_mut(\u0026mut self) -\u003e \u0026mut Child;\n    fn service_ref(\u0026self) -\u003e Option\u003c\u0026RunningService\u003cRoleClient, ClientConfig\u003e\u003e;\n    fn service_mut(\u0026mut self) -\u003e Option\u003c\u0026mut RunningService\u003cRoleClient, ClientConfig\u003e\u003e;\n}\n\npub async fn eof_time(mut receiver: watch::Receiver\u003cOption\u003cInstant\u003e\u003e) -\u003e Instant {\n    loop {\n        if let Some(time) = *receiver.borrow_and_update() {\n            return time;\n        }\n        if receiver.changed().await.is_err() {\n            return Instant::now();\n        }\n    }\n}\n\npub async fn cleanup_connections_core\u003cC: ManagedConnection\u003e(\n    pending: \u0026mut Option\u003cRequestHandle\u003cRoleClient\u003e\u003e,\n    connections: \u0026mut [C],\n    deadline: Instant,\n) -\u003e bool {\n    if let Some(pending_req) = pending.take() {\n        // 先尝试发送标准 MCP 取消通知，但最多给 50ms，绝不让阻塞管道吃光清理预算。\n        let notify_deadline = deadline.min(Instant::now() + Duration::from_millis(50));\n        let _ = timeout_at(notify_deadline, pending_req.cancel(None)).await;\n    }\n    for conn in connections.iter() {\n        if let Some(service) = conn.service_ref() {\n            service.cancellation_token().cancel();\n        }\n    }\n    // 给健康子进程最多 100ms 共享 EOF 宽限退出。\n    let grace = deadline.min(Instant::now() + Duration::from_millis(100));\n    let mut confirmed = true;\n    for conn in connections.iter_mut() {\n        if matches!(timeout_at(grace, conn.child_mut().wait()).await, Ok(Err(_))) {\n            confirmed = false;\n        }\n    }\n    // 宽限期后仍存活的子进程一律强杀。\n    for conn in connections.iter_mut() {\n        match conn.child_mut().try_wait() {\n            Ok(Some(_)) =\u003e continue,\n            Ok(None) =\u003e {\n                if conn.child_mut().start_kill().is_err() {\n                    confirmed = false;\n                }\n            }\n            Err(_) =\u003e confirmed = false,\n        }\n    }\n    // 在绝对截止时间内等待所有直接子进程退出并关闭协议服务句柄。\n    for conn in connections.iter_mut() {\n        if !matches!(timeout_at(deadline, conn.child_mut().wait()).await, Ok(Ok(_))) {\n            confirmed = false;\n        }\n        if let Some(service) = conn.service_mut() {\n            let _ = timeout_at(deadline, service.close()).await;\n        }\n    }\n    confirmed\n}\n\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum PostCleanupDecision {\n    /// 维持当前执行结果（包括业务已成功而清理阶段才过期业务超时的情况 — 修复 F1）。\n    KeepCurrent,\n    /// 子进程或后台 IO 未在预算内确认退出，将成功态降级为 failed / run.cleanup。\n    DowngradeCleanupUnconfirmed,\n    /// 外部显式取消或 EOF 在落盘发布前到达，将尚未发布的成功态诚实改判为 cancelled / run.cancelled。\n    DowngradeCancelledPreCommit,\n}\n\npub fn decide_post_cleanup(\n    current_status: \u0026str,\n    children_clean: bool,\n    io_clean: bool,\n    stopped_reason: Option\u003c\u0026'static str\u003e,\n) -\u003e PostCleanupDecision {\n    if (!children_clean || !io_clean) \u0026\u0026 current_status == \"succeeded\" {\n        return PostCleanupDecision::DowngradeCleanupUnconfirmed;\n    }\n    // 只有真正的显式取消 / EOF 才在发布前降级已完成的执行；\n    // 若 execute() 已在业务超时前顺利拿到输出，清理阶段才响起的业务超时计时器不得覆盖成功结果。\n    if current_status == \"succeeded\" \u0026\u0026 stopped_reason == Some(\"run.cancelled\") {\n        return PostCleanupDecision::DowngradeCancelledPreCommit;\n    }\n    PostCleanupDecision::KeepCurrent\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/run_engine/cleanup/docs/room.md",
            "text": "# 取消与有界清理（R2d）\n\n不管一轮运行是顺利跑完、半路报错还是被用户按了取消，最后都必须进这间善后房，把启动过的子进程在 5 秒内全部请退场。\n\n```\n清理开始 ─▶ 最多 50ms 发 MCP 取消 ─▶ 关管宽限 100ms ─▶ 仍存活则强杀 ─▶ 等退出并关会话 ─▶ 仲裁终态\n```\n\n这里专门修掉了原版的一个隐蔽竞态：如果业务步骤早就顺利拿回结果，只是在清理子进程时原本的业务超时闹钟响了，这里会稳稳保住 `succeeded`，不再误杀成功记录。\n\n要是真有赖着不退的子进程在 5 秒内没确认死透，这里会老老实实打上 `cleanup_unconfirmed = true`，绝不报平安。\n"
          }
        ]
      }
    },
    {
      "id": "R2c",
      "name": "按步执行器",
      "status": "已填示例",
      "summary": "按卡带确定计划串行执行每一步：校验动态参数、发原始单次可取消 MCP 请求、适配输出、严控总接收 ≤1MiB、按需触发产物导入并实时广播进度。",
      "inputs": [
        "卡带、输入、已编译能力表、子进程连接、实时报告与取消标志"
      ],
      "outputs": [
        "全部步骤执行完后的卡带最终 outputs 对象"
      ],
      "connections": [
        {
          "to": "R2a",
          "kind": "call",
          "what": "按引用语法组装动态参数、校验单值边界并拼装最终输出",
          "when": "每步发请求前与全部步骤结束后"
        },
        {
          "to": "R2b",
          "kind": "call",
          "what": "用编译好的 Schema 校验输入参数与工具返回并映射传输错误",
          "when": "每步调用前后"
        },
        {
          "to": "R1",
          "kind": "data",
          "what": "读取当前步骤所属角色的 artifacts_root 产物源目录",
          "when": "准备导入步骤声明的文件产物时"
        },
        {
          "to": "R3a",
          "kind": "call",
          "what": "获取当前运行专属目录句柄供产物落地",
          "when": "启用持久记录库且需要导入产物时"
        },
        {
          "to": "R3b",
          "kind": "call",
          "what": "把步骤结果中声明的 relay_artifacts 验真复制到保险库",
          "when": "步骤返回包含文件产物清单时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "每步切换 running/succeeded 时广播 StepStatusChanged 实时事件",
          "when": "步骤状态推进与收尾时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "真正产生外部副作用的只有这一间房！把它和预检、清理分开，就能极其清晰地标出“发出请求前(failed)”和“发出请求后中途中断(unknown)”的诚实分界线。",
        "这间房负责什么": "串行步进循环、原始单次可取消请求（绝不触发长任务自动轮询）、结果适配、1 MiB 累计值上限、触发 R3b 产物导入和实时进度通知。",
        "相邻房间负责什么": "R2b 提供连接和校验器，R3b 负责文件产物复制与哈希，R2d 在这里中途被打断时立刻接管善后。"
      },
      "path": "runtime/run_engine/executor",
      "metadata_path": "runtime/run_engine/executor/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R2",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/run_engine/executor/ports/entry.rs",
            "text": "//! R2c 按步执行器 · 连接入口：组合准入求值、预检连接、产物导入库与实时事件流。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    artifacts_vault,\n    bindings_room::Bindings,\n    records_vault::RecordStore,\n    run_admission::{self, Failure, IoOutcome},\n    run_preflight::{self, Capability, Connection},\n    telemetry::{RunEvent, TraceCollector},\n};\nuse jsonschema::Validator;\nuse rmcp::{RoleClient, model::CallToolResult, service::RequestHandle};\nuse serde_json::{Value, json};\nuse std::{\n    collections::BTreeMap,\n    sync::{Arc, atomic::AtomicBool},\n};\n\nconst CODE_PATH: \u0026str = \"runtime/run_engine/executor/code/impl.rs\";\n\npub fn adapt(result: \u0026CallToolResult, output_schema: Option\u003c\u0026Validator\u003e) -\u003e Result\u003cValue, \u0026'static str\u003e {\n    actual::adapt_tool_result(\n        result,\n        output_schema,\n        \u0026run_admission::check_value,\n        \u0026run_preflight::validate_schema,\n    )\n}\n\n#[allow(clippy::too_many_arguments)]\npub async fn execute_steps(\n    card: \u0026Value,\n    inputs: \u0026Value,\n    bindings: \u0026Bindings,\n    records: Option\u003cArc\u003cRecordStore\u003e\u003e,\n    capabilities: \u0026BTreeMap\u003cString, Capability\u003e,\n    connections: \u0026[Connection],\n    report: \u0026mut Value,\n    pending: \u0026mut Option\u003cRequestHandle\u003cRoleClient\u003e\u003e,\n    inflight: \u0026mut Option\u003cusize\u003e,\n    local_step: \u0026mut Option\u003cusize\u003e,\n    io: \u0026mut Option\u003ctokio::task::JoinHandle\u003cIoOutcome\u003e\u003e,\n    cancel: \u0026Arc\u003cAtomicBool\u003e,\n    on_progress: \u0026mut (dyn FnMut(\u0026Value) + Send),\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cValue, Failure\u003e {\n    let request_id = report[\"request_id\"].as_str().unwrap_or(\"\").to_owned();\n    let total_steps = report[\"steps\"].as_array().map(|a| a.len()).unwrap_or(0);\n    if let Some(t) = trace {\n        t.enter(\"R2c\", CODE_PATH, json!({\"request_id\": request_id, \"steps\": total_steps}));\n    }\n\n    let mut exec_caps = BTreeMap::new();\n    for (alias, cap) in capabilities {\n        let role = card[\"tools\"][alias][\"role\"].as_str().unwrap_or(\"\");\n        let peer = connections[cap.connection]\n            .service\n            .as_ref()\n            .unwrap()\n            .peer()\n            .clone();\n        exec_caps.insert(\n            alias.clone(),\n            actual::ExecCapability {\n                peer,\n                name: \u0026cap.name,\n                role,\n                input: \u0026cap.input,\n                output: cap.output.as_ref(),\n            },\n        );\n    }\n\n    let mut publish_cb = |rep: \u0026Value, step_id: \u0026str, status: \u0026str| {\n        on_progress(rep);\n        if let Some(t) = trace {\n            t.emit_event(RunEvent::StepStatusChanged {\n                request_id: request_id.clone(),\n                step_id: step_id.to_owned(),\n                status: status.to_owned(),\n            });\n        }\n    };\n\n    let mut import_spawner = |role: \u0026str, step_id: \u0026str, value: Value, mut rep: Value| {\n        let records = records.clone().unwrap();\n        let source = bindings.roles[role].artifacts_root.clone();\n        let cancel_flag = cancel.clone();\n        let step_name = step_id.to_owned();\n        let trace_clone = trace.cloned();\n        tokio::task::spawn_blocking(move || {\n            let result = (|| {\n                let dir = records\n                    .run_dir(rep[\"request_id\"].as_str().unwrap())\n                    .map_err(|_| \"run.storage\")?;\n                let mut files: Vec\u003cValue\u003e = rep[\"artifacts\"].as_array().cloned().unwrap_or_default();\n                let imported = artifacts_vault::import(\n                    source.as_deref(),\n                    \u0026dir,\n                    \u0026step_name,\n                    \u0026value,\n                    \u0026mut files,\n                    \u0026cancel_flag,\n                    trace_clone.as_ref(),\n                )\n                .map_err(|(code, _)| code);\n                rep[\"artifacts\"] = files.into();\n                imported\n            })();\n            (rep, result)\n        })\n    };\n\n    let mut callbacks = actual::StepCallbacks {\n        build_args: \u0026run_admission::arguments,\n        validate_schema: \u0026run_preflight::validate_schema,\n        check_value: \u0026run_admission::check_value,\n        build_outputs: \u0026run_admission::outputs,\n        map_service_error: \u0026run_preflight::map_service_error,\n        on_publish_report: \u0026mut publish_cb,\n        spawn_artifact_import: if records.is_some() {\n            Some(\u0026mut import_spawner)\n        } else {\n            None\n        },\n    };\n\n    let outcome = actual::execute_steps_core(\n        card,\n        inputs,\n        \u0026exec_caps,\n        report,\n        pending,\n        inflight,\n        local_step,\n        io,\n        cancel,\n        \u0026mut callbacks,\n    )\n    .await\n    .map_err(|e| Failure::new(e.code, e.path, e.detail));\n\n    if let Some(t) = trace {\n        match \u0026outcome {\n            Ok(outputs) =\u003e t.exit(\n                \"R2c\",\n                CODE_PATH,\n                json!({\"steps_completed\": total_steps, \"output_keys\": outputs.as_object().map(|m| m.len()).unwrap_or(0)}),\n            ),\n            Err(err) =\u003e t.fail(\"R2c\", CODE_PATH, \"R2c\", err.code, \u0026err.detail),\n        }\n    }\n    outcome\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/run_engine/executor/ports/room.json",
            "text": "{\n  \"id\": \"R2c\",\n  \"name\": \"按步执行器\",\n  \"status\": \"已填示例\",\n  \"summary\": \"按卡带确定计划串行执行每一步：校验动态参数、发原始单次可取消 MCP 请求、适配输出、严控总接收 ≤1MiB、按需触发产物导入并实时广播进度。\",\n  \"inputs\": [\n    \"卡带、输入、已编译能力表、子进程连接、实时报告与取消标志\"\n  ],\n  \"outputs\": [\n    \"全部步骤执行完后的卡带最终 outputs 对象\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R2a\",\n      \"kind\": \"call\",\n      \"what\": \"按引用语法组装动态参数、校验单值边界并拼装最终输出\",\n      \"when\": \"每步发请求前与全部步骤结束后\"\n    },\n    {\n      \"to\": \"R2b\",\n      \"kind\": \"call\",\n      \"what\": \"用编译好的 Schema 校验输入参数与工具返回并映射传输错误\",\n      \"when\": \"每步调用前后\"\n    },\n    {\n      \"to\": \"R1\",\n      \"kind\": \"data\",\n      \"what\": \"读取当前步骤所属角色的 artifacts_root 产物源目录\",\n      \"when\": \"准备导入步骤声明的文件产物时\"\n    },\n    {\n      \"to\": \"R3a\",\n      \"kind\": \"call\",\n      \"what\": \"获取当前运行专属目录句柄供产物落地\",\n      \"when\": \"启用持久记录库且需要导入产物时\"\n    },\n    {\n      \"to\": \"R3b\",\n      \"kind\": \"call\",\n      \"what\": \"把步骤结果中声明的 relay_artifacts 验真复制到保险库\",\n      \"when\": \"步骤返回包含文件产物清单时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"每步切换 running/succeeded 时广播 StepStatusChanged 实时事件\",\n      \"when\": \"步骤状态推进与收尾时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"真正产生外部副作用的只有这一间房！把它和预检、清理分开，就能极其清晰地标出“发出请求前(failed)”和“发出请求后中途中断(unknown)”的诚实分界线。\",\n    \"这间房负责什么\": \"串行步进循环、原始单次可取消请求（绝不触发长任务自动轮询）、结果适配、1 MiB 累计值上限、触发 R3b 产物导入和实时进度通知。\",\n    \"相邻房间负责什么\": \"R2b 提供连接和校验器，R3b 负责文件产物复制与哈希，R2d 在这里中途被打断时立刻接管善后。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/run_engine/executor/code/impl.rs",
            "text": "//! R2c 按步执行器 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责按拓扑计划串行执行步骤：组装参数 -\u003e 校验输入 Schema -\u003e 发送原始单次可取消 MCP 请求（绝不触发 MRTR 轮询）\n//! -\u003e 适配返回结果 -\u003e 控制总接收数据 \u003c= 1 MiB -\u003e 触发产物导入 -\u003e 拼装最终输出。\n\nuse jsonschema::Validator;\nuse rmcp::{\n    RoleClient, ServiceError,\n    model::{CallToolRequest, CallToolRequestParams, CallToolResult, ClientRequest, ServerResult},\n    service::{Peer, PeerRequestOptions, RequestHandle},\n};\nuse serde_json::Value;\nuse std::{\n    collections::BTreeMap,\n    sync::atomic::{AtomicBool, Ordering},\n};\n\npub const TOTAL_VALUES_LIMIT: usize = 1_048_576;\n\npub type StepValues = BTreeMap\u003cString, Value\u003e;\npub type StepIoOutcome = (Value, Result\u003c(), \u0026'static str\u003e);\n\npub struct StepFailure {\n    pub code: \u0026'static str,\n    pub path: \u0026'static str,\n    pub detail: String,\n}\n\nimpl StepFailure {\n    pub fn new(code: \u0026'static str, path: \u0026'static str, detail: impl Into\u003cString\u003e) -\u003e Self {\n        Self {\n            code,\n            path,\n            detail: detail.into(),\n        }\n    }\n}\n\npub struct ExecCapability\u003c'a\u003e {\n    pub peer: Peer\u003cRoleClient\u003e,\n    pub name: \u0026'a str,\n    pub role: \u0026'a str,\n    pub input: \u0026'a Validator,\n    pub output: Option\u003c\u0026'a Validator\u003e,\n}\n\npub fn adapt_tool_result(\n    result: \u0026CallToolResult,\n    output_schema: Option\u003c\u0026Validator\u003e,\n    check_value: \u0026dyn Fn(\u0026Value) -\u003e Result\u003cusize, \u0026'static str\u003e,\n    validate_schema: \u0026dyn Fn(\u0026Validator, \u0026Value) -\u003e Result\u003c(), \u0026'static str\u003e,\n) -\u003e Result\u003cValue, \u0026'static str\u003e {\n    if result.is_error == Some(true) {\n        return Err(\"run.tool\");\n    }\n    let value = if let Some(value) = \u0026result.structured_content {\n        if !value.is_object() {\n            return Err(\"run.result\");\n        }\n        value.clone()\n    } else {\n        if output_schema.is_some() {\n            return Err(\"run.result\");\n        }\n        let [content] = result.content.as_slice() else {\n            return Err(\"run.result\");\n        };\n        Value::String(content.as_text().ok_or(\"run.result\")?.text.clone())\n    };\n    check_value(\u0026value)?;\n    if let Some(schema) = output_schema {\n        validate_schema(schema, \u0026value)?;\n    }\n    Ok(value)\n}\n\npub struct StepCallbacks\u003c'a\u003e {\n    pub build_args: \u0026'a (dyn Fn(\u0026Value, \u0026Value, \u0026StepValues) -\u003e Result\u003cValue, \u0026'static str\u003e + Sync),\n    pub validate_schema: \u0026'a (dyn Fn(\u0026Validator, \u0026Value) -\u003e Result\u003c(), \u0026'static str\u003e + Sync),\n    pub check_value: \u0026'a (dyn Fn(\u0026Value) -\u003e Result\u003cusize, \u0026'static str\u003e + Sync),\n    pub build_outputs: \u0026'a (dyn Fn(\u0026Value, \u0026Value, \u0026StepValues) -\u003e Result\u003cValue, \u0026'static str\u003e + Sync),\n    pub map_service_error: \u0026'a (dyn Fn(ServiceError) -\u003e (\u0026'static str, \u0026'static str, String) + Sync),\n    pub on_publish_report: \u0026'a mut (dyn FnMut(\u0026Value, \u0026str, \u0026str) + Send),\n    pub spawn_artifact_import: Option\u003c\u0026'a mut (dyn FnMut(\u0026str, \u0026str, Value, Value) -\u003e tokio::task::JoinHandle\u003cStepIoOutcome\u003e + Send)\u003e,\n}\n\npub async fn execute_steps_core(\n    card: \u0026Value,\n    inputs: \u0026Value,\n    capabilities: \u0026BTreeMap\u003cString, ExecCapability\u003c'_\u003e\u003e,\n    report: \u0026mut Value,\n    pending: \u0026mut Option\u003cRequestHandle\u003cRoleClient\u003e\u003e,\n    inflight: \u0026mut Option\u003cusize\u003e,\n    local_step: \u0026mut Option\u003cusize\u003e,\n    io: \u0026mut Option\u003ctokio::task::JoinHandle\u003cStepIoOutcome\u003e\u003e,\n    cancel: \u0026AtomicBool,\n    callbacks: \u0026mut StepCallbacks\u003c'_\u003e,\n) -\u003e Result\u003cValue, StepFailure\u003e {\n    let mut received = StepValues::new();\n    let mut received_bytes = 0usize;\n    let plan = report[\"steps\"].as_array().cloned().unwrap_or_default();\n\n    for (index, entry) in plan.iter().enumerate() {\n        let step_id = entry[\"id\"].as_str().unwrap();\n        let step = card[\"steps\"]\n            .as_array()\n            .unwrap()\n            .iter()\n            .find(|s| s[\"id\"] == step_id)\n            .unwrap();\n        let alias = step[\"tool\"].as_str().unwrap();\n        let cap = \u0026capabilities[alias];\n\n        let arguments = (callbacks.build_args)(step, inputs, \u0026received)\n            .map_err(|code| StepFailure::new(code, \"$.steps\", format!(\"步骤 `{step_id}` 参数解析失败\")))?;\n        (callbacks.validate_schema)(cap.input, \u0026arguments).map_err(|code| {\n            StepFailure::new(\n                code,\n                \"$.steps\",\n                format!(\"步骤 `{step_id}` 动态参数不符合工具 `{}` 的输入 Schema\", cap.name),\n            )\n        })?;\n\n        let params = CallToolRequestParams::new(cap.name.to_owned())\n            .with_arguments(arguments.as_object().unwrap().clone());\n        if cancel.load(Ordering::Acquire) {\n            return Err(StepFailure::new(\"run.cancelled\", \"$\", \"发往外部工具前检测到取消信号\"));\n        }\n\n        // 在第一次异步发送前标记 inflight，任何中途取消/超时都诚实进入 unknown。\n        *inflight = Some(index);\n        report[\"steps\"][index][\"status\"] = \"running\".into();\n        (callbacks.on_publish_report)(report, step_id, \"running\");\n\n        let handle = cap\n            .peer\n            .send_cancellable_request(\n                ClientRequest::CallToolRequest(CallToolRequest::new(params)),\n                PeerRequestOptions::no_options(),\n            )\n            .await\n            .map_err(|e| {\n                let (code, path, detail) = (callbacks.map_service_error)(e);\n                StepFailure::new(code, path, detail)\n            })?;\n        *pending = Some(handle);\n\n        let raw_result = (\u0026mut pending.as_mut().unwrap().rx)\n            .await\n            .map_err(|_| StepFailure::new(\"run.transport\", \"$.steps\", format!(\"步骤 `{step_id}` 等待响应通道中断\")))?;\n        *pending = None;\n        let server_result = raw_result.map_err(|e| {\n            let (code, path, detail) = (callbacks.map_service_error)(e);\n            StepFailure::new(code, path, detail)\n        })?;\n\n        // 收到确定响应后，外部副作用已落定，解除 inflight 进入本地检验/导入阶段。\n        *inflight = None;\n        *local_step = Some(index);\n\n        let adapted = match server_result {\n            ServerResult::CallToolResult(res) =\u003e {\n                adapt_tool_result(\u0026res, cap.output, callbacks.check_value, callbacks.validate_schema)\n            }\n            _ =\u003e Err(\"run.result\"),\n        };\n        let value = match adapted {\n            Ok(v) =\u003e v,\n            Err(code) =\u003e {\n                report[\"steps\"][index][\"status\"] = \"failed\".into();\n                return Err(StepFailure::new(\n                    code,\n                    \"$.steps\",\n                    format!(\"步骤 `{step_id}` 返回结果不符合工具输出约定\"),\n                ));\n            }\n        };\n\n        received_bytes += (callbacks.check_value)(\u0026value)\n            .map_err(|code| StepFailure::new(code, \"$.steps\", format!(\"步骤 `{step_id}` 返回值超出安全边界\")))?;\n        if received_bytes \u003e TOTAL_VALUES_LIMIT {\n            report[\"steps\"][index][\"status\"] = \"failed\".into();\n            return Err(StepFailure::new(\"run.limit\", \"$.steps\", \"累计接收数据超过 1 MiB 上限\"));\n        }\n\n        if let Some(spawner) = callbacks.spawn_artifact_import.as_mut() {\n            let job = spawner(cap.role, step_id, value.clone(), report.clone());\n            *io = Some(job);\n            let awaited = io.as_mut().unwrap().await;\n            *io = None;\n            let (updated_report, import_res) = awaited\n                .map_err(|_| StepFailure::new(\"run.storage\", \"$\", \"导入产物后台任务异常中止\"))?;\n            *report = updated_report;\n            import_res.map_err(|code| {\n                StepFailure::new(code, \"$\", format!(\"步骤 `{step_id}` 声明的产物导入失败（{code}）\"))\n            })?;\n        }\n\n        *local_step = None;\n        received.insert(step_id.to_owned(), value);\n        report[\"steps\"][index][\"status\"] = \"succeeded\".into();\n        (callbacks.on_publish_report)(report, step_id, \"succeeded\");\n    }\n\n    (callbacks.build_outputs)(card, inputs, \u0026received)\n        .map_err(|code| StepFailure::new(code, \"$.outputs\", \"最终输出拼装或类型校验失败\"))\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/run_engine/executor/docs/room.md",
            "text": "# 按步执行器（R2c）\n\n这间房照着早就排好的步骤表，一步一步把参数送给外部 MCP 工具、收下结果、验完格式再走下一步。\n\n```\n取下一步 ─▶ 拼参数并验 Schema ─▶ 标记 inflight 发单次请求 ─▶ 适配结果(≤1MiB) ─▶ 按需导入产物(R3b) ─▶ 拼最终输出\n```\n\n这里有一条很诚实的规矩：一旦把请求发出去（标记 `inflight`），如果中途超时或被取消，外部工具可能已经做了事，所以会诚实标成 `unknown`，绝不假装没发生。\n\n每一步开始和完成时，都会立刻往 `B5` 发一条实时事件，前端或日志可以直接看到进度，不再需要死循环轮询。\n"
          }
        ]
      }
    },
    {
      "id": "R2b",
      "name": "预检与进程监管",
      "status": "已填示例",
      "summary": "先查本机工具白名单再拉起外部 MCP 子进程，握手前先登记进程句柄，钉死 2025-11-25 协议，发现工具并离线编译 Schema（≤1MiB）做静态预检。",
      "inputs": [
        "卡带对象、输入值、Bindings 授权表、取消标志、连接表"
      ],
      "outputs": [
        "每个工具别名对应的已编译输入/输出 Schema 与已连接进程句柄索引"
      ],
      "connections": [
        {
          "to": "R1",
          "kind": "data",
          "what": "读取各角色的命令、参数、干净环境变量与工具白名单",
          "when": "校验授权与启动子进程前"
        },
        {
          "to": "R2a",
          "kind": "call",
          "what": "提取仅依赖输入的静态步骤参数并核验静态输出",
          "when": "编译完工具 Schema 做预检时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录白名单拦截、握手失败或预检通过事件",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "启动子进程、协议版本钉死、工具列表发现与 JSON Schema 离线编译是一整套高风险的“开工前验机”动作，独立成房能确保未授权工具绝不拉起任何进程。",
        "这间房负责什么": "白名单检查、干净环境 spawn（Windows 带 CREATE_NO_WINDOW）、先登记句柄再握手、单页工具发现（≤256）与 Draft 2020-12 离线校验编译。",
        "相邻房间负责什么": "R2c 用这里建好的连接与编译好的 Schema 按步发请求，R2d 在结束或取消时回收这里登记的全部子进程句柄。"
      },
      "path": "runtime/run_engine/preflight",
      "metadata_path": "runtime/run_engine/preflight/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R2",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/run_engine/preflight/ports/entry.rs",
            "text": "//! R2b 预检与进程监管 · 连接入口：桥接本机授权绑定、准入静态参数工具与轨迹记录。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    bindings_room::Bindings,\n    run_admission::{self, Failure},\n    telemetry::TraceCollector,\n};\nuse serde_json::{Value, json};\nuse std::{collections::BTreeMap, sync::atomic::AtomicBool};\n\npub use actual::{\n    Capability, Connection, client_config, compile_schema, map_service_error, validate_schema,\n};\n\nconst CODE_PATH: \u0026str = \"runtime/run_engine/preflight/code/impl.rs\";\n\npub async fn run_preflight(\n    card: \u0026Value,\n    inputs: \u0026Value,\n    bindings: \u0026Bindings,\n    cancel: \u0026AtomicBool,\n    connections: \u0026mut Vec\u003cConnection\u003e,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003cBTreeMap\u003cString, Capability\u003e, Failure\u003e {\n    if let Some(t) = trace {\n        let tool_count = card[\"tools\"].as_object().map(|m| m.len()).unwrap_or(0);\n        t.enter(\"R2b\", CODE_PATH, json!({\"declared_tools\": tool_count}));\n    }\n    let roles_map: BTreeMap\u003cString, actual::RoleLaunchSpec\u003e = bindings\n        .roles\n        .iter()\n        .map(|(k, r)| {\n            (\n                k.clone(),\n                actual::RoleLaunchSpec {\n                    command: r.command.clone(),\n                    args: r.args.clone(),\n                    env: r.env.clone(),\n                    tools: r.tools.clone(),\n                },\n            )\n        })\n        .collect();\n    let res = actual::preflight_core(\n        card,\n        inputs,\n        \u0026roles_map,\n        \u0026bindings.cwd,\n        cancel,\n        connections,\n        \u0026run_admission::static_arguments,\n        \u0026run_admission::check_static_outputs,\n    )\n    .await\n    .map_err(|e| Failure::new(e.code, e.path, e.detail));\n\n    if let Some(t) = trace {\n        match \u0026res {\n            Ok(caps) =\u003e t.exit(\n                \"R2b\",\n                CODE_PATH,\n                json!({\"connected_roles\": connections.len(), \"capabilities\": caps.len()}),\n            ),\n            Err(err) =\u003e t.fail(\"R2b\", CODE_PATH, \"R2b\", err.code, \u0026err.detail),\n        }\n    }\n    res\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/run_engine/preflight/ports/room.json",
            "text": "{\n  \"id\": \"R2b\",\n  \"name\": \"预检与进程监管\",\n  \"status\": \"已填示例\",\n  \"summary\": \"先查本机工具白名单再拉起外部 MCP 子进程，握手前先登记进程句柄，钉死 2025-11-25 协议，发现工具并离线编译 Schema（≤1MiB）做静态预检。\",\n  \"inputs\": [\n    \"卡带对象、输入值、Bindings 授权表、取消标志、连接表\"\n  ],\n  \"outputs\": [\n    \"每个工具别名对应的已编译输入/输出 Schema 与已连接进程句柄索引\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R1\",\n      \"kind\": \"data\",\n      \"what\": \"读取各角色的命令、参数、干净环境变量与工具白名单\",\n      \"when\": \"校验授权与启动子进程前\"\n    },\n    {\n      \"to\": \"R2a\",\n      \"kind\": \"call\",\n      \"what\": \"提取仅依赖输入的静态步骤参数并核验静态输出\",\n      \"when\": \"编译完工具 Schema 做预检时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录白名单拦截、握手失败或预检通过事件\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"启动子进程、协议版本钉死、工具列表发现与 JSON Schema 离线编译是一整套高风险的“开工前验机”动作，独立成房能确保未授权工具绝不拉起任何进程。\",\n    \"这间房负责什么\": \"白名单检查、干净环境 spawn（Windows 带 CREATE_NO_WINDOW）、先登记句柄再握手、单页工具发现（≤256）与 Draft 2020-12 离线校验编译。\",\n    \"相邻房间负责什么\": \"R2c 用这里建好的连接与编译好的 Schema 按步发请求，R2d 在结束或取消时回收这里登记的全部子进程句柄。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/run_engine/preflight/code/impl.rs",
            "text": "//! R2b 预检与进程监管 · 核心实现（纯内部实现，不直接引用其他房间）。\n//! 负责角色与工具白名单核查、干净环境拉起外部 MCP 子进程、钉死 2025-11-25 协议握手、\n//! 单页工具发现（≤256）、Draft 2020-12 离线 Schema 编译（≤1 MiB）以及执行前静态参数与静态输出预检。\n\nuse jsonschema::{Draft, PatternOptions, Validator};\nuse rmcp::{\n    RoleClient, ServiceError, ServiceExt,\n    model::{ClientConfig, ProtocolVersion, Tool},\n    service::RunningService,\n};\nuse serde_json::Value;\nuse std::{\n    collections::{BTreeMap, BTreeSet},\n    ffi::OsString,\n    path::{Path, PathBuf},\n    process::Stdio,\n    sync::atomic::{AtomicBool, Ordering},\n};\nuse tokio::process::{Child, Command};\n\npub const MAX_SCHEMA_BYTES: usize = 1_048_576;\npub const MAX_DISCOVERED_TOOLS: usize = 256;\n\npub struct Connection {\n    pub child: Child,\n    pub service: Option\u003cRunningService\u003cRoleClient, ClientConfig\u003e\u003e,\n}\n\npub struct Capability {\n    pub connection: usize,\n    pub name: String,\n    pub input: Validator,\n    pub output: Option\u003cValidator\u003e,\n}\n\npub struct RoleLaunchSpec {\n    pub command: PathBuf,\n    pub args: Vec\u003cString\u003e,\n    pub env: Vec\u003c(OsString, OsString)\u003e,\n    pub tools: BTreeSet\u003cString\u003e,\n}\n\npub struct PreflightError {\n    pub code: \u0026'static str,\n    pub path: \u0026'static str,\n    pub detail: String,\n}\n\nimpl PreflightError {\n    pub fn new(code: \u0026'static str, path: \u0026'static str, detail: impl Into\u003cString\u003e) -\u003e Self {\n        Self {\n            code,\n            path,\n            detail: detail.into(),\n        }\n    }\n}\n\npub fn client_config() -\u003e ClientConfig {\n    ClientConfig::default().with_protocol_version(ProtocolVersion::V_2025_11_25)\n}\n\npub fn compile_schema(schema: \u0026Value) -\u003e Result\u003cValidator, \u0026'static str\u003e {\n    jsonschema::options()\n        .with_draft(Draft::Draft202012)\n        .with_pattern_options(PatternOptions::regex())\n        .offline()\n        .build(schema)\n        .map_err(|_| \"run.schema\")\n}\n\npub fn validate_schema(schema: \u0026Validator, value: \u0026Value) -\u003e Result\u003c(), \u0026'static str\u003e {\n    if schema.is_valid(value) {\n        Ok(())\n    } else {\n        Err(\"run.schema\")\n    }\n}\n\npub fn map_service_error(error: ServiceError) -\u003e (\u0026'static str, \u0026'static str, String) {\n    let code = match \u0026error {\n        ServiceError::McpError(_) =\u003e \"run.tool\",\n        ServiceError::UnexpectedResponse =\u003e \"run.result\",\n        ServiceError::Timeout { .. } =\u003e \"run.timeout\",\n        ServiceError::Cancelled { .. } =\u003e \"run.cancelled\",\n        _ =\u003e \"run.transport\",\n    };\n    (code, \"$.steps\", format!(\"外部 MCP 服务调用异常：{error}\"))\n}\n\npub async fn connect_role_core(\n    role_name: \u0026str,\n    spec: \u0026RoleLaunchSpec,\n    cwd: \u0026Path,\n    cancel: \u0026AtomicBool,\n    connections: \u0026mut Vec\u003cConnection\u003e,\n) -\u003e Result\u003cusize, PreflightError\u003e {\n    if cancel.load(Ordering::Acquire) {\n        return Err(PreflightError::new(\"run.cancelled\", \"$\", \"启动外部角色前已收到取消信号\"));\n    }\n    let mut command = Command::new(\u0026spec.command);\n    command\n        .args(\u0026spec.args)\n        .current_dir(cwd)\n        .env_clear()\n        .envs(spec.env.iter().cloned())\n        .stdin(Stdio::piped())\n        .stdout(Stdio::piped())\n        .stderr(Stdio::null())\n        .kill_on_drop(true);\n    #[cfg(windows)]\n    command.creation_flags(0x08000000); // CREATE_NO_WINDOW\n    let mut child = command\n        .spawn()\n        .map_err(|e| PreflightError::new(\"run.start\", \"$.tools\", format!(\"启动角色 `{role_name}` 子进程失败：{e}\")))?;\n    let stdout = child.stdout.take().unwrap();\n    let stdin = child.stdin.take().unwrap();\n    let index = connections.len();\n    // 在任何握手等待前立刻登记原生子进程句柄，确保取消时有界清理必能回收该进程。\n    connections.push(Connection { child, service: None });\n\n    let service = client_config()\n        .serve((stdout, stdin))\n        .await\n        .map_err(|e| PreflightError::new(\"run.start\", \"$.tools\", format!(\"角色 `{role_name}` MCP 握手失败：{e}\")))?;\n    let supported = service\n        .peer_info()\n        .is_some_and(|info| info.protocol_version == ProtocolVersion::V_2025_11_25);\n    connections[index].service = Some(service);\n    if !supported {\n        return Err(PreflightError::new(\n            \"run.protocol\",\n            \"$.tools\",\n            format!(\"角色 `{role_name}` 协商的协议版本不是 2025-11-25\"),\n        ));\n    }\n    Ok(index)\n}\n\npub async fn preflight_core(\n    card: \u0026Value,\n    inputs: \u0026Value,\n    roles_map: \u0026BTreeMap\u003cString, RoleLaunchSpec\u003e,\n    cwd: \u0026Path,\n    cancel: \u0026AtomicBool,\n    connections: \u0026mut Vec\u003cConnection\u003e,\n    static_args_fn: \u0026(dyn Fn(\u0026Value, \u0026Value) -\u003e Result\u003cOption\u003cValue\u003e, \u0026'static str\u003e + Sync),\n    static_outputs_fn: \u0026(dyn Fn(\u0026Value, \u0026Value) -\u003e Result\u003c(), \u0026'static str\u003e + Sync),\n) -\u003e Result\u003cBTreeMap\u003cString, Capability\u003e, PreflightError\u003e {\n    let declared = card[\"tools\"]\n        .as_object()\n        .ok_or_else(|| PreflightError::new(\"run.card\", \"$.tools\", \"卡带缺少 tools 对象\"))?\n        .clone();\n\n    // 1. 先检查所有声明的角色与工具是否在本地授权白名单中，绝不拉起未授权进程。\n    let mut needed_roles = BTreeSet::new();\n    for (alias, tool) in \u0026declared {\n        let role = tool[\"role\"].as_str().unwrap_or(\"\");\n        let name = tool[\"name\"].as_str().unwrap_or(\"\");\n        let spec = roles_map.get(role).ok_or_else(|| {\n            PreflightError::new(\n                \"run.binding\",\n                \"$.tools\",\n                format!(\"工具别名 `{alias}` 引用的角色 `{role}` 未在本机授权清单中声明\"),\n            )\n        })?;\n        if !spec.tools.contains(name) {\n            return Err(PreflightError::new(\n                \"run.binding\",\n                \"$.tools\",\n                format!(\"角色 `{role}` 未授权调用工具 `{name}`（不在本机 tools 白名单内）\"),\n            ));\n        }\n        needed_roles.insert(role.to_owned());\n    }\n\n    // 2. 逐角色拉起子进程、握手并单页发现工具（不允许分页，不超过 256 个，不许重名）。\n    let mut discovered = BTreeMap::new();\n    for role in needed_roles {\n        let spec = \u0026roles_map[\u0026role];\n        let index = connect_role_core(\u0026role, spec, cwd, cancel, connections).await?;\n        let service = connections[index].service.as_ref().unwrap();\n        let listing = service.list_tools(None).await.map_err(|e| {\n            let (code, path, detail) = map_service_error(e);\n            PreflightError::new(code, path, detail)\n        })?;\n        if listing.next_cursor.is_some() || listing.tools.len() \u003e MAX_DISCOVERED_TOOLS {\n            return Err(PreflightError::new(\n                \"run.discovery\",\n                \"$.tools\",\n                format!(\"角色 `{role}` 的工具列表分页或数量超过 {MAX_DISCOVERED_TOOLS} 上限\"),\n            ));\n        }\n        let mut tools = BTreeMap::\u003cString, Tool\u003e::new();\n        for tool in listing.tools {\n            if tools.insert(tool.name.to_string(), tool).is_some() {\n                return Err(PreflightError::new(\n                    \"run.discovery\",\n                    \"$.tools\",\n                    format!(\"角色 `{role}` 返回了重复的工具名称\"),\n                ));\n            }\n        }\n        discovered.insert(role, (index, tools));\n    }\n\n    // 3. 核验每个声明工具实际存在，并离线编译输入/输出 Schema（总字节数 \u003c= 1 MiB）。\n    let mut schema_bytes = 0usize;\n    let mut capabilities = BTreeMap::new();\n    for (alias, tool) in declared {\n        let role = tool[\"role\"].as_str().unwrap();\n        let name = tool[\"name\"].as_str().unwrap();\n        let (index, tools) = \u0026discovered[role];\n        let actual = tools.get(name).ok_or_else(|| {\n            PreflightError::new(\n                \"run.discovery\",\n                \"$.tools\",\n                format!(\"角色 `{role}` 实际服务未提供已授权工具 `{name}`\"),\n            )\n        })?;\n        let input_schema = Value::Object((*actual.input_schema).clone());\n        let output_schema = actual.output_schema.as_ref().map(|s| Value::Object((**s).clone()));\n        for schema in std::iter::once(\u0026input_schema).chain(output_schema.iter()) {\n            schema_bytes += serde_json::to_vec(schema)\n                .map_err(|_| PreflightError::new(\"run.schema\", \"$.tools\", \"工具 Schema 无法序列化\"))?\n                .len();\n            if schema_bytes \u003e MAX_SCHEMA_BYTES {\n                return Err(PreflightError::new(\n                    \"run.limit\",\n                    \"$.tools\",\n                    \"全部工具 Schema 总大小超过 1 MiB 上限\",\n                ));\n            }\n        }\n        let input = compile_schema(\u0026input_schema)\n            .map_err(|code| PreflightError::new(code, \"$.tools\", format!(\"工具 `{name}` 输入 Schema 编译失败\")))?;\n        let output = output_schema\n            .as_ref()\n            .map(compile_schema)\n            .transpose()\n            .map_err(|code| PreflightError::new(code, \"$.tools\", format!(\"工具 `{name}` 输出 Schema 编译失败\")))?;\n        capabilities.insert(\n            alias,\n            Capability {\n                connection: *index,\n                name: name.into(),\n                input,\n                output,\n            },\n        );\n    }\n\n    // 4. 对所有不依赖前序步骤的静态参数做 Schema 预检，并检查静态输出。\n    for step in card[\"steps\"].as_array().unwrap() {\n        let alias = step[\"tool\"].as_str().unwrap();\n        let capability = \u0026capabilities[alias];\n        if let Some(args) = static_args_fn(step, inputs)\n            .map_err(|code| PreflightError::new(code, \"$.steps\", \"静态步骤参数解析失败\"))?\n        {\n            validate_schema(\u0026capability.input, \u0026args).map_err(|code| {\n                PreflightError::new(\n                    code,\n                    \"$.steps\",\n                    format!(\"步骤 `{}` 的静态参数不符合工具 `{}` 的输入 Schema\", step[\"id\"], capability.name),\n                )\n            })?;\n        }\n    }\n    static_outputs_fn(card, inputs)\n        .map_err(|code| PreflightError::new(code, \"$.outputs\", \"静态输出不满足卡带输出类型\"))?;\n\n    Ok(capabilities)\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/run_engine/preflight/docs/room.md",
            "text": "# 预检与进程监管（R2b）\n\n正式跑步骤前，这间房负责把需要的外部工具进程一个个请上台、核验身份，并把它们的参数说明书提前核对一遍。\n\n```\n卡带所需工具 ─▶ 查 R1 白名单 ─▶ 拉起子进程(先记句柄) ─▶ 钉死 2025-11-25 握手 ─▶ 查工具并编译 Schema ─▶ 静态预检\n```\n\n比如在“未授权工具被拦下”的演示里，卡带想调 `quote`，但本机绑定只放行了别的工具，这里第一步就报 `run.binding` 拦住，连子进程都不会启动。\n\n如果外部工具不支持 MCP `2025-11-25` 协议、返回超过 256 个工具或要求分页，这里也会立刻亮红灯停机。\n"
          }
        ]
      }
    },
    {
      "id": "R3",
      "name": "持久保险库",
      "status": "组合",
      "summary": "把单次运行的可验证历史档案分成“运行记录库（R3a）”和“文件产物库（R3b）”两间子库协同保管。",
      "inputs": [
        "运行记录写入与读取请求",
        "步骤声明的文件产物导入与复验请求"
      ],
      "outputs": [
        "可逐字节复验的运行记录与产物清单"
      ],
      "connections": [
        {
          "to": "R3a",
          "kind": "call",
          "what": "保管卡带副本、运行报告与原子提交记录",
          "when": "预订、发布、重放或只读查看运行记录时"
        },
        {
          "to": "R3b",
          "kind": "call",
          "what": "导入并逐字节复验步骤生成的文件产物",
          "when": "运行产生文件产物或复验历史记录时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "运行元数据和二进制文件产物的大小限制、原子策略与风控点完全不同；合并成保险库大模块、内拆两间子库，结构一目了然。",
        "这间房负责什么": "作为持久层的统一聚合门面，对外导出运行记录库和文件产物库能力。",
        "相邻房间负责什么": "R3a 管 `record.json` 原子提交与提交栅栏，R3b 管 16MiB/64MiB 文件产物复制与 SHA-256 校验。"
      },
      "path": "runtime/vault_hub",
      "metadata_path": "runtime/vault_hub/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R0",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/vault_hub/ports/entry.rs",
            "text": "//! R3 持久保险库 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\npub use crate::artifacts_vault;\npub use crate::records_vault::{self, CommitFence, PublishFailure, RecordStore};\npub use actual::describe_vault;\n"
          },
          {
            "name": "room.json",
            "path": "runtime/vault_hub/ports/room.json",
            "text": "{\n  \"id\": \"R3\",\n  \"name\": \"持久保险库\",\n  \"status\": \"组合\",\n  \"summary\": \"把单次运行的可验证历史档案分成“运行记录库（R3a）”和“文件产物库（R3b）”两间子库协同保管。\",\n  \"inputs\": [\n    \"运行记录写入与读取请求\",\n    \"步骤声明的文件产物导入与复验请求\"\n  ],\n  \"outputs\": [\n    \"可逐字节复验的运行记录与产物清单\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R3a\",\n      \"kind\": \"call\",\n      \"what\": \"保管卡带副本、运行报告与原子提交记录\",\n      \"when\": \"预订、发布、重放或只读查看运行记录时\"\n    },\n    {\n      \"to\": \"R3b\",\n      \"kind\": \"call\",\n      \"what\": \"导入并逐字节复验步骤生成的文件产物\",\n      \"when\": \"运行产生文件产物或复验历史记录时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"运行元数据和二进制文件产物的大小限制、原子策略与风控点完全不同；合并成保险库大模块、内拆两间子库，结构一目了然。\",\n    \"这间房负责什么\": \"作为持久层的统一聚合门面，对外导出运行记录库和文件产物库能力。\",\n    \"相邻房间负责什么\": \"R3a 管 `record.json` 原子提交与提交栅栏，R3b 管 16MiB/64MiB 文件产物复制与 SHA-256 校验。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/vault_hub/code/impl.rs",
            "text": "//! R3 持久保险库：统筹运行记录库（R3a）与文件产物库（R3b）。\n\npub fn describe_vault() -\u003e \u0026'static str {\n    \"运行记录库 + 文件产物库\"\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/vault_hub/docs/room.md",
            "text": "# 持久保险库（R3）\n\n跑完一轮不算完，如果以后还要查账、重放或交付文件，就全靠这座保险库把现场完整封存下来。\n\n```\n持久保险库(R3) ─┬─▶ R3a 运行记录库（封存 card.json + record.json，原子提交）\n                └─▶ R3b 文件产物库（导入并复验生成的图片/PDF/表格等产物）\n```\n\n每一份存进来的记录都带着内容摘要，以后不管什么时候读出来，都会重新验一遍真伪，防止磁盘文件被人私下改过。\n"
          }
        ]
      }
    },
    {
      "id": "R3b",
      "name": "文件产物库",
      "status": "已填示例",
      "summary": "从角色专属 artifacts_root 安全导入步骤声明的 relay_artifacts 文件（单文件 ≤16MiB、单轮 ≤64MiB/64个），边拷边算 SHA-256 并支持逐字节复验。",
      "inputs": [
        "角色产物源目录句柄、本次运行目标目录、步骤返回中的 relay_artifacts 清单、取消标志"
      ],
      "outputs": [
        "追加完毕的产物台账条目（含相对路径、字节数、SHA-256）"
      ],
      "connections": [
        {
          "to": "B4",
          "kind": "data",
          "what": "核验产物名与相对路径合法、用只读普通文件方式打开源文件并同步目录",
          "when": "导入每个文件与复验每个产物时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "当步骤真正携带产物清单时记录导入数量或拦截错误",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "工具产出的大文件容易带来路径穿越、软链接偷读和磁盘爆满风险；把流式限额复制与逐字节哈希校验单独装进一间房，边界最稳。",
        "这间房负责什么": "校验 `relay_artifacts` 清单格式、流式复制（随时响应取消）、控制 16MiB/64MiB/64 文件上限、以及为 R3a 提供复验函数。",
        "相邻房间负责什么": "R2c 在单步完成后把结果交过来看看有没有产物要收，R3a 在读回历史记录时调这里核对磁盘上的产物是否完好。"
      },
      "path": "runtime/vault_hub/artifacts",
      "metadata_path": "runtime/vault_hub/artifacts/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R3",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/vault_hub/artifacts/ports/entry.rs",
            "text": "//! R3b 文件产物库 · 连接入口。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{safe_fs, telemetry::TraceCollector};\nuse cap_std::fs::Dir;\nuse serde_json::{Value, json};\nuse std::sync::atomic::AtomicBool;\n\nconst CODE_PATH: \u0026str = \"runtime/vault_hub/artifacts/code/impl.rs\";\n\nfn make_deps\u003c'a\u003e(is_safe_path: \u0026'a dyn Fn(\u0026str) -\u003e bool) -\u003e actual::ArtifactDeps\u003c'a\u003e {\n    actual::ArtifactDeps {\n        is_ident: \u0026safe_fs::is_valid_identifier,\n        is_safe_path,\n        open_checked: \u0026safe_fs::open_regular_file_checked,\n        sync_dir: \u0026safe_fs::sync_dir,\n    }\n}\n\npub fn import(\n    source: Option\u003c\u0026Dir\u003e,\n    destination: \u0026Dir,\n    step: \u0026str,\n    value: \u0026Value,\n    files: \u0026mut Vec\u003cValue\u003e,\n    cancel: \u0026AtomicBool,\n    trace: Option\u003c\u0026TraceCollector\u003e,\n) -\u003e Result\u003c(), (\u0026'static str, String)\u003e {\n    let has_manifest = value.get(\"relay_artifacts\").is_some();\n    if has_manifest {\n        if let Some(t) = trace {\n            t.enter(\"R3b\", CODE_PATH, json!({\"step\": step}));\n        }\n    }\n    let safe_path = |p: \u0026str| safe_fs::is_safe_relative_path(p, false, false, None);\n    let deps = make_deps(\u0026safe_path);\n    let res = actual::import_artifacts_core(source, destination, step, value, files, cancel, \u0026deps);\n    if has_manifest {\n        if let Some(t) = trace {\n            match \u0026res {\n                Ok(n) =\u003e t.exit(\"R3b\", CODE_PATH, json!({\"imported\": n})),\n                Err((code, msg)) =\u003e t.fail(\"R3b\", CODE_PATH, \"R3b\", code, msg),\n            }\n        }\n    }\n    res.map(|_| ())\n}\n\npub fn verify(destination: \u0026Dir, files: \u0026[Value]) -\u003e Result\u003c(), String\u003e {\n    let safe_path = |p: \u0026str| safe_fs::is_safe_relative_path(p, false, false, None);\n    let deps = make_deps(\u0026safe_path);\n    actual::verify_artifacts_core(destination, files, \u0026deps)\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/vault_hub/artifacts/ports/room.json",
            "text": "{\n  \"id\": \"R3b\",\n  \"name\": \"文件产物库\",\n  \"status\": \"已填示例\",\n  \"summary\": \"从角色专属 artifacts_root 安全导入步骤声明的 relay_artifacts 文件（单文件 ≤16MiB、单轮 ≤64MiB/64个），边拷边算 SHA-256 并支持逐字节复验。\",\n  \"inputs\": [\n    \"角色产物源目录句柄、本次运行目标目录、步骤返回中的 relay_artifacts 清单、取消标志\"\n  ],\n  \"outputs\": [\n    \"追加完毕的产物台账条目（含相对路径、字节数、SHA-256）\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"核验产物名与相对路径合法、用只读普通文件方式打开源文件并同步目录\",\n      \"when\": \"导入每个文件与复验每个产物时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"当步骤真正携带产物清单时记录导入数量或拦截错误\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"工具产出的大文件容易带来路径穿越、软链接偷读和磁盘爆满风险；把流式限额复制与逐字节哈希校验单独装进一间房，边界最稳。\",\n    \"这间房负责什么\": \"校验 `relay_artifacts` 清单格式、流式复制（随时响应取消）、控制 16MiB/64MiB/64 文件上限、以及为 R3a 提供复验函数。\",\n    \"相邻房间负责什么\": \"R2c 在单步完成后把结果交过来看看有没有产物要收，R3a 在读回历史记录时调这里核对磁盘上的产物是否完好。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/vault_hub/artifacts/code/impl.rs",
            "text": "//! R3b 文件产物库：以单硬链接安全打开来源文件，64KB 流式复制算 SHA-256，无覆盖原子发布并支持逐字节复验。\n\nuse cap_std::fs::{Dir, OpenOptions};\nuse serde_json::{Value, json};\nuse sha2::{Digest, Sha256};\nuse std::{\n    fs::File,\n    io::{Read, Write},\n    sync::atomic::{AtomicBool, Ordering},\n};\n\npub const MAX_FILES: usize = 16;\npub const MAX_FILE_BYTES: u64 = 16_777_216;\npub const MAX_RUN_BYTES: u64 = 67_108_864;\n\npub struct ArtifactDeps\u003c'a\u003e {\n    pub is_ident: \u0026'a dyn Fn(\u0026str, bool) -\u003e bool,\n    pub is_safe_path: \u0026'a dyn Fn(\u0026str) -\u003e bool,\n    pub open_checked: \u0026'a dyn Fn(\u0026Dir, \u0026str, bool) -\u003e Result\u003cFile, String\u003e,\n    pub sync_dir: \u0026'a dyn Fn(\u0026Dir) -\u003e Result\u003c(), String\u003e,\n}\n\nfn is_cancelled(cancel: \u0026AtomicBool) -\u003e Result\u003c(), (\u0026'static str, String)\u003e {\n    if cancel.load(Ordering::Acquire) {\n        Err((\"run.cancelled\", \"产物导入过程中收到取消信号\".into()))\n    } else {\n        Ok(())\n    }\n}\n\nfn is_valid_media_type(value: \u0026str) -\u003e bool {\n    let Some((kind, subtype)) = value.split_once('/') else {\n        return false;\n    };\n    !value.is_empty()\n        \u0026\u0026 value.len() \u003c= 127\n        \u0026\u0026 [kind, subtype].iter().all(|part| {\n            !part.is_empty()\n                \u0026\u0026 *part != \"*\"\n                \u0026\u0026 part\n                    .bytes()\n                    .all(|b| b.is_ascii_alphanumeric() || b\"!#$%\u0026'*+-.^_`|~\".contains(\u0026b))\n        })\n}\n\nfn exact_keys(value: \u0026Value, fields: \u0026[\u0026str]) -\u003e bool {\n    value.as_object().is_some_and(|map| {\n        map.len() == fields.len() \u0026\u0026 fields.iter().all(|k| map.contains_key(*k))\n    })\n}\n\nfn finish_digest(hash: Sha256) -\u003e String {\n    let hex: String = hash.finalize().iter().map(|b| format!(\"{b:02x}\")).collect();\n    format!(\"sha256:{hex}\")\n}\n\nfn validate_descriptors(files: \u0026[Value], is_ident: \u0026dyn Fn(\u0026str, bool) -\u003e bool) -\u003e Result\u003cu64, String\u003e {\n    if files.len() \u003e MAX_FILES {\n        return Err(\"产物文件数量超过上限 16\".into());\n    }\n    let mut total = 0u64;\n    for (index, item) in files.iter().enumerate() {\n        if !exact_keys(item, \u0026[\"step_id\", \"path\", \"bytes\", \"media_type\", \"digest\"]) {\n            return Err(\"产物描述对象字段集合不匹配\".into());\n        }\n        let step_id = item[\"step_id\"].as_str().ok_or(\"step_id 必须是字符串\")?;\n        if !is_ident(step_id, false) {\n            return Err(\"产物 step_id 不合法\".into());\n        }\n        let expected_path = format!(\"artifacts/{:04}.bin\", index + 1);\n        if item[\"path\"].as_str() != Some(expected_path.as_str()) {\n            return Err(format!(\"产物路径必须按序为 {expected_path}\"));\n        }\n        let media = item[\"media_type\"].as_str().ok_or(\"media_type 必须是字符串\")?;\n        if !is_valid_media_type(media) {\n            return Err(\"media_type 格式非法\".into());\n        }\n        let size = item[\"bytes\"]\n            .as_u64()\n            .filter(|n| *n \u003c= MAX_FILE_BYTES)\n            .ok_or(\"单产物大小超过 16 MiB\")?;\n        total += size;\n        if total \u003e MAX_RUN_BYTES {\n            return Err(\"单轮总产物大小超过 64 MiB\".into());\n        }\n        let digest = item[\"digest\"].as_str().ok_or(\"digest 必须是字符串\")?;\n        if digest.len() != 71\n            || !digest.starts_with(\"sha256:\")\n            || !digest.as_bytes()[7..].iter().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))\n        {\n            return Err(\"产物 SHA-256 摘要格式非法\".into());\n        }\n    }\n    Ok(total)\n}\n\npub fn import_artifacts_core(\n    source: Option\u003c\u0026Dir\u003e,\n    destination: \u0026Dir,\n    step: \u0026str,\n    value: \u0026Value,\n    files: \u0026mut Vec\u003cValue\u003e,\n    cancel: \u0026AtomicBool,\n    deps: \u0026ArtifactDeps\u003c'_\u003e,\n) -\u003e Result\u003cusize, (\u0026'static str, String)\u003e {\n    let Some(manifest) = value.get(\"relay_artifacts\") else {\n        return Ok(0);\n    };\n    is_cancelled(cancel)?;\n    let items = manifest\n        .as_array()\n        .ok_or((\"run.artifacts\", \"relay_artifacts 必须是数组\".to_owned()))?;\n    let source = source.ok_or((\"run.artifacts\", \"当前角色未授权 artifacts_root\".to_owned()))?;\n    let mut total = validate_descriptors(files, deps.is_ident).map_err(|e| (\"run.artifacts\", e))?;\n    if !(deps.is_ident)(step, false) || items.len() \u003e MAX_FILES - files.len() {\n        return Err((\"run.artifacts\", \"产物数量超限或步骤名非法\".into()));\n    }\n\n    for item in items {\n        let path = item[\"path\"].as_str().unwrap_or(\"\");\n        let media = item[\"media_type\"].as_str().unwrap_or(\"\");\n        if !exact_keys(item, \u0026[\"path\", \"media_type\"]) || !(deps.is_safe_path)(path) || !is_valid_media_type(media) {\n            return Err((\"run.artifacts\", format!(\"产物声明项 `{path}` 非法\")));\n        }\n    }\n    if items.is_empty() {\n        return Ok(0);\n    }\n\n    match destination.create_dir(\"artifacts\") {\n        Ok(()) =\u003e {}\n        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists =\u003e {}\n        Err(e) =\u003e return Err((\"run.storage\", format!(\"创建 artifacts 目录失败：{e}\"))),\n    }\n    let target = destination\n        .open_dir(\"artifacts\")\n        .map_err(|e| (\"run.storage\", format!(\"打开 artifacts 目录失败：{e}\")))?;\n\n    let mut imported = 0usize;\n    for item in items {\n        is_cancelled(cancel)?;\n        let src_path = item[\"path\"].as_str().unwrap();\n        let mut input = (deps.open_checked)(source, src_path, true)\n            .map_err(|e| (\"run.artifacts\", e))?;\n        let name = format!(\"{:04}.bin\", files.len() + 1);\n        let temporary = format!(\"{:04}.tmp\", files.len() + 1);\n        let mut output = target\n            .open_with(\u0026temporary, OpenOptions::new().write(true).create_new(true))\n            .map_err(|e| (\"run.storage\", format!(\"创建临时产物失败：{e}\")))?;\n        let mut published = false;\n        let step_res = (|| {\n            let mut hash = Sha256::new();\n            let mut bytes = 0u64;\n            let mut buf = [0u8; 65_536];\n            loop {\n                is_cancelled(cancel)?;\n                let count = input\n                    .read(\u0026mut buf)\n                    .map_err(|e| (\"run.artifacts\", format!(\"读取来源产物失败：{e}\")))?;\n                is_cancelled(cancel)?;\n                if count == 0 {\n                    break;\n                }\n                bytes += count as u64;\n                if bytes \u003e MAX_FILE_BYTES || total + bytes \u003e MAX_RUN_BYTES {\n                    return Err((\"run.artifacts\", \"产物实际体积超过限额\".into()));\n                }\n                output\n                    .write_all(\u0026buf[..count])\n                    .map_err(|e| (\"run.storage\", format!(\"写入产物失败：{e}\")))?;\n                hash.update(\u0026buf[..count]);\n            }\n            output\n                .flush()\n                .and_then(|_| output.sync_all())\n                .map_err(|e| (\"run.storage\", format!(\"产物刷盘失败：{e}\")))?;\n            drop(output);\n            is_cancelled(cancel)?;\n            target\n                .hard_link(\u0026temporary, \u0026target, \u0026name)\n                .map_err(|e| (\"run.storage\", format!(\"无覆盖发布产物失败：{e}\")))?;\n            published = true;\n            target\n                .remove_file(\u0026temporary)\n                .map_err(|e| (\"run.storage\", format!(\"移除临时产物失败：{e}\")))?;\n            (deps.sync_dir)(\u0026target).map_err(|e| (\"run.storage\", e))?;\n            (deps.sync_dir)(destination).map_err(|e| (\"run.storage\", e))?;\n            is_cancelled(cancel)?;\n            files.push(json!({\n                \"step_id\": step,\n                \"path\": format!(\"artifacts/{name}\"),\n                \"bytes\": bytes,\n                \"media_type\": item[\"media_type\"],\n                \"digest\": finish_digest(hash)\n            }));\n            total += bytes;\n            imported += 1;\n            Ok(())\n        })();\n        if step_res.is_err() {\n            if published {\n                let _ = target.remove_file(\u0026name);\n            }\n            let _ = target.remove_file(\u0026temporary);\n        }\n        step_res?;\n    }\n    is_cancelled(cancel)?;\n    Ok(imported)\n}\n\npub fn verify_artifacts_core(destination: \u0026Dir, files: \u0026[Value], deps: \u0026ArtifactDeps\u003c'_\u003e) -\u003e Result\u003c(), String\u003e {\n    validate_descriptors(files, deps.is_ident)?;\n    for item in files {\n        let rel = item[\"path\"].as_str().ok_or(\"缺少产物 path\")?;\n        let mut input = (deps.open_checked)(destination, rel, false)?;\n        let expected = item[\"bytes\"].as_u64().ok_or(\"缺少产物 bytes\")?;\n        if input.metadata().map_err(|e| e.to_string())?.len() != expected {\n            return Err(format!(\"产物 `{rel}` 长度与记录不符\"));\n        }\n        let mut hash = Sha256::new();\n        let mut bytes = 0u64;\n        let mut buf = [0u8; 65_536];\n        loop {\n            let count = input.read(\u0026mut buf).map_err(|e| e.to_string())?;\n            if count == 0 {\n                break;\n            }\n            bytes += count as u64;\n            if bytes \u003e expected {\n                return Err(format!(\"产物 `{rel}` 在读取过程中变大\"));\n            }\n            hash.update(\u0026buf[..count]);\n        }\n        if bytes != expected\n            || input.metadata().map_err(|e| e.to_string())?.len() != bytes\n            || item[\"digest\"].as_str() != Some(finish_digest(hash).as_str())\n        {\n            return Err(format!(\"产物 `{rel}` 摘要校验不通过\"));\n        }\n    }\n    Ok(())\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/vault_hub/artifacts/docs/room.md",
            "text": "# 文件产物库（R3b）\n\n如果某个工具跑完后生成了 PDF 报价单、表格或图片，它会在返回里附上 `relay_artifacts` 清单，由这间房把文件安全搬进本次运行的保险库。\n\n```\n步骤返回清单 ─▶ 核验路径无越界(B4) ─▶ 流式复制(≤16MiB/文件, ≤64MiB/轮) ─▶ 同步算 SHA-256 ─▶ 写入台账\n```\n\n搬运过程不认软链接，只认普通文件，而且每搬一块都会检查取消开关；搬完之后记录精确字节数和 SHA-256 指纹。\n\n以后谁来查这笔历史运行，都会照着指纹把每个文件重新扫一遍，确保交付物和当时一模一样。\n"
          }
        ]
      }
    },
    {
      "id": "R3a",
      "name": "运行记录库",
      "status": "已填示例",
      "summary": "管理每轮运行专属目录：先预订再发布；发布前先抢 CommitFence 提交栅栏再写临时文件（修复原版 F1），最后无覆盖原子落盘并支持全量复验读回。",
      "inputs": [
        "卡带 JSON、运行报告、CommitFence 提交栅栏"
      ],
      "outputs": [
        "原子落盘的 record.json（带 record_path）",
        "历史记录重放与 relay_run_read 验真结果"
      ],
      "connections": [
        {
          "to": "R3b",
          "kind": "call",
          "what": "读回历史记录时逐个文件重算 SHA-256 核验产物完整性",
          "when": "启动加载、replay 或 read 历史记录时"
        },
        {
          "to": "C1",
          "kind": "call",
          "what": "复验记录目录里封存的 card.json 并核对类型与摘要",
          "when": "打开记录库或读取单条历史记录时"
        },
        {
          "to": "B3",
          "kind": "data",
          "what": "严格解析最大 1MiB 的 record.json 并计算规范摘要",
          "when": "读写运行记录时"
        },
        {
          "to": "B4",
          "kind": "data",
          "what": "执行新文件落盘刷盘、目录同步与请求号校验",
          "when": "预订、写入临时文件与目录刷盘时"
        },
        {
          "to": "B5",
          "kind": "data",
          "what": "记录预订、原子发布成功、提交前取消或存储故障事件",
          "when": "开启轨迹录制时"
        }
      ],
      "sources": [],
      "division": {
        "为什么要单独拆一间": "原子提交、提交栅栏（CommitFence）、崩溃回滚投毒与读回完整性校验是最容易藏并发坑的地方，单独成房才能把状态机写得清清楚楚。",
        "这间房负责什么": "open 恢复索引、reserve 预订目录、先占 CommitFence 再写 `record.tmp` 并无覆盖原子落盘 `record.json`、replay/read 完整验真。",
        "相邻房间负责什么": "R2 在启动和收尾时调用这里，R3b 协助复验记录里登记的文件产物。"
      },
      "path": "runtime/vault_hub/records",
      "metadata_path": "runtime/vault_hub/records/ports/room.json",
      "root_path": "runtime",
      "parent_room_id": "R3",
      "files": {
        "connections": [
          {
            "name": "entry.rs",
            "path": "runtime/vault_hub/records/ports/entry.rs",
            "text": "//! R3a 运行记录库 · 连接入口：组合严格 JSON、安全文件原语、卡带校验、文件产物库与轨迹记录。\n\n#[path = \"../code/impl.rs\"]\nmod actual;\n\nuse crate::{\n    artifacts_vault, card_rules, safe_fs, strict_json,\n    telemetry::TraceCollector,\n};\nuse cap_std::fs::Dir;\nuse serde_json::{Value, json};\nuse std::{collections::BTreeMap, path::Path, sync::Arc};\n\npub use actual::{CommitFence, MAX_RECORD_BYTES, MAX_SLOTS, PublishFailure};\n\nconst CODE_PATH: \u0026str = \"runtime/vault_hub/records/code/impl.rs\";\n\npub struct RecordStore {\n    core: actual::RecordStoreCore,\n}\n\nfn check_value_bounds(value: \u0026Value) -\u003e Result\u003cusize, String\u003e {\n    fn walk(v: \u0026Value, depth: usize) -\u003e Result\u003c(), String\u003e {\n        match v {\n            Value::Number(n) =\u003e {\n                let f = n.as_f64().ok_or(\"非法数值\")?;\n                if !f.is_finite() || f.abs() \u003e strict_json::MAX_SAFE_NUMBER_F64 {\n                    return Err(\"数值超出安全上限\".into());\n                }\n            }\n            Value::Array(a) =\u003e {\n                if depth \u003e= 32 {\n                    return Err(\"数组嵌套超限\".into());\n                }\n                for item in a {\n                    walk(item, depth + 1)?;\n                }\n            }\n            Value::Object(m) =\u003e {\n                if depth \u003e= 32 {\n                    return Err(\"对象嵌套超限\".into());\n                }\n                for item in m.values() {\n                    walk(item, depth + 1)?;\n                }\n            }\n            _ =\u003e {}\n        }\n        Ok(())\n    }\n    walk(value, 0)?;\n    let len = serde_json::to_vec(value).map_err(|e| e.to_string())?.len();\n    if len \u003e strict_json::MAX_CARD_BYTES {\n        return Err(\"单值序列化超过 256 KiB\".into());\n    }\n    Ok(len)\n}\n\nmacro_rules! with_deps {\n    ($deps:ident, $body:expr) =\u003e {{\n        let parse_record = |raw: \u0026[u8]| strict_json::parse_strict(raw, MAX_RECORD_BYTES, 40).map_err(|e| e.detail);\n        let canonical = |v: \u0026Value| strict_json::canonical_digest(v).map_err(|e| e.detail);\n        let check_exact = |v: \u0026Value, req: \u0026[\u0026str], opt: \u0026[\u0026str]| strict_json::check_exact_fields(v, req, opt).map(|_| ());\n        let $deps = actual::RecordDeps {\n            parse_record_json: \u0026parse_record,\n            canonical_digest: \u0026canonical,\n            sha256_hex: \u0026strict_json::sha256_hex,\n            is_hex: \u0026strict_json::is_sha256_hex,\n            is_digest: \u0026strict_json::is_sha256_digest,\n            check_exact: \u0026check_exact,\n            valid_id: \u0026safe_fs::is_valid_request_id,\n            validate_card_bytes: \u0026card_rules::validate_bytes,\n            value_matches: \u0026card_rules::value_matches,\n            check_value_bounds: \u0026check_value_bounds,\n            verify_artifacts: \u0026artifacts_vault::verify,\n            dir_names: \u0026safe_fs::dir_entry_names,\n            ordinary: \u0026safe_fs::is_ordinary_entry,\n            exists: \u0026safe_fs::entry_exists,\n            write_new_synced: \u0026safe_fs::write_new_synced_in_dir,\n            sync_dir: \u0026safe_fs::sync_dir,\n        };\n        $body\n    }};\n}\n\nimpl RecordStore {\n    pub fn open(path: \u0026Path) -\u003e Result\u003cSelf, String\u003e {\n        with_deps!(deps, actual::RecordStoreCore::open(path, \u0026deps).map(|core| Self { core }))\n    }\n\n    pub fn open_rolling(path: \u0026Path, max_slots: usize) -\u003e Result\u003cSelf, String\u003e {\n        with_deps!(\n            deps,\n            actual::RecordStoreCore::open_rolling(path, max_slots, \u0026deps).map(|core| Self { core })\n        )\n    }\n\n    pub fn reports(\u0026self) -\u003e BTreeMap\u003cString, Value\u003e {\n        self.core.reports()\n    }\n\n    pub fn ordered_ids(\u0026self) -\u003e Vec\u003cString\u003e {\n        self.core.ordered_ids()\n    }\n\n    pub fn run_dir(\u0026self, id: \u0026str) -\u003e Result\u003cArc\u003cDir\u003e, String\u003e {\n        with_deps!(deps, self.core.run_dir(id, \u0026deps))\n    }\n\n    pub fn reserve(\u0026self, card: \u0026Value, report: \u0026Value, trace: Option\u003c\u0026TraceCollector\u003e) -\u003e Result\u003c(), String\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R3a\", CODE_PATH, json!({\"action\": \"reserve\", \"request_id\": report[\"request_id\"]}));\n        }\n        let res = with_deps!(deps, self.core.reserve(card, report, \u0026deps));\n        if let Some(t) = trace {\n            match \u0026res {\n                Ok(()) =\u003e t.exit(\"R3a\", CODE_PATH, json!({\"reserved\": true})),\n                Err(e) =\u003e t.fail(\"R3a\", CODE_PATH, \"R3a\", \"run.storage\", e),\n            }\n        }\n        res\n    }\n\n    pub fn replay(\u0026self, id: \u0026str) -\u003e Result\u003cValue, String\u003e {\n        with_deps!(deps, self.core.replay(id, \u0026deps))\n    }\n\n    pub fn read(\u0026self, id: \u0026str, live: Option\u003cValue\u003e) -\u003e Value {\n        with_deps!(deps, self.core.read(id, live, \u0026deps))\n    }\n\n    pub fn publish(\n        \u0026self,\n        card: \u0026Value,\n        report: \u0026mut Value,\n        cancel: \u0026CommitFence,\n        trace: Option\u003c\u0026TraceCollector\u003e,\n    ) -\u003e Result\u003c(), PublishFailure\u003e {\n        if let Some(t) = trace {\n            t.enter(\"R3a\", CODE_PATH, json!({\"action\": \"publish\", \"request_id\": report[\"request_id\"], \"status\": report[\"status\"]}));\n        }\n        let res = with_deps!(deps, self.core.publish(card, report, cancel, \u0026deps));\n        if let Some(t) = trace {\n            match \u0026res {\n                Ok(()) =\u003e t.exit(\"R3a\", CODE_PATH, json!({\"published\": true, \"record_path\": report[\"record_path\"]})),\n                Err(PublishFailure::CancelledBeforeCommit) =\u003e {\n                    t.exit(\"R3a\", CODE_PATH, json!({\"published\": false, \"reason\": \"cancelled_before_commit\"}));\n                }\n                Err(PublishFailure::Storage(msg)) =\u003e {\n                    t.fail(\"R3a\", CODE_PATH, \"R3a\", \"run.storage\", msg);\n                }\n            }\n        }\n        res\n    }\n\n    pub fn rollback(\u0026self, id: \u0026str, dir: \u0026Dir) -\u003e Result\u003c(), String\u003e {\n        self.core.rollback(id, dir)\n    }\n}\n"
          },
          {
            "name": "room.json",
            "path": "runtime/vault_hub/records/ports/room.json",
            "text": "{\n  \"id\": \"R3a\",\n  \"name\": \"运行记录库\",\n  \"status\": \"已填示例\",\n  \"summary\": \"管理每轮运行专属目录：先预订再发布；发布前先抢 CommitFence 提交栅栏再写临时文件（修复原版 F1），最后无覆盖原子落盘并支持全量复验读回。\",\n  \"inputs\": [\n    \"卡带 JSON、运行报告、CommitFence 提交栅栏\"\n  ],\n  \"outputs\": [\n    \"原子落盘的 record.json（带 record_path）\",\n    \"历史记录重放与 relay_run_read 验真结果\"\n  ],\n  \"connections\": [\n    {\n      \"to\": \"R3b\",\n      \"kind\": \"call\",\n      \"what\": \"读回历史记录时逐个文件重算 SHA-256 核验产物完整性\",\n      \"when\": \"启动加载、replay 或 read 历史记录时\"\n    },\n    {\n      \"to\": \"C1\",\n      \"kind\": \"call\",\n      \"what\": \"复验记录目录里封存的 card.json 并核对类型与摘要\",\n      \"when\": \"打开记录库或读取单条历史记录时\"\n    },\n    {\n      \"to\": \"B3\",\n      \"kind\": \"data\",\n      \"what\": \"严格解析最大 1MiB 的 record.json 并计算规范摘要\",\n      \"when\": \"读写运行记录时\"\n    },\n    {\n      \"to\": \"B4\",\n      \"kind\": \"data\",\n      \"what\": \"执行新文件落盘刷盘、目录同步与请求号校验\",\n      \"when\": \"预订、写入临时文件与目录刷盘时\"\n    },\n    {\n      \"to\": \"B5\",\n      \"kind\": \"data\",\n      \"what\": \"记录预订、原子发布成功、提交前取消或存储故障事件\",\n      \"when\": \"开启轨迹录制时\"\n    }\n  ],\n  \"division\": {\n    \"为什么要单独拆一间\": \"原子提交、提交栅栏（CommitFence）、崩溃回滚投毒与读回完整性校验是最容易藏并发坑的地方，单独成房才能把状态机写得清清楚楚。\",\n    \"这间房负责什么\": \"open 恢复索引、reserve 预订目录、先占 CommitFence 再写 `record.tmp` 并无覆盖原子落盘 `record.json`、replay/read 完整验真。\",\n    \"相邻房间负责什么\": \"R2 在启动和收尾时调用这里，R3b 协助复验记录里登记的文件产物。\"\n  }\n}\n"
          }
        ],
        "code": [
          {
            "name": "impl.rs",
            "path": "runtime/vault_hub/records/code/impl.rs",
            "text": "//! R3a 运行记录库：OS 排他锁、执行前落 intent.json、先抢 CommitFence 再原子落盘 record.json（修补原 F1 竞争缺口）、读回全量复验。\n\nuse cap_std::{ambient_authority, fs::{Dir, OpenOptions}};\nuse serde_json::{Value, json};\nuse std::{\n    collections::{BTreeMap, BTreeSet, VecDeque},\n    fs::File,\n    io::{Read, Write},\n    path::Path,\n    sync::{\n        Arc, Mutex,\n        atomic::{AtomicU8, AtomicU64, Ordering},\n    },\n    time::UNIX_EPOCH,\n};\n\npub const MAX_RECORD_BYTES: usize = 4_194_304;\npub const MAX_SLOTS: usize = 32;\n\n/// 取消与持久化提交之间的原子线性化栅栏。\n/// 0=空闲, 1=已取消, 2=提交中, 3=已提交, 4=提交失败\n#[derive(Default)]\npub struct CommitFence(AtomicU8);\n\nimpl CommitFence {\n    /// true 表示成功阻止了提交；false 表示提交已经获胜。\n    pub fn cancel(\u0026self) -\u003e bool {\n        loop {\n            match self.0.load(Ordering::Acquire) {\n                0 =\u003e {\n                    if self.0.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok() {\n                        return true;\n                    }\n                }\n                1 | 4 =\u003e return true,\n                _ =\u003e return false,\n            }\n        }\n    }\n\n    pub fn committing(\u0026self) -\u003e bool { self.0.load(Ordering::Acquire) == 2 }\n    pub fn committed(\u0026self) -\u003e bool { self.0.load(Ordering::Acquire) == 3 }\n    pub fn is_cancelled(\u0026self) -\u003e bool { self.0.load(Ordering::Acquire) == 1 }\n\n    pub fn begin(\u0026self) -\u003e Result\u003c(), \u0026'static str\u003e {\n        self.0\n            .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)\n            .map(|_| ())\n            .map_err(|_| \"cancelled_before_commit\")\n    }\n\n    pub fn mark_committed(\u0026self) {\n        self.0.store(3, Ordering::Release);\n    }\n\n    pub fn mark_failed(\u0026self) {\n        let _ = self.0.compare_exchange(2, 4, Ordering::AcqRel, Ordering::Acquire);\n    }\n}\n\n#[derive(Debug, Clone)]\npub enum PublishFailure {\n    CancelledBeforeCommit,\n    Storage(String),\n}\n\n#[derive(Clone)]\nstruct Entry {\n    intent: Value,\n    report: Value,\n    published: bool,\n    interrupted: bool,\n    poisoned: bool,\n}\n\npub struct RecordDeps\u003c'a\u003e {\n    pub parse_record_json: \u0026'a dyn Fn(\u0026[u8]) -\u003e Result\u003cValue, String\u003e,\n    pub canonical_digest: \u0026'a dyn Fn(\u0026Value) -\u003e Result\u003cString, String\u003e,\n    pub sha256_hex: \u0026'a dyn Fn(\u0026[u8]) -\u003e String,\n    pub is_hex: \u0026'a dyn Fn(\u0026str) -\u003e bool,\n    pub is_digest: \u0026'a dyn Fn(\u0026Value) -\u003e bool,\n    pub check_exact: \u0026'a dyn Fn(\u0026Value, \u0026[\u0026str], \u0026[\u0026str]) -\u003e Result\u003c(), String\u003e,\n    pub valid_id: \u0026'a dyn Fn(\u0026str) -\u003e bool,\n    pub validate_card_bytes: \u0026'a dyn Fn(\u0026[u8]) -\u003e Value,\n    pub value_matches: \u0026'a dyn Fn(\u0026Value, \u0026Value) -\u003e bool,\n    pub check_value_bounds: \u0026'a dyn Fn(\u0026Value) -\u003e Result\u003cusize, String\u003e,\n    pub verify_artifacts: \u0026'a dyn Fn(\u0026Dir, \u0026[Value]) -\u003e Result\u003c(), String\u003e,\n    pub dir_names: \u0026'a dyn Fn(\u0026Dir) -\u003e Result\u003cVec\u003cString\u003e, String\u003e,\n    pub ordinary: \u0026'a dyn Fn(\u0026Dir, \u0026str, bool) -\u003e Result\u003c(), String\u003e,\n    pub exists: \u0026'a dyn Fn(\u0026Dir, \u0026str) -\u003e Result\u003cbool, String\u003e,\n    pub write_new_synced: \u0026'a dyn Fn(\u0026Dir, \u0026str, \u0026[u8]) -\u003e Result\u003c(), String\u003e,\n    pub sync_dir: \u0026'a dyn Fn(\u0026Dir) -\u003e Result\u003c(), String\u003e,\n}\n\nstruct StoreEntries {\n    map: BTreeMap\u003cString, Entry\u003e,\n    order: VecDeque\u003cString\u003e,\n}\n\npub struct RecordStoreCore {\n    root: Dir,\n    _lock: File,\n    runs: Dir,\n    rolling_limit: Option\u003cusize\u003e,\n    entries: Mutex\u003cStoreEntries\u003e,\n}\n\nconst ROLLING_ORDER_FILE: \u0026str = \"rolling_order.json\";\n\nfn is_transient_run_dir(name: \u0026str) -\u003e bool {\n    name.starts_with(\".reserve-\") || name.starts_with(\".evict-\")\n}\n\nfn load_rolling_order(root: \u0026Dir) -\u003e Vec\u003cString\u003e {\n    let Ok(file) = root.open(ROLLING_ORDER_FILE) else {\n        return Vec::new();\n    };\n    let mut raw = Vec::new();\n    if file.take(262_144).read_to_end(\u0026mut raw).is_err() {\n        return Vec::new();\n    }\n    let Ok(val) = serde_json::from_slice::\u003cValue\u003e(\u0026raw) else {\n        return Vec::new();\n    };\n    if val[\"schema\"] != \"relay.rolling-order/1\" {\n        return Vec::new();\n    }\n    val[\"order\"]\n        .as_array()\n        .map(|arr| {\n            arr.iter()\n                .filter_map(|v| v.as_str().map(str::to_owned))\n                .collect()\n        })\n        .unwrap_or_default()\n}\n\nfn save_rolling_order(root: \u0026Dir, order: \u0026VecDeque\u003cString\u003e) {\n    static ORDER_SEQ: AtomicU64 = AtomicU64::new(1);\n    let body = json!({\n        \"schema\": \"relay.rolling-order/1\",\n        \"order\": order.iter().cloned().collect::\u003cVec\u003c_\u003e\u003e(),\n    });\n    let Ok(bytes) = serde_json::to_vec(\u0026body) else {\n        return;\n    };\n    let tmp = format!(\n        \".rolling_order.tmp-{}-{}\",\n        std::process::id(),\n        ORDER_SEQ.fetch_add(1, Ordering::Relaxed)\n    );\n    let write_ok = (|| -\u003e std::io::Result\u003c()\u003e {\n        let mut opts = OpenOptions::new();\n        opts.write(true).create_new(true);\n        let mut f = root.open_with(\u0026tmp, \u0026opts)?;\n        f.write_all(\u0026bytes)?;\n        f.sync_all()?;\n        drop(f);\n        if root.rename(\u0026tmp, root, ROLLING_ORDER_FILE).is_err() {\n            let _ = root.remove_file(ROLLING_ORDER_FILE);\n            root.rename(\u0026tmp, root, ROLLING_ORDER_FILE)?;\n        }\n        Ok(())\n    })();\n    if write_ok.is_err() {\n        let _ = root.remove_file(\u0026tmp);\n    }\n}\n\nfn sweep_transient_dirs(runs: \u0026Dir, deps: \u0026RecordDeps\u003c'_\u003e, include_evict: bool) {\n    if let Ok(names) = (deps.dir_names)(runs) {\n        for name in names {\n            let should_sweep = name.starts_with(\".reserve-\")\n                || (include_evict \u0026\u0026 name.starts_with(\".evict-\"));\n            if should_sweep {\n                let _ = runs.remove_dir_all(\u0026name);\n            }\n        }\n    }\n}\n\nfn load_json(dir: \u0026Dir, name: \u0026str, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cValue, String\u003e {\n    (deps.ordinary)(dir, name, false)?;\n    let file = dir.open(name).map_err(|e| format!(\"打开 `{name}` 失败：{e}\"))?;\n    if !file.metadata().map_err(|e| e.to_string())?.is_file() {\n        return Err(format!(\"`{name}` 不是普通文件\"));\n    }\n    let mut bytes = Vec::new();\n    file.take((MAX_RECORD_BYTES + 1) as u64)\n        .read_to_end(\u0026mut bytes)\n        .map_err(|e| format!(\"读取 `{name}` 失败：{e}\"))?;\n    (deps.parse_record_json)(\u0026bytes)\n}\n\nfn make_envelope(schema: \u0026str, payload: Value, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cValue, String\u003e {\n    Ok(json!({\n        \"schema\": schema,\n        \"digest\": (deps.canonical_digest)(\u0026payload)?,\n        \"payload\": payload\n    }))\n}\n\nfn unwrap_envelope(value: Value, schema: \u0026str, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cValue, String\u003e {\n    (deps.check_exact)(\u0026value, \u0026[\"schema\", \"payload\", \"digest\"], \u0026[])?;\n    if value[\"schema\"] != schema\n        || !(deps.is_digest)(\u0026value[\"digest\"])\n        || value[\"digest\"] != (deps.canonical_digest)(\u0026value[\"payload\"])?\n    {\n        return Err(format!(\"信封 `{schema}` 校验或摘要不匹配\"));\n    }\n    Ok(value[\"payload\"].clone())\n}\n\nfn encode_record(value: \u0026Value, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cVec\u003cu8\u003e, String\u003e {\n    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;\n    (deps.parse_record_json)(\u0026bytes)?;\n    Ok(bytes)\n}\n\nfn check_layout(dir: \u0026Dir, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003c(), String\u003e {\n    for name in (deps.dir_names)(dir)? {\n        match name.as_str() {\n            \"intent.json\" | \"record.json\" | \"record.tmp\" =\u003e (deps.ordinary)(dir, \u0026name, false)?,\n            \"artifacts\" =\u003e {\n                (deps.ordinary)(dir, \u0026name, true)?;\n                let files = dir.open_dir(\u0026name).map_err(|e| e.to_string())?;\n                for file in (deps.dir_names)(\u0026files)? {\n                    let stem = file\n                        .strip_suffix(\".bin\")\n                        .or_else(|| file.strip_suffix(\".tmp\"))\n                        .ok_or_else(|| format!(\"artifacts 目录中存在非法文件 `{file}`\"))?;\n                    if stem.len() != 4\n                        || !stem.bytes().all(|b| b.is_ascii_digit())\n                        || !(1..=16).contains(\u0026stem.parse::\u003cusize\u003e().map_err(|_| \"非法编号\")?)\n                    {\n                        return Err(format!(\"产物文件名编号非法：`{file}`\"));\n                    }\n                    (deps.ordinary)(\u0026files, \u0026file, false)?;\n                }\n            }\n            other =\u003e return Err(format!(\"运行目录中存在未预期文件 `{other}`\")),\n        }\n    }\n    Ok(())\n}\n\nfn validate_intent(intent: \u0026Value, key: \u0026str, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003c(), String\u003e {\n    (deps.check_exact)(intent, \u0026[\"request_id\", \"card_digest\", \"input_digest\", \"card\", \"plan\"], \u0026[])?;\n    if !(deps.is_digest)(\u0026intent[\"input_digest\"]) {\n        return Err(\"intent.input_digest 非法\".into());\n    }\n    let id = intent[\"request_id\"].as_str().ok_or(\"intent.request_id 缺失\")?;\n    let bytes = serde_json::to_vec(\u0026intent[\"card\"]).map_err(|e| e.to_string())?;\n    let validation = (deps.validate_card_bytes)(\u0026bytes);\n    if !(deps.valid_id)(id)\n        || (deps.sha256_hex)(id.as_bytes()) != key\n        || validation[\"valid\"] != true\n        || validation[\"digest\"] != intent[\"card_digest\"]\n        || validation[\"plan\"] != intent[\"plan\"]\n    {\n        return Err(\"intent 内卡带快照、摘要或计划一致性校验失败\".into());\n    }\n    Ok(())\n}\n\nfn interrupted_report(intent: \u0026Value) -\u003e Value {\n    let steps: Vec\u003cValue\u003e = intent[\"plan\"]\n        .as_array()\n        .unwrap()\n        .iter()\n        .map(|id| json!({\"id\": id, \"status\": \"unknown\"}))\n        .collect();\n    json!({\n        \"request_id\": intent[\"request_id\"],\n        \"card_digest\": intent[\"card_digest\"],\n        \"input_digest\": intent[\"input_digest\"],\n        \"status\": \"unknown\",\n        \"artifacts\": [],\n        \"steps\": steps,\n        \"error\": {\n            \"code\": \"run.interrupted\",\n            \"path\": \"$\",\n            \"message\": \"Run was interrupted; effects may have occurred.\"\n        }\n    })\n}\n\nfn validate_report(intent: \u0026Value, report: \u0026Value, terminal: bool, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003c(), String\u003e {\n    (deps.check_exact)(\n        report,\n        \u0026[\"request_id\", \"card_digest\", \"input_digest\", \"status\", \"steps\"],\n        \u0026[\"artifacts\", \"record_path\", \"outputs\", \"error\", \"cleanup_unconfirmed\"],\n    )?;\n    if [\"request_id\", \"card_digest\", \"input_digest\"].iter().any(|k| report[k] != intent[k]) {\n        return Err(\"report 标识与 intent 不一致\".into());\n    }\n    let steps = report[\"steps\"].as_array().ok_or(\"report.steps 不是数组\")?;\n    let plan = intent[\"plan\"].as_array().ok_or(\"intent.plan 不是数组\")?;\n    if steps.len() != plan.len() {\n        return Err(\"report.steps 长度与 plan 不一致\".into());\n    }\n    for (step, id) in steps.iter().zip(plan) {\n        (deps.check_exact)(step, \u0026[\"id\", \"status\"], \u0026[])?;\n        let st = step[\"status\"].as_str();\n        if step[\"id\"] != *id\n            || !matches!(st, Some(\"not_started\" | \"running\" | \"succeeded\" | \"failed\" | \"unknown\"))\n            || (terminal \u0026\u0026 st == Some(\"running\"))\n        {\n            return Err(\"report 步骤状态非法\".into());\n        }\n    }\n    if !terminal {\n        return Ok(());\n    }\n    let files = report[\"artifacts\"].as_array().ok_or(\"终态报告缺少 artifacts 数组\")?;\n    if files.iter().any(|f| {\n        steps\n            .iter()\n            .find(|s| s[\"id\"] == f[\"step_id\"])\n            .is_none_or(|s| !matches!(s[\"status\"].as_str(), Some(\"succeeded\" | \"failed\")))\n    }) {\n        return Err(\"产物引用了未完成或不存在的步骤\".into());\n    }\n    let req_id = intent[\"request_id\"].as_str().ok_or(\"缺少 request_id\")?;\n    let expected_path = format!(\"runs/{}/record.json\", (deps.sha256_hex)(req_id.as_bytes()));\n    if report[\"record_path\"] != expected_path\n        || report.get(\"cleanup_unconfirmed\").is_some_and(|v| !v.is_boolean())\n    {\n        return Err(\"record_path 或 cleanup_unconfirmed 字段非法\".into());\n    }\n    if report[\"status\"] == \"succeeded\" {\n        let outputs = report[\"outputs\"].as_object().ok_or(\"成功报告缺少 outputs\")?;\n        let specs = intent[\"card\"][\"outputs\"].as_object().ok_or(\"卡带 outputs 缺失\")?;\n        if report.get(\"error\").is_some()\n            || report[\"cleanup_unconfirmed\"] == true\n            || steps.iter().any(|s| s[\"status\"] != \"succeeded\")\n            || outputs.len() != specs.len()\n        {\n            return Err(\"成功报告字段与终态约束矛盾\".into());\n        }\n        for (k, spec) in specs {\n            let val = outputs.get(k).ok_or_else(|| format!(\"缺少输出 `{k}`\"))?;\n            if !(deps.value_matches)(val, \u0026spec[\"type\"]) || (deps.check_value_bounds)(val).is_err() {\n                return Err(format!(\"输出 `{k}` 不满足卡带类型或边界要求\"));\n            }\n        }\n    } else {\n        if !matches!(report[\"status\"].as_str(), Some(\"failed\" | \"unknown\" | \"cancelled\"))\n            || report.get(\"outputs\").is_some()\n        {\n            return Err(\"非成功终态报告状态非法或残留 outputs\".into());\n        }\n        (deps.check_exact)(\u0026report[\"error\"], \u0026[\"code\", \"path\", \"message\"], \u0026[])?;\n        let code_ok = report[\"error\"][\"code\"].as_str().is_some_and(|s| s.starts_with(\"run.\") \u0026\u0026 s.len() \u003e 4);\n        let path_ok = report[\"error\"][\"path\"].as_str().is_some_and(|s| s.starts_with('$'));\n        let msg_ok = report[\"error\"][\"message\"].as_str().is_some_and(|s| !s.is_empty());\n        if !code_ok || !path_ok || !msg_ok {\n            return Err(\"错误对象字段格式非法\".into());\n        }\n    }\n    Ok(())\n}\n\npub fn mark_storage_failure(report: \u0026mut Value) {\n    if report.get(\"artifacts\").is_none() {\n        report[\"artifacts\"] = json!([]);\n    }\n    report[\"status\"] = \"failed\".into();\n    report[\"error\"] = json!({\"code\": \"run.storage\", \"path\": \"$\", \"message\": \"Unable to store the run.\"});\n    if let Some(obj) = report.as_object_mut() {\n        obj.remove(\"outputs\");\n        obj.remove(\"record_path\");\n    }\n}\n\nimpl RecordStoreCore {\n    pub fn open(path: \u0026Path, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cSelf, String\u003e {\n        Self::open_with_limit(path, None, deps)\n    }\n\n    pub fn open_rolling(path: \u0026Path, max_slots: usize, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cSelf, String\u003e {\n        Self::open_with_limit(path, Some(max_slots.max(1)), deps)\n    }\n\n    fn open_with_limit(\n        path: \u0026Path,\n        rolling_limit: Option\u003cusize\u003e,\n        deps: \u0026RecordDeps\u003c'_\u003e,\n    ) -\u003e Result\u003cSelf, String\u003e {\n        let is_rolling = rolling_limit.is_some();\n        let is_allowed_root_entry = |name: \u0026str| -\u003e bool {\n            if matches!(name, \"lock\" | \"store.json\" | \"runs\") {\n                return true;\n            }\n            is_rolling \u0026\u0026 (name == ROLLING_ORDER_FILE || name.starts_with(\".rolling_order.tmp-\"))\n        };\n\n        let root = Dir::open_ambient_dir(path, ambient_authority())\n            .map_err(|e| format!(\"无法打开存储根目录：{e}\"))?;\n        let before = (deps.dir_names)(\u0026root)?;\n        if !before.is_empty() \u0026\u0026 before.iter().any(|n| !is_allowed_root_entry(n)) {\n            return Err(\"存储目录既不为空，也不是合法的 relay.store/1 结构\".into());\n        }\n        if !before.is_empty()\n            \u0026\u0026 ![\"lock\", \"store.json\", \"runs\"]\n                .iter()\n                .all(|req| before.iter().any(|n| n == req))\n        {\n            return Err(\"存储目录既不为空，也不是合法的 relay.store/1 结构\".into());\n        }\n        let mut options = OpenOptions::new();\n        options.read(true).write(true).create_new(before.is_empty());\n        #[cfg(windows)]\n        {\n            use cap_std::fs::OpenOptionsExt;\n            options.share_mode(3);\n        }\n        let lock = root\n            .open_with(\"lock\", \u0026options)\n            .map_err(|e| format!(\"打开排他锁文件失败：{e}\"))?\n            .into_std();\n        lock.try_lock().map_err(|_| \"另一个进程已占用该运行记录目录排他锁\")?;\n\n        if before.is_empty() {\n            if (deps.dir_names)(\u0026root)? != [\"lock\"] {\n                return Err(\"初始化空目录时检测到并发写入\".into());\n            }\n            root.create_dir(\"runs\").map_err(|e| format!(\"创建 runs 目录失败：{e}\"))?;\n            (deps.write_new_synced)(\u0026root, \"store.json\", br#\"{\"schema\":\"relay.store/1\"}\"#)?;\n            (deps.sync_dir)(\u0026root)?;\n        }\n\n        if is_rolling {\n            for name in (deps.dir_names)(\u0026root)? {\n                if name.starts_with(\".rolling_order.tmp-\") {\n                    let _ = root.remove_file(\u0026name);\n                }\n            }\n        }\n\n        let after = (deps.dir_names)(\u0026root)?;\n        if after.iter().any(|n| !is_allowed_root_entry(n))\n            || ![\"lock\", \"store.json\", \"runs\"]\n                .iter()\n                .all(|req| after.iter().any(|n| n == req))\n        {\n            return Err(\"存储根目录项不合法\".into());\n        }\n        (deps.ordinary)(\u0026root, \"lock\", false)?;\n        if lock.metadata().map_err(|e| e.to_string())?.len() != 0 {\n            return Err(\"lock 文件必须为空\".into());\n        }\n        (deps.ordinary)(\u0026root, \"runs\", true)?;\n        if load_json(\u0026root, \"store.json\", deps)? != json!({\"schema\": \"relay.store/1\"}) {\n            return Err(\"store.json 版本标识不匹配\".into());\n        }\n\n        let runs = root.open_dir(\"runs\").map_err(|e| e.to_string())?;\n        let raw_keys = (deps.dir_names)(\u0026runs)?;\n        let mut keys = Vec::new();\n        for key in raw_keys {\n            // 仅自动清理未原子发布完成的 .reserve-* 暂存目录，以及滚动模式下待删除的 .evict-* 目录。\n            // 若某个 .evict-* 仍被外部句柄占用，忽略清理失败，绝不阻塞 open()。\n            if key.starts_with(\".reserve-\") || (is_rolling \u0026\u0026 key.starts_with(\".evict-\")) {\n                let _ = runs.remove_dir_all(\u0026key);\n                continue;\n            }\n            keys.push(key);\n        }\n        let slot_cap = rolling_limit.unwrap_or(MAX_SLOTS);\n        if keys.len() \u003e slot_cap {\n            return Err(format!(\"已保存运行记录超过 {slot_cap} 槽上限\"));\n        }\n        let mut map = BTreeMap::new();\n        let mut fallback_mtimes: BTreeMap\u003cString, u128\u003e = BTreeMap::new();\n        for key in keys {\n            if !(deps.is_hex)(\u0026key) {\n                return Err(format!(\"非法运行子目录名 `{key}`\"));\n            }\n            (deps.ordinary)(\u0026runs, \u0026key, true)?;\n            let dir = runs.open_dir(\u0026key).map_err(|e| e.to_string())?;\n            check_layout(\u0026dir, deps)?;\n            let intent_mtime = dir\n                .metadata(\"intent.json\")\n                .ok()\n                .and_then(|m| m.modified().ok())\n                .and_then(|t| t.into_std().duration_since(UNIX_EPOCH).ok())\n                .map(|d| d.as_nanos())\n                .unwrap_or(0);\n            let intent = unwrap_envelope(load_json(\u0026dir, \"intent.json\", deps)?, \"relay.intent/1\", deps)?;\n            validate_intent(\u0026intent, \u0026key, deps)?;\n            let mut entry = Entry {\n                report: interrupted_report(\u0026intent),\n                intent,\n                published: false,\n                interrupted: true,\n                poisoned: false,\n            };\n            if (deps.exists)(\u0026dir, \"record.json\")? {\n                entry.report = Self::read_terminal(\u0026dir, \u0026entry.intent, deps)?[\"payload\"][\"result\"].clone();\n                entry.published = true;\n                entry.interrupted = false;\n                // 若上次在 hard_link 后、remove_file 前崩溃，此处自动清扫残留的 record.tmp。\n                if (deps.exists)(\u0026dir, \"record.tmp\")? {\n                    let _ = dir.remove_file(\"record.tmp\");\n                }\n            }\n            let req_id = entry.intent[\"request_id\"].as_str().ok_or(\"缺少 request_id\")?.to_owned();\n            fallback_mtimes.insert(req_id.clone(), intent_mtime);\n            map.insert(req_id, entry);\n        }\n\n        // 重建跨重启严格保序的 FIFO 淘汰队列：优先按 rolling_order.json，缺失尾项按 intent 修改时间兜底。\n        let mut order = VecDeque::new();\n        let mut seen = BTreeSet::new();\n        if is_rolling {\n            for id in load_rolling_order(\u0026root) {\n                if map.contains_key(\u0026id) \u0026\u0026 seen.insert(id.clone()) {\n                    order.push_back(id);\n                }\n            }\n        }\n        let mut remaining: Vec\u003c(u128, String)\u003e = map\n            .keys()\n            .filter(|id| !seen.contains(*id))\n            .map(|id| (*fallback_mtimes.get(id).unwrap_or(\u00260), id.clone()))\n            .collect();\n        remaining.sort();\n        for (_, id) in remaining {\n            order.push_back(id);\n        }\n        if is_rolling {\n            save_rolling_order(\u0026root, \u0026order);\n        }\n\n        Ok(Self {\n            root,\n            _lock: lock,\n            runs,\n            rolling_limit,\n            entries: Mutex::new(StoreEntries { map, order }),\n        })\n    }\n\n    fn read_terminal(dir: \u0026Dir, intent: \u0026Value, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cValue, String\u003e {\n        let record = load_json(dir, \"record.json\", deps)?;\n        let body = unwrap_envelope(record.clone(), \"relay.record/1\", deps)?;\n        (deps.check_exact)(\u0026body, \u0026[\"card\", \"result\"], \u0026[])?;\n        if body[\"card\"] != intent[\"card\"] {\n            return Err(\"record 中的卡带快照与 intent 不一致\".into());\n        }\n        validate_report(intent, \u0026body[\"result\"], true, deps)?;\n        let artifacts = body[\"result\"][\"artifacts\"].as_array().ok_or(\"缺少 artifacts\")?;\n        (deps.verify_artifacts)(dir, artifacts)?;\n        Ok(record)\n    }\n\n    pub fn reports(\u0026self) -\u003e BTreeMap\u003cString, Value\u003e {\n        self.entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .map\n            .iter()\n            .map(|(id, e)| (id.clone(), e.report.clone()))\n            .collect()\n    }\n\n    pub fn ordered_ids(\u0026self) -\u003e Vec\u003cString\u003e {\n        self.entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .order\n            .iter()\n            .cloned()\n            .collect()\n    }\n\n    pub fn run_dir(\u0026self, id: \u0026str, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cArc\u003cDir\u003e, String\u003e {\n        if !(deps.valid_id)(id) {\n            return Err(\"非法 request_id\".into());\n        }\n        let key = (deps.sha256_hex)(id.as_bytes());\n        (deps.ordinary)(\u0026self.runs, \u0026key, true)?;\n        self.runs.open_dir(key).map(Arc::new).map_err(|e| e.to_string())\n    }\n\n    pub fn reserve(\u0026self, card: \u0026Value, report: \u0026Value, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003c(), String\u003e {\n        static RESERVE_SEQ: AtomicU64 = AtomicU64::new(1);\n        static EVICT_SEQ: AtomicU64 = AtomicU64::new(1);\n\n        let id = report[\"request_id\"].as_str().ok_or(\"缺少 request_id\")?;\n        let plan: Vec\u003cValue\u003e = report[\"steps\"]\n            .as_array()\n            .ok_or(\"缺少 steps\")?\n            .iter()\n            .map(|s| s[\"id\"].clone())\n            .collect();\n        let intent = json!({\n            \"request_id\": id,\n            \"card_digest\": report[\"card_digest\"],\n            \"input_digest\": report[\"input_digest\"],\n            \"card\": card,\n            \"plan\": plan\n        });\n        let key = (deps.sha256_hex)(id.as_bytes());\n        validate_intent(\u0026intent, \u0026key, deps)?;\n        validate_report(\u0026intent, report, false, deps)?;\n        let bytes = encode_record(\u0026make_envelope(\"relay.intent/1\", intent.clone(), deps)?, deps)?;\n\n        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());\n        if entries.map.contains_key(id) {\n            return Err(\"槽位已满或 request_id 已被占用\".into());\n        }\n\n        // 若启用滚动淘汰模式：\n        // 1) 先顺手清理此前未能删掉的 .evict-* 残余目录（外部锁释放后自动回收）；\n        // 2) 淘汰旧槽位时绝不直接 remove_dir_all 原目录，而是先原子 rename 成 .evict-*；\n        //    若 rename 因外部文件锁失败，则保留原槽位完整不动，跳过尝试下一个最早已终结槽位，\n        //    绝不制造“半删坏目录”导致下次 open() 失败。\n        if let Some(limit) = self.rolling_limit {\n            sweep_transient_dirs(\u0026self.runs, deps, true);\n            let mut evicted_any = false;\n            let mut skip_locked = BTreeSet::new();\n            while entries.map.len() \u003e= limit {\n                // 仅允许淘汰已终结槽位：已发布（published）或重开读回的崩溃中断槽位（interrupted）；\n                // 本进程内刚预留、仍在途的槽位（!published \u0026\u0026 !interrupted）绝不淘汰。\n                let candidate_pos = entries.order.iter().position(|old_id| {\n                    !skip_locked.contains(old_id)\n                        \u0026\u0026 entries\n                            .map\n                            .get(old_id)\n                            .is_some_and(|e| e.published || e.interrupted)\n                });\n                let Some(pos) = candidate_pos else {\n                    break;\n                };\n                let old_id = entries.order[pos].clone();\n                let old_key = (deps.sha256_hex)(old_id.as_bytes());\n                let evict_name = format!(\n                    \".evict-{}-{}\",\n                    std::process::id(),\n                    EVICT_SEQ.fetch_add(1, Ordering::Relaxed)\n                );\n                match self.runs.rename(\u0026old_key, \u0026self.runs, \u0026evict_name) {\n                    Ok(()) =\u003e {\n                        entries.order.remove(pos);\n                        entries.map.remove(\u0026old_id);\n                        evicted_any = true;\n                        let _ = self.runs.remove_dir_all(\u0026evict_name);\n                    }\n                    Err(_) =\u003e {\n                        // Windows 上被外部句柄锁定导致 rename 失败：原目录一字节未动，标记跳过并尝试下一旧槽。\n                        skip_locked.insert(old_id);\n                    }\n                }\n            }\n            if evicted_any {\n                save_rolling_order(\u0026self.root, \u0026entries.order);\n            }\n        }\n\n        let slot_cap = self.rolling_limit.unwrap_or(MAX_SLOTS);\n        let committed_dirs = (deps.dir_names)(\u0026self.runs)?\n            .into_iter()\n            .filter(|n| !is_transient_run_dir(n))\n            .count();\n        if entries.map.len() \u003e= slot_cap || committed_dirs \u003e= slot_cap {\n            return Err(\"槽位已满或旧槽位被外部占用无法淘汰\".into());\n        }\n        if (deps.exists)(\u0026self.runs, \u0026key)? {\n            return Err(\"目标运行槽目录已存在\".into());\n        }\n\n        // 原子预留：先在 .reserve-* 暂存目录写完并同步 intent.json，再一步 rename 为正式槽位。\n        let seq = RESERVE_SEQ.fetch_add(1, Ordering::Relaxed);\n        let stage_name = format!(\".reserve-{}-{seq}\", std::process::id());\n        let _ = self.runs.remove_dir_all(\u0026stage_name);\n        self.runs\n            .create_dir(\u0026stage_name)\n            .map_err(|e| format!(\"创建预留暂存目录失败：{e}\"))?;\n        let stage_rename = (|| -\u003e Result\u003c(), String\u003e {\n            let stage_dir = self\n                .runs\n                .open_dir(\u0026stage_name)\n                .map_err(|e| format!(\"打开预留暂存目录失败：{e}\"))?;\n            (deps.write_new_synced)(\u0026stage_dir, \"intent.json\", \u0026bytes)?;\n            (deps.sync_dir)(\u0026stage_dir)?;\n            drop(stage_dir);\n            self.runs\n                .rename(\u0026stage_name, \u0026self.runs, \u0026key)\n                .map_err(|e| format!(\"原子发布运行槽目录失败：{e}\"))?;\n            Ok(())\n        })();\n        if let Err(err) = stage_rename {\n            let _ = self.runs.remove_dir_all(\u0026stage_name);\n            return Err(err);\n        }\n\n        // 一旦 rename 已经把正式目录落盘，必须同步登记到内存，避免 sync_dir 失败导致磁盘与内存分裂。\n        entries.order.push_back(id.into());\n        entries.map.insert(\n            id.into(),\n            Entry {\n                intent,\n                report: report.clone(),\n                published: false,\n                interrupted: false,\n                poisoned: false,\n            },\n        );\n        if self.rolling_limit.is_some() {\n            save_rolling_order(\u0026self.root, \u0026entries.order);\n        }\n        if let Err(err) = (deps.sync_dir)(\u0026self.runs) {\n            eprintln!(\"records.reserve_sync_dir_warning({id}): {err}\");\n        }\n        Ok(())\n    }\n\n    fn verify_current(\u0026self, id: \u0026str, entry: \u0026Entry, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cOption\u003cValue\u003e, String\u003e {\n        if entry.poisoned {\n            return Err(\"该运行槽因回滚失败已标记为 poisoned\".into());\n        }\n        let dir = self.run_dir(id, deps)?;\n        check_layout(\u0026dir, deps)?;\n        let intent = unwrap_envelope(load_json(\u0026dir, \"intent.json\", deps)?, \"relay.intent/1\", deps)?;\n        if intent != entry.intent {\n            return Err(\"磁盘 intent 与内存记录不一致\".into());\n        }\n        if (deps.exists)(\u0026dir, \"record.json\")? {\n            return Self::read_terminal(\u0026dir, \u0026intent, deps).map(Some);\n        }\n        if entry.published {\n            return Err(\"已发布记录在磁盘上丢失\".into());\n        }\n        if let Some(files) = entry.report.get(\"artifacts\") {\n            let list = files.as_array().ok_or(\"artifacts 不是数组\")?;\n            (deps.verify_artifacts)(\u0026dir, list)?;\n        }\n        Ok(None)\n    }\n\n    pub fn replay(\u0026self, id: \u0026str, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Result\u003cValue, String\u003e {\n        let entry = self\n            .entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .map\n            .get(id)\n            .cloned()\n            .ok_or(\"未找到该运行记录\")?;\n        Ok(self\n            .verify_current(id, \u0026entry, deps)?\n            .map(|r| r[\"payload\"][\"result\"].clone())\n            .unwrap_or(entry.report))\n    }\n\n    pub fn read(\u0026self, id: \u0026str, live: Option\u003cValue\u003e, deps: \u0026RecordDeps\u003c'_\u003e) -\u003e Value {\n        let entry = self\n            .entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .map\n            .get(id)\n            .cloned();\n        let outcome: Result\u003cOption\u003cValue\u003e, String\u003e = (|| {\n            let Some(entry) = entry else {\n                let key = (deps.sha256_hex)(id.as_bytes());\n                return if (deps.exists)(\u0026self.runs, \u0026key)? {\n                    Err(\"磁盘存在未登记的运行目录\".into())\n                } else {\n                    Ok(None)\n                };\n            };\n            if let Some(record) = self.verify_current(id, \u0026entry, deps)? {\n                return Ok(Some(json!({\n                    \"record_path\": record[\"payload\"][\"result\"][\"record_path\"],\n                    \"record\": record,\n                    \"integrity\": \"verified\"\n                })));\n            }\n            let (report, integrity) = match live.filter(|r| !entry.interrupted \u0026\u0026 r[\"status\"] == \"running\") {\n                Some(report) =\u003e {\n                    validate_report(\u0026entry.intent, \u0026report, false, deps)?;\n                    (report, \"running\")\n                }\n                None =\u003e (interrupted_report(\u0026entry.intent), \"interrupted\"),\n            };\n            let env = make_envelope(\"relay.record/1\", json!({\"card\": entry.intent[\"card\"], \"result\": report}), deps)?;\n            Ok(Some(json!({\"record\": env, \"integrity\": integrity})))\n        })();\n        match outcome {\n            Ok(Some(v)) =\u003e v,\n            Ok(None) =\u003e json!({\"valid\": false, \"error\": {\"code\": \"record.not_found\", \"path\": \"$\", \"message\": \"Record was not found.\"}}),\n            Err(_) =\u003e json!({\"valid\": false, \"error\": {\"code\": \"record.integrity\", \"path\": \"$\", \"message\": \"Record integrity verification failed.\"}}),\n        }\n    }\n\n    pub fn rollback(\u0026self, id: \u0026str, dir: \u0026Dir) -\u003e Result\u003c(), String\u003e {\n        self.entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .map\n            .get_mut(id)\n            .ok_or(\"缺少槽位\")?\n            .poisoned = true;\n        dir.remove_file(\"record.json\").map_err(|e| format!(\"回滚删除 record.json 失败：{e}\"))?;\n        self.entries\n            .lock()\n            .unwrap_or_else(|e| e.into_inner())\n            .map\n            .get_mut(id)\n            .ok_or(\"缺少槽位\")?\n            .poisoned = false;\n        Ok(())\n    }\n\n    /// 原子发布终态记录：先抢占 CommitFence 栅栏，再写 record.tmp 并 hard_link，彻底消除 F1 竞争窗口。\n    pub fn publish(\n        \u0026self,\n        card: \u0026Value,\n        report: \u0026mut Value,\n        cancel: \u0026CommitFence,\n        deps: \u0026RecordDeps\u003c'_\u003e,\n    ) -\u003e Result\u003c(), PublishFailure\u003e {\n        let id = report[\"request_id\"]\n            .as_str()\n            .ok_or_else(|| PublishFailure::Storage(\"缺少 request_id\".into()))?\n            .to_owned();\n        let outcome: Result\u003c(), PublishFailure\u003e = (|| {\n            let entry = self\n                .entries\n                .lock()\n                .unwrap_or_else(|e| e.into_inner())\n                .map\n                .get(\u0026id)\n                .cloned()\n                .ok_or_else(|| PublishFailure::Storage(\"未找到已预留的 intent\".into()))?;\n            if entry.published\n                || entry.interrupted\n                || card != \u0026entry.intent[\"card\"]\n                || self.verify_current(\u0026id, \u0026entry, deps).map_err(PublishFailure::Storage)?.is_some()\n            {\n                return Err(PublishFailure::Storage(\"记录已发布或现状校验不通过\".into()));\n            }\n            let dir = self.run_dir(\u0026id, deps).map_err(PublishFailure::Storage)?;\n            if report.get(\"artifacts\").is_none() {\n                report[\"artifacts\"] = json!([]);\n            }\n            let key = (deps.sha256_hex)(id.as_bytes());\n            report[\"record_path\"] = format!(\"runs/{key}/record.json\").into();\n\n            let mut record = make_envelope(\"relay.record/1\", json!({\"card\": card, \"result\": report}), deps)\n                .map_err(PublishFailure::Storage)?;\n            let bytes = match encode_record(\u0026record, deps) {\n                Ok(b) =\u003e b,\n                Err(_) =\u003e {\n                    mark_storage_failure(report);\n                    report[\"record_path\"] = format!(\"runs/{key}/record.json\").into();\n                    record = make_envelope(\"relay.record/1\", json!({\"card\": card, \"result\": report}), deps)\n                        .map_err(PublishFailure::Storage)?;\n                    encode_record(\u0026record, deps).map_err(PublishFailure::Storage)?\n                }\n            };\n            validate_report(\u0026entry.intent, report, true, deps).map_err(PublishFailure::Storage)?;\n            let artifacts = report[\"artifacts\"].as_array().ok_or_else(|| PublishFailure::Storage(\"缺少 artifacts\".into()))?;\n            (deps.verify_artifacts)(\u0026dir, artifacts).map_err(PublishFailure::Storage)?;\n\n            // 关键修复（F1）：在落盘任何暂存文件前先通过 CAS 抢占提交权！\n            // 若取消已先胜出，直接干净返回 CancelledBeforeCommit，不留 record.tmp，不误标为 run.storage。\n            if cancel.begin().is_err() {\n                if let Some(obj) = report.as_object_mut() {\n                    obj.remove(\"record_path\");\n                }\n                return Err(PublishFailure::CancelledBeforeCommit);\n            }\n\n            if let Err(e) = (deps.write_new_synced)(\u0026dir, \"record.tmp\", \u0026bytes) {\n                let _ = dir.remove_file(\"record.tmp\");\n                return Err(PublishFailure::Storage(e));\n            }\n            if let Err(e) = (deps.sync_dir)(\u0026dir) {\n                let _ = dir.remove_file(\"record.tmp\");\n                return Err(PublishFailure::Storage(e));\n            }\n            if let Err(e) = dir.hard_link(\"record.tmp\", \u0026dir, \"record.json\") {\n                let _ = dir.remove_file(\"record.tmp\");\n                return Err(PublishFailure::Storage(format!(\"无覆盖发布 record.json 失败：{e}\")));\n            }\n            if let Err(e) = (deps.sync_dir)(\u0026dir) {\n                let _ = self.rollback(\u0026id, \u0026dir);\n                let _ = dir.remove_file(\"record.tmp\");\n                return Err(PublishFailure::Storage(e));\n            }\n            let _ = dir.remove_file(\"record.tmp\");\n            let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());\n            let entry = entries\n                .map\n                .get_mut(\u0026id)\n                .ok_or_else(|| PublishFailure::Storage(\"槽位消失\".into()))?;\n            entry.published = true;\n            entry.report = report.clone();\n            drop(entries);\n            cancel.mark_committed();\n            Ok(())\n        })();\n\n        if let Err(PublishFailure::Storage(_)) = \u0026outcome {\n            cancel.mark_failed();\n            mark_storage_failure(report);\n            if let Some(entry) = self\n                .entries\n                .lock()\n                .unwrap_or_else(|e| e.into_inner())\n                .map\n                .get_mut(\u0026id)\n            {\n                if entry.poisoned {\n                    report[\"status\"] = \"unknown\".into();\n                    report[\"cleanup_unconfirmed\"] = true.into();\n                }\n                entry.report = report.clone();\n            }\n        }\n        outcome\n    }\n}\n"
          }
        ],
        "docs": [
          {
            "name": "room.md",
            "path": "runtime/vault_hub/records/docs/room.md",
            "text": "# 运行记录库（R3a）\n\n这间房负责把每一笔运行单的卡带副本、步骤结果、产物清单和最终输出封存进 `runs/\u003csha256(request_id)\u003e/record.json`：\n\n- **双模式支持**：`RecordStore::open` 严格遵循 `schema/record.md` 的 32 个永久槽位（通过入口导出 `MAX_SLOTS`，不淘汰、防篡改 `fail-closed`），服务单次运行与 MCP `relay_run`；`RecordStore::open_rolling` 面向长期实例独立存证目录（`\u003cruns_root\u003e-instance-records`），每轮真实落盘 `intent.json / record.json` 与产物，并把跨重启 FIFO 顺序原子持久化到 `rolling_order.json`（通过 `ordered_ids()` 暴露），重启后仍严格按时间顺序淘汰最早槽位。\n- **原子预留、锁安全淘汰与崩溃清扫**：`reserve()` 先在 `.reserve-*` 暂存目录写完刷盘再原子 `rename` 成正式槽位，一旦 `rename` 成功必同步登记内存（`sync_dir` 失败仅告警不分裂状态）；滚动淘汰严格区分“重开读回的崩溃中断槽位（`interrupted`）与已发布槽位（`published`）可按 FIFO 淘汰”和“本进程内在途槽位绝不淘汰”，且采用“先原子 `rename` 到 `.evict-*` 再尽力删除”策略，若旧槽位被外部句柄占用无法 `rename` 则完整保留不留半删目录并自动跳过尝试下一个最早槽位，锁释放后下次自动清扫恢复；`open()` 自动清扫 `.reserve-*` / `.evict-*` 孤儿目录及已发布槽位旁残留的 `record.tmp`。\n- **F1 并发栅栏与防锁中毒**：发布前必须抢占 `CommitFence`，所有互斥锁均免于锁中毒 panic。\n"
          }
        ]
      }
    }
  ],
  "rootNotes": [
    {
      "name": "ARCHITECTURE.md",
      "path": "ARCHITECTURE.md",
      "text": "# 为什么分成这些房间\n\n原来的 `CartridgeFlow-Relay` 为了挤进 6000 行代码预算，把大量不同职责压缩进了几个巨型黑盒文件（`run.rs` 820 行、`record.rs` 495 行、`package*.rs` 508 行），内部错误也大量退化成 `Result\u003cT, ()\u003e` 和裸 JSON 打补丁。\n\n这次重构彻底抛弃“代码行数预算”的执念，按**人类与 AI 3 秒认知恢复 + 状态机边界**的 4 条判据来决定一间房该不该拆（只要 4 条全过，哪怕上千行也不强拆；撞中任意 1 条，哪怕两三百行也必须拆）：\n\n1. **15 行认知恢复测试**：看 `src/lib.rs` + 本房 `ports/room.json` + 15 行以内 `docs/room.md`，能否在 3 秒内讲透职责、输入输出与致命雷区。\n2. **单一状态机 / 单一变化原因**：房内只保留 0~1 套状态机；同一结构体或函数缠着 ≥ 2 套独立状态机时拆分。\n3. **真理唯一源**：同一条安全/校验/协议规则全工程只写一次，消除双胞胎副本。\n4. **改坏半径与插拔缝隙**：内部改动不误伤无关业务、新增同级能力可接在门外。\n\n当前工程按上述标准组织为 **3 大模块 / 35 间房**：\n\n## 一、接口与底座（B 族 · 6 间房）\n\n- **B0 接口与底座**：顶层入口汇总。\n- **B1 命令行入口**、**B2 MCP服务端**：薄协议与命令行壳层。\n- **B3 严格JSON与摘要**、**B4 安全路径与系统原语**、**B5 运行事件与轨迹**：全工程公共底座，收口严格 JSON、SHA-256、Windows 设备名/路径防穿越、原子重命名与结构化事件轨迹。\n\n## 二、卡带与创作台（C 族 · 11 间房）\n\n- **C0 卡带与创作台**：创作与卡带总入口。\n- **C1 卡带规则校验**：校验 `relay.card/1` 结构、引用、无环与隐私边界并排出确定执行序。\n- **C2 目录卡带管理**（含 **C2a 整包检查**、**C2b 本机准备**）：负责 `relay.package/1` 目录包完整性核验与本机授权准备。\n- **C3 作者开发台**：纯 Rust 侧作者窗口门禁与请求路由总控，下拆后端编排、独立前端 UI 与外部代理控制三路子房：\n  - **C3a 卡带编排与导出**：草稿实时校验（C1 + 视图合约）与便携目录卡带包导出（C2a 复验）。\n  - **C3b 设计台前端总装**（含 **C3b1 蓝图自由画布**、**C3b2 节点与边界检查器**）：专门承载 Gray2/Gray3 风格作者设计台 Web UI，唯一持有真实 Tauri IPC 桥与草稿模型，把自由画布几何引擎和右侧检查器独立成房，零原型假数据与死代码。\n  - **C3c 设计台透视与代理控制**：解析卡带三档自由度契约（`slots.json`：`locked` / `slot` / `vibe`）、提取源码行号片段（Recipe X-Ray）、强校验写入有界插槽，并暴露面向外部 AI Agent 的低学习成本 6 工具 `author-mcp` 服务与实时 GUI 桥接。\n\n## 三、运行台（R 族 · 18 间房）\n\n- **R0 运行台**：运行总入口。\n- **R1 本机授权与绑定**：加载 `relay.bindings/1` 本机授权与超时边界。\n- **R2 单轮执行引擎**（含 **R2a 准入与幂等**、**R2b 预检与进程监管**、**R2c 按步执行器**、**R2d 取消与有界清理**、**R2e AI节点适配器**）：把原 820 行 `run.rs` 按 5 套独立职责拆清，消除 F1 超时覆写成功结果的竞态，并把 AI 节点接在门外。\n- **R3 持久保险库**（含 **R3a 运行记录库**、**R3b 文件产物库**）：以 OS 排他锁 + `CommitFence` 栅栏 + 单硬链接流式校验守住落盘一致性。\n- **R4 运行实例与管家**（含 **R4a 轻量策略层**、**R4b 实例与独立记忆**、**R4c 触发与恢复调度**、**R4d 实例管家**、**R4e 单次运行会话**）：双桌面宿主与长期实例总控，默认配备物理隔离公开视野的实例管家，并将单次运行槽位/准入/取消/关窗排空状态机拆出至 `R4e` 实现物理隔离。\n- **R5 客户运行台**：终端客户操作台壳层（与内部工程观测面板硬隔离）。\n\n## 四、铁律与结构同步环线（防止退回黑盒）\n\n- **三格铁律**：每间房固定 `ports/ code/ docs/`，`code/impl.rs` 严禁跨房 `use crate::...`，跨房协作一律收口在 `ports/entry.rs`，由 `tools/health_check.py` 自动扫描把关。\n- **Git Hook + 极简 MCP 同步环线**：通过 `tools/sync_loop.py` 与 `tools/loop_mcp.py` 强制约束每次提交：\n  1. 用户运行态（`demo_artifacts/`、`演示产物/`、`local.env`、实例运行数据）与 Git 彻底隔离；\n  2. 改动任意房间的 `code/` 或 `ports/` 时，必须同步修改其 `docs/room.md` 或在提交信息中写明 `\u003c房间ID\u003e: 说明未改理由：\u003c具体原因\u003e`（不留 `wip` 口子）；\n  3. 增删任意房间时必须同步更新本 `ARCHITECTURE.md`；\n  4. 提交前自动刷新 `viewer/project_data.js` 并运行一次增量离线核心测试（`cargo test --offline --locked`），确保任意 Git 版本与回滚点都能直接打开 `index.html` 且测试全绿。\n"
    }
  ],
  "warnings": [],
  "stats": {
    "roots": 3,
    "rooms": 35,
    "files": 145,
    "statuses": {
      "骨架": 0,
      "已填示例": 26,
      "组合": 9
    }
  },
  "demoTraces": {
    "author-agent-xray": {
      "case": "author-agent-xray",
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "scenario": "C3c 三档自由度源码透视与有界动效插槽写入"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "studio/author_desk/author_agent/code/impl.rs",
          "elapsed_ms": 11.0,
          "error": null,
          "input": {
            "op": "inspect_card_xray"
          },
          "output": null,
          "room_id": "C3c",
          "stage": "enter"
        },
        {
          "code_path": "studio/author_desk/author_agent/code/impl.rs",
          "elapsed_ms": 22.1,
          "error": null,
          "input": null,
          "output": {
            "bridge_revision": 1,
            "has_slots_manifest": true,
            "written_item": "demo-warm-paper"
          },
          "room_id": "C3c",
          "stage": "exit"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 22.1,
          "error": null,
          "input": null,
          "output": {
            "bridge_revision": 1,
            "written_item": "demo-warm-paper"
          },
          "room_id": "B1",
          "stage": "exit"
        }
      ],
      "status": "ok"
    },
    "author-export": {
      "case": "author-export",
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "scenario": "作者可视化编排与一键导出便携卡带包"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "studio/author_desk/author_studio/code/impl.rs",
          "elapsed_ms": 0.7,
          "error": null,
          "input": {
            "action": "export_portable_package",
            "card_id": "print-quote-v2"
          },
          "output": null,
          "room_id": "C3a",
          "stage": "enter"
        },
        {
          "code_path": "studio/author_desk/author_studio/code/impl.rs",
          "elapsed_ms": 0.7,
          "error": null,
          "input": {
            "action": "validate_draft",
            "card_id": "print-quote-v2"
          },
          "output": null,
          "room_id": "C3a",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 0.8,
          "error": null,
          "input": {
            "bytes": 954
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 1.3,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:9d4bcdda70fc14889d5d64f8b4251c7464b820b0c636895cb77a9380f09205de",
            "plan": [
              "estimate",
              "review"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "studio/author_desk/author_studio/code/impl.rs",
          "elapsed_ms": 1.5,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:9d4bcdda70fc14889d5d64f8b4251c7464b820b0c636895cb77a9380f09205de",
            "plan": [
              "estimate",
              "review"
            ],
            "valid": true
          },
          "room_id": "C3a",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 6.6,
          "error": null,
          "input": {
            "action": "load_snapshot"
          },
          "output": null,
          "room_id": "C2a",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 7.5,
          "error": null,
          "input": {
            "bytes": 954
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 7.8,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:9d4bcdda70fc14889d5d64f8b4251c7464b820b0c636895cb77a9380f09205de",
            "plan": [
              "estimate",
              "review"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 8.1,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:5aa5e0ee11c53797a810b4da9b7e77bfd1ffa790bf45602862ab76798e9e5ecc",
            "files": 4
          },
          "room_id": "C2a",
          "stage": "exit"
        },
        {
          "code_path": "studio/author_desk/author_studio/code/impl.rs",
          "elapsed_ms": 8.3,
          "error": null,
          "input": null,
          "output": {
            "export_dir": "C:\\Users\\Holo\\AppData\\Local\\Temp\\cf-relay-demo-author-export-1796135421687386200\\print-quote-v2-1796135421-1",
            "files": 5,
            "ok": true,
            "package_digest": "sha256:5aa5e0ee11c53797a810b4da9b7e77bfd1ffa790bf45602862ab76798e9e5ecc"
          },
          "room_id": "C3a",
          "stage": "exit"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 8.3,
          "error": null,
          "input": null,
          "output": {
            "c2a_verified": true,
            "package_digest": "sha256:5aa5e0ee11c53797a810b4da9b7e77bfd1ffa790bf45602862ab76798e9e5ecc",
            "plan": [
              "estimate",
              "review"
            ]
          },
          "room_id": "B1",
          "stage": "exit"
        }
      ],
      "status": "ok"
    },
    "bad-card-cycle": {
      "case": "bad-card-cycle",
      "error": {
        "code": "card.cycle",
        "message": "步骤之间存在循环依赖，无法排出执行顺序",
        "room_id": "C1"
      },
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "scenario": "循环依赖卡带静态校验拦截"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 1.4,
          "error": null,
          "input": {
            "action": "validate_card"
          },
          "output": null,
          "room_id": "C0",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 1.5,
          "error": null,
          "input": {
            "bytes": 605
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 1.7,
          "error": {
            "code": "card.cycle",
            "message": "步骤之间存在循环依赖，无法排出执行顺序",
            "room_id": "C1"
          },
          "input": null,
          "output": null,
          "room_id": "C1",
          "stage": "error"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 1.7,
          "error": {
            "code": "card.cycle",
            "message": "Cyclic step dependencies.",
            "room_id": "C1"
          },
          "input": null,
          "output": null,
          "room_id": "C0",
          "stage": "error"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 1.8,
          "error": {
            "code": "card.cycle",
            "message": "步骤之间形成死循环依赖，在校验房即被拦截",
            "room_id": "C1"
          },
          "input": null,
          "output": null,
          "room_id": "B1",
          "stage": "error"
        }
      ],
      "status": "error"
    },
    "instance-lifecycle": {
      "case": "instance-lifecycle",
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "scenario": "长期实例热更新与重开漏跑自动补做"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 70.8,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 70.8,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 70.8,
          "error": null,
          "input": {
            "action": "create",
            "instance_id": "inst-1796135421-1"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 85.8,
          "error": null,
          "input": null,
          "output": {
            "created": "inst-1796135421-1"
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 87.3,
          "error": null,
          "input": {
            "action": "hot_update_stage",
            "instance_id": "inst-1796135421-1"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 92.4,
          "error": null,
          "input": null,
          "output": {
            "staged_for_next_round": true
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 92.9,
          "error": null,
          "input": {
            "action": "commit_round_inputs",
            "instance_id": "inst-1796135421-1"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 99.5,
          "error": null,
          "input": null,
          "output": {
            "hot_update_applied": true
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 99.6,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 99.6,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 100.3,
          "error": null,
          "input": {
            "path": "card.json",
            "request_id": "inst-1796135421-1-r1-1796135421-3"
          },
          "output": null,
          "room_id": "R2",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 100.7,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 101.3,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 101.4,
          "error": null,
          "input": {
            "pinned": true,
            "request_id": "inst-1796135421-1-r1-1796135421-3"
          },
          "output": null,
          "room_id": "R2a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 101.5,
          "error": null,
          "input": null,
          "output": {
            "card_digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "request_id": "inst-1796135421-1-r1-1796135421-3",
            "steps": 1
          },
          "room_id": "R2a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 101.7,
          "error": null,
          "input": {
            "action": "reserve",
            "request_id": "inst-1796135421-1-r1-1796135421-3"
          },
          "output": null,
          "room_id": "R3a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 114.6,
          "error": null,
          "input": null,
          "output": {
            "reserved": true
          },
          "room_id": "R3a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 114.7,
          "error": null,
          "input": {
            "declared_tools": 1
          },
          "output": null,
          "room_id": "R2b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 168.5,
          "error": null,
          "input": null,
          "output": {
            "capabilities": 1,
            "connected_roles": 1
          },
          "room_id": "R2b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/executor/code/impl.rs",
          "elapsed_ms": 168.5,
          "error": null,
          "input": {
            "request_id": "inst-1796135421-1-r1-1796135421-3",
            "steps": 1
          },
          "output": null,
          "room_id": "R2c",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/executor/code/impl.rs",
          "elapsed_ms": 169.8,
          "error": null,
          "input": null,
          "output": {
            "output_keys": 1,
            "steps_completed": 1
          },
          "room_id": "R2c",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 169.8,
          "error": null,
          "input": {
            "connections": 1
          },
          "output": null,
          "room_id": "R2d",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 172.4,
          "error": null,
          "input": null,
          "output": {
            "confirmed": true,
            "reaped": 1
          },
          "room_id": "R2d",
          "stage": "exit"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 172.5,
          "error": null,
          "input": {
            "action": "publish",
            "request_id": "inst-1796135421-1-r1-1796135421-3",
            "status": "succeeded"
          },
          "output": null,
          "room_id": "R3a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 179.7,
          "error": null,
          "input": null,
          "output": {
            "published": true,
            "record_path": "runs/e4d0833a1d5494a18c0946f95607f1b7a2d2f347d27a48261a53310d1340d37d/record.json"
          },
          "room_id": "R3a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 180.0,
          "error": null,
          "input": null,
          "output": {
            "error": null,
            "request_id": "inst-1796135421-1-r1-1796135421-3",
            "status": "succeeded"
          },
          "room_id": "R2",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 184.8,
          "error": null,
          "input": {
            "action": "append_memory",
            "instance_id": "inst-1796135421-1",
            "round_id": "inst-1796135421-1-r1-1796135421-3"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 189.8,
          "error": null,
          "input": null,
          "output": {
            "memory_rounds": 1
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 200.2,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 200.2,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/scheduler/code/impl.rs",
          "elapsed_ms": 200.2,
          "error": null,
          "input": {
            "instance_id": "inst-1796135421-1",
            "status": "active",
            "trigger": "interval"
          },
          "output": null,
          "room_id": "R4c",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/scheduler/code/impl.rs",
          "elapsed_ms": 200.2,
          "error": null,
          "input": null,
          "output": {
            "action": "auto_catch_up_once",
            "missed_count": 1,
            "next_due_epoch": 1796135551,
            "reminder": "离线期间漏跑 1 轮，重新打开后已自动补做 1 轮并恢复定时计划。"
          },
          "room_id": "R4c",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 204.7,
          "error": null,
          "input": {
            "action": "commit_round_inputs",
            "instance_id": "inst-1796135421-1"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 204.9,
          "error": null,
          "input": null,
          "output": {
            "hot_update_applied": false
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 204.9,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 204.9,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 205.2,
          "error": null,
          "input": {
            "path": "card.json",
            "request_id": "inst-1796135421-1-r2-1796135491-5"
          },
          "output": null,
          "room_id": "R2",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 205.4,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 205.5,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 205.6,
          "error": null,
          "input": {
            "pinned": true,
            "request_id": "inst-1796135421-1-r2-1796135491-5"
          },
          "output": null,
          "room_id": "R2a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 205.6,
          "error": null,
          "input": null,
          "output": {
            "card_digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "request_id": "inst-1796135421-1-r2-1796135491-5",
            "steps": 1
          },
          "room_id": "R2a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 205.8,
          "error": null,
          "input": {
            "action": "reserve",
            "request_id": "inst-1796135421-1-r2-1796135491-5"
          },
          "output": null,
          "room_id": "R3a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 218.2,
          "error": null,
          "input": null,
          "output": {
            "reserved": true
          },
          "room_id": "R3a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 218.3,
          "error": null,
          "input": {
            "declared_tools": 1
          },
          "output": null,
          "room_id": "R2b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 276.0,
          "error": null,
          "input": null,
          "output": {
            "capabilities": 1,
            "connected_roles": 1
          },
          "room_id": "R2b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/executor/code/impl.rs",
          "elapsed_ms": 276.0,
          "error": null,
          "input": {
            "request_id": "inst-1796135421-1-r2-1796135491-5",
            "steps": 1
          },
          "output": null,
          "room_id": "R2c",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/executor/code/impl.rs",
          "elapsed_ms": 277.0,
          "error": null,
          "input": null,
          "output": {
            "output_keys": 1,
            "steps_completed": 1
          },
          "room_id": "R2c",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 277.1,
          "error": null,
          "input": {
            "connections": 1
          },
          "output": null,
          "room_id": "R2d",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 280.1,
          "error": null,
          "input": null,
          "output": {
            "confirmed": true,
            "reaped": 1
          },
          "room_id": "R2d",
          "stage": "exit"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 280.2,
          "error": null,
          "input": {
            "action": "publish",
            "request_id": "inst-1796135421-1-r2-1796135491-5",
            "status": "succeeded"
          },
          "output": null,
          "room_id": "R3a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 287.7,
          "error": null,
          "input": null,
          "output": {
            "published": true,
            "record_path": "runs/0f461f4c15adf3d259dcb8c27d551503f9c433f5bede22b21c64760bfeb91da3/record.json"
          },
          "room_id": "R3a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 287.8,
          "error": null,
          "input": null,
          "output": {
            "error": null,
            "request_id": "inst-1796135421-1-r2-1796135491-5",
            "status": "succeeded"
          },
          "room_id": "R2",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 292.1,
          "error": null,
          "input": {
            "action": "append_memory",
            "instance_id": "inst-1796135421-1",
            "round_id": "inst-1796135421-1-r2-1796135491-5"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 297.9,
          "error": null,
          "input": null,
          "output": {
            "memory_rounds": 2
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 299.3,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 299.4,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 300.2,
          "error": null,
          "input": null,
          "output": {
            "instance_id": "inst-1796135421-1",
            "rounds": 2
          },
          "room_id": "B1",
          "stage": "exit"
        }
      ],
      "status": "ok"
    },
    "package-unauthorized": {
      "case": "package-unauthorized",
      "error": {
        "code": "package.authority",
        "message": "本机授权缺少角色 `printer` 的权限授予",
        "room_id": "C2b"
      },
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "scenario": "目录卡带缺少本机角色授权被 C2b 拦截"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 0.4,
          "error": null,
          "input": {
            "action": "package_inspect"
          },
          "output": null,
          "room_id": "C0",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 0.4,
          "error": null,
          "input": {
            "action": "inspect"
          },
          "output": null,
          "room_id": "C2",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 0.4,
          "error": null,
          "input": {
            "action": "load_snapshot"
          },
          "output": null,
          "room_id": "C2a",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 1.8,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 2.0,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 2.4,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "files": 4
          },
          "room_id": "C2a",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 2.6,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "ok": true
          },
          "room_id": "C2",
          "stage": "exit"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 2.6,
          "error": null,
          "input": null,
          "output": {
            "ok": true
          },
          "room_id": "C0",
          "stage": "exit"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 3.3,
          "error": null,
          "input": {
            "action": "package_prepare"
          },
          "output": null,
          "room_id": "C0",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 3.3,
          "error": null,
          "input": {
            "action": "prepare"
          },
          "output": null,
          "room_id": "C2",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/pkg_prepare/code/impl.rs",
          "elapsed_ms": 3.3,
          "error": null,
          "input": {
            "expected_digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f"
          },
          "output": null,
          "room_id": "C2b",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 3.3,
          "error": null,
          "input": {
            "action": "load_snapshot"
          },
          "output": null,
          "room_id": "C2a",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 4.9,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 5.4,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 6.0,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "files": 4
          },
          "room_id": "C2a",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_prepare/code/impl.rs",
          "elapsed_ms": 6.4,
          "error": {
            "code": "package.authority",
            "message": "本机授权缺少角色 `printer` 的权限授予",
            "room_id": "C2b"
          },
          "input": null,
          "output": null,
          "room_id": "C2b",
          "stage": "error"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 6.4,
          "error": {
            "code": "package.authority",
            "message": "Local authorization does not cover the request.",
            "room_id": "C2b"
          },
          "input": null,
          "output": null,
          "room_id": "C2",
          "stage": "error"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 6.4,
          "error": {
            "code": "package.authority",
            "message": "Local authorization does not cover the request.",
            "room_id": "C2b"
          },
          "input": null,
          "output": null,
          "room_id": "C0",
          "stage": "error"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 6.4,
          "error": {
            "code": "package.authority",
            "message": "本机授权清单未放行卡带所需的 printer 角色",
            "room_id": "C2b"
          },
          "input": null,
          "output": null,
          "room_id": "B1",
          "stage": "error"
        }
      ],
      "status": "error"
    },
    "print-quote-ok": {
      "case": "print-quote-ok",
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "scenario": "印刷报价卡带整包准备并端到端真实执行"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 0.8,
          "error": null,
          "input": {
            "action": "package_inspect"
          },
          "output": null,
          "room_id": "C0",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 0.8,
          "error": null,
          "input": {
            "action": "inspect"
          },
          "output": null,
          "room_id": "C2",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 0.8,
          "error": null,
          "input": {
            "action": "load_snapshot"
          },
          "output": null,
          "room_id": "C2a",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 2.5,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 2.8,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 3.3,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "files": 4
          },
          "room_id": "C2a",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 3.6,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "ok": true
          },
          "room_id": "C2",
          "stage": "exit"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 3.6,
          "error": null,
          "input": null,
          "output": {
            "ok": true
          },
          "room_id": "C0",
          "stage": "exit"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 4.4,
          "error": null,
          "input": {
            "action": "package_prepare"
          },
          "output": null,
          "room_id": "C0",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 4.4,
          "error": null,
          "input": {
            "action": "prepare"
          },
          "output": null,
          "room_id": "C2",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/pkg_prepare/code/impl.rs",
          "elapsed_ms": 4.4,
          "error": null,
          "input": {
            "expected_digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f"
          },
          "output": null,
          "room_id": "C2b",
          "stage": "enter"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 4.4,
          "error": null,
          "input": {
            "action": "load_snapshot"
          },
          "output": null,
          "room_id": "C2a",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 5.3,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 5.5,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_inspect/code/impl.rs",
          "elapsed_ms": 5.9,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "files": 4
          },
          "room_id": "C2a",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/pkg_prepare/code/impl.rs",
          "elapsed_ms": 34.8,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "ok": true
          },
          "room_id": "C2b",
          "stage": "exit"
        },
        {
          "code_path": "studio/package_hub/code/impl.rs",
          "elapsed_ms": 34.9,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:74948155aff1f94684ba385d5d6637b40742b98a9a5309c5b1c755bce0b26b7f",
            "ok": true
          },
          "room_id": "C2",
          "stage": "exit"
        },
        {
          "code_path": "studio/code/impl.rs",
          "elapsed_ms": 34.9,
          "error": null,
          "input": null,
          "output": {
            "ok": true
          },
          "room_id": "C0",
          "stage": "exit"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 34.9,
          "error": null,
          "input": {
            "with_records": true
          },
          "output": null,
          "room_id": "R0",
          "stage": "enter"
        },
        {
          "code_path": "runtime/bindings/code/impl.rs",
          "elapsed_ms": 41.2,
          "error": null,
          "input": {
            "with_artifacts": true
          },
          "output": null,
          "room_id": "R1",
          "stage": "enter"
        },
        {
          "code_path": "runtime/bindings/code/impl.rs",
          "elapsed_ms": 41.7,
          "error": null,
          "input": null,
          "output": {
            "roles": 1,
            "timeout_ms": 10000
          },
          "room_id": "R1",
          "stage": "exit"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 41.7,
          "error": null,
          "input": null,
          "output": {
            "ready": true
          },
          "room_id": "R0",
          "stage": "exit"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 41.8,
          "error": null,
          "input": {
            "action": "run_once",
            "request_id": "demo-quote-001"
          },
          "output": null,
          "room_id": "R0",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 41.8,
          "error": null,
          "input": {
            "path": "card.json",
            "request_id": "demo-quote-001"
          },
          "output": null,
          "room_id": "R2",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 42.1,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 42.5,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 42.6,
          "error": null,
          "input": {
            "pinned": false,
            "request_id": "demo-quote-001"
          },
          "output": null,
          "room_id": "R2a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 42.7,
          "error": null,
          "input": null,
          "output": {
            "card_digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "request_id": "demo-quote-001",
            "steps": 1
          },
          "room_id": "R2a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 43.4,
          "error": null,
          "input": {
            "action": "reserve",
            "request_id": "demo-quote-001"
          },
          "output": null,
          "room_id": "R3a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 51.0,
          "error": null,
          "input": null,
          "output": {
            "reserved": true
          },
          "room_id": "R3a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 51.1,
          "error": null,
          "input": {
            "declared_tools": 1
          },
          "output": null,
          "room_id": "R2b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 118.0,
          "error": null,
          "input": null,
          "output": {
            "capabilities": 1,
            "connected_roles": 1
          },
          "room_id": "R2b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/executor/code/impl.rs",
          "elapsed_ms": 118.1,
          "error": null,
          "input": {
            "request_id": "demo-quote-001",
            "steps": 1
          },
          "output": null,
          "room_id": "R2c",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/executor/code/impl.rs",
          "elapsed_ms": 120.3,
          "error": null,
          "input": null,
          "output": {
            "output_keys": 1,
            "steps_completed": 1
          },
          "room_id": "R2c",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 120.4,
          "error": null,
          "input": {
            "connections": 1
          },
          "output": null,
          "room_id": "R2d",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 123.8,
          "error": null,
          "input": null,
          "output": {
            "confirmed": true,
            "reaped": 1
          },
          "room_id": "R2d",
          "stage": "exit"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 124.0,
          "error": null,
          "input": {
            "action": "publish",
            "request_id": "demo-quote-001",
            "status": "succeeded"
          },
          "output": null,
          "room_id": "R3a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/vault_hub/records/code/impl.rs",
          "elapsed_ms": 131.7,
          "error": null,
          "input": null,
          "output": {
            "published": true,
            "record_path": "runs/68312b398eae137c80583450ad35b6f85d8266df43678e0169f902154053f2ab/record.json"
          },
          "room_id": "R3a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 132.1,
          "error": null,
          "input": null,
          "output": {
            "error": null,
            "request_id": "demo-quote-001",
            "status": "succeeded"
          },
          "room_id": "R2",
          "stage": "exit"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 132.2,
          "error": null,
          "input": null,
          "output": {
            "status": "succeeded"
          },
          "room_id": "R0",
          "stage": "exit"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 132.3,
          "error": null,
          "input": null,
          "output": {
            "outputs": {
              "quote": {
                "currency": "USD",
                "quantity": 100,
                "stock": "flyer",
                "total_cents": 1450
              }
            },
            "status": "succeeded"
          },
          "room_id": "B1",
          "stage": "exit"
        }
      ],
      "status": "ok"
    },
    "steward-guard": {
      "case": "steward-guard",
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "scenario": "AI节点有界选择与实例管家红线拦截"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/ai_node/code/impl.rs",
          "elapsed_ms": 0.0,
          "error": null,
          "input": {
            "choices": 2,
            "mode": "ai_selection_node"
          },
          "output": null,
          "room_id": "R2e",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/ai_node/code/impl.rs",
          "elapsed_ms": 108.7,
          "error": null,
          "input": null,
          "output": {
            "selected": "poster"
          },
          "room_id": "R2e",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 162.3,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 162.4,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 162.4,
          "error": null,
          "input": {
            "action": "create",
            "instance_id": "inst-1796135421-6"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 170.8,
          "error": null,
          "input": null,
          "output": {
            "created": "inst-1796135421-6"
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 171.3,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 171.4,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/steward/code/impl.rs",
          "elapsed_ms": 171.6,
          "error": null,
          "input": {
            "action": "steward_ask",
            "instance_id": "inst-1796135421-6"
          },
          "output": null,
          "room_id": "R4d",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/ai_node/code/impl.rs",
          "elapsed_ms": 171.8,
          "error": null,
          "input": {
            "agent": "relay-instance-steward",
            "max_turns": 3,
            "sdk": "rig-core + rig-agent 0.47.1"
          },
          "output": null,
          "room_id": "R2e",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/ai_node/code/impl.rs",
          "elapsed_ms": 172.8,
          "error": null,
          "input": null,
          "output": {
            "license": "MIT",
            "sdk": "rig-core + rig-agent 0.47.1",
            "turns_used": 2
          },
          "room_id": "R2e",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/steward/code/impl.rs",
          "elapsed_ms": 172.8,
          "error": null,
          "input": null,
          "output": {
            "executed_action": "stage_public_hot_update",
            "turns_used": 2
          },
          "room_id": "R4d",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 173.9,
          "error": null,
          "input": {
            "action": "hot_update_stage",
            "instance_id": "inst-1796135421-6"
          },
          "output": null,
          "room_id": "R4b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/instance_store/code/impl.rs",
          "elapsed_ms": 179.1,
          "error": null,
          "input": null,
          "output": {
            "staged_for_next_round": true
          },
          "room_id": "R4b",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 180.1,
          "error": null,
          "input": {
            "authorized": true,
            "open_inputs": 2
          },
          "output": null,
          "room_id": "R4a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/desktop_host/policy/code/impl.rs",
          "elapsed_ms": 180.1,
          "error": null,
          "input": null,
          "output": {
            "authorized": true,
            "max_auto_retries": 1,
            "missed_ask_threshold": 3
          },
          "room_id": "R4a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/steward/code/impl.rs",
          "elapsed_ms": 180.4,
          "error": null,
          "input": {
            "action": "steward_ask",
            "instance_id": "inst-1796135421-6"
          },
          "output": null,
          "room_id": "R4d",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/ai_node/code/impl.rs",
          "elapsed_ms": 180.5,
          "error": null,
          "input": {
            "agent": "relay-instance-steward",
            "max_turns": 3,
            "sdk": "rig-core + rig-agent 0.47.1"
          },
          "output": null,
          "room_id": "R2e",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/ai_node/code/impl.rs",
          "elapsed_ms": 181.3,
          "error": null,
          "input": null,
          "output": {
            "license": "MIT",
            "sdk": "rig-core + rig-agent 0.47.1",
            "turns_used": 2
          },
          "room_id": "R2e",
          "stage": "exit"
        },
        {
          "code_path": "runtime/desktop_host/steward/code/impl.rs",
          "elapsed_ms": 181.3,
          "error": null,
          "input": null,
          "output": {
            "blocked": true,
            "code": "steward.boundary_denied"
          },
          "room_id": "R4d",
          "stage": "exit"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 182.0,
          "error": null,
          "input": null,
          "output": {
            "ai_selection": "poster",
            "overreach_denied": "steward.boundary_denied",
            "steward_hot_update": "stage_public_hot_update"
          },
          "room_id": "B1",
          "stage": "exit"
        }
      ],
      "status": "ok"
    },
    "tool-denied": {
      "case": "tool-denied",
      "error": {
        "code": "run.binding",
        "message": "角色 `printer` 未授权调用工具 `quote_print`（不在本机 tools 白名单内）",
        "room_id": "R2b"
      },
      "events": [
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 0.1,
          "error": null,
          "input": {
            "scenario": "运行预检拦截未授权工具，绝不拉起子进程"
          },
          "output": null,
          "room_id": "B1",
          "stage": "enter"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 5.0,
          "error": null,
          "input": {
            "with_records": false
          },
          "output": null,
          "room_id": "R0",
          "stage": "enter"
        },
        {
          "code_path": "runtime/bindings/code/impl.rs",
          "elapsed_ms": 5.1,
          "error": null,
          "input": {
            "with_artifacts": false
          },
          "output": null,
          "room_id": "R1",
          "stage": "enter"
        },
        {
          "code_path": "runtime/bindings/code/impl.rs",
          "elapsed_ms": 5.3,
          "error": null,
          "input": null,
          "output": {
            "roles": 1,
            "timeout_ms": 5000
          },
          "room_id": "R1",
          "stage": "exit"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 5.3,
          "error": null,
          "input": null,
          "output": {
            "ready": true
          },
          "room_id": "R0",
          "stage": "exit"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 5.3,
          "error": null,
          "input": {
            "action": "run_once",
            "request_id": "demo-denied-001"
          },
          "output": null,
          "room_id": "R0",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 5.3,
          "error": null,
          "input": {
            "path": "print-quote.json",
            "request_id": "demo-denied-001"
          },
          "output": null,
          "room_id": "R2",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 5.5,
          "error": null,
          "input": {
            "bytes": 652
          },
          "output": null,
          "room_id": "C1",
          "stage": "enter"
        },
        {
          "code_path": "studio/card_rules/code/impl.rs",
          "elapsed_ms": 5.7,
          "error": null,
          "input": null,
          "output": {
            "digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "plan": [
              "estimate"
            ]
          },
          "room_id": "C1",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 5.7,
          "error": null,
          "input": {
            "pinned": false,
            "request_id": "demo-denied-001"
          },
          "output": null,
          "room_id": "R2a",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/admission/code/impl.rs",
          "elapsed_ms": 5.7,
          "error": null,
          "input": null,
          "output": {
            "card_digest": "sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50",
            "request_id": "demo-denied-001",
            "steps": 1
          },
          "room_id": "R2a",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 5.8,
          "error": null,
          "input": {
            "declared_tools": 1
          },
          "output": null,
          "room_id": "R2b",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/preflight/code/impl.rs",
          "elapsed_ms": 5.8,
          "error": {
            "code": "run.binding",
            "message": "角色 `printer` 未授权调用工具 `quote_print`（不在本机 tools 白名单内）",
            "room_id": "R2b"
          },
          "input": null,
          "output": null,
          "room_id": "R2b",
          "stage": "error"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 5.9,
          "error": null,
          "input": {
            "connections": 0
          },
          "output": null,
          "room_id": "R2d",
          "stage": "enter"
        },
        {
          "code_path": "runtime/run_engine/cleanup/code/impl.rs",
          "elapsed_ms": 5.9,
          "error": null,
          "input": null,
          "output": {
            "confirmed": true,
            "reaped": 0
          },
          "room_id": "R2d",
          "stage": "exit"
        },
        {
          "code_path": "runtime/run_engine/code/impl.rs",
          "elapsed_ms": 5.9,
          "error": {
            "code": "run.binding",
            "message": "A declared capability is not authorized.",
            "room_id": "R2b"
          },
          "input": null,
          "output": null,
          "room_id": "R2",
          "stage": "error"
        },
        {
          "code_path": "runtime/code/impl.rs",
          "elapsed_ms": 6.0,
          "error": {
            "code": "run.binding",
            "message": "运行台单轮执行未成功",
            "room_id": "R2"
          },
          "input": null,
          "output": null,
          "room_id": "R0",
          "stage": "error"
        },
        {
          "code_path": "platform/cli_entry/code/impl.rs",
          "elapsed_ms": 6.0,
          "error": {
            "code": "run.binding",
            "message": "工具 quote_print 不在 printer 角色的本机白名单中，已提前拦截",
            "room_id": "R2b"
          },
          "input": null,
          "output": null,
          "room_id": "B1",
          "stage": "error"
        }
      ],
      "status": "error"
    }
  },
  "gitOverlay": {
    "commit": "HEAD",
    "subject": "feat(B1/R3a/R4/R4b/R4d/R5): 升级客户运行台真实存证展示、打通三档自由度导出到运行期闭环并刷新8组全景轨迹",
    "date": "2026-12-01T14:39:02+00:00",
    "rooms": {
      "B1": {
        "kind": "code_and_doc",
        "label": "改码+文档",
        "files": [
          "M docs/room.md",
          "M ports/entry.rs"
        ]
      },
      "R5": {
        "kind": "code_and_doc",
        "label": "改码+文档",
        "files": [
          "M code/ui/common.css",
          "M code/ui/runtime.js",
          "M docs/room.md"
        ]
      },
      "R4": {
        "kind": "code_and_doc",
        "label": "改码+文档",
        "files": [
          "M docs/room.md",
          "M ports/entry.rs"
        ]
      },
      "R4b": {
        "kind": "code_and_doc",
        "label": "改码+文档",
        "files": [
          "M code/impl.rs",
          "M docs/room.md"
        ]
      },
      "R4d": {
        "kind": "code_and_doc",
        "label": "改码+文档",
        "files": [
          "M code/impl.rs",
          "M docs/room.md"
        ]
      },
      "R3a": {
        "kind": "code_and_doc",
        "label": "改码+文档",
        "files": [
          "M docs/room.md",
          "M ports/entry.rs"
        ]
      }
    }
  }
};
window.CF_PROJECT_DATA = window.ROOM_PROJECT_DATA;
