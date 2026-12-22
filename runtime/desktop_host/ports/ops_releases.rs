//! R4 版本槽热更新、金丝雀回滚与资源预算账本操作。

use super::*;

impl DesktopHost {
    pub(super) fn reload_cards_and_bindings_in_place(&self) -> Result<Vec<DesktopCard>, String> {
        let is_digest = |s: &str| strict_json::is_sha256_digest(&Value::String(s.to_owned()));
        let deps = actual::ConfigDeps {
            is_valid_id: &safe_fs::is_valid_request_id,
            is_digest: &is_digest,
            canonical_dir: &safe_fs::canonical_existing_dir,
            paths_overlap: &safe_fs::paths_overlap,
            value_matches: &card_rules::value_matches,
        };
        let inspect_fn = |root: &Path, card_path: &str| {
            let store = CardStore::open(root).map_err(|e| format!("打开卡带根目录失败：{e}"))?;
            Ok(store.inspect(card_path, true))
        };
        let reloaded = actual::load_config_core(&self.inner.config_path, &inspect_fn, &deps)?;
        let new_bindings_path = reloaded
            .bindings
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let new_bindings = new_bindings_path
            .as_deref()
            .map(|p| Bindings::load_with_artifacts(p, &self.inner.cards_root, &self.inner.runs_root))
            .transpose()?;
        let new_inst_bindings = new_bindings_path
            .as_deref()
            .map(|p| Bindings::load_with_artifacts(p, &self.inner.cards_root, &self.inner.inst_records_dir))
            .transpose()?;

        let new_mgr = new_bindings.map(|b| {
            RunManager::new_persistent(self.inner.cards.clone(), b, self.inner.records.clone())
        });
        let new_inst_mgr = new_inst_bindings.map(|b| {
            RunManager::new_rolling_persistent(
                self.inner.cards.clone(),
                b,
                self.inner.instance_records.clone(),
                32,
            )
        });

        let new_cards = reloaded.cards;
        {
            *self.inner.cards_registry.write().unwrap_or_else(|e| e.into_inner()) = new_cards.clone();
            *self.inner.bindings_path.write().unwrap_or_else(|e| e.into_inner()) = new_bindings_path;
            *self.inner.manager.write().unwrap_or_else(|e| e.into_inner()) = new_mgr;
            *self.inner.instance_manager.write().unwrap_or_else(|e| e.into_inner()) = new_inst_mgr;
        }

        // 将所有受影响实例的 card_digest 原子同步到新版本，彻底消除 card.changed 中断
        if let Ok(all_insts) = self.inner.instances.load_all() {
            let now = now_epoch_secs();
            for inst in all_insts {
                if let Some(card) = new_cards.iter().find(|c| c.id == inst.card_id)
                    && card.digest != inst.card_digest
                {
                    let new_d = card.digest.clone();
                    let _ = self.inner.instances.update(&inst.id, |latest| {
                        latest.card_digest = new_d.clone();
                        latest.updated_at_epoch = now;
                    });
                }
            }
        }
        Ok(new_cards)
    }

