//! 标准单文件卡带交付包（`.cfcard` / `.zip`）打包器、安全防穿越解包器与运行台一键安装器。
//! - 纯 Rust 实现标准 PKZIP（支持 Store 0 / Deflate 8，零外部命令依赖，Windows / Linux 通用）；
//! - 严格防 Zip-Slip 路径穿越校验（拦截绝对路径、`..` 与盘符）；
//! - 导入时自动调用官方 `CardStore::inspect` 校验 `card.json` 与 `sha256` 指纹，自动注册工具绑定并原子更新 `runtime.json`。

use crate::bootstrap::{build_desktop_card_entry, clean_path_str, copy_dir_recursive, upsert_card_role_bindings};
use cartridgeflow_relay::CardStore;
use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// 导入预览信息（向买家清晰展示卡带名、步骤数、可调插槽数、摘要与是否覆盖已有版本）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageInspectPreview {
    pub source_path: PathBuf,
    pub card_id: String,
    pub title: String,
    pub digest: String,
    pub step_count: usize,
    pub input_count: usize,
    pub preset_count: usize,
    pub file_count: usize,
    pub will_overwrite: bool,
    pub env_key_hints: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageImportOutcome {
    pub card_id: String,
    pub title: String,
    pub digest: String,
    pub installed_dir: PathBuf,
    pub file_count: usize,
}

