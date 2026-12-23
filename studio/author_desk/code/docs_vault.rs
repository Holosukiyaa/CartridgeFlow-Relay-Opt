//! C3 作者开发台 · 平台原生文档/规则资产仓（docs_vault）扫描与只读预览。

use super::common::find_vault_spec;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

/* ============================================================================
 * 平台原生文档/规则资产仓（kind: "docs_vault"）：
 * 零 HTML 手写，安全扫描卡带内指定目录（如 skill/、docs/、prompts/），
 * 自动生成仓内资产清单与 Markdown/JSON 原生富文本预览。
 * ============================================================================ */

const DOCS_VAULT_MAX_FILES: usize = 100;
const DOCS_VAULT_MAX_BYTES: u64 = 512 * 1024;

fn is_safe_docs_rel_path(rel: &str) -> bool {
    let trimmed = rel.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
        return false;
    }
    for part in trimmed.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
        let upper = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if matches!(
            upper.as_str(),
            "CON" | "PRN" | "AUX" | "NUL"
                | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
                | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
        ) {
            return false;
        }
    }
    true
}

fn docs_file_kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "md" | "markdown" => Some("markdown"),
        "json" => Some("json"),
        "txt" | "yaml" | "yml" => Some("text"),
        _ => None,
    }
}

fn resolve_docs_vault_root(card_dir: &Path, vault: &Value) -> Result<(PathBuf, String), String> {
    let raw_dir = vault["dir"]
        .as_str()
        .or_else(|| vault["asset_dir"].as_str())
        .unwrap_or(".")
        .trim()
        .trim_end_matches(['/', '\\']);
    let card_canon = card_dir
        .canonicalize()
        .map_err(|e| format!("无法定位卡带目录：{e}"))?;
    let target = if raw_dir.is_empty() || raw_dir == "." {
        card_canon.clone()
    } else {
        if !is_safe_docs_rel_path(raw_dir) {
            return Err(format!("非法文档仓目录路径：{raw_dir}"));
        }
        let joined = card_dir.join(raw_dir);
        let canon = joined
            .canonicalize()
            .map_err(|_| format!("文档仓目录不存在：{raw_dir}"))?;
        if !canon.starts_with(&card_canon) {
            return Err("文档仓目录越界，已拒绝访问".to_owned());
        }
        canon
    };
    if !target.is_dir() {
        return Err(format!("文档仓目标不是目录：{raw_dir}"));
    }
    let display_dir = if raw_dir.is_empty() || raw_dir == "." {
        ".".to_owned()
    } else {
        raw_dir.replace('\\', "/")
    };
    Ok((target, display_dir))
}

fn collect_docs_files_recursive(
    base: &Path,
    cur: &Path,
    depth: usize,
    out: &mut Vec<(String, PathBuf, &'static str)>,
) {
    if depth > 4 || out.len() >= DOCS_VAULT_MAX_FILES {
        return;
    }
    let Ok(rd) = fs::read_dir(cur) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if out.len() >= DOCS_VAULT_MAX_FILES {
            break;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            if matches!(name, "node_modules" | "__pycache__" | "out" | "target" | ".git") {
                continue;
            }
            collect_docs_files_recursive(base, &p, depth + 1, out);
        } else if p.is_file() {
            if let Some(kind) = docs_file_kind(&p) {
                if let Ok(rel) = p.strip_prefix(base) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    out.push((rel_str, p, kind));
                }
            }
        }
    }
}

fn extract_doc_title_and_excerpt(kind: &str, name: &str, content: &str, note_override: Option<&str>) -> (String, String) {
    let mut title = String::new();
    let mut excerpt = String::new();
    if kind == "markdown" {
        let mut body = content;
        if let Some(rest) = content.strip_prefix("---\n") {
            if let Some(end) = rest.find("\n---") {
                body = &rest[end + 4..];
            }
        } else if let Some(rest) = content.strip_prefix("---\r\n") {
            if let Some(end) = rest.find("\r\n---") {
                body = &rest[end + 5..];
            }
        }
        for line in body.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with("```") || t == "---" {
                continue;
            }
            if title.is_empty() && t.starts_with("# ") {
                title = t.trim_start_matches('#').trim().to_owned();
                continue;
            }
            if excerpt.is_empty() && !t.starts_with('#') && !t.starts_with('|') {
                excerpt = t
                    .trim_start_matches(['>', '-', '*', ' '])
                    .chars()
                    .take(88)
                    .collect();
                if !title.is_empty() {
                    break;
                }
            }
        }
    } else if kind == "json" {
        if let Ok(v) = serde_json::from_str::<Value>(content) {
            if let Some(t) = v.get("title").or_else(|| v.get("name")).and_then(Value::as_str) {
                title = t.trim().to_owned();
            }
            if let Some(d) = v.get("description").or_else(|| v.get("summary")).and_then(Value::as_str) {
                excerpt = d.trim().chars().take(88).collect();
            }
        }
    }
    if let Some(ov) = note_override.filter(|s| !s.trim().is_empty()) {
        if title.is_empty() {
            title = ov.trim().to_owned();
        } else if excerpt.is_empty() {
            excerpt = ov.trim().to_owned();
        }
    }
    if title.is_empty() {
        title = name.to_owned();
    }
    (title, excerpt)
}

