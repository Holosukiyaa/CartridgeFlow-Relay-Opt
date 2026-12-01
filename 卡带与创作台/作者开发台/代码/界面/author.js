'use strict';
const $ = id => document.getElementById(id);
const PREVIEW = new URLSearchParams(location.search).get('preview') === '1';

const PREVIEW_FIXTURE = {
  catalog: {
    role: 'author',
    can_run: true,
    cards: [{
      id: 'print-quote',
      title: 'Print quotation（印刷报价）',
      digest: 'sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50',
      inputs: [
        { key: 'stock', label: '纸张类型', default: 'flyer', choices: ['flyer', 'poster'], max_chars: 16 },
        { key: 'quantity', label: '印刷份数 (1..10000)', default: '100', choices: [], max_chars: 5 }
      ],
      outputs: [
        { label: 'Stock', pointer: '/outputs/quote/stock' },
        { label: 'Copies', pointer: '/outputs/quote/quantity' },
        { label: 'Total (cents)', pointer: '/outputs/quote/total_cents' },
        { label: 'Currency', pointer: '/outputs/quote/currency' }
      ]
    }],
    runs: []
  },
  inspect: {
    card: {
      schema: 'relay.card/1',
      id: 'print-quote',
      title: 'Print quotation',
      inputs: { stock: { type: 'string', required: true }, quantity: { type: 'string', required: true } },
      tools: { quote: { role: 'printer', name: 'quote_print' } },
      steps: [{ id: 'estimate', tool: 'quote', args: { stock: { input: 'stock' }, quantity: { input: 'quantity' } } }],
      outputs: { quote: { type: 'object', from: { step: 'estimate' } } }
    },
    validation: {
      valid: true,
      digest: 'sha256:59b4ff15994519ac9dcbf44bd5f6361d56412d8475e12a12997b22b097b66a50',
      plan: ['estimate']
    }
  }
};

function request(payload) {
  if (PREVIEW || !window.__TAURI__) {
    if (payload.op === 'catalog') return Promise.resolve(PREVIEW_FIXTURE.catalog);
    if (payload.op === 'inspect') return Promise.resolve(PREVIEW_FIXTURE.inspect);
    return Promise.reject({ code: 'operation.denied' });
  }
  return window.__TAURI__.core.invoke('desktop_request', { request: payload });
}

let revision = 0;
let catalogCache = [];
let loadedInspect = null;
let draftState = null;

function element(tag, text = '', className = '') {
  const node = document.createElement(tag);
  if (text) node.textContent = text;
  if (className) node.className = className;
  return node;
}
function svgElement(tag, attributes, parent) {
  const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  parent.append(node);
  return node;
}
function rememberCard() {
  try { sessionStorage.setItem('relay.card', $('card-select').value); } catch {}
}

/* ==================== 顶部模式切换 ==================== */
function setMode(mode) {
  const isInspect = mode === 'inspect';
  $('view-inspect').classList.toggle('hidden', !isInspect);
  $('view-studio').classList.toggle('hidden', isInspect);
  $('tab-inspect').classList.toggle('is-active', isInspect);
  $('tab-studio').classList.toggle('is-active', !isInspect);
  $('tab-inspect').setAttribute('aria-selected', String(isInspect));
  $('tab-studio').setAttribute('aria-selected', String(!isInspect));
  if (!isInspect && loadedInspect && !draftState) {
    initDraftFromLoaded();
  }
}
$('tab-inspect').addEventListener('click', () => setMode('inspect'));
$('tab-studio').addEventListener('click', () => setMode('studio'));

