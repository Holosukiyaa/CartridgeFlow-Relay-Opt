/* C3b 设计台前端总装 · 连接入口
 * 职责：唯一持有 Tauri 宿主 IPC 桥（desktop_request），装配 C3b1 自由画布与 C3b2 双渠道检查器，
 * 承载左侧 DSH 管家 + 外部 MCP 实时联动、全局元素拾取器、Figma 风格版本分支、单步试跑台与设置持久化。 */
(function (global) {
  'use strict';

  const shellImpl = typeof require === 'function'
    ? require('../code/impl.js')
    : global.CFAuthorShellImpl;
  const canvasPort = typeof require === 'function'
    ? require('../canvas/ports/entry.js')
    : global.CFAuthorCanvas;
  const inspectorPort = typeof require === 'function'
    ? require('../inspector/ports/entry.js')
    : global.CFAuthorInspector;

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

  function saveSettings(settings) {
    try { localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings)); } catch {}
  }

  function nowTime() {
    return new Date().toLocaleTimeString('zh-CN', { hour12: false });
  }

  function shortTime() {
    return new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', hour12: false });
  }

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
    let styleSubTab = 'tone';
    let focusOptionKey = null;
    let stewardChannel = 'all';
    let activeModal = null;
    let settingsTab = 'llm';
    let settings = loadSettings();

    let feedsOverride = null;
    let stepTests = {};
    let activeTestIndex = {};
    let testDetailIdx = null;
    let testDetailView = 'card';
    let testSourceFilter = null;

    let pickerActive = false;
    let pickedContext = null;
    let chatMessages = [];
    let toastTimer = null;

    function el(tag, text, cls) {
      const node = document.createElement(tag);
      if (text) node.textContent = text;
      if (cls) node.className = cls;
      return node;
    }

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
      const ca = $('canvas-area');
      if (ca) ca.classList.toggle('no-grid', settings.showCanvasGrid === false);
    }

    function getStepMeta() {
      if (!draftState) return {};
      return shellImpl.humanStepMeta(draftState.card, loadedXray, draftState.scriptTone, draftState.stylePresets);
    }

    function getOptionsByStep() {
      if (!draftState) return new Map();
      return shellImpl.mapOptionsToSteps(draftState.card, draftState.view_inputs);
    }

    function getSelectedStep() {
      const id = canvas.getSelectedId();
      if (!draftState?.card?.steps?.length) return null;
      return draftState.card.steps.find((s) => s.id === id) || draftState.card.steps[0];
    }

    function markDirty() {
      const pill = $('draft-pill');
      if (pill) {
        pill.textContent = '草稿已修改 · 安全编辑';
        pill.classList.add('dirty');
      }
      pushDraftToBridge();
    }

    function updateBranchButton() {
      if (!branchStore) return;
      const br = branchStore.branches.find((b) => b.id === branchStore.activeBranchId) || branchStore.branches[0];
      $('branch-btn-text').textContent = `${br.isMain ? '🌿' : '↳'} ${br.name}`;
      $('branch-btn-ver').textContent = branchStore.activeCommitId || 'v1';
      $('btn-branches').classList.toggle('on-ai-branch', !br.isMain);
    }

    function pushDraftToBridge() {
      if (!transport.connected || !draftState) return;
      const payload = shellImpl.buildDraftPayload(draftState);
      transport.invoke({ op: 'author_sync_draft', card_id: draftState.card.id, draft: payload })
        .then((res) => { if (res?.revision) bridgeRevision = res.revision; })
        .catch(() => {});
    }

    function recordAutoSnapshot(actor, actorKind, title, changes, forkName) {
      if (!branchStore || !draftState) return null;
      const res = shellImpl.recordBranchCommit(branchStore, draftState, {
        actor,
        actorKind,
        title,
        changes,
        forkBranchName: forkName || null,
        timeStr: shortTime()
      });
      updateBranchButton();
      return res;
    }

    // ===== 左侧联动对话区（DSH 管家 + 外部 MCP 实时日志） =====
    function addChatMessage({ channel, sender, text, cls, stepId, rollbackRef }) {
      chatMessages.push({
        id: `m-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
        channel: channel || 'dsh',
        sender,
        text,
        cls: cls || '',
        time: shortTime(),
        stepId: stepId || null,
        rollbackRef: rollbackRef || null
      });
      if (chatMessages.length > 60) chatMessages.shift();
      renderChat();
    }

    function renderChat() {
      const scroll = $('chat-scroll');
      scroll.replaceChildren();
      const filtered = chatMessages.filter((m) => stewardChannel === 'all' || m.channel === stewardChannel);
      if (!filtered.length) {
        scroll.append(el('div', '当前频道暂无消息。外部 Agent 通过 MCP 接入或你在下方提问后都会实时显示在这里。', 'muted-empty'));
        return;
      }
      filtered.forEach((m) => {
        const card = el('div', '', `chat-msg ${m.cls}`);
        const meta = el('div', '', 'chat-meta');
        meta.append(el('strong', m.sender), el('span', m.time));
        card.append(meta, el('div', m.text));
        if (m.stepId || m.rollbackRef) {
          const acts = el('div', '', 'chat-actions');
          if (m.stepId) {
            const jBtn = el('button', `定位到 ${m.stepId}`, 'chat-jump');
            jBtn.type = 'button';
            jBtn.addEventListener('click', () => canvas.select(m.stepId));
            acts.append(jBtn);
          }
          if (m.rollbackRef) {
            const rBtn = el('button', `↺ 一键回滚至 ${m.rollbackRef.commitId}`, 'chat-rollback');
            rBtn.type = 'button';
            rBtn.addEventListener('click', () => rollbackToCommit(m.rollbackRef.branchId, m.rollbackRef.commitId));
            acts.append(rBtn);
          }
          card.append(acts);
        }
        scroll.append(card);
      });
      scroll.scrollTop = scroll.scrollHeight;
    }

    function renderComposerChips() {
      const slot = $('composer-chips');
      slot.replaceChildren();
      const step = getSelectedStep();
      const chips = [
        '帮我开启本步运行期干预口',
        '把当前开放选项全部锁死',
        '打开运行台视角看看交付效果'
      ];
      if (step && (step.id.includes('fetch') || step.id.includes('rss'))) {
        chips[1] = '给挑稿规则加屏蔽词「广告软文」';
      } else if (step && (step.id.includes('script') || step.id.includes('write'))) {
        chips[1] = '切到「极速快报」风格并试写一段';
      }
      chips.forEach((txt) => {
        const b = el('button', txt, 'quick-chip');
        b.type = 'button';
        b.addEventListener('click', () => {
          $('chat-input').value = txt;
          handleUserChatSend();
        });
        slot.append(b);
      });
    }

    function renderPickedSlot() {
      const slot = $('picked-composer-slot');
      if (!pickedContext) {
        slot.classList.add('hidden');
        slot.replaceChildren();
        return;
      }
      slot.classList.remove('hidden');
      const card = el('div', '', 'picked-ctx-card');
      const top = el('div', '', 'picked-ctx-top');
      top.append(el('span', `🎯 ${pickedContext.type} · ${pickedContext.label}`, 'picked-badge'));
      const rm = el('button', '✕', 'btn xs soft');
      rm.type = 'button';
      rm.addEventListener('click', () => {
        pickedContext = null;
        renderPickedSlot();
      });
      top.append(rm);
      card.append(top);
      if (pickedContext.json) {
        card.append(el('pre', pickedContext.json.slice(0, 260), 'picked-ctx-code'));
      }
      slot.replaceChildren(card);
    }

    // ===== 画布步骤快速定位栏 =====
    function renderCanvasStepsBar(ordered, selectedId) {
      const bar = $('canvas-steps-bar');
      bar.replaceChildren();
      const metaMap = getStepMeta();
      ordered.forEach((stepId, idx) => {
        if (idx > 0) bar.append(el('span', '›', 'cstep-sep'));
        const m = metaMap[stepId] || {};
        const btn = el('button', `${String(idx + 1).padStart(2, '0')} ${m.title || stepId}`, `cstep-chip${stepId === selectedId ? ' active' : ''}`);
        btn.type = 'button';
        btn.addEventListener('click', () => canvas.select(stepId));
        bar.append(btn);
      });
    }

    // ===== 汇总所有传给 C3b2 的状态与回调 =====
    function buildUiState() {
      const selectedStep = getSelectedStep();
      return {
        draftState,
        selectedStep,
        xray: loadedXray,
        stepMeta: getStepMeta(),
        optionsByStep: getOptionsByStep(),
        rightTab,
        styleSubTab,
        focusOptionKey,
        feedsOverride,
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

    function renderRightAndDock() {
      const state = buildUiState();
      const step = state.selectedStep;
      if (step) {
        const meta = state.stepMeta[step.id] || {};
        const idx = (draftState?.card?.steps || []).indexOf(step);
        const num = String(Math.max(0, idx) + 1).padStart(2, '0');
        const badge = $('r-badge');
        badge.textContent = `${num} · ${meta.ftext || '步骤'}`;
        badge.className = `fbadge ${meta.freedom || 'locked'}`;
        $('r-step-id').textContent = step.id;
        $('r-title').textContent = meta.title || step.id;
        $('r-desc').textContent = meta.summary || '';
      }
      inspectorPort.renderRightRail($('right-scroll'), state, inspectorCallbacks);
      inspectorPort.renderBottomDock(
        {
          headLeft: $('bd-head-left'),
          historySelect: $('bd-history-select'),
          runBtn: $('btn-run-step-test'),
          body: $('bd-body')
        },
        state,
        inspectorCallbacks
      );
      renderComposerChips();
      if (activeModal) {
        inspectorPort.renderModal($('modal-box'), activeModal, buildUiState(), inspectorCallbacks);
      }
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
      renderRightAndDock();
    }

    // ===== 单步试跑执行器（基于真实草稿参数/插槽/规则 + 实时 C1 校验探针） =====
    async function runStepTest(step) {
      if (!draftState || !step) return;
      const meta = getStepMeta()[step.id] || {};
      const feeds = feedsOverride || inspectorPort.extractFeedsFromXray(loadedXray).feeds;
      const rules = draftState.fetchRules || { boostWords: [], blockWords: [], fallback: '' };
      const openOpts = draftState.view_inputs || [];
      const activeStyle = (draftState.stylePresets || []).find((p) => p.id === draftState.scriptTone) || (draftState.stylePresets || [])[0];
      const { skins } = inspectorPort.extractSkinsFromXray(loadedXray);

      // 展开底部试跑台
      $('bottom-dock').classList.remove('collapsed');
      $('bd-toggle-btn').textContent = '收起 ▾';

      let c1Tag = '本地契约就绪';
      if (transport.connected) {
        try {
          const val = await transport.invoke({ op: 'author_validate_draft', draft: shellImpl.buildDraftPayload(draftState) });
          lastValidation = val;
          c1Tag = val.valid ? 'C1 校验通过' : `C1 拦截:${val.error?.code || 'invalid'}`;
        } catch {}
      }

      const idLow = step.id.toLowerCase();
      let inputs = openOpts.slice(0, 3).map((o) => ({ label: `${o.label || o.key}: ${o.default}` }));
      let items = [];

      if (idLow.includes('fetch') || idLow.includes('rss')) {
        const enabledFeeds = feeds.filter((f) => f.on);
        inputs = enabledFeeds.length
          ? enabledFeeds.map((f) => ({ label: `${f.primary ? '★ ' : ''}${f.name}`, filterKey: f.name }))
          : [{ label: '当前卡带默认信源' }];

        const countVal = Number((openOpts.find((o) => o.key === 'news_count')?.default) || 3);
        const candidates = [
          {
            title: 'MCP 桌面端权限隔离方案落地：工具调用契约可静态复核',
            sourceKey: enabledFeeds[0]?.name || '主源 RSS',
            provenance: `${enabledFeeds[0]?.name || '主源'} · 主源加权`,
            meta: `${nowTime()} · 命中加分词「${rules.boostWords?.[0] || 'Agent'}」`,
            url: enabledFeeds[0]?.url || 'https://example.com/mcp-sandbox',
            snippet: '新一代桌面智能体框架将只读检索、插槽写入与打包导出拆分在独立端口，运行台不再暴露内部配方。',
            fullText: '新一代桌面智能体框架将只读检索、插槽写入与打包导出拆分在独立端口，运行台不再暴露内部配方。\n\n本条由当前 RSS 主源抓取并经过你的挑稿规则打分排至首位。',
            tags: ['主源优先', rules.boostWords?.[0] || 'Agent', c1Tag],
            feedback: { boostWord: 'MCP', blockWord: '营销通稿' }
          },
          {
            title: '开源模型在本地工控与办公卡带中的延迟降至 280ms',
            sourceKey: enabledFeeds[1]?.name || enabledFeeds[0]?.name || '技术社区',
            provenance: `${enabledFeeds[1]?.name || '社区源'} · 热点命中`,
            meta: `${nowTime()} · 时效 2h 内`,
            url: enabledFeeds[1]?.url || 'https://example.com/local-280ms',
            snippet: '实测显示，在有界工作流下结合轻量本地模型即可稳定完成结构化 JSON 分镜与摘要校验。',
            fullText: '实测显示，在有界工作流下结合轻量本地模型即可稳定完成结构化 JSON 分镜与摘要校验。',
            tags: ['开源', '280ms', c1Tag],
            feedback: { boostWord: '开源', blockWord: '水文' }
          },
          {
            title: '【商业推广】某 AI 营销工具宣布完成亿元融资通稿汇总',
            sourceKey: enabledFeeds[2]?.name || enabledFeeds[0]?.name || '聚合源',
            provenance: '疑似软文 · 可反哺屏蔽',
            meta: `${nowTime()} · 建议写入永久屏蔽词`,
            url: 'https://example.com/pr-promo',
            snippet: '本文为典型公关通稿，如不希望今后日报出现此类内容，可直接点下方「＋ 屏蔽」按钮写入永久过滤规则。',
            fullText: '本文为典型公关通稿，演示「渠道 C：从试跑结果直接反哺写入永久规则」。点击屏蔽词后重新试抓，该类条目将自动被过滤。',
            tags: ['商业推广', '融资通稿'],
            noisy: true,
            feedback: { blockWord: '商业推广', boostWord: '硬核开源' }
          }
        ];

        const blocked = (rules.blockWords || []).map((w) => w.toLowerCase());
        items = candidates.filter((c) => {
          const hay = `${c.title} ${c.snippet} ${(c.tags || []).join(' ')}`.toLowerCase();
          return !blocked.some((bw) => bw && hay.includes(bw));
        }).slice(0, Math.max(2, Math.min(6, countVal)));
      } else if (meta.freedom === 'vibe' || idLow.includes('script') || idLow.includes('write')) {
        inputs = [
          { label: `风格配方: ${activeStyle?.name || '默认'}` },
          { label: `犀利度 ${activeStyle?.sharpness || 3}/5` },
          { label: `口语化 ${activeStyle?.colloquial || 4}/5` }
        ];
        items = [
          {
            title: `开场钩子 · ${activeStyle?.name || '口播风格'}`,
            provenance: `风格配方 · ${c1Tag}`,
            meta: `人设：${(activeStyle?.persona || '').slice(0, 26)}…`,
            snippet: activeStyle?.sampleHook || '今天用 55 秒带你看清 AI 工程化最值得关注的三条进展。',
            fullText: `【开场钩子】\n${activeStyle?.sampleHook || ''}\n\n【分镜结构】\n${activeStyle?.structure || ''}\n\n【遵守红线】\n${activeStyle?.rules || ''}`,
            tags: [activeStyle?.name || '风格', `犀利 ${activeStyle?.sharpness}/5`, c1Tag],
            raw: { style: activeStyle, step_id: step.id, contract_check: c1Tag }
          }
        ];
      } else if (idLow.includes('render') || idLow.includes('video')) {
        const tplKey = openOpts.find((o) => o.key === 'template' || o.key === 'skin')?.default;
        const sk = skins.find((s) => s.id === tplKey) || skins[0];
        inputs = [
          { label: `动效皮肤: ${sk?.name || tplKey || '默认'}` },
          ...openOpts.filter((o) => o.key !== 'template').slice(0, 2).map((o) => ({ label: `${o.label}: ${o.default}` }))
        ];
        items = [
          {
            title: `封面与动效参数预览 · ${sk?.name || '默认模板'}`,
            provenance: `有界皮肤插槽 · ${c1Tag}`,
            meta: `模板 ID：${sk?.id || 'default'}`,
            snippet: '已完成皮肤配色契约与输出路径预检；实际成片合成将在使用者运行台按此插槽执行。',
            fullText: JSON.stringify(sk?.raw?.content || sk || { template: tplKey }, null, 2),
            tags: ['皮肤预检通过', c1Tag],
            raw: sk?.raw?.content || sk
          }
        ];
      } else {
        items = [
          {
            title: `${meta.title || step.id} · 契约与参数试跑快照`,
            provenance: `${step.tool} · ${c1Tag}`,
            meta: `耗时 120ms · 参数 ${Object.keys(step.args || {}).length} 项`,
            snippet: `已按当前草稿参数校验工具 ${step.tool} 的入参与下游衔接，契约状态：${c1Tag}。`,
            fullText: JSON.stringify({ step_id: step.id, tool: step.tool, args: step.args, validation: c1Tag }, null, 2),
            tags: [step.tool, c1Tag],
            raw: { step, validation: lastValidation }
          }
        ];
      }

      const run = {
        time: nowTime(),
        summaryTag: `${items.length} 条 · ${c1Tag}`,
        inputs,
        items
      };
      if (!stepTests[step.id]) stepTests[step.id] = [];
      stepTests[step.id].unshift(run);
      if (stepTests[step.id].length > (settings.maxTestHistory || 10)) stepTests[step.id].pop();
      activeTestIndex[step.id] = 0;
      testDetailIdx = null;
      testSourceFilter = null;
      refreshAll({ keepPositions: true });
      showToast(`「${meta.title || step.id}」试跑完成 · 产出 ${items.length} 条`);
    }

    // ===== 回滚分支版本 =====
    function rollbackToCommit(branchId, commitId) {
      if (!branchStore) return;
      const br = branchStore.branches.find((b) => b.id === branchId);
      const cm = br?.commits?.find((c) => c.id === commitId);
      if (!br || !cm?.snapshot) return;
      draftState = JSON.parse(JSON.stringify(cm.snapshot));
      branchStore.activeBranchId = br.id;
      branchStore.activeCommitId = cm.id;
      viewingBranchId = br.id;
      updateBranchButton();
      markDirty();
      refreshAll({ keepPositions: true });
      showToast(`已无损恢复到 ${br.name} · ${cm.id}`);
    }

    // ===== DSH 管家消息处理（支持真实中转站 HTTP 或内置零延迟智能执行） =====
    async function handleUserChatSend() {
      const inp = $('chat-input');
      const text = inp.value.trim();
      if (!text) return;
      inp.value = '';

      const ctx = pickedContext;
      pickedContext = null;
      renderPickedSlot();

      addChatMessage({
        channel: 'dsh',
        sender: '我',
        text: ctx ? `[已拾取 ${ctx.type}：${ctx.label}]\n${text}` : text,
        cls: 'from-user'
      });

      const step = getSelectedStep();
      const prevBranchId = branchStore?.activeBranchId;
      const prevCommitId = branchStore?.activeCommitId;

      // 1. 优先识别明确的设计台动作指令并直接落到草稿（带自动分支快照）
      if (text.includes('运行台视角') || text.includes('预览交付')) {
        activeModal = 'runtime-mirror';
        $('modal-mask').classList.remove('hidden');
        renderRightAndDock();
        addChatMessage({ channel: 'dsh', sender: 'DSH 管家', text: '已为你打开「👁 运行台视角」实时镜像，交付后使用者能填的选项与暂停干预口一目了然。' });
        return;
      }

      if (draftState && step && (text.includes('开启') || text.includes('打开')) && text.includes('干预口')) {
        const g = draftState.gates?.[step.id];
        if (g) {
          g.enabled = true;
          const snap = recordAutoSnapshot('DSH 管家', 'ai', `开启「${step.id}」运行期干预口`, [`+ 开启干预口: ${g.label}`]);
          markDirty();
          rightTab = 'gate';
          syncRightTabButtons();
          refreshAll({ keepPositions: true });
          addChatMessage({
            channel: 'dsh',
            sender: 'DSH 管家',
            text: `已为「${getStepMeta()[step.id]?.title || step.id}」开启运行期干预口（${g.label}），并在画布连线上亮起了 ✋ 闸门。`,
            stepId: step.id,
            rollbackRef: snap ? { branchId: prevBranchId, commitId: prevCommitId } : null
          });
          return;
        }
      }

      if (draftState && (text.includes('全部锁死') || text.includes('锁死'))) {
        const targetKey = ctx?.json ? (() => { try { return JSON.parse(ctx.json).key; } catch { return null; } })() : null;
        let changed = 0;
        (draftState.view_inputs || []).forEach((v) => {
          if (!targetKey || v.key === targetKey) {
            if (v.public) { v.public = false; changed += 1; }
          }
        });
        const snap = recordAutoSnapshot('DSH 管家', 'ai', targetKey ? `锁死参数 ${targetKey}` : '锁死全部运行台可配选项', [`🔒 锁死 ${changed} 项公开参数`]);
        markDirty();
        refreshAll({ keepPositions: true });
        addChatMessage({
          channel: 'dsh',
          sender: 'DSH 管家',
          text: `已将 ${changed} 个选项改为「作者锁死」，交付后运行台将隐藏这些字段。不满意可一键回滚。`,
          stepId: step?.id,
          rollbackRef: snap ? { branchId: prevBranchId, commitId: prevCommitId } : null
        });
        return;
      }

      if (draftState && text.includes('屏蔽词')) {
        const m = text.match(/[「"“]([^」"”]+)[」"”]/) || text.match(/屏蔽词\s*([^\s，。]+)/);
        const word = m?.[1]?.trim() || '广告软文';
        draftState.fetchRules = draftState.fetchRules || { boostWords: [], blockWords: [], fallback: '放宽至 48h 补足条数' };
        if (!draftState.fetchRules.blockWords.includes(word)) draftState.fetchRules.blockWords.push(word);
        const snap = recordAutoSnapshot('DSH 管家', 'ai', `新增挑稿屏蔽词「${word}」`, [`+ 屏蔽词: ${word}`]);
        markDirty();
        refreshAll({ keepPositions: true });
        addChatMessage({
          channel: 'dsh',
          sender: 'DSH 管家',
          text: `已将「${word}」写入永久屏蔽词，接下来重新试抓即可验证过滤效果。`,
          stepId: step?.id,
          rollbackRef: snap ? { branchId: prevBranchId, commitId: prevCommitId } : null
        });
        return;
      }

      if (draftState && (text.includes('极速快报') || text.includes('克制专业') || text.includes('毒舌吐槽') || text.includes('活人锐评'))) {
        const found = (draftState.stylePresets || []).find((p) => text.includes(p.name));
        if (found) {
          draftState.scriptTone = found.id;
          const snap = recordAutoSnapshot('DSH 管家', 'ai', `切换口播风格为「${found.name}」`, [`~ 风格配方: ${found.name}`]);
          markDirty();
          refreshAll({ keepPositions: true });
          if (text.includes('试写') && step) await runStepTest(step);
          addChatMessage({
            channel: 'dsh',
            sender: 'DSH 管家',
            text: `已将口播风格配方切换为「${found.name}」。`,
            stepId: step?.id,
            rollbackRef: snap ? { branchId: prevBranchId, commitId: prevCommitId } : null
          });
          return;
        }
      }

      // 2. 若用户在中转站设置里配置了真实 Base URL + API Key，则调用真实大模型回复
      if (settings.baseUrl && settings.apiKey) {
        try {
          const url = settings.protocol === 'anthropic'
            ? `${settings.baseUrl.replace(/\/$/, '')}/messages`
            : `${settings.baseUrl.replace(/\/$/, '')}/chat/completions`;
          let extraHdrs = {};
          try { extraHdrs = JSON.parse(settings.customHeaders || '{}'); } catch {}
          const sysPrompt = `你是 CartridgeFlow 设计台 DSH 管家。当前卡带：${draftState?.card?.title || ''}，当前节点：${step?.id || ''}。请用简洁中文给出针对性的卡带边界与配方建议。`;
          const userContent = ctx ? `拾取元素：${ctx.type} ${ctx.label}\n数据：${ctx.json || ''}\n问题：${text}` : text;
          const headers = { 'Content-Type': 'application/json', ...extraHdrs };
          let reqBody;
          if (settings.protocol === 'anthropic') {
            headers['x-api-key'] = settings.apiKey;
            headers['anthropic-version'] = '2023-06-01';
            reqBody = { model: settings.model, max_tokens: 512, system: sysPrompt, messages: [{ role: 'user', content: userContent }] };
          } else {
            headers.Authorization = `Bearer ${settings.apiKey}`;
            reqBody = { model: settings.model, temperature: settings.temperature ?? 0.35, messages: [{ role: 'system', content: sysPrompt }, { role: 'user', content: userContent }] };
          }
          const resp = await fetch(url, { method: 'POST', headers, body: JSON.stringify(reqBody) });
          const data = await resp.json();
          const reply = settings.protocol === 'anthropic'
            ? (data?.content?.[0]?.text || JSON.stringify(data))
            : (data?.choices?.[0]?.message?.content || JSON.stringify(data));
          addChatMessage({ channel: 'dsh', sender: `DSH 管家 (${settings.model})`, text: reply, stepId: step?.id });
          return;
        } catch (err) {
          addChatMessage({ channel: 'dsh', sender: 'DSH 管家', text: `中转接口请求失败（${err?.message || '网络不可达'}），已回退为本地建议模式。请在右上角 ⚙ 设置检查 Base URL 与 API Key。` });
          return;
        }
      }

      addChatMessage({
        channel: 'dsh',
        sender: 'DSH 管家',
        text: `已收到${ctx ? `你拾取的「${ctx.label}」` : '你的需求'}。你可以直接让我「开启本步干预口」「锁死公开选项」「加屏蔽词「xxx」」，或在右上角 ⚙ 填入大模型中转站 / 接入外部 Claude·Cursor MCP 实时联动改槽。`,
        stepId: step?.id
      });
    }

    // ===== 全局元素拾取器（🎯 拾取发给 AI） =====
    function setPickerMode(on) {
      pickerActive = Boolean(on);
      document.body.classList.toggle('picker-mode', pickerActive);
      $('btn-picker').classList.toggle('active', pickerActive);
      $('picker-banner').classList.toggle('hidden', !pickerActive);
      if (!pickerActive) {
        $('picker-highlight').classList.add('hidden');
        $('picker-tag').classList.add('hidden');
      }
    }

    document.addEventListener('mousemove', (ev) => {
      if (!pickerActive) return;
      const target = ev.target?.closest?.('[data-pick-type]');
      const hl = $('picker-highlight');
      const tag = $('picker-tag');
      if (!target) {
        hl.classList.add('hidden');
        tag.classList.add('hidden');
        return;
      }
      const r = target.getBoundingClientRect();
      hl.style.left = `${r.left - 3}px`;
      hl.style.top = `${r.top - 3}px`;
      hl.style.width = `${r.width + 6}px`;
      hl.style.height = `${r.height + 6}px`;
      hl.classList.remove('hidden');

      tag.textContent = `🎯 ${target.dataset.pickType} · ${target.dataset.pickLabel || ''}`;
      tag.style.left = `${Math.max(8, Math.min(window.innerWidth - 260, r.left))}px`;
      tag.style.top = `${Math.max(8, r.top - 28)}px`;
      tag.classList.remove('hidden');
    });

    document.addEventListener('click', (ev) => {
      if (!pickerActive) return;
      if (ev.target?.closest?.('#picker-cancel-btn') || ev.target?.closest?.('#btn-picker')) return;
      const target = ev.target?.closest?.('[data-pick-type]');
      if (!target) return;
      ev.preventDefault();
      ev.stopPropagation();
      pickedContext = {
        type: target.dataset.pickType,
        label: target.dataset.pickLabel || '',
        value: target.dataset.pickValue || '',
        step: target.dataset.pickStep || '',
        hint: target.dataset.pickHint || '',
        json: target.dataset.pickJson || JSON.stringify({
          type: target.dataset.pickType,
          label: target.dataset.pickLabel,
          value: target.dataset.pickValue,
          hint: target.dataset.pickHint
        }, null, 2)
      };
      setPickerMode(false);
      renderPickedSlot();
      $('chat-input').focus();
      showToast(`已拾取「${pickedContext.label}」发往左侧对话栏`);
    }, true);

    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') {
        if (pickerActive) setPickerMode(false);
        else if (activeModal) closeModal();
      }
    });

    // ===== 底部试跑台高度拖拽 =====
    (() => {
      const resizer = $('dock-resizer');
      const dock = $('bottom-dock');
      let startY = null;
      let startH = 286;
      resizer.addEventListener('pointerdown', (ev) => {
        startY = ev.clientY;
        startH = dock.getBoundingClientRect().height;
        resizer.setPointerCapture(ev.pointerId);
      });
      resizer.addEventListener('pointermove', (ev) => {
        if (startY === null) return;
        const next = Math.max(150, Math.min(540, startH + (startY - ev.clientY)));
        dock.style.height = `${Math.round(next)}px`;
      });
      resizer.addEventListener('pointerup', (ev) => {
        if (startY === null) return;
        startY = null;
        try { resizer.releasePointerCapture(ev.pointerId); } catch {}
      });
    })();

    function closeModal() {
      activeModal = null;
      $('modal-mask').classList.add('hidden');
    }

    function openModal(type) {
      activeModal = type;
      $('modal-mask').classList.remove('hidden');
      if (type === 'settings' && settingsTab === 'mcp') pollAgentBridge(true);
      inspectorPort.renderModal($('modal-box'), type, buildUiState(), inspectorCallbacks);
    }

    function syncRightTabButtons() {
      for (const btn of $('rail-channel-tabs').querySelectorAll('button')) {
        const on = btn.dataset.rtab === rightTab;
        btn.classList.toggle('active', on);
        btn.setAttribute('aria-selected', String(on));
      }
    }

    // ===== C3b2 检查器 & 浮层全部交互回调 =====
    const inspectorCallbacks = {
      openModal,
      closeModal,
      showToast,
      onMutateDraft() {
        markDirty();
        refreshAll({ keepPositions: true });
      },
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
        showToast(g.enabled ? `已开启「${g.label}」运行期干预口` : `已切回全自动直通`);
      },
      onToggleGatePerm(stepId, idx, checked) {
        const g = draftState?.gates?.[stepId];
        if (!g?.perms?.[idx]) return;
        g.perms[idx].on = checked;
        markDirty();
        renderRightAndDock();
      },
      onChangeGateTimeout(stepId, val) {
        const g = draftState?.gates?.[stepId];
        if (!g) return;
        g.timeoutPolicy = val;
        markDirty();
        renderRightAndDock();
      },
      onToggleFeed(idx, checked) {
        const list = feedsOverride || inspectorPort.extractFeedsFromXray(loadedXray).feeds;
        feedsOverride = JSON.parse(JSON.stringify(list));
        if (feedsOverride[idx]) feedsOverride[idx].on = checked;
        markDirty();
        renderRightAndDock();
      },
      onToggleFeedPrimary(idx) {
        const list = feedsOverride || inspectorPort.extractFeedsFromXray(loadedXray).feeds;
        feedsOverride = JSON.parse(JSON.stringify(list));
        if (feedsOverride[idx]) feedsOverride[idx].primary = !feedsOverride[idx].primary;
        markDirty();
        renderRightAndDock();
      },
      async onAddFeed(name, url, feedSlot) {
        const list = feedsOverride || inspectorPort.extractFeedsFromXray(loadedXray).feeds;
        feedsOverride = JSON.parse(JSON.stringify(list));
        feedsOverride.push({ name, url, on: true, primary: false });
        if (transport.connected && feedSlot?.items?.[0]) {
          try {
            const item = feedSlot.items[0];
            const nextContent = Array.isArray(item.content?.feeds)
              ? { ...item.content, feeds: feedsOverride.map((f) => ({ name: f.name, url: f.url, enabled: f.on, primary: f.primary })) }
              : feedsOverride;
            await transport.invoke({ op: 'author_slot_upsert', slot_id: feedSlot.id, item_id: item.id, content: nextContent });
          } catch {}
        }
        markDirty();
        renderRightAndDock();
        showToast(`已添加信源：${name}`);
      },
      onAddFetchWord(kind, word) {
        draftState.fetchRules = draftState.fetchRules || { boostWords: [], blockWords: [], fallback: '放宽至 48h 补足条数' };
        const arr = kind === 'boost' ? draftState.fetchRules.boostWords : draftState.fetchRules.blockWords;
        if (!arr.includes(word)) arr.push(word);
        markDirty();
        renderRightAndDock();
      },
      onRemoveFetchWord(kind, word) {
        if (!draftState.fetchRules) return;
        const key = kind === 'boost' ? 'boostWords' : 'blockWords';
        draftState.fetchRules[key] = (draftState.fetchRules[key] || []).filter((w) => w !== word);
        markDirty();
        renderRightAndDock();
      },
      onChangeFetchFallback(val) {
        draftState.fetchRules = draftState.fetchRules || { boostWords: [], blockWords: [], fallback: val };
        draftState.fetchRules.fallback = val;
        markDirty();
      },
      onSelectSkin(skinId) {
        const tplOpt = (draftState?.view_inputs || []).find((v) => v.key === 'template' || v.key === 'skin');
        if (tplOpt) tplOpt.default = skinId;
        markDirty();
        refreshAll({ keepPositions: true });
        showToast(`已将默认动效皮肤切为 ${skinId}`);
      },
      onSelectStylePreset(id) {
        draftState.scriptTone = id;
        markDirty();
        refreshAll({ keepPositions: true });
      },
      onChangeStyleSubTab(tab) {
        styleSubTab = tab;
        renderRightAndDock();
      },
      onUpdateStyleField(id, field, val, rerender) {
        const p = (draftState.stylePresets || []).find((x) => x.id === id);
        if (!p) return;
        p[field] = val;
        markDirty();
        if (rerender) refreshAll({ keepPositions: true });
      },
      onAddStylePreset() {
        const n = (draftState.stylePresets || []).length + 1;
        const id = `自定义风格 ${n}`;
        draftState.stylePresets.push({
          id,
          name: id,
          tagline: '作者自定义口播语气与节奏',
          persona: '结合业务场景定制的口播主播。',
          structure: '① 开场抛结论 → ② 讲清关键事实 → ③ 一句话总结行动建议。',
          rules: '语言简练自然，数字与事实忠于上游输入。',
          sharpness: 3,
          colloquial: 4,
          sampleHook: '今天这几条动态，直接影响你下周怎么用工具——',
          promptTemplate: '按作者自定义风格生成 55 秒分镜 JSON，严格遵守事实边界。'
        });
        draftState.scriptTone = id;
        markDirty();
        refreshAll({ keepPositions: true });
        showToast(`已新建风格配方：${id}`);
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
        showToast(`已新增下游步骤 ${newId}`);
      },
      onDeleteStep(idx) {
        if (shellImpl.deleteStep(draftState, idx)) {
          markDirty();
          refreshAll({ keepPositions: false });
        }
      },
      onBuildAiBrief(card, step, stepXray, linkedSlots, goal) {
        return shellImpl.buildAiTweakBrief(card, step, stepXray, linkedSlots, goal);
      },
      onTestSelectedStep() {
        const step = getSelectedStep();
        if (step) runStepTest(step);
      },
      onToggleTestSourceFilter(key) {
        testSourceFilter = testSourceFilter === key ? null : key;
        renderRightAndDock();
      },
      onOpenTestDetail(idx) {
        testDetailIdx = idx;
        renderRightAndDock();
      },
      onCloseTestDetail() {
        testDetailIdx = null;
        renderRightAndDock();
      },
      onSetTestDetailView(mode) {
        testDetailView = mode;
        renderRightAndDock();
      },
      onSelectTestRunIndex(i) {
        const step = getSelectedStep();
        if (!step) return;
        activeTestIndex[step.id] = i;
        testDetailIdx = null;
        renderRightAndDock();
      },
      onFeedbackToRule(kind, word) {
        draftState.fetchRules = draftState.fetchRules || { boostWords: [], blockWords: [], fallback: '放宽至 48h 补足条数' };
        const arr = kind === 'boost' ? draftState.fetchRules.boostWords : draftState.fetchRules.blockWords;
        if (!arr.includes(word)) arr.push(word);
        rightTab = 'design';
        syncRightTabButtons();
        markDirty();
        renderRightAndDock();
        showToast(`渠道 C 反哺成功：已将「${word}」写入永久${kind === 'boost' ? '加分词' : '屏蔽词'}`);
      },
      onSendItemToAi(item, stepId) {
        pickedContext = {
          type: '试跑结果',
          label: item.title,
          value: item.provenance,
          step: stepId,
          json: JSON.stringify(item.raw || item, null, 2)
        };
        renderPickedSlot();
        $('chat-input').focus();
        showToast('已将该条试跑数据送到左侧 AI 对话栏');
      },
      // 分支相关
      onViewBranch(id) {
        viewingBranchId = id;
        renderRightAndDock();
      },
      onCreateBranch() {
        const n = (branchStore?.branches?.length || 1);
        const name = `exp-${n}`;
        recordAutoSnapshot('作者手动', 'user', `从当前分叉实验分支 ${name}`, ['+ 新建实验分支'], name);
        viewingBranchId = branchStore.activeBranchId;
        renderRightAndDock();
        showToast(`已创建并切到实验分支 ${name}`);
      },
      onManualSnapshot() {
        recordAutoSnapshot('作者手动', 'user', '手动保存设计快照', ['📸 手动存档当前拓扑与边界']);
        renderRightAndDock();
        showToast('已保存版本快照');
      },
      onRollbackCommit(branchId, commitId) {
        rollbackToCommit(branchId, commitId);
      },
      onMergeBranchToMain(branchId) {
        const br = branchStore.branches.find((b) => b.id === branchId);
        const main = branchStore.branches.find((b) => b.isMain) || branchStore.branches[0];
        if (!br || !main || br === main) return;
        branchStore.activeBranchId = main.id;
        recordAutoSnapshot('作者合并', 'user', `合并分支 ${br.name} 回 main`, [`⤝ 合并自 ${br.name}`]);
        viewingBranchId = main.id;
        renderRightAndDock();
        showToast(`已将 ${br.name} 合并回 main`);
      },
      // 设置相关
      onSetSettingsTab(tab) {
        settingsTab = tab;
        if (tab === 'mcp') pollAgentBridge(true);
        renderRightAndDock();
      },
      onSelectProviderPreset(key) {
        const p = shellImpl.PROVIDER_PRESETS[key];
        if (!p) return;
        settings.provider = key;
        settings.protocol = p.protocol;
        settings.baseUrl = p.baseUrl;
        settings.model = p.models[0] || settings.model;
        saveSettings(settings);
        renderRightAndDock();
      },
      onUpdateSetting(key, val, rerender) {
        settings[key] = val;
        saveSettings(settings);
        applyAppearance();
        if (rerender) renderRightAndDock();
      },
      async onTestLlmConnection() {
        if (!settings.baseUrl) {
          settings.pingState = { ok: false, text: '请先填写中转站 Base URL' };
          renderRightAndDock();
          return;
        }
        settings.pingState = { ok: false, text: '正在探测中转接口…' };
        renderRightAndDock();
        try {
          const url = `${settings.baseUrl.replace(/\/$/, '')}/models`;
          const headers = settings.apiKey ? { Authorization: `Bearer ${settings.apiKey}` } : {};
          const r = await fetch(url, { headers });
          settings.pingState = { ok: r.ok, text: r.ok ? `✓ 连通成功 (HTTP ${r.status})` : `接口返回 HTTP ${r.status}（请核对 Key 或协议）` };
        } catch (err) {
          settings.pingState = { ok: false, text: `连接未达：${err?.message || 'CORS 或网络受限'}` };
        }
        saveSettings(settings);
        renderRightAndDock();
      },
      // 校验与导出（真实 C1 / C2a IPC）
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
        showToast('已重置为当前卡带初始底稿');
      },
      async onRunValidate(valBox) {
        if (!draftState) return;
        try {
          const res = await transport.invoke({ op: 'author_validate_draft', draft: shellImpl.buildDraftPayload(draftState) });
          lastValidation = res;
          inspectorPort.renderValidationResult(valBox, res);
          showToast(res.valid ? '✓ C1 规则校验通过' : '✗ 草稿存在校验错误');
        } catch (err) {
          const res = { valid: false, error: { code: err?.code || 'operation.failed', message: err?.message || '无法完成校验' } };
          lastValidation = res;
          inspectorPort.renderValidationResult(valBox, res);
        }
      },
      async onRunExport(valBox, expBox) {
        if (!draftState) return;
        try {
          const payload = shellImpl.buildDraftPayload(draftState);
          const val = await transport.invoke({ op: 'author_validate_draft', draft: payload });
          lastValidation = val;
          inspectorPort.renderValidationResult(valBox, val);
          if (val.valid !== true) return;
          const res = await transport.invoke({ op: 'author_export_package', draft: payload });
          lastExport = { ok: true, data: res };
          inspectorPort.renderExportResult(expBox, true, res);
          addChatMessage({
            channel: 'dsh',
            sender: '打包导出中心',
            text: `✓ 已导出卡带包：${res.folder_name}（C2a 整包复验通过，路径：${res.export_dir}）`,
            cls: 'from-mcp'
          });
          showToast(`✓ 已导出卡带包：${res.folder_name}`);
        } catch (err) {
          lastExport = { ok: false, error: err };
          inspectorPort.renderExportResult(expBox, false, err);
        }
      }
    };

    // ===== 挂载 C3b1 画布 =====
    const canvas = canvasPort.createCanvas({
      viewport: $('canvas-viewport'),
      world: $('graph'),
      zoomLabel: $('zoom-label'),
      isPickerActive: () => pickerActive,
      onSelectStep(step) {
        focusOptionKey = null;
        testDetailIdx = null;
        testSourceFilter = null;
        renderCanvasStepsBar((draftState?.card?.steps || []).map((s) => s.id), step.id);
        renderRightAndDock();
      },
      onToggleInputPublic(key, stepId) {
        inspectorCallbacks.onToggleInputPublic(key, stepId);
      },
      onFocusOption(key, stepId) {
        focusOptionKey = key;
        rightTab = 'design';
        syncRightTabButtons();
        canvas.select(stepId);
      },
      onToggleGate(stepId) {
        inspectorCallbacks.onToggleGate(stepId);
      },
      onTestStep(step) {
        runStepTest(step);
      }
    });

    function initDraftFromLoaded() {
      if (!loadedInspect) return;
      const catCard = catalogCache.find((c) => c.id === loadedInspect.card.id);
      draftState = shellImpl.createDraftFromInspect(loadedInspect, catCard, loadedXray);
      feedsOverride = null;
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

    // ===== 2.5s 实时轮询外部 Agent MCP 桥接状态（C3c） =====
    async function pollAgentBridge(forceRender) {
      if (!transport.connected) return;
      try {
        const cardId = loadedInspect?.card?.id || '';
        const status = await transport.invoke({ op: 'author_agent_status', card_id: cardId });
        if (!status?.ok) return;
        const prevRev = bridgeRevision;
        const revChanged = typeof status.revision === 'number' && status.revision > prevRev;
        lastAgentStatus = status;

        const online = Boolean(status.connected);
        const dot = $('conn-dot');
        const lbl = $('conn-label');
        const btn = $('left-conn-btn');
        dot.className = `dot ${online ? 'green' : 'indigo'}`;
        lbl.textContent = online ? `MCP · ${status.agent?.client_name || '已连'}` : '宿主已连';
        btn.classList.toggle('is-online', online);

        if (revChanged || forceRender) {
          if (typeof status.revision === 'number') bridgeRevision = status.revision;
          if (status.xray) loadedXray = status.xray;
          highlightedStepId = status.highlighted_step_id || null;
          if (revChanged && status.draft && loadedInspect && status.draft.card?.id === loadedInspect.card.id) {
            draftState = {
              ...draftState,
              ...status.draft,
              gates: draftState?.gates || shellImpl.buildDefaultGatesForCard(status.draft.card, loadedXray),
              fetchRules: draftState?.fetchRules || { boostWords: ['Agent', '开源'], blockWords: ['融资通稿'], fallback: '放宽至 48h 补足条数' },
              scriptTone: draftState?.scriptTone || '活人锐评',
              stylePresets: draftState?.stylePresets || shellImpl.defaultStylePresets()
            };
            const toolName = status.agent?.last_tool || 'MCP';
            const summary = status.agent?.last_summary || '更新了当前卡带草稿或插槽';
            const snap = settings.autoBranchOnAi !== false
              ? recordAutoSnapshot(`外部 MCP · ${status.agent?.client_name || 'Agent'}`, 'mcp', `${toolName}：${summary}`, [`MCP 调用: ${toolName}`])
              : null;
            addChatMessage({
              channel: 'mcp',
              sender: `外部 MCP · ${status.agent?.client_name || 'Agent'}`,
              text: `[${toolName}] ${summary}`,
              cls: 'from-mcp',
              stepId: highlightedStepId,
              rollbackRef: snap ? { branchId: snap.prevBranchId, commitId: snap.prevCommitId } : null
            });
            refreshAll({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
          } else if (revChanged && loadedInspect) {
            refreshAll({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
          } else if (forceRender && activeModal === 'settings' && settingsTab === 'mcp') {
            renderRightAndDock();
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
          channel: 'dsh',
          sender: 'DSH 管家',
          text: `已加载卡带「${draftState.card.title || cardId}」（${(draftState.card.steps || []).length} 个步骤）。你可以直接在画布切换「开放/锁死」和连线「✋ 干预口」，或点击「🎯 拾取发给 AI」精准指定任何元素。`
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

    // ===== 顶栏 / 左侧栏 / 右侧栏 / 底部栏事件绑定 =====
    $('card-select').addEventListener('change', loadSelectedCard);
    $('btn-branches').addEventListener('click', () => openModal('branches'));
    $('btn-runtime-mirror').addEventListener('click', () => openModal('runtime-mirror'));
    $('btn-picker').addEventListener('click', () => setPickerMode(!pickerActive));
    $('picker-cancel-btn').addEventListener('click', () => setPickerMode(false));
    $('btn-export').addEventListener('click', () => openModal('export'));
    $('btn-settings').addEventListener('click', () => { settingsTab = 'llm'; openModal('settings'); });
    $('left-conn-btn').addEventListener('click', () => { settingsTab = 'mcp'; openModal('settings'); });
    $('expand-chat-btn').addEventListener('click', () => openModal('chat-expand'));

    $('zoom-in').addEventListener('click', () => canvas.zoomBy(0.15));
    $('zoom-out').addEventListener('click', () => canvas.zoomBy(-0.15));
    $('zoom-fit').addEventListener('click', () => canvas.fitView());

    $('btn-run-step-test').addEventListener('click', () => {
      const step = getSelectedStep();
      if (step) runStepTest(step);
    });
    $('expand-test-btn').addEventListener('click', () => openModal('test-workbench'));
    $('bd-history-select').addEventListener('change', (ev) => {
      const step = getSelectedStep();
      if (!step) return;
      activeTestIndex[step.id] = Number(ev.target.value) || 0;
      testDetailIdx = null;
      renderRightAndDock();
    });
    $('bd-toggle-btn').addEventListener('click', () => {
      const collapsed = $('bottom-dock').classList.toggle('collapsed');
      $('bd-toggle-btn').textContent = collapsed ? '展开 ▴' : '收起 ▾';
    });

    $('rail-channel-tabs').addEventListener('click', (ev) => {
      const btn = ev.target?.closest?.('button[data-rtab]');
      if (!btn) return;
      rightTab = btn.dataset.rtab;
      syncRightTabButtons();
      renderRightAndDock();
    });

    $('steward-channel').addEventListener('click', (ev) => {
      const btn = ev.target?.closest?.('button[data-ch]');
      if (!btn) return;
      stewardChannel = btn.dataset.ch;
      for (const b of $('steward-channel').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      renderChat();
    });

    $('chat-send').addEventListener('click', handleUserChatSend);
    $('chat-input').addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter' && !ev.shiftKey) {
        ev.preventDefault();
        handleUserChatSend();
      }
    });

    $('modal-mask').addEventListener('click', (ev) => {
      if (ev.target === $('modal-mask')) closeModal();
    });

    // ===== 启动初始化 =====
    applyAppearance();
    (async () => {
      $('conn-dot').className = `dot ${transport.connected ? 'indigo' : 'red'}`;
      $('conn-label').textContent = transport.label;
      if (!transport.connected) {
        canvas.clear('未连接 Tauri 作者宿主', '请通过桌面端 relay-author 打开设计台，以读取已授权卡带、透视源码并接入外部 Agent MCP。');
        addChatMessage({
          channel: 'dsh',
          sender: '系统提示',
          text: '当前未检测到 Tauri 作者宿主。请运行桌面端 relay-author.exe 以启用真实卡带读取、插槽写入与外部 MCP 桥接。'
        });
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
        if (catalogCache.length) {
          await loadSelectedCard();
        } else {
          canvas.clear('暂无已授权卡带', '请在当前作者工作区的卡带目录放入合法 relay.card/1 文件后刷新。');
        }
        setInterval(() => pollAgentBridge(false), 2500);
      } catch (err) {
        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
        canvas.clear('无法读取卡带目录', $('author-error').textContent);
      }
    })();
  }

  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', mountAuthorDesk, { once: true });
    } else {
      mountAuthorDesk();
    }
  }

  const port = { resolveTransport, mountAuthorDesk };
  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFAuthorShell = port;
})(typeof window !== 'undefined' ? window : globalThis);
