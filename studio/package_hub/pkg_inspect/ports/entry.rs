//! C2a 整包检查 · 连接入口：组合严格 JSON、安全路径、卡带规则与轨迹记录。

#[path = "../code/impl.rs"]
mod actual;

use crate::{card_rules, safe_fs, strict_json, telemetry::TraceCollector};
use cap_std::{ambient_authority, fs::Dir};
use serde_json::{Value, json};
use std::{fs::File, io::Read, path::Path};

pub use actual::{
    PackageError, PackageSnapshot, check_exact, parse_string_list, validate_desktop_view,
};

const CODE_PATH: &str = "studio/package_hub/pkg_inspect/code/impl.rs";

pub fn read_bounded_json(path: &Path) -> Result<Value, PackageError> {
    let file = File::open(path).map_err(|e| PackageError::new("package.io", format!("打开文件失败：{e}")))?;
    if !file.metadata().map_err(|e| PackageError::new("package.io", e.to_string()))?.is_file() {
        return Err(PackageError::new("package.io", "目标不是普通文件"));
    }
    let mut raw = Vec::new();
    file.take((strict_json::MAX_CARD_BYTES + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(|e| PackageError::new("package.io", format!("读取文件失败：{e}")))?;
    if raw.len() > strict_json::MAX_CARD_BYTES {
        return Err(PackageError::new("package.limit", "配置文件超过 256 KiB 上限"));
    }
    strict_json::parse_card_json(&raw).map_err(|e| PackageError::new("package.json", e.detail))
}

pub fn load_snapshot(root: &Path, trace: Option<&TraceCollector>) -> Result<PackageSnapshot, PackageError> {
    if let Some(t) = trace {
        t.enter("C2a", CODE_PATH, json!({"action": "load_snapshot"}));
    }
    let outcome = (|| {
        let canonical = root
            .canonicalize()
            .map_err(|e| PackageError::new("package.io", format!("目录包路径无法解析：{e}")))?;
        let dir = Dir::open_ambient_dir(&canonical, ambient_authority())
            .map_err(|e| PackageError::new("package.io", format!("无法打开目录包：{e}")))?;
        let parse_json = |raw: &[u8]| strict_json::parse_card_json(raw).map_err(|e| e.detail);
        let canonical_digest = |v: &Value| strict_json::canonical_digest(v).map_err(|e| e.detail);
        let validate_card = |raw: &[u8]| {
            card_rules::validate_card_bytes(raw, trace)
                .map(|c| (c.raw_value, c.digest))
                .map_err(|e| e.internal_reason)
        };
        let is_safe_member = |p: &str| safe_fs::is_safe_relative_path(p, false, true, Some(240));
        let deps = actual::InspectDeps {
            parse_json: &parse_json,
            canonical_digest: &canonical_digest,
            bytes_digest: &strict_json::bytes_digest,
            validate_card: &validate_card,
            is_safe_member_path: &is_safe_member,
            is_symlink: &safe_fs::is_symlink_or_reparse,
            is_ident: &safe_fs::is_valid_identifier,
        };
        actual::load_snapshot_core(canonical, dir, strict_json::MAX_CARD_BYTES, &deps)
    })();
    match &outcome {
        Ok(snap) => {
            if let Some(t) = trace {
                t.exit("C2a", CODE_PATH, json!({"digest": snap.digest, "files": snap.files.len()}));
            }
        }
        Err(e) => crate::telemetry::record_failure(trace, "C2a", CODE_PATH, "C2a", e.code, &e.internal_reason),
    }
    outcome
}

pub fn package_inspect(root: &Path) -> Value {
    package_inspect_traced(root, None)
}

pub fn package_inspect_traced(root: &Path, trace: Option<&TraceCollector>) -> Value {
    match load_snapshot(root, trace) {
        Ok(pkg) => actual::build_inspect_response(&pkg, &strict_json::bytes_digest),
        Err(err) => err.public_response(),
    }
}