/* ==================== 通用蓝图绘制器 ==================== */
function drawDag(container, card, plan, onSelectStep = null) {
  container.replaceChildren();
  const steps = new Map((card.steps || []).map(step => [step.id, step]));
  const edges = new Map();
  for (const step of (card.steps || [])) {
    for (const [argument, source] of Object.entries(step.args || {})) {
      if (!source || !Object.hasOwn(source, 'step')) continue;
      if (!steps.has(source.step)) continue;
      const key = JSON.stringify([source.step, step.id]);
      if (!edges.has(key)) edges.set(key, { from: source.step, to: step.id, args: [] });
      edges.get(key).args.push(argument);
    }
  }
  const ordered = Array.isArray(plan) && plan.length ? plan.filter(id => steps.has(id)) : [...steps.keys()];
  const positions = new Map();
  const rows = new Map();
  for (const id of ordered) {
    const sources = [...edges.values()].filter(edge => edge.to === id && positions.has(edge.from));
    const column = Math.max(0, ...sources.map(edge => positions.get(edge.from).column + 1));
    const row = rows.get(column) || 0;
    positions.set(id, { column, x: 36 + column * 268, y: 38 + row * 124 });
    rows.set(column, row + 1);
  }
  const width = Math.max(500, ...[...positions.values()].map(p => p.x + 246));
  const height = Math.max(260, ...[...positions.values()].map(p => p.y + 114));
  container.style.width = `${width}px`;
  container.style.height = `${height}px`;

  const markerId = `${container.id}-arrow`;
  const svg = svgElement('svg', { width, height, 'aria-label': '步骤结果引用连线' }, container);
  const defs = svgElement('defs', {}, svg);
  const marker = svgElement('marker', {
    id: markerId, viewBox: '0 0 10 10', refX: 9, refY: 5,
    markerWidth: 6, markerHeight: 6, orient: 'auto'
  }, defs);
  svgElement('path', { d: 'M 0 0 L 10 5 L 0 10 Z', class: 'graph-arrow' }, marker);

  function selectNode(id) {
    for (const node of container.querySelectorAll('.graph-node')) {
      node.setAttribute('aria-pressed', String(node.dataset.nodeId === id));
    }
    const step = steps.get(id);
    if (step && onSelectStep) onSelectStep(card, step);
  }

  for (const edge of edges.values()) {
    const from = positions.get(edge.from);
    const to = positions.get(edge.to);
    if (!from || !to) continue;
    const x = from.x + 210, y = from.y + 41, endY = to.y + 41;
    const bend = (x + to.x) / 2;
    const path = svgElement('path', {
      d: `M ${x} ${y} C ${bend} ${y}, ${bend} ${endY}, ${to.x} ${endY}`,
      class: 'graph-edge', 'data-testid': 'graph-edge', 'marker-end': `url(#${markerId})`,
      tabindex: 0, role: 'button', 'aria-label': `${edge.from} → ${edge.to}`
    }, svg);
    svgElement('title', {}, path).textContent = `${edge.from} → ${edge.to} · ${edge.args.join(', ')}`;
    if (onSelectStep) path.addEventListener('click', () => selectNode(edge.to));
  }

  ordered.forEach((stepId, index) => {
    const step = steps.get(stepId);
    const position = positions.get(step.id);
    const toolDef = card.tools?.[step.tool] || { role: '?', name: step.tool };
    const node = element('button', '', 'graph-node');
    node.type = 'button';
    node.dataset.testid = 'graph-node';
    node.dataset.nodeId = step.id;
    node.setAttribute('aria-pressed', 'false');
    node.style.left = `${position.x}px`;
    node.style.top = `${position.y}px`;
    node.append(
      element('span', `第 ${index + 1} 步 · ${step.id}`, 'node-name'),
      element('span', `${toolDef.role} / ${toolDef.name}`, 'node-tool'),
      element('span', '', 'port port-in'),
      element('span', '', 'port port-out')
    );
    if (onSelectStep) node.addEventListener('click', () => selectNode(step.id));
    container.append(node);
  });

  if (onSelectStep && ordered.length) selectNode(ordered[0]);
  return { edgesCount: edges.size, ordered };
}

