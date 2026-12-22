//! R2b 预检与进程监管 · 核心实现（纯内部实现，不直接引用其他房间）。
//! 负责角色与工具白名单核查、干净环境拉起外部 MCP 子进程、钉死 2025-11-25 协议握手、
//! 单页工具发现（≤256）、Draft 2020-12 离线 Schema 编译（≤1 MiB）以及执行前静态参数与静态输出预检。

use jsonschema::{Draft, PatternOptions, Validator};
use rmcp::{
    RoleClient, ServiceError, ServiceExt,
    model::{ClientConfig, ProtocolVersion, Tool},
    service::RunningService,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
};
use tokio::process::{Child, Command};

pub const MAX_SCHEMA_BYTES: usize = 1_048_576;
pub const MAX_DISCOVERED_TOOLS: usize = 256;

pub struct Connection {
    pub child: Child,
    pub service: Option<RunningService<RoleClient, ClientConfig>>,
}

pub struct Capability {
    pub connection: usize,
    pub name: String,
    pub input: Validator,
    pub output: Option<Validator>,
}

pub struct RoleLaunchSpec {
    pub command: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(OsString, OsString)>,
    pub tools: BTreeSet<String>,
}

pub struct PreflightError {
    pub code: &'static str,
    pub path: &'static str,
    pub detail: String,
}

impl PreflightError {
    pub fn new(code: &'static str, path: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            path,
            detail: detail.into(),
        }
    }
}

pub fn client_config() -> ClientConfig {
    ClientConfig::default().with_protocol_version(ProtocolVersion::V_2025_11_25)
}

pub fn compile_schema(schema: &Value) -> Result<Validator, &'static str> {
    jsonschema::options()
        .with_draft(Draft::Draft202012)
        .with_pattern_options(PatternOptions::regex())
        .offline()
        .build(schema)
        .map_err(|_| "run.schema")
}

pub fn validate_schema(schema: &Validator, value: &Value) -> Result<(), &'static str> {
    if schema.is_valid(value) {
        Ok(())
    } else {
        Err("run.schema")
    }
}

pub fn map_service_error(error: ServiceError) -> (&'static str, &'static str, String) {
    let code = match &error {
        ServiceError::McpError(_) => "run.tool",
        ServiceError::UnexpectedResponse => "run.result",
        ServiceError::Timeout { .. } => "run.timeout",
        ServiceError::Cancelled { .. } => "run.cancelled",
        _ => "run.transport",
    };
    (code, "$.steps", format!("外部 MCP 服务调用异常：{error}"))
}

pub async fn connect_role_core(
    role_name: &str,
    spec: &RoleLaunchSpec,
    cwd: &Path,
    cancel: &AtomicBool,
    connections: &mut Vec<Connection>,
) -> Result<usize, PreflightError> {
    if cancel.load(Ordering::Acquire) {
        return Err(PreflightError::new("run.cancelled", "$", "启动外部角色前已收到取消信号"));
    }
    let mut command = Command::new(&spec.command);
    command
        .args(&spec.args)
        .current_dir(cwd)
        .env_clear()
        .envs(spec.env.iter().cloned())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    let mut child = command
        .spawn()
        .map_err(|e| PreflightError::new("run.start", "$.tools", format!("启动角色 `{role_name}` 子进程失败：{e}")))?;
    let stdout = child.stdout.take().ok_or_else(|| {
        PreflightError::new("run.start", "$.tools", format!("无法接管角色 `{role_name}` 子进程 stdout"))
    })?;
    let stdin = child.stdin.take().ok_or_else(|| {
        PreflightError::new("run.start", "$.tools", format!("无法接管角色 `{role_name}` 子进程 stdin"))
    })?;
    let index = connections.len();
    // 在任何握手等待前立刻登记原生子进程句柄，确保取消时有界清理必能回收该进程。
    connections.push(Connection { child, service: None });

    let service = client_config()
        .serve((stdout, stdin))
        .await
        .map_err(|e| PreflightError::new("run.start", "$.tools", format!("角色 `{role_name}` MCP 握手失败：{e}")))?;
    let supported = service
        .peer_info()
        .is_some_and(|info| info.protocol_version == ProtocolVersion::V_2025_11_25);
    connections[index].service = Some(service);
    if !supported {
        return Err(PreflightError::new(
            "run.protocol",
            "$.tools",
            format!("角色 `{role_name}` 协商的协议版本不是 2025-11-25"),
        ));
    }
    Ok(index)
}

