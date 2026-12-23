# 节点试跑实验室（C3d）

面向作者与 AI 协同的真实节点试跑引擎，与 `R3a` 正式记录库 **100% 物理隔离**：

- **零污染试跑仓（`<runs_root>-trials/`）**：试跑记录、预览图、`stderr.log`、上游锁定表（`pinned.json`）与人类框选批注（`annotations.json`）均落盘于独立目录，绝不碰 `R3a`。
- **同源沙箱与真实诊断**：复用 `R1` 同一份 `bindings.json` 环境（免整包 `prepare` 与存证），直接返回未脱敏报错、退出码与 `stderr` 尾行；超长输出显式标明截断并支持按 `trial_id` 拉全文。
- **单步 / 级联 / 扫频**：自动继承上游锁定或最近输出，支持 `downstream` 级联与 `sweep` 热子进程批量扫频，主图优先保留。
- **预设裁枝与人工接力**：支持 `preset_id`/`stop_after`/`skipped_steps` 裁枝并注入预设/接力/媒体仓环境变量；遇 `awaiting_human` 暂停回报等待回填；满意后一键转正锁定并追加 `CHANGELOG.md`。