/* ==================== 模式 1：结构巡检 ==================== */
function describeRef(ref) {
  if (Object.hasOwn(ref, 'input')) return ['表单输入', ref.input];
  if (Object.hasOwn(ref, 'step')) return ['上游步骤', ref.step];
  if (Object.hasOwn(ref, 'literal')) return ['固定常量', JSON.stringify(ref.literal)];
  return ['引用', JSON.stringify(ref)];
}

function renderNodeDetail(card, step) {
  const box = $('node-detail');
  box.className = '';
  box.replaceChildren();
  const toolDef = card.tools[step.tool];

  const b1 = element('div', '', 'kv-block');
  b1.append(element('h3', '步骤与工具'));
  const ul1 = element('ul', '', 'kv-list');
  const li1 = element('li');
  li1.append(element('span', '步骤 ID', 'kv-tag'), document.createTextNode(step.id));
  const li2 = element('li');
  li2.append(element('span', '授权角色', 'kv-tag'), document.createTextNode(toolDef.role));
  const li3 = element('li');
  li3.append(element('span', '工具名称', 'kv-tag'), document.createTextNode(`${toolDef.name}（别名 ${step.tool}）`));
  ul1.append(li1, li2, li3);
  b1.append(ul1);

  const b2 = element('div', '', 'kv-block');
  b2.append(element('h3', '输入参数来源'));
  const ul2 = element('ul', '', 'kv-list');
  const entries = Object.entries(step.args || {});
  if (!entries.length) {
    ul2.append(element('li', '无参数'));
  } else {
    for (const [argName, ref] of entries) {
      const [kind, target] = describeRef(ref);
      const li = element('li');
      li.append(element('span', kind, 'kv-tag'), document.createTextNode(`${argName} ← ${target}`));
      ul2.append(li);
    }
  }
  b2.append(ul2);

  const relatedOutputs = Object.entries(card.outputs || {}).filter(([, spec]) => spec.from?.step === step.id);
  const b3 = element('div', '', 'kv-block');
  b3.append(element('h3', '连向最终输出'));
  const ul3 = element('ul', '', 'kv-list');
  if (!relatedOutputs.length) {
    ul3.append(element('li', '作为中间步骤，供后续步骤引用'));
  } else {
    for (const [outName, spec] of relatedOutputs) {
      const li = element('li');
      li.append(element('span', spec.type || 'any', 'kv-tag'), document.createTextNode(`outputs.${outName}`));
      ul3.append(li);
    }
  }
  b3.append(ul3);

  const rawDetails = element('details', '', 'raw-json');
  rawDetails.append(
    element('summary', '查看原始 JSON 声明'),
    element('pre', JSON.stringify({ id: step.id, tool: toolDef, args: step.args }, null, 2))
  );
  box.append(b1, b2, b3, rawDetails);
}

function drawInspect(card, validation) {
  const { edgesCount } = drawDag($('graph'), card, validation.plan, renderNodeDetail);
  const chips = $('card-chips');
  chips.replaceChildren(
    element('span', `id: ${card.id}`, 'chip'),
    element('span', `指纹: ${(validation.digest || '').slice(0, 19)}…`, 'chip'),
    element('span', `${card.steps.length} 个步骤`, 'chip'),
    element('span', `${edgesCount} 条依赖连线`, 'chip')
  );
  $('graph-summary').textContent = `按确定拓扑顺序排列：${validation.plan.join(' → ')}`;
}

