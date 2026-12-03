# 固定卡带运行（T03）

`serve --cards-root <目录>` 仍仅有三项只读工具。显式追加 `--bindings <文件>` 才提供
`relay_run({request_id,path,inputs})`；没有直接执行 CLI、HTTP 入口、默认绑定发现或内置模型。
两侧 MCP 均只支持 stdio / `2025-11-25`，协议编解码、初始化与取消通知由 SDK 处理。

## 启动者授权

绑定文件是 UTF-8 单 JSON，拒绝重复键、未知字段，最多 262144 字节、32 层容器。
以下仅为格式示意；须换成自己信任且真实存在的程序绝对路径，文件存放在产品仓外：

```json
{
  "schema": "relay.bindings/1",
  "roles": {
    "worker": {
      "command": "C:\\trusted-tools\\worker.exe",
      "args": [],
      "tools": ["upper", "wrap"],
      "pass_env": []
    }
  },
  "timeout_ms": 10000
}
```

- `schema`、`roles` 必填；角色 1..16 项，名称沿用卡带角色名称规则。
- 每角色必填 `command`、`args`、`tools`。程序须为绝对路径且是已有普通文件。
- `args` 至多 64 个字符串，逐项直接传入程序，不拼接 shell 命令。
- `tools` 是 1..64 个显式允许的工具名称，沿用卡带工具名规则。
- `pass_env` 默认 `[]`，至多 64 个有效环境变量名；缺少显式请求的变量则启动失败。
- `timeout_ms` 默认 10000，必须是 100..300000 的整数，包括外部握手、发现和业务等待。

启动时校验并快照绑定，合法配置也不预启动工具。子进程工作目录是绑定文件的绝对父目录，
环境仅含必要 OS 项及 `pass_env` 的值，不继承整份环境。请求和卡带不能覆盖这些授权。
无效/不可读配置导致 exit 1，无协议 stdout；错误 CLI 用法 exit 2。诊断不包含本机路径、
绑定值或原始错误；若本机操作者需要排错，可显式设置 `CF_RELAY_DIAG_LOG=<绝对路径>` 将真实根因追加写入该本机 JSONL 文件（绝不泄露给 MCP 响应）。外部程序是启动者信任边界，可能自行访问文件/网络；这不是敌对进程沙箱。

## 请求、预检与值

`request_id` 是 1..128 个 ASCII 字母数字、`_`、`.`、`-`，不同于 JSON-RPC ID。
`path` 沿用只读工具的授权根相对 `.json` 路径规则；`inputs` 必须是对象。
三个字段均必填，额外字段、类型错误和非法 ID 返回协议错误 `-32602`。

运行读取与校验同一份卡带快照，复用原摘要与完整稳定拓扑计划。类型声明解码与类型匹配复用
`card::ValueType`/`card::value_matches`，引用形状复用 `card::decode_reference`；输入/步骤名称的
成员检查仍由静态卡带校验完成，不增加名称规则，literal 内部不作引用解释。全部声明步骤都执行，
包括不通向最终输出的步骤。每步至多一次业务调用，严格串行；不改图、不投影字段、不重试。

输入只接受声明键，required 检查存在性；缺失不等于 null，仅 any 接受 null，不做类型强转。
可选输入缺失时省略使用它的工具参数；工具 Schema 若要求此参数则预检失败。
直接依赖缺失输入的最终输出在调用前拒绝。integer 必须无小数且在安全范围内；
所有数值有限且绝对值不超过 9007199254740991。

首个业务调用前检查全部声明工具的角色、allowlist、真实发现的工具/Schema，以及可完全由
input/literal 求值的参数和最终输出。发现可启动外部进程；保证的是尚无业务调用，而非零副作用。
动态参数只在真实上游结果到达后、调用该步前验证，不以假值或 null 代替。失败停止下游，不能撤销上游。

Schema 使用 jsonschema 0.63.1 的离线 Draft 2020-12 和线性 regex；允许内部 `$ref`，
拒绝外部 HTTP/file 引用与不支持的构造，不联网补 Schema。format 遵循离线验证器默认行为。
每服务工具列表最多 256 项，仅接受单页；有 cursor 或工具名重复时拒绝。
所需 Schema 快照累计最多 1048576 字节。

成功外部响应有 structuredContent 时取完整对象，不看兼容 text；没有时只接受恰好一个 text 块，
原样取字符串，JSON 外观也不解析。其余混合/多媒体内容拒绝。有 outputSchema 时必须给结构化值
并通过校验，不回退 text。卡带 outputs.type 另行校验；isError 或明确 MCP 错误为已知失败。
inputs、每步参数、单步适配值各以紧凑 UTF-8 JSON 限制到 262144 字节/32 层；
累计接收的步骤适配值最多 1048576 字节，不因释放内存重置，不重复计算协议或兼容 text。

## 结果与进程内不重放

响应同时有等价的 structuredContent 和一条 text JSON。包含 `request_id`、可计算时的
`card_digest`/`input_digest`、`status`、按固定计划排序的 `steps:[{id,status}]`。
仅 succeeded 提供 `outputs`；非成功终态含脱敏 `error:{code,path,message}`，不另设顶层 reason。

