//! 作者设计台核心状态模型、日志流、试跑解析（兼容 steps[].output / data_trace / media_links）、Bbox 批注框与草稿构造器。

use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorLogLevel {
    Info,
    Ok,
    Warn,
    Err,
}

#[derive(Debug, Clone)]
pub struct AuthorLogEntry {
    pub time: String,
    pub step_id: String,
    pub level: AuthorLogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorLogFilter {
    All,
    Info,
    Warn,
    Err,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewMode {
    Single,
    SideBySide,
    OnionSkin,
    Trace,
    HumanRelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentPaneTab {
    Agent,
    Cli,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorDockTab {
    Trial,
    Slots,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorSettingsTab {
    Theme,
    Drivers,
    McpHub,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BboxRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorModal {
    None,
    CommandPalette,
    CardPresetMenu,
    DeployExport,
    NewCard,
    ConfirmDeleteCard { card_id: String, title: String },
    StepInspector { step_idx: usize },
    VaultDocs { vault_id: String, title: String },
    VaultDatastore { vault_id: String, title: String },
    VaultMedia { vault_id: String, title: String },
    CodeViewer {
        title: String,
        path: String,
        content: String,
        step_id: Option<String>,
        symbol: Option<String>,
        start_line: Option<usize>,
        end_line: Option<usize>,
        focus_entry_only: bool,
    },
    Settings,
    ImageFullscreen { title: String, path: String },
    PresetCompilePreview { title: String, content: String },
    CardEnterpriseAudit {
        loading: bool,
        report: Option<CardEnterpriseAuditReport>,
    },
    RuntimeMirror,
}

/// 预设间「人类可读 Diff」结果（用中文一眼说明改了哪些插槽、旁路了哪一步、停顿口和终点变了哪一处）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetDiffReport {
    pub base_name: String,
    pub target_name: String,
    pub input_changes: Vec<String>,
    pub bypass_changes: Vec<String>,
    pub pause_changes: Vec<String>,
    pub strategy_changes: Vec<String>,
    pub one_liner: String,
}

/// 单步企业规范体检行（用于整链企业体检单汇总）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepAuditRow {
    pub step_idx: usize,
    pub step_id: String,
    pub label: String,
    pub freedom: String,
    pub code_path: String,
    pub audit: Option<CodeEnterpriseAudit>,
    pub read_error: Option<String>,
    pub has_output_contract: bool,
    pub slot_count: usize,
}

/// 卡带级「整链企业体检单」报告。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardEnterpriseAuditReport {
    pub card_id: String,
    pub card_title: String,
    pub total_steps: usize,
    pub scanned_steps: usize,
    pub locked_count: usize,
    pub slot_count: usize,
    pub vibe_count: usize,
    pub secret_risk_steps: usize,
    pub boundary_warn_steps: usize,
    pub contract_covered_steps: usize,
    pub unique_side_effects: Vec<String>,
    pub overall_grade: String,
    pub grade_level: String, // "ok" | "warn" | "err"
    pub rows: Vec<StepAuditRow>,
}

/// 企业规范与房间契约静态体检结果（在打开代码审阅台时 <1ms 自动完成）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeEnterpriseAudit {
    pub total_lines: usize,
    pub has_secret_risk: bool,
    pub secret_hits: Vec<String>,
    pub side_effects: Vec<String>,
    pub boundary_ok: bool,
    pub boundary_notes: Vec<String>,
    pub compliance_label: String,
}

/// 对卡带步骤源码执行企业规范与房间边界静态体检（密钥零硬编码 / 显式副作用识别 / 越界路径检测）。
pub fn analyze_step_code_compliance(_path: &str, code: &str, freedom: &str) -> CodeEnterpriseAudit {
    let total_lines = code.lines().count();
    let mut secret_hits = Vec::new();
    let mut boundary_notes = Vec::new();
    let mut has_net = false;
    let mut has_fs_write = false;
    let mut has_subproc = false;
    let mut has_llm = false;

    for (idx, line) in code.lines().enumerate() {
        let ln = idx + 1;
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }
        // 1. 密钥硬编码扫描（放行环境变量读取）
        let is_env_read = low.contains("os.environ")
            || low.contains("os.getenv")
            || low.contains("env::var")
            || low.contains("process.env");
        if !is_env_read {
            for pat in ["sk-ant-", "sk-proj-", "aiza", "ghp_", "akia", "begin private key"] {
                if low.contains(pat) {
                    secret_hits.push(format!("L{ln} 疑似硬编码密钥片段 ({pat})"));
                    break;
                }
            }
        }
        // 2. 副作用识别
        if low.contains("requests.")
            || low.contains("urllib.")
            || low.contains("httpx")
            || low.contains("aiohttp")
            || low.contains("fetch(")
        {
            has_net = true;
        }
        if low.contains("open(") && (low.contains("'w'") || low.contains("\"w\"") || low.contains("'a'") || low.contains("\"a\""))
            || low.contains("write_text")
            || low.contains("write_bytes")
            || low.contains("sqlite3")
        {
            has_fs_write = true;
        }
        if low.contains("subprocess.") || low.contains("os.system(") || low.contains("command::new") {
            has_subproc = true;
        }
        if !is_env_read
            && (low.contains("generate_content")
                || low.contains("chat.completions")
                || low.contains("messages.create")
                || low.contains("gemini-")
                || low.contains("deepseek-")
                || low.contains("claude-")
                || low.contains("openai.")
                || low.contains("anthropic.")
                || low.contains("vertexai")
                || low.contains("genai."))
        {
            has_llm = true;
        }
        // 3. 房间边界与硬编码本机路径检查
        if trimmed.contains("C:\\Users\\") || trimmed.contains("C:/Users/") || trimmed.contains("/Users/") {
            if boundary_notes.len() < 4 {
                boundary_notes.push(format!("L{ln} 出现硬编码本机绝对路径，跨机/企业部署易失效"));
            }
        }
        if trimmed.contains("../../..") && boundary_notes.len() < 4 {
            boundary_notes.push(format!("L{ln} 出现深层相对越界路径 (../../..)"));
        }
    }

    let mut side_effects = Vec::new();
    if has_net {
        side_effects.push("🌐 外部网络请求".into());
    }
    if has_fs_write {
        side_effects.push("💾 本地文件/库写入".into());
    }
    if has_subproc {
        side_effects.push("⚙ 外部子进程调用".into());
    }
    if has_llm {
        side_effects.push("🤖 大模型推理调用".into());
    }
    if side_effects.is_empty() {
        side_effects.push("✓ 纯内存处理（无外部副作用）".into());
    }

    let has_secret_risk = !secret_hits.is_empty();
    let boundary_ok = boundary_notes.is_empty();
    let compliance_label = if has_secret_risk {
        "⚠ 存在硬编码密钥风险".into()
    } else if !boundary_ok {
        "⚠ 存在跨机路径/边界提示".into()
    } else if freedom == "locked" {
        "✓ 符合企业确定性锁死规范".into()
    } else {
        "✓ 通过静态企业规范体检".into()
    };

    CodeEnterpriseAudit {
        total_lines,
        has_secret_risk,
        secret_hits,
        side_effects,
        boundary_ok,
        boundary_notes,
        compliance_label,
    }
}

/// 按原始行号范围截取带真实行号的源码窗口（用于聚焦本步入口函数或锚点，显著降低阅读噪音）。
pub fn extract_numbered_code_window(
    code: &str,
    start_line: Option<usize>,
    end_line: Option<usize>,
) -> String {
    let lines: Vec<&str> = code.lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let s = start_line.unwrap_or(1).max(1).min(lines.len());
    let e = end_line
        .unwrap_or(lines.len())
        .max(s)
        .min(lines.len());
    let width = e.to_string().len().max(3);
    let mut out = String::new();
    for i in s..=e {
        out.push_str(&format!("{i:>width$} | {}\n", lines[i - 1]));
    }
    out
}

fn short_human_val(val: &Value, choice_labels: Option<&Map<String, Value>>) -> String {
    let raw = match val {
        Value::String(s) => s.clone(),
        Value::Null => "（空）".into(),
        other => other.to_string(),
    };
    if let Some(cl) = choice_labels.and_then(|m| m.get(&raw)).and_then(Value::as_str) {
        let head = cl.split('（').next().unwrap_or(cl).trim();
        if !head.is_empty() {
            return head.to_owned();
        }
    }
    let chs: Vec<char> = raw.chars().collect();
    if chs.len() > 26 {
        format!("{}…", chs.into_iter().take(25).collect::<String>())
    } else if raw.is_empty() {
        "（空）".into()
    } else {
        raw
    }
}

fn step_pause_flag(step_cfg: Option<&Value>) -> bool {
    let Some(sc) = step_cfg else {
        return false;
    };
    sc["pause_after"].as_bool().unwrap_or(false)
        || sc["gate"]["enabled"].as_bool().unwrap_or(false)
}

/// 计算两套预设（或未保存改动 vs 磁盘预设）之间的人类可读中文 Diff。
pub fn compute_preset_human_diff(
    base_preset: &Value,
    target_preset: &Value,
    xray_json: Option<&Value>,
) -> PresetDiffReport {
    use std::collections::BTreeSet;

    let base_name = base_preset["name"]
        .as_str()
        .or_else(|| base_preset["id"].as_str())
        .unwrap_or("当前预设")
        .to_owned();
    let target_name = target_preset["name"]
        .as_str()
        .or_else(|| target_preset["id"].as_str())
        .unwrap_or("目标预设")
        .to_owned();

    let input_meta = xray_json.and_then(|x| x["input_meta"].as_object());
    let steps_xray = xray_json.and_then(|x| {
        x.get("steps")
            .filter(|v| v.is_object())
            .or_else(|| x["slots"].get("steps"))
    });

    let step_label = |sid: &str| -> String {
        steps_xray
            .and_then(|m| m.get(sid))
            .and_then(|s| s["label"].as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(sid)
            .to_owned()
    };

    // 1. 插槽入参 Diff
    let mut input_changes = Vec::new();
    let mut changed_input_names = Vec::new();
    let base_in = base_preset["inputs"].as_object();
    let targ_in = target_preset["inputs"].as_object();
    let mut all_keys: BTreeSet<String> = BTreeSet::new();
    if let Some(m) = base_in {
        all_keys.extend(m.keys().cloned());
    }
    if let Some(m) = targ_in {
        all_keys.extend(m.keys().cloned());
    }
    for k in all_keys {
        let bv = base_in.and_then(|m| m.get(&k)).unwrap_or(&Value::Null);
        let tv = targ_in.and_then(|m| m.get(&k)).unwrap_or(&Value::Null);
        if bv == tv {
            continue;
        }
        let meta = input_meta.and_then(|m| m.get(&k));
        let lbl = meta
            .and_then(|im| im["label"].as_str())
            .map(|s| s.split('（').next().unwrap_or(s).trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| k.clone());
        let cl = meta.and_then(|im| im["choice_labels"].as_object());
        let b_txt = short_human_val(bv, cl);
        let t_txt = short_human_val(tv, cl);
        changed_input_names.push(lbl.clone());
        input_changes.push(format!("{lbl}：「{b_txt}」 → 「{t_txt}」"));
    }

    // 2. 旁路 / 停顿口 / 模式 / 专属指引 Diff
    let mut bypass_changes = Vec::new();
    let mut bypass_names = Vec::new();
    let mut pause_changes = Vec::new();
    let mut pause_names = Vec::new();
    let mut strategy_changes = Vec::new();

    let base_steps = base_preset["steps"].as_object();
    let targ_steps = target_preset["steps"].as_object();
    let mut all_sids: BTreeSet<String> = BTreeSet::new();
    if let Some(m) = base_steps {
        all_sids.extend(m.keys().cloned());
    }
    if let Some(m) = targ_steps {
        all_sids.extend(m.keys().cloned());
    }
    for sid in all_sids {
        let bs = base_steps.and_then(|m| m.get(&sid));
        let ts = targ_steps.and_then(|m| m.get(&sid));
        let slbl = step_label(&sid);

        let b_en = bs.and_then(|v| v["enabled"].as_bool()).unwrap_or(true);
        let t_en = ts.and_then(|v| v["enabled"].as_bool()).unwrap_or(true);
        if b_en != t_en {
            bypass_names.push(slbl.clone());
            bypass_changes.push(format!(
                "步骤「{slbl}」：{} → {}",
                if b_en { "启用" } else { "旁路跳过" },
                if t_en { "启用" } else { "旁路跳过" }
            ));
        }

        let b_p = step_pause_flag(bs);
        let t_p = step_pause_flag(ts);
        if b_p != t_p {
            pause_names.push(slbl.clone());
            pause_changes.push(format!(
                "停顿口「{slbl}」：{} → {}",
                if b_p { "✋ 停顿口" } else { "⚡ 直通" },
                if t_p { "✋ 停顿口" } else { "⚡ 直通" }
            ));
        }

        let b_mode = bs.and_then(|v| v["mode"].as_str()).unwrap_or("");
        let t_mode = ts.and_then(|v| v["mode"].as_str()).unwrap_or("");
        if b_mode != t_mode {
            strategy_changes.push(format!(
                "步骤「{slbl}」执行模式：「{}」 → 「{}」",
                if b_mode.is_empty() { "默认" } else { b_mode },
                if t_mode.is_empty() { "默认" } else { t_mode }
            ));
        }

        let b_gui = bs.and_then(|v| v["guidance"].as_str()).unwrap_or("").trim();
        let t_gui = ts.and_then(|v| v["guidance"].as_str()).unwrap_or("").trim();
        if b_gui != t_gui {
            strategy_changes.push(format!("步骤「{slbl}」专属微调指引已调整"));
        }
    }

    // 3. 终点步骤 stop_after Diff
    let b_stop = base_preset["stop_after"].as_str().unwrap_or("").trim();
    let t_stop = target_preset["stop_after"].as_str().unwrap_or("").trim();
    if b_stop != t_stop {
        let b_lbl = if b_stop.is_empty() { "跑完全链".into() } else { step_label(b_stop) };
        let t_lbl = if t_stop.is_empty() { "跑完全链".into() } else { step_label(t_stop) };
        strategy_changes.push(format!("终点步骤：「{b_lbl}」 → 「{t_lbl}」"));
    }

    // 4. 汇总一句话摘要
    let mut parts = Vec::new();
    if !changed_input_names.is_empty() {
        let preview = changed_input_names
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("、");
        let more = if changed_input_names.len() > 3 { " 等" } else { "" };
        parts.push(format!("改了 {} 项插槽（{preview}{more}）", changed_input_names.len()));
    }
    if !bypass_names.is_empty() {
        parts.push(format!("旁路/启停变了 {} 步（{}）", bypass_names.len(), bypass_names.join("、")));
    }
    if !pause_names.is_empty() {
        parts.push(format!("停顿口变了 {} 处（{}）", pause_names.len(), pause_names.join("、")));
    }
    if !strategy_changes.is_empty() {
        parts.push(format!("策略/终点变了 {} 处", strategy_changes.len()));
    }

    let one_liner = if parts.is_empty() {
        "与基准配置完全一致（无插槽或策略改动）".into()
    } else {
        parts.join("；")
    };

    PresetDiffReport {
        base_name,
        target_name,
        input_changes,
        bypass_changes,
        pause_changes,
        strategy_changes,
        one_liner,
    }
}

/// 将卡带全部步骤的源码静态体检汇总为「整链企业体检单」。
pub fn build_card_enterprise_audit(
    card_id: &str,
    card_title: &str,
    rows: Vec<StepAuditRow>,
) -> CardEnterpriseAuditReport {
    let total_steps = rows.len();
    let mut scanned_steps = 0usize;
    let mut locked_count = 0usize;
    let mut slot_count = 0usize;
    let mut vibe_count = 0usize;
    let mut secret_risk_steps = 0usize;
    let mut boundary_warn_steps = 0usize;
    let mut contract_covered_steps = 0usize;
    let mut unique_side_effects: Vec<String> = Vec::new();

    for r in &rows {
        match r.freedom.as_str() {
            "locked" => locked_count += 1,
            "slot" => slot_count += 1,
            _ => vibe_count += 1,
        }
        if r.has_output_contract {
            contract_covered_steps += 1;
        }
        if let Some(ref a) = r.audit {
            scanned_steps += 1;
            if a.has_secret_risk {
                secret_risk_steps += 1;
            }
            if !a.boundary_ok {
                boundary_warn_steps += 1;
            }
            for ef in &a.side_effects {
                if !ef.contains("纯内存") && !unique_side_effects.contains(ef) {
                    unique_side_effects.push(ef.clone());
                }
            }
        }
    }
    if unique_side_effects.is_empty() {
        unique_side_effects.push("✓ 全链纯内存处理（无外部副作用）".into());
    }

    let (overall_grade, grade_level) = if secret_risk_steps > 0 {
        (
            format!("⛔ 存在 {secret_risk_steps} 步密钥硬编码红线，禁止直接发版"),
            "err".into(),
        )
    } else if boundary_warn_steps > 0 || scanned_steps < total_steps {
        (
            format!(
                "⚠ 存在 {boundary_warn_steps} 步跨机边界提示（已扫描 {scanned_steps}/{total_steps} 步）"
            ),
            "warn".into(),
        )
    } else {
        (
            format!("✓ 通过整链企业规范体检（确定性锁死 {locked_count}/{total_steps} 步，零密钥红线）"),
            "ok".into(),
        )
    };

    CardEnterpriseAuditReport {
        card_id: card_id.to_owned(),
        card_title: card_title.to_owned(),
        total_steps,
        scanned_steps,
        locked_count,
        slot_count,
        vibe_count,
        secret_risk_steps,
        boundary_warn_steps,
        contract_covered_steps,
        unique_side_effects,
        overall_grade,
        grade_level,
        rows,
    }
}

/// 将整链企业体检单导出为清晰的人类可读 Markdown（可直接粘贴给审计/团队或发给 AI 批量整改）。
pub fn format_card_audit_markdown(report: &CardEnterpriseAuditReport) -> String {
    let lock_pct = if report.total_steps > 0 {
        (report.locked_count * 100) / report.total_steps
    } else {
        0
    };
    let mut md = format!(
        "# 卡带整链企业规范体检单：{title} (`{id}`)\n\n\
         - **综合结论**：{grade}\n\
         - **确定性构成**：锁死 {locked} 步 ({lock_pct}%) / 有界插槽 {slot} 步 / 精炼策略 {vibe} 步（共 {total} 步）\n\
         - **密钥零硬编码**：{sec_status}\n\
         - **跨机路径与边界**：{bd_status}\n\
         - **输出契约覆盖**：{cov}/{total} 步\n\
         - **整链外部副作用**：{eff}\n\n\
         | 步骤 | 自由度 | 源码 | 体检结论 | 副作用 | 输出契约 |\n\
         |---|---|---|---|---|---|\n",
        title = report.card_title,
        id = report.card_id,
        grade = report.overall_grade,
        locked = report.locked_count,
        slot = report.slot_count,
        vibe = report.vibe_count,
        total = report.total_steps,
        sec_status = if report.secret_risk_steps == 0 {
            "✓ 0 处风险".into()
        } else {
            format!("⛔ {} 步检出硬编码密钥风险", report.secret_risk_steps)
        },
        bd_status = if report.boundary_warn_steps == 0 {
            "✓ 0 处越界/本机路径".into()
        } else {
            format!("⚠ {} 步存在跨机路径或越界提示", report.boundary_warn_steps)
        },
        cov = report.contract_covered_steps,
        eff = report.unique_side_effects.join("、"),
    );

    for r in &report.rows {
        let f_cn = match r.freedom.as_str() {
            "locked" => "确定性锁死",
            "slot" => "有界插槽",
            _ => "精炼策略",
        };
        let (status, effs) = if let Some(ref a) = r.audit {
            (a.compliance_label.clone(), a.side_effects.join(" / "))
        } else {
            (
                r.read_error.clone().unwrap_or_else(|| "未读取源码".into()),
                "—".into(),
            )
        };
        let cov = if r.has_output_contract { "✓ 已声明" } else { "待补齐" };
        md.push_str(&format!(
            "| {:02} {} (`{}`) | {} | `{}` | {} | {} | {} |\n",
            r.step_idx + 1,
            r.label,
            r.step_id,
            f_cn,
            r.code_path,
            status,
            effs,
            cov
        ));
    }

    let mut details = Vec::new();
    for r in &report.rows {
        if let Some(ref a) = r.audit {
            for h in &a.secret_hits {
                details.push(format!("- [密钥红线] {:02} {} (`{}`): {h}", r.step_idx + 1, r.label, r.code_path));
            }
            for b in &a.boundary_notes {
                details.push(format!("- [边界提示] {:02} {} (`{}`): {b}", r.step_idx + 1, r.label, r.code_path));
            }
        }
    }
    if !details.is_empty() {
        md.push_str("\n## 详细告警清单\n\n");
        for d in details {
            md.push_str(&d);
            md.push('\n');
        }
    }
    md
}

/// 零重依赖轻量解析常见图片格式（PNG / GIF / JPEG / WebP）的真实像素宽高。
pub fn read_image_dimensions(path: &std::path::Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 65536];
    let n = f.read(&mut buf).ok()?;
    buf.truncate(n);
    parse_image_dimensions_bytes(&buf)
}

pub fn parse_image_dimensions_bytes(bytes: &[u8]) -> Option<(u32, u32)> {
    // PNG: 8-byte signature + IHDR chunk (width at 16..20, height at 20..24 BE)
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return (w > 0 && h > 0).then_some((w, h));
    }
    // GIF: GIF87a / GIF89a (width at 6..8, height at 8..10 LE)
    if bytes.len() >= 10 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a") {
        let w = u16::from_le_bytes([bytes[6], bytes[7]]) as u32;
        let h = u16::from_le_bytes([bytes[8], bytes[9]]) as u32;
        return (w > 0 && h > 0).then_some((w, h));
    }
    // WebP: RIFF....WEBP
    if bytes.len() >= 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let chunk = &bytes[12..16];
        if chunk == b"VP8X" && bytes.len() >= 30 {
            let w = 1 + (bytes[24] as u32 | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16));
            let h = 1 + (bytes[27] as u32 | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16));
            return (w > 0 && h > 0).then_some((w, h));
        } else if chunk == b"VP8L" && bytes.len() >= 25 && bytes[20] == 0x2F {
            let b0 = bytes[21] as u32;
            let b1 = bytes[22] as u32;
            let b2 = bytes[23] as u32;
            let b3 = bytes[24] as u32;
            let w = 1 + (((b1 & 0x3F) << 8) | b0);
            let h = 1 + (((b3 & 0x0F) << 10) | (b2 << 2) | ((b1 & 0xC0) >> 6));
            return (w > 0 && h > 0).then_some((w, h));
        } else if chunk == b"VP8 " && bytes.len() >= 30 && bytes[23] == 0x9D && bytes[24] == 0x01 && bytes[25] == 0x2A {
            let w = (u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF) as u32;
            let h = (u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF) as u32;
            return (w > 0 && h > 0).then_some((w, h));
        }
    }
    // JPEG: scan SOF0..SOF3 / SOF5..SOF7 / SOF9..SOF11 / SOF13..SOF15
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut i = 2usize;
        while i + 3 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            if marker == 0xFF {
                i += 1;
                continue;
            }
            if marker == 0xD9 || marker == 0xDA {
                break;
            }
            if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                i += 2;
                continue;
            }
            if i + 4 > bytes.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
            if seg_len < 2 {
                break;
            }
            let is_sof = matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF);
            if is_sof && i + 9 <= bytes.len() {
                let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
                return (w > 0 && h > 0).then_some((w, h));
            }
            i += 2 + seg_len;
        }
    }
    None
}

