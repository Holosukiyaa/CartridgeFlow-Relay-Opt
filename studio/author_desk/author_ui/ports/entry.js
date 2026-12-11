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
  const DEFAULT_RIGHT_WIDTH = 420;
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
    let activeModal = null;
    let settingsTab = 'drivers';
    let settings = loadSettings();

    // C3e AI 原生代理与会话状态
    let agentDrivers = [];
    let activeDriverId = 'cf-builtin';
    let permissionProfile = 'card_dev'; // 默认「🛠 卡带开发档」
    let agentViewMode = 'agent'; // 默认「✨ Agent 视图」
    let sessionsList = [];
    let activeSession = null;
    let terminalSpec = null;
    let liveTurn = null;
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
    let testSourceFilter = null;
    let trialRunning = false;
    let trialCompareMode = 'single';
    let trialOverlayAlpha = 0.5;
    let trialImageIdx = 0;
    let trialZoom = 'fit';
    let lastSeenTrialId = null;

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
      document.body.classList.toggle('agent-wide', !agentCollapsed && !agentFullscreen && clamped >= WIDE_LEFT_THRESHOLD);

      const fsBtn = $('agent-fullscreen-btn');
      if (fsBtn) {
        fsBtn.textContent = agentFullscreen ? '◧ 退出全屏' : '⛶';
        fsBtn.classList.toggle('is-active', Boolean(agentFullscreen));
        fsBtn.title = agentFullscreen ? '退出沉浸式全屏 Agent 画面（Esc）' : '进入沉浸式全屏 Agent 画面（Esc 退出）';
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
      autoResizeChatInput();
      if (agentFullscreen && agentViewMode === 'agent') {
        $('chat-input')?.focus();
      }
    }

    function autoResizeChatInput() {
      const inp = $('chat-input');
      if (!inp) return;
      const minH = agentFullscreen ? 54 : 44;
      const maxH = agentFullscreen ? 200 : 160;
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
    const getActiveBranchName = () => {
      const br = branchStore?.branches?.find((b) => b.id === branchStore.activeBranchId);
      return br?.name || 'main';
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
      updateAgentContextSubtitle();
    }

    function recordAutoSnapshot(actor, actorKind, title, changes, forkName) {
      if (!branchStore || !draftState) return null;
      const res = shellImpl.recordBranchCommit(branchStore, draftState, {
        actor, actorKind, title, changes, forkBranchName: forkName || null, timeStr: shortTime()
      });
      updateBranchButton();
      return res;
    }

    function syncPermissionButton() {
      const btn = $('agent-perm-btn');
      if (!btn) return;
      const isDev = permissionProfile === 'card_dev';
      btn.textContent = isDev ? '🛠 开发' : '🔒 微调';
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

      stewardPort.renderSessionBar(
        $('agent-session-bar'),
        $('agent-disconnect-banner'),
        {
          session: activeSession,
          activeDriver: getActiveDriver(),
          pendingTurn: Boolean(liveTurn),
          sessionsCount: sessionsList.length
        },
        agentCallbacks
      );

      if (showCli) {
        stewardPort.renderCliPanel(
          $('cli-view-pane'),
          { activeDriver: getActiveDriver(), session: activeSession, terminalSpec },
          agentCallbacks
        );
      } else {
        stewardPort.renderAgentTimeline(
          $('chat-scroll'),
          { messages: chatMessages, liveTurn, pendingPermissions },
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

    async function loadCardSessionsFromHost(cardId) {
      if (!transport.connected || !cardId) return;
      try {
        const res = await transport.invoke({ op: 'agent_session_list', card_id: cardId });
        if (!res?.ok) return;
        sessionsList = res.sessions || [];
        const found = sessionsList.find((s) => s.session_id === res.active_session_id) || sessionsList[0] || null;
        activeSession = found;
        if (found) {
          activeDriverId = found.driver_id || activeDriverId;
          permissionProfile = found.permission_profile || permissionProfile;
          chatMessages = Array.isArray(res.messages) ? res.messages : [];
        } else {
          chatMessages = [];
        }
        terminalSpec = null;
        renderAgentPane();
        void refreshSlashCommands();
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
        showToast('正在断点续接会话…');
        try {
          const res = await transport.invoke({
            op: 'agent_session_resume',
            session_id: sessionId,
            ...cardContextParams()
          });
          if (res?.ok) {
            activeSession = res.session;
            chatMessages = res.messages || chatMessages;
            terminalSpec = res.terminal_spec || terminalSpec;
            if (res.session_meta) sessionMeta = res.session_meta;
            renderAgentPane();
            void refreshSlashCommands();
            showToast('✓ 会话已无损续接');
          } else {
            showToast(`续接失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`续接异常：${err?.message || '请求失败'}`);
        }
      },
      async onForkSession(sessionId) {
        if (!transport.connected || !sessionId) return;
        const brName = `exp-${branchStore?.branches?.length || 1}`;
        recordAutoSnapshot('分支分叉', 'user', `分叉实验分支 ${brName}`, ['⑂ 分叉代理会话'], brName);
        showToast(`正在为分支 ${brName} 分叉会话…`);
        try {
          const res = await transport.invoke({
            op: 'agent_session_fork',
            session_id: sessionId,
            branch_id: brName,
            ...cardContextParams()
          });
          if (res?.ok) {
            activeSession = res.session;
            sessionsList.unshift(res.session);
            chatMessages = res.messages || [];
            terminalSpec = res.terminal_spec || null;
            renderAgentPane();
            showToast(`✓ 已分叉独立会话（${brName}）`);
          } else {
            showToast(`分叉失败：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`分叉异常：${err?.message || '请求失败'}`);
        }
      },
      async onNewSession() {
        if (!transport.connected || !draftState) return;
        try {
          if (activeSession) {
            await transport.invoke({ op: 'agent_session_stop', session_id: activeSession.session_id }).catch(() => {});
          }
          activeSession = null;
          liveTurn = null;
          pendingPermissions = [];
          await ensureSessionStarted();
          showToast(`已新建 ${getActiveDriver()?.manifest?.name || activeDriverId} 会话`);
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
          renderAgentPane();
        }
        return;
      }
      if (ev.kind === 'session_disconnected') {
        if (activeSession && ev.session_id === activeSession.session_id) {
          activeSession.status = 'disconnected';
          activeSession.last_error = ev.reason;
          liveTurn = null;
          renderAgentPane();
          showToast('⚠ 代理连接意外中断，可点「一键断点续接」');
        }
        return;
      }
      if (ev.kind === 'message_delta') {
        if (activeSession && ev.session_id === activeSession.session_id) {
          if (!liveTurn) {
            liveTurn = { sender: getActiveDriver()?.manifest?.name || 'Agent', text: '', thinking: '', tools: [] };
          }
          if (ev.channel === 'thinking') liveTurn.thinking += ev.delta || '';
          else liveTurn.text += ev.delta || '';
          renderAgentPane();
        }
        return;
      }
      if (ev.kind === 'tool_call_update') {
        if (activeSession && ev.session_id === activeSession.session_id) {
          if (!liveTurn) {
            liveTurn = { sender: getActiveDriver()?.manifest?.name || 'Agent', text: '', thinking: '', tools: [] };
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
          if (ev.message && !chatMessages.some((m) => m.id === ev.message.id)) {
            chatMessages.push(ev.message);
          }
          renderAgentPane();
          pollAgentBridge(false);
        }
      }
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
        activeCodeEntry,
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
      const rightBox = $('right-scroll');
      if (rightBox) {
        rightBox.replaceChildren();
        inspectorPort.renderRightRail(rightBox, state, uiCallbacks);
      }
      testDockPort.renderBottomDock(
        {
          headLeft: $('bd-head-left'),
          historySelect: $('bd-history-select'),
          runBtn: $('btn-run-step-test'),
          downstreamBtn: $('btn-run-downstream-test'),
          body: $('bd-body')
        },
        state,
        uiCallbacks
      );
      updateAgentContextSubtitle();
      renderAgentPane();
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
      const trialSummaries = {};
      for (const [sid, list] of Object.entries(stepTests)) {
        testCounts[sid] = list.length;
        if (list.length) {
          const sum = testDockPort.summarizeRealTrialForCard?.(list[0]);
          if (sum) trialSummaries[sid] = sum;
        }
      }
      const { ordered } = canvas.render(draftState.card, plan, {
        keepPositions: canvasOpts.keepPositions !== false,
        selectedId: canvasOpts.selectedId,
        silentSelect: true,
        xray: loadedXray,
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
        const sid = focusStepId || detail.step_id || getSelectedStep()?.id;
        if (!sid) return;
        insertTrialRun(sid, run);
        hasBindings = true;
        trialImageIdx = 0;
        testDetailIdx = null;
        $('bottom-dock')?.classList.remove('collapsed');
        if ($('bd-toggle-btn')) $('bd-toggle-btn').textContent = '收起 ▾';
        refreshAll({ keepPositions: true, selectedId: sid });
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
          const run = testDockPort.buildRealTrialRun(res, { timeStr: nowTime() });
          insertTrialRun(step.id, run);
          lastSeenTrialId = res.trial_id;
          trialImageIdx = 0;
          testDetailIdx = null;
          testSourceFilter = null;
          addLocalSystemMessage({
            sender: '真实试跑舞台',
            stepId: step.id,
            trialId: res.trial_id,
            text: `${res.ok ? '✓' : '✗'} ${res.trial_id}（${step.id}${downstream ? ' 向下级联' : ''}，${res.elapsed_ms ?? 0}ms${(res.images || []).length ? `，${res.images.length} 张预览图` : ''}）`
          });
          showToast(res.ok ? `${res.trial_id} 真实试跑完成` : `${res.trial_id} 报错（已在右侧展示真实日志）`);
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
      if (type === 'settings' && settingsTab === 'drivers') loadDriversFromHost();
      renderActiveModal();
    }

    async function handleChatSend() {
      if (liveTurn && activeSession) {
        await transport.invoke({ op: 'agent_prompt_cancel', session_id: activeSession.session_id }).catch(() => {});
        liveTurn = null;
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
      chatMessages.push({
        id: `u-${Date.now()}`,
        role: 'user',
        sender: '我',
        driver_id: activeDriverId,
        text: ctx ? `[🎯 ${ctx.type}：${ctx.label}]\n${text}` : text,
        attachments: atts,
        time: shortTime()
      });
      liveTurn = { sender: getActiveDriver()?.manifest?.name || activeDriverId, text: '', thinking: '', tools: [] };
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
        if (res?.ok) {
          activeSession = res.session || activeSession;
          if (res.message && !chatMessages.some((m) => m.id === res.message.id)) {
            chatMessages.push(res.message);
          }
          renderAgentPane();
          await pollAgentBridge(false);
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
        // 与底部试跑联动：在运行设置中切换参数时，同步清空该项旧的临时覆盖，保证试跑立刻使用新值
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
      async onOpenVault(vault) {
        if (!vault?.id || !draftState?.card?.id) return;
        try {
          const res = await transport.invoke({
            op: 'author_vault_open',
            card_id: draftState.card.id,
            vault_id: vault.id
          });
          if (res?.ok) {
            activeVaultModal = res;
            openModal('vault-workbench');
          } else {
            showToast(`无法打开外挂仓：${res?.error?.message || '未知错误'}`);
          }
        } catch (err) {
          showToast(`打开外挂仓异常：${err?.message || '请求失败'}`);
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
              inp.value = `这是我刚新建的卡带「${res.title}」（目录：${res.card_dir}）。我的目标是：${goal}\n请帮我把步骤、真实可执行工具（server.py 与 bindings.json）和 slots.json 落地好，然后立刻调用 cf_step_trial 真实试跑让我看到第一版真实结果！`;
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
        focusOptionKey = null;
        testDetailIdx = null;
        testSourceFilter = null;
        renderCanvasStepsBar((draftState?.card?.steps || []).map((s) => s.id), step.id);
        renderPanels();
      },
      onToggleInputPublic: uiCallbacks.onToggleInputPublic,
      onFocusOption(key, stepId) {
        focusOptionKey = key;
        if (rightCollapsed) setRightCollapsed(false);
        rightTab = 'tune';
        syncRightTabButtons();
        canvas.select(stepId);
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
            const snap = settings.autoBranchOnAi !== false
              ? recordAutoSnapshot(`MCP · ${status.agent?.client_name || 'Agent'}`, 'mcp', `${toolName}：${summary}`, [`MCP: ${toolName}`])
              : null;
            addLocalSystemMessage({
              sender: `author-mcp · ${status.agent?.client_name || 'Agent'}`,
              text: `[${toolName}] ${summary}`,
              cls: 'from-mcp',
              stepId: highlightedStepId,
              rollbackRef: snap ? { branchId: snap.prevBranchId, commitId: snap.prevCommitId } : null
            });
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
        refreshAll({ keepPositions: false });
        await loadCardSessionsFromHost(cardId);
        await pollAgentBridge(true);
        await loadRecentTrialsFromDisk();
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
    $('btn-new-card')?.addEventListener('click', () => openModal('new-card'));
    $('btn-branches').addEventListener('click', () => openModal('branches'));
    $('btn-runtime-mirror').addEventListener('click', () => openModal('runtime-mirror'));
    $('btn-export').addEventListener('click', () => { deployModalTab = 'deploy'; openModal('export'); });
    $('right-collapse-btn')?.addEventListener('click', () => setRightCollapsed(true));
    $('right-reopen-btn')?.addEventListener('click', () => setRightCollapsed(false));
    $('btn-settings').addEventListener('click', () => { settingsTab = 'drivers'; openModal('settings'); });
    $('left-conn-btn').addEventListener('click', () => { settingsTab = 'mcp'; openModal('settings'); });
    $('agent-drivers-btn').addEventListener('click', () => { settingsTab = 'drivers'; openModal('settings'); });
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
    $('expand-test-btn')?.addEventListener('click', () => openModal('test-workbench'));
    $('bd-history-select')?.addEventListener('change', (ev) => uiCallbacks.onSelectTestRunIndex(Number(ev.target.value) || 0));
    $('bd-toggle-btn')?.addEventListener('click', () => {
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
    $('right-code-entry-btn')?.addEventListener('click', () => {
      const s = getSelectedStep();
      if (s) void uiCallbacks.onOpenNodeCodeEntry({ step: s });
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
    applyRightLayout();
    bindLeftResizer();
    bindRightResizer();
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
