//! R5 客户运行台 · 零命令行本机环境体检与白名单密钥管理。

use serde_json::{Value, json};
use std::{fs, process::Command};

// ==================== R5 零命令行本机环境与密钥体检面板 ====================

fn mask_secret_preview(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = t.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_owned();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••{tail}")
}

fn read_local_env_key(var_name: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let content = fs::read_to_string(dir.join("local.env")).ok()?;
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && k.trim() == var_name
        {
            let val = v.trim().trim_matches('"').trim();
            if !val.is_empty() {
                return Some(val.to_owned());
            }
        }
    }
    None
}

fn read_hkcu_env_key(var_name: &str) -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("reg")
            .args(["query", "HKCU\\Environment", "/v", var_name])
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.contains(var_name) {
                    if let Some(pos) = line.find("REG_SZ") {
                        let val = line[pos + 6..].trim();
                        if !val.is_empty() {
                            return Some(val.to_owned());
                        }
                    } else if let Some(pos) = line.find("REG_EXPAND_SZ") {
                        let val = line[pos + 13..].trim();
                        if !val.is_empty() {
                            return Some(val.to_owned());
                        }
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = var_name;
    }
    None
}

fn resolve_runtime_key_status(var_name: &str) -> (bool, String, &'static str) {
    if let Some(v) = read_hkcu_env_key(var_name) {
        return (true, mask_secret_preview(&v), "Windows 用户环境");
    }
    if let Some(v) = read_local_env_key(var_name) {
        return (true, mask_secret_preview(&v), "便携 local.env");
    }
    if let Ok(v) = std::env::var(var_name) {
        let t = v.trim();
        if !t.is_empty() {
            return (true, mask_secret_preview(t), "当前进程环境");
        }
    }
    (false, String::new(), "未配置")
}

fn probe_cli_version(bin: &str, arg: &str) -> (bool, String) {
    let mut cmd = Command::new(bin);
    cmd.arg(arg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    match cmd.output() {
        Ok(out) if out.status.success() => {
            let txt = String::from_utf8_lossy(&out.stdout);
            let err = String::from_utf8_lossy(&out.stderr);
            let first = txt
                .lines()
                .chain(err.lines())
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("已就绪");
            let short: String = first.chars().take(46).collect();
            (true, short)
        }
        _ => (false, "未检测到".to_owned()),
    }
}

fn probe_headless_browser() -> (bool, String) {
    #[cfg(windows)]
    {
        use std::path::{Path, PathBuf};
        let mut cands = vec![
            (
                "Chrome",
                PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            ),
            (
                "Chrome",
                PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
            ),
            (
                "Edge",
                PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            ),
            (
                "Edge",
                PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
            ),
        ];
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            cands.push((
                "Chrome",
                Path::new(&local).join(r"Google\Chrome\Application\chrome.exe"),
            ));
            cands.push((
                "Edge",
                Path::new(&local).join(r"Microsoft\Edge\Application\msedge.exe"),
            ));
        }
        for (name, p) in cands {
            if p.is_file() {
                return (true, format!("{name} 无头取证已就绪"));
            }
        }
    }
    for (label, bin) in [
        ("Chrome", "google-chrome"),
        ("Chromium", "chromium"),
        ("Edge", "msedge"),
    ] {
        let (ok, _) = probe_cli_version(bin, "--version");
        if ok {
            return (true, format!("{label} 无头取证已就绪"));
        }
    }
    (false, "未检测到 Chrome / Edge".to_owned())
}