/// 计算 `ObjectFit::Contain` 图片在容器 `(box_w, box_h)` 内的实际有效显示矩形 `(offset_x, offset_y, render_w, render_h)`。
pub fn compute_contain_image_rect(
    box_w: f32,
    box_h: f32,
    img_dims: Option<(u32, u32)>,
) -> (f32, f32, f32, f32) {
    let bw = box_w.max(1.0);
    let bh = box_h.max(1.0);
    let Some((iw, ih)) = img_dims.filter(|&(w, h)| w > 0 && h > 0) else {
        return (0.0, 0.0, bw, bh);
    };
    let box_ar = bw / bh;
    let img_ar = iw as f32 / ih as f32;
    if img_ar > box_ar {
        // 左右撑满，上下留白
        let rw = bw;
        let rh = bw / img_ar;
        (0.0, (bh - rh) * 0.5, rw, rh)
    } else {
        // 上下撑满，左右留白
        let rh = bh;
        let rw = bh * img_ar;
        ((bw - rw) * 0.5, 0.0, rw, rh)
    }
}

pub fn now_hms() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

/// 从 `author_trial_read` 记录中提取主步骤产出对象（同时兼容顶层 `output` 与 `steps[].output`）。
pub fn extract_primary_step_output<'a>(trial: &'a Value) -> Option<&'a Value> {
    if let Some(o) = trial.get("output").filter(|v| !v.is_null()) {
        return Some(o);
    }
    if let Some(o) = trial.get("outputs").filter(|v| !v.is_null()) {
        return Some(o);
    }
    if let Some(o) = trial.get("result").filter(|v| !v.is_null()) {
        return Some(o);
    }
    let target_sid = trial["step_id"].as_str();
    if let Some(steps) = trial["steps"].as_array() {
        if let Some(sid) = target_sid {
            if let Some(found) = steps
                .iter()
                .rev()
                .find(|s| s["step_id"].as_str() == Some(sid))
                .and_then(|s| s.get("output"))
                .filter(|v| !v.is_null())
            {
                return Some(found);
            }
        }
        if let Some(last) = steps
            .iter()
            .rev()
            .find_map(|s| s.get("output").filter(|v| !v.is_null()))
        {
            return Some(last);
        }
    }
    None
}

