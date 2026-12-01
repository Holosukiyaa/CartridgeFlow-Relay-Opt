//! R3b 文件产物库：以单硬链接安全打开来源文件，64KB 流式复制算 SHA-256，无覆盖原子发布并支持逐字节复验。

use cap_std::fs::{Dir, OpenOptions};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    sync::atomic::{AtomicBool, Ordering},
};

pub const MAX_FILES: usize = 16;
pub const MAX_FILE_BYTES: u64 = 16_777_216;
pub const MAX_RUN_BYTES: u64 = 67_108_864;

pub struct ArtifactDeps<'a> {
    pub is_ident: &'a dyn Fn(&str, bool) -> bool,
    pub is_safe_path: &'a dyn Fn(&str) -> bool,
    pub open_checked: &'a dyn Fn(&Dir, &str, bool) -> Result<File, String>,
    pub sync_dir: &'a dyn Fn(&Dir) -> Result<(), String>,
}

fn is_cancelled(cancel: &AtomicBool) -> Result<(), (&'static str, String)> {
    if cancel.load(Ordering::Acquire) {
        Err(("run.cancelled", "产物导入过程中收到取消信号".into()))
    } else {
        Ok(())
    }
}

fn is_valid_media_type(value: &str) -> bool {
    let Some((kind, subtype)) = value.split_once('/') else {
        return false;
    };
    !value.is_empty()
        && value.len() <= 127
        && [kind, subtype].iter().all(|part| {
            !part.is_empty()
                && *part != "*"
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
        })
}

fn exact_keys(value: &Value, fields: &[&str]) -> bool {
    value.as_object().is_some_and(|map| {
        map.len() == fields.len() && fields.iter().all(|k| map.contains_key(*k))
    })
}

