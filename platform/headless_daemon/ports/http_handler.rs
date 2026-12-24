//! B6 HTTP / SSE / 静态资源 / 保险库工作台路由处理。

use super::*;

pub(super) fn handle_connection(mut stream: std::net::TcpStream, state: Arc<DaemonState>) {
    let req = match actual::read_http_request(&mut stream) {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(msg) => {
            let _ = actual::write_json_response(&mut stream, 400, &json!({"error": msg}));
            return;
        }
    };

    // 1. 静态前端资源：若配置了 CF_WEB_DIST_DIR（Calm Studio 新版前端），优先托管新版 UI，旧版 R5 保留在 /legacy 兜底
    if req.method == "GET"
        && !req.path.starts_with("/api/")
        && !req.path.starts_with("/cfmedia/")
    {
        if req.path == "/legacy" {
            if let Some((ctype, body)) = embedded_web_asset("/runtime.html") {
                let _ = actual::write_http_response(
                    &mut stream,
                    200,
                    "OK",
                    ctype,
                    body.as_bytes(),
                    &[
                        ("Cache-Control", "no-store, no-cache, must-revalidate"),
                        ("Pragma", "no-cache"),
                    ],
                );
                return;
            }
        }
        if let Some(ref dist_dir) = state.paths.web_dist_dir {
            if let Some((file_path, is_immutable)) =
                actual::resolve_safe_web_dist_asset(dist_dir, &req.path, &|s| {
                    safe_fs::is_safe_relative_path(s, false, false, Some(240))
                })
            {
                let cache_val = if is_immutable {
                    "public, max-age=31536000, immutable"
                } else {
                    "no-store, no-cache, must-revalidate"
                };
                let _ = actual::stream_file_response_ext(
                    &mut stream,
                    &file_path,
                    None,
                    false,
                    false,
                    &[("Cache-Control", cache_val)],
                );
                return;
            }
        }
        let asset_key = if req.path == "/" { "/runtime.html" } else { req.path.as_str() };
        if let Some((ctype, body)) = embedded_web_asset(asset_key) {
            let _ = actual::write_http_response(
                &mut stream,
                200,
                "OK",
                ctype,
                body.as_bytes(),
                &[
                    ("Cache-Control", "no-store, no-cache, must-revalidate"),
                    ("Pragma", "no-cache"),
                ],
            );
            return;
        }
        let _ = actual::write_json_response(&mut stream, 404, &json!({"error": "not_found"}));
        return;
    }

    // 2. API 鉴权（若设置了 CF_WEB_TOKEN）
    if !actual::check_web_token(&req, state.paths.web_token.as_deref()) {
        let _ = actual::write_json_response(&mut stream, 401, &json!({"error": "unauthorized"}));
        return;
    }

    // 3. API 路由
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/health") => {
            let uptime = actual::now_epoch_secs().saturating_sub(state.started_epoch);
            let media = actual::list_media_files(&state.paths.media_dir, &|p| {
                safe_fs::is_safe_relative_path(p, false, false, Some(240))
            });
            let cat = dispatch_desktop_request(&state.cmd_tx, json!({"op": "catalog"}))
                .unwrap_or_else(|_| json!({}));
            let card_dirs = state.card_dirs_snapshot();
            let card_flows = actual::discover_card_flows(&card_dirs, &state.paths.data_dir);
            let mounted_extensions = actual::detect_mounted_extensions(
                cat["cards"].as_array().map(Vec::as_slice).unwrap_or(&[]),
                &state.paths.news_db,
                &card_flows,
            );
            let _ = actual::write_json_response(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "mode": "headless",
                    "uptime_secs": uptime,
                    "public_url": state.paths.public_url,
                    "smtp_enabled": state.smtp.is_some(),
                    "artifact_count": media["artifact_count"],
                    "media_count": media["count"],
                    "media_bytes": media["total_bytes"],
                    "disk": media["disk"],
                    "mounted_extensions": mounted_extensions,
                    "card_flows": card_flows,
                    "news_db": state.paths.news_db.to_string_lossy(),
                }),
            );
        }
        ("GET", "/api/flows") => {
            let card_dirs = state.card_dirs_snapshot();
            let card_flows = actual::discover_card_flows(&card_dirs, &state.paths.data_dir);
            let _ = actual::write_json_response(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "card_flows": card_flows,
                }),
            );
        }
        ("POST", "/api/desktop_request") | ("POST", "/api/runtime/request") => {
            let body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        400,
                        &json!({"code": "input.invalid"}),
                    );
                    return;
                }
            };
            let is_release_mut = matches!(
                body["op"].as_str(),
                Some("card_hot_reload" | "card_rollback_release")
            );
            let (reply_tx, reply_rx) = oneshot::channel();
            if state
                .cmd_tx
                .send(DaemonCommand::DesktopRequest {
                    body,
                    reply: reply_tx,
                })
                .is_err()
            {
                let _ = actual::write_json_response(
                    &mut stream,
                    503,
                    &json!({"code": "run.unavailable"}),
                );
                return;
            }
            match reply_rx.blocking_recv() {
                Ok(Ok(val)) => {
                    if is_release_mut && val["ok"].as_bool() != Some(false) {
                        state.refresh_card_dirs();
                    }
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Ok(Err(api_err)) => {
                    let _ = actual::write_json_response(&mut stream, 400, &api_err);
                }
                Err(_) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        503,
                        &json!({"code": "run.unavailable"}),
                    );
                }
            }
        }
        ("GET", "/api/events") | ("GET", "/api/runtime/events") => {
            let _ = stream.set_read_timeout(None);
            let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
            if actual::write_sse_headers(&mut stream).is_err() {
                return;
            }
            let (sse_tx, sse_rx) = std::sync::mpsc::sync_channel::<Value>(64);
            let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
            if state
                .cmd_tx
                .send(DaemonCommand::SubscribeSse {
                    tx: sse_tx,
                    cancel: cancel_rx,
                })
                .is_err()
            {
                return;
            }
            while !state.stop_flag.load(Ordering::Acquire) {
                match sse_rx.recv_timeout(Duration::from_secs(15)) {
                    Ok(ev) => {
                        if actual::write_sse_event(&mut stream, "relay:event", &ev).is_err() {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if std::io::Write::write_all(&mut stream, b": keepalive\n\n").is_err()
                            || std::io::Write::flush(&mut stream).is_err()
                        {
                            break;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            drop(cancel_tx);
        }
        ("GET", "/api/index") => {
            // 面向 AI / Agent 的通用轻量化结构化 JSON 索引层：一跳获取全部已装载卡带、试跑、长期实例、通用产物血缘与按需挂载扩展
            let cat = dispatch_desktop_request(&state.cmd_tx, json!({"op": "catalog"})).unwrap_or_else(|_| json!({}));
            let insts = dispatch_desktop_request(&state.cmd_tx, json!({"op": "instance_list"})).unwrap_or_else(|_| json!({}));
            let fleet_ov = dispatch_desktop_request(&state.cmd_tx, json!({"op": "fleet_overview"})).unwrap_or_else(|_| json!({}));
            let media = actual::list_media_files(&state.paths.media_dir, &|p| {
                safe_fs::is_safe_relative_path(p, false, false, Some(240))
            });
            let cards_slice = cat["cards"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let card_dirs = state.card_dirs_snapshot();
            let card_flows = actual::discover_card_flows(&card_dirs, &state.paths.data_dir);
            let mounted_extensions = actual::detect_mounted_extensions(
                cards_slice,
                &state.paths.news_db,
                &card_flows,
            );

            let cards_idx: Vec<Value> = cards_slice
                .iter()
                .map(|c| {
                    let cid = c["id"].as_str().unwrap_or("");
                    let keys: Vec<Value> = c["inputs"]
                        .as_array()
                        .map(|xs| xs.iter().filter_map(|x| x.get("key").cloned()).collect())
                        .unwrap_or_default();
                    let ext_ids: Vec<Value> = mounted_extensions
                        .iter()
                        .filter(|e| {
                            e["card_ids"]
                                .as_array()
                                .is_some_and(|arr| arr.iter().any(|x| x.as_str() == Some(cid)))
                        })
                        .filter_map(|e| e.get("id").cloned())
                        .collect();
                    json!({
                        "id": c["id"],
                        "title": c["title"],
                        "input_keys": keys,
                        "extensions": ext_ids
                    })
                })
                .collect();
            let runs_idx: Vec<Value> = cat["runs"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .rev()
                        .take(10)
                        .map(|r| json!({"request_id": r["request_id"], "card_id": r["card_id"], "status": r["status"]}))
                        .collect()
                })
                .unwrap_or_default();
            let inst_idx: Vec<Value> = insts["instances"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .map(|i| {
                            json!({
                                "id": i["id"],
                                "name": i["name"],
                                "card_id": i["card_id"],
                                "status": i["status"],
                                "total_rounds": i["total_rounds"],
                                "last_round_status": i["last_round_status"],
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let artifacts_idx: Vec<Value> = media["artifacts"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .take(12)
                        .map(|e| {
                            json!({
                                "id": e["episode_id"],
                                "card_id": e["card_id"],
                                "title": e["episode_title"],
                                "created_at": e["created_at"],
                                "duration_sec": e["duration_sec"],
                                "inputs_used": e["inputs_used"],
                                "files": e["files"],
                                "source_count": e["sources_used"].as_array().map(|a| a.len()).unwrap_or(0),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let mut mounted_data = serde_json::Map::new();
            let mut news_summary = Value::Null;
            if !mounted_extensions.is_empty() || state.paths.news_db.is_file() {
                let news = actual::run_news_bridge(&json!({
                    "action": "query",
                    "db_path": state.paths.news_db.to_string_lossy(),
                    "limit": 10,
                    "sort": "heat"
                }))
                .unwrap_or_else(|_| json!({"ok": false}));
                let top_items: Vec<Value> = news["items"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .take(8)
                            .map(|n| {
                                json!({
                                    "id": n["id"],
                                    "cluster_id": n["cluster_id"],
                                    "title": n["zh_title"].as_str().filter(|s| !s.is_empty()).unwrap_or(n["title"].as_str().unwrap_or("")),
                                    "source": n["source"],
                                    "origin_type": n["primary_source_type"],
                                    "heat_score": n["heat_score"],
                                    "flag": n["editorial_flag"],
                                    "quotes_count": n["quotes"].as_array().map(|a| a.len()).unwrap_or(0),
                                    "assets_count": n["assets"].as_array().map(|a| a.len()).unwrap_or(0),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let summary_obj = json!({
                    "total": news["total"],
                    "clusters_total": news["clusters_total"],
                    "quotes_total": news["quotes_total"],
                    "assets_total": news["assets_total"],
                    "facets": news["facets"],
                    "top_items": top_items,
                });
                if !mounted_extensions.is_empty() {
                    mounted_data.insert("cartridge-datastore".into(), summary_obj.clone());
                }
                news_summary = summary_obj;
            }

            let fleet_alerts: Vec<Value> = fleet_ov["fleet"]["instances"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter(|i| {
                            i["has_active_briefing"].as_bool() == Some(true)
                                || i["status"].as_str() == Some("needs_attention")
                                || i["missed_pending_count"].as_u64().unwrap_or(0) > 0
                        })
                        .map(|i| {
                            json!({
                                "instance_id": i["id"],
                                "instance_name": i["name"],
                                "status": i["status"],
                                "missed_pending_count": i["missed_pending_count"],
                                "briefing_severity": i["briefing_severity"],
                                "briefing_summary": i["briefing_summary"],
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let index_payload = json!({
                "schema": "relay.console-index/1",
                "public_url": state.paths.public_url,
                "cards": cards_idx,
                "recent_runs": runs_idx,
                "instances": inst_idx,
                "fleet_summary": fleet_ov["summary"],
                "fleet_alerts": fleet_alerts,
                "usage": fleet_ov["usage"],
                "releases": fleet_ov["releases"],
                "artifacts_vault": {
                    "artifact_count": media["artifact_count"],
                    "raw_file_count": media["count"],
                    "artifacts": artifacts_idx,
                },
                "media_vault": {
                    "episode_count": media["episode_count"],
                    "raw_file_count": media["count"],
                    "episodes": artifacts_idx,
                },
                "mounted_extensions": mounted_extensions,
                "mounted_data": mounted_data,
                "card_flows": card_flows,
                "news_vault": news_summary,
                "drilldown": {
                    "run_detail": "POST /api/desktop_request {op:'read', card_id, request_id}",
                    "instance_detail": "POST /api/desktop_request {op:'instance_detail', instance_id}",
                    "fleet_overview": "POST /api/desktop_request {op:'fleet_overview'}",
                    "fleet_ask": "POST /api/desktop_request {op:'fleet_ask', message}",
                    "artifacts_list": "GET /api/media",
                    "flows": "GET /api/flows",
                    "usage": "GET /api/usage",
                    "budget_update": "POST /api/budget",
                    "releases": "GET /api/releases",
                    "hot_reload": "POST /api/hot-reload",
                    "rollback": "POST /api/rollback {card_id, target_rev?, reason?}",
                    "deploy_release": "POST /api/deploy-release {card_id, files:[{path,text|base64}], view?, note?}",
                    "vault_state": "GET|POST /api/vault/{card_id}/{vault_id}/state",
                    "datastore_query": "GET /api/news?q=&flag=&origin_type=&evidence=&source=&sort=heat|latest|quotes|assets|mentions",
                }
            });
            let _ = actual::write_json_response(&mut stream, 200, &index_payload);
        }
        ("GET", "/api/usage") => {
            match dispatch_desktop_request(&state.cmd_tx, json!({"op": "usage_overview"})) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/budget") => {
            let mut body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"code": "input.invalid"}));
                    return;
                }
            };
            if let Some(m) = body.as_object_mut() {
                m.insert("op".into(), json!("budget_update"));
            }
            match dispatch_desktop_request(&state.cmd_tx, body) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("GET", "/api/releases") => {
            let card_id = req.query.get("card_id").cloned();
            let payload = match card_id {
                Some(cid) if !cid.is_empty() => json!({"op": "card_releases_list", "card_id": cid}),
                _ => json!({"op": "card_releases_list"}),
            };
            match dispatch_desktop_request(&state.cmd_tx, payload) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/hot-reload") => {
            match dispatch_desktop_request(&state.cmd_tx, json!({"op": "card_hot_reload"})) {
                Ok(val) => {
                    if val["ok"].as_bool() == Some(false) {
                        let code = if is_busy_error_payload(&val) { 409 } else { 400 };
                        let _ = actual::write_json_response(&mut stream, code, &val);
                    } else {
                        state.refresh_card_dirs();
                        let _ = actual::write_json_response(&mut stream, 200, &val);
                    }
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/rollback") => {
            let mut body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"code": "input.invalid"}));
                    return;
                }
            };
            if let Some(m) = body.as_object_mut() {
                m.insert("op".into(), json!("card_rollback_release"));
            }
            match dispatch_desktop_request(&state.cmd_tx, body) {
                Ok(val) => {
                    if val["ok"].as_bool() == Some(false) {
                        let code = if is_busy_error_payload(&val) { 409 } else { 400 };
                        let _ = actual::write_json_response(&mut stream, code, &val);
                    } else {
                        state.refresh_card_dirs();
                        let _ = actual::write_json_response(&mut stream, 200, &val);
                    }
                }
                Err(err) => {
                    let _ = actual::write_json_response(&mut stream, 400, &err);
                }
            }
        }
        ("POST", "/api/deploy-release") => {
            let body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "无效 JSON"}));
                    return;
                }
            };
            let Some(card_id) = body["card_id"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned) else {
                let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "缺少 card_id"}));
                return;
            };
            let Some(files_arr) = body["files"].as_array() else {
                let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "缺少 files 数组"}));
                return;
            };
            let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(files_arr.len());
            for item in files_arr {
                let Some(rel) = item["path"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": "files 项缺少 path"}));
                    return;
                };
                let bytes = if let Some(b64) = item["base64"].as_str() {
                    match actual::decode_base64_std(b64) {
                        Ok(b) => b,
                        Err(e) => {
                            let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": format!("文件 {rel} base64 解码失败：{e}")}));
                            return;
                        }
                    }
                } else if let Some(text) = item["text"].as_str() {
                    text.as_bytes().to_vec()
                } else {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": format!("文件 {rel} 缺少 text 或 base64")}));
                    return;
                };
                files.push((rel.to_owned(), bytes));
            }
            let view = body.get("view").filter(|v| v.is_object()).cloned();
            let note = body["note"].as_str().map(str::to_owned);
            let activate_if_idle = body["activate_if_idle"].as_bool().unwrap_or(true);
            let (reply_tx, reply_rx) = oneshot::channel();
            if state
                .cmd_tx
                .send(DaemonCommand::DeployRelease {
                    card_id,
                    files,
                    view,
                    note,
                    activate_if_idle,
                    reply: reply_tx,
                })
                .is_err()
            {
                let _ = actual::write_json_response(&mut stream, 503, &json!({"ok": false, "error": "run.unavailable"}));
                return;
            }
            match reply_rx.blocking_recv() {
                Ok(Ok(val)) => {
                    if val["ok"].as_bool() == Some(false) {
                        let code = if is_busy_error_payload(&val) { 409 } else { 400 };
                        let _ = actual::write_json_response(&mut stream, code, &val);
                    } else {
                        state.refresh_card_dirs();
                        let _ = actual::write_json_response(&mut stream, 200, &val);
                    }
                }
                Ok(Err(msg)) => {
                    let _ = actual::write_json_response(&mut stream, 400, &json!({"ok": false, "error": msg}));
                }
                Err(_) => {
                    let _ = actual::write_json_response(&mut stream, 503, &json!({"ok": false, "error": "run.unavailable"}));
                }
            }
        }
        ("GET", "/api/media") => {
            let payload = actual::list_media_files(&state.paths.media_dir, &|p| {
                safe_fs::is_safe_relative_path(p, false, false, Some(240))
            });
            let _ = actual::write_json_response(&mut stream, 200, &payload);
        }
        ("GET", "/api/media/by-path") | ("GET", "/cfmedia/file") => {
            let raw_path = req.query.get("path").map(String::as_str).unwrap_or("");
            let card_dirs = state.card_dirs_snapshot();
            match actual::resolve_safe_by_path_media(
                raw_path,
                &state.paths.media_dir,
                &state.paths.evidence_dir,
                &state.paths.data_dir,
                &state.paths.runs_root,
                &card_dirs,
                &safe_fs::path_is_within,
            ) {
                Ok(file_path) => {
                    let range = req.headers.get("range").map(String::as_str);
                    let dl = req.query.get("download").is_some_and(|v| v == "1" || v == "true");
                    let _ = actual::stream_file_response_ext(
                        &mut stream,
                        &file_path,
                        range,
                        dl,
                        false,
                        &[],
                    );
                }
                Err((code, msg)) => {
                    let _ = actual::write_json_response(&mut stream, code, &json!({"error": msg}));
                }
            }
        }
        ("GET", "/api/local-text") => {
            let raw_path = req.query.get("path").map(String::as_str).unwrap_or("");
            let card_dirs = state.card_dirs_snapshot();
            match actual::resolve_safe_by_path_media(
                raw_path,
                &state.paths.media_dir,
                &state.paths.evidence_dir,
                &state.paths.data_dir,
                &state.paths.runs_root,
                &card_dirs,
                &safe_fs::path_is_within,
            ) {
                Ok(file_path) => match std::fs::metadata(&file_path) {
                    Ok(meta) if meta.len() > 2 * 1024 * 1024 => {
                        let _ = actual::write_json_response(
                            &mut stream,
                            413,
                            &json!({"error": "文本文件超过 2 MiB 预览上限"}),
                        );
                    }
                    Ok(_) => match std::fs::read(&file_path) {
                        Ok(bytes) => {
                            let text = String::from_utf8_lossy(&bytes);
                            let _ = actual::write_http_response(
                                &mut stream,
                                200,
                                "OK",
                                "text/plain; charset=utf-8",
                                text.as_bytes(),
                                &[("Cache-Control", "no-store")],
                            );
                        }
                        Err(_) => {
                            let _ = actual::write_json_response(
                                &mut stream,
                                500,
                                &json!({"error": "读取文本文件失败"}),
                            );
                        }
                    },
                    Err(_) => {
                        let _ = actual::write_json_response(
                            &mut stream,
                            404,
                            &json!({"error": "文件不存在"}),
                        );
                    }
                },
                Err((code, msg)) => {
                    let _ = actual::write_json_response(&mut stream, code, &json!({"error": msg}));
                }
            }
        }
        ("GET", p) if p.starts_with("/api/media/file/") => {
            let rel = p.trim_start_matches("/api/media/file/");
            match actual::resolve_safe_media_file(&state.paths.media_dir, rel, &|s| {
                safe_fs::is_safe_relative_path(s, false, false, Some(240))
            }) {
                Ok(file_path) => {
                    let range = req.headers.get("range").map(String::as_str);
                    let dl = req.query.get("download").is_some_and(|v| v == "1" || v == "true");
                    let _ = actual::stream_file_response(&mut stream, &file_path, range, dl);
                }
                Err(msg) => {
                    let _ = actual::write_json_response(&mut stream, 404, &json!({"error": msg}));
                }
            }
        }
        ("GET", p) if p.starts_with("/api/vault/") => {
            handle_vault_get(&mut stream, &req, p, &state);
        }
        ("POST", p) if p.starts_with("/api/vault/") => {
            handle_vault_post(&mut stream, &req, p, &state);
        }
        ("GET", p) if p.starts_with("/api/evidence/file/") => {
            let rel = p.trim_start_matches("/api/evidence/file/");
            match actual::resolve_safe_media_file(&state.paths.evidence_dir, rel, &|s| {
                safe_fs::is_safe_relative_path(s, false, false, Some(240))
            }) {
                Ok(file_path) => {
                    let range = req.headers.get("range").map(String::as_str);
                    let _ = actual::stream_file_response(&mut stream, &file_path, range, false);
                }
                Err(msg) => {
                    let _ = actual::write_json_response(&mut stream, 404, &json!({"error": msg}));
                }
            }
        }
        ("GET", "/api/news") => {
            let req_json = json!({
                "action": "query",
                "db_path": state.paths.news_db.to_string_lossy(),
                "q": req.query.get("q").cloned().unwrap_or_default(),
                "source": req.query.get("source").cloned().unwrap_or_default(),
                "flag": req.query.get("flag").cloned().unwrap_or_default(),
                "origin_type": req.query.get("origin_type").cloned().unwrap_or_default(),
                "evidence": req.query.get("evidence").cloned().unwrap_or_default(),
                "used": req.query.get("used").cloned().unwrap_or_default(),
                "sort": req.query.get("sort").cloned().unwrap_or_else(|| "heat".into()),
                "unused_only": req.query.get("unused").is_some_and(|v| v == "1" || v == "true"),
                "limit": req.query.get("limit").and_then(|v| v.parse::<u32>().ok()).unwrap_or(80),
            });
            match actual::run_news_bridge(&req_json) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        500,
                        &json!({"ok": false, "error": err}),
                    );
                }
            }
        }
        ("POST", "/api/news/flag") => {
            let body: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(_) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        400,
                        &json!({"ok": false, "error": "无效 JSON"}),
                    );
                    return;
                }
            };
            let req_json = json!({
                "action": "flag",
                "db_path": state.paths.news_db.to_string_lossy(),
                "id": body["id"],
                "flag": body["flag"],
            });
            match actual::run_news_bridge(&req_json) {
                Ok(val) => {
                    let _ = actual::write_json_response(&mut stream, 200, &val);
                }
                Err(err) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        400,
                        &json!({"ok": false, "error": err}),
                    );
                }
            }
        }
        ("POST", "/api/notify/test") => {
            let Some(ref cfg) = state.smtp else {
                let _ = actual::write_json_response(
                    &mut stream,
                    400,
                    &json!({"ok": false, "error": "未配置 CF_SMTP_USER / CF_SMTP_PASS，无法发送测试邮件"}),
                );
                return;
            };
            let body = format!(
                "这是来自 CF-Relay 无头运行台的 QQ 邮箱连通测试。\n远程运行台地址：{}\n",
                cfg.public_url
            );
            match actual::send_smtp_email(cfg, "[CF-Relay] QQ 邮箱通知测试成功", &body) {
                Ok(()) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        200,
                        &json!({"ok": true, "to": cfg.to}),
                    );
                }
                Err(err) => {
                    let _ = actual::write_json_response(
                        &mut stream,
                        500,
                        &json!({"ok": false, "error": err}),
                    );
                }
            }
        }
        _ => {
            let _ = actual::write_json_response(&mut stream, 404, &json!({"error": "not_found"}));
        }
    }
}