/// 探测运行台零命令行环境与核心密钥就绪状态（绝不回传任何明文密钥）。
pub fn runtime_env_health() -> Value {
    let (ds_ok, ds_mask, ds_src) = resolve_runtime_key_status("DEEPSEEK_API_KEY");
    let (gm_ok, gm_mask, gm_src) = resolve_runtime_key_status("GEMINI_API_KEY");
    let (br_ok, br_detail) = probe_headless_browser();
    let (ff_ok, ff_detail) = probe_cli_version("ffmpeg", "-version");
    let (py_ok, py_detail) = probe_cli_version(if cfg!(windows) { "python" } else { "python3" }, "--version");
    let (nd_ok, nd_detail) = probe_cli_version("node", "--version");

    let all_core_ready = (ds_ok || gm_ok) && py_ok;
    let missing_count = [!ds_ok, !gm_ok, !br_ok, !ff_ok, !py_ok, !nd_ok]
        .into_iter()
        .filter(|x| *x)
        .count();

    json!({
        "ok": true,
        "all_core_ready": all_core_ready,
        "missing_count": missing_count,
        "keys": [
            {
                "id": "DEEPSEEK_API_KEY",
                "label": "DeepSeek API Key",
                "usage": "驱动运行台 AI 值班管家、联网搜索与新闻主编提炼打分",
                "configured": ds_ok,
                "masked": ds_mask,
                "source": ds_src,
            },
            {
                "id": "GEMINI_API_KEY",
                "label": "Google Gemini API Key",
                "usage": "驱动 Nano Banana 分镜生图、多模态审图与双模型红线质检",
                "configured": gm_ok,
                "masked": gm_mask,
                "source": gm_src,
            }
        ],
        "tools": [
            { "id": "browser", "label": "无头实拍浏览器", "ready": br_ok, "detail": br_detail },
            { "id": "ffmpeg", "label": "FFmpeg 视频合成", "ready": ff_ok, "detail": ff_detail },
            { "id": "python", "label": "Python 3 运行时", "ready": py_ok, "detail": py_detail },
            { "id": "node", "label": "Node.js 渲染运行时", "ready": nd_ok, "detail": nd_detail },
        ]
    })
}

fn write_local_env_updates(updates: &[(&str, Option<&str>)]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("定位程序目录失败：{e}"))?;
    let dir = exe.parent().ok_or_else(|| "定位程序父目录失败".to_owned())?;
    let env_path = dir.join("local.env");
    let existing = fs::read_to_string(&env_path).unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    let mut handled: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for raw_line in existing.lines() {
        let trimmed = raw_line.trim().trim_start_matches('\u{feff}');
        if !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && let Some((k, _)) = trimmed.split_once('=')
        {
            let key = k.trim();
            if let Some((_, new_val)) = updates.iter().find(|(uk, _)| *uk == key) {
                handled.insert(key.to_owned());
                if let Some(v) = new_val {
                    lines.push(format!("{key}={v}"));
                }
                continue;
            }
        }
        lines.push(raw_line.to_owned());
    }
    for (k, new_val) in updates {
        if !handled.contains(*k)
            && let Some(v) = new_val
        {
            lines.push(format!("{k}={v}"));
        }
    }
    let mut body = lines.join("\n");
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    fs::write(&env_path, body).map_err(|e| format!("写入便携 local.env 失败：{e}"))
}

/// 一键保存或清空白名单密钥（同时持久化到 Windows 用户级 `HKCU\Environment` 与程序同目录 `local.env`，无需敲命令行或重启电脑）。
pub fn runtime_env_save_keys(patch: &Value) -> Result<Value, String> {
    const ALLOWED: [&str; 2] = ["DEEPSEEK_API_KEY", "GEMINI_API_KEY"];
    let mut updates: Vec<(&'static str, Option<String>)> = Vec::new();

    for key in ALLOWED {
        let clear_flag = patch
            .get(&format!("clear_{key}"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if clear_flag {
            updates.push((key, None));
            continue;
        }
        if let Some(raw_val) = patch.get(key).and_then(Value::as_str) {
            let trimmed = raw_val.trim();
            if trimmed.is_empty() || trimmed.contains('•') {
                continue;
            }
            if trimmed.len() > 512 || trimmed.contains(['\r', '\n', '\0']) {
                return Err(format!("{key} 格式不合法"));
            }
            updates.push((key, Some(trimmed.to_owned())));
        }
    }

    if updates.is_empty() {
        return Ok(runtime_env_health());
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for (k, val_opt) in &updates {
            let mut cmd = Command::new("reg");
            match val_opt {
                Some(v) => {
                    cmd.args(["add", "HKCU\\Environment", "/v", k, "/t", "REG_SZ", "/d", v, "/f"]);
                }
                None => {
                    cmd.args(["delete", "HKCU\\Environment", "/v", k, "/f"]);
                }
            }
            cmd.creation_flags(0x0800_0000);
            let _ = cmd.output();
        }
    }

    let borrowed: Vec<(&str, Option<&str>)> = updates
        .iter()
        .map(|(k, v)| (*k, v.as_deref()))
        .collect();
    let _ = write_local_env_updates(&borrowed);

    let saved_deepseek = updates
        .iter()
        .any(|(k, v)| *k == "DEEPSEEK_API_KEY" && v.is_some());
    let mut health = runtime_env_health();
    if let Some(obj) = health.as_object_mut() {
        obj.insert("saved_deepseek".into(), Value::Bool(saved_deepseek));
    }
    Ok(health)
}
