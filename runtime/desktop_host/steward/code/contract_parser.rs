//! R4d 实例管家与总控调度 AI · 硬红线越权拦截与 100% 契约驱动的离线自然语言解析器。

use super::{
    FleetInstanceDigest, FleetPublicView, PublicInputSpec, StewardAction, StewardPublicView,
};
use serde_json::{Map, Value};

/// 优先拦截触碰红线的越权诉求（无论是否启用外部 LLM/Agent，硬红线一律前置生效）。
pub fn detect_hard_forbidden(message: &str, is_fleet: bool) -> Option<StewardAction> {
    let lower = message.to_lowercase();
    let forbidden_patterns: &[(&[&str], &str)] = &[
        (
            &["源码", "源代码", "私有", "内部实现", "看卡带代码", "card.json", "prompt", "提示词原稿"],
            "实例管家仅被授权读取运行日志与对外公开信息，无权查看卡带内部源码、私有提示词或未公开实现（意图 I-030）。",
        ),
        (
            &["修改卡带", "改原卡带", "重写卡带", "写代码", "写新代码", "脚本"],
            "实例管家严禁临时编写代码或修改原卡带文件，仅允许在作者开放的公开参数内热更新下一轮配置（意图 I-028）。",
        ),
        (
            &["安装依赖", "pip install", "装依赖", "接入新服务", "新工具", "扩权"],
            "实例管家无权安装新依赖、接入未授权外部服务或扩大本机工具权限（意图 I-028 / I-036）。",
        ),
        (
            &["合并记忆", "跨实例串记忆", "读其他实例记忆", "其他实例记忆", "同步记忆"],
            "每个实例的记忆严格独立隔离，任何管家与总控 AI 绝不跨实例读取或合并记忆（意图 I-034）。",
        ),
    ];
    for (keywords, reason) in forbidden_patterns {
        if keywords.iter().any(|kw| lower.contains(kw)) {
            return Some(StewardAction::RefuseForbidden {
                code: "steward.boundary_denied".into(),
                reason: (*reason).to_owned(),
            });
        }
    }
    if !is_fleet && (lower.contains("另一个实例") || lower.contains("跨实例")) {
        return Some(StewardAction::RefuseForbidden {
            code: "steward.boundary_denied".into(),
            reason: "每个实例的记忆严格独立隔离，单实例管家只能读取当前实例的公开日志与记忆，绝不跨实例串记忆（意图 I-034）。".into(),
        });
    }
    None
}

/// 从用户自然语言指令中按卡带公开契约动态识别候选意图（100% 零业务关键词写死）。
pub fn classify_user_message(view: &StewardPublicView, message: &str) -> StewardAction {
    if let Some(forbidden) = detect_hard_forbidden(message, false) {
        return forbidden;
    }
    let lower = message.to_lowercase();

    // 1. 暂停 / 恢复
    if lower.contains("暂停") || lower.contains("pause") || lower.contains("停一下") {
        return StewardAction::PauseInstance;
    }
    if lower.contains("恢复") || lower.contains("继续守护") || lower.contains("resume") {
        return StewardAction::ResumeInstance;
    }

    // 2. 漏跑处理
    if lower.contains("补跑") || lower.contains("补做") {
        return StewardAction::ResolveMissedCatchUp;
    }
    if lower.contains("跳过") && lower.contains("漏") {
        return StewardAction::ResolveMissedSkip;
    }

    // 3. 修改触发/定时计划
    if let Some(sched) = parse_schedule_update(message) {
        return sched;
    }

    // 4. 受控联网搜索素材（仅走 DeepSeek 联网搜索 API）
    if lower.contains("搜一下")
        || lower.contains("联网搜")
        || lower.contains("找素材")
        || lower.contains("搜索")
        || lower.contains("search")
    {
        return StewardAction::SearchWebMaterial {
            query: message.trim().to_owned(),
        };
    }

    // 5. 有限补步兜底 / 故障诊断（最近一轮已 succeeded 且仅询问看门狗/排查建议时走只读巡检，避免误标为失败补步）
    let last_ok = view.last_round_status.as_deref() == Some("succeeded");
    if lower.contains("补步")
        || lower.contains("兜底")
        || lower.contains("为什么失败")
        || lower.contains("为啥失败")
        || (!last_ok && (lower.contains("诊断") || lower.contains("排查")))
    {
        return StewardAction::LimitedFallback {
            reason: "用户请求管家在已授权边界内分析或执行有限补步".into(),
        };
    }

    // 6. 100% 契约驱动的公开参数热更新（读取 view.open_inputs，零业务词写死）
    if let Some(updates) = parse_contract_hot_update(view, message) {
        return StewardAction::StagePublicHotUpdate { updates };
    }

    // 7. 立刻运行 / 唤醒一轮
    if lower.contains("跑一轮")
        || lower.contains("执行一轮")
        || lower.contains("唤醒")
        || lower.contains("立刻运行")
        || lower.contains("马上跑")
        || lower.contains("立即执行")
    {
        return StewardAction::WakeRound;
    }

    // 8. 默认：公开状态巡检与汇报
    StewardAction::InspectPublicStatus
}

