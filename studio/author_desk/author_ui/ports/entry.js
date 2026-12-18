/* C3b 设计台前端总装 · 连接入口
 * 职责：唯一持有 Tauri 宿主 IPC 桥（desktop_request）与实时流事件监听（relay:agent_event），
 * 从大门装配 5 间子房：C3b1 自由画布、C3b2 双渠道检查器、C3b3 单步试跑台、C3b4 独立浮层、C3b5 AI原生代理与拾取器。 */
(function (global) {
  'use strict';

  const shellImpl = typeof require === 'function' ? require('../code/impl.js') : global.CFAuthorShellImpl;
  const canvasPort = typeof require === 'function' ? require('../canvas/ports/entry.js') : global.CFAuthorCanvas;
  const inspectorPort = typeof require === 'function' ? require('../inspector/ports/entry.js') : global.CFAuthorInspector;
  const testDockPort = typeof require === 'function' ? require('../test_dock/ports/entry.js') : global.CFAuthorTestDock;
  const modalsPort = typeof require === 'function' ? require('../modals/ports/entry.js') : global.CFAuthorModals;
  const stewardPort = typeof require === 'function' ? require('../steward_hub/ports/entry.js') : global.CFAuthorStewardHub;

  const SETTINGS_KEY = 'cf.author.settings.v1';
  const LEFT_WIDTH_KEY = 'cf.author.leftWidth.v1';
  const LEFT_COLLAPSED_KEY = 'cf.author.leftCollapsed.v1';
  const RIGHT_WIDTH_KEY = 'cf.author.rightWidth.v1';
  const RIGHT_COLLAPSED_KEY = 'cf.author.rightCollapsed.v1';
  const AUTO_RETRIAL_KEY = 'cf.author.autoRetrial.v1';
  const FAST_RETRIAL_THRESHOLD_MS = 5000;
  const DEFAULT_LEFT_WIDTH = 390;
  const MIN_LEFT_WIDTH = 290;
  const WIDE_LEFT_THRESHOLD = 540;
  const DEFAULT_RIGHT_WIDTH = 390;
  const MIN_RIGHT_WIDTH = 300;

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
    let lastDeploy = null;
    let deployModalTab = 'deploy';
    let activeVaultModal = null;
    let activeDatastoreState = null;
    let activeDocsVaultState = null;
    let activeCodeEntry = null;
    let hasBindings = false;
    let trialOverrides = {};
    let showStaticProbe = false;
    let autoRetrialOnChange = (() => {
      try { return localStorage.getItem(AUTO_RETRIAL_KEY) !== '0'; } catch { return true; }
    })();
    let pendingRetrialInfo = null;
    let retrialDebounceTimer = null;

    let rightTab = 'anatomy';
    let focusOptionKey = null;
    let selectedSubstepId = null;
    let nodePopover = null; // { stepId, focusKey, anchorRect }
    let presetsDoc = null;
    let activePresetId = null;
    let activePreset = null;
    let presetDirty = false;
    let presetModalTab = 'presets';
    let creatorInstances = [];
    let activeModal = null;
    let settingsTab = 'drivers';
    let settings = loadSettings();

    // C3e AI 原生代理与会话状态
    let agentDrivers = [];
    const localMediaCache = new Map();
    const localMediaInFlight = new Set();
    let workspaceCrumbOpen = false;
    let pendingDeleteCardId = null;
    let branchMenuOpen = false;
    let pendingDeleteSessionId = null;
    let branchSwitchToken = 0;
    let pendingChatScrollBottom = false;
    let lastAutoBranchSig = { title: '', ts: 0 };
    const BRANCH_STORE_PREFIX = 'cf.author.branches.v1.';
    let activeDriverId = 'cf-builtin';
    let permissionProfile = 'card_dev'; // 默认「🛠 卡带开发档」
    let agentViewMode = 'agent'; // 默认「✨ Agent 视图」
    let sessionsList = [];
    let activeSession = null;
    let checkpointsList = [];
    let activeCheckpointId = null;
    let activeCheckpointByConv = {};
    let checkpointRestoring = null;
    let terminalSpec = null;
    let liveTurn = null;
    let turnInFlight = false;
    let pendingPermissions = [];
    let pendingAttachments = [];
    let pendingAnnotationIds = [];
    let sessionMeta = null;
    let slashCommandsCache = { host: [], agent: [] };
    let slashPaletteItems = [];
    let slashSelectedIdx = 0;

    let stepTests = {};
    let activeTestIndex = {};
    let testDetailIdx = null;
    let testDetailView = 'card';
    let selectedTraceItemId = null;
    let workbenchTab = 'trace';
    let testSourceFilter = null;
    let trialRunning = false;
    let trialCompareMode = 'single';
    let trialOverlayAlpha = 0.5;
    let trialImageIdx = 0;
    let trialZoom = 'fit';
    let lastSeenTrialId = null;

    // 平台原生人工接力（human_relay）与跨卡带共享媒体资产仓（media_vault）状态
    let relayStatesByStep = {};
    let relayDownloadsScan = null;
    let relayVaultPickerItemId = null;
    let relayTweakItemId = null;
    let relayTweakDraft = {};
    let activeMediaVaultState = null;

    let pickedContext = null;
    let chatMessages = [];
    let toastTimer = null;

    // 左侧 AI 工作区布局状态（无级拉伸 / 折叠 / 沉浸式全屏）
    let leftWidth = (() => {
      try {
        const saved = Number(localStorage.getItem(LEFT_WIDTH_KEY));
        if (Number.isFinite(saved) && saved >= MIN_LEFT_WIDTH) return Math.round(saved);
      } catch {}
      return DEFAULT_LEFT_WIDTH;
    })();
    let agentCollapsed = (() => {
      try { return localStorage.getItem(LEFT_COLLAPSED_KEY) === '1'; } catch { return false; }
    })();
    let agentFullscreen = false;
    const FS_RAIL_COLLAPSED_KEY = 'cf.author.fs_rail_collapsed';
    const FS_FULL_WIDTH_KEY = 'cf.author.fs_full_width';
    let agentFsRailCollapsed = (() => {
      try { return localStorage.getItem(FS_RAIL_COLLAPSED_KEY) === '1'; } catch { return false; }
    })();
    let agentFsFullWidth = (() => {
      try { return localStorage.getItem(FS_FULL_WIDTH_KEY) === '1'; } catch { return false; }
    })();
    let rightWidth = (() => {
      try {
        const saved = Number(localStorage.getItem(RIGHT_WIDTH_KEY));
        if (Number.isFinite(saved) && saved >= MIN_RIGHT_WIDTH) return Math.round(saved);
      } catch {}
      return DEFAULT_RIGHT_WIDTH;
    })();
    let rightCollapsed = (() => {
      try { return localStorage.getItem(RIGHT_COLLAPSED_KEY) === '1'; } catch { return false; }
    })();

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
      toastTimer = setTimeout(() => t.classList.remove('show'), 2600);
    }

    function applyAppearance() {
      document.documentElement.dataset.theme = settings.theme || 'warm';
      document.documentElement.style.setProperty('--base-size', settings.fontSize || '13px');
      $('canvas-area')?.classList.toggle('no-grid', settings.showCanvasGrid === false);
    }

    function clampLeftWidth(px) {
      const vw = typeof window !== 'undefined' ? window.innerWidth : 1440;
      const maxW = Math.max(MIN_LEFT_WIDTH + 60, Math.min(780, Math.floor(vw * 0.65)));
      return Math.max(MIN_LEFT_WIDTH, Math.min(maxW, Math.round(px)));
    }

    function updateAgentContextSubtitle() {
      const sub = $('agent-fs-context');
      if (!sub) return;
      const cardTitle = draftState?.card?.title || loadedInspect?.card?.title || '';
      const br = getActiveBranchName();
      sub.textContent = cardTitle ? `${cardTitle} · ${br}` : 'AI 原生设计台';
    }

    function applyAgentLayout() {
      const clamped = clampLeftWidth(leftWidth);
      leftWidth = clamped;
      document.documentElement.style.setProperty('--left-w', `${clamped}px`);
      document.body.classList.toggle('agent-collapsed', Boolean(agentCollapsed) && !agentFullscreen);
      document.body.classList.toggle('agent-fullscreen', Boolean(agentFullscreen));
      document.body.classList.toggle('agent-fs-rail-collapsed', Boolean(agentFullscreen && agentFsRailCollapsed));
      document.body.classList.toggle('agent-fs-full-width', Boolean(agentFullscreen && agentFsFullWidth));
      document.body.classList.toggle('agent-wide', !agentCollapsed && !agentFullscreen && clamped >= WIDE_LEFT_THRESHOLD);

      const fsBtn = $('agent-fullscreen-btn');
      if (fsBtn) {
        if (global.CFIcons?.setBtn) {
          global.CFIcons.setBtn(fsBtn, agentFullscreen ? 'minimize' : 'maximize', agentFullscreen ? '退出全屏' : '', { size: 14 });
        } else {
          fsBtn.textContent = agentFullscreen ? '退出全屏' : '全屏';
        }
        fsBtn.classList.toggle('is-active', Boolean(agentFullscreen));
        fsBtn.title = agentFullscreen ? '退出沉浸式全屏 Agent 画面（Esc）' : '进入沉浸式全屏 Agent 画面（Esc 退出）';
      }
      const railToggleBtn = $('agent-fs-rail-toggle');
      if (railToggleBtn) {
        if (global.CFIcons?.setBtn) {
          global.CFIcons.setBtn(railToggleBtn, 'panel-left', agentFsRailCollapsed ? '展开历史' : '收起侧栏', { size: 13 });
        }
        railToggleBtn.classList.toggle('is-active', !agentFsRailCollapsed);
        railToggleBtn.title = agentFsRailCollapsed ? '展开左侧对话与分支历史栏' : '收起左侧历史栏，专注对话';
      }
      const widthBtn = $('agent-fs-width-btn');
      if (widthBtn) {
        if (global.CFIcons?.setBtn) {
          global.CFIcons.setBtn(widthBtn, 'move-horizontal', agentFsFullWidth ? '居中 1160px' : '铺满全宽', { size: 13 });
        }
        widthBtn.classList.toggle('is-active', Boolean(agentFsFullWidth));
        widthBtn.title = agentFsFullWidth ? '切回舒适 1160px 居中宽屏阅读' : '铺满右侧全部可用宽度（适合看长表格与大段代码）';
      }
      const reopenBtn = $('agent-reopen-btn');
      if (reopenBtn) {
        reopenBtn.classList.toggle('hidden', !agentCollapsed || agentFullscreen);
      }
      updateAgentContextSubtitle();
    }

    function setAgentCollapsed(next) {
      agentCollapsed = Boolean(next);
      if (agentCollapsed) agentFullscreen = false;
      try { localStorage.setItem(LEFT_COLLAPSED_KEY, agentCollapsed ? '1' : '0'); } catch {}
      applyAgentLayout();
    }

    function setAgentFullscreen(next) {
      agentFullscreen = Boolean(next);
      if (agentFullscreen) agentCollapsed = false;
      applyAgentLayout();
      if (agentFullscreen) renderAgentPane();
      autoResizeChatInput();
      if (agentFullscreen && agentViewMode === 'agent') {
        $('chat-input')?.focus();
      }
    }

    function autoResizeChatInput() {
      const inp = $('chat-input');
      if (!inp) return;
      const minH = agentFullscreen ? 68 : 44;
      const maxH = agentFullscreen ? 240 : 160;
      inp.style.height = 'auto';
      inp.style.height = `${Math.min(Math.max(inp.scrollHeight, minH), maxH)}px`;
    }

    function bindLeftResizer() {
      const handle = $('left-resizer');
      if (!handle) return;
      let dragging = false;
      let startX = 0;
      let startW = leftWidth;

      handle.addEventListener('mousedown', (ev) => {
        if (ev.button !== 0 || agentFullscreen || agentCollapsed) return;
        ev.preventDefault();
        dragging = true;
        startX = ev.clientX;
        startW = leftWidth;
        document.body.classList.add('is-resizing-left');
      });

      document.addEventListener('mousemove', (ev) => {
        if (!dragging) return;
        leftWidth = clampLeftWidth(startW + (ev.clientX - startX));
        applyAgentLayout();
      });

      document.addEventListener('mouseup', () => {
        if (!dragging) return;
        dragging = false;
        document.body.classList.remove('is-resizing-left');
        try { localStorage.setItem(LEFT_WIDTH_KEY, String(leftWidth)); } catch {}
      });

      handle.addEventListener('dblclick', () => {
        if (agentFullscreen) return;
        leftWidth = DEFAULT_LEFT_WIDTH;
        try { localStorage.setItem(LEFT_WIDTH_KEY, String(leftWidth)); } catch {}
        applyAgentLayout();
        showToast('已恢复默认 AI 栏宽度');
      });

      window.addEventListener('resize', () => {
        applyAgentLayout();
        applyRightLayout();
      });
    }

    function clampRightWidth(px) {
      const vw = typeof window !== 'undefined' ? window.innerWidth : 1440;
      const maxW = Math.max(MIN_RIGHT_WIDTH + 60, Math.min(720, Math.floor(vw * 0.5)));
      return Math.max(MIN_RIGHT_WIDTH, Math.min(maxW, Math.round(px)));
    }

    function applyRightLayout() {
      rightWidth = clampRightWidth(rightWidth);
      document.documentElement.style.setProperty('--right-w', `${rightWidth}px`);
      document.body.classList.toggle('right-collapsed', Boolean(rightCollapsed));
      $('right-reopen-btn')?.classList.toggle('hidden', !rightCollapsed);
    }

    function setRightCollapsed(next) {
      rightCollapsed = Boolean(next);
      try { localStorage.setItem(RIGHT_COLLAPSED_KEY, rightCollapsed ? '1' : '0'); } catch {}
      applyRightLayout();
    }

    function bindRightResizer() {
      const handle = $('right-resizer');
      if (!handle) return;
      let dragging = false;
      let startX = 0;
      let startW = rightWidth;

      handle.addEventListener('mousedown', (ev) => {
        if (ev.button !== 0) return;
        ev.preventDefault();
        dragging = true;
        startX = ev.clientX;
        startW = rightWidth;
        document.body.classList.add('is-resizing-right');
      });
      document.addEventListener('mousemove', (ev) => {
        if (!dragging) return;
        rightWidth = clampRightWidth(startW + (startX - ev.clientX));
        applyRightLayout();
      });
      document.addEventListener('mouseup', () => {
        if (!dragging) return;
        dragging = false;
        document.body.classList.remove('is-resizing-right');
        try { localStorage.setItem(RIGHT_WIDTH_KEY, String(rightWidth)); } catch {}
      });
      handle.addEventListener('dblclick', () => {
        rightWidth = DEFAULT_RIGHT_WIDTH;
        try { localStorage.setItem(RIGHT_WIDTH_KEY, String(rightWidth)); } catch {}
        applyRightLayout();
        showToast('已恢复默认右侧试跑舞台宽度');
      });
    }

    const getStepMeta = () => (draftState ? shellImpl.buildStepMeta(draftState.card, loadedXray) : {});
    const getOptionsByStep = () => (draftState ? shellImpl.mapOptionsToSteps(draftState.card, draftState.view_inputs) : new Map());
    const getSelectedStep = () => {
      const id = canvas.getSelectedId();
      if (!draftState?.card?.steps?.length) return null;
      return draftState.card.steps.find((s) => s.id === id) || draftState.card.steps[0];
    };
    const getActiveDriver = () => agentDrivers.find((d) => d.manifest?.id === activeDriverId) || agentDrivers[0] || null;
    const getActiveCheckpoint = () => {
      if (!checkpointsList.length) return null;
      const convId = getRootConversationId(activeSession);
      const cpId = activeCheckpointId || (convId ? activeCheckpointByConv[convId] : null);
      if (cpId) {
        const hit = checkpointsList.find((c) => c.checkpoint_id === cpId);
        if (hit) return hit;
      }
      const sameConv = convId ? checkpointsList.filter((c) => c.conversation_id === convId) : [];
      if (sameConv.length) {
        return sameConv.slice().sort((a, b) => Number(b.seq || 0) - Number(a.seq || 0))[0];
      }
      return null;
    };
    const getActiveBranchName = () => {
      const cp = getActiveCheckpoint();
      if (cp) return cp.is_baseline ? '初始底稿' : (cp.title || `#${cp.seq}`);
      const br = branchStore?.branches?.find((b) => b.id === branchStore.activeBranchId);
      return br?.name || 'main';
    };

    function applyCheckpointsPayload(res) {
      if (!res || typeof res !== 'object') return;
      if (Array.isArray(res.checkpoints)) {
        checkpointsList = res.checkpoints;
      } else if (res.checkpoint?.checkpoint_id) {
        const idx = checkpointsList.findIndex((c) => c.checkpoint_id === res.checkpoint.checkpoint_id);
        if (idx >= 0) checkpointsList[idx] = res.checkpoint;
        else checkpointsList.push(res.checkpoint);
      }
      if (res.active_by_conversation && typeof res.active_by_conversation === 'object') {
        activeCheckpointByConv = { ...activeCheckpointByConv, ...res.active_by_conversation };
      }
      if (res.active_checkpoint_id) {
        activeCheckpointId = res.active_checkpoint_id;
        const hit = checkpointsList.find((c) => c.checkpoint_id === res.active_checkpoint_id);
        if (hit?.conversation_id) {
          activeCheckpointByConv[hit.conversation_id] = hit.checkpoint_id;
        }
      } else if (res.checkpoint?.checkpoint_id) {
        activeCheckpointId = res.checkpoint.checkpoint_id;
        if (res.checkpoint.conversation_id) {
          activeCheckpointByConv[res.checkpoint.conversation_id] = res.checkpoint.checkpoint_id;
        }
      }
      updateBranchButton();
    }

    async function loadCardCheckpointsFromHost(cardId) {
      if (!transport.connected || !cardId) return;
      try {
        const res = await transport.invoke({ op: 'agent_checkpoint_list', card_id: cardId });
        if (res?.ok) {
          checkpointsList = Array.isArray(res.checkpoints) ? res.checkpoints : [];
          activeCheckpointByConv = (res.active_by_conversation && typeof res.active_by_conversation === 'object')
            ? { ...res.active_by_conversation }
            : {};
          activeCheckpointId = res.active_checkpoint_id || null;
          updateBranchButton();
        }
      } catch {}
    }

    async function saveCheckpointToHost({ kind = 'edit', title = '流程状态快照', detail = '', sessionId = null } = {}) {
      if (!transport.connected || !draftState?.card?.id) return null;
      try {
        const res = await transport.invoke({
          op: 'agent_checkpoint_save',
          session_id: sessionId || activeSession?.session_id || '',
          kind,
          title,
          detail,
          draft_snapshot: draftState,
          preset_snapshot: activePreset,
          latest_trial_id: lastSeenTrialId || '',
          ...cardContextParams()
        });
        if (res?.ok) {
          applyCheckpointsPayload(res);
          renderAgentPane();
          return res.checkpoint || null;
        }
      } catch {}
      return null;
    }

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

    function ensureBranchSeqNumbers(store) {
      if (!store || !Array.isArray(store.branches)) return false;
      let changed = false;
      let maxSeq = 0;
      store.branches.forEach((b) => {
        if (b && typeof b.seq === 'number' && Number.isFinite(b.seq) && b.seq > maxSeq) {
          maxSeq = b.seq;
        }
      });
      store.branches.forEach((b) => {
        if (!b) return;
        if (b.isMain) {
          if (b.seq !== 0) { b.seq = 0; changed = true; }
        } else if (typeof b.seq !== 'number' || !Number.isFinite(b.seq) || b.seq <= 0) {
          maxSeq += 1;
          b.seq = maxSeq;
          changed = true;
        }
      });
      return changed;
    }

    function nextBranchSeqNumber(store) {
      ensureBranchSeqNumbers(store);
      let maxSeq = 0;
      for (const b of store?.branches || []) {
        if (b && typeof b.seq === 'number' && b.seq > maxSeq) maxSeq = b.seq;
      }
      return maxSeq + 1;
    }

    function cloneBranchMessagesCache(msgs) {
      const arr = Array.isArray(msgs) ? msgs : [];
      return arr.slice(-60).map((m) => ({
        id: m.id,
        epoch: m.epoch,
        time: m.time,
        role: m.role,
        sender: m.sender,
        driver_id: m.driver_id,
        text: m.text,
        thinking: m.thinking,
        tool_name: m.tool_name,
        tool_status: m.tool_status,
        step_id: m.step_id || m.stepId || null,
        trial_id: m.trial_id || m.trialId || null,
        cls: m.cls || '',
        isBranchMilestone: Boolean(m.isBranchMilestone),
        branchId: m.branchId || null,
        attachments: Array.isArray(m.attachments) ? m.attachments : [],
        rich_card: m.rich_card || null,
        rollback_ref: m.rollback_ref || m.rollbackRef || null
      }));
    }

    function sliceLocalMessagesByCutoff(msgs, cutoffId) {
      const arr = Array.isArray(msgs) ? msgs : [];
      if (!cutoffId) return arr.slice();
      if (cutoffId === '__empty__') {
        const leading = [];
        for (const m of arr) {
          if (m.role === 'system' && !m.isBranchMilestone) leading.push(m);
          else break;
        }
        return leading;
      }
      const idx = arr.findIndex((m) => m.id === cutoffId);
      if (idx >= 0) return arr.slice(0, idx + 1);
      return arr.slice();
    }

    function countMeaningfulMessages(msgs) {
      return (Array.isArray(msgs) ? msgs : []).filter((m) => m && !m.isBranchMilestone).length;
    }

    function persistBranchStore() {
      const cid = draftState?.card?.id || loadedInspect?.card?.id;
      if (!cid || !branchStore) return;
      ensureBranchSeqNumbers(branchStore);
      const mainBr = (branchStore.branches || []).find((b) => b.isMain);
      const nonMain = (branchStore.branches || []).filter((b) => !b.isMain).slice(-14);
      const kept = mainBr ? [mainBr, ...nonMain] : nonMain.slice(-15);
      try {
        const trimmed = {
          ...branchStore,
          branches: kept.map((b) => ({
            ...b,
            commits: (b.commits || []).slice(0, 6),
            cachedMessages: Array.isArray(b.cachedMessages) ? b.cachedMessages.slice(-40) : undefined
          }))
        };
        localStorage.setItem(`${BRANCH_STORE_PREFIX}${cid}`, JSON.stringify(trimmed));
      } catch {
        // 容量受限时回退仅保存元数据与检查点 ID（保留内存中的 cachedMessages）
        try {
          const lean = {
            ...branchStore,
            branches: kept.map((b) => ({
              ...b,
              commits: (b.commits || []).slice(0, 4),
              cachedMessages: undefined
            }))
          };
          localStorage.setItem(`${BRANCH_STORE_PREFIX}${cid}`, JSON.stringify(lean));
        } catch {}
      }
    }

    function restoreBranchStore(cardId, fallbackDraft) {
      if (cardId) {
        try {
          const raw = JSON.parse(localStorage.getItem(`${BRANCH_STORE_PREFIX}${cardId}`) || 'null');
          if (raw && Array.isArray(raw.branches) && raw.branches.length && raw.branches[0]?.commits?.length) {
            return raw;
          }
        } catch {}
      }
      return shellImpl.initBranchStore(fallbackDraft, '初始底稿', shortTime());
    }

    function updateBranchButton() {
      const cp = getActiveCheckpoint();
      const br = branchStore?.branches?.find((b) => b.id === branchStore.activeBranchId) || branchStore?.branches?.[0];
      const txtEl = $('branch-btn-text');
      const verEl = $('branch-btn-ver');
      const btnEl = $('btn-branches');
      if (cp) {
        const lbl = cp.is_baseline ? '初始底稿' : (cp.title || `#${cp.seq}`);
        if (txtEl) txtEl.textContent = lbl;
        if (verEl) verEl.textContent = `#${cp.seq}`;
        if (btnEl) {
          btnEl.classList.toggle('on-ai-branch', !cp.is_baseline);
          btnEl.title = `当前时间点：#${cp.seq} · ${lbl}（含完整对话与卡带快照）`;
        }
      } else if (br) {
        if (txtEl) txtEl.textContent = br.name;
        if (verEl) verEl.textContent = br.isMain ? (branchStore.activeCommitId || 'v1') : `${br.name} · ${branchStore.activeCommitId || 'v1'}`;
        if (btnEl) {
          btnEl.classList.toggle('on-ai-branch', !br.isMain);
          btnEl.title = `当前分支：${br.name} (${branchStore.activeCommitId || 'v1'}) · 点击查看历史快照与回滚`;
        }
      }
      updateAgentContextSubtitle();
    }

    const READONLY_MCP_TOOLS = new Set([
      'cf_desk_overview',
      'cf_step_xray',
      'cf_slot_read',
      'cf_trial_read',
      'cf_trial_list',
      'cf_trial_feedback',
      'tools/list',
      'initialize'
    ]);

    function lastServerMessageId(msgs) {
      const arr = Array.isArray(msgs) ? msgs : [];
      for (let i = arr.length - 1; i >= 0; i -= 1) {
        const id = String(arr[i]?.id || '');
        if (id.startsWith('msg_')) return id;
      }
      return '__empty__';
    }

    function lastUserMessageSnippet(msgs) {
      const arr = Array.isArray(msgs) ? msgs : [];
      for (let i = arr.length - 1; i >= 0; i -= 1) {
        const m = arr[i];
        if (!m || m.role !== 'user') continue;
        let txt = String(m.text || '').trim();
        if (!txt) continue;
        if (txt.startsWith('[🎯') && txt.includes('\n')) {
          txt = txt.slice(txt.indexOf('\n') + 1).trim() || txt;
        }
        const single = txt.replace(/\s+/g, ' ').trim();
        if (single) return single.length > 96 ? `${single.slice(0, 95)}…` : single;
      }
      return '';
    }

    function getRootConversationId(sess) {
      return sess?.root_conversation_id || sess?.session_id || null;
    }

    function upsertSessionInList(sess) {
      if (!sess?.session_id) return;
      const idx = sessionsList.findIndex((s) => s.session_id === sess.session_id);
      if (idx >= 0) sessionsList[idx] = { ...sessionsList[idx], ...sess };
      else sessionsList.unshift(sess);
      sessionsList.sort((a, b) => (Number(b.updated_at_epoch || 0) - Number(a.updated_at_epoch || 0)));
    }

    function replaceStepIdsWithLabels(rawText, stepMeta) {
      let out = String(rawText || '').trim();
      if (!out || !stepMeta) return out;
      const entries = Object.entries(stepMeta).sort((a, b) => b[0].length - a[0].length);
      for (const [sid, meta] of entries) {
        const title = meta?.title;
        if (!sid || !title || title === sid) continue;
        const re = new RegExp(`\\b${sid.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&')}\\b`, 'g');
        out = out.replace(re, `「${title}」`);
      }
      return out;
    }

    function formatMsShort(ms) {
      const n = Number(ms);
      if (!Number.isFinite(n) || n <= 0) return '';
      if (n < 1000) return `${Math.round(n)}ms`;
      return `${(n / 1000).toFixed(1)}s`;
    }

    function humanizeMcpBridgeAction(toolName, rawSummary, stepMeta, fallbackStepId) {
      const tool = String(toolName || '').trim();
      const summary = String(rawSummary || '').trim();
      if (READONLY_MCP_TOOLS.has(tool)) {
        return { skipBranch: true, branchName: '', title: summary || '读取流程信息', detail: summary };
      }

      if (tool === 'cf_step_trial') {
        const m = summary.match(/(?:真实试跑|试跑)\s*([a-zA-Z0-9_-]+)/);
        const stepId = m?.[1] || fallbackStepId || '';
        const stepTitle = (stepId && stepMeta?.[stepId]?.title) ? stepMeta[stepId].title : (stepId || '当前步骤');
        const trialMatch = summary.match(/(trial-\d+)/i);
        const msMatch = summary.match(/(\d+)\s*ms/i);
        const imgMatch = summary.match(/(\d+)\s*张预览/);
        const failed = /失败|报错|错误|error|fail/i.test(summary);
        const branchName = failed
          ? `试跑「${stepTitle}」报错`
          : (imgMatch ? `试跑「${stepTitle}」产出 ${imgMatch[1]} 张预览` : `试跑「${stepTitle}」通过`);
        const detailBits = [
          trialMatch?.[1] || '',
          msMatch ? `耗时 ${formatMsShort(msMatch[1])}` : '',
          imgMatch ? `${imgMatch[1]} 张预览图` : '',
          failed ? '需根据日志排查修复' : '真实运行校验通过'
        ].filter(Boolean);
        return {
          skipBranch: false,
          branchName: branchName.slice(0, 26),
          title: branchName,
          detail: detailBits.join(' · ') || replaceStepIdsWithLabels(summary, stepMeta)
        };
      }

      if (tool === 'cf_slot_upsert') {
        const clean = replaceStepIdsWithLabels(summary.replace(/^写入插槽\s*/i, ''), stepMeta);
        const isDef = /设为默认/.test(summary);
        const slotBit = clean.split(/\s+/)[0] || '';
        const branchName = isDef
          ? `更新插槽并设为默认`
          : (slotBit ? `更新插槽 ${slotBit}`.slice(0, 24) : '更新有界插槽配置');
        return {
          skipBranch: false,
          branchName,
          title: branchName,
          detail: clean || '已写入新的有界插槽配置'
        };
      }

      if (tool === 'cf_draft_update') {
        const clean = replaceStepIdsWithLabels(summary, stepMeta);
        let branchName = '调整流程与参数配置';
        if (/预设|preset/i.test(clean)) branchName = '更新场景预设策略';
        else if (/新增步骤|添加步骤/.test(clean)) branchName = '新增流程步骤';
        else if (/公开|锁定/.test(clean)) branchName = '调整参数公开边界';
        else if (clean && clean.length <= 24) branchName = clean;
        return {
          skipBranch: false,
          branchName: branchName.slice(0, 24),
          title: branchName,
          detail: clean || '更新了当前卡带流程与参数草稿'
        };
      }

      if (tool === 'cf_trial_promote') {
        const clean = replaceStepIdsWithLabels(summary, stepMeta);
        return {
          skipBranch: false,
          branchName: '锁定试跑版本为正式结果',
          title: '锁定试跑版本为正式结果',
          detail: clean || '已将本次试跑结果升格为正式默认版本'
        };
      }

      if (tool === 'cf_validate_and_export') {
        const clean = replaceStepIdsWithLabels(summary, stepMeta);
        return {
          skipBranch: false,
          branchName: '校验并导出卡带包',
          title: '校验并导出卡带包',
          detail: clean || '完成卡带契约校验与导出'
        };
      }

      const stripped = replaceStepIdsWithLabels(
        summary.replace(/^cf_[a-z0-9_]+\s*[:：]?\s*/i, '').trim(),
        stepMeta
      );
      const fallbackName = stripped ? stripped.slice(0, 24) : '更新流程配置';
      return {
        skipBranch: false,
        branchName: fallbackName,
        title: stripped || fallbackName,
        detail: stripped || '更新了流程或参数配置'
      };
    }

    function sanitizeBranchStoreLabels(store, stepMeta) {
      if (!store || !Array.isArray(store.branches)) return false;
      let changed = false;
      const cleaned = [];
      for (const b of store.branches) {
        if (!b) continue;
        if (b.isMain) {
          if (!b.changeDetail && b.commits?.[0]?.changes?.length) {
            b.changeDetail = b.commits[0].changes.join(' · ');
            changed = true;
          }
          cleaned.push(b);
          continue;
        }
        const latest = b.commits?.[0] || null;
        const rawCombined = `${b.name || ''} ${latest?.title || ''}`;
        const mcpMatch = (latest?.title || b.name || '').match(/(cf_[a-z0-9_]+)\s*[:：]?\s*(.*)/i);
        if (mcpMatch) {
          const info = humanizeMcpBridgeAction(mcpMatch[1], mcpMatch[2] || latest?.title || '', stepMeta, null);
          if (info.skipBranch && b.id !== store.activeBranchId) {
            changed = true;
            continue;
          }
          b.name = info.skipBranch ? '查看流程状态' : info.branchName;
          b.changeDetail = info.detail;
          if (latest) {
            latest.title = info.title || b.name;
            latest.detail = info.detail;
          }
          changed = true;
        } else if (/^变动\s*\d+\s*·\s*/.test(b.name || '') && latest?.title) {
          const cleanTitle = replaceStepIdsWithLabels(
            String(latest.title).replace(/^cf_[a-z0-9_]+\s*[:：]?\s*/i, '').trim(),
            stepMeta
          );
          if (cleanTitle) {
            b.name = cleanTitle.slice(0, 24);
            b.changeDetail = b.changeDetail || (latest.changes || []).join(' · ') || cleanTitle;
            changed = true;
          }
        } else if (/cf_[a-z0-9_]+/i.test(rawCombined)) {
          const stripped = replaceStepIdsWithLabels(rawCombined.replace(/cf_[a-z0-9_]+\s*[:：]?\s*/gi, '').trim(), stepMeta);
          b.name = (stripped || '流程改动').slice(0, 24);
          if (latest) latest.title = stripped || b.name;
          changed = true;
        }
        cleaned.push(b);
      }
      if (cleaned.length !== store.branches.length) {
        store.branches = cleaned;
        changed = true;
      }
      return changed;
    }

    function updateActiveBranchCutoff(msgId, userText) {
      if (!branchStore || !activeSession) return;
      const curBr = branchStore.branches?.find((b) => b.id === branchStore.activeBranchId) || branchStore.branches?.[0];
      if (!curBr) return;
      curBr.sessionId = activeSession.session_id;
      curBr.sourceSessionId = curBr.sourceSessionId || activeSession.session_id;
      curBr.conversationRootId = getRootConversationId(activeSession) || curBr.conversationRootId;
      if (msgId) curBr.cutoffMessageId = msgId;
      if (userText) curBr.lastUserText = userText;
      curBr.cachedMessages = cloneBranchMessagesCache(chatMessages);
      curBr.messageCount = countMeaningfulMessages(chatMessages);
      if (curBr.commits?.[0]) {
        curBr.commits[0].sessionId = activeSession.session_id;
        if (msgId) curBr.commits[0].cutoffMessageId = msgId;
        if (userText) curBr.commits[0].lastUserText = userText;
      }
      persistBranchStore();
    }

    function recordAutoSnapshot(actor, actorKind, title, changes, forkName, detailText) {
      if (!branchStore || !draftState) return null;
      const now = Date.now();
      ensureBranchSeqNumbers(branchStore);
      const stepMeta = getStepMeta();
      const cleanTitle = replaceStepIdsWithLabels(
        String(title || '流程变动').replace(/^cf_[a-z0-9_]+\s*[:：]?\s*/i, '').trim(),
        stepMeta
      ) || '流程变动';
      const cleanDetail = replaceStepIdsWithLabels(
        String(detailText || (Array.isArray(changes) ? changes.join(' · ') : '') || cleanTitle).trim(),
        stepMeta
      );
      let effectiveFork = forkName || null;
      const curBr = branchStore.branches.find((b) => b.id === branchStore.activeBranchId) || branchStore.branches[0];
      // 确保分叉前“来源分支”已经锁住了当前 AI 对话的检查点与消息缓存，这样切回原分支时聊天内容立刻还原到这里！
      if (curBr) {
        if (activeSession) {
          curBr.sessionId = curBr.sessionId || activeSession.session_id;
          curBr.sourceSessionId = curBr.sourceSessionId || activeSession.session_id;
          curBr.conversationRootId = curBr.conversationRootId || getRootConversationId(activeSession);
        }
        if (!curBr.cutoffMessageId) {
          curBr.cutoffMessageId = lastServerMessageId(chatMessages);
        }
        if (!Array.isArray(curBr.cachedMessages) || !curBr.cachedMessages.length) {
          curBr.cachedMessages = cloneBranchMessagesCache(chatMessages);
          curBr.messageCount = countMeaningfulMessages(chatMessages);
        }
        if (curBr.commits?.[0] && !curBr.commits[0].cutoffMessageId) {
          curBr.commits[0].cutoffMessageId = curBr.cutoffMessageId;
        }
      }

      if (!effectiveFork && actorKind !== 'base') {
        const sameRapid = !curBr?.isMain && lastAutoBranchSig.title === cleanTitle && (now - lastAutoBranchSig.ts) < 12000;
        if (sameRapid && curBr?.commits?.length) {
          // 12 秒内对同一位置的连续微调合并到当前分支快照，避免刷屏
          curBr.commits[0].snapshot = JSON.parse(JSON.stringify(draftState));
          curBr.commits[0].presetSnapshot = activePreset ? JSON.parse(JSON.stringify(activePreset)) : null;
          curBr.commits[0].time = shortTime();
          curBr.commits[0].changes = Array.isArray(changes) ? changes : curBr.commits[0].changes;
          curBr.commits[0].detail = cleanDetail;
          curBr.changeDetail = cleanDetail;
          curBr.cachedMessages = cloneBranchMessagesCache(chatMessages);
          curBr.messageCount = countMeaningfulMessages(chatMessages);
          lastAutoBranchSig = { title: cleanTitle, ts: now };
          persistBranchStore();
          renderAgentPane();
          return { branch: curBr, commitId: curBr.commits[0].id, prevBranchId: curBr.id, prevCommitId: curBr.commits[0].id, forked: false };
        }
        const shortLbl = cleanTitle.replace(/^[🎨⚙✦⑂＋+]+\s*/, '').slice(0, 24);
        effectiveFork = shortLbl || `流程变动 ${nextBranchSeqNumber(branchStore)}`;
      }
      const nextSeq = nextBranchSeqNumber(branchStore);
      const res = shellImpl.recordBranchCommit(branchStore, draftState, {
        actor, actorKind, title: cleanTitle, changes, forkBranchName: effectiveFork, timeStr: shortTime()
      });
      if (res?.branch) {
        const curCutoff = lastServerMessageId(chatMessages);
        const curUserTxt = activeSession?.last_user_message || lastUserMessageSnippet(chatMessages) || '';
        res.branch.seq = res.branch.isMain ? 0 : nextSeq;
        res.branch.presetId = activePresetId || null;
        res.branch.changeDetail = cleanDetail;
        res.branch.actorKind = actorKind;
        res.branch.dedicatedSession = false;
        if (activeSession?.session_id) {
          res.branch.sessionId = activeSession.session_id;
          res.branch.sourceSessionId = activeSession.session_id;
          res.branch.conversationRootId = getRootConversationId(activeSession);
        }
        res.branch.cutoffMessageId = curCutoff;
        res.branch.lastUserText = curUserTxt;
        const cleanMsgs = chatMessages.filter((m) => m && !m.isBranchMilestone);
        res.branch.cachedMessages = cloneBranchMessagesCache(cleanMsgs);
        res.branch.messageCount = countMeaningfulMessages(cleanMsgs);
        if (res.branch.commits?.[0]) {
          res.branch.commits[0].presetSnapshot = activePreset ? JSON.parse(JSON.stringify(activePreset)) : null;
          res.branch.commits[0].detail = cleanDetail;
          res.branch.commits[0].sessionId = activeSession?.session_id || null;
          res.branch.commits[0].cutoffMessageId = curCutoff;
          res.branch.commits[0].lastUserText = curUserTxt;
        }
      }
      lastAutoBranchSig = { title: cleanTitle, ts: now };
      persistBranchStore();
      updateBranchButton();
      renderAgentPane();
      if (transport.connected && activeSession && actorKind !== 'base' && !turnInFlight) {
        void saveCheckpointToHost({ kind: 'edit', title: cleanTitle, detail: cleanDetail });
      }
      return res;
    }

    function syncPermissionButton() {
      const btn = $('agent-perm-btn');
      if (!btn) return;
      const isDev = permissionProfile === 'card_dev';
      btn.textContent = isDev ? '🛠 权限：开发档（读写卡带）' : '🔒 权限：安全微调档';
      btn.classList.toggle('is-dev', isDev);
      btn.classList.toggle('is-safe', !isDev);
      btn.title = isDev
        ? '当前为「卡带开发档」：允许读写当前卡带目录并试跑，禁碰平台底座（点击切换安全微调档）'
        : '当前为「安全微调档」：仅开放 author-mcp 改插槽与边界（点击切换卡带开发档）';
    }

    function syncSendButton() {
      const btn = $('chat-send');
      if (!btn) return;
      if (liveTurn) {
        btn.textContent = '■ 停止';
        btn.classList.add('is-stop');
      } else {
        btn.textContent = '发送 ↵';
        btn.classList.remove('is-stop');
      }
    }

    function renderAgentPane() {
      stewardPort.renderDriverSelect($('agent-driver-select'), agentDrivers, activeDriverId);
      stewardPort.renderSdkMetaBar(
        null,
        $('agent-model-select'),
        $('agent-usage-btn'),
        { sessionMeta, activeDriver: getActiveDriver() }
      );
      syncPermissionButton();
      syncSendButton();

      const showCli = agentViewMode === 'cli';
      $('chat-scroll')?.classList.toggle('hidden', showCli);
      $('cli-view-pane')?.classList.toggle('hidden', !showCli);
      for (const b of $('agent-view-tabs')?.querySelectorAll('button[data-view]') || []) {
        b.classList.toggle('active', b.dataset.view === agentViewMode);
      }

      const sessionBarPayload = {
        session: activeSession,
        sessionsList,
        branchStore,
        checkpointsList,
        activeCheckpointId,
        activeCheckpointByConv,
        chatMessages,
        activeDriver: getActiveDriver(),
        pendingTurn: Boolean(liveTurn),
        restoringState: checkpointRestoring,
        sessionsCount: sessionsList.length,
        menuOpen: branchMenuOpen,
        pendingDeleteSessionId
      };
      stewardPort.renderSessionBar(
        $('agent-session-bar'),
        $('agent-disconnect-banner'),
        sessionBarPayload,
        agentCallbacks
      );
      if (agentFullscreen) {
        stewardPort.renderFullscreenHistoryRail?.($('agent-fs-rail'), sessionBarPayload, agentCallbacks);
      }
      stewardPort.renderRestoreOverlay?.($('chat-restore-overlay'), $('chat-scroll'), checkpointRestoring);

      if (showCli) {
        stewardPort.renderCliPanel(
          $('cli-view-pane'),
          { activeDriver: getActiveDriver(), session: activeSession, terminalSpec },
          agentCallbacks
        );
      } else {
        const shouldForceBottom = pendingChatScrollBottom;
        pendingChatScrollBottom = false;
        stewardPort.renderAgentTimeline(
          $('chat-scroll'),
          {
            messages: chatMessages,
            liveTurn,
            pendingPermissions,
            localMediaCache,
            branchStore,
            checkpointsList,
            activeCheckpointId,
            session: activeSession,
            forceScrollBottom: shouldForceBottom
          },
          agentCallbacks
        );
      }

      stewardPort.renderAttachmentsSlot(
        $('attach-composer-slot'),
        { attachments: pendingAttachments, annotationIds: pendingAnnotationIds },
        {
          onRemoveAttachment: (idx) => { pendingAttachments.splice(idx, 1); renderAgentPane(); },
          onRemoveAnnotation: (aid) => { pendingAnnotationIds = pendingAnnotationIds.filter((x) => x !== aid); renderAgentPane(); }
        }
      );
    }

    function addLocalSystemMessage({ sender, text, cls, stepId, trialId, rollbackRef }) {
      chatMessages.push({
        id: `m-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
        role: 'system',
        sender: sender || 'CF 宿主',
        driver_id: activeDriverId,
        text,
        cls: cls || '',
        time: shortTime(),
        step_id: stepId || null,
        trial_id: trialId || null,
        rollback_ref: rollbackRef || null
      });
      if (chatMessages.length > 100) chatMessages.shift();
      renderAgentPane();
    }

    function rollbackToCommit(branchId, commitId, opts = {}) {
      const br = branchStore?.branches?.find((b) => b.id === branchId);
      const cm = br?.commits?.find((c) => c.id === commitId) || br?.commits?.[0];
      if (!br || !cm?.snapshot) return;
      draftState = JSON.parse(JSON.stringify(cm.snapshot));
      if (cm.presetSnapshot) {
        activePreset = JSON.parse(JSON.stringify(cm.presetSnapshot));
        activePresetId = activePreset.id || activePresetId;
        presetDirty = true;
      }
      branchStore.activeBranchId = br.id;
      branchStore.activeCommitId = cm.id;
      viewingBranchId = br.id;
      persistBranchStore();
      updateBranchButton();
      markDirty();
      refreshAll({ keepPositions: true });
      renderAgentPane();
      if (!opts?.silent) showToast(`已切换到 ${br.name}`);
    }

    function cardContextParams() {
      return {
        card_id: draftState?.card?.id || loadedInspect?.card?.id || '',
        card: draftState?.card || loadedInspect?.card || null,
        active_step_id: getSelectedStep()?.id || '',
        branch_name: getActiveBranchName()
      };
    }

    async function loadDriversFromHost() {
      if (!transport.connected) return;
      try {
        const res = await transport.invoke({ op: 'agent_drivers_list' });
        if (res?.ok && Array.isArray(res.drivers)) {
          agentDrivers = res.drivers;
          if (!activeSession && res.recommended_driver_id) {
            activeDriverId = res.recommended_driver_id;
          }
          renderAgentPane();
          void refreshSlashCommands();
          if (activeModal === 'settings') renderActiveModal();
        }
      } catch {}
    }

    async function autoResumeSessionSilently(sessionId) {
      if (!transport.connected || !sessionId || !draftState) return;
      if (activeSession && activeSession.session_id === sessionId) {
        activeSession = { ...activeSession, status: 'starting', last_error: null };
        renderAgentPane();
      }
      try {
        const res = await transport.invoke({
          op: 'agent_session_resume',
          session_id: sessionId,
          silent: true,
          ...cardContextParams()
        });
        if (!activeSession || activeSession.session_id !== sessionId) return;
        if (res?.ok && res.session && res.session.session_id) {
          activeSession = res.session;
          if (Array.isArray(res.messages) && res.messages.length) {
            chatMessages = res.messages;
          }
          terminalSpec = res.terminal_spec || terminalSpec;
          if (res.session_meta) sessionMeta = res.session_meta;
          sessionsList = sessionsList
            .filter((s) => s && s.session_id)
            .map((s) => (s.session_id === sessionId ? res.session : s));
          renderAgentPane();
          void refreshSlashCommands();
        } else {
          // 静默兜底：保持历史可读，用户下次发消息时自动重新拉起，不弹干扰提示条
          activeSession = { ...activeSession, status: 'stopped', last_error: null };
          renderAgentPane();
        }
      } catch {
        if (activeSession && activeSession.session_id === sessionId) {
          activeSession = { ...activeSession, status: 'stopped', last_error: null };
          renderAgentPane();
        }
      }
    }

    async function loadCardSessionsFromHost(cardId) {
      if (!transport.connected || !cardId) return;
      try {
        const res = await transport.invoke({ op: 'agent_session_list', card_id: cardId });
        if (!res?.ok) return;
        sessionsList = (res.sessions || []).filter((s) => s && s.session_id);
        const found = sessionsList.find((s) => s.session_id === res.active_session_id) || sessionsList[0] || null;
        activeSession = found;
        if (found) {
          activeDriverId = found.driver_id || activeDriverId;
          permissionProfile = found.permission_profile || permissionProfile;
          chatMessages = Array.isArray(res.messages) ? res.messages.filter((m) => m && !m.isBranchMilestone) : [];
        } else {
          chatMessages = [];
        }
        // 拉取该卡带在后端存盘的 100% 完整时间点检查点账本（含自动补齐旧会话的逐轮检查点）
        await loadCardCheckpointsFromHost(cardId);
        if (branchStore && Array.isArray(branchStore.branches)) {
          let dirtyStore = sanitizeBranchStoreLabels(branchStore, getStepMeta());
          if (ensureBranchSeqNumbers(branchStore)) dirtyStore = true;
          if (dirtyStore) {
            persistBranchStore();
            updateBranchButton();
          }
        }
        terminalSpec = null;
        renderAgentPane();
        void refreshSlashCommands();
        // 编译/重启后无需弹窗或提醒，后台静默自动续接上次会话
        if (found && (found.status === 'disconnected' || found.status === 'stopped')) {
          void autoResumeSessionSilently(found.session_id);
        }
      } catch {}
    }

    async function refreshSlashCommands() {
      if (!transport.connected) return;
      try {
        const res = await transport.invoke({
          op: 'agent_commands_list',
          driver_id: activeDriverId,
          session_id: activeSession?.session_id || ''
        });
        if (res?.ok) {
          slashCommandsCache = {
            host: res.host_commands || [],
            agent: res.agent_commands || []
          };
          if (res.session_meta) sessionMeta = res.session_meta;
          stewardPort.renderSdkMetaBar(
            null,
            $('agent-model-select'),
            $('agent-usage-btn'),
            { sessionMeta, activeDriver: getActiveDriver() }
          );
        }
      } catch {}
    }

    function closeSlashPalette() {
      slashPaletteItems = [];
      slashSelectedIdx = 0;
      stewardPort.renderSlashPalette($('slash-palette'), { items: [], selectedIdx: 0 }, () => {});
    }

    function updateSlashPaletteFromInput(forceOpen = false) {
      const val = ($('chat-input')?.value || '');
      const trimmed = val.trimStart();
      if (!forceOpen && !trimmed.startsWith('/')) {
        closeSlashPalette();
        return;
      }
      if (!forceOpen && /\s/.test(trimmed)) {
        closeSlashPalette();
        return;
      }
      const query = trimmed.startsWith('/') ? trimmed.slice(1).toLowerCase() : '';
      const combined = [...(slashCommandsCache.host || []), ...(slashCommandsCache.agent || [])];
      const filtered = combined.filter((c) => {
        if (!c?.name) return false;
        if (!query) return true;
        return c.name.toLowerCase().includes(query) || String(c.description || '').toLowerCase().includes(query);
      });
      slashPaletteItems = filtered;
      if (slashSelectedIdx >= filtered.length) slashSelectedIdx = 0;
      stewardPort.renderSlashPalette($('slash-palette'), { items: filtered, selectedIdx: slashSelectedIdx }, (item) => {
        pickSlashCommand(item);
      });
    }

    function pickSlashCommand(item) {
      closeSlashPalette();
      if (!item?.name) return;
      const inp = $('chat-input');
      if (item.scope === 'host' && !item.takes_arg) {
        if (inp) {
          inp.value = '';
          autoResizeChatInput();
        }
        void runSlashCommand(`/${item.name}`);
      } else {
        if (inp) {
          inp.value = `/${item.name} `;
          autoResizeChatInput();
          inp.focus();
        }
      }
    }

    async function runSlashCommand(rawCmd) {
      const cmdText = String(rawCmd || '').trim();
      if (!cmdText.startsWith('/')) return false;
      closeSlashPalette();
      agentViewMode = 'agent';
      if (!transport.connected || !draftState) {
        addLocalSystemMessage({ sender: '指令提示', text: '请先连接 Tauri 作者宿主并加载卡带后再执行 `/` 命令。' });
        return true;
      }
      try {
        const res = await transport.invoke({
          op: 'agent_slash_exec',
          driver_id: activeDriverId,
          session_id: activeSession?.session_id || '',
          command: cmdText,
          spawn_window: true,
          ...cardContextParams()
        });
        if (!res?.ok) {
          addLocalSystemMessage({ sender: '指令提示', text: `⚠ ${res?.error?.message || '命令执行失败'}` });
          return true;
        }
        if (res.forward_to_agent) {
          return false; // 交给 Agent 原生会话执行（如 /plan /compact /goal /boost）
        }
        if (res.session_replaced) {
          const payload = res.started || res.attached;
          if (payload?.session) {
            activeSession = payload.session;
            chatMessages = payload.messages || [];
            terminalSpec = payload.terminal_spec || null;
            if (payload.session_meta) sessionMeta = payload.session_meta;
            await refreshSlashCommands();
            renderAgentPane();
            showToast(res.command === 'resume' ? '✓ 已接管并续接原生会话' : '✓ 已开启全新代理会话');
          }
          return true;
        }
        if (res.session_meta) sessionMeta = res.session_meta;
        if (res.session_action === 'stopped' && activeSession) {
          activeSession.status = 'stopped';
        }
        if (res.message) {
          chatMessages.push(res.message);
        }
        renderAgentPane();
        return true;
      } catch (err) {
        addLocalSystemMessage({ sender: '指令提示', text: `⚠ 命令执行异常：${err?.message || err?.code || '请求失败'}` });
        return true;
      }
    }

    async function ensureSessionStarted() {
      if (activeSession && activeSession.driver_id === activeDriverId) {
        if (activeSession.status === 'disconnected' || activeSession.status === 'error') {
          const resumed = await transport.invoke({
            op: 'agent_session_resume',
            session_id: activeSession.session_id,
            ...cardContextParams()
          });
          if (resumed?.ok) {
            activeSession = resumed.session;
            chatMessages = resumed.messages || chatMessages;
            terminalSpec = resumed.terminal_spec || terminalSpec;
            if (resumed.session_meta) sessionMeta = resumed.session_meta;
            renderAgentPane();
            void refreshSlashCommands();
            return activeSession;
          }
        }
        return activeSession;
      }
      const started = await transport.invoke({
        op: 'agent_session_start',
        driver_id: activeDriverId,
        permission_profile: permissionProfile,
        branch_id: getActiveBranchName(),
        ...cardContextParams()
      });
      if (!started?.ok) {
        throw new Error(started?.error?.message || '无法启动代理会话');
      }
      activeSession = started.session;
      sessionsList.unshift(started.session);
      chatMessages = started.messages || [];
      terminalSpec = started.terminal_spec || null;
      if (started.session_meta) sessionMeta = started.session_meta;
      applyCheckpointsPayload(started);
      renderAgentPane();
      void refreshSlashCommands();
      return activeSession;
    }

    const agentCallbacks = {
      onFocusStep: (sid) => canvas.select(sid),
      onFocusTrial: (tid, sid) => hydrateTrialById(tid, sid),
      onRollback: rollbackToCommit,
      onOpenDriversModal: () => { settingsTab = 'drivers'; openModal('settings'); },
      onRunSlash: (cmd) => { void runSlashCommand(cmd); },
      onPickSlashCommand: (item) => pickSlashCommand(item),
      async onResolveLocalMedia(paths) {
        if (!transport.connected || !Array.isArray(paths) || !paths.length) return;
        const fresh = paths.filter((p) => p && !localMediaCache.has(p) && !localMediaInFlight.has(p));
        if (!fresh.length) return;
        fresh.forEach((p) => localMediaInFlight.add(p));
        try {
          const res = await transport.invoke({
            op: 'author_resolve_local_media',
            card_id: draftState?.card?.id || '',
            paths: fresh
          });
          let changed = false;
          if (res?.ok && res.items && typeof res.items === 'object') {
            for (const [k, info] of Object.entries(res.items)) {
              localMediaCache.set(k, info);
              const norm = String(k).split('#')[0].split('?')[0];
              if (norm !== k) localMediaCache.set(norm, info);
              changed = true;
            }
          } else {
            fresh.forEach((p) => localMediaCache.set(p, { ok: false }));
          }
          if (changed) renderAgentPane();
        } catch {
          fresh.forEach((p) => localMediaCache.set(p, { ok: false }));
        } finally {
          fresh.forEach((p) => localMediaInFlight.delete(p));
        }
      },
      async onOpenLocalFile(rawPath, reveal = false) {
        if (!transport.connected || !rawPath) return;
        try {
          const res = await transport.invoke({
            op: 'author_open_local_file',
            card_id: draftState?.card?.id || '',
            path: rawPath,
            reveal: Boolean(reveal)
          });
          if (!res?.ok) {
            showToast(`无法打开文件：${res?.error?.message || '文件不存在或超出允许目录'}`);
          } else if (reveal) {
            showToast('已在文件资源管理器中定位该文件');
          }
        } catch (err) {
          showToast(`打开本地文件异常：${err?.message || '请求失败'}`);
        }
      },
      async onSetSessionConfig(kind, configId, value) {
        if (!transport.connected || !activeSession) {
          showToast('请先建立活跃 ACP 会话后再切换');
          return;
        }
        try {
          const res = await transport.invoke({
            op: 'agent_session_set_config',
            session_id: activeSession.session_id,
            kind,
            config_id: configId || '',
            value
          });
          if (res?.ok) {
            if (res.session_meta) sessionMeta = res.session_meta;
            renderAgentPane();
            showToast(`✓ 已实时切换 ${kind === 'model' ? '模型' : kind === 'mode' ? '模式' : (configId || '选项')} → ${value}`);
          } else {
            showToast(`切换失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`切换异常：${err?.message || '请求失败'}`);
        }
      },
      async onAttachNativeSession(driverId, nativeSessionId, title) {
        if (!transport.connected || !draftState || !nativeSessionId) return;
        showToast('正在接管并续接原生历史会话…');
        try {
          const res = await transport.invoke({
            op: 'agent_session_attach_native',
            driver_id: driverId || activeDriverId,
            native_session_id: nativeSessionId,
            permission_profile: permissionProfile,
            title: title || '',
            ...cardContextParams()
          });
          if (res?.ok) {
            activeSession = res.session;
            chatMessages = res.messages || [];
            terminalSpec = res.terminal_spec || null;
            if (res.session_meta) sessionMeta = res.session_meta;
            await refreshSlashCommands();
            renderAgentPane();
            showToast('✓ 已成功接管原生历史会话');
          } else {
            showToast(`接管失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`接管异常：${err?.message || '请求失败'}`);
        }
      },
      async onResumeSession(sessionId) {
        if (!transport.connected || !sessionId) return;
        await autoResumeSessionSilently(sessionId);
      },
      onToggleBranchMenu() {
        branchMenuOpen = !branchMenuOpen;
        pendingDeleteSessionId = null;
        if (branchMenuOpen) {
          workspaceCrumbOpen = false;
          renderWorkspaceCrumb();
        }
        renderAgentPane();
      },
      onRequestDeleteSession(sessionId) {
        pendingDeleteSessionId = sessionId || null;
        renderAgentPane();
      },
      onCancelDeleteSession() {
        pendingDeleteSessionId = null;
        renderAgentPane();
      },
      async onConfirmDeleteSession(sessionId) {
        if (!transport.connected || !sessionId) return;
        pendingDeleteSessionId = null;
        try {
          const res = await transport.invoke({
            op: 'agent_session_delete',
            session_id: sessionId
          });
          if (!res?.ok) {
            showToast(`删除对话失败：${res?.error?.message || '未知错误'}`);
            renderAgentPane();
            return;
          }
          const deletedSet = new Set(Array.isArray(res.deleted_ids) ? res.deleted_ids : [sessionId]);
          sessionsList = Array.isArray(res.sessions) ? res.sessions : sessionsList.filter((s) => !deletedSet.has(s.session_id));
          const nextActive = sessionsList.find((s) => s.session_id === res.active_session_id) || sessionsList[0] || null;
          activeSession = nextActive;
          liveTurn = null;
          turnInFlight = false;
          pendingPermissions = [];
          if (nextActive) {
            activeDriverId = nextActive.driver_id || activeDriverId;
            permissionProfile = nextActive.permission_profile || permissionProfile;
            chatMessages = Array.isArray(res.messages) ? res.messages : [];
          } else {
            chatMessages = [];
          }
          // 同步清理本地 branchStore 中归属已删对话的分支，保留干净主线兜底
          if (branchStore && Array.isArray(branchStore.branches)) {
            const kept = branchStore.branches.filter((b) => {
              if (!b) return false;
              if (deletedSet.has(b.conversationRootId) || deletedSet.has(b.sessionId)) return false;
              return true;
            });
            if (!kept.length && draftState) {
              branchStore = shellImpl.initBranchStore(draftState, '初始底稿', shortTime());
              const mainBr = branchStore.branches[0];
              if (mainBr?.commits?.[0] && activePreset) {
                mainBr.commits[0].presetSnapshot = JSON.parse(JSON.stringify(activePreset));
              }
              if (nextActive && mainBr) {
                mainBr.sessionId = nextActive.session_id;
                mainBr.sourceSessionId = nextActive.session_id;
                mainBr.conversationRootId = getRootConversationId(nextActive);
                mainBr.cutoffMessageId = lastServerMessageId(chatMessages);
              }
            } else {
              branchStore.branches = kept;
              if (!kept.some((b) => b.id === branchStore.activeBranchId)) {
                const nextBr = (nextActive && kept.find((b) => b.conversationRootId === getRootConversationId(nextActive)))
                  || kept[0];
                if (nextBr) {
                  branchStore.activeBranchId = nextBr.id;
                  branchStore.activeCommitId = nextBr.commits?.[0]?.id || 'v1';
                }
              }
            }
            persistBranchStore();
            updateBranchButton();
          }
          if (!sessionsList.length) branchMenuOpen = false;
          const delCardId = draftState?.card?.id || loadedInspect?.card?.id || '';
          if (delCardId) {
            await loadCardCheckpointsFromHost(delCardId);
          }
          renderAgentPane();
          if (nextActive && (nextActive.status === 'disconnected' || nextActive.status === 'stopped')) {
            void autoResumeSessionSilently(nextActive.session_id);
          } else {
            void refreshSlashCommands();
          }
        } catch (err) {
          showToast(`删除对话异常：${err?.message || '请求失败'}`);
          renderAgentPane();
        }
      },
      async onQuickSwitchCheckpoint(checkpointId) {
        branchMenuOpen = false;
        pendingDeleteSessionId = null;
        const cardId = draftState?.card?.id || loadedInspect?.card?.id || '';
        if (!transport.connected || !cardId || !checkpointId) {
          renderAgentPane();
          return;
        }
        const myToken = ++branchSwitchToken;
        const targetCp = checkpointsList.find((c) => c && c.checkpoint_id === checkpointId) || null;
        const targetSeq = targetCp ? Number(targetCp.seq || 0) : null;
        const targetTitle = targetCp
          ? (targetCp.is_baseline ? '初始底稿（对话起点）' : (targetCp.title || `节点 #${targetSeq}`))
          : '目标时间点';
        checkpointRestoring = {
          checkpointId,
          seq: targetSeq,
          statusLabel: targetSeq !== null ? `还原 #${targetSeq} 中…` : '还原节点中…',
          triggerLabel: targetSeq !== null ? `正在还原 #${targetSeq}…` : '正在还原节点…',
          title: targetSeq !== null ? `正在 100% 还原至 #${targetSeq} · ${targetTitle}` : `正在 100% 还原至 ${targetTitle}`,
          subtitle: targetCp?.has_workspace_snapshot
            ? '正在恢复全部对话与 Agent 回复、重连原生记忆并还原卡带源码…'
            : '正在恢复全部对话与 Agent 回复并重连代理上下文…',
          tags: [
            targetCp?.message_count ? `${targetCp.message_count} 条完整对话` : '全部对话与回复',
            targetCp?.native_session_id ? '原生 ACP 记忆' : '完整上下文',
            targetCp?.has_workspace_snapshot ? `卡带源码(${targetCp.workspace_file_count || 0} 文件)` : '画布与预设'
          ]
        };
        if ((liveTurn || turnInFlight) && activeSession?.session_id) {
          await transport.invoke({ op: 'agent_prompt_cancel', session_id: activeSession.session_id }).catch(() => {});
        }
        liveTurn = null;
        turnInFlight = false;
        pendingPermissions = [];
        pendingChatScrollBottom = true;
        renderAgentPane();

        try {
          const res = await transport.invoke({
            op: 'agent_checkpoint_restore',
            card_id: cardId,
            checkpoint_id: checkpointId,
            ...cardContextParams()
          });
          if (myToken !== branchSwitchToken) return;
          checkpointRestoring = null;
          if (!res?.ok) {
            showToast(`还原检查点失败：${res?.error?.message || '未知错误'}`);
            renderAgentPane();
            return;
          }

          // 1. 100% 原文还原 Agent 会话与全部对话记录（含全部用户消息、Agent 完整回复、思考与工具调用，零假路标）
          if (res.session) {
            activeSession = res.session;
            activeDriverId = res.session.driver_id || activeDriverId;
            permissionProfile = res.session.permission_profile || permissionProfile;
            upsertSessionInList(res.session);
          }
          chatMessages = Array.isArray(res.messages) ? res.messages : [];
          terminalSpec = res.terminal_spec || terminalSpec;
          if (res.session_meta) sessionMeta = res.session_meta;
          if (typeof res.bridge_revision === 'number') {
            bridgeRevision = Math.max(bridgeRevision, res.bridge_revision);
          }
          applyCheckpointsPayload(res);

          // 2. 100% 还原卡带工作区透视、草稿、场景预设与底部试跑舞台
          if (res.xray) {
            loadedXray = res.xray;
          }
          if (res.card && loadedInspect) {
            loadedInspect = { ...loadedInspect, card: res.card };
          }
          if (res.draft && res.draft.card) {
            draftState = JSON.parse(JSON.stringify(res.draft));
          } else if (res.card && loadedInspect) {
            const catCard = catalogCache.find((c) => c.id === res.card.id);
            draftState = shellImpl.createDraftFromInspect(loadedInspect, catCard, loadedXray);
          }
          if (draftState) {
            if (loadedXray?.presets_doc) {
              presetsDoc = shellImpl.normalizePresetsDoc(loadedXray.presets_doc, draftState.card, draftState.view_inputs);
            }
            if (res.preset && typeof res.preset === 'object') {
              activePreset = JSON.parse(JSON.stringify(res.preset));
              activePresetId = activePreset.id || activePresetId;
              presetDirty = false;
              shellImpl.applyPresetToDraft(draftState, activePreset, loadedXray);
            }
          }
          if (res.latest_trial_id) {
            lastSeenTrialId = res.latest_trial_id;
            void hydrateTrialById(res.latest_trial_id, res.active_step_id || undefined);
          }

          pendingChatScrollBottom = true;
          refreshAll({ keepPositions: true, selectedId: res.active_step_id || undefined });
          renderAgentPane();
          void refreshSlashCommands();

          const cp = res.checkpoint || {};
          const extras = [
            res.workspace_restored ? `源码(${res.restored_files || 0} 文件)` : '',
            res.native_restored ? '原生记忆' : ''
          ].filter(Boolean);
          showToast(`✓ 已 100% 还原至 #${cp.seq ?? 0}${extras.length ? `（含全部对话与 ${extras.join(' · ')}）` : '（含全部对话与回复）'}`);
        } catch (err) {
          if (myToken === branchSwitchToken) {
            checkpointRestoring = null;
            showToast(`还原检查点异常：${err?.message || '请求失败'}`);
            renderAgentPane();
          }
        }
      },
      async onQuickSwitchBranch(branchId) {
        branchMenuOpen = false;
        pendingDeleteSessionId = null;
        const br = branchStore?.branches?.find((b) => b.id === branchId);
        if (!br) { renderAgentPane(); return; }
        const latest = br.commits?.[0];
        if (latest?.snapshot) {
          rollbackToCommit(br.id, latest.id, { silent: false });
        } else {
          branchStore.activeBranchId = br.id;
          persistBranchStore();
          updateBranchButton();
          renderAgentPane();
        }
      },
      async onQuickSwitchSession(sessionId) {
        branchMenuOpen = false;
        pendingDeleteSessionId = null;
        if (!transport.connected || !sessionId) { renderAgentPane(); return; }
        // 若该对话下已有后端完整检查点，直接还原到该对话的最新/活跃检查点（100% 还原全部对话、记忆与卡带源码）
        const convCps = checkpointsList
          .filter((c) => c && c.conversation_id === sessionId)
          .slice()
          .sort((a, b) => Number(b.seq || 0) - Number(a.seq || 0));
        const targetCpId = activeCheckpointByConv[sessionId] || convCps[0]?.checkpoint_id || null;
        if (targetCpId) {
          await agentCallbacks.onQuickSwitchCheckpoint(targetCpId);
          return;
        }
        const myToken = ++branchSwitchToken;
        liveTurn = null;
        turnInFlight = false;
        pendingPermissions = [];
        pendingChatScrollBottom = true;
        const rec = sessionsList.find((s) => s.session_id === sessionId);
        checkpointRestoring = {
          statusLabel: '切换对话中…',
          triggerLabel: '正在切换对话…',
          title: rec?.last_user_message ? `正在切回对话「${rec.last_user_message.slice(0, 24)}」` : '正在加载历史对话…',
          subtitle: '正在读取该对话全部消息记录并同步代理会话…',
          tags: ['历史对话记录', '代理上下文']
        };
        if (rec) {
          activeSession = rec;
          activeDriverId = rec.driver_id || activeDriverId;
          permissionProfile = rec.permission_profile || permissionProfile;
        }
        renderAgentPane();
        try {
          const readRes = await transport.invoke({ op: 'agent_session_read', session_id: sessionId, limit: 200 });
          if (myToken !== branchSwitchToken) return;
          checkpointRestoring = null;
          if (readRes?.ok) {
            if (readRes.session) activeSession = readRes.session;
            chatMessages = Array.isArray(readRes.messages) ? readRes.messages : [];
            renderAgentPane();
          }
        } catch {
          if (myToken === branchSwitchToken) {
            checkpointRestoring = null;
            renderAgentPane();
          }
        }
        if (activeSession && (activeSession.status === 'disconnected' || activeSession.status === 'stopped')) {
          void autoResumeSessionSilently(sessionId);
        } else {
          void refreshSlashCommands();
        }
      },
      async onQuickForkBranch() {
        branchMenuOpen = false;
        if (transport.connected && draftState?.card?.id) {
          const sess = await ensureSessionStarted().catch(() => activeSession);
          const cp = await saveCheckpointToHost({
            kind: 'fork',
            title: '手动状态快照',
            detail: '完整存档当前全部对话、Agent 回复、原生记忆与卡带源码',
            sessionId: sess?.session_id || activeSession?.session_id || ''
          });
          if (cp) {
            showToast(`✓ 已保存完整状态快照 #${cp.seq}（随时可 100% 还原）`);
            return;
          }
        }
        const brName = `状态快照 ${branchStore?.branches?.length || 1}`;
        recordAutoSnapshot('手动存档', 'user', `保存快照「${brName}」`, ['📸 手动快照'], brName, '保留当前画布与对话状态');
        showToast(`已保存快照「${brName}」`);
      },
      onOpenBranchesModal() {
        branchMenuOpen = false;
        renderAgentPane();
        openModal('branches');
      },
      async onForkSession(sessionId) {
        if (!transport.connected || !sessionId) return;
        await agentCallbacks.onQuickForkBranch();
      },
      async onNewSession() {
        branchMenuOpen = false;
        if (!transport.connected || !draftState) { renderAgentPane(); return; }
        try {
          if (activeSession) {
            await transport.invoke({ op: 'agent_session_stop', session_id: activeSession.session_id }).catch(() => {});
          }
          activeSession = null;
          liveTurn = null;
          turnInFlight = false;
          pendingPermissions = [];
          chatMessages = [];
          renderAgentPane();
          const fresh = await ensureSessionStarted();
          if (fresh && draftState?.card?.id) {
            await loadCardCheckpointsFromHost(draftState.card.id);
            renderAgentPane();
          }
        } catch (err) {
          showToast(`新建会话失败：${err?.message || '请求失败'}`);
        }
      },
      async onReplyPermission(sessionId, requestId, optionId) {
        pendingPermissions = pendingPermissions.filter((p) => p.request_id !== requestId);
        renderAgentPane();
        if (!transport.connected) return;
        await transport.invoke({
          op: 'agent_permission_reply',
          session_id: sessionId,
          request_id: requestId,
          option_id: optionId
        }).catch(() => {});
      },
      async onLaunchExternalTerminal(spawnWindow) {
        if (!transport.connected || !draftState) return;
        try {
          const res = await transport.invoke({
            op: 'agent_terminal_launch',
            driver_id: activeDriverId,
            session_id: activeSession?.session_id || '',
            permission_profile: permissionProfile,
            spawn_window: Boolean(spawnWindow),
            ...cardContextParams()
          });
          if (res?.ok) {
            terminalSpec = res.terminal_spec;
            if (!activeSession && res.session) activeSession = res.session;
            renderAgentPane();
            showToast(res.launched ? '✓ 已弹出零污染特调原生终端' : '已刷新启动命令');
          } else {
            showToast(`终端启动失败：${res?.error?.message || '当前驱动不支持 CLI'}`);
          }
        } catch (err) {
          showToast(`终端启动异常：${err?.message || '请求失败'}`);
        }
      }
    };

    function handleIncomingAgentEvent(ev) {
      if (!ev || typeof ev !== 'object') return;
      if (ev.kind === 'bridge_updated') {
        pollAgentBridge(false);
        if (ev.latest_trial_id && ev.latest_trial_id !== lastSeenTrialId) {
          lastSeenTrialId = ev.latest_trial_id;
          hydrateTrialById(ev.latest_trial_id, ev.latest_trial_step_id);
        }
        return;
      }
      if (ev.kind === 'session_state_changed') {
        if (activeSession && ev.session_id === activeSession.session_id) {
          activeSession.status = ev.status;
          if (ev.native_session_id) activeSession.native_session_id = ev.native_session_id;
          activeSession.last_error = ev.error || null;
          if (ev.status !== 'running' && ev.status !== 'starting') {
            liveTurn = null;
            turnInFlight = false;
          }
          renderAgentPane();
        }
        return;
      }
      if (ev.kind === 'session_disconnected') {
        if (activeSession && ev.session_id === activeSession.session_id) {
          activeSession.status = 'disconnected';
          activeSession.last_error = ev.reason;
          liveTurn = null;
          turnInFlight = false;
          renderAgentPane();
          showToast('⚠ 代理连接意外中断，可点「一键断点续接」');
        }
        return;
      }
      if (ev.kind === 'message_delta') {
        if (activeSession && ev.session_id === activeSession.session_id && turnInFlight) {
          if (!liveTurn) {
            liveTurn = { sender: getActiveDriver()?.manifest?.name || 'Agent', text: '', thinking: '', tools: [], startedAt: Date.now() };
          }
          if (ev.channel === 'thinking') liveTurn.thinking += ev.delta || '';
          else liveTurn.text += ev.delta || '';
          renderAgentPane();
        }
        return;
      }
      if (ev.kind === 'tool_call_update') {
        if (activeSession && ev.session_id === activeSession.session_id && turnInFlight) {
          if (!liveTurn) {
            liveTurn = { sender: getActiveDriver()?.manifest?.name || 'Agent', text: '', thinking: '', tools: [], startedAt: Date.now() };
          }
          const idx = liveTurn.tools.findIndex((t) => t.tool_call_id === ev.tool_call_id);
          if (idx >= 0) liveTurn.tools[idx] = { ...liveTurn.tools[idx], ...ev };
          else liveTurn.tools.push(ev);
          renderAgentPane();
          if (ev.status === 'completed') pollAgentBridge(false);
        }
        return;
      }
      if (ev.kind === 'permission_requested') {
        if (activeSession && ev.session_id === activeSession.session_id) {
          pendingPermissions.push(ev);
          renderAgentPane();
        }
        return;
      }
      if (ev.kind === 'session_meta_updated') {
        if (activeSession && ev.session_id === activeSession.session_id && ev.meta) {
          sessionMeta = ev.meta;
          if (Array.isArray(ev.meta.available_commands)) {
            slashCommandsCache.agent = ev.meta.available_commands.map((c) => ({
              name: c.name || '',
              scope: 'agent',
              icon: '⚡',
              description: c.description || '驱动原生 Agent 斜杠命令',
              takes_arg: true,
              supported: true
            }));
          }
          stewardPort.renderSdkMetaBar(
            null,
            $('agent-model-select'),
            $('agent-usage-btn'),
            { sessionMeta, activeDriver: getActiveDriver() }
          );
        }
        return;
      }
      if (ev.kind === 'turn_completed') {
        if (activeSession && ev.session_id === activeSession.session_id) {
          liveTurn = null;
          turnInFlight = false;
          if (activeSession.status === 'running') activeSession.status = 'ready';
          if (ev.message && !chatMessages.some((m) => m.id === ev.message.id)) {
            chatMessages.push(ev.message);
          }
          renderAgentPane();
          pollAgentBridge(false);
        }
      }
    }

    function getCurrentPresetPlan() {
      if (!draftState?.card) return null;
      return shellImpl.compilePresetPlanLocal(draftState.card, loadedXray, activePreset);
    }

    function getSelectedSubstep(step) {
      if (!step || !selectedSubstepId) return null;
      const nodes = loadedXray?.steps?.[step.id]?.internal_flow?.nodes || [];
      return nodes.find((n) => n.id === selectedSubstepId) || null;
    }

    function ensureStepPresetEntry(stepId) {
      if (!activePreset) return null;
      if (!activePreset.steps || typeof activePreset.steps !== 'object') activePreset.steps = {};
      if (!activePreset.steps[stepId] || typeof activePreset.steps[stepId] !== 'object') {
        activePreset.steps[stepId] = { enabled: true };
      }
      return activePreset.steps[stepId];
    }

    function makeCardTrashSvg() {
      const ns = 'http://www.w3.org/2000/svg';
      const svg = document.createElementNS(ns, 'svg');
      svg.setAttribute('viewBox', '0 0 16 16');
      svg.setAttribute('width', '13');
      svg.setAttribute('height', '13');
      svg.setAttribute('fill', 'none');
      svg.setAttribute('stroke', 'currentColor');
      svg.setAttribute('stroke-width', '1.5');
      svg.setAttribute('stroke-linecap', 'round');
      svg.setAttribute('stroke-linejoin', 'round');
      ['M2.5 4.2h11', 'M6 4.2V2.8a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v1.4', 'M4 4.2l.7 9a1.2 1.2 0 0 0 1.2 1.1h4.2a1.2 1.2 0 0 0 1.2-1.1l.7-9', 'M6.6 7.2v4.4', 'M9.4 7.2v4.4']
        .forEach((d) => {
          const p = document.createElementNS(ns, 'path');
          p.setAttribute('d', d);
          svg.append(p);
        });
      return svg;
    }

    async function deleteCardFromWorkspace(cardId) {
      if (!transport.connected || !cardId) return;
      const targetMeta = catalogCache.find((c) => c.id === cardId);
      const targetTitle = targetMeta?.title || cardId;
      const wasActive = (draftState?.card?.id || loadedInspect?.card?.id || $('card-select')?.value) === cardId;
      pendingDeleteCardId = null;
      try {
        const res = await transport.invoke({ op: 'author_card_delete', card_id: cardId });
        if (!res?.ok) {
          showToast(`删除卡带失败：${res?.error?.message || '未知错误'}`);
          renderWorkspaceCrumb();
          return;
        }
        try { localStorage.removeItem(`${BRANCH_STORE_PREFIX}${cardId}`); } catch {}
        catalogCache = catalogCache.filter((c) => c.id !== cardId);
        const cs = $('card-select');
        if (cs) {
          cs.replaceChildren(...catalogCache.map((c) => {
            const opt = el('option', `${c.title} ▾`);
            opt.value = c.id;
            return opt;
          }));
          cs.disabled = catalogCache.length === 0;
        }
        showToast(`✓ 已删除卡带「${targetTitle}」（含磁盘目录与会话记录）`);
        if (wasActive) {
          activeSession = null;
          sessionsList = [];
          checkpointsList = [];
          activeCheckpointId = null;
          activeCheckpointByConv = {};
          checkpointRestoring = null;
          liveTurn = null;
          turnInFlight = false;
          chatMessages = [];
          if (catalogCache.length > 0) {
            if (cs) cs.value = catalogCache[0].id;
            workspaceCrumbOpen = false;
            await loadSelectedCard();
          } else {
            loadedInspect = null;
            loadedXray = null;
            draftState = null;
            presetsDoc = null;
            activePreset = null;
            activePresetId = null;
            workspaceCrumbOpen = false;
            canvas.clear('暂无卡带', '点击顶部「＋ 用一句话新建卡带」从零开始创作。');
            renderWorkspaceCrumb();
            renderAgentPane();
          }
        } else {
          renderWorkspaceCrumb();
        }
      } catch (err) {
        showToast(`删除卡带异常：${err?.message || '请求失败'}`);
        renderWorkspaceCrumb();
      }
    }

    function renderWorkspaceCrumb() {
      const btn = $('workspace-crumb-btn');
      const cardEl = $('wc-card-title');
      const presetEl = $('wc-preset-name');
      const pop = $('workspace-crumb-popover');
      const activeCardId = draftState?.card?.id || loadedInspect?.card?.id || $('card-select')?.value || '';
      const activeCardMeta = catalogCache.find((c) => c.id === activeCardId) || null;
      const cardTitle = activeCardMeta?.title || draftState?.card?.title || activeCardId || '暂无卡带';
      const presets = presetsDoc?.presets || [];
      const curPreset = presets.find((p) => p.id === activePresetId) || activePreset || presets[0] || null;
      const presetName = curPreset?.name || curPreset?.id || '默认预设';

      if (cardEl) cardEl.textContent = cardTitle;
      if (presetEl) presetEl.textContent = activeCardId ? (presetDirty ? `${presetName} ●` : presetName) : '新建开始';
      if (btn) {
        btn.classList.toggle('is-open', Boolean(workspaceCrumbOpen));
        btn.setAttribute('aria-expanded', String(Boolean(workspaceCrumbOpen)));
      }
      if (!pop) return;
      pop.classList.toggle('hidden', !workspaceCrumbOpen);
      pop.replaceChildren();
      if (!workspaceCrumbOpen) return;

      // 顶部一眼看懂的层级指引
      const head = el('div', '', 'wcp-head');
      head.append(
        el('strong', '切换卡带与场景预设'),
        el('span', '预设隶属于当前卡带；每张卡带均支持一键切换或安全删除')
      );
      pop.append(head);

      const scroll = el('div', '', 'wcp-scroll');

      // 1. 当前卡带（展开其嵌套的子预设树 + 右侧安全删除按钮）
      if (activeCardId) {
        const isConfirmActive = pendingDeleteCardId === activeCardId;
        const curCardBox = el('div', '', `wcp-active-card${isConfirmActive ? ' is-del-confirm' : ''}`);
        const curCardRow = el('div', '', 'wcp-card-head');
        curCardRow.append(
          el('span', '●', 'wcp-dot is-on'),
          el('strong', cardTitle, 'wcp-card-name'),
          el('span', '当前卡带', 'wcp-card-badge')
        );
        const curDelBtn = el('button', '', 'wcp-del-btn');
        curDelBtn.type = 'button';
        curDelBtn.dataset.deleteCardId = activeCardId;
        curDelBtn.title = `删除卡带「${cardTitle}」`;
        curDelBtn.setAttribute('aria-label', `删除卡带 ${cardTitle}`);
        curDelBtn.append(makeCardTrashSvg());
        curDelBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          pendingDeleteCardId = pendingDeleteCardId === activeCardId ? null : activeCardId;
          renderWorkspaceCrumb();
        });
        curCardRow.append(curDelBtn);
        curCardBox.append(curCardRow);

        if (isConfirmActive) {
          const bar = el('div', '', 'wcp-del-confirm-bar');
          bar.append(el('span', `永久删除卡带「${cardTitle}」及磁盘文件与会话？`, 'abb-del-msg'));
          const acts = el('div', '', 'abb-del-acts');
          const okBtn = el('button', '确认删除', 'abb-del-ok');
          okBtn.type = 'button';
          okBtn.addEventListener('click', (ev) => { ev.stopPropagation(); void deleteCardFromWorkspace(activeCardId); });
          const noBtn = el('button', '取消', 'abb-del-cancel');
          noBtn.type = 'button';
          noBtn.addEventListener('click', (ev) => { ev.stopPropagation(); pendingDeleteCardId = null; renderWorkspaceCrumb(); });
          acts.append(okBtn, noBtn);
          bar.append(acts);
          curCardBox.append(bar);
        }

        // 树形缩进引导线：把预设明确“装进”当前卡带里面
        const tree = el('div', '', 'wcp-preset-tree');
        tree.append(el('div', `本卡带场景预设（${presets.length} 套 · 点击即切）`, 'wcp-tree-label'));
        presets.forEach((p) => {
          const isCur = p.id === activePresetId;
          const isDef = p.id === presetsDoc?.default_preset_id;
          const row = el('button', '', `wcp-preset-row${isCur ? ' active' : ''}`);
          row.type = 'button';
          row.setAttribute('role', 'menuitem');

          const top = el('div', '', 'wcp-pr-top');
          const left = el('span', '', 'wcp-pr-left');
          left.append(
            el('span', isCur ? '●' : '○', `wcp-radio${isCur ? ' is-on' : ''}`),
            el('strong', p.name || p.id)
          );
          if (isDef) left.append(el('span', '默认', 'wcp-def-tag'));
          top.append(left);
          if (p.badge) top.append(el('span', p.badge, 'wcp-pr-badge'));
          else if (isCur) top.append(el('span', '使用中', 'wcp-pr-badge is-cur'));

          row.append(top);
          if (p.purpose) row.append(el('div', p.purpose, 'wcp-pr-desc'));
          row.addEventListener('click', () => {
            workspaceCrumbOpen = false;
            pendingDeleteCardId = null;
            renderWorkspaceCrumb();
            selectPresetById(p.id);
          });
          tree.append(row);
        });

        const manageRow = el('button', '', 'wcp-manage-leaf');
        manageRow.type = 'button';
        manageRow.append(
          el('span', '⚙ 管理本卡带全部预设 & 定时托管'),
          el('span', '打开 →', 'wcp-go')
        );
        manageRow.addEventListener('click', () => {
          workspaceCrumbOpen = false;
          pendingDeleteCardId = null;
          renderWorkspaceCrumb();
          presetModalTab = 'presets';
          openModal('runtime-mirror');
        });
        tree.append(manageRow);

        curCardBox.append(tree);
        scroll.append(curCardBox);
      }

      // 2. 切换到其他卡带（每项均支持一键切换 + 内联两步安全删除）
      const others = catalogCache.filter((c) => c.id !== activeCardId);
      if (others.length) {
        const oSec = el('div', '', 'wcp-others');
        oSec.append(el('div', `切换到其他卡带（${others.length}）`, 'wcp-others-title'));
        others.forEach((c) => {
          const cTitle = c.title || c.id;
          const isConfirm = pendingDeleteCardId === c.id;
          const wrap = el('div', '', `wcp-other-wrap${isConfirm ? ' is-del-confirm' : ''}`);
          const rowLine = el('div', '', 'wcp-other-row');

          const row = el('button', '', 'wcp-other-card');
          row.type = 'button';
          row.setAttribute('role', 'menuitem');
          row.append(
            el('span', '○', 'wcp-dot'),
            el('span', cTitle, 'wcp-other-name'),
            el('span', '切换 →', 'wcp-go')
          );
          row.addEventListener('click', () => {
            workspaceCrumbOpen = false;
            pendingDeleteCardId = null;
            renderWorkspaceCrumb();
            const cs = $('card-select');
            if (cs) cs.value = c.id;
            void loadSelectedCard();
          });

          const delBtn = el('button', '', 'wcp-del-btn');
          delBtn.type = 'button';
          delBtn.dataset.deleteCardId = c.id;
          delBtn.title = `删除卡带「${cTitle}」`;
          delBtn.setAttribute('aria-label', `删除卡带 ${cTitle}`);
          delBtn.append(makeCardTrashSvg());
          delBtn.addEventListener('click', (ev) => {
            ev.stopPropagation();
            pendingDeleteCardId = pendingDeleteCardId === c.id ? null : c.id;
            renderWorkspaceCrumb();
          });

          rowLine.append(row, delBtn);
          wrap.append(rowLine);

          if (isConfirm) {
            const bar = el('div', '', 'wcp-del-confirm-bar');
            bar.append(el('span', `永久删除卡带「${cTitle}」及磁盘文件？`, 'abb-del-msg'));
            const acts = el('div', '', 'abb-del-acts');
            const okBtn = el('button', '确认删除', 'abb-del-ok');
            okBtn.type = 'button';
            okBtn.addEventListener('click', (ev) => { ev.stopPropagation(); void deleteCardFromWorkspace(c.id); });
            const noBtn = el('button', '取消', 'abb-del-cancel');
            noBtn.type = 'button';
            noBtn.addEventListener('click', (ev) => { ev.stopPropagation(); pendingDeleteCardId = null; renderWorkspaceCrumb(); });
            acts.append(okBtn, noBtn);
            bar.append(acts);
            wrap.append(bar);
          }

          oSec.append(wrap);
        });
        scroll.append(oSec);
      }

      pop.append(scroll);

      // 3. 底部新建卡带入口
      const foot = el('div', '', 'wcp-foot');
      const newBtn = el('button', '＋ 用一句话新建卡带', 'btn xs soft wcp-new-btn');
      newBtn.type = 'button';
      newBtn.addEventListener('click', () => {
        workspaceCrumbOpen = false;
        pendingDeleteCardId = null;
        renderWorkspaceCrumb();
        openModal('new-card');
      });
      foot.append(newBtn);
      pop.append(foot);

      if (pendingDeleteCardId) {
        const confirmBar = pop.querySelector('.wcp-del-confirm-bar');
        if (confirmBar && typeof confirmBar.scrollIntoView === 'function') {
          confirmBar.scrollIntoView({ block: 'nearest' });
        }
      }
    }

    function syncPresetTopbar(plan) {
      const sel = $('preset-select');
      const diffPill = $('preset-diff-pill');
      const saveBtn = $('btn-preset-save');
      const presets = presetsDoc?.presets || [];
      if (sel) {
        sel.replaceChildren(...presets.map((p) => {
          const isDef = p.id === presetsDoc?.default_preset_id;
          const opt = el('option', `${p.name || p.id}${isDef ? ' · 默认' : ''}`);
          opt.value = p.id;
          return opt;
        }));
        if (activePresetId && presets.some((p) => p.id === activePresetId)) {
          sel.value = activePresetId;
        }
        sel.disabled = presets.length === 0;
      }
      if (diffPill) {
        const txt = plan?.summary_text || '';
        diffPill.textContent = txt;
        diffPill.classList.add('hidden');
      }
      if (saveBtn) {
        saveBtn.textContent = '保存*';
        saveBtn.classList.toggle('hidden', !presetDirty);
        saveBtn.classList.toggle('is-dirty', Boolean(presetDirty));
      }
      renderWorkspaceCrumb();
    }

    function selectPresetById(pid) {
      const list = presetsDoc?.presets || [];
      const found = list.find((p) => p.id === pid) || list[0] || null;
      if (!found) return;
      activePresetId = found.id;
      activePreset = JSON.parse(JSON.stringify(found));
      presetDirty = false;
      trialOverrides = {};
      selectedTraceItemId = null;
      pendingRetrialInfo = null;
      clearTimeout(retrialDebounceTimer);
      if (draftState) {
        shellImpl.applyPresetToDraft(draftState, activePreset, loadedXray);
        // 若当前选中步骤在该预设下有已缓存的真实试跑，0 秒秒切过去
        const step = getSelectedStep();
        if (step) {
          const runs = stepTests[step.id] || [];
          const hitIdx = runs.findIndex((r) => r?.isRealTrial && r.presetId === activePreset.id);
          if (hitIdx >= 0) activeTestIndex[step.id] = hitIdx;
        }
      }
      refreshAll({ keepPositions: true });
    }

    async function loadCreatorInstances() {
      if (!transport.connected) return;
      try {
        const res = await transport.invoke({ op: 'instance_list' });
        if (Array.isArray(res?.instances)) {
          creatorInstances = res.instances;
        } else if (Array.isArray(res?.items)) {
          creatorInstances = res.items;
        }
        renderActiveModal();
      } catch {}
    }

    function buildUiState() {
      const selectedStep = getSelectedStep();
      const presetPlan = getCurrentPresetPlan();
      return {
        draftState,
        selectedStep,
        selectedSubstepId,
        selectedSubstep: getSelectedSubstep(selectedStep),
        xray: loadedXray,
        presetsDoc,
        activePreset,
        presetPlan,
        presetDirty,
        presetModalTab,
        creatorInstances,
        stepMeta: getStepMeta(),
        optionsByStep: getOptionsByStep(),
        rightTab,
        focusOptionKey,
        stepTests,
        activeTestIndex: selectedStep ? (activeTestIndex[selectedStep.id] || 0) : 0,
        testDetailIdx,
        testDetailView,
        selectedTraceItemId,
        workbenchTab,
        testSourceFilter,
        trialRunning,
        trialCompareMode,
        trialOverlayAlpha,
        trialImageIdx,
        trialZoom,
        hasBindings,
        trialOverrides,
        showStaticProbe,
        autoRetrialOnChange,
        pendingRetrialInfo,
        branchStore,
        viewingBranchId,
        settings,
        settingsTab,
        providerPresets: shellImpl.PROVIDER_PRESETS,
        agentStatus: lastAgentStatus,
        agentDrivers,
        activeDriverId,
        lastValidation,
        lastExport,
        lastDeploy,
        deployModalTab,
        activeVaultModal,
        activeDatastoreState,
        activeMediaVaultState,
        activeDocsVaultState,
        activeCodeEntry,
        relayStatesByStep,
        relayDownloadsScan,
        relayVaultPickerItemId,
        relayTweakItemId,
        relayTweakDraft,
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
      } else if (activeModal === 'trial-fullscreen') {
        const box = $('modal-box');
        box.className = 'modal-box fullscreen';
        box.replaceChildren();
        testDockPort.renderFullscreenModal(box, state, uiCallbacks, modalsPort.buildModalHead);
      } else {
        modalsPort.renderModal($('modal-box'), activeModal, state, uiCallbacks);
      }
    }

    function closeNodePopover() {
      if (!nodePopover) return;
      nodePopover = null;
      focusOptionKey = null;
      const pop = $('node-slot-popover');
      if (pop) {
        pop.classList.add('hidden');
        pop.replaceChildren();
      }
    }

    function positionNodePopover(popEl, anchorRect) {
      if (!popEl) return;
      const vw = window.innerWidth || 1440;
      const vh = window.innerHeight || 900;
      const popW = Math.min(396, vw - 24);
      const popH = Math.min(popEl.offsetHeight || 480, Math.floor(vh * 0.8));
      let left = Math.round((vw - popW) / 2);
      let top = 90;
      if (anchorRect && typeof anchorRect.right === 'number') {
        if (anchorRect.right + 12 + popW <= vw - 12) {
          left = Math.round(anchorRect.right + 12);
        } else if (anchorRect.left - 12 - popW >= 12) {
          left = Math.round(anchorRect.left - 12 - popW);
        } else {
          left = Math.max(12, Math.min(vw - popW - 12, Math.round(anchorRect.left)));
        }
        top = Math.max(62, Math.min(vh - popH - 14, Math.round(anchorRect.top - 8)));
      }
      popEl.style.left = `${left}px`;
      popEl.style.top = `${top}px`;
    }

    function renderNodePopoverPanel(state) {
      const pop = $('node-slot-popover');
      if (!pop) return;
      if (!nodePopover || !state?.draftState) {
        pop.classList.add('hidden');
        pop.replaceChildren();
        return;
      }
      const targetStep = (state.draftState.card?.steps || []).find((s) => s.id === nodePopover.stepId) || state.selectedStep;
      if (!targetStep) {
        closeNodePopover();
        return;
      }
      const popState = { ...state, selectedStep: targetStep, focusOptionKey: nodePopover.focusKey || state.focusOptionKey };
      inspectorPort.renderNodePopover(pop, popState, uiCallbacks);
      pop.classList.remove('hidden');
      const liveCard = document.querySelector(`.work-card[data-node-id="${CSS.escape(targetStep.id)}"]`);
      const rect = liveCard ? liveCard.getBoundingClientRect() : nodePopover.anchorRect;
      positionNodePopover(pop, rect);
    }

    function renderPanels() {
      const state = buildUiState();
      syncPresetTopbar(state.presetPlan);
      testDockPort.renderBottomDock(
        {
          headLeft: $('bd-head-left'),
          historySelect: $('bd-history-select'),
          compareBtn: $('btn-compare-presets'),
          runBtn: $('btn-run-step-test'),
          downstreamBtn: $('btn-run-downstream-test'),
          expandBtn: $('expand-test-btn'),
          body: $('bd-body')
        },
        state,
        uiCallbacks
      );
      renderNodePopoverPanel(state);
      updateAgentContextSubtitle();
      renderAgentPane();
      renderActiveModal();
    }

    function renderCanvasStepsBar(ordered, selectedId) {
      const bar = $('canvas-steps-bar');
      bar.replaceChildren();
      const metaMap = getStepMeta();
      const plan = getCurrentPresetPlan();
      ordered.forEach((stepId, idx) => {
        if (idx > 0) bar.append(el('span', '›', 'cstep-sep'));
        const pStep = plan?.steps?.[stepId];
        const isSkip = pStep?.action === 'skipped_by_preset';
        const isStop = Boolean(pStep?.is_stop_after);
        const prefix = isSkip ? '⏭ ' : (isStop ? '🏁 ' : '');
        const btn = el(
          'button',
          `${prefix}${String(idx + 1).padStart(2, '0')} ${metaMap[stepId]?.title || stepId}`,
          `cstep-chip${stepId === selectedId ? ' active' : ''}${isSkip ? ' is-skip' : ''}`
        );
        btn.type = 'button';
        btn.addEventListener('click', () => canvas.select(stepId));
        bar.append(btn);
      });
    }

    function refreshAll(canvasOpts = {}) {
      if (!draftState) return;
      const plan = (draftState.card.steps || []).map((s) => s.id);
      const testCounts = {};
      const trialSummaries = {};
      for (const [sid, list] of Object.entries(stepTests)) {
        testCounts[sid] = list.length;
        if (list.length) {
          const sum = testDockPort.summarizeRealTrialForCard?.(list[0]);
          if (sum) trialSummaries[sid] = sum;
        }
      }
      const presetPlan = getCurrentPresetPlan();
      const { ordered } = canvas.render(draftState.card, plan, {
        keepPositions: canvasOpts.keepPositions !== false,
        selectedId: canvasOpts.selectedId,
        silentSelect: true,
        xray: loadedXray,
        presetPlan,
        highlightedStepId,
        gates: draftState.gates,
        optionsByStep: getOptionsByStep(),
        stepMeta: getStepMeta(),
        testCounts,
        trialSummaries
      });
      renderCanvasStepsBar(ordered, canvas.getSelectedId());
      renderPanels();
    }

    function insertTrialRun(stepId, run) {
      if (!stepTests[stepId]) stepTests[stepId] = [];
      if (run.trialId) {
        const idx = stepTests[stepId].findIndex((r) => r.trialId === run.trialId);
        if (idx >= 0) {
          stepTests[stepId][idx] = run;
          activeTestIndex[stepId] = idx;
          return;
        }
      }
      stepTests[stepId].unshift(run);
      if (stepTests[stepId].length > Math.max(12, settings.maxTestHistory || 10)) stepTests[stepId].pop();
      activeTestIndex[stepId] = 0;
    }

    function readFileAsBase64(file) {
      return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => {
          const s = String(reader.result || '');
          const idx = s.indexOf(';base64,');
          resolve(idx >= 0 ? s.slice(idx + 8) : s);
        };
        reader.onerror = () => reject(new Error('读取本地文件失败'));
        reader.readAsDataURL(file);
      });
    }

    function collectRelayRefPathsForStep(stepId) {
      const runs = stepTests[stepId] || [];
      const curRun = runs[activeTestIndex[stepId] || 0] || runs[0] || null;
      const items = Array.isArray(curRun?.primaryOutput?.relay_items) ? curRun.primaryOutput.relay_items : [];
      const paths = [];
      for (const it of items) {
        if (it?.submitted_path) paths.push(String(it.submitted_path));
        if (Array.isArray(it?.ref_images)) {
          for (const rf of it.ref_images) {
            const p = typeof rf === 'string' ? rf : (rf?.path || '');
            if (p) paths.push(String(p));
          }
        }
      }
      return [...new Set(paths)];
    }

    async function loadRelayStateForStep(stepId, explicitVaultId) {
      const cardId = draftState?.card?.id || '';
      if (!transport.connected || !cardId || !stepId) return null;
      const stepXray = loadedXray?.steps?.[stepId] || null;
      const runs = stepTests[stepId] || [];
      const curOut = runs[activeTestIndex[stepId] || 0]?.primaryOutput || runs[0]?.primaryOutput || null;
      const isRelay = Boolean(stepXray?.human_relay?.enabled || (Array.isArray(curOut?.relay_items) && curOut.relay_items.length));
      if (!isRelay) return null;
      const vaultId = explicitVaultId || curOut?.vault_id || stepXray?.human_relay?.vault_id || '';
      try {
        const res = await transport.invoke({
          op: 'author_relay_read',
          card_id: cardId,
          step_id: stepId,
          vault_id: vaultId || undefined,
          ref_paths: collectRelayRefPathsForStep(stepId)
        });
        if (res?.ok) {
          relayStatesByStep[stepId] = res;
          renderPanels();
          return res;
        }
      } catch {}
      return null;
    }

    async function hydrateTrialById(trialId, focusStepId) {
      if (!transport.connected || !trialId) return;
      try {
        const detail = await transport.invoke({
          op: 'author_trial_read',
          trial_id: trialId,
          include_logs: true,
          include_output: true,
          include_images: true
        });
        if (!detail || (detail.ok === false && !detail.trial_id)) return;
        const run = testDockPort.buildRealTrialRun(detail);
        const sid = focusStepId || detail.awaiting_human_step || detail.step_id || getSelectedStep()?.id;
        if (!sid) return;
        insertTrialRun(sid, run);
        hasBindings = true;
        trialImageIdx = 0;
        testDetailIdx = null;
        selectedTraceItemId = null;
        $('bottom-dock')?.classList.remove('collapsed');
        if ($('bd-toggle-btn')) $('bd-toggle-btn').textContent = '收起 ▾';
        refreshAll({ keepPositions: true, selectedId: sid });
        void loadRelayStateForStep(sid);
      } catch {}
    }

    async function loadRecentTrialsFromDisk() {
      if (!transport.connected || !draftState) return;
      try {
        const list = await transport.invoke({ op: 'author_trial_list', limit: 12 });
        if (!list?.ok || !Array.isArray(list.trials)) return;
        const cardId = draftState.card?.id;
        const matching = list.trials.filter((t) => !cardId || t.card_id === cardId).slice(0, 6);
        for (const item of matching.reverse()) {
          const detail = await transport.invoke({
            op: 'author_trial_read',
            trial_id: item.trial_id,
            include_logs: true,
            include_output: true,
            include_images: true
          }).catch(() => null);
          if (detail?.trial_id) {
            insertTrialRun(detail.step_id, testDockPort.buildRealTrialRun(detail));
          }
        }
        if (matching.length) {
          lastSeenTrialId = matching[matching.length - 1].trial_id;
          refreshAll({ keepPositions: true });
        }
      } catch {}
    }

    async function runStepContractProbe(step) {
      if (!draftState || !step) return;
      $('bottom-dock')?.classList.remove('collapsed');
      if ($('bd-toggle-btn')) $('bd-toggle-btn').textContent = '收起 ▾';

      let validation = lastValidation;
      if (transport.connected) {
        try {
          validation = await transport.invoke({ op: 'author_validate_draft', draft: shellImpl.buildDraftPayload(draftState) });
          lastValidation = validation;
        } catch {}
      }

      const run = testDockPort.buildContractProbeRun({ draftState, step, xray: loadedXray, validation, timeStr: nowTime() });
      insertTrialRun(step.id, run);
      testDetailIdx = null;
      testSourceFilter = null;
      refreshAll({ keepPositions: true });
    }

    function findMatchingCachedTrialIndex(step, effectiveInputs) {
      if (!step) return -1;
      const runs = stepTests[step.id] || [];
      if (!runs.length) return -1;
      const stepInputKeys = [];
      for (const ref of Object.values(step.args || {})) {
        if (ref && Object.hasOwn(ref, 'input')) stepInputKeys.push(ref.input);
      }
      if (!stepInputKeys.length) return -1;
      return runs.findIndex((r) => {
        if (!r?.isRealTrial || !r.ok || !r.inputsUsed || typeof r.inputsUsed !== 'object') return false;
        return stepInputKeys.every((k) => String(r.inputsUsed[k] ?? '') === String(effectiveInputs[k] ?? ''));
      });
    }

    function currentEffectiveInputsMap() {
      const map = {};
      for (const inp of draftState?.view_inputs || []) {
        map[inp.key] = String(inp.default ?? '');
      }
      for (const [k, v] of Object.entries(trialOverrides || {})) {
        if (v !== undefined && v !== null) map[k] = String(v);
      }
      return map;
    }

    async function runStepLiveTrial(step, { downstream = false } = {}) {
      if (!draftState || !step || trialRunning) return;
      if (pendingRetrialInfo?.stepId === step.id) pendingRetrialInfo = null;
      $('bottom-dock')?.classList.remove('collapsed');
      if ($('bd-toggle-btn')) $('bd-toggle-btn').textContent = '收起 ▾';
      if (!transport.connected) {
        showToast('未连接作者宿主，无法发起真实试跑');
        return;
      }

      trialRunning = true;
      renderPanels();
      try {
        const defaultInputs = {};
        for (const inp of draftState.view_inputs || []) {
          defaultInputs[inp.key] = inp.default ?? '';
        }
        const overrides = {};
        for (const [k, v] of Object.entries(trialOverrides || {})) {
          if (v !== undefined && v !== null) overrides[k] = String(v);
        }
        const res = await transport.invoke({
          op: 'author_step_trial',
          step_id: step.id,
          card: draftState.card,
          default_inputs: defaultInputs,
          overrides,
          preset_id: activePreset?.id || undefined,
          preset: activePreset || undefined,
          stop_after: activePreset?.stop_after || undefined,
          downstream,
          auto_upstream: true
        });
        if (res?.error?.code === 'trial.no_bindings') {
          hasBindings = false;
          showToast('尚未连接真实执行工具（bindings.json），可点右侧按钮让 AI 自动接入');
          trialRunning = false;
          refreshAll({ keepPositions: true, selectedId: step.id });
          return;
        }
        if (res?.trial_id) {
          hasBindings = true;
          let focusSid = step.id;
          // 若本次向下级联跑了多个步骤，把每个跑到的步骤产出都缓存到对应节点，并优先聚焦到待接力节点或最后一步！
          const ranSteps = Array.isArray(res.steps) ? res.steps.filter((s) => s && !String(s.variant || '').startsWith('skipped_by_preset')) : [];
          if (ranSteps.length > 1) {
            ranSteps.forEach((st) => {
              if (!st.step_id) return;
              const perDetail = { ...res, step_id: st.step_id, steps: [st] };
              insertTrialRun(st.step_id, testDockPort.buildRealTrialRun(perDetail, { timeStr: nowTime() }));
            });
            focusSid = res.awaiting_human_step || ranSteps[ranSteps.length - 1]?.step_id || step.id;
          } else {
            const run = testDockPort.buildRealTrialRun(res, { timeStr: nowTime() });
            insertTrialRun(step.id, run);
            if (res.awaiting_human_step) focusSid = res.awaiting_human_step;
          }
          lastSeenTrialId = res.trial_id;
          trialImageIdx = 0;
          testDetailIdx = null;
          selectedTraceItemId = null;
          testSourceFilter = null;
          const focusTitle = getStepMeta()?.[focusSid]?.title || focusSid;
          addLocalSystemMessage({
            sender: '真实试跑舞台',
            stepId: focusSid,
            trialId: res.trial_id,
            text: res.awaiting_human_step
              ? `✋ ${res.trial_id} 已到达人工接力节点「${focusTitle}」，等待回传外部生成素材后继续下游`
              : `${res.ok ? '✓' : '✗'} ${res.trial_id}（${focusSid}${downstream ? ' 向下级联' : ''}，${res.elapsed_ms ?? 0}ms${(res.images || []).length ? `，${res.images.length} 张预览图` : ''}）`
          });
          showToast(
            res.awaiting_human_step
              ? `✋ 已到达「${focusTitle}」，请在下方接力工作台复制提示词并回传素材`
              : (res.ok ? `${res.trial_id} 真实试跑完成` : `${res.trial_id} 报错（已在试跑台展示真实日志）`)
          );
          trialRunning = false;
          refreshAll({ keepPositions: true, selectedId: focusSid });
          void loadRelayStateForStep(focusSid);
          return;
        } else {
          showToast(`试跑未启动：${res?.error?.message || '未知错误'}`);
        }
      } catch (err) {
        showToast(`试跑异常：${err?.message || err?.code || '请求失败'}`);
      } finally {
        trialRunning = false;
        refreshAll({ keepPositions: true, selectedId: step.id });
      }
    }

    function syncRightTabButtons() {
      const tabs = $('rail-channel-tabs');
      if (!tabs) return;
      for (const btn of tabs.querySelectorAll('button')) {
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
      if (type === 'settings' && settingsTab === 'drivers') loadDriversFromHost();
      if (type === 'runtime-mirror') loadCreatorInstances();
      renderActiveModal();
    }

    async function handleChatSend() {
      if ((liveTurn || turnInFlight) && activeSession) {
        await transport.invoke({ op: 'agent_prompt_cancel', session_id: activeSession.session_id }).catch(() => {});
        liveTurn = null;
        turnInFlight = false;
        if (activeSession.status === 'running') activeSession.status = 'ready';
        renderAgentPane();
        showToast('已发送中止信号');
        return;
      }

      const inp = $('chat-input');
      const text = inp.value.trim();
      if (!text) return;
      closeSlashPalette();
      inp.value = '';
      autoResizeChatInput();
      const ctx = pickedContext;
      const atts = [...pendingAttachments];
      const annIds = [...pendingAnnotationIds];
      pickedContext = null;
      pendingAttachments = [];
      pendingAnnotationIds = [];
      stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});

      // 原生 `/` 宿主命令本地拦截（/usage /sessions /model /mode /login /logout /status /clear /help /resume），零 Token 消耗
      if (!ctx && !atts.length && !annIds.length && text.startsWith('/')) {
        const handledLocally = await runSlashCommand(text);
        if (handledLocally) return;
      }

      const step = getSelectedStep();
      const prevBranchId = branchStore?.activeBranchId;
      const prevCommitId = branchStore?.activeCommitId;

      // 0ms 本地快捷视图/边界动作
      if (!ctx && !atts.length && !annIds.length && (text.includes('运行台视角') || text.includes('预览交付'))) {
        openModal('runtime-mirror');
        addLocalSystemMessage({ sender: '设计台快捷指令', text: '已打开「👁 运行台视角」实时镜像。' });
        return;
      }
      if (!ctx && !atts.length && !annIds.length && draftState && (text.startsWith('锁死参数') || text === '将全部参数改为开放给运行台')) {
        const toPublic = text.includes('开放给运行台');
        const targetInp = (draftState.view_inputs || []).find((v) => text.includes(v.label) || text.includes(v.key));
        let changed = 0;
        (draftState.view_inputs || []).forEach((v) => {
          if (!targetInp || v.key === targetInp.key) {
            if (Boolean(v.public) !== toPublic) { v.public = toPublic; changed += 1; }
          }
        });
        const snap = recordAutoSnapshot('快捷边界指令', 'ai', `${toPublic ? '开放' : '锁死'}参数边界`, [`修改 ${changed} 项参数公开状态`]);
        markDirty();
        refreshAll({ keepPositions: true });
        addLocalSystemMessage({
          sender: '设计台快捷指令',
          stepId: step?.id,
          text: `已将 ${changed} 个参数改为「${toPublic ? '开放给运行台' : '作者锁死'}」。`,
          rollbackRef: snap ? { branchId: prevBranchId, commitId: prevCommitId } : null
        });
        return;
      }

      // 正式路由到 C3e 代理驱动与会话宿主
      // 先为发送前的当前分支锁住精确检查点与消息缓存：如果 AI 本轮修改了流程并自动建新分支，旧分支将稳稳停在本句之前！
      const preSendBranchId = branchStore?.activeBranchId || null;
      const preSendCutoff = lastServerMessageId(chatMessages);
      const preSendMessages = cloneBranchMessagesCache(chatMessages);
      if (branchStore && activeSession) {
        const curBr = branchStore.branches?.find((b) => b.id === preSendBranchId) || branchStore.branches?.[0];
        if (curBr) {
          if (!curBr.cutoffMessageId) curBr.cutoffMessageId = preSendCutoff;
          curBr.sessionId = curBr.sessionId || activeSession.session_id;
          curBr.sourceSessionId = curBr.sourceSessionId || activeSession.session_id;
          curBr.conversationRootId = curBr.conversationRootId || getRootConversationId(activeSession);
          curBr.cachedMessages = preSendMessages;
          curBr.messageCount = countMeaningfulMessages(preSendMessages);
          if (curBr.commits?.[0] && !curBr.commits[0].cutoffMessageId) {
            curBr.commits[0].cutoffMessageId = preSendCutoff;
          }
          persistBranchStore();
        }
      }
      const optimisticId = `u-${Date.now()}`;
      chatMessages.push({
        id: optimisticId,
        role: 'user',
        sender: '我',
        driver_id: activeDriverId,
        text: ctx ? `[🎯 ${ctx.type}：${ctx.label}]\n${text}` : text,
        attachments: atts,
        time: shortTime()
      });
      if (activeSession) {
        const snip = text.replace(/\s+/g, ' ').trim().slice(0, 96);
        activeSession.last_user_message = snip;
        upsertSessionInList(activeSession);
      }
      turnInFlight = true;
      liveTurn = { sender: getActiveDriver()?.manifest?.name || activeDriverId, text: '', thinking: '', tools: [], startedAt: Date.now() };
      agentViewMode = 'agent';
      renderAgentPane();

      try {
        const sess = await ensureSessionStarted();
        const res = await transport.invoke({
          op: 'agent_prompt_send',
          session_id: sess.session_id,
          text,
          picked_context: ctx,
          annotation_ids: annIds,
          attachments: atts,
          draft_snapshot: draftState,
          preset_snapshot: activePreset,
          latest_trial_id: lastSeenTrialId || '',
          builtin_llm: activeDriverId === 'cf-builtin' && settings.baseUrl && settings.apiKey ? {
            protocol: settings.protocol,
            base_url: settings.baseUrl,
            api_key: settings.apiKey,
            model: settings.model,
            temperature: settings.temperature
          } : null,
          ...cardContextParams()
        });
        liveTurn = null;
        turnInFlight = false;
        if (res?.ok) {
          activeSession = res.session || activeSession;
          upsertSessionInList(activeSession);
          if (res.user_message) {
            const optIdx = chatMessages.findIndex((m) => m.id === optimisticId);
            if (optIdx >= 0) chatMessages[optIdx] = res.user_message;
          }
          if (res.message) {
            const existingIdx = chatMessages.findIndex((m) => m.id === res.message.id);
            if (existingIdx >= 0) chatMessages[existingIdx] = res.message;
            else chatMessages.push(res.message);
          }
          applyCheckpointsPayload(res);
          await pollAgentBridge(false);
          updateActiveBranchCutoff(res.message?.id || res.user_message?.id || lastServerMessageId(chatMessages), activeSession?.last_user_message || text);
          renderAgentPane();
        } else {
          const errMsg = res?.error?.message || '代理执行失败';
          if (activeSession) {
            activeSession.status = 'disconnected';
            activeSession.last_error = errMsg;
          }
          addLocalSystemMessage({ sender: '代理宿主告警', text: `⚠ ${errMsg}` });
        }
      } catch (err) {
        liveTurn = null;
        turnInFlight = false;
        const msg = err?.message || err?.code || '请求异常';
        if (activeSession) {
          activeSession.status = 'disconnected';
          activeSession.last_error = msg;
        }
        addLocalSystemMessage({ sender: '代理宿主告警', text: `⚠ 发送失败：${msg}` });
      }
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
        if (activePreset) {
          if (!activePreset.inputs || typeof activePreset.inputs !== 'object') activePreset.inputs = {};
          activePreset.inputs[key] = String(val);
          presetDirty = true;
        }
        // 与底部试跑联动：在预设微流程中切换参数时，同步清空该项旧的临时覆盖，保证试跑立刻使用新值
        if (Object.hasOwn(trialOverrides, key)) delete trialOverrides[key];
        markDirty();

        const selected = getSelectedStep();
        const ownerStep = (selected && Object.values(selected.args || {}).some((r) => r && r.input === key))
          ? selected
          : (draftState?.card?.steps || []).find((s) => Object.values(s.args || {}).some((r) => r && r.input === key)) || selected;

        if (ownerStep && transport.connected && hasBindings) {
          const effInputs = currentEffectiveInputsMap();
          const cachedIdx = findMatchingCachedTrialIndex(ownerStep, effInputs);
          if (cachedIdx >= 0) {
            // 0 秒命中同参数历史真试跑缓存，直接秒切真结果，不重复渲染/不重花钱！
            activeTestIndex[ownerStep.id] = cachedIdx;
            pendingRetrialInfo = null;
            clearTimeout(retrialDebounceTimer);
            refreshAll({ keepPositions: true, selectedId: ownerStep.id });
            showToast(`⚡ 已命中历史真试跑缓存（${inp.label || key} = ${val}），0 秒切换真结果`);
            return;
          }

          const latestRun = (stepTests[ownerStep.id] || []).find((r) => r?.isRealTrial);
          const lastMs = latestRun?.elapsedMs ?? 0;
          const isFast = !latestRun || lastMs <= FAST_RETRIAL_THRESHOLD_MS;

          if (autoRetrialOnChange && isFast && !trialRunning) {
            pendingRetrialInfo = null;
            clearTimeout(retrialDebounceTimer);
            refreshAll({ keepPositions: true, selectedId: ownerStep.id });
            showToast(`⚡ 已切换「${inp.label || key} = ${val}」，正在复用上游真试跑…`);
            retrialDebounceTimer = setTimeout(() => {
              void runStepLiveTrial(ownerStep, { downstream: false });
            }, 350);
            return;
          }

          // 重型慢步（> 5s，如 24fps 视频渲染）或关闭自动重跑时，亮出醒目一键复用上游重跑条，防连点卡顿
          pendingRetrialInfo = {
            stepId: ownerStep.id,
            key,
            label: inp.label || key,
            value: String(val),
            lastElapsedMs: lastMs
          };
        }
        refreshAll({ keepPositions: true });
      },
      onToggleAutoRetrial(next) {
        autoRetrialOnChange = Boolean(next);
        try { localStorage.setItem(AUTO_RETRIAL_KEY, autoRetrialOnChange ? '1' : '0'); } catch {}
        renderPanels();
        showToast(autoRetrialOnChange ? '⚡ 已开启：改完轻步骤自动复用上游真重跑' : '已关闭自动重跑，改为手动一键重跑');
      },
      onTriggerPendingRetrial(stepId) {
        const target = (draftState?.card?.steps || []).find((s) => s.id === stepId) || getSelectedStep();
        if (target) {
          pendingRetrialInfo = null;
          void runStepLiveTrial(target, { downstream: false });
        }
      },
      onToggleGate(stepId) {
        const g = draftState?.gates?.[stepId];
        if (!g) return;
        g.enabled = !g.enabled;
        const ps = ensureStepPresetEntry(stepId);
        if (ps) {
          ps.gate = { ...(ps.gate || {}), enabled: g.enabled, label: g.label, timeoutPolicy: g.timeoutPolicy };
          presetDirty = true;
        }
        const stTitle = getStepMeta()[stepId]?.title || stepId;
        recordAutoSnapshot('流程调整', 'user', `${g.enabled ? '开启' : '关闭'}停顿 · ${stTitle}`, [`${stTitle} 停顿确认`], null, `${g.enabled ? '在' : '取消在'}「${stTitle}」执行后停顿等待人工确认`);
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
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
          const ps = ensureStepPresetEntry(stepId);
          if (ps) {
            ps.gate = { ...(ps.gate || {}), enabled: draftState.gates[stepId].enabled, timeoutPolicy: val };
            presetDirty = true;
          }
          markDirty();
          renderPanels();
        }
      },
      onSelectSubstep(subId) {
        selectedSubstepId = subId || null;
        renderPanels();
      },
      onSelectTraceItem(itemId, opts = {}) {
        selectedTraceItemId = itemId || null;
        if (opts && opts.openModal) {
          workbenchTab = 'trace';
          openModal('test-workbench');
          return;
        }
        renderPanels();
      },
      onCloseTraceItem() {
        selectedTraceItemId = null;
        renderPanels();
      },
      onCloseNodePopover() {
        closeNodePopover();
      },
      onSetWorkbenchTab(tab) {
        workbenchTab = tab || 'trace';
        renderActiveModal();
      },
      onSelectStepId(stepId) {
        if (stepId) canvas.select(stepId);
      },
      onSelectPreset(pid) {
        selectPresetById(pid);
        const found = presetsDoc?.presets?.find((p) => p.id === pid);
        if (found) showToast(`🎯 已切换至策略预设「${found.name}」`);
      },
      onSelectStepMode(stepId, modeId, disabledNodes) {
        const ps = ensureStepPresetEntry(stepId);
        if (!ps) return;
        ps.mode = modeId;
        if (Array.isArray(disabledNodes)) {
          ps.disabled_substeps = [...disabledNodes];
        }
        presetDirty = true;
        const modes = loadedXray?.steps?.[stepId]?.internal_flow?.modes || [];
        const stTitle = getStepMeta()[stepId]?.title || stepId;
        const modeLbl = modes.find((m) => m.id === modeId)?.label || modeId;
        recordAutoSnapshot('流程调整', 'user', `做法改为「${modeLbl}」`, [`${stTitle}: ${modeLbl}`], null, `将「${stTitle}」的处理做法切换为「${modeLbl}」`);
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
      },
      onToggleSubstepEnabled(stepId, nodeId) {
        const ps = ensureStepPresetEntry(stepId);
        if (!ps) return;
        const cur = Array.isArray(ps.disabled_substeps) ? [...ps.disabled_substeps] : [];
        const idx = cur.indexOf(nodeId);
        if (idx >= 0) cur.splice(idx, 1);
        else cur.push(nodeId);
        ps.disabled_substeps = cur;
        presetDirty = true;
        const nodes = loadedXray?.steps?.[stepId]?.internal_flow?.nodes || [];
        const stTitle = getStepMeta()[stepId]?.title || stepId;
        const nodeLbl = nodes.find((n) => n.id === nodeId)?.label || nodeId;
        recordAutoSnapshot('流程调整', 'user', `${idx >= 0 ? '开启' : '跳过'}「${nodeLbl}」`, [`${stTitle}/${nodeLbl}`], null, `在「${stTitle}」中${idx >= 0 ? '恢复执行' : '设为跳过'}子环节「${nodeLbl}」`);
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
      },
      onUpdateStepGuidance(stepId, text) {
        const ps = ensureStepPresetEntry(stepId);
        if (!ps) return;
        ps.guidance = String(text || '');
        presetDirty = true;
        const stTitle = getStepMeta()[stepId]?.title || stepId;
        recordAutoSnapshot('流程调整', 'user', `调整口径 · ${stTitle}`, [`${stTitle} AI 口径`], null, `微调了「${stTitle}」的 AI 写作/生成要求`);
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
      },
      onToggleStopAfter(stepId) {
        if (!activePreset) return;
        const turningOn = activePreset.stop_after !== stepId;
        activePreset.stop_after = turningOn ? stepId : null;
        if (!turningOn && activePreset.steps) {
          for (const cfg of Object.values(activePreset.steps)) {
            if (cfg && cfg.enabled === false) cfg.enabled = true;
          }
        }
        presetDirty = true;
        const stTitle = getStepMeta()[stepId]?.title || stepId;
        recordAutoSnapshot('流程调整', 'user', turningOn ? `止步于「${stTitle}」` : '恢复全链路执行', [`stop_after=${activePreset.stop_after || 'all'}`], null, turningOn ? `设置流程跑到「${stTitle}」后提前交付` : '恢复完整运行全部下游步骤');
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
      },
      onUpdatePresetMeta(patch = {}, { silent = false } = {}) {
        if (!activePreset) return;
        if (typeof patch.name === 'string') {
          activePreset.name = patch.name.trim() || activePreset.name;
          const inDoc = (presetsDoc?.presets || []).find((p) => p.id === activePreset.id);
          if (inDoc) inDoc.name = activePreset.name;
        }
        if (typeof patch.purpose === 'string') {
          activePreset.purpose = patch.purpose;
          const inDoc = (presetsDoc?.presets || []).find((p) => p.id === activePreset.id);
          if (inDoc) inDoc.purpose = activePreset.purpose;
        }
        if (Object.hasOwn(patch, 'stop_after')) {
          activePreset.stop_after = patch.stop_after || null;
        }
        if (typeof patch.schedule_hint === 'string') {
          if (!activePreset.execution || typeof activePreset.execution !== 'object') activePreset.execution = {};
          activePreset.execution.schedule_hint = patch.schedule_hint;
        }
        presetDirty = true;
        markDirty();
        if (silent) {
          syncPresetTopbar(getCurrentPresetPlan());
        } else {
          refreshAll({ keepPositions: true });
        }
      },
      onUpdatePresetInput(key, val) {
        if (!activePreset) return;
        if (!activePreset.inputs || typeof activePreset.inputs !== 'object') activePreset.inputs = {};
        activePreset.inputs[key] = String(val);
        const inp = (draftState?.view_inputs || []).find((v) => v.key === key);
        if (inp) inp.default = String(val);
        if (Object.hasOwn(trialOverrides, key)) delete trialOverrides[key];
        presetDirty = true;
        markDirty();
        refreshAll({ keepPositions: true });
      },
      onRunPresetWorkflow() {
        const plan = getCurrentPresetPlan();
        const firstActiveId = plan?.active_steps?.[0] || draftState?.card?.steps?.[0]?.id;
        const target = (draftState?.card?.steps || []).find((s) => s.id === firstActiveId) || getSelectedStep();
        closeModal();
        if (target) {
          canvas.select(target.id);
          void runStepLiveTrial(target, { downstream: true });
        }
      },
      onToggleStepBypass(stepId) {
        const ps = ensureStepPresetEntry(stepId);
        if (!ps) return;
        ps.enabled = ps.enabled === false;
        presetDirty = true;
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
      },
      onRestoreStepInPreset(stepId) {
        if (!activePreset) return;
        const plan = getCurrentPresetPlan();
        const reason = plan?.steps?.[stepId]?.skip_reason;
        if (reason === 'stop_after') {
          activePreset.stop_after = null;
        }
        const ps = ensureStepPresetEntry(stepId);
        if (ps) ps.enabled = true;
        presetDirty = true;
        markDirty();
        refreshAll({ keepPositions: true, selectedId: stepId });
        showToast('✓ 已在当前预设恢复执行本节点');
      },
      async onSaveActivePreset(setDefault = false) {
        if (!activePreset || !draftState?.card?.id) return;
        if (!transport.connected) {
          showToast('未连接作者宿主，无法持久化 presets.json');
          return;
        }
        try {
          const res = await transport.invoke({
            op: 'author_preset_upsert',
            card_id: draftState.card.id,
            card: draftState.card,
            preset: activePreset,
            set_default: Boolean(setDefault)
          });
          if (res?.ok && res.presets_doc) {
            presetsDoc = shellImpl.normalizePresetsDoc(res.presets_doc, draftState.card, draftState.view_inputs);
            if (loadedXray) loadedXray.presets_doc = presetsDoc;
            presetDirty = false;
            refreshAll({ keepPositions: true });
            showToast(`💾 已保存预设「${activePreset.name}」到 presets.json`);
          } else {
            showToast(`保存预设失败：${res?.error?.message || '校验未通过'}`);
          }
        } catch (err) {
          showToast(`保存预设异常：${err?.message || '请求失败'}`);
        }
      },
      async onSaveAsNewPreset(name, purpose) {
        if (!activePreset || !draftState?.card?.id) return;
        const baseSlug = shellImpl.slugifyPresetId(name);
        const existingIds = new Set((presetsDoc?.presets || []).map((p) => p.id));
        let pid = baseSlug;
        let n = 2;
        while (existingIds.has(pid)) { pid = `${baseSlug}-${n}`; n += 1; }
        const plan = getCurrentPresetPlan();
        const nextPreset = {
          ...JSON.parse(JSON.stringify(activePreset)),
          id: pid,
          name: name.trim(),
          purpose: purpose || activePreset.purpose || '',
          badge: plan?.summary_text || activePreset.badge || '自定义策略'
        };
        if (!transport.connected) {
          presetsDoc.presets.push(nextPreset);
          selectPresetById(pid);
          return;
        }
        try {
          const res = await transport.invoke({
            op: 'author_preset_upsert',
            card_id: draftState.card.id,
            card: draftState.card,
            preset: nextPreset,
            set_default: false
          });
          if (res?.ok && res.presets_doc) {
            presetsDoc = shellImpl.normalizePresetsDoc(res.presets_doc, draftState.card, draftState.view_inputs);
            if (loadedXray) loadedXray.presets_doc = presetsDoc;
            selectPresetById(pid);
            showToast(`✓ 已新建策略预设「${nextPreset.name}」`);
          } else {
            showToast(`新建预设失败：${res?.error?.message || '校验未通过'}`);
          }
        } catch (err) {
          showToast(`新建预设异常：${err?.message || '请求失败'}`);
        }
      },
      async onSetDefaultPreset(pid) {
        const target = (presetsDoc?.presets || []).find((p) => p.id === pid);
        if (!target || !draftState?.card?.id || !transport.connected) return;
        try {
          const res = await transport.invoke({
            op: 'author_preset_upsert',
            card_id: draftState.card.id,
            card: draftState.card,
            preset: target,
            set_default: true
          });
          if (res?.ok && res.presets_doc) {
            presetsDoc = shellImpl.normalizePresetsDoc(res.presets_doc, draftState.card, draftState.view_inputs);
            if (loadedXray) loadedXray.presets_doc = presetsDoc;
            refreshAll({ keepPositions: true });
            showToast(`✓ 已将「${target.name}」设为默认预设`);
          }
        } catch {}
      },
      async onDeletePreset(pid) {
        if (!draftState?.card?.id || !transport.connected) return;
        try {
          const res = await transport.invoke({
            op: 'author_preset_delete',
            card_id: draftState.card.id,
            card: draftState.card,
            preset_id: pid
          });
          if (res?.ok && res.presets_doc) {
            presetsDoc = shellImpl.normalizePresetsDoc(res.presets_doc, draftState.card, draftState.view_inputs);
            if (loadedXray) loadedXray.presets_doc = presetsDoc;
            if (activePresetId === pid) selectPresetById(presetsDoc.default_preset_id);
            else refreshAll({ keepPositions: true });
            showToast('已删除该预设');
          } else {
            showToast(`删除失败：${res?.error?.message || '至少保留 1 个预设'}`);
          }
        } catch {}
      },
      onSetPresetModalTab(tab) {
        presetModalTab = tab || 'presets';
        if (presetModalTab === 'instances') loadCreatorInstances();
        renderActiveModal();
      },
      async onCreateInstanceFromPreset(triggerChoice) {
        if (!draftState?.card?.id || !transport.connected) return;
        const trig = String(triggerChoice || 'manual').startsWith('interval:')
          ? { kind: 'interval', interval_secs: Number(String(triggerChoice).split(':')[1]) || 3600 }
          : { kind: 'manual' };
        const inputs = currentEffectiveInputsMap();
        const title = `${draftState.card.title || draftState.card.id} · ${activePreset?.name || '默认'}`;
        try {
          const res = await transport.invoke({
            op: 'instance_create',
            card_id: draftState.card.id,
            title,
            inputs,
            trigger: trig
          });
          if (res?.instance || res?.ok !== false) {
            showToast(`✓ 已按预设「${activePreset?.name || '默认'}」创建定时实例`);
            await loadCreatorInstances();
          } else {
            showToast(`创建实例失败：${res?.error?.message || '请确认已配置运行绑定'}`);
          }
        } catch (err) {
          showToast(`创建实例失败：${err?.message || err?.code || '请求异常'}`);
        }
      },
      async onWakeCreatorInstance(instanceId) {
        if (!transport.connected || !instanceId) return;
        try {
          await transport.invoke({ op: 'instance_wake', instance_id: instanceId });
          showToast('▶ 已唤醒实例开始运行一轮');
          await loadCreatorInstances();
        } catch (err) {
          showToast(`唤醒失败：${err?.message || err?.code || '实例忙或未就绪'}`);
        }
      },
      async onToggleCreatorInstancePause(instanceId, pause) {
        if (!transport.connected || !instanceId) return;
        try {
          await transport.invoke({ op: pause ? 'instance_pause' : 'instance_resume', instance_id: instanceId });
          showToast(pause ? '已暂停定时实例' : '已恢复定时实例');
          await loadCreatorInstances();
        } catch (err) {
          showToast(`操作失败：${err?.message || err?.code || '异常'}`);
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
        if (step) runStepLiveTrial(step, { downstream: false });
      },
      onRunDownstreamTrial() {
        const step = getSelectedStep();
        if (step) runStepLiveTrial(step, { downstream: true });
      },
      onSelectTrialImageIndex(i) { trialImageIdx = i; renderPanels(); },
      onSetTrialCompareMode(mode) { trialCompareMode = mode; renderPanels(); },
      onSetTrialOverlayAlpha(val) { trialOverlayAlpha = val; renderPanels(); },
      onSetTrialZoom(z) { trialZoom = z; renderActiveModal(); },
      onOpenTrialFullscreen() { trialZoom = 'fit'; openModal('trial-fullscreen'); },
      async onAnnotateTrial(trialId, imageIndex, bbox, note) {
        if (!transport.connected) return;
        try {
          const res = await transport.invoke({
            op: 'author_trial_annotate',
            trial_id: trialId,
            image_index: imageIndex,
            bbox,
            note,
            author: 'author'
          });
          if (res?.ok) {
            await hydrateTrialById(trialId, res.annotation?.step_id);
            const aid = res.annotation?.id;
            if (aid && !pendingAnnotationIds.includes(aid)) pendingAnnotationIds.push(aid);
            addLocalSystemMessage({
              sender: '人工框选批注',
              stepId: res.annotation?.step_id,
              trialId,
              text: `[${trialId} · ${aid}] 已标记区域并自动附到下方输入框：“${note}”`
            });
            showToast(`已保存批注 ${aid} 并挂入输入框，直接发送即可让 AI 修复`);
          } else {
            showToast(`批注失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`批注异常：${err?.message || '请求失败'}`);
        }
      },
      async onPromoteTrial(trialId, stepId) {
        if (!transport.connected) return;
        const reason = typeof window !== 'undefined' && window.prompt
          ? window.prompt(`将 ${trialId}（${stepId}）转正为锁定版本并写入 CHANGELOG.md，请填写确认原因：`, '人工画面复检确认通过')
          : '人工画面复检确认通过';
        if (!reason || !reason.trim()) return;
        try {
          const res = await transport.invoke({
            op: 'author_trial_promote',
            trial_id: trialId,
            step_id: stepId,
            reason: reason.trim(),
            approved_by: 'author'
          });
          if (res?.ok) {
            await hydrateTrialById(trialId, stepId);
            addLocalSystemMessage({
              sender: '版本转正中心',
              cls: 'from-mcp',
              stepId,
              trialId,
              text: `🔒 已将 ${trialId} 转正锁定为 ${stepId} v${res.promoted?.version || 1}（原因：${reason.trim()}），已写入 CHANGELOG.md。`
            });
            showToast(`🔒 已锁定 ${stepId} v${res.promoted?.version || 1}`);
          } else {
            showToast(`转正失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`转正异常：${err?.message || '请求失败'}`);
        }
      },
      onToggleTestSourceFilter(key) { testSourceFilter = testSourceFilter === key ? null : key; renderPanels(); },
      onOpenTestDetail(idx) { testDetailIdx = idx; renderPanels(); },
      onCloseTestDetail() { testDetailIdx = null; renderPanels(); },
      onSetTestDetailView(mode) { testDetailView = mode; renderPanels(); },
      onSelectTestRunIndex(i) {
        const step = getSelectedStep();
        if (!step) return;
        activeTestIndex[step.id] = i;
        testDetailIdx = null;
        selectedTraceItemId = null;
        renderPanels();
      },
      onSendItemToAi(item, stepId) {
        pickedContext = { type: '真实产出条目', label: item.title, value: item.provenance, step: stepId, json: JSON.stringify(item.raw || item, null, 2) };
        stewardPort.renderPickedSlot($('picked-composer-slot'), pickedContext, () => {
          pickedContext = null;
          stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});
        });
        if (agentCollapsed) setAgentCollapsed(false);
        $('chat-input').focus();
        showToast('已把该条目带入左侧 AI 输入框');
      },
      onUpdateTrialOverride(key, val) {
        trialOverrides[key] = val;
      },
      async onToggleStaticProbe() {
        showStaticProbe = !showStaticProbe;
        if (showStaticProbe) {
          const step = getSelectedStep();
          if (step) await runStepContractProbe(step);
        } else {
          renderPanels();
        }
      },
      onAskAiConnectTools(step) {
        if (agentCollapsed) setAgentCollapsed(false);
        const inp = $('chat-input');
        const stepName = step?.id || '当前步骤';
        if (inp) {
          inp.value = `请帮我检查当前卡带「${draftState?.card?.title || draftState?.card?.id || ''}」，补齐可真实运行的 Python MCP 工具与 bindings.json 绑定，并立刻调用 cf_step_trial 真实试跑步骤 ${stepName} 让我看到真实数据。`;
          autoResizeChatInput();
          void handleChatSend();
        }
      },
      onSendTrialToAi(curRun, step, isError) {
        if (agentCollapsed) setAgentCollapsed(false);
        const stepId = step?.id || curRun?.stepId || '';
        const payload = isError
          ? { trial_id: curRun.trialId, error_code: curRun.errorCode, error_message: curRun.errorMessage, stderr: (curRun.stderrTail || '').slice(0, 1200) }
          : { trial_id: curRun.trialId, step_id: stepId, summary: curRun.summaryTag, output_sample: curRun.primaryOutput };
        pickedContext = {
          type: isError ? '真实试跑报错' : '真实试跑产出',
          label: `${stepId} · ${curRun.trialId || ''}`,
          value: curRun.summaryTag || '',
          step: stepId,
          json: JSON.stringify(payload, null, 2).slice(0, 2600)
        };
        stewardPort.renderPickedSlot($('picked-composer-slot'), pickedContext, () => {
          pickedContext = null;
          stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});
        });
        const inp = $('chat-input');
        if (inp) {
          if (isError) {
            inp.value = `步骤 ${stepId} 真实试跑报错了，请根据报错日志直接修复并重新调用 cf_step_trial 跑通给我看。`;
            autoResizeChatInput();
            void handleChatSend();
          } else {
            inp.focus();
            showToast('已把本次真实产出带入左侧 AI，直接说你想怎么改即可');
          }
        }
      },
      async onOpenVault(vaultOrId, opts = {}) {
        const vaults = loadedXray?.attached_vaults || [];
        const vault = typeof vaultOrId === 'string'
          ? (vaults.find((x) => x.id === vaultOrId) || { id: vaultOrId, kind: 'datastore' })
          : vaultOrId;
        if (!vault?.id || !draftState?.card?.id) return;
        try {
          const res = await transport.invoke({
            op: 'author_vault_open',
            card_id: draftState.card.id,
            vault_id: vault.id
          });
          if (res?.ok) {
            activeVaultModal = res;
            const kind = res?.vault?.kind || vault.kind || '';
            if (kind === 'media_vault') {
              activeDatastoreState = null;
              activeDocsVaultState = null;
              activeMediaVaultState = {
                cardId: draftState.card.id,
                vaultId: vault.id,
                vault: res.vault || vault,
                category: opts?.category || 'all',
                lockedOnly: Boolean(opts?.lockedOnly),
                q: opts?.q || '',
                uploadCategory: (res.vault?.categories?.[0]) || 'character',
                dlOpen: false,
                dlItems: [],
                loading: true,
                data: null,
                pendingDeleteAssetId: null,
                lastError: ''
              };
              openModal('vault-workbench');
              void uiCallbacks.onMediaVaultQuery({});
            } else if (kind === 'docs_vault') {
              activeDatastoreState = null;
              activeMediaVaultState = null;
              const meta = res.docs_vault_meta || {};
              const files = Array.isArray(meta.files) ? meta.files : [];
              const first = meta.active_file || null;
              activeDocsVaultState = {
                cardId: draftState.card.id,
                vaultId: vault.id,
                vault: res.vault || vault,
                dir: meta.dir || vault.dir || '.',
                files,
                activeRelPath: first?.rel_path || files[0]?.rel_path || '',
                activeFile: first,
                mode: 'preview',
                q: '',
                loading: false,
                lastError: ''
              };
              openModal('vault-workbench');
            } else if (kind === 'datastore' || !res?.url) {
              activeMediaVaultState = null;
              activeDocsVaultState = null;
              activeDatastoreState = {
                cardId: draftState.card.id,
                vaultId: vault.id,
                vault: res.vault || vault,
                tab: opts?.tab === 'sources' ? 'sources' : 'records',
                table: opts?.table || '',
                q: opts?.q || '',
                source: opts?.source || '',
                flag: opts?.flag || '',
                highlightSourceId: opts?.highlightSourceId || '',
                loading: true,
                fetching: false,
                saving: false,
                data: null,
                selectedRowKey: null,
                draftSources: null,
                sourcesDirty: false,
                lastError: ''
              };
              openModal('vault-workbench');
              void uiCallbacks.onDatastoreQuery({});
            } else {
              activeDatastoreState = null;
              activeMediaVaultState = null;
              activeDocsVaultState = null;
              openModal('vault-workbench');
            }
          } else {
            showToast(`无法打开外挂仓：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`打开外挂仓异常：${err?.message || '请求失败'}`);
        }
      },
      async onDocsVaultSelectFile(relPath) {
        if (!activeDocsVaultState || !relPath || !transport.connected) return;
        activeDocsVaultState.activeRelPath = relPath;
        activeDocsVaultState.loading = true;
        activeDocsVaultState.lastError = '';
        renderActiveModal();
        try {
          const res = await transport.invoke({
            op: 'author_docs_vault_read',
            card_id: activeDocsVaultState.cardId,
            vault_id: activeDocsVaultState.vaultId,
            rel_path: relPath
          });
          if (!activeDocsVaultState) return;
          activeDocsVaultState.loading = false;
          if (res?.ok) {
            activeDocsVaultState.activeFile = res;
          } else {
            activeDocsVaultState.lastError = res?.error?.message || '读取文档失败';
          }
          renderActiveModal();
        } catch (err) {
          if (activeDocsVaultState) {
            activeDocsVaultState.loading = false;
            activeDocsVaultState.lastError = err?.message || '读取文档异常';
            renderActiveModal();
          }
        }
      },
      onDocsVaultSetMode(mode) {
        if (!activeDocsVaultState) return;
        activeDocsVaultState.mode = mode === 'raw' ? 'raw' : 'preview';
        renderActiveModal();
      },
      onDocsVaultSearch(q) {
        if (!activeDocsVaultState) return;
        activeDocsVaultState.q = String(q || '');
        renderActiveModal();
      },
      onOpenLocalFile(rawPath, reveal = false) {
        return agentCallbacks.onOpenLocalFile(rawPath, reveal);
      },
      onOpenExternalUrl(url) {
        if (!url || !/^https?:\/\//i.test(url)) return;
        try {
          window.open(url, '_blank', 'noopener,noreferrer');
        } catch {
          showToast(`请在浏览器打开：${url}`);
        }
      },
      // ==================== 平台原生人工接力（human_relay）交互回调 ====================
      async onRelayScanDownloads({ stepId, mediaKind, targetItemId } = {}) {
        if (!transport.connected) return;
        relayDownloadsScan = {
          ...(relayDownloadsScan || {}),
          open: true,
          loading: true,
          stepId: stepId || getSelectedStep()?.id || '',
          mediaKind: mediaKind || 'all',
          targetItemId: targetItemId || relayDownloadsScan?.targetItemId || '',
          error: ''
        };
        renderPanels();
        try {
          const res = await transport.invoke({
            op: 'author_relay_scan_downloads',
            media_kind: mediaKind || 'all',
            limit: 20
          });
          if (res?.ok) {
            relayDownloadsScan = {
              open: true,
              loading: false,
              stepId: stepId || getSelectedStep()?.id || '',
              mediaKind: mediaKind || 'all',
              targetItemId: targetItemId || relayDownloadsScan?.targetItemId || '',
              downloadsDir: res.downloads_dir || '',
              items: Array.isArray(res.items) ? res.items : [],
              error: ''
            };
          } else {
            relayDownloadsScan = {
              ...(relayDownloadsScan || {}),
              open: true,
              loading: false,
              items: [],
              error: res?.error?.message || '扫描下载目录失败'
            };
          }
        } catch (err) {
          relayDownloadsScan = {
            ...(relayDownloadsScan || {}),
            open: true,
            loading: false,
            items: [],
            error: err?.message || '扫描异常'
          };
        }
        renderPanels();
      },
      onRelaySetDownloadTarget(itemId) {
        if (relayDownloadsScan) {
          relayDownloadsScan.targetItemId = itemId;
          renderPanels();
        }
      },
      onRelayCloseDownloads() {
        relayDownloadsScan = null;
        renderPanels();
      },
      async onRelayAttachDownload(stepId, itemId, dlItem, vaultId) {
        const cardId = draftState?.card?.id || '';
        if (!transport.connected || !cardId || !stepId || !itemId || !dlItem?.path) return;
        try {
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: itemId,
            source_path: dlItem.path,
            status: 'approved',
            vault_id: vaultId || undefined
          });
          if (res?.ok) {
            relayStatesByStep[stepId] = res;
            // 自动把 Downloads 目标槽位推进到下一个空槽，连续点选超顺手！
            const runs = stepTests[stepId] || [];
            const outItems = runs[activeTestIndex[stepId] || 0]?.primaryOutput?.relay_items || [];
            const nextEmpty = outItems.find((it) => !(res.items?.[it.id]?.exists && res.items?.[it.id]?.file_path));
            if (relayDownloadsScan) {
              relayDownloadsScan.targetItemId = nextEmpty ? nextEmpty.id : itemId;
            }
            showToast(`✓ 已从下载目录填入「${dlItem.name}」并标记满意`);
            renderPanels();
          } else {
            showToast(`填入失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`填入异常：${err?.message || '请求失败'}`);
        }
      },
      async onRelayBatchFillDownloads(stepId, pairs, vaultId) {
        const cardId = draftState?.card?.id || '';
        if (!transport.connected || !cardId || !stepId || !Array.isArray(pairs) || !pairs.length) return;
        let okCount = 0;
        let lastState = null;
        for (const p of pairs) {
          if (!p?.itemId || !p?.dlItem?.path) continue;
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: p.itemId,
            source_path: p.dlItem.path,
            status: 'approved',
            vault_id: vaultId || undefined
          }).catch(() => null);
          if (res?.ok) {
            okCount += 1;
            lastState = res;
          }
        }
        if (lastState) {
          relayStatesByStep[stepId] = lastState;
          relayDownloadsScan = null;
          showToast(`⚡ 已按顺序批量填入 ${okCount} 个最新下载素材！`);
          renderPanels();
        }
      },
      async onRelayUploadFile(stepId, itemId, file, vaultId) {
        const cardId = draftState?.card?.id || '';
        if (!transport.connected || !cardId || !stepId || !itemId || !file) return;
        showToast(`正在导入 ${file.name}…`);
        try {
          const b64 = await readFileAsBase64(file);
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: itemId,
            data_base64: b64,
            file_name: file.name,
            status: 'approved',
            vault_id: vaultId || undefined
          });
          if (res?.ok) {
            relayStatesByStep[stepId] = res;
            showToast(`✓ 已回传「${file.name}」`);
            renderPanels();
          } else {
            showToast(`上传失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`上传异常：${err?.message || '读取失败'}`);
        }
      },
      onRelayToggleVaultPicker(itemId) {
        relayVaultPickerItemId = relayVaultPickerItemId === itemId ? null : itemId;
        renderPanels();
      },
      async onRelayPickVaultAsset(stepId, itemId, asset, vaultId) {
        const cardId = draftState?.card?.id || '';
        if (!transport.connected || !cardId || !stepId || !itemId || !asset?.abs_path) return;
        try {
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: itemId,
            source_path: asset.abs_path,
            vault_asset_id: asset.id,
            status: 'approved',
            vault_id: vaultId || undefined
          });
          if (res?.ok) {
            relayStatesByStep[stepId] = res;
            relayVaultPickerItemId = null;
            showToast(`⭐ 已复用共享仓资产「${asset.name}」`);
            renderPanels();
          } else {
            showToast(`复用失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`复用异常：${err?.message || '请求失败'}`);
        }
      },
      async onRelaySetItemStatus(stepId, itemId, status, feedbackNote, vaultId) {
        const cardId = draftState?.card?.id || '';
        if (!transport.connected || !cardId || !stepId || !itemId) return;
        try {
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: itemId,
            status,
            feedback_note: feedbackNote || undefined,
            vault_id: vaultId || undefined
          });
          if (res?.ok) {
            relayStatesByStep[stepId] = res;
            showToast(status === 'approved' ? '✓ 已标记满意锁定' : '已切换为待确认');
            renderPanels();
          }
        } catch {}
      },
      async onRelaySaveItemToVault({ stepId, itemId, vaultId, name, category, prompt }) {
        const cardId = draftState?.card?.id || '';
        if (!transport.connected || !cardId || !stepId || !itemId || !vaultId) return;
        try {
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: itemId,
            status: 'approved',
            save_to_vault_id: vaultId,
            asset_name: name || itemId,
            asset_category: category || 'character',
            asset_prompt: prompt || '',
            vault_id: vaultId
          });
          if (res?.ok) {
            relayStatesByStep[stepId] = res;
            showToast(`⭐ 已将「${name || itemId}」存入跨卡带共享仓并锁定复用！`);
            renderPanels();
          } else {
            showToast(`存共享仓失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`存共享仓异常：${err?.message || '请求失败'}`);
        }
      },
      async onRelayClearItem(stepId, itemId, vaultId) {
        const cardId = draftState?.card?.id || '';
        if (!transport.connected || !cardId || !stepId || !itemId) return;
        try {
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: itemId,
            action: 'clear',
            vault_id: vaultId || undefined
          });
          if (res?.ok) {
            relayStatesByStep[stepId] = res;
            showToast('已清空该槽位素材');
            renderPanels();
          }
        } catch {}
      },
      onRelayToggleTweak(itemId, existingNote) {
        if (relayTweakItemId === itemId) {
          relayTweakItemId = null;
        } else {
          relayTweakItemId = itemId;
          if (!Object.hasOwn(relayTweakDraft, itemId)) {
            relayTweakDraft[itemId] = existingNote || '';
          }
        }
        renderPanels();
      },
      onRelayUpdateTweakDraft(itemId, val) {
        relayTweakDraft[itemId] = val;
      },
      async onRelaySendTweakToAi({ stepId, item, note, vaultId }) {
        const cardId = draftState?.card?.id || '';
        if (transport.connected && cardId && stepId && item?.id) {
          const res = await transport.invoke({
            op: 'author_relay_submit_item',
            card_id: cardId,
            step_id: stepId,
            item_id: item.id,
            status: 'needs_tweak',
            feedback_note: note,
            vault_id: vaultId || undefined
          }).catch(() => null);
          if (res?.ok) relayStatesByStep[stepId] = res;
        }
        relayTweakItemId = null;
        if (activeModal === 'test-workbench') closeModal();
        if (agentCollapsed) setAgentCollapsed(false);
        pickedContext = {
          type: '人工接力单项微调',
          label: `${stepId} · ${item.title}`,
          value: note,
          step: stepId,
          json: JSON.stringify({
            step_id: stepId,
            item_id: item.id,
            title: item.title,
            current_prompt: item.prompt,
            current_prompt_zh: item.promptZh,
            feedback_note: note
          }, null, 2)
        };
        stewardPort.renderPickedSlot($('picked-composer-slot'), pickedContext, () => {
          pickedContext = null;
          stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});
        });
        const inp = $('chat-input');
        if (inp) {
          inp.value = `人工接力步骤「${stepId}」里只有「${item.title} (${item.id})」这一项不满意，其他已锁定的项不要动！我的修改意见：${note}。请只针对这一项优化英文/中文提示词，更新后重新调用 cf_step_trial(step_id="${stepId}") 刷新接力包给我复制。`;
          autoResizeChatInput();
          void handleChatSend();
        }
        renderPanels();
      },
      async onRelayContinueDownstream(step) {
        if (!step) return;
        if (activeModal === 'test-workbench') closeModal();
        await runStepLiveTrial(step, { downstream: true });
      },
      // ==================== 跨卡带共享媒体资产仓（media_vault）交互回调 ====================
      async onMediaVaultQuery(patch = {}) {
        if (!activeMediaVaultState || !transport.connected) return;
        Object.assign(activeMediaVaultState, patch, { loading: true, lastError: '' });
        if (activeModal === 'vault-workbench') renderActiveModal();
        try {
          const res = await transport.invoke({
            op: 'author_media_vault_list',
            card_id: activeMediaVaultState.cardId,
            vault_id: activeMediaVaultState.vaultId,
            category: activeMediaVaultState.category || 'all',
            locked_only: Boolean(activeMediaVaultState.lockedOnly),
            q: activeMediaVaultState.q || ''
          });
          if (!activeMediaVaultState) return;
          activeMediaVaultState.loading = false;
          if (res?.ok) {
            activeMediaVaultState.data = res;
          } else {
            activeMediaVaultState.lastError = res?.error?.message || '读取共享媒体资产仓失败';
          }
        } catch (err) {
          if (activeMediaVaultState) {
            activeMediaVaultState.loading = false;
            activeMediaVaultState.lastError = err?.message || '请求失败';
          }
        }
        if (activeModal === 'vault-workbench') renderActiveModal();
      },
      onMediaVaultSetUploadCategory(cat) {
        if (!activeMediaVaultState) return;
        activeMediaVaultState.uploadCategory = cat;
        if (activeModal === 'vault-workbench') renderActiveModal();
      },
      async onMediaVaultToggleDownloads() {
        if (!activeMediaVaultState || !transport.connected) return;
        if (activeMediaVaultState.dlOpen) {
          activeMediaVaultState.dlOpen = false;
          renderActiveModal();
          return;
        }
        activeMediaVaultState.dlOpen = true;
        renderActiveModal();
        const res = await transport.invoke({ op: 'author_relay_scan_downloads', media_kind: 'all', limit: 16 }).catch(() => null);
        if (activeMediaVaultState && res?.ok) {
          activeMediaVaultState.dlItems = Array.isArray(res.items) ? res.items : [];
          renderActiveModal();
        }
      },
      async onMediaVaultImportDownload(dlItem, category) {
        if (!activeMediaVaultState || !transport.connected || !dlItem?.path) return;
        const baseName = String(dlItem.name || '').replace(/\.[^.]+$/, '');
        const res = await transport.invoke({
          op: 'author_media_vault_save',
          card_id: activeMediaVaultState.cardId,
          vault_id: activeMediaVaultState.vaultId,
          source_path: dlItem.path,
          name: baseName,
          category: category || activeMediaVaultState.uploadCategory || 'character',
          locked_for_reuse: true
        }).catch(() => null);
        if (res?.ok) {
          showToast(`⭐ 已将「${baseName}」存入共享仓并锁定复用`);
          await uiCallbacks.onMediaVaultQuery({});
          const sel = getSelectedStep();
          if (sel) void loadRelayStateForStep(sel.id);
        } else {
          showToast(`入库失败：${res?.error?.message || '未知错误'}`);
        }
      },
      async onMediaVaultUploadFile(file, category) {
        if (!activeMediaVaultState || !transport.connected || !file) return;
        showToast(`正在上传 ${file.name} 到共享资产仓…`);
        try {
          const b64 = await readFileAsBase64(file);
          const baseName = String(file.name || '').replace(/\.[^.]+$/, '');
          const res = await transport.invoke({
            op: 'author_media_vault_save',
            card_id: activeMediaVaultState.cardId,
            vault_id: activeMediaVaultState.vaultId,
            data_base64: b64,
            file_name: file.name,
            name: baseName,
            category: category || activeMediaVaultState.uploadCategory || 'character',
            locked_for_reuse: true
          });
          if (res?.ok) {
            showToast(`⭐ 已入库「${baseName}」并锁定复用`);
            await uiCallbacks.onMediaVaultQuery({});
            const sel = getSelectedStep();
            if (sel) void loadRelayStateForStep(sel.id);
          } else {
            showToast(`上传失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`上传异常：${err?.message || '读取失败'}`);
        }
      },
      onMediaVaultPendingDelete(assetId) {
        if (!activeMediaVaultState) return;
        activeMediaVaultState.pendingDeleteAssetId = assetId || null;
        if (activeModal === 'vault-workbench') renderActiveModal();
      },
      async onMediaVaultMutate(payload) {
        if (!activeMediaVaultState || !transport.connected) return;
        activeMediaVaultState.pendingDeleteAssetId = null;
        const res = await transport.invoke({
          op: 'author_media_vault_mutate',
          card_id: activeMediaVaultState.cardId,
          vault_id: activeMediaVaultState.vaultId,
          ...payload
        }).catch(() => null);
        if (res?.ok) {
          activeMediaVaultState.data = res;
          showToast(payload.action === 'delete' ? '已删除该共享资产' : (payload.locked_for_reuse ? '⭐ 已锁定为跨卡带复用' : '已取消复用锁定'));
          if (activeModal === 'vault-workbench') renderActiveModal();
          const sel = getSelectedStep();
          if (sel) void loadRelayStateForStep(sel.id);
        } else {
          showToast(`操作失败：${res?.error?.message || '未知错误'}`);
        }
      },
      async onDatastoreQuery(patch = {}) {
        if (!activeDatastoreState) return;
        Object.assign(activeDatastoreState, patch, { loading: true, lastError: '' });
        if (activeModal === 'vault-workbench') renderActiveModal();
        try {
          const res = await transport.invoke({
            op: 'author_datastore_query',
            card_id: activeDatastoreState.cardId,
            vault_id: activeDatastoreState.vaultId,
            table: activeDatastoreState.table || '',
            q: activeDatastoreState.q || '',
            source: activeDatastoreState.source || '',
            flag: activeDatastoreState.flag || '',
            limit: 80,
            offset: 0
          });
          if (!activeDatastoreState) return;
          activeDatastoreState.loading = false;
          if (res?.ok) {
            activeDatastoreState.data = res;
            if (!activeDatastoreState.table && res.active_table) {
              activeDatastoreState.table = res.active_table;
            }
            if (!activeDatastoreState.sourcesDirty && res.sources_config) {
              activeDatastoreState.draftSources = JSON.parse(JSON.stringify(res.sources_config));
            }
            const items = Array.isArray(res.items) ? res.items : [];
            const rowKeyOf = (it, i) => String(it?.id ?? it?.cluster_id ?? it?.source_id ?? i);
            const stillExists = items.some((it, i) => rowKeyOf(it, i) === activeDatastoreState.selectedRowKey);
            if (!stillExists) {
              activeDatastoreState.selectedRowKey = items.length ? rowKeyOf(items[0], 0) : null;
            }
          } else {
            activeDatastoreState.lastError = res?.error?.message || '读取数据仓失败';
          }
        } catch (err) {
          if (activeDatastoreState) {
            activeDatastoreState.loading = false;
            activeDatastoreState.lastError = err?.message || '请求失败';
          }
        }
        if (activeModal === 'vault-workbench') renderActiveModal();
      },
      onDatastoreSwitchTab(tab, opts = {}) {
        if (!activeDatastoreState) return;
        activeDatastoreState.tab = tab === 'sources' ? 'sources' : 'records';
        if (opts?.highlightSourceId !== undefined) {
          activeDatastoreState.highlightSourceId = opts.highlightSourceId || '';
        }
        if (activeModal === 'vault-workbench') renderActiveModal();
      },
      onDatastoreSelectRow(rowKey) {
        if (!activeDatastoreState) return;
        activeDatastoreState.selectedRowKey = rowKey;
        if (activeModal === 'vault-workbench') renderActiveModal();
      },
      async onDatastoreSetFlag({ id, cluster_id, flag }) {
        if (!activeDatastoreState) return;
        try {
          const res = await transport.invoke({
            op: 'author_datastore_mutate',
            card_id: activeDatastoreState.cardId,
            vault_id: activeDatastoreState.vaultId,
            action: 'set_flag',
            id,
            cluster_id: cluster_id || '',
            flag
          });
          if (res?.ok) {
            const lbl = flag === 'pinned' ? '已置顶优先选用' : (flag === 'ignored' ? '已标记忽略' : '已恢复正常');
            showToast(lbl);
            await uiCallbacks.onDatastoreQuery({});
          } else {
            showToast(`更新状态失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`更新状态异常：${err?.message || '请求失败'}`);
        }
      },
      onDatastoreUpdateDraftSources(nextCfg, rerender = false) {
        if (!activeDatastoreState) return;
        activeDatastoreState.draftSources = nextCfg;
        activeDatastoreState.sourcesDirty = true;
        if (rerender && activeModal === 'vault-workbench') renderActiveModal();
      },
      async onDatastoreSaveSources(opts = {}) {
        if (!activeDatastoreState?.draftSources) return;
        activeDatastoreState.saving = true;
        activeDatastoreState.lastError = '';
        if (activeModal === 'vault-workbench') renderActiveModal();
        try {
          const res = await transport.invoke({
            op: 'author_datastore_mutate',
            card_id: activeDatastoreState.cardId,
            vault_id: activeDatastoreState.vaultId,
            action: 'save_sources',
            sources_config: activeDatastoreState.draftSources
          });
          activeDatastoreState.saving = false;
          if (res?.ok) {
            activeDatastoreState.draftSources = JSON.parse(JSON.stringify(res.sources_config));
            if (activeDatastoreState.data) {
              activeDatastoreState.data.sources_config = JSON.parse(JSON.stringify(res.sources_config));
            }
            activeDatastoreState.sourcesDirty = false;
            const n = res.sources_config?.sources?.length || 0;
            showToast(`✓ 已保存 ${n} 个抓取地址`);
            if (activeModal === 'vault-workbench') renderActiveModal();
            if (opts?.fetchAfter) {
              await uiCallbacks.onDatastoreFetchNow();
            }
          } else {
            activeDatastoreState.lastError = res?.error?.message || '保存信源配置失败';
            showToast(`保存失败：${activeDatastoreState.lastError}`);
            if (activeModal === 'vault-workbench') renderActiveModal();
          }
        } catch (err) {
          activeDatastoreState.saving = false;
          activeDatastoreState.lastError = err?.message || '保存异常';
          showToast(`保存失败：${activeDatastoreState.lastError}`);
          if (activeModal === 'vault-workbench') renderActiveModal();
        }
      },
      async onDatastoreFetchNow() {
        if (!activeDatastoreState || activeDatastoreState.fetching) return;
        activeDatastoreState.fetching = true;
        activeDatastoreState.lastError = '';
        if (activeModal === 'vault-workbench') renderActiveModal();
        showToast('正在从最新信源实时拉取数据…');
        try {
          const res = await transport.invoke({
            op: 'author_datastore_fetch_now',
            card_id: activeDatastoreState.cardId,
            vault_id: activeDatastoreState.vaultId
          });
          if (!activeDatastoreState) return;
          activeDatastoreState.fetching = false;
          if (res?.ok) {
            const out = res.output || {};
            const checked = out.sources_checked ?? '';
            const added = out.new_items ?? '';
            showToast(`✓ 拉取完成${checked !== '' ? `（扫描 ${checked} 源` : ''}${added !== '' ? ` · 新增 ${added} 条）` : (checked !== '' ? '）' : '')}`);
            activeDatastoreState.tab = 'records';
            await uiCallbacks.onDatastoreQuery({});
          } else {
            const msg = res?.error?.message || '实时拉取失败';
            activeDatastoreState.lastError = msg;
            showToast(`拉取失败：${msg}`);
            if (activeModal === 'vault-workbench') renderActiveModal();
          }
        } catch (err) {
          if (activeDatastoreState) {
            activeDatastoreState.fetching = false;
            activeDatastoreState.lastError = err?.message || '实时拉取异常';
            showToast(`拉取失败：${activeDatastoreState.lastError}`);
            if (activeModal === 'vault-workbench') renderActiveModal();
          }
        }
      },
      onDatastoreUseInTrial() {
        const stepId = activeDatastoreState?.vault?.attached_to_step || getSelectedStep()?.id;
        trialOverrides = { ...trialOverrides, script_file: 'news.db' };
        closeModal();
        const step = (draftState?.card?.steps || []).find((s) => s.id === stepId) || getSelectedStep();
        if (step) {
          selectedStepId = step.id;
          void runStepLiveTrial(step, { downstream: false });
        }
      },
      onRerenderRight() {
        renderPanels();
      },
      onPrefillAi(promptText, ctx) {
        if (agentCollapsed) setAgentCollapsed(false);
        if (ctx) {
          pickedContext = {
            type: ctx.type || '真视觉解剖元素',
            label: ctx.label || ctx.stepId || '当前节点',
            value: ctx.stepId || '',
            step: ctx.stepId || getSelectedStep()?.id || '',
            json: ctx.json ? JSON.stringify(ctx.json, null, 2).slice(0, 2600) : undefined
          };
          stewardPort.renderPickedSlot($('picked-composer-slot'), pickedContext, () => {
            pickedContext = null;
            stewardPort.renderPickedSlot($('picked-composer-slot'), null, () => {});
          });
        }
        const inp = $('chat-input');
        if (inp) {
          inp.value = promptText || '';
          autoResizeChatInput();
          inp.focus();
          const box = inp.closest('.composer-box');
          if (box) {
            box.classList.add('is-pulse');
            setTimeout(() => box.classList.remove('is-pulse'), 900);
          }
        }
        showToast('✏️ 已带入左侧 AI 输入框，补充说明或回车发送即可');
      },
      async onOpenNodeCodeEntry({ step, stepXray, file, symbol, lineHint, anchorLabel } = {}) {
        const targetStep = step || getSelectedStep();
        if (!targetStep || !draftState?.card?.id) return;
        const xr = stepXray || loadedXray?.steps?.[targetStep.id] || {};
        const ce = xr.code_entry || {};
        const targetFile = file || ce.file || xr.source?.file || 'server.py';
        const targetSymbol = symbol !== undefined ? symbol : (ce.symbol || xr.source?.symbol || xr.tool_name || '');
        activeCodeEntry = {
          step: targetStep,
          stepXray: xr,
          file: targetFile,
          symbol: targetSymbol,
          lineHint: lineHint || ce.start_line || null,
          anchorLabel: anchorLabel || targetSymbol,
          loading: true,
          fileData: null,
          error: ''
        };
        openModal('node-code-entry');
        if (!transport.connected) {
          activeCodeEntry.loading = false;
          activeCodeEntry.error = '未连接作者宿主，当前展示 X-Ray 缓存片段。';
          renderActiveModal();
          return;
        }
        try {
          const res = await transport.invoke({
            op: 'author_read_code_file',
            card_id: draftState.card.id,
            file: targetFile,
            symbol: targetSymbol || undefined,
            line_hint: lineHint || undefined
          });
          if (activeCodeEntry) {
            activeCodeEntry.loading = false;
            if (res?.ok) {
              activeCodeEntry.fileData = res;
            } else {
              activeCodeEntry.error = res?.error?.message || '无法读取源码文件';
            }
            renderActiveModal();
          }
        } catch (err) {
          if (activeCodeEntry) {
            activeCodeEntry.loading = false;
            activeCodeEntry.error = err?.message || '读取源码异常';
            renderActiveModal();
          }
        }
      },
      async onSwitchCodeEntryFile({ file, symbol, lineHint } = {}) {
        if (!activeCodeEntry || !draftState?.card?.id) return;
        activeCodeEntry.file = file || activeCodeEntry.file;
        activeCodeEntry.symbol = symbol !== undefined ? symbol : '';
        activeCodeEntry.lineHint = lineHint || null;
        activeCodeEntry.loading = true;
        activeCodeEntry.error = '';
        renderActiveModal();
        try {
          const res = await transport.invoke({
            op: 'author_read_code_file',
            card_id: draftState.card.id,
            file: activeCodeEntry.file,
            symbol: activeCodeEntry.symbol || undefined,
            line_hint: activeCodeEntry.lineHint || undefined
          });
          if (activeCodeEntry) {
            activeCodeEntry.loading = false;
            if (res?.ok) activeCodeEntry.fileData = res;
            else activeCodeEntry.error = res?.error?.message || '无法读取源码文件';
            renderActiveModal();
          }
        } catch (err) {
          if (activeCodeEntry) {
            activeCodeEntry.loading = false;
            activeCodeEntry.error = err?.message || '读取源码异常';
            renderActiveModal();
          }
        }
      },
      onSetDeployTab(tab) {
        deployModalTab = tab;
        renderActiveModal();
      },
      async onRunDeployToRuntime(valBox, expBox) {
        if (!draftState) return;
        try {
          const payload = shellImpl.buildDraftPayload(draftState);
          const val = await transport.invoke({ op: 'author_validate_draft', draft: payload });
          lastValidation = val;
          modalsPort.renderValidationResult(valBox, val);
          if (val.valid !== true) return;
          const res = await transport.invoke({ op: 'author_deploy_to_runtime', draft: payload });
          if (res?.ok) {
            lastDeploy = { ok: true, data: res };
            addLocalSystemMessage({
              sender: '部署中心',
              cls: 'from-mcp',
              text: `🚀 已一键部署「${res.card_title || res.card_id}」到本机运行台（${res.runtime_config}）`
            });
            showToast('✓ 已一键部署到本机运行台！');
          } else {
            lastDeploy = { ok: false, error: res?.error || { message: '部署失败' } };
          }
          renderActiveModal();
        } catch (err) {
          lastDeploy = { ok: false, error: err };
          renderActiveModal();
        }
      },
      async onCreateNewCard({ title, goal }) {
        if (!transport.connected) return false;
        try {
          const res = await transport.invoke({
            op: 'author_card_scaffold',
            title: title || '',
            goal: goal || ''
          });
          if (!res?.ok) {
            showToast(`新建卡带失败：${res?.error?.message || '未知错误'}`);
            return false;
          }
          const catalog = await transport.invoke({ op: 'catalog' });
          catalogCache = catalog.cards || catalogCache;
          if (catalog.has_bindings !== undefined) hasBindings = Boolean(catalog.has_bindings);
          $('card-select').replaceChildren(...catalogCache.map((c) => {
            const opt = el('option', `${c.title} ▾`);
            opt.value = c.id;
            return opt;
          }));
          $('card-select').disabled = false;
          $('card-select').value = res.card_id;
          closeModal();
          await loadSelectedCard();
          showToast(`✓ 已创建新卡带「${res.title}」，正在交由 AI 搭建真流程…`);
          if (goal) {
            if (agentCollapsed) setAgentCollapsed(false);
            const inp = $('chat-input');
            if (inp) {
              inp.value = `这是我刚新建的卡带「${res.title}」（card_id: ${res.card_id}，目录：${res.card_dir}）。我的目标是：${goal}\n请优先落地一个精简、单步 15 秒内能跑通的第一版真实流程（card.json、slots.json、server.py 与 bindings.json），并立刻调用 cf_step_trial(card_id="${res.card_id}") 真实试跑让我先看到第一版真实结果，再根据我的反馈迭代加厚！`;
              autoResizeChatInput();
              void handleChatSend();
            }
          }
          return true;
        } catch (err) {
          showToast(`新建卡带异常：${err?.message || '请求失败'}`);
          return false;
        }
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
        if (tab === 'drivers') loadDriversFromHost();
        renderActiveModal();
      },
      onRefreshDrivers: loadDriversFromHost,
      async onSwitchDriver(nextDriverId) {
        if (!transport.connected || !draftState) return;
        activeDriverId = nextDriverId;
        showToast(`正在切换引擎至 ${nextDriverId} 并生成交接单…`);
        try {
          const res = await transport.invoke({
            op: 'agent_session_switch_driver',
            from_session_id: activeSession?.session_id || '',
            driver_id: nextDriverId,
            permission_profile: permissionProfile,
            ...cardContextParams()
          });
          if (res?.ok) {
            activeSession = res.session;
            sessionsList.unshift(res.session);
            chatMessages = res.messages || [];
            terminalSpec = res.terminal_spec || null;
            sessionMeta = res.session_meta || null;
            liveTurn = null;
            turnInFlight = false;
            pendingPermissions = [];
            renderAgentPane();
            void refreshSlashCommands();
            if (activeModal === 'settings') renderActiveModal();
            showToast(`✓ 已切换至 ${getActiveDriver()?.manifest?.name || nextDriverId}（已带入交接单）`);
          } else {
            showToast(`切换失败：${res?.error?.message || '驱动不可用'}`);
          }
        } catch (err) {
          showToast(`切换异常：${err?.message || '请求失败'}`);
        }
      },
      async onSaveCustomDriver(manifest) {
        if (!transport.connected) return;
        const res = await transport.invoke({ op: 'agent_driver_save_custom', driver: manifest }).catch((e) => ({ ok: false, error: e }));
        if (res?.ok) {
          agentDrivers = res.drivers || agentDrivers;
          renderAgentPane();
          renderActiveModal();
          showToast(`✓ 已注册自定义驱动 ${manifest.id}`);
        } else {
          showToast(`保存驱动失败：${res?.error?.message || '格式校验未通过'}`);
        }
      },
      async onDeleteCustomDriver(driverId) {
        if (!transport.connected) return;
        const res = await transport.invoke({ op: 'agent_driver_delete_custom', driver_id: driverId }).catch(() => null);
        if (res?.ok) {
          agentDrivers = res.drivers || agentDrivers;
          if (activeDriverId === driverId) activeDriverId = 'cf-builtin';
          renderAgentPane();
          renderActiveModal();
          showToast(`已移除自定义驱动 ${driverId}`);
        }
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
          addLocalSystemMessage({ sender: '打包导出中心', cls: 'from-mcp', text: `✓ 已导出卡带包：${res.folder_name}（${res.export_dir}）` });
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
        if (nodePopover && nodePopover.stepId !== step.id) {
          closeNodePopover();
        }
        focusOptionKey = null;
        selectedSubstepId = null;
        testDetailIdx = null;
        selectedTraceItemId = null;
        testSourceFilter = null;
        relayVaultPickerItemId = null;
        relayTweakItemId = null;
        renderCanvasStepsBar((draftState?.card?.steps || []).map((s) => s.id), step.id);
        renderPanels();
        void loadRelayStateForStep(step.id);
      },
      onToggleInputPublic: uiCallbacks.onToggleInputPublic,
      onFocusOption(key, stepId, anchorRect) {
        focusOptionKey = key;
        nodePopover = { stepId, focusKey: key, anchorRect: anchorRect || null };
        canvas.select(stepId);
        renderNodePopoverPanel(buildUiState());
      },
      onOpenNodePopover(step, anchorRect) {
        if (!step) return;
        if (nodePopover && nodePopover.stepId === step.id && !nodePopover.focusKey) {
          closeNodePopover();
          return;
        }
        focusOptionKey = null;
        nodePopover = { stepId: step.id, focusKey: null, anchorRect: anchorRect || null };
        canvas.select(step.id);
        renderNodePopoverPanel(buildUiState());
      },
      onOpenCodeEntry(step, stepXray) {
        closeNodePopover();
        void uiCallbacks.onOpenNodeCodeEntry({ step, stepXray });
      },
      onToggleGate: uiCallbacks.onToggleGate,
      onTestStep: (s) => runStepLiveTrial(s, { downstream: false }),
      onOpenVault: (v) => uiCallbacks.onOpenVault(v)
    });

    // 装配 C3b3 底部拖拽调高
    testDockPort.bindResizer($('dock-resizer'), $('bottom-dock'));

    function initDraftFromLoaded() {
      if (!loadedInspect) return;
      const catCard = catalogCache.find((c) => c.id === loadedInspect.card.id);
      draftState = shellImpl.createDraftFromInspect(loadedInspect, catCard, loadedXray);
      presetsDoc = shellImpl.normalizePresetsDoc(loadedXray?.presets_doc, draftState.card, draftState.view_inputs);
      const initPid = presetsDoc.default_preset_id || presetsDoc.presets[0]?.id || 'default';
      const initPreset = presetsDoc.presets.find((p) => p.id === initPid) || presetsDoc.presets[0] || null;
      activePresetId = initPreset?.id || null;
      activePreset = initPreset ? JSON.parse(JSON.stringify(initPreset)) : null;
      presetDirty = false;
      selectedSubstepId = null;
      closeNodePopover();
      if (activePreset) {
        shellImpl.applyPresetToDraft(draftState, activePreset, loadedXray);
      }
      stepTests = {};
      activeTestIndex = {};
      trialOverrides = {};
      pendingRetrialInfo = null;
      clearTimeout(retrialDebounceTimer);
      showStaticProbe = false;
      testDetailIdx = null;
      lastValidation = null;
      lastExport = null;
      lastDeploy = null;
      branchStore = restoreBranchStore(draftState?.card?.id, draftState);
      const mainBrInit = branchStore?.branches?.find((b) => b.isMain) || branchStore?.branches?.[0];
      if (mainBrInit?.commits?.[0] && !mainBrInit.commits[0].presetSnapshot && activePreset) {
        mainBrInit.commits[0].presetSnapshot = JSON.parse(JSON.stringify(activePreset));
        persistBranchStore();
      }
      if (sanitizeBranchStoreLabels(branchStore, getStepMeta())) {
        persistBranchStore();
      }
      viewingBranchId = branchStore.activeBranchId;
      updateBranchButton();
      renderWorkspaceCrumb();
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

        const online = Boolean(status.connected) || activeSession?.status === 'ready' || activeSession?.status === 'running';
        $('conn-dot').className = `dot ${online ? 'green' : 'indigo'}`;
        $('conn-label').textContent = status.connected ? `MCP · ${status.agent?.client_name || '已连'}` : '宿主已连';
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
            const info = humanizeMcpBridgeAction(toolName, summary, getStepMeta(), highlightedStepId);
            // 若当前正处于内置对话回合内，画布实时联动但不提前切碎分支（本轮回复结束后自动生成一个完整原子检查点）；
            // 若是回合外由外部 MCP 客户端直接改动，则自动记录一个完整状态检查点。
            const snap = (!turnInFlight && !info.skipBranch && settings.autoBranchOnAi !== false)
              ? recordAutoSnapshot(
                  `AI · ${status.agent?.client_name || 'Agent'}`,
                  'mcp',
                  info.title,
                  [info.detail],
                  info.branchName,
                  info.detail
                )
              : null;
            if (!turnInFlight && !info.skipBranch) {
              addLocalSystemMessage({
                sender: `AI 协同 · ${status.agent?.client_name || 'Agent'}`,
                text: `${info.title}${info.detail && info.detail !== info.title ? `（${info.detail}）` : ''}`,
                cls: 'from-mcp',
                stepId: highlightedStepId,
                rollbackRef: snap ? { branchId: snap.prevBranchId, commitId: snap.prevCommitId } : null
              });
            }
            refreshAll({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
          } else if (revChanged && loadedInspect) {
            refreshAll({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
          } else if (forceRender && activeModal === 'settings' && settingsTab === 'mcp') {
            renderActiveModal();
          }
          if (status.latest_trial_id && status.latest_trial_id !== lastSeenTrialId) {
            lastSeenTrialId = status.latest_trial_id;
            await hydrateTrialById(status.latest_trial_id, status.latest_trial_step_id);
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
        relayStatesByStep = {};
        relayDownloadsScan = null;
        relayVaultPickerItemId = null;
        relayTweakItemId = null;
        relayTweakDraft = {};
        activeMediaVaultState = null;
        refreshAll({ keepPositions: false });
        // 立刻同步当前卡带到 MCP 桥接文件，保证管家首次调 cf_desk_overview 直接对齐新卡带而非旧卡带
        if (transport.connected && draftState?.card?.id) {
          await transport.invoke({
            op: 'author_sync_draft',
            card_id: draftState.card.id,
            draft: shellImpl.buildDraftPayload(draftState)
          }).then((syncRes) => {
            if (typeof syncRes?.revision === 'number') bridgeRevision = Math.max(bridgeRevision, syncRes.revision);
          }).catch(() => {});
        }
        await loadCardSessionsFromHost(cardId);
        await pollAgentBridge(true);
        await loadRecentTrialsFromDisk();
        const curSel = getSelectedStep();
        if (curSel) void loadRelayStateForStep(curSel.id);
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
    $('preset-select')?.addEventListener('change', (ev) => {
      if (ev.target.value) uiCallbacks.onSelectPreset(ev.target.value);
    });
    $('btn-preset-save')?.addEventListener('click', () => {
      void uiCallbacks.onSaveActivePreset(false);
    });
    $('btn-preset-manage')?.addEventListener('click', () => {
      presetModalTab = 'presets';
      openModal('runtime-mirror');
    });
    $('btn-new-card')?.addEventListener('click', () => openModal('new-card'));
    $('btn-branches')?.addEventListener('click', () => openModal('branches'));
    $('btn-runtime-mirror')?.addEventListener('click', () => { presetModalTab = 'instances'; openModal('runtime-mirror'); });
    $('btn-export').addEventListener('click', () => { deployModalTab = 'deploy'; openModal('export'); });

    $('workspace-crumb-btn')?.addEventListener('click', (ev) => {
      ev.stopPropagation();
      workspaceCrumbOpen = !workspaceCrumbOpen;
      pendingDeleteCardId = null;
      if (workspaceCrumbOpen && branchMenuOpen) {
        branchMenuOpen = false;
        renderAgentPane();
      }
      renderWorkspaceCrumb();
    });
    $('workspace-crumb-popover')?.addEventListener('click', (ev) => ev.stopPropagation());

    const closeComposerMore = () => {
      $('composer-more-menu')?.classList.add('hidden');
      $('composer-more-btn')?.setAttribute('aria-expanded', 'false');
    };
    $('composer-more-btn')?.addEventListener('click', (ev) => {
      ev.stopPropagation();
      const menu = $('composer-more-menu');
      if (!menu) return;
      const nextOpen = menu.classList.toggle('hidden') === false;
      $('composer-more-btn')?.setAttribute('aria-expanded', String(nextOpen));
    });
    $('composer-more-menu')?.addEventListener('click', () => closeComposerMore());
    $('node-slot-popover')?.addEventListener('click', (ev) => ev.stopPropagation());
    document.addEventListener('click', (ev) => {
      const wrap = $('composer-more-btn')?.closest('.composer-more-wrap');
      if (wrap && !wrap.contains(ev.target)) closeComposerMore();
      const wcWrap = $('workspace-crumb-wrap');
      if (workspaceCrumbOpen && wcWrap && !wcWrap.contains(ev.target)) {
        workspaceCrumbOpen = false;
        pendingDeleteCardId = null;
        renderWorkspaceCrumb();
      }
      const brBar = $('agent-session-bar');
      if (branchMenuOpen && brBar && !brBar.contains(ev.target)) {
        branchMenuOpen = false;
        pendingDeleteSessionId = null;
        renderAgentPane();
      }
      const nsp = $('node-slot-popover');
      if (nodePopover && nsp && !nsp.contains(ev.target) && !ev.target?.closest?.('.wc-tune-chip, .wc-tune-btn')) {
        closeNodePopover();
      }
    });
    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') {
        if (nodePopover) closeNodePopover();
        if (workspaceCrumbOpen) {
          workspaceCrumbOpen = false;
          pendingDeleteCardId = null;
          renderWorkspaceCrumb();
        }
        if (branchMenuOpen) {
          branchMenuOpen = false;
          pendingDeleteSessionId = null;
          renderAgentPane();
        }
      }
    });
    $('right-collapse-btn')?.addEventListener('click', () => setRightCollapsed(true));
    $('right-reopen-btn')?.addEventListener('click', () => setRightCollapsed(false));
    $('btn-settings').addEventListener('click', () => { settingsTab = 'drivers'; openModal('settings'); });
    $('left-conn-btn').addEventListener('click', () => { settingsTab = 'mcp'; openModal('settings'); });
    $('agent-drivers-btn').addEventListener('click', () => { settingsTab = 'drivers'; openModal('settings'); });
    $('agent-fs-rail-toggle')?.addEventListener('click', () => {
      agentFsRailCollapsed = !agentFsRailCollapsed;
      try { localStorage.setItem(FS_RAIL_COLLAPSED_KEY, agentFsRailCollapsed ? '1' : '0'); } catch {}
      applyAgentLayout();
    });
    $('agent-fs-width-btn')?.addEventListener('click', () => {
      agentFsFullWidth = !agentFsFullWidth;
      try { localStorage.setItem(FS_FULL_WIDTH_KEY, agentFsFullWidth ? '1' : '0'); } catch {}
      applyAgentLayout();
    });
    $('agent-fullscreen-btn')?.addEventListener('click', () => setAgentFullscreen(!agentFullscreen));
    $('agent-collapse-btn')?.addEventListener('click', () => setAgentCollapsed(true));
    $('agent-reopen-btn')?.addEventListener('click', () => setAgentCollapsed(false));

    $('agent-driver-select').addEventListener('change', (ev) => {
      const nextId = ev.target.value;
      if (nextId && nextId !== activeDriverId) {
        uiCallbacks.onSwitchDriver(nextId);
      }
    });

    $('agent-perm-btn').addEventListener('click', async () => {
      permissionProfile = permissionProfile === 'card_dev' ? 'safe_tune' : 'card_dev';
      syncPermissionButton();
      if (activeSession && transport.connected) {
        await transport.invoke({
          op: 'agent_session_set_permission',
          session_id: activeSession.session_id,
          permission_profile: permissionProfile
        }).catch(() => {});
      }
      showToast(permissionProfile === 'card_dev' ? '已切换至「🛠 卡带开发档」' : '已切换至「🔒 安全微调档」');
    });

    $('agent-view-tabs').addEventListener('click', (ev) => {
      const btn = ev.target?.closest?.('button[data-view]');
      if (!btn) return;
      agentViewMode = btn.dataset.view;
      renderAgentPane();
      if (agentViewMode === 'cli' && !terminalSpec) {
        agentCallbacks.onLaunchExternalTerminal(false);
      }
    });

    $('agent-pop-cli-btn').addEventListener('click', () => agentCallbacks.onLaunchExternalTerminal(true));
    $('agent-usage-btn')?.addEventListener('click', () => void runSlashCommand('/usage'));
    $('agent-slash-btn')?.addEventListener('click', async () => {
      if (slashPaletteItems.length) {
        closeSlashPalette();
      } else {
        await refreshSlashCommands();
        updateSlashPaletteFromInput(true);
        $('chat-input')?.focus();
      }
    });
    $('agent-model-select')?.addEventListener('change', (ev) => {
      const val = ev.target.value;
      if (val) void agentCallbacks.onSetSessionConfig('model', null, val);
    });

    $('chat-attach-btn').addEventListener('click', () => {
      const raw = typeof window !== 'undefined' && window.prompt
        ? window.prompt('输入要附带给当前 AI 的本机参考截图或参考视频绝对路径（支持 PNG/JPG/WebP 原生图片直传 ACP）：', '')
        : '';
      if (!raw || !raw.trim()) return;
      const clean = raw.trim().replace(/^["']|["']$/g, '');
      const base = clean.split(/[\\/]/).pop() || clean;
      pendingAttachments.push({ path: clean, label: base });
      renderAgentPane();
      showToast(`已附加参考素材：${base}`);
    });

    $('zoom-in').addEventListener('click', () => canvas.zoomBy(0.15));
    $('zoom-out').addEventListener('click', () => canvas.zoomBy(-0.15));
    $('zoom-fit').addEventListener('click', () => canvas.fitView());

    $('btn-run-step-test')?.addEventListener('click', () => { const s = getSelectedStep(); if (s) runStepLiveTrial(s, { downstream: false }); });
    $('btn-run-downstream-test')?.addEventListener('click', () => { const s = getSelectedStep(); if (s) runStepLiveTrial(s, { downstream: true }); });
    $('btn-compare-presets')?.addEventListener('click', () => { workbenchTab = 'history'; openModal('test-workbench'); });
    $('expand-test-btn')?.addEventListener('click', () => { workbenchTab = 'trace'; openModal('test-workbench'); });
    $('bd-history-select')?.addEventListener('change', (ev) => uiCallbacks.onSelectTestRunIndex(Number(ev.target.value) || 0));
    $('bd-toggle-btn')?.addEventListener('click', () => {
      const collapsed = $('bottom-dock').classList.toggle('collapsed');
      $('bd-toggle-btn').textContent = collapsed ? '展开' : '收起';
    });

    $('rail-channel-tabs')?.addEventListener('click', (ev) => {
      const btn = ev.target?.closest?.('button[data-rtab]');
      if (!btn) return;
      rightTab = btn.dataset.rtab;
      syncRightTabButtons();
      renderPanels();
    });
    $('right-code-entry-btn')?.addEventListener('click', () => {
      const s = getSelectedStep();
      if (!s) return;
      const sub = getSelectedSubstep(s);
      const anchor = sub?.code_anchor || null;
      void uiCallbacks.onOpenNodeCodeEntry({
        step: s,
        file: anchor?.file || undefined,
        symbol: anchor?.symbol || undefined,
        lineHint: anchor?.start_line || undefined,
        anchorLabel: sub?.label || anchor?.label || undefined
      });
    });

    $('chat-send').addEventListener('click', handleChatSend);
    $('chat-input').addEventListener('input', () => {
      autoResizeChatInput();
      updateSlashPaletteFromInput(false);
    });
    $('chat-input').addEventListener('blur', () => setTimeout(() => closeSlashPalette(), 140));
    $('chat-input').addEventListener('keydown', (ev) => {
      if (slashPaletteItems.length) {
        if (ev.key === 'ArrowDown') {
          ev.preventDefault();
          slashSelectedIdx = (slashSelectedIdx + 1) % slashPaletteItems.length;
          stewardPort.renderSlashPalette($('slash-palette'), { items: slashPaletteItems, selectedIdx: slashSelectedIdx }, pickSlashCommand);
          return;
        }
        if (ev.key === 'ArrowUp') {
          ev.preventDefault();
          slashSelectedIdx = (slashSelectedIdx - 1 + slashPaletteItems.length) % slashPaletteItems.length;
          stewardPort.renderSlashPalette($('slash-palette'), { items: slashPaletteItems, selectedIdx: slashSelectedIdx }, pickSlashCommand);
          return;
        }
        if (ev.key === 'Tab' || (ev.key === 'Enter' && !ev.shiftKey)) {
          ev.preventDefault();
          pickSlashCommand(slashPaletteItems[slashSelectedIdx] || slashPaletteItems[0]);
          return;
        }
        if (ev.key === 'Escape') {
          ev.preventDefault();
          closeSlashPalette();
          return;
        }
      }
      if (ev.key === 'Enter' && !ev.shiftKey) { ev.preventDefault(); handleChatSend(); }
    });
    $('modal-mask').addEventListener('click', (ev) => { if (ev.target === $('modal-mask')) closeModal(); });
    document.addEventListener('keydown', (ev) => {
      if ((ev.ctrlKey || ev.metaKey) && !ev.shiftKey && !ev.altKey && ev.key.toLowerCase() === 'b') {
        ev.preventDefault();
        if (agentFullscreen) setAgentFullscreen(false);
        else setAgentCollapsed(!agentCollapsed);
        return;
      }
      if (ev.key === 'Escape') {
        if (picker.isActive()) picker.setActive(false);
        else if (slashPaletteItems.length) closeSlashPalette();
        else if (activeModal) closeModal();
        else if (agentFullscreen) setAgentFullscreen(false);
      }
    });

    // 订阅 Tauri 实时代理流事件（relay:agent_event）
    if (typeof global.__TAURI__?.event?.listen === 'function') {
      global.__TAURI__.event.listen('relay:agent_event', (event) => {
        handleIncomingAgentEvent(event?.payload);
      }).catch(() => {});
    }

    applyAppearance();
    applyAgentLayout();
    bindLeftResizer();
    autoResizeChatInput();
    (async () => {
      $('conn-dot').className = `dot ${transport.connected ? 'indigo' : 'red'}`;
      $('conn-label').textContent = transport.label;
      if (!transport.connected) {
        canvas.clear('未连接 Tauri 作者宿主', '请通过桌面端 relay-author 打开设计台。');
        return;
      }
      try {
        await loadDriversFromHost();
        const catalog = await transport.invoke({ op: 'catalog' });
        if (catalog.role !== 'author') throw { code: 'operation.denied' };
        hasBindings = Boolean(catalog.has_bindings);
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
        setInterval(() => pollAgentBridge(false), 3000);
        setInterval(() => {
          if (turnInFlight && liveTurn?.startedAt) {
            const badge = document.getElementById('live-turn-elapsed');
            if (badge) {
              const s = Math.max(0, Math.floor((Date.now() - liveTurn.startedAt) / 1000));
              badge.textContent = `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
            }
          }
        }, 1000);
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