fn finish_digest(hash: Sha256) -> String {
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

fn validate_descriptors(files: &[Value], is_ident: &dyn Fn(&str, bool) -> bool) -> Result<u64, String> {
    if files.len() > MAX_FILES {
        return Err("产物文件数量超过上限 16".into());
    }
    let mut total = 0u64;
    for (index, item) in files.iter().enumerate() {
        if !exact_keys(item, &["step_id", "path", "bytes", "media_type", "digest"]) {
            return Err("产物描述对象字段集合不匹配".into());
        }
        let step_id = item["step_id"].as_str().ok_or("step_id 必须是字符串")?;
        if !is_ident(step_id, false) {
            return Err("产物 step_id 不合法".into());
        }
        let expected_path = format!("artifacts/{:04}.bin", index + 1);
        if item["path"].as_str() != Some(expected_path.as_str()) {
            return Err(format!("产物路径必须按序为 {expected_path}"));
        }
        let media = item["media_type"].as_str().ok_or("media_type 必须是字符串")?;
        if !is_valid_media_type(media) {
            return Err("media_type 格式非法".into());
        }
        let size = item["bytes"]
            .as_u64()
            .filter(|n| *n <= MAX_FILE_BYTES)
            .ok_or("单产物大小超过 16 MiB")?;
        total += size;
        if total > MAX_RUN_BYTES {
            return Err("单轮总产物大小超过 64 MiB".into());
        }
        let digest = item["digest"].as_str().ok_or("digest 必须是字符串")?;
        if digest.len() != 71
            || !digest.starts_with("sha256:")
            || !digest.as_bytes()[7..].iter().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
        {
            return Err("产物 SHA-256 摘要格式非法".into());
        }
    }
    Ok(total)
}

pub fn import_artifacts_core(
    source: Option<&Dir>,
    destination: &Dir,
    step: &str,
    value: &Value,
    files: &mut Vec<Value>,
    cancel: &AtomicBool,
    deps: &ArtifactDeps<'_>,
) -> Result<usize, (&'static str, String)> {
    let Some(manifest) = value.get("relay_artifacts") else {
        return Ok(0);
    };
    is_cancelled(cancel)?;
    let items = manifest
        .as_array()
        .ok_or(("run.artifacts", "relay_artifacts 必须是数组".to_owned()))?;
    let source = source.ok_or(("run.artifacts", "当前角色未授权 artifacts_root".to_owned()))?;
    let mut total = validate_descriptors(files, deps.is_ident).map_err(|e| ("run.artifacts", e))?;
    if !(deps.is_ident)(step, false) || items.len() > MAX_FILES - files.len() {
        return Err(("run.artifacts", "产物数量超限或步骤名非法".into()));
    }

    for item in items {
        let path = item["path"].as_str().unwrap_or("");
        let media = item["media_type"].as_str().unwrap_or("");
        if !exact_keys(item, &["path", "media_type"]) || !(deps.is_safe_path)(path) || !is_valid_media_type(media) {
            return Err(("run.artifacts", format!("产物声明项 `{path}` 非法")));
        }
    }
    if items.is_empty() {
        return Ok(0);
    }

    match destination.create_dir("artifacts") {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(("run.storage", format!("创建 artifacts 目录失败：{e}"))),
    }
    let target = destination
        .open_dir("artifacts")
        .map_err(|e| ("run.storage", format!("打开 artifacts 目录失败：{e}")))?;

    let mut imported = 0usize;
    for item in items {
        is_cancelled(cancel)?;
        let src_path = item["path"].as_str().unwrap();
        let mut input = (deps.open_checked)(source, src_path, true)
            .map_err(|e| ("run.artifacts", e))?;
        let name = format!("{:04}.bin", files.len() + 1);
        let temporary = format!("{:04}.tmp", files.len() + 1);
        let mut output = target
            .open_with(&temporary, OpenOptions::new().write(true).create_new(true))
            .map_err(|e| ("run.storage", format!("创建临时产物失败：{e}")))?;
        let mut published = false;
        let step_res = (|| {
            let mut hash = Sha256::new();
            let mut bytes = 0u64;
            let mut buf = [0u8; 65_536];
            loop {
                is_cancelled(cancel)?;
                let count = input
                    .read(&mut buf)
                    .map_err(|e| ("run.artifacts", format!("读取来源产物失败：{e}")))?;
                is_cancelled(cancel)?;
                if count == 0 {
                    break;
                }
                bytes += count as u64;
                if bytes > MAX_FILE_BYTES || total + bytes > MAX_RUN_BYTES {
                    return Err(("run.artifacts", "产物实际体积超过限额".into()));
                }
                output
                    .write_all(&buf[..count])
                    .map_err(|e| ("run.storage", format!("写入产物失败：{e}")))?;
                hash.update(&buf[..count]);
            }
            output
                .flush()
                .and_then(|_| output.sync_all())
                .map_err(|e| ("run.storage", format!("产物刷盘失败：{e}")))?;
            drop(output);
            is_cancelled(cancel)?;
            target
                .hard_link(&temporary, &target, &name)
                .map_err(|e| ("run.storage", format!("无覆盖发布产物失败：{e}")))?;
            published = true;
            target
                .remove_file(&temporary)
                .map_err(|e| ("run.storage", format!("移除临时产物失败：{e}")))?;
            (deps.sync_dir)(&target).map_err(|e| ("run.storage", e))?;
            (deps.sync_dir)(destination).map_err(|e| ("run.storage", e))?;
            is_cancelled(cancel)?;
            files.push(json!({
                "step_id": step,
                "path": format!("artifacts/{name}"),
                "bytes": bytes,
                "media_type": item["media_type"],
                "digest": finish_digest(hash)
            }));
            total += bytes;
            imported += 1;
            Ok(())
        })();
        if step_res.is_err() {
            if published {
                let _ = target.remove_file(&name);
            }
            let _ = target.remove_file(&temporary);
        }
        step_res?;
    }
    is_cancelled(cancel)?;
    Ok(imported)
}

pub fn verify_artifacts_core(destination: &Dir, files: &[Value], deps: &ArtifactDeps<'_>) -> Result<(), String> {
    validate_descriptors(files, deps.is_ident)?;
    for item in files {
        let rel = item["path"].as_str().ok_or("缺少产物 path")?;
        let mut input = (deps.open_checked)(destination, rel, false)?;
        let expected = item["bytes"].as_u64().ok_or("缺少产物 bytes")?;
        if input.metadata().map_err(|e| e.to_string())?.len() != expected {
            return Err(format!("产物 `{rel}` 长度与记录不符"));
        }
        let mut hash = Sha256::new();
        let mut bytes = 0u64;
        let mut buf = [0u8; 65_536];
        loop {
            let count = input.read(&mut buf).map_err(|e| e.to_string())?;
            if count == 0 {
                break;
            }
            bytes += count as u64;
            if bytes > expected {
                return Err(format!("产物 `{rel}` 在读取过程中变大"));
            }
            hash.update(&buf[..count]);
        }
        if bytes != expected
            || input.metadata().map_err(|e| e.to_string())?.len() != bytes
            || item["digest"].as_str() != Some(finish_digest(hash).as_str())
        {
            return Err(format!("产物 `{rel}` 摘要校验不通过"));
        }
    }
    Ok(())
}
