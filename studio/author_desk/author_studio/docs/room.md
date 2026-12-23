# 卡带编排与导出（C3a）

负责作者草稿校验、便携目录卡带包导出、骨架创建、安全删除与零停机版本槽部署：

1. **草稿体检**：调用 `C1` + `C2a` 视图规则实时校验草稿，拦截死循环（`card.cycle`）与非法引用。
2. **公开边界与导出**：按作者标注的对外公开/锁定字段生成 `manifest.json`，将 `card.json`、`README.md` 及同目录伴随脚本/外挂仓资产（上限 96 个）写入独立导出目录，紧接调 `C2a` 复验整包 `sha256:` 摘要，绝不污染源目录与 `R3a`。
3. **骨架新建与安全删卡带**：`scaffold_starter_card` 一句话生成立即可跑的 Python stdio MCP 骨架并补全 `bindings.json`；`delete_card_from_workspace` 严校路径后删除指定卡带子目录并清理 `author.json` 与孤儿角色，绝不动其他卡带或 `cards_root`。
4. **不可变版本槽部署（`deploy_draft_to_runtime`）**：先归档到 `_releases/<card_id>/<rev_id>/` 并重定向生产 `bindings.json`（严禁覆盖 `data/` 等运行态库）；运行台活跃时写 `pending_release.json` 待轮次边界无感切槽，实现开发态与生产态解耦与随时回滚。
