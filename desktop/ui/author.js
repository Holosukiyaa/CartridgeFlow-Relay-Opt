/* C3 作者设计台 · 主控制器（串联左侧目录、顶栏、Gray2 自由画布与右侧停靠检查器） */
(function (global) {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const { api, createCanvas, inspector } = global.CFAuthor;

  let revision = 0;
  let mode = 'inspect'; // inspect | studio
  let rightTab = 'node'; // node | boundary | export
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

  function syncFinalOutputToLastStep() {
    const steps = draftState?.card?.steps || [];
    if (!steps.length || !draftState?.card?.outputs) return;
    const lastId = steps[steps.length - 1].id;
    for (const outSpec of Object.values(draftState.card.outputs)) {
      if (outSpec && outSpec.from && Object.hasOwn(outSpec.from, 'step')) outSpec.from.step = lastId;
    }
  }

  function setRightTab(tab) {
    rightTab = tab;
    const map = { node: ['rtab-node', 'panel-node'], boundary: ['rtab-boundary', 'panel-boundary'], export: ['rtab-export', 'panel-export'] };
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
      btn.append(el('span', String(idx + 1).padStart(2, '0'), 'directory-number'), el('span', stepId, 'directory-name'));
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
      if (!nextId || !draftState) return;
      const oldId = step.id;
      step.id = nextId;
      for (const s of draftState.card.steps) {
        for (const v of Object.values(s.args || {})) {
          if (v && v.step === oldId) v.step = nextId;
        }
      }
      syncFinalOutputToLastStep();
      refreshCanvas({ keepPositions: true, selectedId: nextId });
    },
    onChangeTool(step, alias) {
      step.tool = alias;
      refreshCanvas({ keepPositions: true, selectedId: step.id });
    },
    onChangeDep(step, depId) {
      for (const [k, v] of Object.entries(step.args || {})) {
        if (v && Object.hasOwn(v, 'step')) delete step.args[k];
      }
      if (depId) step.args.prev = { step: depId };
      refreshCanvas({ keepPositions: true, selectedId: step.id });
    },
    onDeleteStep(idx) {
      if (!draftState || draftState.card.steps.length <= 1) return;
      const removed = draftState.card.steps[idx].id;
      draftState.card.steps.splice(idx, 1);
      for (const s of draftState.card.steps) {
        for (const [k, v] of Object.entries(s.args || {})) {
          if (v && v.step === removed) delete s.args[k];
        }
      }
      syncFinalOutputToLastStep();
      refreshCanvas({ keepPositions: false });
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
      inspector.renderNodeDraftEditor($('node-detail'), draftState, step, draftCallbacks);
    } else {
      inspector.renderNodeInspect($('node-detail'), card, step);
    }
  }

  const canvas = createCanvas({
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
    if (draftState) inspector.renderDraftStepsList($('draft-steps-list'), draftState, draftCallbacks);
  }

  function initDraftFromLoaded() {
    if (!loadedInspect) return;
    const catCard = catalogCache.find((c) => c.id === loadedInspect.card.id);
    const cardClone = JSON.parse(JSON.stringify(loadedInspect.card));
    const viewInputs = (catCard?.inputs || []).map((i) => ({
      key: i.key,
      label: i.label,
      default: i.default,
      choices: Array.isArray(i.choices) ? [...i.choices] : [],
      max_chars: i.max_chars || 64,
      public: true
    }));
    const viewOutputs = (catCard?.outputs || []).map((o) => ({ label: o.label, pointer: o.pointer }));
    draftState = {
      card: cardClone,
      view_inputs: viewInputs,
      view_outputs: viewOutputs,
      steward_note: '',
      export_name: `${cardClone.id}-custom`
    };
    $('draft-title').value = draftState.card.title || '';
    $('draft-export-name').value = draftState.export_name;
    $('draft-steward-note').value = '';
    $('draft-val-box').classList.add('hidden');
    $('draft-export-box').classList.add('hidden');
    inspector.renderDraftInputs($('draft-inputs-list'), draftState);
    inspector.renderDraftStepsList($('draft-steps-list'), draftState, draftCallbacks);
  }

  function setMode(nextMode) {
    mode = nextMode === 'studio' ? 'studio' : 'inspect';
    const isStudio = mode === 'studio';
    if (isStudio && loadedInspect && !draftState) initDraftFromLoaded();

    $('tab-inspect').classList.toggle('active', !isStudio);
    $('tab-studio').classList.toggle('active', isStudio);
    $('tab-inspect').setAttribute('aria-selected', String(!isStudio));
    $('tab-studio').setAttribute('aria-selected', String(isStudio));
    $('switch-inspect').classList.toggle('active', !isStudio);
    $('switch-studio').classList.toggle('active', isStudio);

    $('mode-pill').textContent = isStudio ? '编排草稿中' : '只读巡检';
    $('mode-pill').classList.toggle('is-draft', isStudio);
    $('draft-add-step').classList.toggle('hidden', !isStudio);
    $('draft-reset-btn').classList.toggle('hidden', !isStudio);
    $('draft-validate-btn').classList.toggle('hidden', !isStudio);
    $('draft-export-btn').classList.toggle('hidden', !isStudio);
    $('top-enter-studio').classList.toggle('hidden', isStudio);

    refreshCanvas({ keepPositions: true });
  }

  function collectDraftPayload() {
    if (!draftState) initDraftFromLoaded();
    draftState.card.title = $('draft-title').value.trim();
    draftState.export_name = $('draft-export-name').value.trim();
    draftState.steward_note = $('draft-steward-note').value.trim() || null;
    syncFinalOutputToLastStep();
    return {
      card: draftState.card,
      view_inputs: draftState.view_inputs,
      view_outputs: draftState.view_outputs,
      steward_note: draftState.steward_note,
      export_name: draftState.export_name || null
    };
  }

  function renderValidationResult(res) {
    const box = $('draft-val-box');
    box.classList.remove('hidden');
    box.classList.toggle('is-ok', res.valid === true);
    box.classList.toggle('is-err', res.valid !== true);
    box.replaceChildren();
    if (res.valid === true) {
      box.append(
        el('strong', '✓ C1 规则与公开视图校验通过'),
        el('div', `拓扑顺序：${(res.plan || []).join(' → ')}`),
        el('div', `卡带指纹：${(res.digest || '').slice(0, 29)}…`, 'mono-break')
      );
      if (mode === 'studio') refreshCanvas({ keepPositions: true });
    } else {
      box.append(
        el('strong', `✗ 校验拦截（${res.error?.code || 'draft.invalid'}）`),
        el('div', res.error?.message || '草稿未通过规则检查')
      );
    }
  }

  async function runValidate() {
    if (!loadedInspect) return;
    if (mode !== 'studio') setMode('studio');
    setRightTab('export');
    $('draft-validate-btn').disabled = true;
    $('panel-validate-btn').disabled = true;
    try {
      const res = await api.request({ op: 'author_validate_draft', draft: collectDraftPayload() });
      renderValidationResult(res);
    } catch (err) {
      renderValidationResult({ valid: false, error: { code: err?.code || 'operation.failed', message: '无法完成校验' } });
    } finally {
      $('draft-validate-btn').disabled = false;
      $('panel-validate-btn').disabled = false;
    }
  }

  async function runExport() {
    if (!loadedInspect) return;
    if (mode !== 'studio') setMode('studio');
    setRightTab('export');
    $('draft-export-btn').disabled = true;
    $('panel-export-btn').disabled = true;
    const box = $('draft-export-box');
    try {
      const payload = collectDraftPayload();
      const val = await api.request({ op: 'author_validate_draft', draft: payload });
      renderValidationResult(val);
      if (val.valid !== true) return;
      const res = await api.request({ op: 'author_export_package', draft: payload });
      box.classList.remove('hidden', 'is-err');
      box.classList.add('is-ok');
      box.replaceChildren(
        el('strong', '✓ 已导出便携目录卡带包（C2a 整包复验通过）'),
        el('div', `目录名：${res.folder_name}`),
        el('div', `整包摘要：${res.package_digest}`, 'mono-break'),
        el('div', `输出路径：${res.export_dir}`, 'mono-break'),
        el('div', `包含文件（${(res.files || []).length} 个）：${(res.files || []).join('、')}`)
      );
    } catch (err) {
      box.classList.remove('hidden', 'is-ok');
      box.classList.add('is-err');
      box.replaceChildren(
        el('strong', `✗ 导出失败（${err?.code || 'input.invalid'}）`),
        el('div', '请先修正草稿校验错误再导出。')
      );
    } finally {
      $('draft-export-btn').disabled = false;
      $('panel-export-btn').disabled = false;
    }
  }

  async function loadSelectedCard() {
    const version = ++revision;
    const cardId = $('card-select').value;
    try { sessionStorage.setItem('relay.card', cardId); } catch {}
    $('author-error').textContent = '';
    $('open-runtime').disabled = true;
    try {
      const result = await api.request({ op: 'inspect', card_id: cardId });
      if (version !== revision) return;
      if (result.validation?.valid !== true) throw { code: 'card.invalid' };
      loadedInspect = result;
      draftState = null;
      const cat = catalogCache.find((c) => c.id === cardId);
      const title = cat?.title || result.card.title || cardId;
      $('card-title').textContent = title;
      $('crumb-card').textContent = title;
      $('card-digest-short').textContent = (result.validation.digest || '').slice(0, 19) + '…';
      $('open-runtime').disabled = false;
      if (mode === 'studio') initDraftFromLoaded();
      refreshCanvas({ keepPositions: false });
    } catch (err) {
      if (version !== revision) return;
      $('card-title').textContent = '无法打开该卡带';
      $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
    }
  }

  // 事件绑定
  $('tab-inspect').addEventListener('click', () => setMode('inspect'));
  $('tab-studio').addEventListener('click', () => setMode('studio'));
  $('switch-inspect').addEventListener('click', () => setMode('inspect'));
  $('switch-studio').addEventListener('click', () => setMode('studio'));
  $('top-enter-studio').addEventListener('click', () => setMode('studio'));

  $('rtab-node').addEventListener('click', () => setRightTab('node'));
  $('rtab-boundary').addEventListener('click', () => { if (!draftState && loadedInspect) initDraftFromLoaded(); setRightTab('boundary'); });
  $('rtab-export').addEventListener('click', () => { if (!draftState && loadedInspect) initDraftFromLoaded(); setRightTab('export'); });
  $('asset-boundary-btn').addEventListener('click', () => { setMode('studio'); setRightTab('boundary'); });
  $('asset-export-btn').addEventListener('click', () => { setMode('studio'); setRightTab('export'); });

  $('zoom-in').addEventListener('click', () => canvas.zoomBy(0.15));
  $('zoom-out').addEventListener('click', () => canvas.zoomBy(-0.15));
  $('zoom-fit').addEventListener('click', () => canvas.fitView());
  $('dir-root-btn').addEventListener('click', () => canvas.fitView());

  $('draft-add-step').addEventListener('click', () => {
    if (!draftState) initDraftFromLoaded();
    const steps = draftState.card.steps;
    const last = steps[steps.length - 1];
    const toolAliases = Object.keys(draftState.card.tools || {});
    const newId = `step_${steps.length + 1}`;
    const newArgs = {};
    for (const key of Object.keys(draftState.card.inputs || {})) newArgs[key] = { input: key };
    if (last) newArgs.prev = { step: last.id };
    steps.push({ id: newId, tool: toolAliases[0] || 'tool', args: newArgs });
    syncFinalOutputToLastStep();
    refreshCanvas({ keepPositions: false, selectedId: newId });
    setRightTab('node');
  });

  $('draft-reset-btn').addEventListener('click', () => {
    initDraftFromLoaded();
    refreshCanvas({ keepPositions: false });
  });

  $('draft-validate-btn').addEventListener('click', runValidate);
  $('panel-validate-btn').addEventListener('click', runValidate);
  $('draft-export-btn').addEventListener('click', runExport);
  $('panel-export-btn').addEventListener('click', runExport);

  $('card-select').addEventListener('change', loadSelectedCard);
  $('open-runtime').addEventListener('click', () => {
    const id = $('card-select').value;
    location.assign(`runtime.html?card=${encodeURIComponent(id)}${api.PREVIEW ? '&preview=1' : ''}`);
  });

  // 启动拉取目录
  (async () => {
    $('conn-dot').classList.add(api.PREVIEW ? 'amber' : 'green');
    $('conn-label').textContent = api.PREVIEW ? '本地离线预览 · 示例卡带' : 'Tauri 宿主已连接';
    try {
      const catalog = await api.request({ op: 'catalog' });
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
      if (catalogCache.length) await loadSelectedCard();
      else $('card-title').textContent = '暂无已授权卡带';
    } catch (err) {
      $('card-title').textContent = '无法读取卡带目录';
      $('author-error').textContent = typeof err?.code === 'string' ? err.code : 'operation.failed';
    }
  })();
})(window);
