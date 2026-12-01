/* C3b 设计台前端总装 · 连接入口
 * 职责：唯一持有 Tauri 宿主 IPC 桥（desktop_request），并从大门装配 C3b1 蓝图自由画布 与 C3b2 节点与边界检查器。
 * 生产代码零假数据：未在 Tauri 宿主中打开时仅展示清晰空态，外部测试可通过 window.__CF_AUTHOR_TRANSPORT__ 注入传输层。 */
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
        label: 'Tauri 作者宿主已连接',
        invoke: (payload) => global.__TAURI__.core.invoke('desktop_request', { request: payload })
      };
    }
    return {
      connected: false,
      label: '未连接 Tauri 宿主',
      invoke: () => Promise.reject({ code: 'host.disconnected', message: '请通过 relay-author 桌面宿主打开设计台。' })
    };
  }

  function mountAuthorDesk() {
    const $ = (id) => document.getElementById(id);
    const transport = resolveTransport();

    let revision = 0;
    let mode = 'inspect';
    let catalogCache = [];
    let loadedInspect = null;
    let draftState = null;

    function el(tag, text, cls) {
      const node = document.createElement(tag);
      if (text) node.textContent = text;
      if (cls) node.className = cls;
      return node;
    }

    function activeCard() {
      return mode === 'studio' && draftState ? draftState.card : loadedInspect?.card || null;
    }

    function activePlan() {
      if (mode === 'studio' && draftState) return (draftState.card.steps || []).map((s) => s.id);
      return loadedInspect?.validation?.plan || [];
    }

    function setRightTab(tab) {
      const map = {
        node: ['rtab-node', 'panel-node'],
        boundary: ['rtab-boundary', 'panel-boundary'],
        export: ['rtab-export', 'panel-export']
      };
      for (const [key, [btnId, panelId]] of Object.entries(map)) {
        const on = key === tab;
        $(btnId).classList.toggle('active', on);
        $(btnId).setAttribute('aria-selected', String(on));
        $(panelId).classList.toggle('hidden', !on);
      }
    }

    function renderDirectory(ordered, selectedId) {
      const list = $('directory-list');
      list.replaceChildren();
      $('step-count-tag').textContent = `${ordered.length} 步`;
      ordered.forEach((stepId, idx) => {
        const li = document.createElement('li');
        const btn = el('button', '', `directory-row${stepId === selectedId ? ' selected' : ''}`);
        btn.type = 'button';
        btn.append(
          el('span', String(idx + 1).padStart(2, '0'), 'directory-number'),
          el('span', stepId, 'directory-name')
        );
        btn.addEventListener('click', () => {
          setRightTab('node');
          canvas.select(stepId);
        });
        li.append(btn);
        list.append(li);
      });
    }

    const draftCallbacks = {
      onRenameStep(step, nextId) {
        if (shellImpl.renameStep(draftState, step, nextId)) {
          refreshCanvas({ keepPositions: true, selectedId: nextId });
        }
      },
      onChangeTool(step, alias) {
        step.tool = alias;
        refreshCanvas({ keepPositions: true, selectedId: step.id });
      },
      onChangeDep(step, depId) {
        shellImpl.changeStepDependency(step, depId);
        refreshCanvas({ keepPositions: true, selectedId: step.id });
      },
      onDeleteStep(idx) {
        if (shellImpl.deleteStep(draftState, idx)) {
          refreshCanvas({ keepPositions: false });
        }
      },
      onFocusStep(stepId) {
        setRightTab('node');
        canvas.select(stepId);
      }
    };

    function handleSelectStep(step) {
      const card = activeCard();
      if (!card || !step) return;
      $('insp-eyebrow').textContent = mode === 'studio' ? 'DRAFT STEP · 草稿步骤' : 'INSPECT · 节点拆解';
      $('insp-title').textContent = step.id;
      $('insp-badge').textContent = mode === 'studio' ? '可编辑' : '只读';
      renderDirectory(activePlan(), step.id);

      if (mode === 'studio' && draftState) {
        inspectorPort.renderNodeDraftEditor($('node-detail'), draftState, step, draftCallbacks);
      } else {
        inspectorPort.renderNodeInspect($('node-detail'), card, step);
      }
    }

    const canvas = canvasPort.createCanvas({
      viewport: $('canvas-viewport'),
      world: $('graph'),
      zoomLabel: $('zoom-label'),
      onSelectStep: handleSelectStep
    });

    function refreshCanvas(opts = {}) {
      const card = activeCard();
      if (!card) return;
      const plan = activePlan();
      const { ordered, edgesCount } = canvas.render(card, plan, { ...opts, draftMode: mode === 'studio' });
      renderDirectory(ordered, canvas.getSelectedId());
      $('status-plan').textContent = `拓扑顺序：${ordered.join(' → ')}`;
      $('card-chips').replaceChildren(
        el('span', `${ordered.length} 步`, 'chip'),
        el('span', `${edgesCount} 连线`, 'chip')
      );
      if (draftState) inspectorPort.renderDraftStepsList($('draft-steps-list'), draftState, draftCallbacks);
    }

    function initDraftFromLoaded() {
      if (!loadedInspect) return;
      const catCard = catalogCache.find((c) => c.id === loadedInspect.card.id);
      draftState = shellImpl.createDraftFromInspect(loadedInspect, catCard);
      $('draft-title').value = draftState.card.title || '';
      $('draft-export-name').value = draftState.export_name;
      $('draft-steward-note').value = '';
      $('draft-val-box').classList.add('hidden');
      $('draft-export-box').classList.add('hidden');
      inspectorPort.renderDraftInputs($('draft-inputs-list'), draftState);
      inspectorPort.renderDraftStepsList($('draft-steps-list'), draftState, draftCallbacks);
    }

    function setMode(nextMode) {
      mode = nextMode === 'studio' ? 'studio' : 'inspect';
      const isStudio = mode === 'studio';
      if (isStudio && loadedInspect && !draftState) initDraftFromLoaded();

      $('tab-inspect').classList.toggle('active', !isStudio);
      $('tab-studio').classList.toggle('active', isStudio);
      $('tab-inspect').setAttribute('aria-selected', String(!isStudio));
      $('tab-studio').setAttribute('aria-selected', String(isStudio));

      $('mode-pill').textContent = isStudio ? '编排草稿中' : '只读巡检';
      $('mode-pill').classList.toggle('is-draft', isStudio);
      const showStudioBtns = isStudio && Boolean(loadedInspect);
      $('draft-add-step').classList.toggle('hidden', !showStudioBtns);
      $('draft-reset-btn').classList.toggle('hidden', !showStudioBtns);
      $('draft-validate-btn').classList.toggle('hidden', !showStudioBtns);
      $('draft-export-btn').classList.toggle('hidden', !showStudioBtns);

      refreshCanvas({ keepPositions: true });
    }

    function collectDraftPayload() {
      if (!draftState) initDraftFromLoaded();
      return shellImpl.buildDraftPayload(draftState, {
        title: $('draft-title').value,
        exportName: $('draft-export-name').value,
        stewardNote: $('draft-steward-note').value
      });
    }

    async function runValidate() {
      if (!loadedInspect) return;
      if (mode !== 'studio') setMode('studio');
      setRightTab('export');
      $('draft-validate-btn').disabled = true;
      try {
        const res = await transport.invoke({ op: 'author_validate_draft', draft: collectDraftPayload() });
        inspectorPort.renderValidationResult($('draft-val-box'), res);
        if (res.valid === true && mode === 'studio') refreshCanvas({ keepPositions: true });
      } catch (err) {
        inspectorPort.renderValidationResult($('draft-val-box'), {
          valid: false,
          error: { code: err?.code || 'operation.failed', message: err?.message || '无法完成校验' }
        });
      } finally {
        $('draft-validate-btn').disabled = false;
      }
    }

    async function runExport() {
      if (!loadedInspect) return;
      if (mode !== 'studio') setMode('studio');
      setRightTab('export');
      $('draft-export-btn').disabled = true;
      try {
        const payload = collectDraftPayload();
        const val = await transport.invoke({ op: 'author_validate_draft', draft: payload });
        inspectorPort.renderValidationResult($('draft-val-box'), val);
        if (val.valid !== true) return;
        const res = await transport.invoke({ op: 'author_export_package', draft: payload });
        inspectorPort.renderExportResult($('draft-export-box'), true, res);
      } catch (err) {
        inspectorPort.renderExportResult($('draft-export-box'), false, err);
      } finally {
        $('draft-export-btn').disabled = false;
      }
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
        draftState = null;
        const cat = catalogCache.find((c) => c.id === cardId);
        const title = cat?.title || result.card.title || cardId;
        $('card-title').textContent = title;
        $('crumb-card').textContent = title;
        $('card-digest-short').textContent = `${(result.validation.digest || '').slice(0, 19)}…`;
        if (mode === 'studio') {
          initDraftFromLoaded();
          setMode('studio');
        } else {
          refreshCanvas({ keepPositions: false });
        }
      } catch (err) {
        if (version !== revision) return;
        loadedInspect = null;
        $('card-title').textContent = '无法打开该卡带';
        $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
        canvas.clear('无法加载卡带结构', $('author-error').textContent);
      }
    }

    // 控件事件绑定（单一事实源，无重复按钮）
    $('tab-inspect').addEventListener('click', () => setMode('inspect'));
    $('tab-studio').addEventListener('click', () => setMode('studio'));

    $('rtab-node').addEventListener('click', () => setRightTab('node'));
    $('rtab-boundary').addEventListener('click', () => {
      if (loadedInspect && mode !== 'studio') setMode('studio');
      setRightTab('boundary');
    });
    $('rtab-export').addEventListener('click', () => {
      if (loadedInspect && mode !== 'studio') setMode('studio');
      setRightTab('export');
    });
    $('asset-boundary-btn').addEventListener('click', () => {
      if (loadedInspect) setMode('studio');
      setRightTab('boundary');
    });
    $('asset-export-btn').addEventListener('click', () => {
      if (loadedInspect) setMode('studio');
      setRightTab('export');
    });

    $('zoom-in').addEventListener('click', () => canvas.zoomBy(0.15));
    $('zoom-out').addEventListener('click', () => canvas.zoomBy(-0.15));
    $('zoom-fit').addEventListener('click', () => canvas.fitView());
    $('dir-root-btn').addEventListener('click', () => canvas.fitView());
    $('crumb-root').addEventListener('click', () => canvas.fitView());

    $('draft-add-step').addEventListener('click', () => {
      if (!loadedInspect) return;
      if (!draftState) initDraftFromLoaded();
      const newId = shellImpl.addDownstreamStep(draftState);
      refreshCanvas({ keepPositions: false, selectedId: newId });
      setRightTab('node');
    });

    $('draft-reset-btn').addEventListener('click', () => {
      initDraftFromLoaded();
      refreshCanvas({ keepPositions: false });
    });

    $('draft-validate-btn').addEventListener('click', runValidate);
    $('draft-export-btn').addEventListener('click', runExport);
    $('card-select').addEventListener('change', loadSelectedCard);

    // 启动初始化
    (async () => {
      $('conn-dot').classList.add(transport.connected ? 'green' : 'red');
      $('conn-label').textContent = transport.label;
      if (!transport.connected) {
        $('card-title').textContent = '未连接 Tauri 作者宿主';
        $('crumb-card').textContent = '等待连接';
        $('card-digest-short').textContent = '请通过 relay-author 启动';
        $('status-plan').textContent = '拓扑顺序：宿主未连接';
        canvas.clear('未连接 Tauri 作者宿主', '请通过桌面端 relay-author 打开设计台，以读取已授权卡带并执行 C1/C2a 校验与导出。');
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
          $('card-title').textContent = '暂无已授权卡带';
          $('crumb-card').textContent = '空目录';
          canvas.clear('暂无已授权卡带', '请在当前作者工作区的卡带目录放入合法 relay.card/1 文件后刷新。');
        }
      } catch (err) {
        $('card-title').textContent = '无法读取卡带目录';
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
