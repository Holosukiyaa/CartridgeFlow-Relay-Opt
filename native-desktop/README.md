# CartridgeFlow 原生双端桌面应用（Pure Rust · GPUI，已冻结备份端）

> **版本路线说明**：自 `v1.0.0-beta.2` 起，主发行桌面端已收敛至 [`../desktop/`](../desktop/)（Tauri 2 + React 19 Calm Studio，`cf-author` / `cf-runtime`）。本目录（`native-desktop` GPUI）**冻结保留为实验/备份端**，不再同步新增 UI 功能，仅保留现有代码与 L1 契约测试以防双倍维护。

> 零 WebView2、零 Electron、零 Chromium 内存膨胀：基于 **Rust + GPUI (`gpui-kit 1.0` / `gpui 0.3`)** 硬件加速渲染（Windows DirectX 11 / Linux Wayland & X11），进程内直调 `cartridgeflow-relay` 后端引擎（`ClientDesk` + `AuthorDesk`）。

## 两个独立原生可执行文件

| 程序 | 职责 | 布局与核心特色 |
|---|---|---|
| `cf-runtime-native` | **客户运行台** | 浅色暖纸精密机械三轨顶栏 + 7 步水平进度条 + 默认收起（0px）左侧管家抽屉（`Ctrl+B`）+ ≥276px 零截断双行左栏轮次列表 + 右侧全宽多模态实拍/Markdown 大舞台；全覆盖 34 个后端 `op` + 6 种 `relay:event` 推送事件 |
| `cf-author-native` | **作者设计台（方案 B）** | 左侧同心圆角「纵向地铁图（零横拉）」+ 左下「共享插槽旋钮板（标签胶囊增删 + 联动高亮消费步骤）」+ 右中 70% 全景单点试跑与实拍批注/并排对比/转正锁定大舞台 + 底部通栏实时日志终端 + 默认收起（0px）ACP AI 代理（`Ctrl+B`）+ `Ctrl+K` 全局命令面板；全覆盖 58 个后端 `op` + 8 种 `relay:agent_event` 事件 |

## 视觉规范红线

- **浅色优先（Warm Paper & Restrained Indigo）**：画布 `#F9F9F7` / 辅栏 `#F5F5F3` / 卡片 `#FFFFFF` / 1px 发丝线 `#E7E7EC` / 炭黑主字 `#24252D` / 克制靛蓝主色 `#5752CE` / 松绿状态点 `#2F7758`，同时支持「暖纸 / 纯白 / 夜间」三档主题本地持久化切换。
- **双端标准原生标题栏**：Windows / Linux 均使用系统原生窗口装饰（右上角原生最小化/最大化/关闭），**绝不绘制任何 macOS 左上角三点**。

## 编译与测试

### Windows (MSVC + DirectX 11)

```powershell
cd native-desktop
cargo test --test ui_parity_contract_tests
cargo build --release --bin cf-runtime-native
cargo build --release --bin cf-author-native
```

一键启动本机实盘双端：

```powershell
..\deploy\windows\launch_native_desks.ps1
```

### Linux (Wayland / X11 + Vulkan)

```bash
# Ubuntu / Debian 依赖示例：
# sudo apt install -y libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev libfontconfig1-dev libssl-dev pkg-config
cd native-desktop
cargo test --test ui_parity_contract_tests
cargo build --release --bins
./target/release/cf-runtime-native --config /path/to/runtime.json
./target/release/cf-author-native --config /path/to/author.json
```

## 功能等值与回归门禁

- 代码级全量功能对照表与黄金路径验收用例见 [ui_rewrite_parity_spec.md](../tests/ui_rewrite_parity_spec.md)。
- 自动化 L1 契约门禁位于 [ui_parity_contract_tests.rs](tests/ui_parity_contract_tests.rs)（验证 34+58 个后端 `op`、6+8 种推送事件、方案 B 纵向地铁与共享插槽拓扑、关键词胶囊、默认偏好与无 macOS 三点红线）。