pub async fn preflight_core(
    card: &Value,
    inputs: &Value,
    roles_map: &BTreeMap<String, RoleLaunchSpec>,
    cwd: &Path,
    cancel: &AtomicBool,
    connections: &mut Vec<Connection>,
    static_args_fn: &(dyn Fn(&Value, &Value) -> Result<Option<Value>, &'static str> + Sync),
    static_outputs_fn: &(dyn Fn(&Value, &Value) -> Result<(), &'static str> + Sync),
) -> Result<BTreeMap<String, Capability>, PreflightError> {
    let declared = card["tools"]
        .as_object()
        .ok_or_else(|| PreflightError::new("run.card", "$.tools", "卡带缺少 tools 对象"))?
        .clone();

    // 1. 先检查所有声明的角色与工具是否在本地授权白名单中，绝不拉起未授权进程。
    let mut needed_roles = BTreeSet::new();
    for (alias, tool) in &declared {
        let role = tool["role"].as_str().unwrap_or("");
        let name = tool["name"].as_str().unwrap_or("");
        let spec = roles_map.get(role).ok_or_else(|| {
            PreflightError::new(
                "run.binding",
                "$.tools",
                format!("工具别名 `{alias}` 引用的角色 `{role}` 未在本机授权清单中声明"),
            )
        })?;
        if !spec.tools.contains(name) {
            return Err(PreflightError::new(
                "run.binding",
                "$.tools",
                format!("角色 `{role}` 未授权调用工具 `{name}`（不在本机 tools 白名单内）"),
            ));
        }
        needed_roles.insert(role.to_owned());
    }

    // 2. 逐角色拉起子进程、握手并单页发现工具（不允许分页，不超过 256 个，不许重名）。
    let mut discovered = BTreeMap::new();
    for role in needed_roles {
        let spec = &roles_map[&role];
        let index = connect_role_core(&role, spec, cwd, cancel, connections).await?;
        let service = connections[index].service.as_ref().ok_or_else(|| {
            PreflightError::new("run.start", "$.tools", format!("角色 `{role}` 服务句柄缺失"))
        })?;
        let listing = service.list_tools(None).await.map_err(|e| {
            let (code, path, detail) = map_service_error(e);
            PreflightError::new(code, path, detail)
        })?;
        if listing.next_cursor.is_some() || listing.tools.len() > MAX_DISCOVERED_TOOLS {
            return Err(PreflightError::new(
                "run.discovery",
                "$.tools",
                format!("角色 `{role}` 的工具列表分页或数量超过 {MAX_DISCOVERED_TOOLS} 上限"),
            ));
        }
        let mut tools = BTreeMap::<String, Tool>::new();
        for tool in listing.tools {
            if tools.insert(tool.name.to_string(), tool).is_some() {
                return Err(PreflightError::new(
                    "run.discovery",
                    "$.tools",
                    format!("角色 `{role}` 返回了重复的工具名称"),
                ));
            }
        }
        discovered.insert(role, (index, tools));
    }

    // 3. 核验每个声明工具实际存在，并离线编译输入/输出 Schema（总字节数 <= 1 MiB）。
    let mut schema_bytes = 0usize;
    let mut capabilities = BTreeMap::new();
    for (alias, tool) in declared {
        let role = tool["role"]
            .as_str()
            .ok_or_else(|| PreflightError::new("run.card", "$.tools", format!("工具 `{alias}` 缺少 role 字段")))?;
        let name = tool["name"]
            .as_str()
            .ok_or_else(|| PreflightError::new("run.card", "$.tools", format!("工具 `{alias}` 缺少 name 字段")))?;
        let (index, tools) = discovered.get(role).ok_or_else(|| {
            PreflightError::new("run.discovery", "$.tools", format!("角色 `{role}` 尚未完成工具发现"))
        })?;
        let actual = tools.get(name).ok_or_else(|| {
            PreflightError::new(
                "run.discovery",
                "$.tools",
                format!("角色 `{role}` 实际服务未提供已授权工具 `{name}`"),
            )
        })?;
        let input_schema = Value::Object((*actual.input_schema).clone());
        let output_schema = actual.output_schema.as_ref().map(|s| Value::Object((**s).clone()));
        for schema in std::iter::once(&input_schema).chain(output_schema.iter()) {
            schema_bytes += serde_json::to_vec(schema)
                .map_err(|_| PreflightError::new("run.schema", "$.tools", "工具 Schema 无法序列化"))?
                .len();
            if schema_bytes > MAX_SCHEMA_BYTES {
                return Err(PreflightError::new(
                    "run.limit",
                    "$.tools",
                    "全部工具 Schema 总大小超过 1 MiB 上限",
                ));
            }
        }
        let input = compile_schema(&input_schema)
            .map_err(|code| PreflightError::new(code, "$.tools", format!("工具 `{name}` 输入 Schema 编译失败")))?;
        let output = output_schema
            .as_ref()
            .map(compile_schema)
            .transpose()
            .map_err(|code| PreflightError::new(code, "$.tools", format!("工具 `{name}` 输出 Schema 编译失败")))?;
        capabilities.insert(
            alias,
            Capability {
                connection: *index,
                name: name.into(),
                input,
                output,
            },
        );
    }

    // 4. 对所有不依赖前序步骤的静态参数做 Schema 预检，并检查静态输出。
    let steps = card["steps"]
        .as_array()
        .ok_or_else(|| PreflightError::new("run.card", "$.steps", "卡带 steps 字段必须是数组"))?;
    for step in steps {
        let alias = step["tool"]
            .as_str()
            .ok_or_else(|| PreflightError::new("run.card", "$.steps", "步骤缺少 tool 字段"))?;
        let capability = capabilities
            .get(alias)
            .ok_or_else(|| PreflightError::new("run.tool", "$.tools", format!("步骤引用的工具 `{alias}` 未发现")))?;
        if let Some(args) = static_args_fn(step, inputs)
            .map_err(|code| PreflightError::new(code, "$.steps", "静态步骤参数解析失败"))?
        {
            validate_schema(&capability.input, &args).map_err(|code| {
                PreflightError::new(
                    code,
                    "$.steps",
                    format!("步骤 `{}` 的静态参数不符合工具 `{}` 的输入 Schema", step["id"], capability.name),
                )
            })?;
        }
    }
    static_outputs_fn(card, inputs)
        .map_err(|code| PreflightError::new(code, "$.outputs", "静态输出不满足卡带输出类型"))?;

    Ok(capabilities)
}