/// 提取试跑记录中的音频/视频产物 `(label, abs_path, kind)`。
pub fn extract_trial_av_media(trial: &Value) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    if let Some(arr) = trial["media_links"].as_array() {
        for m in arr {
            let kind = m["kind"].as_str().unwrap_or("");
            if kind == "video" || kind == "audio" {
                let p = m["abs_path"]
                    .as_str()
                    .or_else(|| m["path"].as_str())
                    .unwrap_or("")
                    .trim();
                if !p.is_empty() {
                    let lbl = m["label"].as_str().unwrap_or(kind).to_owned();
                    out.push((lbl, p.to_owned(), kind.to_owned()));
                }
            }
        }
    }
    if let Some(primary) = extract_primary_step_output(trial) {
        fn walk_av(v: &Value, key: &str, out: &mut Vec<(String, String, String)>) {
            match v {
                Value::String(s) => {
                    let t = s.trim();
                    let low = t.to_ascii_lowercase();
                    let kind = if low.ends_with(".mp4") || low.ends_with(".webm") || low.ends_with(".mov") {
                        Some("video")
                    } else if low.ends_with(".mp3") || low.ends_with(".wav") || low.ends_with(".m4a") {
                        Some("audio")
                    } else {
                        None
                    };
                    if let Some(k) = kind {
                        if std::path::Path::new(t).is_file() && !out.iter().any(|(_, p, _)| p == t) {
                            out.push((key.to_owned(), t.to_owned(), k.to_owned()));
                        }
                    }
                }
                Value::Object(map) => {
                    for (k, val) in map {
                        let next = if key.is_empty() { k.clone() } else { format!("{key}.{k}") };
                        walk_av(val, &next, out);
                    }
                }
                Value::Array(arr) => {
                    for (i, val) in arr.iter().enumerate() {
                        walk_av(val, &format!("{key}[{i}]"), out);
                    }
                }
                _ => {}
            }
        }
        walk_av(primary, "", &mut out);
    }
    out
}