    /// 检查并安全激活待生效的不可变版本槽（`pending_release.json`）；若指定卡带当前存在在途轮次，跳过等待下一轮次边界。
    pub fn promote_pending_and_reload_if_needed(
        &self,
        only_card_id: Option<&str>,
        allow_active_instance_id: Option<&str>,
        now_epoch: u64,
    ) -> Result<Value, String> {
        let _rel_guard = self.inner.release_lock.lock().unwrap_or_else(|e| e.into_inner());
        let pending_ids = actual::list_pending_release_card_ids(&self.inner.cards_root);
        let mut activated: Vec<Value> = Vec::new();
        let mut deferred: Vec<String> = Vec::new();

        let validate_card_fn = |bytes: &[u8]| -> Result<String, String> {
            let valid = card_rules::validate_card_bytes(bytes, None)
                .map_err(|e| format!("卡带规则校验未通过：{}", e.internal_reason))?;
            valid.validation_json()["digest"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "无法计算卡带摘要".to_owned())
        };

        for cid in pending_ids {
            if let Some(target) = only_card_id
                && cid != target
            {
                continue;
            }
            // 检查该卡带是否有其他在途运行实例，避免撕裂正在跑的轮次
            let busy_other = {
                let cancels = self.inner.instance_cancels.lock().unwrap_or_else(|e| e.into_inner());
                let active_ids: Vec<String> = cancels.keys().cloned().collect();
                drop(cancels);
                active_ids.into_iter().any(|aid| {
                    if allow_active_instance_id == Some(aid.as_str()) {
                        return false;
                    }
                    self.inner
                        .instances
                        .load(&aid)
                        .is_ok_and(|r| r.card_id == cid)
                })
            };
            if busy_other {
                deferred.push(cid);
                continue;
            }
            let Some(pending) = actual::read_pending_release(&self.inner.cards_root, &cid) else {
                continue;
            };
            let ptr = actual::activate_release_rev_on_disk(
                &self.inner.config_path,
                &self.inner.cards_root,
                &cid,
                &pending.target_rev,
                false,
                None,
                now_epoch,
                &validate_card_fn,
                &safe_fs::atomic_write_bytes_replace,
            )?;
            if let Ok(all_insts) = self.inner.instances.load_all() {
                for inst in all_insts.into_iter().filter(|i| i.card_id == cid) {
                    let _ = self.inner.instances.append_log(
                        &inst.id,
                        "release_activated",
                        &format!(
                            "热更新版本槽 {} 已无感激活（上一版本：{}，进入金丝雀验证）",
                            ptr.current_rev,
                            ptr.previous_rev.as_deref().unwrap_or("无")
                        ),
                    );
                    self.emit_instance_updated(&cid, &inst.id, "release_activated");
                }
            }
            activated.push(json!({
                "card_id": cid,
                "current_rev": ptr.current_rev,
                "previous_rev": ptr.previous_rev,
                "digest": ptr.digest,
                "canary_status": ptr.canary_status,
            }));
        }

        // 若有待激活版本落地，或外部离线改写了 runtime.json，同步热重载内存注册表与 Bindings
        let need_reload = !activated.is_empty() || only_card_id.is_none();
        let mut reloaded_cards = 0usize;
        if need_reload {
            let cards = self.reload_cards_and_bindings_in_place()?;
            reloaded_cards = cards.len();
        }
        Ok(json!({
            "ok": true,
            "activated": activated,
            "deferred": deferred,
            "reloaded_cards": reloaded_cards,
        }))
    }

    /// 供远程热发版通道（B6 `POST /api/deploy-release`）将文件包写入不可变版本槽，空闲时自动激活，忙时安全排队。
    pub fn deploy_release_bundle(
        &self,
        card_id: &str,
        files: &[(String, Vec<u8>)],
        view: Option<&Value>,
        note: Option<&str>,
        activate_if_idle: bool,
    ) -> Result<Value, String> {
        let now = now_epoch_secs();
        let validate_card_fn = |bytes: &[u8]| -> Result<String, String> {
            let valid = card_rules::validate_card_bytes(bytes, None)
                .map_err(|e| format!("卡带规则校验未通过：{}", e.internal_reason))?;
            valid.validation_json()["digest"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "无法计算卡带摘要".to_owned())
        };
        let pending = actual::stage_remote_bundle_release(
            &self.inner.cards_root,
            card_id,
            files,
            view,
            note,
            now,
            &validate_card_fn,
            &safe_fs::atomic_write_bytes_replace,
        )?;
        let promotion = if activate_if_idle {
            self.promote_pending_and_reload_if_needed(Some(card_id), None, now)
                .ok()
        } else {
            None
        };
        let activated_now = promotion
            .as_ref()
            .and_then(|p| p["activated"].as_array())
            .is_some_and(|a| !a.is_empty());
        Ok(json!({
            "ok": true,
            "card_id": card_id,
            "release_rev": pending.target_rev,
            "digest": pending.digest,
            "activated_now": activated_now,
            "pending_activation": !activated_now,
        }))
    }