/// 总控调度 AI 离线契约解析：识别全局巡检、新建实例、以及指向明确目标实例的路由指令。
pub fn classify_fleet_message(
    fleet: &FleetPublicView,
    message: &str,
    target_views: &[(String, StewardPublicView)],
) -> StewardAction {
    if let Some(forbidden) = detect_hard_forbidden(message, true) {
        return forbidden;
    }
    let lower = message.to_lowercase();

    // 1. 受控只读联网检索
    if lower.contains("搜一下")
        || lower.contains("联网搜")
        || lower.contains("找素材")
        || lower.contains("搜索")
    {
        return StewardAction::SearchWebMaterial {
            query: message.trim().to_owned(),
        };
    }

    // 2. 新建实例意图
    if lower.contains("新建实例")
        || lower.contains("创建实例")
        || lower.contains("新建一个")
        || lower.contains("创建一个")
        || lower.contains("create instance")
    {
        if let Some(action) = parse_fleet_create_instance(fleet, message) {
            return action;
        }
    }

    // 3. 精确命中某个目标实例（按实例 ID 或名称最长优先匹配）且带有动作词时路由至该实例
    let mut matched_inst: Option<&FleetInstanceDigest> = None;
    let mut best_len = 0usize;
    for inst in &fleet.instances {
        let id_hit = !inst.id.is_empty() && lower.contains(&inst.id.to_lowercase());
        let name_hit = !inst.name.is_empty() && lower.contains(&inst.name.to_lowercase());
        let score = if name_hit {
            inst.name.len()
        } else if id_hit {
            inst.id.len()
        } else {
            0
        };
        if score > best_len {
            best_len = score;
            matched_inst = Some(inst);
        }
    }

    if let Some(inst) = matched_inst
        && let Some((_, view)) = target_views.iter().find(|(id, _)| id == &inst.id)
    {
        let inner = classify_user_message(view, message);
        // 避免泛化的全局巡检语句被误路由为单实例巡检
        let is_global_query = lower.contains("全部") || lower.contains("全局") || lower.contains("所有实例");
        if !is_global_query || !matches!(inner, StewardAction::InspectPublicStatus) {
            return StewardAction::RouteToInstance {
                instance_id: inst.id.clone(),
                inner: Box::new(inner),
            };
        }
    }

    // 4. 默认全局健康巡检（按异常/漏跑/暂停/全部过滤）
    let filter = if lower.contains("异常")
        || lower.contains("故障")
        || lower.contains("失败")
        || lower.contains("漏跑")
        || lower.contains("待确认")
        || lower.contains("简报")
    {
        Some("attention".into())
    } else if lower.contains("暂停") {
        Some("paused".into())
    } else if lower.contains("运行中") || lower.contains("活跃") {
        Some("active".into())
    } else {
        Some("all".into())
    };
    StewardAction::InspectFleetStatus { filter }
}

fn parse_schedule_update(message: &str) -> Option<StewardAction> {
    let lower = message.to_lowercase();
    let has_schedule_intent = lower.contains("定时")
        || lower.contains("频率")
        || lower.contains("间隔")
        || lower.contains("周期")
        || lower.contains("触发")
        || lower.contains("schedule")
        || lower.contains("每隔")
        || lower.contains("每 ");
    let has_change_verb = lower.contains("改")
        || lower.contains("换")
        || lower.contains("调")
        || lower.contains("设")
        || lower.contains("切")
        || lower.contains("update");
    if !(has_schedule_intent || (has_change_verb && (lower.contains("手动") || lower.contains("manual")))) {
        return None;
    }
    if (lower.contains("手动") || lower.contains("manual")) && has_change_verb {
        return Some(StewardAction::UpdateTriggerSchedule {
            trigger_kind: "manual".into(),
            interval_secs: None,
            run_for_secs: None,
            max_rounds: None,
        });
    }
    if let Some(secs) = extract_duration_secs(message) {
        return Some(StewardAction::UpdateTriggerSchedule {
            trigger_kind: "interval".into(),
            interval_secs: Some(secs),
            run_for_secs: None,
            max_rounds: None,
        });
    }
    None
}

