//! B6 纯命令行 `ctl` 客户端实现。

use super::*;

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
                let encoded: String = q
                    .bytes()
                    .map(|b| {
                        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                            (b as char).to_string()
                        } else {
                            format!("%{b:02X}")
                        }
                    })
                    .collect();
                format!("/api/news?limit=25&q={encoded}")
            };
            actual::http_client_json(base_url, "GET", &path, None, tok_ref)?
        }
        ["usage"] => actual::http_client_json(base_url, "GET", "/api/usage", None, tok_ref)?,
        ["releases"] => actual::http_client_json(base_url, "GET", "/api/releases", None, tok_ref)?,
        ["releases", card_id] => actual::http_client_json(
            base_url,
            "GET",
            &format!("/api/releases?card_id={card_id}"),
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
            return Err("用法：ctl [--url http://127.0.0.1:18420] [--json] <health|ls|detail <id>|wake <id>|pause <id>|resume <id>|catchup <id>|skip <id>|schedule <id> <manual|interval <secs>>|ask <id> <消息>|fleet-status|fleet <消息>|usage|releases [card_id]|reload|rollback <card_id> [rev_id]|logs <id>|media|news [关键词]|notify-test>".into());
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