    /// 回滚指定卡带到上一稳定版本（或显式目标版本），原子恢复文件与绑定并进程内热切换。
    pub(super) fn rollback_card_release_internal(
        &self,
        card_id: &str,
        target_rev: Option<&str>,
        reason: Option<&str>,
        now_epoch: u64,
        is_auto: bool,
    ) -> Result<Value, String> {
        let _rel_guard = self.inner.release_lock.lock().unwrap_or_else(|e| e.into_inner());
        let ptr_now = actual::read_release_pointer(&self.inner.cards_root, card_id)
            .ok_or_else(|| format!("卡带 `{card_id}` 尚未建立版本槽记录，无法回滚"))?;
        let chosen_rev = target_rev
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| ptr_now.previous_rev.clone())
            .ok_or_else(|| format!("卡带 `{card_id}` 没有可回滚的上一版本"))?;
        let validate_card_fn = |bytes: &[u8]| -> Result<String, String> {
            let valid = card_rules::validate_card_bytes(bytes, None)
                .map_err(|e| format!("回滚目标版本校验失败：{}", e.internal_reason))?;
            valid.validation_json()["digest"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "无法计算回滚版本摘要".to_owned())
        };
        let reason_str = reason.unwrap_or(if is_auto {
            "新版本金丝雀轮次连续失败，自动回滚至上一稳定版本"
        } else {
            "操作者手动触发版本回滚"
        });
        let rolled = actual::activate_release_rev_on_disk(
            &self.inner.config_path,
            &self.inner.cards_root,
            card_id,
            &chosen_rev,
            true,
            Some(reason_str),
            now_epoch,
            &validate_card_fn,
            &safe_fs::atomic_write_bytes_replace,
        )?;
        self.reload_cards_and_bindings_in_place()?;