/* ==================== 模式 2：可视化编排与打包（C3a） ==================== */
function initDraftFromLoaded() {
  if (!loadedInspect) return;
  const catCard = catalogCache.find(c => c.id === loadedInspect.card.id);
  const cardClone = JSON.parse(JSON.stringify(loadedInspect.card));
  const viewInputs = (catCard?.inputs || []).map(i => ({
    key: i.key,
    label: i.label,
    default: i.default,
    choices: Array.isArray(i.choices) ? [...i.choices] : [],
    max_chars: i.max_chars || 64,
    public: true
  }));
  const viewOutputs = (catCard?.outputs || []).map(o => ({ label: o.label, pointer: o.pointer }));
  draftState = {
    card: cardClone,
    view_inputs: viewInputs,
    view_outputs: viewOutputs,
    steward_note: '',
    export_name: `${cardClone.id}-custom`
  };
  $('draft-title').value = draftState.card.title || '';
  $('draft-export-name').value = draftState.export_name;
  $('draft-steward-note').value = draftState.steward_note;
  $('draft-val-box').classList.add('hidden');
  $('draft-export-box').classList.add('hidden');
  renderDraftInputs();
  renderDraftSteps();
  drawDag($('draft-graph'), draftState.card, draftState.card.steps.map(s => s.id));
}

function renderDraftInputs() {
  const box = $('draft-inputs-list');
  box.replaceChildren();
  if (!draftState?.view_inputs?.length) {
    box.append(element('p', '当前卡带无输入参数。', 'muted'));
    return;
  }
  draftState.view_inputs.forEach((inp, idx) => {
    const row = element('div', '', 'draft-input-card');
    const head = element('div', '', 'draft-input-head');
    head.append(element('strong', inp.key));
    const chkWrap = element('label', '', 'draft-check');
    const chk = document.createElement('input');
    chk.type = 'checkbox';
    chk.checked = !!inp.public;
    chk.dataset.testid = `draft-pub-${inp.key}`;
    chk.addEventListener('change', () => {
      draftState.view_inputs[idx].public = chk.checked;
      tag.textContent = chk.checked ? '公开给运行台' : '作者锁定固定值';
      tag.dataset.pubState = chk.checked ? 'public' : 'fixed';
    });
    const tag = element('span', inp.public ? '公开给运行台' : '作者锁定固定值', 'draft-pub-tag');
    tag.dataset.pubState = inp.public ? 'public' : 'fixed';
    chkWrap.append(chk, tag);
    head.append(chkWrap);

    const lblInput = document.createElement('input');
    lblInput.type = 'text';
    lblInput.value = inp.label;
    lblInput.placeholder = '显示名称';
    lblInput.addEventListener('input', () => { draftState.view_inputs[idx].label = lblInput.value; });

    const defInput = document.createElement('input');
    defInput.type = 'text';
    defInput.value = inp.default;
    defInput.placeholder = '默认值';
    defInput.addEventListener('input', () => { draftState.view_inputs[idx].default = defInput.value; });

    const fields = element('div', '', 'inline-row');
    fields.append(lblInput, defInput);
    row.append(head, fields);
    box.append(row);
  });
}

function syncFinalOutputToLastStep() {
  const steps = draftState?.card?.steps || [];
  if (!steps.length || !draftState?.card?.outputs) return;
  const lastId = steps[steps.length - 1].id;
  for (const outSpec of Object.values(draftState.card.outputs)) {
    if (outSpec && outSpec.from && Object.hasOwn(outSpec.from, 'step')) {
      outSpec.from.step = lastId;
    }
  }
}

