/* C3b 设计台前端总装 · 连接入口
 * 职责：唯一持有 Tauri 宿主 IPC 桥（desktop_request），装配 C3b1 无限自由画布（含节点原地展开）
 * 与 C3b2 节点展开渲染/右侧交付选项与 AI 助手面板，合并巡检与编辑为统一草稿流并实时同步外部 Agent。 */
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

  function resolveTransport() {
    if (typeof global.__CF_AUTHOR_TRANSPORT__ === 'function') {
      return { connected: true, label: '外部测试传输层已注入', invoke: global.__CF_AUTHOR_TRANSPORT__ };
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
      label: '未连接宿主',
      invoke: () => Promise.reject({ code: 'host.disconnected', message: '请通过 relay-author 桌面程序打开设计台。' })
    };
  }

  function mountAuthorDesk() {
    const $ = (id) => document.getElementById(id);
    const transport = resolveTransport();

    let revision = 0;
    let catalogCache = [];
    let loadedInspect = null;
    let loadedXray = null;
    let draftState = null;
    let isDirty = false;
    let bridgeRevision = 0;
    let highlightedStepId = null;
    let rightCollapsed = false;

    function el(tag, text, cls) {
      const node = document.createElement(tag);
      if (text) node.textContent = text;
      if (cls) node.className = cls;
      return node;
    }

    function activeCard() {
      return draftState ? draftState.card : loadedInspect?.card || null;
    }

    function activePlan() {
      if (draftState) return (draftState.card.steps || []).map((s) => s.id);
      return loadedInspect?.validation?.plan || [];
    }

    function setDirty(dirty) {
      isDirty = Boolean(dirty);
      const pill = $('draft-status-pill');
      pill.textContent = isDirty ? '草稿有未导出修改' : '草稿安全编辑';
      pill.classList.toggle('is-draft', isDirty);
      $('draft-reset-btn').classList.toggle('hidden', !isDirty);
    }

    function setRightCollapsed(collapsed) {
      rightCollapsed = Boolean(collapsed);
      $('app-shell').classList.toggle('right-collapsed', rightCollapsed);
      $('toggle-right-btn').setAttribute('aria-pressed', String(rightCollapsed));
      $('toggle-right-btn').title = rightCollapsed ? '展开右侧栏' : '收起右侧栏';
      requestAnimationFrame(() => canvas.fitView());
    }

    function setRightTab(tab) {
      if (rightCollapsed) setRightCollapsed(false);
      const map = {
        delivery: ['rtab-delivery', 'panel-delivery'],
        agent: ['rtab-agent', 'panel-agent']
      };
      for (const [key, [btnId, panelId]] of Object.entries(map)) {
        const on = key === tab;
        $(btnId).classList.toggle('active', on);
        $(btnId).setAttribute('aria-selected', String(on));
        $(panelId).classList.toggle('hidden', !on);
      }
      if (tab === 'agent') pollAgentBridge(true);
    }

    function renderDirectory(ordered, selectedId) {
      const list = $('directory-list');
      list.replaceChildren();
      $('step-count-tag').textContent = `${ordered.length} 步`;
      const xraySteps = loadedXray?.steps || {};
      ordered.forEach((stepId, idx) => {
        const freedom = xraySteps[stepId]?.freedom || 'locked';
        const li = document.createElement('li');
        const btn = el('button', '', `directory-row${stepId === selectedId ? ' selected' : ''}`);
        btn.type = 'button';
        const dotCls = freedom === 'slot' ? 'dot indigo' : (freedom === 'vibe' ? 'dot amber' : 'dot green');
        btn.append(
          el('i', '', dotCls),
          el('span', String(idx + 1).padStart(2, '0'), 'directory-number'),
          el('span', stepId, 'directory-name')
        );
        btn.addEventListener('click', () => {
          canvas.focusStep(stepId, true);
        });
        li.append(btn);
        list.append(li);
      });
    }

    function pushDraftToBridge() {
      if (!transport.connected || !draftState) return;
      const payload = shellImpl.buildDraftPayload(draftState, {
        title: $('draft-title').value,
        exportName: $('draft-export-name').value,
        stewardNote: $('draft-steward-note').value
      });
      transport.invoke({ op: 'author_sync_draft', card_id: draftState.card.id, draft: payload })
        .then((res) => { if (res?.revision) bridgeRevision = res.revision; })
        .catch(() => {});
    }

    function onDraftMutated(opts = {}) {
      setDirty(true);
      pushDraftToBridge();
      if (opts.refreshCanvas) {
        refreshCanvas({ keepPositions: opts.keepPositions !== false, selectedId: opts.selectedId });
      }
    }

    const nodeCallbacks = {
      onRenameStep(step, nextId) {
        if (shellImpl.renameStep(draftState, step, nextId)) {
          onDraftMutated({ refreshCanvas: true, keepPositions: true, selectedId: nextId });
        }
      },
      onChangeTool(step, alias) {
        step.tool = alias;
        onDraftMutated({ refreshCanvas: true, keepPositions: true, selectedId: step.id });
      },
      onChangeDep(step, depId) {
        shellImpl.changeStepDependency(step, depId);
        onDraftMutated({ refreshCanvas: true, keepPositions: true, selectedId: step.id });
      },
      onDeleteStep(idx) {
        if (shellImpl.deleteStep(draftState, idx)) {
          onDraftMutated({ refreshCanvas: true, keepPositions: false });
        }
      },
      onFocusStep(stepId) {
        canvas.focusStep(stepId, true);
      },
      onSelectSlotDefault(inputKey, itemId) {
        if (!draftState?.view_inputs) return;
        const inp = draftState.view_inputs.find((i) => i.key === inputKey);
        if (!inp) return;
        if (Array.isArray(inp.choices) && !inp.choices.includes(itemId)) {
          inp.choices.push(itemId);
        }
        inp.default = itemId;
        inspectorPort.renderDraftInputs($('draft-inputs-list'), draftState, () => {
          onDraftMutated({ refreshCanvas: true, keepPositions: true });
        });
        onDraftMutated({ refreshCanvas: true, keepPositions: true, selectedId: canvas.getSelectedId() });
      },
      onBuildAiBrief(card, step, stepXray, linkedSlots, goal) {
        return shellImpl.buildAiTweakBrief(card, step, stepXray, linkedSlots, goal);
      }
    };

    const canvas = canvasPort.createCanvas({
      viewport: $('canvas-viewport'),
      world: $('graph'),
      zoomLabel: $('zoom-label'),
      onSelectStep(step) {
        if (step) renderDirectory(activePlan(), step.id);
      },
      onRenderExpanded(mountEl, card, step, xray) {
        inspectorPort.renderNodeExpanded(mountEl, draftState, card, step, xray, nodeCallbacks);
      }
    });

    function refreshCanvas(opts = {}) {
      const card = activeCard();
      if (!card) return;
      const plan = activePlan();
      const { ordered } = canvas.render(card, plan, {
        ...opts,
        xray: loadedXray,
        highlightedStepId
      });
      renderDirectory(ordered, canvas.getSelectedId());
    }

    function applyDraftToUi(nextDraft) {
      draftState = nextDraft;
      $('draft-title').value = draftState.card.title || '';
      $('draft-export-name').value = draftState.export_name || '';
      $('draft-steward-note').value = draftState.steward_note || '';
      inspectorPort.renderDraftInputs($('draft-inputs-list'), draftState, () => {
        onDraftMutated({ refreshCanvas: true, keepPositions: true });
      });
    }

    function initDraftFromLoaded() {
      if (!loadedInspect) return;
      const catCard = catalogCache.find((c) => c.id === loadedInspect.card.id);
      const nextDraft = shellImpl.createDraftFromInspect(loadedInspect, catCard);
      $('draft-val-box').classList.add('hidden');
      $('draft-export-box').classList.add('hidden');
      applyDraftToUi(nextDraft);
      setDirty(false);
    }

    function collectDraftPayload() {
      if (!draftState) initDraftFromLoaded();
      return shellImpl.buildDraftPayload(draftState, {
        title: $('draft-title').value,
        exportName: $('draft-export-name').value,
        stewardNote: $('draft-steward-note').value
      });
    }

    async function runExport() {
      if (!loadedInspect) return;
      setRightTab('delivery');
      $('draft-export-btn').disabled = true;
      $('draft-export-box').classList.add('hidden');
      try {
        const payload = collectDraftPayload();
        const val = await transport.invoke({ op: 'author_validate_draft', draft: payload });
        inspectorPort.renderValidationResult($('draft-val-box'), val);
        if (val.valid !== true) return;
        const res = await transport.invoke({ op: 'author_export_package', draft: payload });
        inspectorPort.renderExportResult($('draft-export-box'), true, res);
        setDirty(false);
      } catch (err) {
        inspectorPort.renderExportResult($('draft-export-box'), false, err);
      } finally {
        $('draft-export-btn').disabled = false;
      }
    }

    function updateAgentPill(status) {
      const online = Boolean(status?.connected);
      const pill = $('agent-pill-btn');
      const dot = $('agent-pill-dot');
      const txt = $('agent-pill-text');
      pill.classList.toggle('is-online', online);
      pill.classList.toggle('is-idle', !online);
      dot.classList.toggle('green', online);
      txt.textContent = online ? 'AI 助手已连接' : '连接 AI 助手';
    }

    async function pollAgentBridge(forceRender) {
      if (!transport.connected) return;
      try {
        const cardId = loadedInspect?.card?.id || '';
        const status = await transport.invoke({ op: 'author_agent_status', card_id: cardId });
        if (!status?.ok) return;
        const prevRev = bridgeRevision;
        const revChanged = typeof status.revision === 'number' && status.revision > prevRev;
        updateAgentPill(status);
        inspectorPort.renderAgentHub($('agent-hub-body'), status);

        if (revChanged || forceRender) {
          if (typeof status.revision === 'number') bridgeRevision = status.revision;
          if (status.xray) loadedXray = status.xray;
          highlightedStepId = status.highlighted_step_id || null;
          if (revChanged && status.draft && loadedInspect && status.draft.card?.id === loadedInspect.card.id) {
            applyDraftToUi(status.draft);
            setDirty(true);
            if (status.last_validation) inspectorPort.renderValidationResult($('draft-val-box'), status.last_validation);
            if (status.last_export?.ok) inspectorPort.renderExportResult($('draft-export-box'), true, status.last_export);
            refreshCanvas({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
          } else if (revChanged && loadedInspect) {
            refreshCanvas({ keepPositions: true, selectedId: highlightedStepId || canvas.getSelectedId() });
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

        const cat = catalogCache.find((c) => c.id === cardId);
        const title = cat?.title || result.card.title || cardId;
        $('card-title').textContent = title;
        $('card-digest-short').textContent = `${(result.validation.plan || []).length} 个步骤`;
        $('draft-add-step').disabled = false;
        $('draft-export-btn').disabled = false;

        initDraftFromLoaded();
        refreshCanvas({ keepPositions: false });
        await pollAgentBridge(true);
      } catch (err) {
        if (version !== revision) return;
        loadedInspect = null;
        loadedXray = null;
        draftState = null;
        $('draft-add-step').disabled = true;
        $('draft-export-btn').disabled = true;
        $('card-title').textContent = '无法打开该卡带';
        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
        canvas.clear('无法加载卡带', $('author-error').textContent);
      }
    }

    // 控件事件绑定
    $('rtab-delivery').addEventListener('click', () => setRightTab('delivery'));
    $('rtab-agent').addEventListener('click', () => setRightTab('agent'));
    $('agent-pill-btn').addEventListener('click', () => setRightTab('agent'));
    $('toggle-right-btn').addEventListener('click', () => setRightCollapsed(!rightCollapsed));

    $('zoom-in').addEventListener('click', () => canvas.zoomBy(0.15));
    $('zoom-out').addEventListener('click', () => canvas.zoomBy(-0.15));
    $('zoom-fit').addEventListener('click', () => canvas.fitView());

    $('draft-add-step').addEventListener('click', () => {
      if (!loadedInspect) return;
      if (!draftState) initDraftFromLoaded();
      const newId = shellImpl.addDownstreamStep(draftState);
      onDraftMutated({ refreshCanvas: true, keepPositions: false, selectedId: newId });
      canvas.focusStep(newId, true);
    });

    $('draft-reset-btn').addEventListener('click', () => {
      initDraftFromLoaded();
      pushDraftToBridge();
      refreshCanvas({ keepPositions: false });
    });

    $('draft-title').addEventListener('input', () => {
      $('card-title').textContent = $('draft-title').value.trim() || loadedInspect?.card?.title || '';
      onDraftMutated();
    });
    $('draft-export-name').addEventListener('input', () => onDraftMutated());
    $('draft-steward-note').addEventListener('input', () => onDraftMutated());

    $('draft-export-btn').addEventListener('click', runExport);
    $('card-select').addEventListener('change', loadSelectedCard);

    // 启动初始化 + 2.5s 轻量轮询外部 Agent 桥接状态
    (async () => {
      $('conn-dot').classList.add(transport.connected ? 'green' : 'red');
      $('conn-label').textContent = transport.label;
      if (!transport.connected) {
        $('card-title').textContent = '未连接设计台宿主';
        $('card-digest-short').textContent = '请通过 relay-author 启动';
        canvas.clear('未连接设计台宿主', '请通过桌面端 relay-author 打开设计台。');
        return;
      }
      try {
        const catalog = await transport.invoke({ op: 'catalog' });
        if (catalog.role !== 'author') throw { code: 'operation.denied' };
        catalogCache = catalog.cards || [];
        $('card-count-tag').textContent = String(catalogCache.length);
        $('card-select').replaceChildren(...catalogCache.map((c) => {
          const opt = el('option', c.title);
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
          $('card-title').textContent = '暂无可用卡带';
          canvas.clear('暂无可用卡带', '请在当前工作区放入合法卡带目录后刷新。');
        }
        setInterval(() => pollAgentBridge(false), 2500);
      } catch (err) {
        $('card-title').textContent = '无法读取卡带列表';
        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
        canvas.clear('无法读取卡带列表', $('author-error').textContent);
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
