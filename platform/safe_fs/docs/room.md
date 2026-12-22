# 安全路径与系统原语（B4）

所有和操作系统文件系统打交道的危险动作——查路径、防软链、防目录重叠、单硬链接核验、原子改名——全都收口在这间安全底座房里：

```
路径 / 文件操作 ─▶ 查标识符与相对路径 ─▶ 拦 Windows 保留设备名 ─▶ 拒软链接/重解析点 ─▶ 刷盘与无覆盖原子发布
```

- **Windows 安全原语**：拦截 `CON/PRN/AUX/NUL/COM1..9/LPT1..9`、`CONIN$`、`CONOUT$` 及上标变体；使用显式 `#[repr(C)] ByHandleFileInformation` 读取硬链接数，消除魔数下标，`MoveFileW` 失败附带 `last_os_error()`；收口全工程唯一的单文件原子替换原语 `atomic_write_bytes_replace`（Windows `MoveFileExW` + `WRITE_THROUGH`，非 Windows `rename`）。
- **Linux 跨架构兼容**：`renameat2` FFI 使用 `std::ffi::c_char`（兼容 x86_64 与 ARM64）及具名常量 `AT_FDCWD / RENAME_NOREPLACE`，失败返回完整 OS errno。