function renderDraftSteps() {
  const box = $('draft-steps-list');
  box.replaceChildren();
  const steps = draftState?.card?.steps || [];
  const toolAliases = Object.keys(draftState?.card?.tools || {});
  steps.forEach((step, idx) => {
    const row = element('div', '', 'draft-step-row');
    row.dataset.testid = `draft-step-${idx}`;

    const idIn = document.createElement('input');
    idIn.type = 'text';
    idIn.value = step.id;
    idIn.dataset.testid = `draft-step-id-${idx}`;
    idIn.placeholder = '步骤 ID';
    idIn.addEventListener('input', () => {
      const oldId = step.id;
      const nextId = idIn.value.trim();
      step.id = nextId;
      for (const s of steps) {
        if (s.args?.prev?.step === oldId) s.args.prev.step = nextId;
      }
      syncFinalOutputToLastStep();
      drawDag($('draft-graph'), draftState.card, steps.map(s => s.id));
    });

    const toolSel = document.createElement('select');
    for (const alias of toolAliases) {
      const opt = element('option', `${alias} (${draftState.card.tools[alias].name})`);
      opt.value = alias;
      toolSel.append(opt);
    }
    toolSel.value = step.tool;
    toolSel.addEventListener('change', () => {
      step.tool = toolSel.value;
      drawDag($('draft-graph'), draftState.card, steps.map(s => s.id));
    });

    const depSel = document.createElement('select');
    depSel.dataset.testid = `draft-step-dep-${idx}`;
    const noneOpt = element('option', '无上游步骤依赖');
    noneOpt.value = '';
    depSel.append(noneOpt);
    for (const other of steps) {
      if (other === step) continue;
      const opt = element('option', `依赖上游：${other.id}`);
      opt.value = other.id;
      depSel.append(opt);
    }
    const curDep = Object.values(step.args || {}).find(v => v && Object.hasOwn(v, 'step'))?.step || '';
    depSel.value = curDep;
    depSel.addEventListener('change', () => {
      for (const [k, v] of Object.entries(step.args || {})) {
        if (v && Object.hasOwn(v, 'step')) delete step.args[k];
      }
      if (depSel.value) step.args.prev = { step: depSel.value };
      drawDag($('draft-graph'), draftState.card, steps.map(s => s.id));
    });

    const delBtn = element('button', '删除', 'danger-btn');
    delBtn.type = 'button';
    delBtn.disabled = steps.length <= 1;
    delBtn.addEventListener('click', () => {
      const removed = step.id;
      draftState.card.steps.splice(idx, 1);
      for (const s of draftState.card.steps) {
        for (const [k, v] of Object.entries(s.args || {})) {
          if (v && v.step === removed) delete s.args[k];
        }
      }
      syncFinalOutputToLastStep();
      renderDraftSteps();
      drawDag($('draft-graph'), draftState.card, draftState.card.steps.map(s => s.id));
    });

    row.append(
      element('span', `#${idx + 1}`, 'chip'),
      idIn,
      toolSel,
      depSel,
      delBtn
    );
    box.append(row);
  });
}

function collectDraftPayload() {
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
      element('strong', '✓ C1 规则与公开视图校验通过'),
      element('div', `拓扑顺序：${(res.plan || []).join(' → ')}`),
      element('div', `卡带指纹：${(res.digest || '').slice(0, 27)}…`, 'muted')
    );
    drawDag($('draft-graph'), draftState.card, res.plan);
  } else {
    const code = res.error?.code || 'draft.invalid';
    const msg = res.error?.message || '草稿未通过规则检查';
    box.append(
      element('strong', `✗ 校验拦截（${code}）`),
      element('div', msg)
    );
  }
}

$('draft-add-step').addEventListener('click', () => {
  if (!draftState) return;
  const steps = draftState.card.steps;
  const last = steps[steps.length - 1];
  const toolAliases = Object.keys(draftState.card.tools || {});
  const nextIdx = steps.length + 1;
  const newId = `review_${nextIdx}`;
  const newArgs = {};
  for (const key of Object.keys(draftState.card.inputs || {})) {
    newArgs[key] = { input: key };
  }
  if (last) newArgs.prev = { step: last.id };
  steps.push({ id: newId, tool: toolAliases[0] || 'quote', args: newArgs });
  syncFinalOutputToLastStep();
  renderDraftSteps();
  drawDag($('draft-graph'), draftState.card, steps.map(s => s.id));
});

$('draft-reset-btn').addEventListener('click', initDraftFromLoaded);

$('draft-validate-btn').addEventListener('click', async () => {
  if (!draftState) return;
  $('draft-validate-btn').disabled = true;
  try {
    const res = await request({ op: 'author_validate_draft', draft: collectDraftPayload() });
    renderValidationResult(res);
  } catch (err) {
    renderValidationResult({ valid: false, error: { code: err?.code || 'operation.failed', message: '无法完成校验' } });
  } finally {
    $('draft-validate-btn').disabled = false;
  }
});

