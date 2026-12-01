# 实例管家（R4d）

每一个长期运行实例一创建出来，就默认配有这间通用小管家，支持自然语言与按钮双控制：

```
自然语言指令 ─▶ 仅组装公开视野(StewardPublicView) ─▶ R2e(MIT rig-agent) ─▶ 宿主硬权限闸门 ─▶ 执行或红牌拦截
```

1. **只看公开账本**：物理上看不见卡带源码、私有提示词和本机密钥，绝不跨实例串记忆。
2. **绝不越界造能力**：读源码、改卡带、写代码、装依赖会被宿主闸门红牌拦截（`steward.boundary_denied`）。
3. **兜底不撒谎**：通过 `diagnose_failure_with_attempts` 按实际执行次数（`attempts_used`）生成中文诊断，明确区分未触发自动重试的不可重试错误（如 `run.storage` / `run.capacity` / `run.inputs` / `run.card_changed`）与真实重试耗尽后的失败；`unknown` 态坚决不盲目重放；内部审批槽锁已做防中毒保护。