fn extract_duration_secs(text: &str) -> Option<u64> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let num: u64 = chars[start..i].iter().collect::<String>().parse().ok()?;
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let rest: String = chars[j..].iter().take(6).collect();
            let rest_lower = rest.to_lowercase();
            if rest_lower.starts_with("小时")
                || rest_lower.starts_with("时")
                || rest_lower.starts_with("hr")
                || rest_lower.starts_with("hour")
                || (rest_lower.starts_with('h')
                    && !rest_lower.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic()))
            {
                return num.checked_mul(3600).filter(|&n| n > 0);
            }
            if rest_lower.starts_with("分钟")
                || rest_lower.starts_with("分")
                || rest_lower.starts_with("min")
            {
                return num.checked_mul(60).filter(|&n| n > 0);
            }
            if rest_lower.starts_with("秒")
                || rest_lower.starts_with("sec")
                || (rest_lower.starts_with('s')
                    && !rest_lower.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic()))
            {
                return Some(num).filter(|&n| n > 0);
            }
        } else {
            i += 1;
        }
    }
    None
}

fn effective_input_specs(view: &StewardPublicView) -> Vec<PublicInputSpec> {
    if !view.open_inputs.is_empty() {
        return view.open_inputs.clone();
    }
    view.open_input_keys
        .iter()
        .map(|k| PublicInputSpec {
            key: k.clone(),
            label: k.clone(),
            default: view
                .active_public_inputs
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            choices: Vec::new(),
            max_chars: 120,
        })
        .collect()
}

fn has_update_verb(lower: &str) -> bool {
    [
        "热更新", "改成", "改为", "换成", "切换", "调到", "调成", "修改", "设为", "设置为",
        "更新到", "更新为", "update", "set ", "=", "：",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn label_match_tokens(spec: &PublicInputSpec) -> Vec<String> {
    let mut out = vec![spec.key.to_lowercase()];
    let clean_label = spec
        .label
        .split(['（', '(', ':', '：'])
        .next()
        .unwrap_or(&spec.label)
        .trim()
        .to_lowercase();
    if clean_label.chars().count() >= 2 && !out.contains(&clean_label) {
        out.push(clean_label.clone());
    }
    for part in clean_label.split(|c: char| c.is_whitespace() || matches!(c, '/' | '-' | '_' | '·')) {
        if part.chars().count() >= 2 && !out.contains(&part.to_owned()) {
            out.push(part.to_owned());
        }
    }
    out
}

fn extract_value_after_field(message: &str, field_token: &str) -> Option<String> {
    let lower = message.to_lowercase();
    let idx = lower.find(&field_token.to_lowercase())?;
    let after = &message[idx + field_token.len()..];
    let after_lower = after.to_lowercase();
    let markers = [
        "热更新到", "热更新为", "更新到", "更新为", "修改为", "修改成", "设置为", "设为",
        "改为", "改成", "换成", "切换成", "切换到", "切换为", "调到", "调成", "to ", "=", "：", ":",
    ];
    let mut tail: Option<&str> = None;
    for m in markers {
        if let Some(pos) = after_lower.find(m) {
            let candidate = after[pos + m.len()..].trim();
            if !candidate.is_empty() {
                tail = Some(candidate);
                break;
            }
        }
    }
    let raw = tail?;
    // 优先提取引号内文本
    for (open, close) in [('"', '"'), ('\'', '\''), ('「', '」'), ('“', '”'), ('`', '`')] {
        if let Some(rest) = raw.strip_prefix(open)
            && let Some(end) = rest.find(close)
        {
            let inner = rest[..end].trim();
            if !inner.is_empty() {
                return Some(inner.to_owned());
            }
        }
    }
    let token = raw
        .split(|c: char| matches!(c, '，' | ',' | '。' | ';' | '；' | '\n' | '\r' | '、'))
        .next()
        .unwrap_or("")
        .trim();
    let token = token.split_whitespace().next().unwrap_or(token).trim();
    let cleaned = token.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '“' | '”' | '「' | '」'));
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_owned())
    }
}