        if let Ok(all_insts) = self.inner.instances.load_all() {
            for inst in all_insts.into_iter().filter(|i| i.card_id == card_id) {
                let kind = if is_auto { "release_auto_rollback" } else { "release_manual_rollback" };
                let msg = format!(
                    "{}：已从 {} 回滚至 {}（原因：{}）",
                    if is_auto { "金丝雀自动回滚" } else { "版本手动回滚" },
                    ptr_now.current_rev,
                    rolled.current_rev,
                    reason_str
                );
                let _ = self.inner.instances.append_log(&inst.id, kind, &msg);
                let _ = self.inner.instances.update(&inst.id, |latest| {
                    latest.card_digest = rolled.digest.clone();
                    if is_auto {
                        latest.notice = Some(msg.clone());
                    }
                    latest.updated_at_epoch = now_epoch;
                });
                let briefing = json!({
                    "id": format!("brief-rb-{now_epoch}"),
                    "instance_id": inst.id,
                    "trigger": kind,
                    "severity": if is_auto { "critical" } else { "info" },
                    "summary": msg,
                    "recommended_action": "产线已自动恢复到上一稳定版本继续运行；请在作者设计台复现修复新版本后再重新发布。",
                    "created_at_epoch": now_epoch,
                    "acknowledged": false,
                });
                let _ = self.inner.instances.update_steward_state(&inst.id, |st| {
                    st.latest_briefing = Some(briefing.clone());
                    st.messages.push(json!({
                        "id": format!("msg-rb-{now_epoch}"),
                        "role": "assistant",
                        "kind": "briefing",
                        "timestamp_epoch": now_epoch,
                        "text": format!("【版本回滚通知】{msg}"),
                        "briefing": briefing,
                    }));
                });
                self.emit_instance_updated(card_id, &inst.id, "release_rolled_back");
            }
        }
        Ok(json!({
            "ok": true,
            "card_id": card_id,
            "from_rev": ptr_now.current_rev,
            "current_rev": rolled.current_rev,
            "digest": rolled.digest,
            "canary_status": rolled.canary_status,
            "reason": reason_str,
        }))
    }

    pub(super) fn usage_overview(&self) -> Result<Value, ApiError> {
        let rollup = self.inner.instances.compute_usage_rollup(now_epoch_secs());
        Ok(json!({
            "ok": true,
            "usage": rollup,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn budget_update(
        &self,
        scope: &str,
        instance_id: Option<&str>,
        daily_token_limit: Option<u64>,
        daily_cost_limit_usd: Option<f64>,
        warn_pct: Option<u32>,
        round_token_spike_limit: Option<u64>,
        pause_on_limit: Option<bool>,
    ) -> Result<Value, ApiError> {
        let now = now_epoch_secs();
        match scope.trim() {
            "fleet" => {
                let mut cfg: FleetBudgetConfig = self.inner.instances.read_fleet_budget();
                if let Some(tl) = daily_token_limit {
                    cfg.daily_token_limit = if tl == 0 { None } else { Some(tl) };
                }
                if let Some(cl) = daily_cost_limit_usd
                    && cl.is_finite()
                {
                    cfg.daily_cost_limit_usd = if cl <= 0.0 { None } else { Some(cl) };
                }
                if let Some(wp) = warn_pct {
                    cfg.warn_pct = wp.clamp(10, 95);
                }
                if let Some(pl) = pause_on_limit {
                    cfg.pause_all_on_limit = pl;
                }
                cfg.updated_at_epoch = now;
                let saved = self
                    .inner
                    .instances
                    .save_fleet_budget(&cfg)
                    .map_err(|_| api_error("run.unavailable"))?;
                let rollup = self.inner.instances.compute_usage_rollup(now);
                Ok(json!({
                    "ok": true,
                    "scope": "fleet",
                    "fleet_budget": saved,
                    "usage": rollup,
                }))
            }
            "instance" => {
                let iid = instance_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| api_error("input.invalid"))?;
                let saved = self
                    .inner
                    .instances
                    .update(iid, |inst| {
                        if let Some(tl) = daily_token_limit {
                            inst.watchdog.daily_token_limit = if tl == 0 { None } else { Some(tl) };
                        }
                        if let Some(cl) = daily_cost_limit_usd
                            && cl.is_finite()
                        {
                            inst.watchdog.daily_cost_limit_usd = if cl <= 0.0 { None } else { Some(cl) };
                        }
                        if let Some(wp) = warn_pct {
                            inst.watchdog.budget_warn_pct = wp.clamp(10, 95);
                        }
                        if let Some(sp) = round_token_spike_limit {
                            inst.watchdog.round_token_spike_limit = if sp == 0 { None } else { Some(sp) };
                        }
                        if let Some(pl) = pause_on_limit {
                            inst.watchdog.budget_pause_on_limit = pl;
                        }
                        inst.updated_at_epoch = now;
                    })
                    .map_err(|_| api_error("run.unavailable"))?;
                let _ = self.inner.instances.append_log(
                    iid,
                    "budget_updated",
                    &format!(
                        "更新资源预算阈值：日 Token 上限 {} · 日费用上限 {} · 黄线 {}% · 单轮熔断 {} · 超限软停 {}",
                        saved
                            .watchdog
                            .daily_token_limit
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "不限".into()),
                        saved
                            .watchdog
                            .daily_cost_limit_usd
                            .map(|v| format!("${v:.2}"))
                            .unwrap_or_else(|| "不限".into()),
                        saved.watchdog.budget_warn_pct,
                        saved
                            .watchdog
                            .round_token_spike_limit
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "不限".into()),
                        if saved.watchdog.budget_pause_on_limit { "开启" } else { "关闭" },
                    ),
                );
                self.emit_instance_updated(&saved.card_id, &saved.id, "budget_updated");
                let rollup = self.inner.instances.compute_usage_rollup(now);
                Ok(json!({
                    "ok": true,
                    "scope": "instance",
                    "instance": self.serialize_instance_view(&saved),
                    "usage": rollup,
                }))
            }
            _ => Err(api_error("input.invalid")),
        }
    }

    pub(super) fn card_releases_list(&self, card_id: Option<&str>) -> Result<Value, ApiError> {
        let cards = self.cards_snapshot();
        Ok(actual::list_card_releases(&self.inner.cards_root, &cards, card_id))
    }

    pub(super) fn card_hot_reload(&self) -> Result<Value, ApiError> {
        match self.promote_pending_and_reload_if_needed(None, None, now_epoch_secs()) {
            Ok(v) => Ok(v),
            Err(msg) => Ok(json!({ "ok": false, "error": msg })),
        }
    }

    pub(super) fn card_rollback_release(
        &self,
        card_id: &str,
        target_rev: Option<&str>,
        reason: Option<&str>,
    ) -> Result<Value, ApiError> {
        if !safe_fs::is_valid_request_id(card_id) {
            return Err(api_error("input.invalid"));
        }
        // 若该卡带正在执行轮次，拒绝原地回滚避免撕裂在途子进程
        let busy = {
            let cancels = self.inner.instance_cancels.lock().unwrap_or_else(|e| e.into_inner());
            let ids: Vec<String> = cancels.keys().cloned().collect();
            drop(cancels);
            ids.into_iter().any(|aid| {
                self.inner
                    .instances
                    .load(&aid)
                    .is_ok_and(|r| r.card_id == card_id)
            })
        };
        if busy {
            return Ok(json!({
                "ok": false,
                "error": format!("卡带 `{card_id}` 当前有正在执行的轮次，请等待本轮结束后再触发回滚。")
            }));
        }
        match self.rollback_card_release_internal(card_id, target_rev, reason, now_epoch_secs(), false) {
            Ok(v) => Ok(v),
            Err(msg) => Ok(json!({ "ok": false, "error": msg })),
        }
    }

}