/// 从试跑详情记录中提取可预览的图片路径列表与格式化 JSON 摘要（覆盖 `images`、`output` 与 `steps[].output`）。
pub fn extract_trial_visuals(trial: &Value) -> (Vec<(String, String)>, String) {
    let mut imgs = Vec::new();
    if let Some(arr) = trial.get("images").and_then(Value::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            let p = item["abs_path"]
                .as_str()
                .or_else(|| item["path"].as_str())
                .unwrap_or("")
                .trim();
            if !p.is_empty() && std::path::Path::new(p).is_file() {
                let lbl = item["label"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("预览图 {}", idx + 1));
                if !imgs.iter().any(|(_, existing)| existing == p) {
                    imgs.push((lbl, p.to_owned()));
                }
            }
        }
    }
    fn walk(v: &Value, key: &str, out: &mut Vec<(String, String)>) {
        match v {
            Value::String(s) => {
                let t = s.trim();
                let lower = t.to_ascii_lowercase();
                if (lower.ends_with(".png")
                    || lower.ends_with(".jpg")
                    || lower.ends_with(".jpeg")
                    || lower.ends_with(".webp"))
                    && std::path::Path::new(t).is_file()
                {
                    if !out.iter().any(|(_, p)| p == t) {
                        out.push((key.to_owned(), t.to_owned()));
                    }
                }
            }
            Value::Object(map) => {
                for (k, val) in map {
                    let next = if key.is_empty() {
                        k.clone()
                    } else {
                        format!("{key}.{k}")
                    };
                    walk(val, &next, out);
                }
            }
            Value::Array(arr) => {
                for (i, val) in arr.iter().enumerate() {
                    walk(val, &format!("{key}[{i}]"), out);
                }
            }
            _ => {}
        }
    }

    if let Some(primary) = extract_primary_step_output(trial) {
        walk(primary, "", &mut imgs);
    }
    if let Some(steps) = trial["steps"].as_array() {
        for st in steps {
            if let Some(o) = st.get("output") {
                walk(o, st["step_id"].as_str().unwrap_or(""), &mut imgs);
            }
        }
    }

    let summary_val = extract_primary_step_output(trial).unwrap_or(trial);
    let summary = serde_json::to_string_pretty(summary_val).unwrap_or_default();
    (imgs, summary)
}