fn docs_sort_priority(rel: &str, kind: &str) -> (u8, usize, String) {
    let lower = rel.to_ascii_lowercase();
    let rank = if lower == "skill.md" || lower.ends_with("/skill.md") {
        0
    } else if lower == "readme.md" || lower.ends_with("/readme.md") {
        1
    } else if kind == "markdown" {
        2
    } else if kind == "json" {
        3
    } else {
        4
    };
    let depth = rel.matches('/').count();
    (rank, depth, lower)
}

pub fn docs_vault_list(cards_root: &Path, card_id: &str, vault_id: &str) -> Result<Value, String> {
    let (card_dir, vault) = find_vault_spec(cards_root, card_id, vault_id)?;
    let (root_dir, display_dir) = resolve_docs_vault_root(&card_dir, &vault)?;
    let file_notes = vault.get("file_notes").and_then(Value::as_object);

    let mut found = Vec::new();
    collect_docs_files_recursive(&root_dir, &root_dir, 0, &mut found);
    found.sort_by_key(|(rel, _, kind)| docs_sort_priority(rel, kind));

    let mut files_json = Vec::new();
    let mut first_active: Option<Value> = None;

    for (rel, abs_path, kind) in found {
        let meta = match fs::metadata(&abs_path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.len() > DOCS_VAULT_MAX_BYTES {
            continue;
        }
        let content = fs::read_to_string(&abs_path).unwrap_or_default();
        let name = abs_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&rel)
            .to_owned();
        let note_override = file_notes
            .and_then(|m| m.get(&rel).or_else(|| m.get(&name)))
            .and_then(Value::as_str);
        let (title, excerpt) = extract_doc_title_and_excerpt(kind, &name, &content, note_override);
        let char_count = content.chars().filter(|c| !c.is_whitespace()).count();

        if first_active.is_none() {
            first_active = Some(json!({
                "rel_path": rel,
                "name": name,
                "kind": kind,
                "title": title,
                "content": content,
                "char_count": char_count,
                "size_bytes": meta.len(),
            }));
        }
        files_json.push(json!({
            "rel_path": rel,
            "name": name,
            "kind": kind,
            "title": title,
            "note": note_override.unwrap_or(&excerpt),
            "char_count": char_count,
            "size_bytes": meta.len(),
        }));
    }

    Ok(json!({
        "vault_id": vault_id,
        "dir": display_dir,
        "total_files": files_json.len(),
        "files": files_json,
        "active_file": first_active,
    }))
}

pub fn docs_vault_read(
    cards_root: &Path,
    card_id: &str,
    vault_id: &str,
    rel_path: &str,
) -> Result<Value, String> {
    if !is_safe_docs_rel_path(rel_path) {
        return Err("非法文档路径，拒绝读取".to_owned());
    }
    let (card_dir, vault) = find_vault_spec(cards_root, card_id, vault_id)?;
    let (root_dir, display_dir) = resolve_docs_vault_root(&card_dir, &vault)?;
    let target = root_dir.join(rel_path.trim());
    let canon = target
        .canonicalize()
        .map_err(|_| format!("文档不存在：{rel_path}"))?;
    if !canon.starts_with(&root_dir) || !canon.is_file() {
        return Err("目标路径越界或不是可读文件".to_owned());
    }
    let Some(kind) = docs_file_kind(&canon) else {
        return Err("仅支持读取 Markdown / JSON / 纯文本文档".to_owned());
    };
    let meta = fs::metadata(&canon).map_err(|e| format!("读取文件属性失败：{e}"))?;
    if meta.len() > DOCS_VAULT_MAX_BYTES {
        return Err(format!("文档体积超过 {} KB 预览上限", DOCS_VAULT_MAX_BYTES / 1024));
    }
    let content = fs::read_to_string(&canon).map_err(|e| format!("读取文档内容失败：{e}"))?;
    let name = canon
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel_path)
        .to_owned();
    let norm_rel = rel_path.trim().replace('\\', "/");
    let note_override = vault
        .get("file_notes")
        .and_then(Value::as_object)
        .and_then(|m| m.get(&norm_rel).or_else(|| m.get(&name)))
        .and_then(Value::as_str);
    let (title, _) = extract_doc_title_and_excerpt(kind, &name, &content, note_override);
    let char_count = content.chars().filter(|c| !c.is_whitespace()).count();
    Ok(json!({
        "ok": true,
        "vault_id": vault_id,
        "dir": display_dir,
        "rel_path": norm_rel,
        "name": name,
        "kind": kind,
        "title": title,
        "content": content,
        "char_count": char_count,
        "size_bytes": meta.len(),
    }))
}
