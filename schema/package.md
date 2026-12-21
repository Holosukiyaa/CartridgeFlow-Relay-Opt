# relay.package/1：目录卡带与本机准备（R2A）

包是目录，不是 ZIP/安装器或新执行语言。`card` 仍遵守 [relay.card/1](card.md)，运行复用原核心与 R1 双桌面。
包可携带独立业务实现、资产及依赖说明；作者请求不等于操作者授权。

## manifest.json（UTF-8，无 BOM）

根对象必须且仅有 `schema,card,files,dependencies,roles,view`；schema 为 `relay.package/1`。
固定结构拒绝多余字段，JSON 拒绝重复键；卡片另按原严格校验器检查。

| 字段 | 契约 |
| --- | --- |
| `card` | `files` 中的相对 `.json` 成员，内容仍为 `relay.card/1` |
| `files` | 1..64 个相对文件路径；不含 manifest.json；不自动收录目录杂物 |
| `dependencies` | 0..16 个逻辑依赖名 → 人工准备说明，可注明测试版本、库及外置资产需求 |
| `roles` | 逻辑角色 → `{source,args,tools,pass_env}`，覆盖 card 所需角色/工具 |
| `source` | 单键 `{dependency:逻辑依赖名}` 或 `{file:列举的程序成员}` |
| `args` | 参数数组，每项仅 `{literal:字符串}` 或 `{file:列举成员}` |
| `tools` / `pass_env` | 申请的原始工具名 / 环境变量名数组，不可自授本机权限 |
| `view` | `{inputs,fixed_inputs,outputs}`，沿用 [原生桌面配置格式](../native-desktop/README.md) |

成员只能用 ASCII 字母、数字、`_ . - /`；包根所在的外层目录可有中文和空格。
拒绝绝对路径、`..`/`.`/空组件、反斜杠、ADS、设备名、尾点/空格、大小写碰撞、文件/祖先冲突及链接/reparse。
为能直接打开 R1 桌面，card title 至多 120 字符；公开默认值/固定输入须符合 card 类型和必填声明，view 内所有数字绝对值不超过 9007199254740991。
manifest 最大 256 KiB；每成员最大 16 MiB，成员总计最大 64 MiB。只受检、复制列举成员，不保证遍历整个源目录。
读取限于显式包根；inspect 与 prepare 各自形成同份有界字节快照，不先校验再重新读取复制。

整体摘要为 `{manifest:<解析后的值>,files:[{path,bytes,digest},...]}` 按对象键递归排序、
成员按 path 排序后，紧凑 UTF-8 JSON 的 SHA-256；成员 digest 是原始 bytes 的 SHA-256。
摘要表示为 `sha256:<小写十六进制>`。这沿用 serde_json 规范化方式，不声称 RFC8785；不让作者手算 hash。
移位、manifest 空白/对象键序不改变摘要；成员字节或清单语义改变会改变摘要。

## CLI / Rust API

```text
cartridgeflow-relay package inspect <package-root>
cartridgeflow-relay package prepare <package-root> --digest <digest> --local <absolute-local-json> --out <absolute-new-directory>
```

`package_inspect(&Path) -> serde_json::Value`、`package_prepare(&Path, &str, &Path, &Path) -> Value` 从根库导出；模块私有。
inspect 成功返回 `ok=true,schema=relay.package-inspection/1,digest,card_digest,files,dependencies,roles`。
prepare 成功返回 `ok=true,schema=relay.package-prepared/1,digest,author_config,runtime_config,mcp_config`，后三项为绝对本机路径。
失败为 `{"ok":false,"error":{"code":"package.*","path":"$...","message":"固定脱敏说明"}}`；
CLI 成功 0、操作拒绝/失败 1、用法错误 2。不要把失败响应或仅静态检查当作成功部署/执行。

## local.json：由操作者在分发包之外建立

下面**只有占位符，不是批准的本机授权**。先审阅包及依赖，自行替换绝对路径；不要复制此文件入分发包。
示例对应 [印刷报价包](../examples/packages/print-quote/README.md)：

