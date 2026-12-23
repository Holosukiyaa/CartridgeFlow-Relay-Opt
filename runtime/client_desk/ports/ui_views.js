/* R5 客户运行台 · 首页仪表盘与专属实例房间主视图控制器 */
(function (global) {
  'use strict';

  function attachViews(ctx) {
    const {
      s,
      f,
      global: g,
      $,
      el,
      singlePort,
      instancesPort,
      STATES,
      STEP_STATES,
      INST_STATES,
      request,
      errorText
    } = ctx;

    // ==================== 页面 1：工作台首页刷新 ====================
    async function refreshDashboard() {
      try {
        const [listRes, ov] = await Promise.all([
          request({ op: 'instance_list' }),
          request({ op: 'fleet_overview' }).catch(() => null),
          f.refreshSupplyChain()
        ]);
        s.instancesCache = listRes.instances || [];
        s.lastNowEpoch = listRes.now_epoch || Math.floor(Date.now() / 1000);

        const totalAlerts = (ov?.summary?.attention || 0) + (ov?.summary?.pending_proposals || 0);
        const pill = $('inst-fleet-alert-pill');
        if (pill) {
          pill.textContent = String(totalAlerts);
          pill.classList.toggle('hidden', totalAlerts === 0);
        }

        instancesPort.renderFleetWorkspace({
          summaryGrid: $('fleet-summary-grid'),
          chipsBox: $('fleet-chips')
        }, ov, {
          onQuickPrompt: (prompt) => { s.fleetDockOpen = true; f.syncDockClasses(); void askFleet(prompt); }
        });

        instancesPort.renderDashboardRooms($('dash-room-grid'), $('inst-count-badge'), {
          instances: s.instancesCache,
          cards: s.cards,
          INST_STATES,
          filter: s.dashFilter,
          thumbMap: s.dashThumbCache,
          supplyByCard: s.supplyChainCache?.by_card || {},
          nowEpoch: s.lastNowEpoch,
          onEnterRoom: (id) => void f.openInstanceRoom(id, 'overview'),
          onQuickWake: (inst) => void runInstanceWake(inst.id, inst.name),
          onCreateNew: () => f.openCreateInstModal(s.cards[0]?.id || null)
        });

        instancesPort.renderDashboardDeliverables($('dash-recent-grid'), $('dash-recent-section'), $('recent-count-badge'), {
          instances: s.instancesCache,
          cards: s.cards,
          mediaMap: s.dashMediaCache,
          onPlayDeliverable: (instId, roundId) => void f.openInstanceRoom(instId, 'overview', roundId)
        });

        void f.hydrateDashboardThumbs(s.instancesCache);

        instancesPort.renderCardTemplateGrid($('dash-card-templates'), $('card-count-badge'), {
          cards: s.cards,
          onPickCard: (c) => f.openCreateInstModal(c.id)
        });

        if (ov) {
          instancesPort.renderProposalCards($('fleet-proposals-box'), ov?.fleet_state?.pending_proposals || [], {
            onDecision: (prop, dec) => void handleProposalDecision('fleet', null, prop, dec)
          });
          instancesPort.renderStewardChatStream(
            $('fleet-chat-stream'),
            ov?.fleet_state?.messages || [],
            '直接向总控 AI 询问全局健康状态、异常汇总，或一句话代建新产线房间。'
          );
        }
      } catch (err) {
        if ($('fleet-error')) $('fleet-error').textContent = errorText(err);
      }
    }

    async function askFleet(message) {
      const text = (message || '').trim();
      if (!text) return;
      if ($('fleet-send')) $('fleet-send').disabled = true;
      if ($('fleet-error')) $('fleet-error').textContent = '';
      try {
        const confirm_policy = $('fleet-confirm-policy')?.value || undefined;
        await request({ op: 'fleet_ask', message: text, confirm_policy });
        await refreshDashboard();
      } catch (err) {
        if ($('fleet-error')) $('fleet-error').textContent = errorText(err);
      } finally {
        if ($('fleet-send')) $('fleet-send').disabled = false;
      }
    }

    // ==================== 页面 2：专属实例房间 ====================
    function setRoomTab(tab) {
      const valid = ['overview', 'materials', 'config', 'logs', 'ext'];
      const inst = s.currentInstDetail?.instance;
      const ext = f.getCardExtension(inst?.card_id);
      s.roomSubTab = valid.includes(tab) && (tab !== 'ext' || !!ext) ? tab : 'overview';
      for (const t of valid) {
        $(`inst-pane-${t}`)?.classList.toggle('hidden', s.roomSubTab !== t);
      }
      for (const b of document.querySelectorAll('#inst-subtabs button[data-itab]')) {
        const on = b.dataset.itab === s.roomSubTab;
        b.classList.toggle('is-active', on);
        b.setAttribute('aria-selected', String(on));
      }
      if (s.roomSubTab === 'materials' && inst) {
        const card = f.getCardById(inst.card_id);
        if (card) void f.refreshCurrentRoomVaults(card);
      }
      if (s.roomSubTab === 'ext' && ext) {
        f.mountExtWidgetInto('inst-ext-host', inst?.name || inst?.card_id || '当前实例', ext);
      }
    }

    function populateRoomSwitcher(activeId) {
      const sel = $('room-switcher');
      if (!sel) return;
      sel.replaceChildren(...s.instancesCache.map((i) => {
        const o = el('option', `${i.name}（${instancesPort.formatTriggerShort(i.trigger)}）`);
        o.value = i.id;
        return o;
      }));
      if (activeId && s.instancesCache.some((i) => i.id === activeId)) sel.value = activeId;
      sel.classList.toggle('hidden', s.instancesCache.length <= 1);
    }

    function renderRoomTelemetryStrip(inst, memory) {
      const strip = $('room-kpi-strip');
      if (strip) {
        strip.replaceChildren();
        const rounds = memory?.rounds || [];
        const succ = rounds.filter((r) => r.status === 'succeeded').length;
        const rate = rounds.length ? `${Math.round((succ * 100) / rounds.length)}%` : '—';
        const durs = rounds.map((r) => r.duration_ms).filter((x) => typeof x === 'number' && x > 0);
        const avgMs = durs.length ? durs.reduce((a, b) => a + b, 0) / durs.length : 0;
        const avgDur = avgMs ? instancesPort.formatDurationMs(avgMs) : '—';
        const trigStr = inst.trigger?.kind === 'daily_at'
          ? `每天 ${inst.trigger.daily_time || '08:00'}`
          : instancesPort.formatTriggerShort(inst.trigger);
        const nextPart = inst.trigger?.kind !== 'manual' && inst.trigger?.next_due_epoch
          ? ` · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
          : '';
        const wdOn = inst.watchdog?.enabled !== false;

        const addItem = (label, val, cls = '') => {
          if (strip.childNodes.length) strip.append(el('span', '', 'rib-sep'));
          const span = el('span', '', `rib-item${cls ? ` ${cls}` : ''}`);
          if (label) span.append(document.createTextNode(`${label} `));
          span.append(el('strong', String(val)));
          strip.append(span);
        };
        addItem('', `${trigStr}${nextPart}`);
        const ttlRem = inst.status === 'active'
          ? instancesPort.formatRemainingCountdown?.(inst.watchdog?.auto_pause_at_epoch, s.lastNowEpoch || Math.floor(Date.now() / 1000))
          : '';
        if (ttlRem) addItem('限时', `${ttlRem}自动停`, 'is-ok');
        if (inst.watchdog?.max_rounds_remaining > 0) addItem('定量', `剩 ${inst.watchdog.max_rounds_remaining} 轮`);
        addItem('轮次', inst.total_rounds || 0);
        if (rounds.length) addItem('成功率', rate, succ === rounds.length ? 'is-ok' : '');
        if (avgMs) addItem('均耗', avgDur);
        const sup = s.supplyChainCache?.by_card?.[inst.card_id];
        if (sup && (sup.main_rows > 0 || sup.unbroadcast_count > 0)) {
          addItem('共享余粮', `24h新料 ${sup.fresh_24h_unbroadcast || 0} 条 · 够出 ${sup.episodes_ready || 0} 期`, (sup.fresh_24h_unbroadcast || 0) >= 6 ? 'is-ok' : '');
        }
        const dsTarget = inst.watchdog?.on_complete_wake_instance_id;
        if (dsTarget) {
          const dsObj = s.instancesCache.find((x) => x.id === dsTarget);
          if (dsObj) addItem('联动下游', dsObj.name, 'is-ok');
        }
        addItem('看门狗', wdOn ? `开 (每${inst.watchdog?.reflect_every_n_rounds ?? 5}轮复盘)` : '关', wdOn ? 'is-ok' : '');
      }

      const reflBox = $('room-reflection-fact');
      const lastRefl = memory?.facts?.last_reflection_summary;
      if (reflBox) {
        if (lastRefl) {
          reflBox.classList.remove('hidden');
          reflBox.textContent = lastRefl;
          reflBox.title = `${lastRefl}${memory?.facts?.last_reflection_recommendation ? `\n${memory.facts.last_reflection_recommendation}` : ''}`;
        } else {
          reflBox.classList.add('hidden');
          reflBox.textContent = '';
        }
      }
    }

    async function renderSelectedRoundStage(round) {
      const stage = $('room-round-stage');
      if (!stage) return;
      const inst = s.currentInstDetail?.instance;
      const card = f.getCardById(inst?.card_id);
      const buildExtraActions = () => {
        const btns = [];
        if (!round) return btns;
        const cExt = f.getCardExtension(inst?.card_id);
        if (cExt && round.status === 'succeeded') {
          const b = el('button', `在${cExt.label || '数据面板'}查看`, 'btn soft sm');
          b.type = 'button';
          b.addEventListener('click', () => setRoomTab('ext'));
          btns.push(b);
        }
        return btns;
      };
      const commonOpts = {
        STATES,
        card,
        onWakeNow: () => { if (s.selectedInstanceId) void runInstanceWake(s.selectedInstanceId, inst?.name || '实例'); },
        onRevealToken: (tok) => void f.revealMediaToken(tok),
        onOpenLightbox: (info) => f.openLightbox(info),
        onAskSteward: (prompt) => {
          s.roomDockOpen = true;
          f.syncDockClasses();
          void askSteward(prompt);
        },
        onToast: f.showToast,
        extraActions: buildExtraActions()
      };

      if (!round) {
        instancesPort.renderRoundArtifactStage(stage, null, [], commonOpts);
        return;
      }

      const cached = s.roundMediaCache.get(round.round_id);
      if (cached) {
        instancesPort.renderRoundArtifactStage(stage, round, cached, commonOpts);
        return;
      }

      const outputs = Array.isArray(round.outputs_summary) ? round.outputs_summary : [];
      const hasPaths = outputs.some((o) => singlePort.isFilePathValue(o.value));
      instancesPort.renderRoundArtifactStage(stage, round, null, { ...commonOpts, loadingMedia: hasPaths });

      if (!hasPaths) return;
      const targetRoundId = round.round_id;
      try {
        const res = await request({ op: 'runtime_resolve_media', outputs });
        const items = Array.isArray(res?.items) ? res.items : [];
        s.roundMediaCache.set(targetRoundId, items);
        if (s.selectedRoundId === targetRoundId && s.currentInstDetail?.instance?.id === inst?.id) {
          instancesPort.renderRoundArtifactStage(stage, round, items, commonOpts);
        }
      } catch {}
    }

    function renderCurrentInstanceTables() {
      if (!s.currentInstDetail) return;
      const rounds = s.currentInstDetail.memory?.rounds || [];
      const latestFirst = [...rounds].reverse();
      if (!s.selectedRoundId || !rounds.some((r) => r.round_id === s.selectedRoundId)) {
        s.selectedRoundId = latestFirst[0]?.round_id || null;
      }
      $('rounds-rail')?.classList.toggle('hidden', rounds.length === 0);

      instancesPort.renderPolicyAndMemory({
        policyGrid: $('inst-policy-grid'),
        memCount: $('inst-mem-count'),
        memBox: $('inst-memory-list'),
        logBox: $('inst-log-list'),
        logCount: $('inst-log-count')
      }, s.currentInstDetail, {
        STATES,
        memFilter: s.instMemFilter,
        memQuery: s.instMemQuery,
        logFilter: s.instLogFilter,
        showAllLogs: s.instShowAllLogs,
        selectedRoundId: s.selectedRoundId,
        onSelectRound(r) {
          s.selectedRoundId = r.round_id;
          renderCurrentInstanceTables();
        }
      });

      const activeRound = rounds.find((r) => r.round_id === s.selectedRoundId) || latestFirst[0] || null;
      void renderSelectedRoundStage(activeRound);
    }

    async function loadInstanceRoom(instanceId) {
      try {
        const [listRes, detail] = await Promise.all([
          request({ op: 'instance_list' }),
          request({ op: 'instance_detail', instance_id: instanceId }),
          f.refreshSupplyChain()
        ]);
        s.instancesCache = listRes.instances || [];
        s.lastNowEpoch = listRes.now_epoch || Math.floor(Date.now() / 1000);
        s.currentInstDetail = detail;
        const inst = detail.instance;
        const card = f.getCardById(inst.card_id);
        $('inst-action-error').textContent = '';

        // 顶栏房间面包屑与状态
        if ($('room-top-title')) $('room-top-title').textContent = inst.name;
        const topSt = $('room-top-status');
        if (topSt) {
          topSt.textContent = INST_STATES[inst.status] || inst.status;
          topSt.dataset.instState = inst.status;
        }
        if ($('room-top-trigger')) $('room-top-trigger').textContent = instancesPort.formatTriggerShort(inst.trigger);
        populateRoomSwitcher(inst.id);

        // 房间标题、卡带标签与开关按钮
        if ($('inst-card-pill')) $('inst-card-pill').textContent = card?.title || inst.card_id;
        if ($('inst-hot-heading')) $('inst-hot-heading').textContent = '场景预设与下轮参数';
        if ($('inst-steward-heading')) $('inst-steward-heading').textContent = inst.name;
        if ($('inst-steward-sub')) $('inst-steward-sub').textContent = '专属管家 · 排障与调参';

        if ($('inst-toggle-btn') && g.CFIcons?.setBtn) {
          g.CFIcons.setBtn($('inst-toggle-btn'), inst.status === 'paused' ? 'play' : 'pause', inst.status === 'paused' ? '恢复' : '暂停', { size: 13 });
        }

        // 触发排程与跨实例联动表单
        const ttlCountdown = inst.status === 'active'
          ? instancesPort.formatRemainingCountdown?.(inst.watchdog?.auto_pause_at_epoch, s.lastNowEpoch)
          : '';
        if ($('inst-trigger-meta')) {
          const baseMeta = inst.trigger.kind === 'daily_at'
            ? `每天 ${inst.trigger.daily_time || '08:00'} · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
            : inst.trigger.kind === 'interval'
              ? `${instancesPort.formatTriggerShort(inst.trigger)} · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
              : '手动触发房间';
          const extraMeta = [];
          if (ttlCountdown) extraMeta.push(`限时${ttlCountdown}（至 ${instancesPort.formatTime(inst.watchdog.auto_pause_at_epoch)}）`);
          if (inst.watchdog?.max_rounds_remaining > 0) extraMeta.push(`定量剩 ${inst.watchdog.max_rounds_remaining} 轮`);
          $('inst-trigger-meta').textContent = [baseMeta, ...extraMeta].join(' · ');
        }
        if ($('inst-edit-trigger')) {
          $('inst-edit-trigger').value = inst.trigger.kind || 'manual';
          $('inst-edit-interval-wrap')?.classList.toggle('hidden', inst.trigger.kind !== 'interval');
          $('inst-edit-daily-wrap')?.classList.toggle('hidden', inst.trigger.kind !== 'daily_at');
          if ($('inst-edit-interval')) {
            $('inst-edit-interval').value = String(inst.trigger.interval_secs || 3600);
            $('inst-edit-interval').disabled = inst.trigger.kind !== 'interval';
          }
          if ($('inst-edit-daily-time')) $('inst-edit-daily-time').value = inst.trigger.daily_time || '08:00';
        }
        if ($('inst-edit-run-hours')) {
          const stopEp = Number(inst.watchdog?.auto_pause_at_epoch || 0);
          const remHrs = stopEp > s.lastNowEpoch ? Math.max(0.5, Math.round(((stopEp - s.lastNowEpoch) / 3600) * 10) / 10) : 0;
          $('inst-edit-run-hours').value = String(remHrs);
        }
        if ($('inst-edit-max-rounds')) {
          $('inst-edit-max-rounds').value = String(inst.watchdog?.max_rounds_remaining || 0);
        }
        f.populateWakeTargetSelect($('inst-edit-wake-target'), inst.id, inst.watchdog?.on_complete_wake_instance_id || '');
        if ($('inst-edit-wake-fresh')) {
          $('inst-edit-wake-fresh').value = String(inst.watchdog?.auto_wake_on_fresh_count || 0);
        }

        // 看门狗与复盘 Loop 表单
        const wd = inst.watchdog || { enabled: true, empty_output_streak_threshold: 2, reflect_every_n_rounds: 5 };
        if ($('inst-wd-enabled')) $('inst-wd-enabled').value = String(wd.enabled !== false);
        if ($('inst-wd-empty-streak')) $('inst-wd-empty-streak').value = String(wd.empty_output_streak_threshold ?? 2);
        if ($('inst-wd-reflect-every')) $('inst-wd-reflect-every').value = String(wd.reflect_every_n_rounds ?? 5);

        // 漏跑提醒
        const showAttn = inst.status === 'needs_attention' && inst.missed_pending_count > 0;
        $('inst-attention')?.classList.toggle('hidden', !showAttn);
        if (showAttn && $('inst-attention-text')) $('inst-attention-text').textContent = inst.notice || '离线漏跑达到确认阈值，请选择补跑一轮或跳过。';

        // 热更新参数与场景预设
        $('inst-hot-badge')?.classList.toggle('hidden', !inst.has_pending_hot_update);
        if (card) {
          s.instHotPresetId = null;
          const onPickHotPreset = (p) => {
            s.instHotPresetId = p.id;
            s.instHotFields = singlePort.buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', { ...(inst.active_inputs || {}), ...(p.inputs || {}) }, null, false, { onPreviewInput: f.handlePreviewInputField });
            singlePort.renderPresetBar($('inst-hot-presets'), { card, activePresetId: s.instHotPresetId, onPickPreset: onPickHotPreset });
            f.showToast(`已载入预设「${p.name}」，点「保存热更新」下轮生效`);
          };
          singlePort.renderPresetBar($('inst-hot-presets'), { card, activePresetId: s.instHotPresetId, onPickPreset: onPickHotPreset });
          s.instHotFields = singlePort.buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', inst.pending_inputs || inst.active_inputs || {}, null, false, { onPreviewInput: f.handlePreviewInputField });
        }

        // 本房间专属管家对话、置顶简报与提案卡片
        instancesPort.renderStewardChips($('steward-chips'), card, inst);
        const stState = detail.steward_state || { messages: [], pending_proposals: [], latest_briefing: null };
        instancesPort.renderBriefingBanner($('steward-briefing-banner'), stState.latest_briefing || detail.latest_briefing, {
          onQuickPrompt: (prompt) => void askSteward(prompt),
          onAck: async () => {
            try {
              await request({ op: 'steward_ack_briefing', instance_id: instanceId });
              await loadInstanceRoom(instanceId);
              f.showToast('已归档本次值班诊断简报');
            } catch (err) { $('inst-action-error').textContent = errorText(err); }
          }
        });
        instancesPort.renderProposalCards($('steward-proposals-box'), stState.pending_proposals || [], {
          onDecision: (prop, dec) => void handleProposalDecision('instance', instanceId, prop, dec)
        });
        instancesPort.renderStewardChatStream(
          $('steward-chat-stream'),
          stState.messages || [],
          `「${inst.name}」的专属值班管家已就位（仅守本房间，物理隔绝源码与其他实例）。可直接发自然语言巡检、切预设热更新、改排程或让管家复盘优化。`
        );

        // 房间内嵌原料与素材仓计数（若当前正在原料页则立即刷新内容）
        if (card) {
          void f.refreshCurrentRoomVaults(card);
        }

        // 扩展数据面板按钮
        const iExt = f.getCardExtension(inst.card_id);
        const iBtn = $('inst-tab-ext');
        if (iBtn) {
          iBtn.classList.toggle('hidden', !iExt);
          if (iExt) iBtn.textContent = `${iExt.label || '卡带数据面板'}${s.extRecordCount ? ` (${s.extRecordCount})` : ''}`;
        }
        if (!iExt && s.roomSubTab === 'ext') setRoomTab('overview');
        if (s.roomSubTab === 'ext' && iExt) f.mountExtWidgetInto('inst-ext-host', inst.name, iExt);

        renderRoomTelemetryStrip(inst, detail.memory);
        renderCurrentInstanceTables();
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      }
    }

    async function runInstanceWake(instId, instName) {
      if (!instId) return;
      const wakeBtn = $('inst-wake-btn');
      if (wakeBtn && s.selectedInstanceId === instId) wakeBtn.disabled = true;
      if ($('inst-action-error')) $('inst-action-error').textContent = '';
      s.activeInstSteps = [];
      if (s.selectedInstanceId === instId) {
        singlePort.renderSteps($('inst-step-strip'), [], STEP_STATES);
        if ($('inst-live-summary')) $('inst-live-summary').textContent = '正在执行本轮任务，步骤进度会实时推进…';
        $('inst-live-actions')?.replaceChildren();
      }
      f.startLiveTicker(instId, `「${instName || '实例'}」`);
      try {
        const res = await request({ op: 'instance_wake', instance_id: instId, reason: 'manual_wake' });
        const sec = f.elapsedSecs();
        f.stopLiveTicker();
        const round = res?.round || {};
        const ok = round.status === 'succeeded';
        const sumTxt = f.extractSummaryText(round.outputs || []);
        if (s.selectedInstanceId === instId) {
          const box = $('inst-live-box');
          if (box) {
            box.classList.remove('hidden');
            box.dataset.live = ok ? 'done' : 'error';
            $('inst-live-spinner')?.classList.add('hidden');
            $('inst-live-title').textContent = ok
              ? `✓ 本轮完成（${sec}s · 存证 ${round.integrity || 'verified'}）`
              : `✕ 本轮结束（${STATES[round.status] || round.status} · ${sec}s）`;
            if (Array.isArray(round.steps)) singlePort.renderSteps($('inst-step-strip'), round.steps, STEP_STATES);
            $('inst-live-summary').textContent = sumTxt || '本轮结果已写入下方历史产出列表。';
          }
        }
        if (res?.watchdog_alert) {
          f.setLiveBanner('error', `⚠ 「${instName}」触发看门狗预警，请查看房间右侧管家简报`);
        } else if (ok) {
          f.setLiveBanner('done', `✓ 「${instName}」本轮完成（${sec}s）${sumTxt ? ' · ' + sumTxt : ''}`);
          f.showToast(`「${instName}」本轮完成`);
        } else {
          f.setLiveBanner('error', `✕ 「${instName}」本轮未成功（${STATES[round.status] || round.status}）`);
        }
        if (s.currentScreen === 'room' && s.selectedInstanceId === instId) await loadInstanceRoom(instId);
        else await refreshDashboard();
      } catch (err) {
        f.stopLiveTicker();
        const msg = errorText(err);
        if ($('inst-action-error')) $('inst-action-error').textContent = msg;
        f.setLiveBanner('error', `✕ 执行失败：${msg}`);
      } finally {
        if (wakeBtn) {
          wakeBtn.disabled = false;
          if (g.CFIcons?.setBtn) g.CFIcons.setBtn(wakeBtn, 'play', '跑一轮', { size: 12 });
          else wakeBtn.textContent = '跑一轮';
        }
      }
    }

    async function askSteward(message) {
      const text = (message || '').trim();
      if (!s.selectedInstanceId || !text) return;
      $('steward-send').disabled = true;
      $('inst-action-error').textContent = '';
      try {
        const confirm_policy = $('steward-confirm-policy')?.value || undefined;
        await request({ op: 'steward_ask', instance_id: s.selectedInstanceId, message: text, confirm_policy });
        await loadInstanceRoom(s.selectedInstanceId);
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      } finally {
        $('steward-send').disabled = false;
      }
    }

    async function handleProposalDecision(scope, instanceId, proposal, decision) {
      try {
        const payload = { op: 'steward_confirm_proposal', scope, proposal_id: proposal.proposal_id, decision };
        if (scope === 'instance') payload.instance_id = instanceId;
        const res = await request(payload);
        if (res?.boundary_denied) f.showToast(`二次复验已拦截：${res.denied_code || 'steward.boundary_denied'}`);
        else if (decision === 'confirm') f.showToast(`已确认执行：${proposal.title}`);
        else f.showToast(`已取消提案：${proposal.title}`);
        if (s.currentScreen === 'room' && s.selectedInstanceId) await loadInstanceRoom(s.selectedInstanceId);
        else await refreshDashboard();
      } catch (err) {
        const targetErr = scope === 'fleet' ? $('fleet-error') : $('inst-action-error');
        if (targetErr) targetErr.textContent = errorText(err);
      }
    }

    async function triggerManualReflection() {
      if (!s.selectedInstanceId) return;
      const b1 = $('room-reflect-now-btn');
      const b2 = $('inst-wd-reflect-btn');
      if (b1) b1.disabled = true;
      if (b2) b2.disabled = true;
      try {
        const res = await request({ op: 'instance_run_reflection', instance_id: s.selectedInstanceId });
        if (res?.ok) {
          f.showToast(res.proposal ? '复盘完成，管家已生成一条优化提案卡片' : '已完成本实例周期复盘并沉淀到独立记忆');
          s.roomDockOpen = true;
          f.syncDockClasses();
          await loadInstanceRoom(s.selectedInstanceId);
        }
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      } finally {
        if (b1) b1.disabled = false;
        if (b2) b2.disabled = false;
      }
    }

    Object.assign(f, {
      refreshDashboard,
      askFleet,
      setRoomTab,
      populateRoomSwitcher,
      renderRoomTelemetryStrip,
      renderSelectedRoundStage,
      renderCurrentInstanceTables,
      loadInstanceRoom,
      runInstanceWake,
      askSteward,
      handleProposalDecision,
      triggerManualReflection
    });
  }

  if (typeof module !== 'undefined' && module.exports) module.exports = attachViews;
  global.CFRuntimeUiParts = global.CFRuntimeUiParts || {};
  global.CFRuntimeUiParts.attachViews = attachViews;
})(typeof window !== 'undefined' ? window : globalThis);