fn is_busy_error_payload(val: &Value) -> bool {
    let err_text = val["error"].as_str().unwrap_or("");
    let lower = err_text.to_ascii_lowercase();
    err_text.contains("正在执行")
        || err_text.contains("运行中")
        || lower.contains("busy")
        || val["code"].as_str().is_some_and(|c| c.ends_with(".busy"))
}

fn parse_vault_route(path: &str) -> Option<(&str, &str, &str)> {
    let trimmed = path.strip_prefix("/api/vault/")?;
    let mut parts = trimmed.splitn(3, '/');
    let card_id = parts.next()?.trim();
    let vault_id = parts.next()?.trim();
    let rest = parts.next()?.trim();
    if card_id.is_empty() || vault_id.is_empty() || rest.is_empty() {
        return None;
    }
    Some((card_id, vault_id, rest))
}

fn handle_vault_get(
    stream: &mut std::net::TcpStream,
    req: &actual::HttpRequest,
    path: &str,
    state: &DaemonState,
) {
    let Some((card_id, vault_id, rest)) = parse_vault_route(path) else {
        let _ = actual::write_json_response(stream, 404, &json!({"error": "vault_route_invalid"}));
        return;
    };

    let card_dirs = state.card_dirs_snapshot();

    if rest == "state" {
        if let Err(msg) = actual::find_declared_workbench_vault(&card_dirs, card_id, vault_id) {
            let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": msg}));
            return;
        }
        match actual::read_vault_state(&state.paths.data_dir, card_id, vault_id) {
            Ok(doc) => {
                let summary = actual::summarize_vault_state(&doc);
                let _ = actual::write_json_response(
                    stream,
                    200,
                    &json!({"ok": true, "state": doc, "summary": summary}),
                );
            }
            Err(msg) => {
                let _ = actual::write_json_response(stream, 400, &json!({"ok": false, "error": msg}));
            }
        }
        return;
    }

    if let Some(font_key) = rest.strip_prefix("fonts/") {
        if let Err(msg) = actual::find_declared_workbench_vault(&card_dirs, card_id, vault_id) {
            let _ = actual::write_json_response(stream, 404, &json!({"error": msg}));
            return;
        }
        match actual::resolve_system_font(font_key) {
            Some(font_path) => {
                let range = req.headers.get("range").map(String::as_str);
                let _ = actual::stream_file_response_ext(
                    stream,
                    &font_path,
                    range,
                    false,
                    false,
                    &[("Cache-Control", "public, max-age=86400")],
                );
            }
            None => {
                let _ = actual::write_json_response(stream, 404, &json!({"error": "font_not_found"}));
            }
        }
        return;
    }

    if let Some(data_rel) = rest.strip_prefix("data/") {
        match actual::resolve_vault_data_file(
            &card_dirs,
            &state.paths.data_dir,
            card_id,
            vault_id,
            data_rel,
            &|s| safe_fs::is_safe_relative_path(s, false, false, Some(240)),
        ) {
            Ok(file_path) => {
                let range = req.headers.get("range").map(String::as_str);
                let _ = actual::stream_file_response_ext(stream, &file_path, range, false, true, &[]);
            }
            Err(msg) => {
                let _ = actual::write_json_response(stream, 404, &json!({"error": msg}));
            }
        }
        return;
    }

    let asset_rel = rest.strip_prefix("assets/").unwrap_or(rest);
    match actual::resolve_vault_asset(&card_dirs, card_id, vault_id, asset_rel, &|s| {
        safe_fs::is_safe_relative_path(s, false, false, Some(240))
    }) {
        Ok(file_path) => {
            let range = req.headers.get("range").map(String::as_str);
            let cookie_header = state
                .paths
                .web_token
                .as_deref()
                .filter(|s| !s.is_empty())
                .and_then(|tok| {
                    let is_html = file_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("html"));
                    (is_html && req.query.get("token").is_some_and(|v| v == tok))
                        .then(|| format!("cf_token={tok}; Path=/api/vault/; HttpOnly; SameSite=Strict"))
                });
            let mut extra: Vec<(&str, &str)> = Vec::new();
            if let Some(ref ch) = cookie_header {
                extra.push(("Set-Cookie", ch.as_str()));
            }
            let _ = actual::stream_file_response_ext(stream, &file_path, range, false, true, &extra);
        }
        Err(msg) => {
            let _ = actual::write_json_response(stream, 404, &json!({"error": msg}));
        }
    }
}