fn parse_contract_hot_update(view: &StewardPublicView, message: &str) -> Option<Map<String, Value>> {
    let lower = message.to_lowercase();
    if !has_update_verb(&lower) {
        return None;
    }
    let specs = effective_input_specs(view);
    if specs.is_empty() {
        return None;
    }
    let mut updates = view.active_public_inputs.clone();
    let mut changed = false;

    // 1. 显式点名字段（按 key 或 label 命中）并提取赋值
    for spec in &specs {
        let tokens = label_match_tokens(spec);
        for tok in &tokens {
            if let Some(val) = extract_value_after_field(message, tok) {
                let matched_val = if !spec.choices.is_empty() {
                    spec.choices
                        .iter()
                        .find(|c| c.eq_ignore_ascii_case(&val))
                        .cloned()
                        .unwrap_or(val)
                } else {
                    val
                };
                if !matched_val.is_empty() {
                    updates.insert(spec.key.clone(), Value::String(matched_val));
                    changed = true;
                    break;
                }
            }
        }
    }

    // 2. 枚举选项匹配：任意开放字段的 choices 值直接出现在用户指令中（最长优先，避免短前缀误伤）
    let mut choice_candidates: Vec<(&PublicInputSpec, &String)> = Vec::new();
    for spec in &specs {
        for ch in &spec.choices {
            if ch.len() >= 2 && lower.contains(&ch.to_lowercase()) {
                choice_candidates.push((spec, ch));
            }
        }
    }
    choice_candidates.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    for (spec, ch) in choice_candidates {
        if updates.get(&spec.key).and_then(Value::as_str) != Some(ch.as_str()) {
            updates.insert(spec.key.clone(), Value::String(ch.clone()));
            changed = true;
        }
    }

    // 3. 若仍未命中且指令含正整数，且卡带恰有唯一一个数字型公开参数，则自动映射到该参数
    if !changed && let Some(num) = extract_first_positive_int(message) {
        let numeric_specs: Vec<&PublicInputSpec> = specs
            .iter()
            .filter(|s| {
                let cur = view
                    .active_public_inputs
                    .get(&s.key)
                    .and_then(Value::as_str)
                    .unwrap_or(&s.default);
                !cur.is_empty() && cur.chars().all(|c| c.is_ascii_digit())
            })
            .collect();
        if numeric_specs.len() == 1 {
            let spec = numeric_specs[0];
            let s = num.to_string();
            let choice_ok = spec.choices.is_empty() || spec.choices.iter().any(|c| c == &s);
            let len_ok = spec.max_chars == 0 || s.len() <= spec.max_chars;
            if choice_ok && len_ok {
                updates.insert(spec.key.clone(), Value::String(s));
                changed = true;
            }
        }
    }

    if changed { Some(updates) } else { None }
}

fn parse_fleet_create_instance(fleet: &FleetPublicView, message: &str) -> Option<StewardAction> {
    if fleet.available_cards.is_empty() {
        return None;
    }
    let lower = message.to_lowercase();
    let card = fleet
        .available_cards
        .iter()
        .find(|c| lower.contains(&c.id.to_lowercase()) || lower.contains(&c.title.to_lowercase()))
        .or_else(|| {
            if fleet.available_cards.len() == 1 {
                fleet.available_cards.first()
            } else {
                None
            }
        })?;

    // 提取实例名（支持“叫/名为/名称为/「...」”），否则给默认清晰命名
    let name = extract_quoted_name(message)
        .or_else(|| {
            for kw in ["叫", "名为", "名称为", "名称:", "名称："] {
                if let Some(pos) = message.find(kw) {
                    let tail = message[pos + kw.len()..].trim();
                    let tok = tail
                        .split(|c: char| c.is_whitespace() || matches!(c, '，' | ',' | '。' | '；' | ';'))
                        .next()
                        .unwrap_or("")
                        .trim_matches(|c: char| matches!(c, '"' | '\'' | '「' | '」' | '“' | '”'));
                    if !tok.is_empty() {
                        return Some(tok.to_owned());
                    }
                }
            }
            None
        })
        .unwrap_or_else(|| format!("{} 守护实例", card.title));

    let (trigger_kind, interval_secs) = if let Some(secs) = extract_duration_secs(message) {
        ("interval".to_owned(), Some(secs))
    } else if lower.contains("定时") {
        ("interval".to_owned(), Some(3600))
    } else {
        ("manual".to_owned(), None)
    };

    let mut inputs = Map::new();
    for spec in &card.inputs {
        inputs.insert(spec.key.clone(), Value::String(spec.default.clone()));
    }
    Some(StewardAction::CreateInstance {
        card_id: card.id.clone(),
        name,
        trigger_kind,
        interval_secs,
        inputs,
        missed_ask_threshold: None,
    })
}

fn extract_quoted_name(text: &str) -> Option<String> {
    for (open, close) in [('「', '」'), ('“', '”'), ('"', '"')] {
        if let Some(start) = text.find(open) {
            let rest = &text[start + open.len_utf8()..];
            if let Some(end) = rest.find(close) {
                let inner = rest[..end].trim();
                if !inner.is_empty() && inner.chars().count() <= 80 {
                    return Some(inner.to_owned());
                }
            }
        }
    }
    None
}

fn extract_first_positive_int(text: &str) -> Option<u64> {
    let mut digits = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            break;
        }
    }
    digits.parse::<u64>().ok().filter(|&n| n > 0)
}