/// 组装发给 `author_validate_draft` / `author_sync_draft` / `author_deploy_to_runtime` / `author_export_package`
/// 的标准 `DraftPackageSpec`（严格匹配 `studio/author_desk/author_studio/code/impl.rs` 结构体契约）。
pub fn build_draft_spec(
    card: &Value,
    catalog_card: Option<&Value>,
    xray: Option<&Value>,
    inputs_map: &Map<String, Value>,
) -> Value {
    let mut view_inputs: Vec<Value> = Vec::new();
    let mut seen_keys = std::collections::BTreeSet::new();

    if let Some(arr) = catalog_card.and_then(|c| c["inputs"].as_array()) {
        for inp in arr {
            let Some(k) = inp["key"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            if !seen_keys.insert(k.to_owned()) {
                continue;
            }
            let def_val = inputs_map
                .get(k)
                .and_then(|v| v.as_str().map(str::to_owned).or_else(|| Some(v.to_string())))
                .or_else(|| inp["default"].as_str().map(str::to_owned))
                .unwrap_or_default();
            let choices: Vec<String> = inp["choices"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                .unwrap_or_default();
            let max_chars = inp["max_chars"].as_u64().unwrap_or(512).clamp(1, 4096);
            let label = inp["label"].as_str().unwrap_or(k);
            view_inputs.push(json!({
                "key": k,
                "label": label,
                "default": def_val,
                "choices": choices,
                "max_chars": max_chars,
                "public": true,
            }));
        }
    }

    if let Some(decl_obj) = card["inputs"].as_object() {
        let input_meta = xray.and_then(|x| x["input_meta"].as_object());
        for (k, spec) in decl_obj {
            if !seen_keys.insert(k.clone()) {
                continue;
            }
            let def_val = inputs_map
                .get(k)
                .and_then(|v| v.as_str().map(str::to_owned))
                .or_else(|| spec["default"].as_str().map(str::to_owned))
                .unwrap_or_default();
            let label = input_meta
                .and_then(|m| m.get(k))
                .and_then(|m| m["label"].as_str())
                .unwrap_or(k.as_str());
            let choices: Vec<String> = spec["enum"]
                .as_array()
                .or_else(|| spec["choices"].as_array())
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                .unwrap_or_default();
            view_inputs.push(json!({
                "key": k,
                "label": label,
                "default": def_val,
                "choices": choices,
                "max_chars": 512,
                "public": true,
            }));
        }
    }

    let mut view_outputs: Vec<Value> = Vec::new();
    if let Some(arr) = catalog_card.and_then(|c| c["outputs"].as_array()) {
        for out in arr {
            let lbl = out["label"].as_str().unwrap_or("").trim();
            let ptr = out["pointer"].as_str().unwrap_or("").trim();
            if !lbl.is_empty() && !ptr.is_empty() {
                view_outputs.push(json!({
                    "label": lbl,
                    "pointer": ptr,
                }));
            }
        }
    }
    if view_outputs.is_empty() {
        if let Some(outs_obj) = card["outputs"].as_object() {
            for k in outs_obj.keys() {
                view_outputs.push(json!({
                    "label": k,
                    "pointer": format!("/outputs/{k}"),
                }));
            }
        }
    }

    json!({
        "card": card,
        "view_inputs": view_inputs,
        "view_outputs": view_outputs,
    })
}
