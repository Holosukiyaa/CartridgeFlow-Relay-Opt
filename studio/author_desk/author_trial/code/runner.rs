//! C3d 核心真实试跑引擎（单步 / 向下级联 / 扫频 / 上游继承与自动前置）。

use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::Path,
    time::{Duration, Instant},
};

use super::{
    live_mcp::{
        LiveRoleConn, StderrBuffer, harvest_step_images, invoke_single_step_on_conn,
        shutdown_all_conns, summarize_stderr,
    },
    planning::{
        collect_ancestor_chain, compute_value_diff, extract_checks_summary, plan_trial_steps,
    },
    store::{
        LatestStepEntry, LoadedPreviewImage, TrialCallbacks, TrialExecutionResult, TrialImageMeta,
        TrialRecord, TrialRequest, TrialRoleSpec, TrialStepOutcome, atomic_write_json, load_pins,
        now_epoch_secs, save_pins, sha256_hex, trial_store_root,
    },
};

pub const MAX_PREVIEW_IMAGES: usize = 6;
pub const MAX_SWEEP_VALUES: usize = 6;

/// 核心真实试跑入口：免 prepare、复用 R1 干净环境、不碰 R3a、一次返回图片+结构化摘要+未脱敏报错。
#[allow(clippy::too_many_arguments)]
pub async fn run_trial_core(
    cards_root: &Path,
    runs_root: &Path,
    card: &Value,
    default_inputs: &Map<String, Value>,
    roles_map: &BTreeMap<String, TrialRoleSpec>,
    cwd: &Path,
    timeout: Duration,
    req: &TrialRequest,
    callbacks: &TrialCallbacks<'_>,
) -> Result<TrialExecutionResult, String> {
    let total_t0 = Instant::now();
    let store_root = trial_store_root(runs_root);
    fs::create_dir_all(store_root.join("trials")).map_err(|e| format!("创建试跑仓失败：{e}"))?;

    let mut pins = load_pins(runs_root);
    let seq = pins.next_seq.max(1);
    let trial_id = format!("trial-{seq:04}");
    pins.next_seq = seq + 1;
    save_pins(runs_root, &pins)?;

    let trial_dir = store_root.join("trials").join(&trial_id);
    fs::create_dir_all(&trial_dir).map_err(|e| format!("创建试跑目录失败：{e}"))?;

    // 1. 组装最终入参（草稿默认值 + 本次 overrides）与预设策略上下文文件
    let mut merged_inputs = default_inputs.clone();
    for (k, v) in &req.overrides {
        merged_inputs.insert(k.clone(), v.clone());
    }

    let mut extra_env: Vec<(OsString, OsString)> = Vec::new();
    // 平台原生人工接力与跨卡带共享媒体资产仓路径注入（隔离于 R3a 正式存证库）
    let runs_parent = runs_root.parent().unwrap_or(runs_root);
    let relays_root_name = runs_root
        .file_name()
        .map(|n| format!("{}-relays", n.to_string_lossy()))
        .unwrap_or_else(|| "relay-relays".to_owned());
    let safe_cid = if !req.card_id.is_empty()
        && req.card_id.len() <= 64
        && req.card_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        req.card_id.as_str()
    } else {
        "_default"
    };
    let relay_card_dir = runs_parent.join(&relays_root_name).join(safe_cid);
    let media_vault_root = runs_parent.join("vaults");
    extra_env.push((
        OsString::from("CF_RELAY_STATE_DIR"),
        OsString::from(relay_card_dir.to_string_lossy().trim_start_matches(r"\\?\")),
    ));
    extra_env.push((
        OsString::from("CF_MEDIA_VAULT_ROOT"),
        OsString::from(media_vault_root.to_string_lossy().trim_start_matches(r"\\?\")),
    ));
    if req.preset_id.is_some() || !req.step_strategies.is_empty() {
        let strat_path = trial_dir.join("preset_strategy.json");
        let strat_doc = json!({
            "schema": "relay.preset-runtime/1",
            "preset_id": req.preset_id,
            "preset_name": req.preset_name,
            "stop_after": req.stop_after,
            "skipped_steps": req.skipped_steps,
            "steps": req.step_strategies,
        });
        atomic_write_json(&strat_path, &strat_doc)?;
        extra_env.push((
            OsString::from("CF_RELAY_PRESET_FILE"),
            OsString::from(strat_path.to_string_lossy().trim_start_matches(r"\\?\")),
        ));
        if let Some(pid) = &req.preset_id {
            extra_env.push((OsString::from("CF_RELAY_PRESET_ID"), OsString::from(pid)));
        }
    }

    // 2. 计算计划执行步骤与外部上游依赖（若处于预设裁枝/提前止步模式，按预设过滤下游跳过步骤）
    let (raw_selected_steps, _) = plan_trial_steps(card, &req.step_id, req.downstream)?;
    let mut effective_skipped: BTreeMap<String, String> = req.skipped_steps.clone();
    if let Some(sa) = req.stop_after.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let all_ids: Vec<&str> = card["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s["id"].as_str())
            .collect();
        if let Some(pos) = all_ids.iter().position(|id| *id == sa) {
            for sid in all_ids.iter().skip(pos + 1) {
                effective_skipped
                    .entry((*sid).to_owned())
                    .or_insert_with(|| "stop_after".to_owned());
            }
        }
    }
    let selected_steps: Vec<String> = if req.downstream {
        raw_selected_steps
            .iter()
            .filter(|sid| !effective_skipped.contains_key(*sid))
            .cloned()
            .collect()
    } else {
        raw_selected_steps.clone()
    };
    let skipped_in_plan: Vec<(String, String)> = if req.downstream {
        raw_selected_steps
            .iter()
            .filter_map(|sid| effective_skipped.get(sid).map(|r| (sid.clone(), r.clone())))
            .collect()
    } else {
        Vec::new()
    };
    let selected_set: BTreeSet<String> = selected_steps.iter().cloned().collect();
    let mut external_deps = Vec::new();
    for sid in &selected_steps {
        if let Some(step_obj) = card["steps"]
            .as_array()
            .and_then(|arr| arr.iter().find(|s| s["id"].as_str() == Some(sid.as_str())))
        {
            if let Some(args_obj) = step_obj["args"].as_object() {
                for v in args_obj.values() {
                    if let Some(dep) = v.get("step").and_then(Value::as_str) {
                        if !selected_set.contains(dep)
                            && !effective_skipped.contains_key(dep)
                            && !external_deps.iter().any(|x| x == dep)
                        {
                            external_deps.push(dep.to_owned());
                        }
                    }
                }
            }
        }
    }

    // 3. 解析上游依赖：upstream_overrides > locked > latest；被预设 bypass 跳过的上游优先复用已锁定/最近结果，否则注入旁路占位对象
    let mut step_values: BTreeMap<String, Value> = BTreeMap::new();
    let mut upstream_sources: BTreeMap<String, String> = BTreeMap::new();
    for (skipped_dep, reason) in &effective_skipped {
        if let Some(ov) = req.upstream_overrides.get(skipped_dep) {
            step_values.insert(skipped_dep.clone(), ov.clone());
            upstream_sources.insert(skipped_dep.clone(), format!("bypass_override({reason})"));
        } else if let Some(locked) = pins.locked.get(skipped_dep) {
            step_values.insert(skipped_dep.clone(), locked.output.clone());
            upstream_sources.insert(skipped_dep.clone(), format!("bypass_locked:v{}({})", locked.version, locked.trial_id));
        } else if let Some(latest) = pins.latest.get(skipped_dep) {
            step_values.insert(skipped_dep.clone(), latest.output.clone());
            upstream_sources.insert(skipped_dep.clone(), format!("bypass_latest({})", latest.trial_id));
        } else {
            step_values.insert(skipped_dep.clone(), json!({"skipped_by_preset": reason, "relay_status": "bypassed"}));
            upstream_sources.insert(skipped_dep.clone(), format!("skipped_by_preset({reason})"));
        }
    }
    let mut missing_deps = Vec::new();
    for dep in &external_deps {
        if let Some(ov) = req.upstream_overrides.get(dep) {
            step_values.insert(dep.clone(), ov.clone());
            upstream_sources.insert(dep.clone(), "override".to_owned());
        } else if let Some(locked) = pins.locked.get(dep) {
            step_values.insert(dep.clone(), locked.output.clone());
            upstream_sources.insert(
                dep.clone(),
                format!("locked:v{}({})", locked.version, locked.trial_id),
            );
        } else if let Some(latest) = pins.latest.get(dep) {
            step_values.insert(dep.clone(), latest.output.clone());
            upstream_sources.insert(dep.clone(), format!("latest({})", latest.trial_id));
        } else {
            missing_deps.push(dep.clone());
        }
    }

    let mut prefix_steps = Vec::new();
    if !missing_deps.is_empty() {
        if req.auto_upstream {
            let have: BTreeSet<String> = step_values.keys().cloned().collect();
            prefix_steps = collect_ancestor_chain(card, &missing_deps, &have);
            for p in &prefix_steps {
                upstream_sources.insert(p.clone(), format!("auto_ran({trial_id})"));
            }
        } else {
            return Err(format!(
                "步骤 `{}` 依赖的上游步骤尚无已锁定或试跑结果：{}。请先试跑上游步骤，或传入 auto_upstream=true / upstream_overrides。",
                req.step_id,
                missing_deps.join(", ")
            ));
        }
    }

    // 记录对比基准（本次执行前的 prev_latest 与 locked）
    let prev_snapshot = pins.latest.get(&req.step_id).cloned();
    let locked_snapshot = pins.locked.get(&req.step_id).cloned();

    // 图片扫描目录：cards_root、bindings.cwd、人工接力仓、跨卡带共享媒体仓与各角色 artifacts_root
    let mut search_dirs = vec![
        cards_root.to_path_buf(),
        cwd.to_path_buf(),
        relay_card_dir.join("assets"),
        media_vault_root.clone(),
    ];
    if let Some(parent) = cards_root.parent() {
        search_dirs.push(parent.to_path_buf());
    }
    for spec in roles_map.values() {
        if let Some(ar) = &spec.artifacts_root_hint {
            search_dirs.push(ar.clone());
        }
    }

    let mut conns: BTreeMap<String, LiveRoleConn> = BTreeMap::new();
    let mut step_outcomes: Vec<TrialStepOutcome> = Vec::new();
    let mut image_metas: Vec<TrialImageMeta> = Vec::new();
    let mut loaded_images: Vec<LoadedPreviewImage> = Vec::new();
    let mut seen_img_hashes: BTreeSet<String> = BTreeSet::new();
    let mut overall_ok = true;
    let mut first_error: Option<(String, String)> = None;
    let mut spawn_err_stderr: Option<StderrBuffer> = None;
    let mut spawn_err_exit: Option<i32> = None;
    let mut awaiting_human_step: Option<String> = None;

    let mode = if req.sweep.is_some() {
        "sweep"
    } else if req.downstream {
        "downstream"
    } else {
        "single"
    };

    // 4. 先跑 auto_upstream 缺失前置（如有）
    let base_inputs_val = Value::Object(merged_inputs.clone());
    for pre in &prefix_steps {
        match invoke_single_step_on_conn(
            pre,
            card,
            &base_inputs_val,
            &step_values,
            roles_map,
            &extra_env,
            &mut conns,
            cwd,
            timeout,
            callbacks,
        )
        .await
        {
            Ok((role, tool_name, parsed, raw_res, elapsed_ms)) => {
                let digest = sha256_hex(serde_json::to_string(&parsed).unwrap_or_default().as_bytes());
                let before_imgs = image_metas.len();
                harvest_step_images(
                    &trial_dir,
                    &store_root,
                    pre,
                    None,
                    &raw_res,
                    &parsed,
                    &search_dirs,
                    &mut image_metas,
                    &mut loaded_images,
                    &mut seen_img_hashes,
                    1,
                    MAX_PREVIEW_IMAGES.saturating_sub(1),
                );
                let first_rel = image_metas.get(before_imgs).map(|m| m.rel_path.clone());
                pins.latest.insert(
                    pre.clone(),
                    LatestStepEntry {
                        step_id: pre.clone(),
                        trial_id: trial_id.clone(),
                        output: parsed.clone(),
                        output_digest: digest.clone(),
                        epoch: now_epoch_secs(),
                        preview_rel_path: first_rel,
                    },
                );
                let pre_awaiting = parsed
                    .get("relay_status")
                    .and_then(Value::as_str)
                    .map(|s| s == "awaiting_human")
                    .unwrap_or(false);
                step_values.insert(pre.clone(), parsed.clone());
                step_outcomes.push(TrialStepOutcome {
                    step_id: pre.clone(),
                    tool_name,
                    role,
                    ok: true,
                    elapsed_ms,
                    variant: Some("auto_upstream".to_owned()),
                    error_code: None,
                    error_message: None,
                    exit_code: Some(0),
                    checks: extract_checks_summary(&parsed),
                    output: Some(parsed),
                    output_digest: Some(digest),
                });
                if pre_awaiting {
                    awaiting_human_step = Some(pre.clone());
                    break;
                }
            }
            Err((role, tool_name, code, msg, elapsed_ms, exit_code, sbuf)) => {
                overall_ok = false;
                first_error = Some((code.clone(), msg.clone()));
                spawn_err_exit = exit_code;
                spawn_err_stderr = sbuf;
                step_outcomes.push(TrialStepOutcome {
                    step_id: pre.clone(),
                    tool_name,
                    role,
                    ok: false,
                    elapsed_ms,
                    variant: Some("auto_upstream".to_owned()),
                    error_code: Some(code),
                    error_message: Some(msg),
                    exit_code,
                    checks: json!({}),
                    output: None,
                    output_digest: None,
                });
                break;
            }
        }
    }

    // 5. 执行目标步骤（扫频模式 or 单步/向下级联模式；若上游自动前置停在人工接力节点，则优雅停下交棒）
    if overall_ok && awaiting_human_step.is_none() {
        if let Some(sweep) = &req.sweep {
            let vals: Vec<Value> = sweep.values.iter().take(MAX_SWEEP_VALUES).cloned().collect();
            for val in vals {
                let mut var_inputs = merged_inputs.clone();
                var_inputs.insert(sweep.param.clone(), val.clone());
                let var_label = format!(
                    "{}={}",
                    sweep.param,
                    val.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| val.to_string())
                );
                let var_val = Value::Object(var_inputs);
                match invoke_single_step_on_conn(
                    &req.step_id,
                    card,
                    &var_val,
                    &step_values,
                    roles_map,
                    &extra_env,
                    &mut conns,
                    cwd,
                    timeout,
                    callbacks,
                )
                .await
                {
                    Ok((role, tool_name, parsed, raw_res, elapsed_ms)) => {
                        let digest = sha256_hex(serde_json::to_string(&parsed).unwrap_or_default().as_bytes());
                        harvest_step_images(
                            &trial_dir,
                            &store_root,
                            &req.step_id,
                            Some(&var_label),
                            &raw_res,
                            &parsed,
                            &search_dirs,
                            &mut image_metas,
                            &mut loaded_images,
                            &mut seen_img_hashes,
                            1,
                            MAX_PREVIEW_IMAGES,
                        );
                        step_outcomes.push(TrialStepOutcome {
                            step_id: req.step_id.clone(),
                            tool_name,
                            role,
                            ok: true,
                            elapsed_ms,
                            variant: Some(var_label),
                            error_code: None,
                            error_message: None,
                            exit_code: Some(0),
                            checks: extract_checks_summary(&parsed),
                            output: Some(parsed),
                            output_digest: Some(digest),
                        });
                    }
                    Err((role, tool_name, code, msg, elapsed_ms, exit_code, sbuf)) => {
                        overall_ok = false;
                        if first_error.is_none() {
                            first_error = Some((code.clone(), msg.clone()));
                        }
                        if spawn_err_exit.is_none() {
                            spawn_err_exit = exit_code;
                        }
                        if spawn_err_stderr.is_none() {
                            spawn_err_stderr = sbuf;
                        }
                        step_outcomes.push(TrialStepOutcome {
                            step_id: req.step_id.clone(),
                            tool_name,
                            role,
                            ok: false,
                            elapsed_ms,
                            variant: Some(var_label),
                            error_code: Some(code),
                            error_message: Some(msg),
                            exit_code,
                            checks: json!({}),
                            output: None,
                            output_digest: None,
                        });
                    }
                }
            }
        } else {
            for sid in &selected_steps {
                match invoke_single_step_on_conn(
                    sid,
                    card,
                    &base_inputs_val,
                    &step_values,
                    roles_map,
                    &extra_env,
                    &mut conns,
                    cwd,
                    timeout,
                    callbacks,
                )
                .await
                {
                    Ok((role, tool_name, parsed, raw_res, elapsed_ms)) => {
                        let digest = sha256_hex(serde_json::to_string(&parsed).unwrap_or_default().as_bytes());
                        let before_imgs = image_metas.len();
                        let per_step_cap = if selected_steps.len() > 1 { 2 } else { MAX_PREVIEW_IMAGES };
                        harvest_step_images(
                            &trial_dir,
                            &store_root,
                            sid,
                            None,
                            &raw_res,
                            &parsed,
                            &search_dirs,
                            &mut image_metas,
                            &mut loaded_images,
                            &mut seen_img_hashes,
                            per_step_cap,
                            MAX_PREVIEW_IMAGES,
                        );
                        let first_rel = image_metas.get(before_imgs).map(|m| m.rel_path.clone());
                        pins.latest.insert(
                            sid.clone(),
                            LatestStepEntry {
                                step_id: sid.clone(),
                                trial_id: trial_id.clone(),
                                output: parsed.clone(),
                                output_digest: digest.clone(),
                                epoch: now_epoch_secs(),
                                preview_rel_path: first_rel,
                            },
                        );
                        let is_awaiting_human = parsed
                            .get("relay_status")
                            .and_then(Value::as_str)
                            .map(|s| s == "awaiting_human")
                            .unwrap_or(false);
                        step_values.insert(sid.clone(), parsed.clone());
                        step_outcomes.push(TrialStepOutcome {
                            step_id: sid.clone(),
                            tool_name,
                            role,
                            ok: true,
                            elapsed_ms,
                            variant: None,
                            error_code: None,
                            error_message: None,
                            exit_code: Some(0),
                            checks: extract_checks_summary(&parsed),
                            output: Some(parsed),
                            output_digest: Some(digest),
                        });
                        if is_awaiting_human {
                            awaiting_human_step = Some(sid.clone());
                            break;
                        }
                    }
                    Err((role, tool_name, code, msg, elapsed_ms, exit_code, sbuf)) => {
                        overall_ok = false;
                        first_error = Some((code.clone(), msg.clone()));
                        spawn_err_exit = exit_code;
                        spawn_err_stderr = sbuf;
                        step_outcomes.push(TrialStepOutcome {
                            step_id: sid.clone(),
                            tool_name,
                            role,
                            ok: false,
                            elapsed_ms,
                            variant: None,
                            error_code: Some(code),
                            error_message: Some(msg),
                            exit_code,
                            checks: json!({}),
                            output: None,
                            output_digest: None,
                        });
                        break;
                    }
                }
            }
            if overall_ok {
                for (skipped_sid, reason) in &skipped_in_plan {
                    let step_obj = card["steps"]
                        .as_array()
                        .and_then(|arr| arr.iter().find(|s| s["id"].as_str() == Some(skipped_sid.as_str())));
                    let alias = step_obj.and_then(|s| s["tool"].as_str()).unwrap_or("");
                    let tool_decl = &card["tools"][alias];
                    step_outcomes.push(TrialStepOutcome {
                        step_id: skipped_sid.clone(),
                        tool_name: tool_decl["name"].as_str().unwrap_or(alias).to_owned(),
                        role: tool_decl["role"].as_str().unwrap_or("").to_owned(),
                        ok: true,
                        elapsed_ms: 0,
                        variant: Some(format!("skipped_by_preset:{reason}")),
                        error_code: None,
                        error_message: None,
                        exit_code: Some(0),
                        checks: json!({"skipped_by_preset": reason}),
                        output: None,
                        output_digest: None,
                    });
                }
            }
        }
    }

    // 6. 关闭所有试跑子进程并汇集完整 stderr + 退出码
    let (conn_exit, mut stderr_buf) = shutdown_all_conns(&mut conns).await;
    if let Some(sb) = spawn_err_stderr {
        stderr_buf.total_bytes += sb.total_bytes;
        stderr_buf.truncated |= sb.truncated;
        if !sb.bytes.is_empty() {
            if !stderr_buf.bytes.is_empty() {
                stderr_buf.bytes.extend_from_slice(b"\n");
            }
            stderr_buf.bytes.extend_from_slice(&sb.bytes);
        }
    }
    let final_exit = if overall_ok {
        Some(0)
    } else {
        spawn_err_exit.or(conn_exit)
    };

    let stderr_log_path = trial_dir.join("stderr.log");
    let _ = fs::write(&stderr_log_path, &stderr_buf.bytes);
    let (stderr_tail, stderr_truncated, stderr_lines_omitted) =
        summarize_stderr(&stderr_buf.bytes, stderr_buf.total_bytes, stderr_buf.truncated);

    // 7. 计算目标步骤相对于上一次试跑和已锁定版本的数值差异
    let primary_output = step_outcomes
        .iter()
        .find(|s| s.step_id == req.step_id && s.ok)
        .and_then(|s| s.output.as_ref());
    let diff_vs_prev = primary_output.and_then(|cur| {
        prev_snapshot
            .as_ref()
            .map(|p| compute_value_diff(&p.output, cur))
    });
    let diff_vs_locked = primary_output.and_then(|cur| {
        locked_snapshot
            .as_ref()
            .map(|l| compute_value_diff(&l.output, cur))
    });

    // 保存最新的 pinned.latest（仅当试跑成功更新了 latest 时写盘）
    save_pins(runs_root, &pins)?;

    let record = TrialRecord {
        schema: "relay.trial-record/1".to_owned(),
        trial_id: trial_id.clone(),
        card_id: req.card_id.clone(),
        step_id: req.step_id.clone(),
        mode: mode.to_owned(),
        ok: overall_ok,
        epoch: now_epoch_secs(),
        elapsed_ms: total_t0.elapsed().as_millis() as u64,
        exit_code: final_exit,
        error_code: first_error.as_ref().map(|(c, _)| c.clone()),
        error_message: first_error.as_ref().map(|(_, m)| m.clone()),
        inputs_used: base_inputs_val,
        upstream_sources,
        steps: step_outcomes,
        images: image_metas,
        diff_vs_prev,
        diff_vs_locked,
        prev_trial_id: prev_snapshot.map(|p| p.trial_id),
        locked_trial_id: locked_snapshot.map(|l| l.trial_id),
        stderr_tail,
        stderr_total_bytes: stderr_buf.total_bytes,
        stderr_truncated,
        stderr_lines_omitted,
        stderr_log_path: stderr_log_path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned(),
        preset_id: req.preset_id.clone(),
        preset_name: req.preset_name.clone(),
        stop_after: req.stop_after.clone(),
        skipped_steps: effective_skipped,
        awaiting_human_step,
    };

    atomic_write_json(&trial_dir.join("record.json"), &record)?;

    Ok(TrialExecutionResult {
        record,
        preview_images: loaded_images,
    })
}
