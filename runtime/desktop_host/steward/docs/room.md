# 实例管家与总控调度 AI（R4d）

运行台采用**双层隔离 + 100% 契约驱动**的 AI 实例管理架构，零业务关键词写死：

```
单实例指令 / 总控指令 ─▶ 脱敏视野(StewardPublicView / FleetPublicView) ─▶ 大脑(默认轻量直连 API / 离线契约 / 可选空沙箱外部 Agent)
                                                                                 └─▶ R2e(MIT rig-agent) ─▶ 宿主硬权限闸门 ─▶ 直执行 / 待确认操作卡片 / 红牌拦截
```

1. **双层严格隔离**：
   - **单实例专属管家**：只看当前实例的公开字段契约（`PublicInputSpec`：`key`/`label`/`choices`/`default`/`max_chars`）、公开日志、独立记忆摘要与本实例独立对话流；物理隔绝源码、私有提示词、本机密钥与其他实例记忆。
   - **运行台总控调度 AI**：仅读跨实例脱敏公开状态摘要（`FleetPublicView`）与卡带公开目录，绝不接触任何单实例记忆本或私密对话；支持全局健康巡检、按契约新建实例（`CreateInstance`）以及把写操作路由到目标实例（`RouteToInstance`，仍须过目标实例硬权限闸门）。
2. **双模式大脑 + 宿主硬闸门**：默认采用轻量模型直连（DeepSeek / OpenAI 兼容中转站 / Anthropic / 本地 Ollama，未填密钥时自动降级为零付费离线契约解析器）；高级用户可选切换至空目录只读沙箱外部 Agent CLI（`agy`/`claude`/`codex`/`gemini`/自定义）。无论使用哪种大脑，前置红线检测与宿主硬闸门一律强制生效。
3. **操作风险分级、多形态决策兼容与二次确认卡片**：只读查询与诊断直出；`parse_llm_steward_decision` 完整兼容嵌套动作对象、扁平动作字符串及常见动作别名（含限时 `run_for_secs` 与定量 `max_rounds`），并通过 `unwrap_llm_reply_fallback` 确保绝不向前端气泡泄露原始 JSON；高风险/结构性操作默认生成待确认提案卡片，并在用户点击确认瞬间基于实例最新状态**二次复验硬闸门**。
4. **主动值班诊断简报、预算感知软异常看门狗与周期复盘优化 Loop**：除失败重试耗尽、`unknown` 与漏跑达阈值 3 条硬触发钩子外，内置预算感知软异常看门狗（`evaluate_soft_anomaly_with_budget`：自动分离极短静默跳轮与实际工作轮次，仅在超过排程预算阈值时告警，避免误报 `succeeded` 轮次）与周期复盘优化 Loop（`compute_reflection_outcome`：沉淀统计与建议至 `memory.facts` 并按需起草优化提案卡片）；密钥解析支持进程环境、Windows `HKCU\Environment` 与便携 `local.env` 三级实时回退。
