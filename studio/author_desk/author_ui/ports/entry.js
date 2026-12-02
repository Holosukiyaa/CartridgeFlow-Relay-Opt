/* C3b 设计台前端总装 · 连接入口
 * 职责：唯一持有 Tauri 宿主 IPC 桥（desktop_request）与 2.5s 外部 MCP 轮询，
 * 从大门装配 5 间子房：C3b1 自由画布、C3b2 双渠道检查器、C3b3 单步试跑台、C3b4 独立浮层、C3b5 AI协同与拾取器。 */
(function (global) {
  'use strict';

  const shellImpl = typeof require === 'function' ? require('../code/impl.js') : global.CFAuthorShellImpl;
  const canvasPort = typeof require === 'function' ? require('../canvas/ports/entry.js') : global.CFAuthorCanvas;
  const inspectorPort = typeof require === 'function' ? require('../inspector/ports/entry.js') : global.CFAuthorInspector;
  const testDockPort = typeof require === 'function' ? require('../test_dock/ports/entry.js') : global.CFAuthorTestDock;
  const modalsPort = typeof require === 'function' ? require('../modals/ports/entry.js') : global.CFAuthorModals;
  const stewardPort = typeof require === 'function' ? require('../steward_hub/ports/entry.js') : global.CFAuthorStewardHub;

  const SETTINGS_KEY = 'cf.author.settings.v1';

  function resolveTransport() {
    if (typeof global.__CF_AUTHOR_TRANSPORT__ === 'function') {
      return { connected: true, label: '测试宿主已连', invoke: global.__CF_AUTHOR_TRANSPORT__ };
    }
    if (typeof global.__TAURI__?.core?.invoke === 'function') {
      return {
        connected: true,
        label: '宿主已连接',
        invoke: (payload) => global.__TAURI__.core.invoke('desktop_request', { request: payload })
      };
    }
    return {
      connected: false,
      label: '未连宿主',
      invoke: () => Promise.reject({ code: 'host.disconnected', message: '请通过桌面端 relay-author 打开设计台。' })
    };
  }

  function loadSettings() {
    const base = shellImpl.defaultSettings();
    try {
      const saved = JSON.parse(localStorage.getItem(SETTINGS_KEY) || 'null');
      if (saved && typeof saved === 'object') return { ...base, ...saved };
    } catch {}
    return base;
  }

  function saveSettings(s) {
    try { localStorage.setItem(SETTINGS_KEY, JSON.stringify(s)); } catch {}
  }

  const nowTime = () => new Date().toLocaleTimeString('zh-CN', { hour12: false });
  const shortTime = () => new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', hour12: false });

  function mountAuthorDesk() {
    const $ = (id) => document.getElementById(id);
    const transport = resolveTransport();

    let revision = 0;
    let catalogCache = [];
    let loadedInspect = null;
    let loadedXray = null;
    let draftState = null;
    let branchStore = null;
    let viewingBranchId = null;
    let bridgeRevision = 0;
    let lastAgentStatus = null;
    let highlightedStepId = null;
    let lastValidation = null;
    let lastExport = null;

    let rightTab = 'design';
    let focusOptionKey = null;
    let stewardChannel = 'all';
    let activeModal = null;
    let settingsTab = 'llm';
    let settings = loadSettings();

    let stepTests = {};
    let activeTestIndex = {};
    let testDetailIdx = null;
    let testDetailView = 'card';
    let testSourceFilter = null;

    let pickedContext = null;
    let chatMessages = [];
    let toastTimer = null;

    const el = (tag, text, cls) => {
      const n = document.createElement(tag);
      if (text) n.textContent = text;
      if (cls) n.className = cls;
      return n;
    };

    function showToast(msg) {
      const t = $('toast');
      if (!t) return;
      t.textContent = msg;
      t.classList.add('show');
      clearTimeout(toastTimer);
      toastTimer = setTimeout(() => t.classList.remove('show'), 2400);
    }

    function applyAppearance() {
      document.documentElement.dataset.theme = settings.theme || 'warm';
      document.documentElement.style.setProperty('--base-size', settings.fontSize || '13px');
      $('canvas-area')?.classList.toggle('no-grid', settings.showCanvasGrid === false);
    }

    const getStepMeta = () => (draftState ? shellImpl.buildStepMeta(draftState.card, loadedXray) : {});
    const getOptionsByStep = () => (draftState ? shellImpl.mapOptionsToSteps(draftState.card, draftState.view_inputs) : new Map());
    const getSelectedStep = () => {
      const id = canvas.getSelectedId();
      if (!draftState?.card?.steps?.length) return null;
      return draftState.card.steps.find((s) => s.id === id) || draftState.card.steps[0];
    };

    function pushDraftToBridge() {
      if (!transport.connected || !draftState) return;
      const payload = shellImpl.buildDraftPayload(draftState);
      transport.invoke({ op: 'author_sync_draft', card_id: draftState.card.id, draft: payload })
        .then((res) => { if (res?.revision) bridgeRevision = res.revision; })
        .catch(() => {});
    }

    function markDirty() {
      const pill = $('draft-pill');
      if (pill) { pill.textContent = '草稿已修改 · 安全编辑'; pill.classList.add('dirty'); }
      pushDraftToBridge();
    }

    function updateBranchButton() {
      if (!branchStore) return;
      const br = branchStore.branches.find((b) => b.id === branchStore.activeBranchId) || branchStore.branches[0];
      $('branch-btn-text').textContent = `${br.isMain ? '🌿' : '↳'} ${br.name}`;
      $('branch-btn-ver').textContent = branchStore.activeCommitId || 'v1';
      $('btn-branches').classList.toggle('on-ai-branch', !br.isMain);
    }

    function recordAutoSnapshot(actor, actorKind, title, changes, forkName) {
      if (!branchStore || !draftState) return null;
      const res = shellImpl.recordBranchCommit(branchStore, draftState, {
        actor, actorKind, title, changes, forkBranchName: forkName || null, timeStr: shortTime()
      });
      updateBranchButton();
      return res;
    }

    function addChatMessage({ channel, sender, text, cls, stepId, rollbackRef }) {
      chatMessages.push({
        id: `m-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
        channel: channel || 'dsh', sender, text, cls: cls || '',
        time: shortTime(), stepId: stepId || null, rollbackRef: rollbackRef || null
      });
      if (chatMessages.length > 60) chatMessages.shift();
      stewardPort.renderChatList($('chat-scroll'), chatMessages, stewardChannel, {
        onFocusStep: (sid) => canvas.select(sid),
        onRollback: rollbackToCommit
      });
    }

    function rollbackToCommit(branchId, commitId) {
      const br = branchStore?.branches?.find((b) => b.id === branchId);
      const cm = br?.commits?.find((c) => c.id === commitId);
      if (!br || !cm?.snapshot) return;
      draftState = JSON.parse(JSON.stringify(cm.snapshot));
      branchStore.activeBranchId = br.id;
      branchStore.activeCommitId = cm.id;
      viewingBranchId = br.id;
      updateBranchButton();
      markDirty();
      refreshAll({ keepPositions: true });
      showToast(`已恢复到 ${br.name} · ${cm.id}`);
    }

    function buildUiState() {
      const selectedStep = getSelectedStep();
      return {
        draftState,
        selectedStep,
        xray: loadedXray,
        stepMeta: getStepMeta(),
        optionsByStep: getOptionsByStep(),
        rightTab,
        focusOptionKey,
        stepTests,
        activeTestIndex: selectedStep ? (activeTestIndex[selectedStep.id] || 0) : 0,
        testDetailIdx,
        testDetailView,
        testSourceFilter,
        branchStore,
        viewingBranchId,
        settings,
        settingsTab,
        providerPresets: shellImpl.PROVIDER_PRESETS,
        agentStatus: lastAgentStatus,
        lastValidation,
        lastExport,
        chatMessages
      };
    }

    function renderActiveModal() {
      if (!activeModal) return;
      const state = buildUiState();
      if (activeModal === 'test-workbench') {
        const box = $('modal-box');
        box.className = 'modal-box wide';
        box.replaceChildren();
        testDockPort.renderWorkbenchModal(box, state, uiCallbacks, modalsPort.buildModalHead);
      } else {
        modalsPort.renderModal($('modal-box'), activeModal, state, uiCallbacks);
      }
    }

    function renderPanels() {
      const state = buildUiState();
      const step = state.selectedStep;
      if (step) {
        const meta = state.stepMeta[step.id] || {};
        const idx = (draftState?.card?.steps || []).indexOf(step);
        const badge = $('r-badge');
        badge.textContent = `${String(Math.max(0, idx) + 1).padStart(2, '0')} · ${meta.ftext || '步骤'}`;
        badge.className = `fbadge ${meta.freedom || 'locked'}`;
        $('r-step-id').textContent = step.id;
        $('r-title').textContent = meta.title || step.id;
        $('r-desc').textContent = meta.summary || '';
      }
      inspectorPort.renderRightRail($('right-scroll'), state, uiCallbacks);
      testDockPort.renderBottomDock(
        { headLeft: $('bd-head-left'), historySelect: $('bd-history-select'), runBtn: $('btn-run-step-test'), body: $('bd-body') },
        state,
        uiCallbacks
      );
      stewardPort.renderComposerChips($('composer-chips'), { step, draftState }, (txt) => {
        $('chat-input').value = txt;
        handleChatSend();
      });
      renderActiveModal();
    }

    function renderCanvasStepsBar(ordered, selectedId) {
      const bar = $('canvas-steps-bar');
      bar.replaceChildren();
      const metaMap = getStepMeta();
      ordered.forEach((stepId, idx) => {
        if (idx > 0) bar.append(el('span', '›', 'cstep-sep'));
        const btn = el('button', `${String(idx + 1).padStart(2, '0')} ${metaMap[stepId]?.title || stepId}`, `cstep-chip${stepId === selectedId ? ' active' : ''}`);
        btn.type = 'button';
        btn.addEventListener('click', () => canvas.select(stepId));
        bar.append(btn);
      });
    }

    function refreshAll(canvasOpts = {}) {
      if (!draftState) return;
      const plan = (draftState.card.steps || []).map((s) => s.id);
      const testCounts = {};
      for (const [sid, list] of Object.entries(stepTests)) testCounts[sid] = list.length;
      const { ordered } = canvas.render(draftState.card, plan, {
        keepPositions: canvasOpts.keepPositions !== false,
        selectedId: canvasOpts.selectedId,
        silentSelect: true,
        xray: loadedXray,
        highlightedStepId,
        gates: draftState.gates,
        optionsByStep: getOptionsByStep(),
        stepMeta: getStepMeta(),
        testCounts
      });
      renderCanvasStepsBar(ordered, canvas.getSelectedId());
      renderPanels();
    }

    async function runStepContractProbe(step) {
      if (!draftState || !step) return;
      $('bottom-dock').classList.remove('collapsed');
      $('bd-toggle-btn').textContent = '收起 ▾';

      let validation = lastValidation;
      if (transport.connected) {
        try {
          validation = await transport.invoke({ op: 'author_validate_draft', draft: shellImpl.buildDraftPayload(draftState) });
          lastValidation = validation;
        } catch {}
      }

      const run = testDockPort.buildContractProbeRun({ draftState, step, xray: loadedXray, validation, timeStr: nowTime() });
      if (!stepTests[step.id]) stepTests[step.id] = [];
      stepTests[step.id].unshift(run);
      if (stepTests[step.id].length > (settings.maxTestHistory || 10)) stepTests[step.id].pop();
      activeTestIndex[step.id] = 0;
      testDetailIdx = null;
      testSourceFilter = null;
      refreshAll({ keepPositions: true });
      showToast(`「${step.id}」契约探针完成`);
    }

    function syncRightTabButtons() {
      for (const btn of $('rail-channel-tabs').querySelectorAll('button')) {
        const on = btn.dataset.rtab === rightTab;
        btn.classList.toggle('active', on);
        btn.setAttribute('aria-selected', String(on));
      }
    }

    function closeModal() {
      activeModal = null;
      $('modal-mask').classList.add('hidden');
    }

    function openModal(type) {
      activeModal = type;
      $('modal-mask').classList.remove('hidden');
      if (type === 'settings' && settingsTab === 'mcp') pollAgentBridge(true);
      renderActiveModal();
    }

    async function handleChatSend() {
      const inp = $('chat-input');
      const text = inp.value.trim();
      if (!text) return;
      inp.value = '';
      const ctx = pickedContext;
      pickedContext = null;
      stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});

      addChatMessage({
        channel: 'dsh', sender: '我', cls: 'from-user',
        text: ctx ? `[已拾取 ${ctx.type}：${ctx.label}]\n${text}` : text
      });

      const step = getSelectedStep();
      const prevBranchId = branchStore?.activeBranchId;
      const prevCommitId = branchStore?.activeCommitId;

      if (text.includes('运行台视角') || text.includes('预览交付')) {
        openModal('runtime-mirror');
        addChatMessage({ channel: 'dsh', sender: '协同管家', text: '已打开「👁 运行台视角」实时镜像。' });
        return;
      }

      if (draftState && step && (text.includes('开启') || text.includes('打开')) && text.includes('干预口')) {
        const g = draftState.gates?.[step.id];
        if (g) {
          g.enabled = true;
          const snap = recordAutoSnapshot('协同管家', 'ai', `开启 ${step.id} 运行期干预口`, [`+ 干预口: ${g.label}`]);
          markDirty();
          rightTab = 'gate';
          syncRightTabButtons();
          refreshAll({ keepPositions: true });
          addChatMessage({
            channel: 'dsh', sender: '协同管家', stepId: step.id,
            text: `已为步骤 ${step.id} 开启运行期干预口（${g.label}）。`,
            rollbackRef: snap ? { branchId: prevBranchId, commitId: prevCommitId } : null
          });
          return;
        }
      }

      if (draftState && (text.includes('锁死') || text.includes('开放给运行台'))) {
        const toPublic = text.includes('开放给运行台');
        const targetInp = (draftState.view_inputs || []).find((v) => text.includes(v.label) || text.includes(v.key));
        let changed = 0;
        (draftState.view_inputs || []).forEach((v) => {
          if (!targetInp || v.key === targetInp.key) {
            if (Boolean(v.public) !== toPublic) { v.public = toPublic; changed += 1; }
          }
        });
        const snap = recordAutoSnapshot('协同管家', 'ai', `${toPublic ? '开放' : '锁死'}参数边界`, [`修改 ${changed} 项参数公开状态`]);
        markDirty();
        refreshAll({ keepPositions: true });
        addChatMessage({
          channel: 'dsh', sender: '协同管家', stepId: step?.id,
          text: `已将 ${changed} 个参数改为「${toPublic ? '开放给运行台' : '作者锁死'}」。`,
          rollbackRef: snap ? { branchId: prevBranchId, commitId: prevCommitId } : null
        });
        return;
      }

      if (settings.baseUrl && settings.apiKey) {
        try {
          const reply = await stewardPort.requestRelayLlm(settings, {
            cardTitle: draftState?.card?.title || '',
            stepId: step?.id || '',
            pickedContext: ctx,
            userText: text
          });
          addChatMessage({ channel: 'dsh', sender: `协同管家 (${settings.model})`, text: reply, stepId: step?.id });
          return;
        } catch (err) {
          addChatMessage({ channel: 'dsh', sender: '协同管家', text: `中转接口请求失败（${err?.message || '网络异常'}），请在右上角 ⚙ 检查设置。` });
          return;
        }
      }

      addChatMessage({
        channel: 'dsh', sender: '协同管家', stepId: step?.id,
        text: '已收到。你可以直接吩咐我开启/关闭干预口、锁死或开放参数、打开运行台视角，或在 ⚙ 中配置大模型中转站 / 接入外部 MCP。'
      });
    }

    const uiCallbacks = {
      openModal,
      closeModal,
      showToast,
      onToggleInputPublic(key, stepId) {
        const inp = (draftState?.view_inputs || []).find((v) => v.key === key);
        if (!inp) return;
        inp.public = !inp.public;
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
        showToast(`${inp.label || inp.key} 已改为「${inp.public ? '开放给运行台' : '作者锁死'}」`);
      },
      onUpdateInputDefault(key, val) {
        const inp = (draftState?.view_inputs || []).find((v) => v.key === key);
        if (!inp) return;
        inp.default = val;
        markDirty();
        refreshAll({ keepPositions: true });
      },
      onToggleGate(stepId) {
        const g = draftState?.gates?.[stepId];
        if (!g) return;
        g.enabled = !g.enabled;
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
        showToast(g.enabled ? `已开启「${g.label}」` : '已切回全自动直通');
      },
      onToggleGatePerm(stepId, idx, checked) {
        if (draftState?.gates?.[stepId]?.perms?.[idx]) {
          draftState.gates[stepId].perms[idx].on = checked;
          markDirty();
          renderPanels();
        }
      },
      onChangeGateTimeout(stepId, val) {
        if (draftState?.gates?.[stepId]) {
          draftState.gates[stepId].timeoutPolicy = val;
          markDirty();
          renderPanels();
        }
      },
      onRenameStep(step, nextId) {
        if (shellImpl.renameStep(draftState, step, nextId)) {
          markDirty();
          refreshAll({ keepPositions: true, selectedId: nextId });
        }
      },
      onChangeTool(step, alias) {
        step.tool = alias;
        markDirty();
        refreshAll({ keepPositions: true, selectedId: step.id });
      },
      onChangeDep(step, depId) {
        shellImpl.changeStepDependency(step, depId);
        markDirty();
        refreshAll({ keepPositions: true, selectedId: step.id });
      },
      onAddDownstreamStep() {
        const newId = shellImpl.addDownstreamStep(draftState);
        markDirty();
        refreshAll({ keepPositions: false, selectedId: newId });
      },
      onDeleteStep(idx) {
        if (shellImpl.deleteStep(draftState, idx)) {
          markDirty();
          refreshAll({ keepPositions: false });
        }
      },
      onBuildAiBrief: shellImpl.buildAiTweakBrief,
      onTestSelectedStep() {
        const step = getSelectedStep();
        if (step) runStepContractProbe(step);
      },
      onToggleTestSourceFilter(key) {
        testSourceFilter = testSourceFilter === key ? null : key;
        renderPanels();
      },
      onOpenTestDetail(idx) { testDetailIdx = idx; renderPanels(); },
      onCloseTestDetail() { testDetailIdx = null; renderPanels(); },
      onSetTestDetailView(mode) { testDetailView = mode; renderPanels(); },
      onSelectTestRunIndex(i) {
        const step = getSelectedStep();
        if (!step) return;
        activeTestIndex[step.id] = i;
        testDetailIdx = null;
        renderPanels();
      },
      onSendItemToAi(item, stepId) {
        pickedContext = { type: '契约探针项', label: item.title, value: item.provenance, step: stepId, json: JSON.stringify(item.raw || item, null, 2) };
        stewardPort.renderPickedSlot($('picked-composer-slot'), pickedContext, () => {
          pickedContext = null;
          stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});
        });
        $('chat-input').focus();
      },
      onViewBranch(id) { viewingBranchId = id; renderActiveModal(); },
      onCreateBranch() {
        const name = `exp-${branchStore?.branches?.length || 1}`;
        recordAutoSnapshot('作者手动', 'user', `新建实验分支 ${name}`, ['+ 新建分支'], name);
        viewingBranchId = branchStore.activeBranchId;
        renderActiveModal();
      },
      onManualSnapshot() {
        recordAutoSnapshot('作者手动', 'user', '手动保存设计快照', ['📸 手动存档']);
        renderActiveModal();
        showToast('已保存版本快照');
      },
      onRollbackCommit: rollbackToCommit,
      onMergeBranchToMain(branchId) {
        const br = branchStore.branches.find((b) => b.id === branchId);
        const main = branchStore.branches.find((b) => b.isMain) || branchStore.branches[0];
        if (!br || !main || br === main) return;
        branchStore.activeBranchId = main.id;
        recordAutoSnapshot('作者合并', 'user', `合并 ${br.name} 回 main`, [`⤝ 合并自 ${br.name}`]);
        viewingBranchId = main.id;
        renderActiveModal();
        showToast(`已合并 ${br.name} 回 main`);
      },
      onSetSettingsTab(tab) {
        settingsTab = tab;
        if (tab === 'mcp') pollAgentBridge(true);
        renderActiveModal();
      },
      onSelectProviderPreset(key) {
        const p = shellImpl.PROVIDER_PRESETS[key];
        if (!p) return;
        settings.provider = key;
        settings.protocol = p.protocol;
        settings.baseUrl = p.baseUrl;
        settings.model = p.models[0] || settings.model;
        saveSettings(settings);
        renderActiveModal();
      },
      onUpdateSetting(key, val, rerender) {
        settings[key] = val;
        saveSettings(settings);
        applyAppearance();
        if (rerender) renderActiveModal();
      },
      async onTestLlmConnection() {
        if (!settings.baseUrl) {
          settings.pingState = { ok: false, text: '请先填写 Base URL' };
          renderActiveModal();
          return;
        }
        settings.pingState = { ok: false, text: '正在探测中转接口…' };
        renderActiveModal();
        try {
          const r = await fetch(`${settings.baseUrl.replace(/\/$/, '')}/models`, {
            headers: settings.apiKey ? { Authorization: `Bearer ${settings.apiKey}` } : {}
          });
          settings.pingState = { ok: r.ok, text: r.ok ? `✓ 连通成功 (HTTP ${r.status})` : `返回 HTTP ${r.status}` };
        } catch (err) {
          settings.pingState = { ok: false, text: `连接失败：${err?.message || '网络不可达'}` };
        }
        saveSettings(settings);
        renderActiveModal();
      },
      onUpdateDraftMeta(patch) {
        if (!draftState) return;
        if (typeof patch.title === 'string') draftState.card.title = patch.title;
        if (typeof patch.exportName === 'string') draftState.export_name = patch.exportName;
        if (typeof patch.stewardNote === 'string') draftState.steward_note = patch.stewardNote;
        markDirty();
      },
      onResetDraft() {
        initDraftFromLoaded();
        pushDraftToBridge();
        refreshAll({ keepPositions: false });
        showToast('已重置为初始底稿');
      },
      async onRunValidate(valBox) {
        if (!draftState) return;
        try {
          const res = await transport.invoke({ op: 'author_validate_draft', draft: shellImpl.buildDraftPayload(draftState) });
          lastValidation = res;
          modalsPort.renderValidationResult(valBox, res);
        } catch (err) {
          lastValidation = { valid: false, error: { code: err?.code || 'operation.failed', message: err?.message || '无法完成校验' } };
          modalsPort.renderValidationResult(valBox, lastValidation);
        }
      },
      async onRunExport(valBox, expBox) {
        if (!draftState) return;
        try {
          const payload = shellImpl.buildDraftPayload(draftState);
          const val = await transport.invoke({ op: 'author_validate_draft', draft: payload });
          lastValidation = val;
          modalsPort.renderValidationResult(valBox, val);
          if (val.valid !== true) return;
          const res = await transport.invoke({ op: 'author_export_package', draft: payload });
          lastExport = { ok: true, data: res };
          modalsPort.renderExportResult(expBox, true, res);
          addChatMessage({ channel: 'dsh', sender: '打包导出中心', cls: 'from-mcp', text: `✓ 已导出卡带包：${res.folder_name}（${res.export_dir}）` });
        } catch (err) {
          lastExport = { ok: false, error: err };
          modalsPort.renderExportResult(expBox, false, err);
        }
      }
    };

    // 装配 C3b5 全局拾取器
    const picker = stewardPort.createGlobalPicker({
      toggleBtn: $('btn-picker'),
      bannerEl: $('picker-banner'),
      cancelBtn: $('picker-cancel-btn'),
      highlightEl: $('picker-highlight'),
      tagEl: $('picker-tag'),
      onPicked(ctx) {
        pickedContext = ctx;
        stewardPort.renderPickedSlot($('picked-composer-slot'), pickedContext, () => {
          pickedContext = null;
          stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});
        });
        $('chat-input').focus();
        showToast(`已拾取「${ctx.label}」`);
      }
    });

    // 装配 C3b1 画布
    const canvas = canvasPort.createCanvas({
      viewport: $('canvas-viewport'),
      world: $('graph'),
      zoomLabel: $('zoom-label'),
      isPickerActive: () => picker.isActive(),
      onSelectStep(step) {
        focusOptionKey = null;
        testDetailIdx = null;
        testSourceFilter = null;
        renderCanvasStepsBar((draftState?.card?.steps || []).map((s) => s.id), step.id);
        renderPanels();
      },
      onToggleInputPublic: uiCallbacks.onToggleInputPublic,
      onFocusOption(key, stepId) {
        focusOptionKey = key;
        rightTab = 'design';
        syncRightTabButtons();
        canvas.select(stepId);
      },
      onToggleGate: uiCallbacks.onToggleGate,
      onTestStep: runStepContractProbe
    });

    // 装配 C3b3 底部拖拽
    testDockPort.bindResizer($('dock-resizer'), $('bottom-dock'));

    function initDraftFromLoaded() {
      if (!loadedInspect) return;
      const catCard = catalogCache.find((c) => c.id === loadedInspect.card.id);
      draftState = shellImpl.createDraftFromInspect(loadedInspect, catCard, loadedXray);
      stepTests = {};
      activeTestIndex = {};
      testDetailIdx = null;
      lastValidation = null;
      lastExport = null;
      branchStore = shellImpl.initBranchStore(draftState, '初始底稿', shortTime());
      viewingBranchId = branchStore.activeBranchId;
      updateBranchButton();
      const pill = $('draft-pill');
      pill.textContent = '草稿安全编辑';
      pill.classList.remove('dirty');
    }

    async function pollAgentBridge(forceRender) {
      if (!transport.connected) return;
      try {
        const status = await transport.invoke({ op: 'author_agent_status', card_id: loadedInspect?.card?.id || '' });
        if (!status?.ok) return;
        const revChanged = typeof status.revision === 'number' && status.revision > bridgeRevision;
        lastAgentStatus = status;

        const online = Boolean(status.connected);
        $('conn-dot').className = `dot ${online ? 'green' : 'indigo'}`;
        $('conn-label').textContent = online ? `MCP · ${status.agent?.client_name || '已连'}` : '宿主已连';
        $('left-conn-btn').classList.toggle('is-online', online);

        if (revChanged || forceRender) {
          if (typeof status.revision === 'number') bridgeRevision = status.revision;
          if (status.xray) loadedXray = status.xray;
          highlightedStepId = status.highlighted_step_id || null;
          if (revChanged && status.draft && loadedInspect && status.draft.card?.id === loadedInspect.card.id) {
            draftState = {
              ...draftState,
              ...status.draft,
              gates: draftState?.gates || shellImpl.buildDefaultGatesForCard(status.draft.card, loadedXray)
            };
            const toolName = status.agent?.last_tool || 'MCP';
            const summary = status.agent?.last_summary || '更新了当前卡带草稿或插槽';
            const snap = settings.autoBranchOnAi !== false
              ? recordAutoSnapshot(`外部 MCP · ${status.agent?.client_name || 'Agent'}`, 'mcp', `${toolName}：${summary}`, [`MCP: ${toolName}`])
              : null;
            addChatMessage({
              channel: 'mcp', sender: `外部 MCP · ${status.agent?.client_name || 'Agent'}`,
              text: `[${toolName}] ${summary}`, cls: 'from-mcp', stepId: highlightedStepId,
              rollbackRef: snap ? { branchId: snap.prevBranchId, commitId: snap.prevCommitId } : null
            });
            refreshAll({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
          } else if (revChanged && loadedInspect) {
            refreshAll({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
          } else if (forceRender && activeModal === 'settings' && settingsTab === 'mcp') {
            renderActiveModal();
          }
        }
      } catch {}
    }

    async function loadSelectedCard() {
      const version = ++revision;
      const cardId = $('card-select').value;
      try { sessionStorage.setItem('relay.card', cardId); } catch {}
      $('author-error').textContent = '';
      try {
        const result = await transport.invoke({ op: 'inspect', card_id: cardId });
        if (version !== revision) return;
        if (result.validation?.valid !== true) throw { code: 'card.invalid' };
        loadedInspect = result;
        loadedXray = await transport.invoke({ op: 'author_xray', card_id: cardId }).catch(() => null);
        if (version !== revision) return;
        initDraftFromLoaded();
        refreshAll({ keepPositions: false });
        addChatMessage({
          channel: 'dsh', sender: '协同管家',
          text: `已加载卡带「${draftState.card.title || cardId}」（${(draftState.card.steps || []).length} 步，${(loadedXray?.slots || []).length} 个有界插槽）。`
        });
        await pollAgentBridge(true);
      } catch (err) {
        if (version !== revision) return;
        loadedInspect = null;
        loadedXray = null;
        draftState = null;
        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
        canvas.clear('无法加载卡带结构', $('author-error').textContent);
      }
    }

    // 壳层事件绑定
    $('card-select').addEventListener('change', loadSelectedCard);
    $('btn-branches').addEventListener('click', () => openModal('branches'));
    $('btn-runtime-mirror').addEventListener('click', () => openModal('runtime-mirror'));
    $('btn-export').addEventListener('click', () => openModal('export'));
    $('btn-settings').addEventListener('click', () => { settingsTab = 'llm'; openModal('settings'); });
    $('left-conn-btn').addEventListener('click', () => { settingsTab = 'mcp'; openModal('settings'); });
    $('expand-chat-btn').addEventListener('click', () => openModal('chat-expand'));

    $('zoom-in').addEventListener('click', () => canvas.zoomBy(0.15));
    $('zoom-out').addEventListener('click', () => canvas.zoomBy(-0.15));
    $('zoom-fit').addEventListener('click', () => canvas.fitView());

    $('btn-run-step-test').addEventListener('click', () => { const s = getSelectedStep(); if (s) runStepContractProbe(s); });
    $('expand-test-btn').addEventListener('click', () => openModal('test-workbench'));
    $('bd-history-select').addEventListener('change', (ev) => uiCallbacks.onSelectTestRunIndex(Number(ev.target.value) || 0));
    $('bd-toggle-btn').addEventListener('click', () => {
      const collapsed = $('bottom-dock').classList.toggle('collapsed');
      $('bd-toggle-btn').textContent = collapsed ? '展开 ▴' : '收起 ▾';
    });

    $('rail-channel-tabs').addEventListener('click', (ev) => {
      const btn = ev.target?.closest?.('button[data-rtab]');
      if (!btn) return;
      rightTab = btn.dataset.rtab;
      syncRightTabButtons();
      renderPanels();
    });

    $('steward-channel').addEventListener('click', (ev) => {
      const btn = ev.target?.closest?.('button[data-ch]');
      if (!btn) return;
      stewardChannel = btn.dataset.ch;
      for (const b of $('steward-channel').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      stewardPort.renderChatList($('chat-scroll'), chatMessages, stewardChannel, {
        onFocusStep: (sid) => canvas.select(sid),
        onRollback: rollbackToCommit
      });
    });

    $('chat-send').addEventListener('click', handleChatSend);
    $('chat-input').addEventListener('keydown', (ev) => { if (ev.key === 'Enter' && !ev.shiftKey) { ev.preventDefault(); handleChatSend(); } });
    $('modal-mask').addEventListener('click', (ev) => { if (ev.target === $('modal-mask')) closeModal(); });
    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') {
        if (picker.isActive()) picker.setActive(false);
        else if (activeModal) closeModal();
      }
    });

    applyAppearance();
    (async () => {
      $('conn-dot').className = `dot ${transport.connected ? 'indigo' : 'red'}`;
      $('conn-label').textContent = transport.label;
      if (!transport.connected) {
        canvas.clear('未连接 Tauri 作者宿主', '请通过桌面端 relay-author 打开设计台。');
        return;
      }
      try {
        const catalog = await transport.invoke({ op: 'catalog' });
        if (catalog.role !== 'author') throw { code: 'operation.denied' };
        catalogCache = catalog.cards || [];
        $('card-select').replaceChildren(...catalogCache.map((c) => {
          const opt = el('option', `${c.title} ▾`);
          opt.value = c.id;
          return opt;
        }));
        let stored;
        try { stored = sessionStorage.getItem('relay.card'); } catch {}
        if (catalogCache.some((c) => c.id === stored)) $('card-select').value = stored;
        $('card-select').disabled = catalogCache.length === 0;
        if (catalogCache.length) await loadSelectedCard();
        else canvas.clear('暂无已授权卡带', '请在当前工作区放入合法 relay.card/1 文件后刷新。');
        setInterval(() => pollAgentBridge(false), 2500);
      } catch (err) {
        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
        canvas.clear('无法读取卡带目录', $('author-error').textContent);
      }
    })();
  }

  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mountAuthorDesk, { once: true });
    else mountAuthorDesk();
  }

  const port = { resolveTransport, mountAuthorDesk };
  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorShell = port;
})(typeof window !== 'undefined' ? window : globalThis);
