# AI节点适配器（R2e）

这间房把 **MIT 开源轻量 Rust Agent SDK（`rig-core` + `rig-agent 0.47.1`）** 装进带安全护栏的透明盒子，专门负责两件事：

```
任务与受控工具集 ─▶ R2e (rig-agent 有界循环, max_turns ≤ 8) ─▶ 宿主逐项核验候选工具调用 ─▶ 返回结构化结果
```

1. **卡带内 AI 节点**：在作者预先开放的范围内做有界选择或汇总，绝不越出白名单。
2. **给默认实例管家与总控调度 AI（R4d）提供推理引擎与有界循环**：
   - `rig-agent` 有界循环把守所有候选工具调用（内部状态锁防中毒）。
   - 支持多轮外部模型直连（`call_external_llm_messages` + `ping_external_llm`，兼容 OpenAI-Compatible 与 Anthropic 协议，适配 DeepSeek / 中转站 / OpenAI / Anthropic / 本地 Ollama）。
   - 支持可选**空目录只读沙箱外部 Agent CLI 驱动**（`probe_runtime_agent_drivers` / `call_sandboxed_agent_driver`，支持 `agy` ACP v1、`claude-code`、`codex`、`gemini-cli` 与自定义命令）：固定在空沙箱目录执行、零 MCP 挂载、ACP 协议层自动拒绝一切 `session/request_permission` 越权申请并计数。
3. **可选外部 HTTPS 调用加固**：密钥与 Header 仅通过 `curl -K -` 标准输入传入，并经 `curl_escape_strict` 严格拦截 `\r`/`\n`/`\0` 防止配置指令注入；请求体依次尝试 `temp_dir` / `LOCALAPPDATA\CartridgeFlow\tmp` / 用户目录等可写临时目录写入 PID + 原子序号隔离临时文件（避免 Windows `TEMP` 不可写导致 `os error 5`）并在作用域结束时 RAII 自动清理；Windows 下使用 `CREATE_NO_WINDOW` 静默执行不闪黑框。