fn handle_vault_post(
    stream: &mut std::net::TcpStream,
    req: &actual::HttpRequest,
    path: &str,
    state: &DaemonState,
) {
    let Some((card_id, vault_id, rest)) = parse_vault_route(path) else {
        let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": "vault_route_invalid"}));
        return;
    };
    if rest != "state" {
        let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": "not_found"}));
        return;
    }
    let card_dirs = state.card_dirs_snapshot();
    if let Err(msg) = actual::find_declared_workbench_vault(&card_dirs, card_id, vault_id) {
        let _ = actual::write_json_response(stream, 404, &json!({"ok": false, "error": msg}));
        return;
    }
    let body: Value = match serde_json::from_slice(&req.body) {
        Ok(v) => v,
        Err(_) => {
            let _ = actual::write_json_response(stream, 400, &json!({"ok": false, "error": "无效 JSON"}));
            return;
        }
    };
    match actual::write_vault_state(
        &state.paths.data_dir,
        card_id,
        vault_id,
        &body,
        &safe_fs::atomic_write_bytes_replace,
    ) {
        Ok(doc) => {
            let summary = actual::summarize_vault_state(&doc);
            let _ = actual::write_json_response(
                stream,
                200,
                &json!({"ok": true, "state": doc, "summary": summary}),
            );
        }
        Err(msg) => {
            let _ = actual::write_json_response(stream, 400, &json!({"ok": false, "error": msg}));
        }
    }
}