fn is_safe_archive_rel_path(raw: &str) -> Option<PathBuf> {
    let norm = raw.replace('\\', "/");
    if norm.is_empty() || norm.starts_with('/') || norm.contains(':') {
        return None;
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// 将一个目录打包为标准单文件 `.cfcard`（兼容 PKZIP / Windows 资源管理器 / 任意 Unzip 工具）。
pub fn pack_dir_to_cfcard(src_dir: &Path, dest_archive: &Path) -> Result<usize, String> {
    if !src_dir.is_dir() {
        return Err(format!("待打包目录不存在：{}", clean_path_str(src_dir)));
    }
    if let Some(parent) = dest_archive.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目标目录失败：{e}"))?;
    }

    let mut files: Vec<(String, PathBuf)> = Vec::new();
    fn walk(root: &Path, cur: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
        let mut ents: Vec<PathBuf> = std::fs::read_dir(cur)
            .map_err(|e| format!("遍历目录失败：{e}"))?
            .flatten()
            .map(|e| e.path())
            .collect();
        ents.sort();
        for p in ents {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if matches!(name, "__pycache__" | ".git" | ".DS_Store" | "node_modules") {
                continue;
            }
            if p.is_dir() {
                walk(root, &p, out)?;
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(root)
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, p));
            }
        }
        Ok(())
    }
    walk(src_dir, src_dir, &mut files)?;

    struct CdEntry {
        name_bytes: Vec<u8>,
        crc: u32,
        comp_size: u32,
        uncomp_size: u32,
        method: u16,
        local_offset: u32,
    }

    let mut out = Vec::<u8>::new();
    let mut cd = Vec::<CdEntry>::with_capacity(files.len());

    for (rel_name, abs_path) in &files {
        let raw = std::fs::read(abs_path)
            .map_err(|e| format!("读取打包文件失败（{rel_name}）：{e}"))?;
        let crc = crc32fast::hash(&raw);
        let uncomp_size = raw.len() as u32;
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&raw).map_err(|e| e.to_string())?;
        let deflated = enc.finish().map_err(|e| e.to_string())?;
        let (method, payload): (u16, &[u8]) = if deflated.len() < raw.len() {
            (8, &deflated)
        } else {
            (0, &raw)
        };
        let comp_size = payload.len() as u32;
        let name_bytes = rel_name.as_bytes().to_vec();
        let local_offset = out.len() as u32;

        // Local file header (PK\x03\x04)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&comp_size.to_le_bytes());
        out.extend_from_slice(&uncomp_size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(&name_bytes);
        out.extend_from_slice(payload);

        cd.push(CdEntry {
            name_bytes,
            crc,
            comp_size,
            uncomp_size,
            method,
            local_offset,
        });
    }

    let cd_offset = out.len() as u32;
    for ent in &cd {
        // Central directory header (PK\x01\x02)
        out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version made by
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8
        out.extend_from_slice(&ent.method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&ent.crc.to_le_bytes());
        out.extend_from_slice(&ent.comp_size.to_le_bytes());
        out.extend_from_slice(&ent.uncomp_size.to_le_bytes());
        out.extend_from_slice(&(ent.name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(&0u16.to_le_bytes()); // comment
        out.extend_from_slice(&0u16.to_le_bytes()); // disk start
        out.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        out.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        out.extend_from_slice(&ent.local_offset.to_le_bytes());
        out.extend_from_slice(&ent.name_bytes);
    }
    let cd_size = (out.len() as u32).saturating_sub(cd_offset);

    // End of central directory record (PK\x05\x06)
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(cd.len() as u16).to_le_bytes());
    out.extend_from_slice(&(cd.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    std::fs::write(dest_archive, &out)
        .map_err(|e| format!("写入 .cfcard 包失败：{}", e))?;
    Ok(files.len())
}

/// 安全解包标准 `.cfcard` / `.zip` 归档（含严格 Zip-Slip 防路径穿越与 CRC32 校验）。
pub fn extract_archive_safe(archive_path: &Path, dest_dir: &Path) -> Result<usize, String> {
    let data = std::fs::read(archive_path)
        .map_err(|e| format!("读取卡带包失败（{}）：{e}", clean_path_str(archive_path)))?;
    if data.len() < 22 {
        return Err("不是有效的 .cfcard / .zip 卡带压缩包（文件过短）".into());
    }

    // 从文件尾部定位 End of Central Directory (PK\x05\x06)
    let search_start = data.len().saturating_sub(65_557);
    let eocd_pos = (search_start..=data.len() - 22)
        .rev()
        .find(|&i| &data[i..i + 4] == b"PK\x05\x06")
        .ok_or_else(|| "卡带包损坏或不是标准 ZIP/.cfcard 格式（未找到 EOCD 目录尾）".to_owned())?;

    let read_u16 = |off: usize| -> u16 { u16::from_le_bytes([data[off], data[off + 1]]) };
    let read_u32 = |off: usize| -> u32 {
        u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
    };

    let entry_count = read_u16(eocd_pos + 10) as usize;
    let cd_size = read_u32(eocd_pos + 12) as usize;
    let cd_off = read_u32(eocd_pos + 16) as usize;
    if cd_off.saturating_add(cd_size) > data.len() {
        return Err("卡带包中央目录越界，文件可能不完整".into());
    }

    std::fs::create_dir_all(dest_dir).map_err(|e| format!("创建临时解包目录失败：{e}"))?;
    let mut pos = cd_off;
    let mut extracted = 0usize;

    for _ in 0..entry_count {
        if pos + 46 > data.len() || &data[pos..pos + 4] != b"PK\x01\x02" {
            return Err("卡带包中央目录条目头损坏".into());
        }
        let method = read_u16(pos + 10);
        let expected_crc = read_u32(pos + 16);
        let comp_size = read_u32(pos + 20) as usize;
        let name_len = read_u16(pos + 28) as usize;
        let extra_len = read_u16(pos + 30) as usize;
        let comment_len = read_u16(pos + 32) as usize;
        let local_off = read_u32(pos + 42) as usize;

        if pos + 46 + name_len > data.len() {
            return Err("卡带包文件名长度越界".into());
        }
        let raw_name = String::from_utf8_lossy(&data[pos + 46..pos + 46 + name_len]).to_string();
        pos += 46 + name_len + extra_len + comment_len;

        if raw_name.ends_with('/') || raw_name.ends_with('\\') {
            continue;
        }
        let Some(safe_rel) = is_safe_archive_rel_path(&raw_name) else {
            return Err(format!("安全拦截：卡带包内包含非法越界路径 `{raw_name}`"));
        };
        if local_off + 30 > data.len() || &data[local_off..local_off + 4] != b"PK\x03\x04" {
            return Err(format!("卡带包条目 `{raw_name}` 本地头损坏"));
        }
        let l_name_len = read_u16(local_off + 26) as usize;
        let l_extra_len = read_u16(local_off + 28) as usize;
        let data_start = local_off + 30 + l_name_len + l_extra_len;
        let data_end = data_start.saturating_add(comp_size);
        if data_end > data.len() {
            return Err(format!("卡带包条目 `{raw_name}` 数据区越界"));
        }
        let comp_slice = &data[data_start..data_end];
        let plain: Vec<u8> = match method {
            0 => comp_slice.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(comp_slice);
                let mut buf = Vec::new();
                dec.read_to_end(&mut buf)
                    .map_err(|e| format!("解压条目 `{raw_name}` 失败：{e}"))?;
                buf
            }
            other => {
                return Err(format!("不支持的压缩算法 ({other})，请使用标准 Deflate/Store ZIP"));
            }
        };
        if crc32fast::hash(&plain) != expected_crc {
            return Err(format!("条目 `{raw_name}` CRC32 校验失败，卡带包可能已损坏"));
        }

        let target = dest_dir.join(&safe_rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&target, &plain).map_err(|e| format!("写出条目 `{raw_name}` 失败：{e}"))?;
        extracted += 1;
    }

    Ok(extracted)
}

/// 在解包或用户选中的目录中定位真实 `card.json` 所在根目录（兼容根目录直接含 `card.json` 或单层子目录包裹）。
fn locate_card_dir_in(dir: &Path) -> Result<PathBuf, String> {
    if dir.join("card.json").is_file() {
        return Ok(dir.to_path_buf());
    }
    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("扫描目录失败：{e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort();
    for sd in subdirs {
        if sd.join("card.json").is_file() {
            return Ok(sd);
        }
    }
    Err("卡带包中未找到有效的 `card.json`，请确认这是 CartridgeFlow 导出的卡带包".into())
}

/// 扫描卡带目录源码中声明或引用的常见环境变量密钥名（仅用于向买家提示还需配置哪些 Key）。
fn detect_env_key_hints(card_dir: &Path) -> Vec<String> {
    let candidates = [
        "GEMINI_API_KEY",
        "DEEPSEEK_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "GOOGLE_APPLICATION_CREDENTIALS",
        "VERTEX_PROJECT_ID",
    ];
    let mut found = Vec::new();
    let mut texts = String::new();
    for fname in ["server.py", "card.json", "README.md"] {
        if let Ok(t) = std::fs::read_to_string(card_dir.join(fname)) {
            texts.push_str(&t);
            texts.push('\n');
        }
    }
    if let Ok(ents) = std::fs::read_dir(card_dir.join("rooms")) {
        for ent in ents.flatten() {
            if let Ok(t) = std::fs::read_to_string(ent.path()) {
                texts.push_str(&t);
                texts.push('\n');
            }
        }
    }
    for key in candidates {
        if texts.contains(key) {
            found.push(key.to_owned());
        }
    }
    found
}

/// 预检待导入的卡带包（支持 `.cfcard` / `.zip` 文件或便携目录），零副作用只读预览。
pub fn inspect_package_for_import(
    source_path: &Path,
    runtime_config_path: &Path,
) -> Result<PackageInspectPreview, String> {
    let temp_dir = std::env::temp_dir().join(format!(
        "cf-pkg-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    let (card_root, file_count, cleanup_tmp) = if source_path.is_dir() {
        let root = locate_card_dir_in(source_path)?;
        let cnt = count_files_rec(&root);
        (root, cnt, false)
    } else if source_path.is_file() {
        let cnt = extract_archive_safe(source_path, &temp_dir)?;
        let root = locate_card_dir_in(&temp_dir)?;
        (root, cnt, true)
    } else {
        return Err(format!("所选卡带路径不存在：{}", clean_path_str(source_path)));
    };

    let result = (|| -> Result<PackageInspectPreview, String> {
        let card_raw: Value = std::fs::read_to_string(card_root.join("card.json"))
            .map_err(|e| format!("读取 card.json 失败：{e}"))
            .and_then(|s| serde_json::from_str(&s).map_err(|e| format!("card.json JSON 解析失败：{e}")))?;
        let card_id = card_raw["id"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "card.json 缺少有效的 id 字段".to_owned())?
            .to_owned();
        let title = card_raw["title"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&card_id)
            .to_owned();

        // 走官方 CardStore::inspect 验算规范与精确 sha256 指纹
        let parent_for_store = card_root.parent().unwrap_or(&card_root);
        let rel_card = card_root
            .file_name()
            .map(|n| format!("{}/card.json", n.to_string_lossy()))
            .unwrap_or_else(|| "card.json".into());
        let store = CardStore::open(parent_for_store).map_err(|e| format!("校验卡带规范失败：{e}"))?;
        let inspected = store.inspect(&rel_card, false);
        let digest = inspected["validation"]["digest"]
            .as_str()
            .or_else(|| inspected["digest"].as_str())
            .ok_or_else(|| {
                let err = inspected["error"]["message"]
                    .as_str()
                    .unwrap_or("card.json 未通过规范校验");
                format!("卡带规范校验未通过：{err}")
            })?
            .to_owned();

        let step_count = card_raw["steps"].as_array().map(|a| a.len()).unwrap_or(0);
        let input_count = card_raw["inputs"].as_object().map(|m| m.len()).unwrap_or(0);
        let preset_count = std::fs::read_to_string(card_root.join("presets.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v["presets"].as_array().map(|a| a.len()))
            .unwrap_or(0);

        let rt_doc: Value = std::fs::read_to_string(runtime_config_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null);
        let will_overwrite = rt_doc["cards"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|c| c["id"].as_str() == Some(card_id.as_str())));

        let env_key_hints = detect_env_key_hints(&card_root);

        Ok(PackageInspectPreview {
            source_path: source_path.to_path_buf(),
            card_id,
            title,
            digest,
            step_count,
            input_count,
            preset_count,
            file_count,
            will_overwrite,
            env_key_hints,
        })
    })();

    if cleanup_tmp {
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
    result
}

fn count_files_rec(dir: &Path) -> usize {
    let mut n = 0;
    if let Ok(ents) = std::fs::read_dir(dir) {
        for ent in ents.flatten() {
            let p = ent.path();
            if p.is_dir() {
                n += count_files_rec(&p);
            } else if p.is_file() {
                n += 1;
            }
        }
    }
    n
}

/// 正式将 `.cfcard` / `.zip` / 便携目录导入到客户运行台的 `cards_root` 并原子更新 `runtime.json` 与 `bindings.json`。
pub fn import_package_into_runtime(
    source_path: &Path,
    runtime_config_path: &Path,
) -> Result<PackageImportOutcome, String> {
    let mut rt_doc: Value = std::fs::read_to_string(runtime_config_path)
        .map_err(|e| format!("读取运行台配置失败：{e}"))
        .and_then(|s| serde_json::from_str(&s).map_err(|e| format!("解析 runtime.json 失败：{e}")))?;

    let rt_dir = runtime_config_path
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let cards_root = rt_doc["cards_root"]
        .as_str()
        .map(|s| {
            let p = PathBuf::from(s);
            if p.is_absolute() { p } else { rt_dir.join(p) }
        })
        .unwrap_or_else(|| rt_dir.join("cards"));
    std::fs::create_dir_all(&cards_root).map_err(|e| format!("创建 cards_root 失败：{e}"))?;

    let temp_dir = std::env::temp_dir().join(format!(
        "cf-pkg-import-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    let (src_card_dir, cleanup_tmp) = if source_path.is_dir() {
        (locate_card_dir_in(source_path)?, false)
    } else if source_path.is_file() {
        extract_archive_safe(source_path, &temp_dir)?;
        (locate_card_dir_in(&temp_dir)?, true)
    } else {
        return Err(format!("所选卡带路径不存在：{}", clean_path_str(source_path)));
    };

    let outcome = (|| -> Result<PackageImportOutcome, String> {
        let card_raw: Value = std::fs::read_to_string(src_card_dir.join("card.json"))
            .map_err(|e| format!("读取 card.json 失败：{e}"))
            .and_then(|s| serde_json::from_str(&s).map_err(|e| format!("解析 card.json 失败：{e}")))?;
        let card_id = card_raw["id"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "card.json 缺少有效的 id".to_owned())?
            .to_owned();
        if !cartridgeflow_relay::safe_fs::is_valid_request_id(&card_id) {
            return Err(format!("卡带 ID `{card_id}` 含非法字符，已拒绝安装"));
        }

        let dest_card_dir = cards_root.join(&card_id);
        // 若已存在同 ID 卡带，先安全替换核心文件（保留用户可能已沉淀的 data/、outputs/、vaults/ 资产！）
        let file_count = copy_dir_recursive(&src_card_dir, &dest_card_dir)?;

        // 用官方 CardStore 算出安装后的真实 digest 并生成标准 runtime.json 卡带条目
        let store = CardStore::open(&cards_root).map_err(|e| format!("打开卡带库失败：{e}"))?;
        let inspected = store.inspect(&format!("{card_id}/card.json"), false);
        let entry = build_desktop_card_entry(&cards_root, &card_id, &inspected).ok_or_else(|| {
            let msg = inspected["error"]["message"]
                .as_str()
                .unwrap_or("导入后的 card.json 未通过规范校验");
            format!("导入校验失败：{msg}")
        })?;
        let digest = entry["digest"].as_str().unwrap_or("").to_owned();
        let title = entry["title"].as_str().unwrap_or(&card_id).to_owned();

        // 若卡带自带 server.py，按官方 relay.bindings/1 协议自动补齐 bindings.json 中的角色路由
        let server_py = dest_card_dir.join("server.py");
        if server_py.is_file() && card_raw["tools"].is_object() {
            let bindings_path = rt_doc["bindings"]
                .as_str()
                .map(|s| {
                    let p = PathBuf::from(s);
                    if p.is_absolute() { p } else { rt_dir.join(p) }
                })
                .unwrap_or_else(|| rt_dir.join("bindings.json"));
            let mut bdoc: Value = std::fs::read_to_string(&bindings_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .filter(|v: &Value| v.is_object())
                .unwrap_or_else(|| json!({"schema": "relay.bindings/1", "timeout_ms": 300000, "roles": {}}));
            if !bdoc["roles"].is_object() {
                bdoc["roles"] = json!({});
            }
            if let Some(rmap) = bdoc["roles"].as_object_mut() {
                upsert_card_role_bindings(rmap, &card_raw, &server_py);
            }
            let _ = std::fs::write(
                &bindings_path,
                serde_json::to_string_pretty(&bdoc).unwrap_or_default(),
            );
            if rt_doc["bindings"].is_null() {
                rt_doc["bindings"] = json!(clean_path_str(&bindings_path));
            }
        }

        // 原子更新 runtime.json 的 cards 列表（置顶展示刚导入的新卡带）
        if !rt_doc["cards"].is_array() {
            rt_doc["cards"] = json!([]);
        }
        if let Some(arr) = rt_doc["cards"].as_array_mut() {
            arr.retain(|c| c["id"].as_str() != Some(card_id.as_str()));
            arr.insert(0, entry);
        }
        let tmp_cfg = runtime_config_path.with_extension("json.tmp");
        std::fs::write(
            &tmp_cfg,
            serde_json::to_string_pretty(&rt_doc).unwrap_or_default(),
        )
        .map_err(|e| format!("写入临时 runtime.json 失败：{e}"))?;
        std::fs::rename(&tmp_cfg, runtime_config_path)
            .map_err(|e| format!("原子更新 runtime.json 失败：{e}"))?;

        Ok(PackageImportOutcome {
            card_id,
            title,
            digest,
            installed_dir: dest_card_dir,
            file_count,
        })
    })();

    if cleanup_tmp {
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
    outcome
}