```json
{
  "schema": "relay.package-local/1",
  "programs": {
    "python": {"command": "<ABSOLUTE_EXISTING_PYTHON_EXE>", "args": []}
  },
  "grants": {
    "printer": {"tools": ["quote_print"], "pass_env": []}
  },
  "bundled_programs": []
}
```

`programs` 显式选择已有绝对程序路径及固定前置 args；其后接包的 args。
只有 `{file:...}` 展开成目标 payload 内绝对路径，literal 原样传入；不经 shell、变量插值或 PATH 搜索。
`source=file` 还必须在 `bundled_programs` 逐路径批准；通过 Python 解释包内脚本仍须操作者审阅整个包摘要。
角色工具/环境请求必须全部获 grants 许可，生成 bindings 不带额外授权工具/环境；缺依赖映射/文件拒绝。
注意：`prepare` 在发布前会直接触发一次 `R1` 绑定自检，因此任何被 `manifest.json` 申请的 `pass_env` 变量在执行 `prepare` 当下就必须在宿主环境中已设置（否则返回 `package.authority`）。
若存在任意非空 `pass_env`，`prepare` 生成的 `bindings.json` 默认写入 `"timeout_ms": 180000`（合法范围 `100..=300000`）；操作者也可直接在 `local.json` 顶层显式声明可选 `"timeout_ms"`（`100..=300000`），并在对应角色 grant 下声明可选 `"artifacts_root"`（`"auto"` 表示在目标目录内自动创建与 `payload`/`runs` 隔离的 `stage-artifacts/`，或填写已存在的绝对目录），由 `prepare` 在发布前统一经 `R1` 校验生成，无需手改 `bindings.json`。
若卡带工具在受管子进程（最小化 `R1` 环境变量）内拉起无头 Chrome/Edge 仅渲染本地 SVG/HTML，建议显式传入 `--no-sandbox` 避免 Windows 沙箱初始化崩溃。
依赖说明不是安装/版本求解规则；本票只核对映射及文件存在，不证明 Python 库或其他工具版本可用。
操作者排错时可设置 `CF_RELAY_DIAG_LOG=<绝对路径>`，将 `C2a/C2b/R1/R2` 的真实内部失败原因追加写入本机 JSONL，不影响对外脱敏响应。
角色 cwd 是原 bindings 所在目录；脚本通过 `__file__` 或显式 file 参数找资产，不依赖启动 cwd。

## 准备结果、失败与信任边界

完整校验摘要、成员、card、view、映射和授权后才写新目标；拒绝已有目标与源包内目标，不改作者源包。
结果为 `payload/` 快照（含 manifest）、`bindings.json`、`author-runs/`、`runtime-runs/`、`author.json`、`runtime.json`、`.mcp.json`（以及启用 `"artifacts_root": "auto"` 时的 `stage-artifacts/`）。其中 `.mcp.json` 仅供本机外部 AI 客户端一键挂载 `author-mcp`（含 `C3d` 试跑台）与 `serve`，不透传给客户运行台。
两运行根独立；title/id/card digest 从已校验 card 派生；配置与 bindings 沿用原格式。
成功后用 `cf-author-native.exe --config <目标/author.json>` / `cf-runtime-native.exe --config <目标/runtime.json>` 启动。
本机配置含绝对路径，不是可直接换机器的分发物；搬包后重新 inspect/授权/prepare。

inspect/prepare 从不启动程序、安装器、版本探针或模型，也不自动重试/覆盖。
写入先到受控暂存，成功才发布配置；写入失败不返回成功配置，不递归删除调用者数据，可能保留可识别失败暂存。
摘要仅证明检查/准备字节一致，不证明作者可信，不是签名、加密、OS 沙箱或部署后逐次运行代码 hash 检查。
MCP 程序仍具本机账户权限，工具白名单不限制其内部行为；公开 view 也不保护同账户直接读取本机源码/资产。
不得向客户透传 inspect、原始 manifest 或本机配置；客户仅获取原 R1 明确公开的标量叶字段。
R2A 不调用业务模型；手写样例不证明旧 T05 / R2B 真实外部 AI 制卡完成，后者仍待独立授权验收。
