//! B6 纯命令行 `ctl` 客户端实现。

use super::*;

fn url_encode_component(raw: &str) -> String {
    raw.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn parse_budget_args(flags: &[&str]) -> Result<Value, String> {
    let mut scope = "fleet".to_owned();
    let mut instance_id: Option<String> = None;
    let mut daily_tokens: Option<u64> = None;
    let mut daily_cost: Option<f64> = None;
    let mut warn_pct: Option<u32> = None;
    let mut spike_limit: Option<u64> = None;
    let mut pause_on_limit: Option<bool> = None;

    let mut i = 0;
    while i < flags.len() {
        let flag = flags[i];
        let Some(&val) = flags.get(i + 1) else {
            return Err(format!("参数 `{flag}` 缺少取值"));
        };
        match flag {
            "--instance" => {
                scope = "instance".to_owned();
                instance_id = Some(val.to_owned());
            }
            "--daily-tokens" => {
                daily_tokens = Some(
                    val.parse::<u64>()
                        .map_err(|_| format!("非法 --daily-tokens 数值 `{val}`"))?,
                );
            }
            "--daily-cost" => {
                let parsed: f64 = val
                    .parse()
                    .map_err(|_| format!("非法 --daily-cost 数值 `{val}`"))?;
                if !parsed.is_finite() || parsed < 0.0 {
                    return Err(format!("--daily-cost 必须为非负有限数：`{val}`"));
                }
                daily_cost = Some(parsed);
            }
            "--warn-pct" => {
                warn_pct = Some(
                    val.parse::<u32>()
                        .map_err(|_| format!("非法 --warn-pct 数值 `{val}`"))?,
                );
            }
            "--spike-limit" => {
                spike_limit = Some(
                    val.parse::<u64>()
                        .map_err(|_| format!("非法 --spike-limit 数值 `{val}`"))?,
                );
            }
            "--pause-on-limit" => {
                pause_on_limit = match val.to_ascii_lowercase().as_str() {
                    "true" | "1" | "on" | "yes" => Some(true),
                    "false" | "0" | "off" | "no" => Some(false),
                    _ => return Err(format!("非法 --pause-on-limit 取值 `{val}`（需 true/false）")),
                };
            }
            other => {
                return Err(format!("未知 budget 参数 `{other}`"));
            }
        }
        i += 2;
    }

    if daily_tokens.is_none()
        && daily_cost.is_none()
        && warn_pct.is_none()
        && spike_limit.is_none()
        && pause_on_limit.is_none()
    {
        return Err(
            "用法：ctl budget [--instance <id>] [--daily-tokens N] [--daily-cost USD] [--warn-pct N] [--spike-limit N] [--pause-on-limit true|false]".into(),
        );
    }

    let mut body = serde_json::Map::new();
    body.insert("scope".into(), json!(scope));
    if let Some(iid) = instance_id {
        body.insert("instance_id".into(), json!(iid));
    }
    if let Some(v) = daily_tokens {
        body.insert("daily_token_limit".into(), json!(v));
    }
    if let Some(v) = daily_cost {
        body.insert("daily_cost_limit_usd".into(), json!(v));
    }
    if let Some(v) = warn_pct {
        body.insert("warn_pct".into(), json!(v));
    }
    if let Some(v) = spike_limit {
        body.insert("round_token_spike_limit".into(), json!(v));
    }
    if let Some(v) = pause_on_limit {
        body.insert("pause_on_limit".into(), json!(v));
    }
    Ok(Value::Object(body))
}

/// 纯命令行 `ctl` 客户端入口：零锁冲突操作后台正在运行的 `serve-runtime` 实例。
pub fn run_ctl_cli(base_url: &str, args: &[String], as_json: bool) -> Result<String, String> {
    let token = std::env::var("CF_WEB_TOKEN")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let tok_ref = token.as_deref();

    let (status, val) = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["health"] => actual::http_client_json(base_url, "GET", "/api/health", None, tok_ref)?,
        ["ls"] | ["list"] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_list"})),
            tok_ref,
        )?,
        ["detail", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_detail", "instance_id": id})),
            tok_ref,
        )?,
        ["wake", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_wake", "instance_id": id, "reason": "cli_wake"})),
            tok_ref,
        )?,
        ["pause", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_toggle", "instance_id": id, "action": "pause"})),
            tok_ref,
        )?,
        ["resume", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_toggle", "instance_id": id, "action": "resume"})),
            tok_ref,
        )?,
        ["catchup", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_resolve_missed", "instance_id": id, "decision": "catch_up_once"})),
            tok_ref,
        )?,
        ["skip", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_resolve_missed", "instance_id": id, "decision": "skip_to_next"})),
            tok_ref,
        )?,
        ["ask", id, rest @ ..] if !rest.is_empty() => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "steward_ask", "instance_id": id, "message": rest.join(" ")})),
            tok_ref,
        )?,
        ["confirm", target, proposal_id] => {
            let body = if *target == "fleet" {
                json!({"op": "steward_confirm_proposal", "scope": "fleet", "proposal_id": proposal_id, "decision": "confirm"})
            } else {
                json!({"op": "steward_confirm_proposal", "scope": "instance", "instance_id": target, "proposal_id": proposal_id, "decision": "confirm"})
            };
            actual::http_client_json(base_url, "POST", "/api/desktop_request", Some(&body), tok_ref)?
        }
        ["confirm", target, proposal_id, decision] => {
            if !matches!(*decision, "confirm" | "reject") {
                return Err(format!("非法确认动作 `{decision}`，仅支持 confirm 或 reject"));
            }
            let body = if *target == "fleet" {
                json!({"op": "steward_confirm_proposal", "scope": "fleet", "proposal_id": proposal_id, "decision": decision})
            } else {
                json!({"op": "steward_confirm_proposal", "scope": "instance", "instance_id": target, "proposal_id": proposal_id, "decision": decision})
            };
            actual::http_client_json(base_url, "POST", "/api/desktop_request", Some(&body), tok_ref)?
        }
        ["ack", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "steward_ack_briefing", "instance_id": id})),
            tok_ref,
        )?,
        ["fleet-status"] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "fleet_overview"})),
            tok_ref,
        )?,
        ["fleet", rest @ ..] if !rest.is_empty() => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "fleet_ask", "message": rest.join(" ")})),
            tok_ref,
        )?,
        ["schedule", id, "manual"] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_update_trigger", "instance_id": id, "trigger_kind": "manual", "interval_secs": null})),
            tok_ref,
        )?,
        ["schedule", id, "interval", secs_str] => {
            let secs: u64 = secs_str
                .parse()
                .map_err(|_| format!("非法间隔秒数 `{secs_str}`"))?;
            actual::http_client_json(
                base_url,
                "POST",
                "/api/desktop_request",
                Some(&json!({"op": "instance_update_trigger", "instance_id": id, "trigger_kind": "interval", "interval_secs": secs})),
                tok_ref,
            )?
        }
        ["schedule", id, "daily_at", hhmm] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_update_trigger", "instance_id": id, "trigger_kind": "daily_at", "interval_secs": null, "daily_time": hhmm})),
            tok_ref,
        )?,
        ["schedule", id, "daily_at", hhmm, tz_str] => {
            let tz: i32 = tz_str
                .parse()
                .map_err(|_| format!("非法时区偏移分钟数 `{tz_str}`"))?;
            actual::http_client_json(
                base_url,
                "POST",
                "/api/desktop_request",
                Some(&json!({"op": "instance_update_trigger", "instance_id": id, "trigger_kind": "daily_at", "interval_secs": null, "daily_time": hhmm, "tz_offset_mins": tz})),
                tok_ref,
            )?
        }
        ["logs", id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/desktop_request",
            Some(&json!({"op": "instance_detail", "instance_id": id})),
            tok_ref,
        )?,
        ["media"] => actual::http_client_json(base_url, "GET", "/api/media", None, tok_ref)?,
        ["news", rest @ ..] => {
            let q = rest.join(" ");
            let path = if q.is_empty() {
                "/api/news?limit=25".to_owned()
            } else {
                format!("/api/news?limit=25&q={}", url_encode_component(&q))
            };
            actual::http_client_json(base_url, "GET", &path, None, tok_ref)?
        }
        ["usage"] => actual::http_client_json(base_url, "GET", "/api/usage", None, tok_ref)?,
        ["budget", flags @ ..] => {
            let body = parse_budget_args(flags)?;
            actual::http_client_json(base_url, "POST", "/api/budget", Some(&body), tok_ref)?
        }
        ["releases"] => actual::http_client_json(base_url, "GET", "/api/releases", None, tok_ref)?,
        ["releases", card_id] => actual::http_client_json(
            base_url,
            "GET",
            &format!("/api/releases?card_id={}", url_encode_component(card_id)),
            None,
            tok_ref,
        )?,
        ["reload"] => {
            actual::http_client_json(base_url, "POST", "/api/hot-reload", Some(&json!({})), tok_ref)?
        }
        ["rollback", card_id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/rollback",
            Some(&json!({"card_id": card_id})),
            tok_ref,
        )?,
        ["rollback", card_id, rev_id] => actual::http_client_json(
            base_url,
            "POST",
            "/api/rollback",
            Some(&json!({"card_id": card_id, "target_rev": rev_id})),
            tok_ref,
        )?,
        ["notify-test"] => {
            actual::http_client_json(base_url, "POST", "/api/notify/test", Some(&json!({})), tok_ref)?
        }
        _ => {
            return Err("用法：ctl [--url http://127.0.0.1:18420] [--json] <health|ls|detail <id>|wake <id>|pause <id>|resume <id>|catchup <id>|skip <id>|schedule <id> <manual|interval <secs>|daily_at <HH:MM> [tz_mins]>|ask <id> <消息>|confirm <id|fleet> <proposal_id> [confirm|reject]|ack <id>|fleet-status|fleet <消息>|usage|budget [--instance <id>] [--daily-tokens N] [--daily-cost USD] [--warn-pct N]|releases [card_id]|reload|rollback <card_id> [rev_id]|logs <id>|media|news [关键词]|notify-test>".into());
        }
    };

    if status >= 400 {
        return Err(format!("请求失败（HTTP {status}）：{val}"));
    }
    if as_json {
        return serde_json::to_string_pretty(&val).map_err(|e| e.to_string());
    }
    match args.first().map(String::as_str) {
        Some("ls" | "list") => Ok(actual::format_instances_table(&val)),
        Some("usage") => Ok(actual::format_usage_summary_text(&val)),
        Some("releases") => Ok(actual::format_releases_table(&val)),
        Some("logs") => {
            let mut out = Vec::new();
            if let Some(logs) = val["logs"].as_array() {
                for l in logs {
                    out.push(format!(
                        "[{}] ({}) {}",
                        l["timestamp_epoch"],
                        l["kind"].as_str().unwrap_or(""),
                        l["message"].as_str().unwrap_or("")
                    ));
                }
            }
            if out.is_empty() {
                Ok("（暂无日志）".into())
            } else {
                Ok(out.join("\n"))
            }
        }
        _ => serde_json::to_string_pretty(&val).map_err(|e| e.to_string()),
    }
}

