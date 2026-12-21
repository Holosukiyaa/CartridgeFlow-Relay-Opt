use std::path::{Path, PathBuf};
use std::process::Command;

fn find_windows_rc() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where").arg("rc.exe").output() {
        if out.status.success() {
            if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(line.trim());
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_root) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for ver in versions.into_iter().rev() {
            let cand = ver.join("x64").join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn compile_icon_res(rc_exe: &Path, out_dir: &Path, ico_path: &Path, stem: &str) -> Option<PathBuf> {
    if !ico_path.is_file() {
        return None;
    }
    let rc_file = out_dir.join(format!("{stem}.rc"));
    let res_file = out_dir.join(format!("{stem}.res"));
    let escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
    // GPUI Windows 平台在 gpui_platform_windows::platform::load_icon 中固定读取 Resource ID = 1
    let rc_body = format!("1 ICON \"{escaped}\"\r\n");
    std::fs::write(&rc_file, rc_body).ok()?;

    let status = Command::new(rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .ok()?;
    if status.success() && res_file.is_file() {
        Some(res_file)
    } else {
        None
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/cf-author.ico");
    println!("cargo:rerun-if-changed=assets/icons/cf-runtime.ico");

    // Windows MSVC 默认主线程栈仅 1MB，GPUI 桌面端布局树在 Debug 模式下较深，
    // 按 Zed 官方 Windows 惯例预留 16MB 栈空间，彻底杜绝栈溢出。
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/STACK:16777216");
    }

    // 为作者设计台与客户运行台分别嵌入独立的多分辨率 Windows .ico 资源（资源 ID 1 同时驱动 EXE、任务栏与标题栏图标）。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
        if let Some(rc_exe) = find_windows_rc() {
            let author_ico = manifest_dir.join("assets/icons/cf-author.ico");
            if let Some(res) = compile_icon_res(&rc_exe, &out_dir, &author_ico, "cf-author-icon") {
                println!("cargo:rustc-link-arg-bin=cf-author-native={}", res.display());
            }
            let runtime_ico = manifest_dir.join("assets/icons/cf-runtime.ico");
            if let Some(res) = compile_icon_res(&rc_exe, &out_dir, &runtime_ico, "cf-runtime-icon") {
                println!("cargo:rustc-link-arg-bin=cf-runtime-native={}", res.display());
            }
        }
    }
}
