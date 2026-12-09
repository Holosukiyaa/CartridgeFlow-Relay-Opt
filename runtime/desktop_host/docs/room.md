# 运行实例与管家（R4）

这间房是双桌面背后的总控车间，内部按单一状态机边界拆为五间子房协同运转：

- **R4e 单次运行会话**：专管桌面端单次运行，落盘至主 `R3a` 32 永久槽位（与长期实例通道隔离，互不阻塞也不互占槽位；每个通道内部均保持单活动运行）。
- **长期实例独立滚动存证**：使用 `R2::new_rolling_persistent` + 同级 `<runs_root>-instance-records` 滚动存证库，每轮真实落盘 `record.json` 与产物导入，严格只有存在 `record_path` 时才标 `verified`（绝不虚报），并把每轮 `integrity` / `record_path` 与 `rolling_vault` 状态同步写入独立实例记忆供 `R5` 客户运行台展示，同时支持无限轮次不撞 32 槽天花板。
- **双层实例管理 AI、定时热改、确认卡片与主动值班简报**：新增 `instance_update_trigger`（按 `R4a` 上下界即时更新手动/定时计划）、`steward_history`、`steward_confirm_proposal`（确认瞬间基于最新实例状态二次复验硬闸门）、`steward_ack_briefing`、`fleet_overview`、`fleet_ask` 与 `steward_engine_get/save/test`；轮次失败、`unknown` 或重开漏跑达阈值时自动生成 `OnDutyBriefing` 并落盘到本实例 `steward_state.json`，供桌面端、无头网页与 `B6` 邮件通知共同消费。
- **同实例并发互斥、跨实例串行排队、实时步骤推送、暂停保护与精准诊断**：同实例已有在途轮次时新触发直接拒为 `instance.busy`（绝不误取消正在跑的轮次）；不同实例同时到点或并发唤醒通过 `instance_exec_queue` 按序排队执行，避免撞底层单活 `run.busy` 漏跑；长期实例执行期间通过 `instance_running` / `instance_step` 实时广播每步进度供桌面与无头网页显示；`read()` 同时查询主保险库与长期实例滚动存证库确保读回 `verified`；关窗时并发排空双通道；轮次收尾通过 `R4b::update` 局部合并字段，坚决保留运行期间点下的 `Paused` 状态，并把实际 `attempts_used` 传入 `R4d::diagnose_failure_with_attempts` 防止虚报重试次数；同时向 `C3` 只读暴露当前配置的 `bindings_path()` 供真实单步试跑复用同源环境。
