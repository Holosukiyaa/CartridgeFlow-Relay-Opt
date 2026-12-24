/* R5 客户运行台 · DOM 事件绑定与实时事件流（IPC / SSE）模块 */
(function (global) {
  'use strict';

  function attachEvents(ctx) {
    const {
      s,
      f,
      global: g,
      $,
      singlePort,
      instancesPort,
      STEP_STATES,
      INST_STATES,
      THEME_KEY,
      IS_WEB_HEADLESS,
      authQuery,
      apiJson,
      request,
      errorText
    } = ctx;

    // ==================== 事件绑定 ====================
    $('dash-create-btn')?.addEventListener('click', () => f.openCreateInstModal());
    $('dash-artifacts-btn')?.addEventListener('click', () => void f.openArtifactsScreen());
    $('artifacts-back-btn')?.addEventListener('click', () => void f.openDashboard());
    $('room-back-btn')?.addEventListener('click', () => void f.openDashboard());
    $('fleet-refresh-btn')?.addEventListener('click', () => void f.refreshDashboard());
    $('inst-refresh-btn')?.addEventListener('click', () => { if (s.selectedInstanceId) void f.loadInstanceRoom(s.selectedInstanceId); });
    $('room-mat-refresh-btn')?.addEventListener('click', () => {
      const c = f.getCardById(s.currentInstDetail?.instance?.card_id);
      if (c) { s.roomMatState = null; void f.refreshCurrentRoomVaults(c); }
    });
    $('live-banner-close')?.addEventListener('click', f.hideLiveBanner);

    $('room-switcher')?.addEventListener('change', (ev) => {
      const id = ev.target.value;
      if (id && id !== s.selectedInstanceId) void f.openInstanceRoom(id, s.roomSubTab);
    });

    $('dash-filter-pills')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-dfilter]');
      if (!btn) return;
      s.dashFilter = btn.dataset.dfilter;
      for (const b of $('dash-filter-pills').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      instancesPort.renderDashboardRooms($('dash-room-grid'), $('inst-count-badge'), {
        instances: s.instancesCache,
        cards: s.cards,
        INST_STATES,
        filter: s.dashFilter,
        thumbMap: s.dashThumbCache,
        supplyByCard: s.supplyChainCache?.by_card || {},
        nowEpoch: s.lastNowEpoch,
        onEnterRoom: (id) => void f.openInstanceRoom(id, 'overview'),
        onQuickWake: (inst) => void f.runInstanceWake(inst.id, inst.name),
        onCreateNew: () => f.openCreateInstModal(s.cards[0]?.id || null)
      });
    });

    $('dash-fleet-toggle')?.addEventListener('click', () => {
      s.fleetDockOpen = !s.fleetDockOpen;
      if (!s.fleetDockOpen && s.fullscreenDock === 'fleet') s.fullscreenDock = null;
      f.syncDockClasses();
    });
    $('room-steward-toggle')?.addEventListener('click', () => {
      s.roomDockOpen = !s.roomDockOpen;
      if (!s.roomDockOpen && s.fullscreenDock === 'room') s.fullscreenDock = null;
      f.syncDockClasses();
    });
    document.querySelectorAll('.sd-expand-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        const tgt = btn.dataset.dockTarget;
        s.fullscreenDock = s.fullscreenDock === tgt ? null : tgt;
        if (s.fullscreenDock === 'fleet') s.fleetDockOpen = true;
        if (s.fullscreenDock === 'room') s.roomDockOpen = true;
        f.syncDockClasses();
      });
    });
    document.querySelectorAll('.sd-collapse-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        const tgt = btn.dataset.dockTarget;
        if (s.fullscreenDock === tgt) s.fullscreenDock = null;
        if (tgt === 'fleet') s.fleetDockOpen = false;
        if (tgt === 'room') s.roomDockOpen = false;
        f.syncDockClasses();
      });
    });

    $('inst-subtabs')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-itab]');
      if (btn) f.setRoomTab(btn.dataset.itab);
    });
    $('inst-mem-filter-pills')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-mfilter]');
      if (!btn) return;
      s.instMemFilter = btn.dataset.mfilter;
      for (const b of $('inst-mem-filter-pills').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      f.renderCurrentInstanceTables();
    });
    $('inst-mem-search')?.addEventListener('input', (ev) => { s.instMemQuery = ev.target.value || ''; f.renderCurrentInstanceTables(); });
    $('inst-log-filter-pills')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-lfilter]');
      if (!btn) return;
      s.instLogFilter = btn.dataset.lfilter;
      for (const b of $('inst-log-filter-pills').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      f.renderCurrentInstanceTables();
    });
    $('inst-log-more-btn')?.addEventListener('click', () => {
      s.instShowAllLogs = !s.instShowAllLogs;
      $('inst-log-more-btn').textContent = s.instShowAllLogs ? '仅看最近 25 条' : '显示全部';
      f.renderCurrentInstanceTables();
    });

    $('inst-wake-btn')?.addEventListener('click', () => {
      if (s.selectedInstanceId) void f.runInstanceWake(s.selectedInstanceId, s.currentInstDetail?.instance?.name || '实例');
    });
    $('inst-toggle-btn')?.addEventListener('click', async () => {
      if (!s.selectedInstanceId) return;
      const inst = s.currentInstDetail?.instance;
      try {
        await request({ op: 'instance_toggle', instance_id: s.selectedInstanceId, action: inst?.status === 'paused' ? 'resume' : 'pause' });
        await f.loadInstanceRoom(s.selectedInstanceId);
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-catchup-btn')?.addEventListener('click', async () => {
      if (!s.selectedInstanceId) return;
      try { await request({ op: 'instance_resolve_missed', instance_id: s.selectedInstanceId, decision: 'catch_up_once' }); await f.loadInstanceRoom(s.selectedInstanceId); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-skip-btn')?.addEventListener('click', async () => {
      if (!s.selectedInstanceId) return;
      try { await request({ op: 'instance_resolve_missed', instance_id: s.selectedInstanceId, decision: 'skip_to_next' }); await f.loadInstanceRoom(s.selectedInstanceId); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('room-reflect-now-btn')?.addEventListener('click', () => void f.triggerManualReflection());
    $('inst-wd-reflect-btn')?.addEventListener('click', () => void f.triggerManualReflection());

    $('inst-hot-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!s.selectedInstanceId) return;
      const inputs = Object.fromEntries(s.instHotFields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
      try {
        await request({ op: 'instance_update_inputs', instance_id: s.selectedInstanceId, inputs });
        await f.loadInstanceRoom(s.selectedInstanceId);
        f.showToast('热更新参数已保存，下一轮生效');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });

    $('inst-edit-trigger')?.addEventListener('change', (ev) => {
      const k = ev.target.value;
      $('inst-edit-interval-wrap')?.classList.toggle('hidden', k !== 'interval');
      $('inst-edit-daily-wrap')?.classList.toggle('hidden', k !== 'daily_at');
      if ($('inst-edit-interval')) $('inst-edit-interval').disabled = k !== 'interval';
    });
    $('inst-trigger-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!s.selectedInstanceId) return;
      const trigger_kind = $('inst-edit-trigger').value;
      const runHrs = Math.max(0, Number($('inst-edit-run-hours')?.value || 0));
      const maxRounds = Math.max(0, Math.round(Number($('inst-edit-max-rounds')?.value || 0)));
      const wakeTarget = $('inst-edit-wake-target')?.value ?? '';
      const wakeFresh = Math.max(0, Math.round(Number($('inst-edit-wake-fresh')?.value || 0)));
      try {
        await request({
          op: 'instance_update_trigger',
          instance_id: s.selectedInstanceId,
          trigger_kind,
          interval_secs: trigger_kind === 'interval' ? Number($('inst-edit-interval').value || 3600) : null,
          daily_time: trigger_kind === 'daily_at' ? ($('inst-edit-daily-time')?.value || '08:00') : null,
          tz_offset_mins: -new Date().getTimezoneOffset(),
          run_for_secs: Math.round(runHrs * 3600),
          max_rounds: maxRounds,
          on_complete_wake_instance_id: wakeTarget,
          auto_wake_on_fresh_count: wakeFresh
        });
        await f.loadInstanceRoom(s.selectedInstanceId);
        f.showToast('运行排程与跨房联动设置已更新');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });

    $('inst-watchdog-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!s.selectedInstanceId) return;
      try {
        await request({
          op: 'instance_update_watchdog',
          instance_id: s.selectedInstanceId,
          enabled: $('inst-wd-enabled')?.value === 'true',
          empty_output_streak_threshold: Number($('inst-wd-empty-streak')?.value || 2),
          reflect_every_n_rounds: Number($('inst-wd-reflect-every')?.value || 5)
        });
        await f.loadInstanceRoom(s.selectedInstanceId);
        f.showToast('看门狗与周期复盘 Loop 配置已保存');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });

    $('inst-delete-btn')?.addEventListener('click', async () => {
      if (!s.selectedInstanceId) return;
      const btn = $('inst-delete-btn');
      if (!s.deleteConfirmPending) {
        s.deleteConfirmPending = true;
        if (g.CFIcons?.setBtn) g.CFIcons.setBtn(btn, 'trash', '再次点击确认删除', { size: 13 });
        else btn.textContent = '再次点击确认删除';
        clearTimeout(s.deleteConfirmTimer);
        s.deleteConfirmTimer = setTimeout(() => {
          s.deleteConfirmPending = false;
          if (g.CFIcons?.setBtn) g.CFIcons.setBtn(btn, 'trash', '删除此实例房间', { size: 13 });
        }, 4000);
        return;
      }
      clearTimeout(s.deleteConfirmTimer);
      s.deleteConfirmPending = false;
      try {
        await request({ op: 'instance_delete', instance_id: s.selectedInstanceId });
        s.selectedInstanceId = null;
        s.currentInstDetail = null;
        f.showToast('已删除该实例房间');
        await f.openDashboard();
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      } finally {
        if (g.CFIcons?.setBtn) g.CFIcons.setBtn(btn, 'trash', '删除此实例房间', { size: 13 });
      }
    });

    $('inst-trigger')?.addEventListener('change', f.syncCreateTriggerUI);
    $('inst-card-select')?.addEventListener('change', () => {
      const card = f.getCardById($('inst-card-select').value);
      s.instCreatePresetId = card?.default_preset_id || null;
      f.renderCreateCardInputs(card);
    });
    $('inst-create-close')?.addEventListener('click', f.closeCreateInstModal);
    $('inst-create-cancel')?.addEventListener('click', f.closeCreateInstModal);
    $('inst-create-modal')?.addEventListener('click', (ev) => { if (ev.target === $('inst-create-modal')) f.closeCreateInstModal(); });
    $('inst-create-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      $('inst-create-error').textContent = '';
      const inputs = Object.fromEntries(s.instCreateFields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
      const trigger_kind = $('inst-trigger').value;
      const runHrs = Math.max(0, Number($('inst-run-hours')?.value || 0));
      const maxRounds = Math.max(0, Math.round(Number($('inst-max-rounds')?.value || 0)));
      const wakeTarget = ($('inst-wake-target')?.value || '').trim();
      try {
        const res = await request({
          op: 'instance_create',
          card_id: $('inst-card-select').value,
          name: $('inst-name').value.trim(),
          trigger_kind,
          interval_secs: trigger_kind === 'interval' ? Number($('inst-interval').value) : null,
          daily_time: trigger_kind === 'daily_at' ? ($('inst-daily-time')?.value || '08:00') : null,
          tz_offset_mins: -new Date().getTimezoneOffset(),
          inputs,
          missed_ask_threshold: Number($('inst-missed-threshold').value) || 3,
          run_for_secs: runHrs > 0 ? Math.round(runHrs * 3600) : null,
          max_rounds: maxRounds > 0 ? maxRounds : null,
          on_complete_wake_instance_id: wakeTarget || null
        });
        $('inst-name').value = '';
        f.closeCreateInstModal();
        f.showToast(`已创建并进入实例房间「${res.instance.name}」`);
        await f.openInstanceRoom(res.instance.id, 'overview');
      } catch (err) { $('inst-create-error').textContent = errorText(err); }
    });

    // 管家聊天提交 & Enter 快捷发送
    $('fleet-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const msg = $('fleet-input').value.trim();
      if (!msg) return;
      $('fleet-input').value = '';
      await f.askFleet(msg);
    });
    $('steward-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const msg = $('steward-input').value.trim();
      if (!msg) return;
      $('steward-input').value = '';
      await f.askSteward(msg);
    });
    $('steward-chips')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-prompt]');
      if (btn) void f.askSteward(btn.dataset.prompt);
    });
    for (const [taId, formId] of [['fleet-input', 'fleet-form'], ['steward-input', 'steward-form']]) {
      $(taId)?.addEventListener('keydown', (ev) => {
        if (ev.key === 'Enter' && !ev.shiftKey && !ev.isComposing) {
          ev.preventDefault();
          $(formId)?.requestSubmit();
        }
      });
    }

    $('steward-open-engine-btn')?.addEventListener('click', () => void f.openStewardEngineModal());
    $('fleet-open-engine-btn')?.addEventListener('click', () => void f.openStewardEngineModal());
    $('dash-ops-btn')?.addEventListener('click', () => void f.openOpsFuelModal('fuel'));
    $('room-ops-btn')?.addEventListener('click', () => void f.openOpsFuelModal('fuel'));
    $('ops-close')?.addEventListener('click', () => $('ops-fuel-modal')?.classList.add('hidden'));
    $('ops-cancel-btn')?.addEventListener('click', () => $('ops-fuel-modal')?.classList.add('hidden'));
    $('ops-fuel-modal')?.addEventListener('click', (ev) => { if (ev.target === $('ops-fuel-modal')) $('ops-fuel-modal').classList.add('hidden'); });
    $('ops-tabs')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-ops-tab]');
      if (btn) f.setOpsTab(btn.dataset.opsTab);
    });
    $('ops-refresh-btn')?.addEventListener('click', () => void f.refreshOpsFuelModal(true));
    $('ops-save-budget-btn')?.addEventListener('click', () => void f.saveFleetBudget());
    $('ops-budget-form')?.addEventListener('submit', (ev) => { ev.preventDefault(); void f.saveFleetBudget(); });
    $('ops-hot-reload-btn')?.addEventListener('click', () => void f.triggerCardHotReload());

    $('dash-env-btn')?.addEventListener('click', () => void f.openEnvHealthModal());
    $('room-env-btn')?.addEventListener('click', () => void f.openEnvHealthModal());
    $('eh-close')?.addEventListener('click', () => $('env-health-modal')?.classList.add('hidden'));
    $('eh-cancel-btn')?.addEventListener('click', () => $('env-health-modal')?.classList.add('hidden'));
    $('eh-recheck-btn')?.addEventListener('click', () => void f.refreshEnvHealth(true));
    $('eh-save-btn')?.addEventListener('click', () => void f.saveEnvHealthKeys());
    $('env-health-modal')?.addEventListener('click', (ev) => { if (ev.target === $('env-health-modal')) $('env-health-modal').classList.add('hidden'); });
    $('steward-confirm-policy')?.addEventListener('change', (ev) => void f.updateConfirmPolicyQuick(ev.target.value));
    $('fleet-confirm-policy')?.addEventListener('change', (ev) => void f.updateConfirmPolicyQuick(ev.target.value));
    $('se-close')?.addEventListener('click', () => $('steward-engine-modal')?.classList.add('hidden'));
    $('se-cancel-btn')?.addEventListener('click', () => $('steward-engine-modal')?.classList.add('hidden'));
    $('steward-engine-modal')?.addEventListener('click', (ev) => { if (ev.target === $('steward-engine-modal')) $('steward-engine-modal').classList.add('hidden'); });
    $('se-mode-picker')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('[data-se-mode]');
      if (!btn) return;
      s.seDraftMode = btn.dataset.seMode;
      f.applySeModeUI();
    });
    $('se-provider')?.addEventListener('change', (ev) => f.populateProviderPresetFields(ev.target.value, true));
    $('se-save-btn')?.addEventListener('click', () => void f.saveStewardEngine(true));
    $('se-test-btn')?.addEventListener('click', () => void f.testStewardEngine());

    // 弹窗关闭与外观切换
    const applyTheme = (t) => {
      document.documentElement.dataset.theme = t;
      try { localStorage.setItem(THEME_KEY, t); } catch {}
      for (const btn of $('theme-picker')?.querySelectorAll('.theme-card') || []) {
        btn.classList.toggle('active', btn.dataset.themeVal === t);
      }
    };
    $('btn-settings')?.addEventListener('click', () => $('modal-mask')?.classList.remove('hidden'));
    $('room-settings-btn')?.addEventListener('click', () => $('modal-mask')?.classList.remove('hidden'));
    $('lb-close-btn')?.addEventListener('click', f.closeLightbox);
    $('lb-reveal-btn')?.addEventListener('click', () => void f.revealMediaToken(s.lightboxToken));
    $('media-lightbox')?.addEventListener('click', (ev) => {
      if (ev.target === $('media-lightbox') || ev.target === $('media-lightbox')?.querySelector('.lightbox-stage')) f.closeLightbox();
    });

    // 左侧管家柱拖拽调宽（与设计台完全一致）
    document.querySelectorAll('.rail-resizer').forEach((handle) => {
      handle.addEventListener('mousedown', (ev) => {
        ev.preventDefault();
        document.body.classList.add('is-resizing-left');
        const onMove = (e) => {
          const w = Math.max(280, Math.min(600, Math.round(e.clientX)));
          document.documentElement.style.setProperty('--left-w', `${w}px`);
        };
        const onUp = () => {
          document.body.classList.remove('is-resizing-left');
          window.removeEventListener('mousemove', onMove);
          window.removeEventListener('mouseup', onUp);
        };
        window.addEventListener('mousemove', onMove);
        window.addEventListener('mouseup', onUp);
      });
    });
    $('modal-close')?.addEventListener('click', () => $('modal-mask')?.classList.add('hidden'));
    $('modal-done')?.addEventListener('click', () => $('modal-mask')?.classList.add('hidden'));
    $('modal-mask')?.addEventListener('click', (ev) => { if (ev.target === $('modal-mask')) $('modal-mask').classList.add('hidden'); });
    $('theme-picker')?.addEventListener('click', (ev) => {
      const card = ev.target.closest('.theme-card[data-theme-val]');
      if (card) applyTheme(card.dataset.themeVal);
    });
    try { const t = localStorage.getItem(THEME_KEY); if (t) applyTheme(t); } catch {}

    $('btn-json-index')?.addEventListener('click', () => { $('json-index-modal')?.classList.remove('hidden'); void f.loadJsonIndexModal(); });
    $('json-index-close')?.addEventListener('click', () => $('json-index-modal')?.classList.add('hidden'));
    $('json-index-modal')?.addEventListener('click', (ev) => { if (ev.target === $('json-index-modal')) $('json-index-modal').classList.add('hidden'); });
    $('json-index-refresh')?.addEventListener('click', () => void f.loadJsonIndexModal());
    $('json-index-copy')?.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText($('json-index-pre')?.textContent || ''); f.showToast('已复制 AI JSON 索引'); } catch {}
    });

    $('vault-modal-close')?.addEventListener('click', f.closeVaultWorkbench);
    $('vault-modal-reload')?.addEventListener('click', () => { if (s.activeVaultSpec) f.openVaultWorkbench(s.activeVaultSpec); });
    $('vault-workbench-modal')?.addEventListener('click', (ev) => { if (ev.target === $('vault-workbench-modal')) f.closeVaultWorkbench(); });

    $('rm-modal-close')?.addEventListener('click', f.closeMaterialModal);
    $('runtime-material-modal')?.addEventListener('click', (ev) => { if (ev.target === $('runtime-material-modal')) f.closeMaterialModal(); });

    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') {
        if ($('media-lightbox') && !$('media-lightbox').classList.contains('hidden')) f.closeLightbox();
        else if ($('ops-fuel-modal') && !$('ops-fuel-modal').classList.contains('hidden')) $('ops-fuel-modal').classList.add('hidden');
        else if ($('env-health-modal') && !$('env-health-modal').classList.contains('hidden')) $('env-health-modal').classList.add('hidden');
        else if ($('runtime-material-modal') && !$('runtime-material-modal').classList.contains('hidden')) f.closeMaterialModal();
        else if ($('vault-workbench-modal') && !$('vault-workbench-modal').classList.contains('hidden')) f.closeVaultWorkbench();
        else if (s.fullscreenDock) { s.fullscreenDock = null; f.syncDockClasses(); }
      }
    });

    $('news-filter-form')?.addEventListener('submit', (ev) => { ev.preventDefault(); void f.refreshDatastoreExtension(); });
    $('news-sort-select')?.addEventListener('change', () => void f.refreshDatastoreExtension());
    $('news-refresh-btn')?.addEventListener('click', () => void f.refreshDatastoreExtension());
    $('news-reset-tree-btn')?.addEventListener('click', () => {
      s.extFilter = { q: '', flag: '', used: '', evidence: '', origin_type: '', source: '', sort: 'heat' };
      if ($('news-search-input')) $('news-search-input').value = '';
      void f.refreshDatastoreExtension();
    });
    $('media-refresh-btn')?.addEventListener('click', () => void f.refreshArtifactsVault());
    $('artifact-card-filter')?.addEventListener('change', () => { s.artifactCardFilter = $('artifact-card-filter').value || ''; f.renderArtifactsListFromCache(); });
    $('btn-notify-test')?.addEventListener('click', async () => {
      const btn = $('btn-notify-test'); btn.disabled = true;
      try { const res = await apiJson('/api/notify/test', { method: 'POST', body: {} }); f.showToast(`测试邮件已发送至 ${res.to || '目标邮箱'}`); }
      catch (err) { f.showToast(err?.error || '邮件发送失败'); }
      finally { btn.disabled = false; }
    });

    // ==================== 实时事件推送监听 ====================
    function handlePushEvent(ev) {
      if (!ev) return;
      if (ev.kind === 'instance_running') {
        s.activeInstSteps = [];
        if (s.activeInstId !== ev.request_id) {
          const instObj = s.instancesCache.find((i) => i.id === ev.request_id);
          f.startLiveTicker(ev.request_id, `「${instObj?.name || '定时实例'}」`);
        }
        return;
      }
      if (ev.kind === 'instance_step' && ev.step_id) {
        s.activeRunStepText = `${ev.step_id}（${STEP_STATES[ev.status] || ev.status}）`;
        if (ev.request_id === s.selectedInstanceId) {
          const found = s.activeInstSteps.find((step) => step.id === ev.step_id);
          if (found) found.status = ev.status;
          else s.activeInstSteps.push({ id: ev.step_id, status: ev.status });
          singlePort.renderSteps($('inst-step-strip'), s.activeInstSteps, STEP_STATES);
        }
        return;
      }
      if (ev.kind === 'instance_updated') {
        const nonSettled = new Set([
          'running', 'hot_update_staged', 'trigger_updated', 'watchdog_updated',
          'reflection', 'briefing_ack', 'budget_updated', 'release_activated', 'release_rolled_back'
        ]);
        const isSettled = !nonSettled.has(ev.status || '');
        if (isSettled) {
          if (ev.request_id) f.invalidateDashMedia?.(ev.request_id);
          if (s.activeRunTimer && (!ev.request_id || ev.request_id === s.activeInstId)) {
            const sec = f.elapsedSecs();
            const instObj = s.instancesCache.find((i) => i.id === s.activeInstId);
            const label = `「${instObj?.name || '实例'}」`;
            f.stopLiveTicker();
            if (ev.status === 'succeeded') {
              f.setLiveBanner('done', `✓ ${label}本轮完成（${sec}s）`);
            } else if (ev.status === 'failed' || ev.status === 'unknown' || ev.status === 'rejected' || ev.status === 'budget_alert' || ev.status === 'budget_paused') {
              f.setLiveBanner('error', `✕ ${label}本轮结束（${ev.status} · ${sec}s）`);
            } else {
              f.hideLiveBanner();
            }
            const wakeBtn = $('inst-wake-btn');
            if (wakeBtn && (!ev.request_id || ev.request_id === s.selectedInstanceId)) {
              wakeBtn.disabled = false;
              if (g.CFIcons?.setBtn) g.CFIcons.setBtn(wakeBtn, 'play', '跑一轮', { size: 12 });
              else wakeBtn.textContent = '跑一轮';
            }
            const box = $('inst-live-box');
            if (box && (!ev.request_id || ev.request_id === s.selectedInstanceId)) {
              box.dataset.live = ev.status === 'succeeded' ? 'done' : 'error';
              $('inst-live-spinner')?.classList.add('hidden');
              if ($('inst-live-title')) {
                $('inst-live-title').textContent = ev.status === 'succeeded'
                  ? `✓ 本轮完成（${sec}s）`
                  : `✕ 本轮结束（${ev.status || '已停止'} · ${sec}s）`;
              }
            }
          }
        }
        if (s.currentScreen === 'room' && s.selectedInstanceId) void f.loadInstanceRoom(s.selectedInstanceId);
        else if (s.currentScreen === 'dashboard') void f.refreshDashboard();
        if (s.headlessEnabled) void f.refreshArtifactsVault();
      }
    }

    f.handlePushEvent = handlePushEvent;

    if (g.__TAURI__?.event?.listen) {
      g.__TAURI__.event.listen('relay:event', (event) => handlePushEvent(event.payload));
    } else if (IS_WEB_HEADLESS && typeof g.EventSource === 'function') {
      const es = new g.EventSource(`/api/events${authQuery('?')}`);
      es.addEventListener('relay:event', (msg) => { try { handlePushEvent(JSON.parse(msg.data)); } catch {} });
      g.addEventListener('pagehide', () => es.close());
    }
  }

  if (typeof module !== 'undefined' && module.exports) module.exports = attachEvents;
  global.CFRuntimeUiParts = global.CFRuntimeUiParts || {};
  global.CFRuntimeUiParts.attachEvents = attachEvents;
})(typeof window !== 'undefined' ? window : globalThis);