| status | 含义 | isError |
| --- | --- | --- |
| succeeded | 全部步骤、输出及清理成功 | false |
| running | 同 ID 同指纹的运行仍进行中 | false |
| rejected | 准入前卡带/输入、冲突、忙或容量拒绝 | true |
| failed | 已受理后的确定错误 | true |
| cancelled | 取消时尚未派发业务调用 | true |
| unknown | 可能已派发，未获得确定答复 | true |

步骤状态为 not_started/running/succeeded/failed/unknown；未派发的参数验证失败仍是 not_started。
失败诊断不回显输入/输出、凭据、本机路径或原始外部错误。unknown 保留具体原因，
例如 `run.timeout`、`run.cancelled`、`run.transport`，不能冒充成功或统一抹掉原因。

每进程最多一个活动运行、32 个已受理 ID；所有终态均缓存，不 TTL、不 LRU、不自动淘汰。
卡带摘要 + 规范化 inputs 摘要组成指纹。同 ID 同指纹查询原状态/结果，不再启动外部进程；
同 ID 不同内容冲突。每次仍须重新读取卡带获取摘要，消失的文件不会冒充校验成功。
忙或容量等未受理 ID 可以在条件改变后显式再用。`unknown` **不能自动换新 ID 重做**。

## 取消、EOF 与清理

标准 MCP 取消通知作用于请求；已受理运行由独立管理者持有，不随请求 future 丢失。
超时/取消/断连发生在可能派发之后且没有确定答复时为 unknown；派发前超时为已知失败，
派发前取消为 cancelled。终态只提交一次，正常 RPC 结束的 scope 取消和迟到回复不能覆盖它。

Relay 保留原生 Tokio Child 句柄，取消/超时/EOF 后在共用最多 5 秒预算内确认直接子进程退出。
stdin EOF 通过透明字节流观察立即通知管理者，清理与 SDK 响应 drain 并行，退出 runtime 前等待清理；
EOF 后 Relay 退出最多 6 秒。清理失败/超时保留 `cleanup_unconfirmed`，不能声称完整成功。
管理者 `shutdown()` 只有确认 owner join 且无未确认清理时返回 true；false 或清理等待超时
传递为 `ServeError::CleanupUnconfirmed`，CLI exit 1 并输出固定 `error: cleanup_unconfirmed`，不泄露私密信息。
不承诺杀掉任意后代进程或撤销外部副作用，也不将 exit 0、kill 或取消通知当作业务成功证明。
进程重启/崩溃会丢失内存表；不提供跨重启 exactly-once、持久记录、自动恢复或回滚。

## T04 opt-in differences

The preceding no-persistence/restart statements describe the default mode. Explicit `--runs-root <existing-directory>`
adds only `relay_run_read`, without requiring bindings or making external calls; see the [record contract](record.md).
Durable results add `artifacts` (possibly empty) and committed terminal results include a root-relative `record_path`.
Same-ID replay revalidates disk rather than hiding deletion/corruption behind a cache. Valid intent without a terminal record
reopens unknown/run.interrupted and cannot resume. Each store has 32 permanent accepted IDs; busy/invalid requests take no slot.

Optional role `artifacts_root` is an existing absolute directory, authorized at startup, disjoint from cards-root/runs-root.
Only durable mode interprets `relay_artifacts:[{path,media_type}]` after complete structuredContent adaptation and schema checks.
The complete value is not projected or changed. Import must finish before step success or downstream calls.
Import failure preserves previously completed copies. Cancellation during local import cannot turn a known reply into an unknown
remote result: that step is failed, not running; unknown remains reserved for possible dispatch without a known reply.

## Desktop long-running instance channel note

The strict "1 active run + 32 permanent accepted IDs, no eviction" contract above governs every single-run / MCP `relay_run`
store (`RecordStore::open`). In desktop host mode (`R4`), long-running scheduled/manual instances run on a physically isolated
rolling channel (`<runs_root>-instance-records` via `RecordStore::open_rolling`, with its own `RunManager::new_rolling_persistent`)
so long-running rounds record genuine on-disk `record.json` evidence without competing with or exhausting the 32 permanent
single-run slots. Within each channel, single-run enforces `run.busy`, while long-running instances enforce per-instance mutual
exclusion (`instance.busy`) and cross-restart FIFO eviction of terminal/interrupted slots (never evicting live in-process slots).

Record and copy IO use blocking workers with per-work cancellation flags. Cancellation prevents further business dispatch,
waits remain bounded by the existing five-second cleanup/six-second EOF budgets, and retained handles preserve lock ownership.
In-kernel synchronous calls are not cancellable; incomplete temporary data may remain and unconfirmed IO stays explicit.
Terminal publication follows cleanup attempts, never publishes late success after cancellation, and never falls back to memory success.
run.storage preserves steps and completed artifacts without outputs/record_path; over-4-MiB results attempt a smaller failure record.