$('draft-export-btn').addEventListener('click', async () => {
  if (!draftState) return;
  $('draft-export-btn').disabled = true;
  const box = $('draft-export-box');
  try {
    const payload = collectDraftPayload();
    const val = await request({ op: 'author_validate_draft', draft: payload });
    renderValidationResult(val);
    if (val.valid !== true) return;
    const res = await request({ op: 'author_export_package', draft: payload });
    box.classList.remove('hidden');
    box.classList.add('is-ok');
    box.classList.remove('is-err');
    box.replaceChildren(
      element('strong', '✓ 已导出便携目录卡带包（C2a 整包复验通过）'),
      element('div', `目录名：${res.folder_name}`),
      element('div', `整包摘要：${res.package_digest}`, 'mono-break'),
      element('div', `输出路径：${res.export_dir}`, 'mono-break'),
      element('div', `包含文件（${(res.files || []).length} 个）：${(res.files || []).join('、')}`, 'muted')
    );
  } catch (err) {
    box.classList.remove('hidden');
    box.classList.add('is-err');
    box.classList.remove('is-ok');
    box.replaceChildren(
      element('strong', `✗ 导出失败（${err?.code || 'input.invalid'}）`),
      element('div', '请先修正草稿校验错误再导出。')
    );
  } finally {
    $('draft-export-btn').disabled = false;
  }
});

/* ==================== 加载卡带目录 ==================== */
async function inspect() {
  const version = ++revision;
  rememberCard();
  $('graph').replaceChildren();
  $('card-chips').replaceChildren();
  $('node-detail').textContent = '正在加载步骤详情…';
  $('author-error').textContent = '';
  $('graph-summary').textContent = '正在校验并绘制卡带蓝图…';
  $('open-runtime').disabled = true;
  try {
    const result = await request({ op: 'inspect', card_id: $('card-select').value });
    if (version !== revision) return;
    if (result.validation?.valid !== true) throw { code: 'card.invalid' };
    loadedInspect = result;
    draftState = null;
    drawInspect(result.card, result.validation);
    $('card-title').textContent = $('card-select').selectedOptions[0].textContent;
    $('open-runtime').disabled = false;
    if (!$('view-studio').classList.contains('hidden')) initDraftFromLoaded();
  } catch (error) {
    if (version !== revision) return;
    $('graph').replaceChildren();
    $('card-title').textContent = '无法打开该卡带';
    $('graph-summary').textContent = '请检查卡带内容及启动授权配置。';
    $('author-error').textContent = typeof error?.code === 'string' ? error.code : 'operation.failed';
  }
}

$('card-select').addEventListener('change', inspect);
$('open-runtime').addEventListener('click', () => {
  rememberCard();
  location.assign(`runtime.html?card=${encodeURIComponent($('card-select').value)}${PREVIEW ? '&preview=1' : ''}`);
});

(async () => {
  try {
    const catalog = await request({ op: 'catalog' });
    if (catalog.role !== 'author') throw { code: 'operation.denied' };
    catalogCache = catalog.cards || [];
    $('card-select').replaceChildren(...catalogCache.map(card => {
      const option = element('option', card.title);
      option.value = card.id;
      return option;
    }));
    let stored;
    try { stored = sessionStorage.getItem('relay.card'); } catch {}
    if (catalogCache.some(card => card.id === stored)) $('card-select').value = stored;
    $('card-select').disabled = catalogCache.length === 0;
    if (catalogCache.length) await inspect();
    else $('card-title').textContent = '暂无已授权卡带';
  } catch (error) {
    $('card-title').textContent = '无法读取卡带目录';
    $('author-error').textContent = typeof error?.code === 'string' ? error.code : 'operation.failed';
  }
})();
