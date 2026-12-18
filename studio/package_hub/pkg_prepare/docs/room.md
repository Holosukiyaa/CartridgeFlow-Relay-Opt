# 本机准备（C2b）

把便携卡带变成这台电脑上可直接运行的目录，必须经过这间房的“指纹比对 + 本机签字授权”两道关。

```
C2a 内存快照 ─▶ 比对整包指纹 ─▶ 核对 local.json 授权 ─▶ 临时区写盘 ─▶ 调 R1 自检 ─▶ 原子改名发布
```

比如印刷报价卡带需要 `pricing` 角色的 `quote` 工具；如果 `local.json` 里没放行该角色/工具，这里会立刻报 `package.authority` 拒绝生成。操作者也可在 `local.json` 显式授权可选的 `timeout_ms`（100..=1800000，最高 30 分钟）与角色级 `artifacts_root`（`"auto"` 自动建隔离的 `stage-artifacts/`，或填已存在的绝对目录，交 `R1` 防重叠校验），无需准备后再手改 `bindings.json`。

整个写入都在旁边的临时目录里完成，同步生成 `author.json`、`runtime.json` 与供外部 AI 直连 `author-mcp` / `C3d` 试跑台的 `.mcp.json`，最后用操作系统无覆盖原子改名一步到位；中途出错或目标目录已存在绝不破坏现有文件（失败根因经 `B5::record_failure` 写入可选的本机 `CF_RELAY_DIAG_LOG`）。
