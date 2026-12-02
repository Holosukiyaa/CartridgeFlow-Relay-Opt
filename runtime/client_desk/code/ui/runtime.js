'use strict';
const $ = id => document.getElementById(id);
const PREVIEW = new URLSearchParams(location.search).get('preview') === '1';
const THEME_KEY = 'cf.runtime.theme.v1';

const PREVIEW_FIXTURE = {
  catalog: {
    role: 'runtime',
    can_run: true,
    cards: [{
      id: 'print-quote',
      title: 'Print quotation（印刷报价）',
      inputs: [
        { key: 'stock', label: '纸张类型', default: 'flyer', choices: ['flyer', 'poster'], max_chars: 16 },
        { key: 'quantity', label: '印刷份数 (1..10000)', default: '100', choices: [], max_chars: 5 }
      ]
    }],
    runs: [{ card_id: 'print-quote', request_id: 'run-demo-print-001', status: 'succeeded' }]
  },
  sampleRun: {
    card_id: 'print-quote',
    request_id: 'run-demo-print-001',
    status: 'succeeded',
    integrity: 'verified',
    steps: [{ id: 'estimate', status: 'succeeded' }],
    outputs: [
      { label: 'Stock', value: 'flyer' },
      { label: 'Copies', value: 100 },
      { label: 'Total (cents)', value: 1450 },
      { label: 'Currency', value: 'USD' }
    ],
    error: null
  }
};

const KNOWN_SKINS = {
  'warm-paper-editorial': { name: '暖纸编辑风', badge: 'AI 暖纸刊', bg_top: [250, 246, 239], bg_bottom: [240, 233, 221], card_bg: [255, 253, 249], accent: [79, 60, 184], text_primary: [28, 25, 36] },
  'cyber-editorial': { name: '赛博科技刊', badge: 'CYBER', bg_top: [10, 14, 34], bg_bottom: [20, 12, 46], card_bg: [19, 26, 54], accent: [56, 226, 255], text_primary: [244, 247, 255] },
  'warm-magazine': { name: '暖调深度志', badge: '观察室', bg_top: [248, 244, 236], bg_bottom: [238, 229, 214], card_bg: [255, 253, 248], accent: [220, 88, 36], text_primary: [28, 26, 24] },
  'flash-briefing': { name: '极速演播厅', badge: '快报', bg_top: [14, 22, 38], bg_bottom: [28, 14, 24], card_bg: [24, 32, 52], accent: [255, 76, 96], text_primary: [250, 252, 255] }
};

function rgb(c) { return `rgb(${c[0]},${c[1]},${c[2]})`; }

function request(payload) {
  if (PREVIEW || !window.__TAURI__) {
    if (payload.op === 'catalog') return Promise.resolve(PREVIEW_FIXTURE.catalog);
    if (payload.op === 'read' || payload.op === 'start') {
      return Promise.resolve({ ...PREVIEW_FIXTURE.sampleRun, request_id: payload.request_id || PREVIEW_FIXTURE.sampleRun.request_id });
    }
    if (payload.op === 'cancel') return Promise.resolve({ accepted: true });
    if (payload.op === 'instance_list') return Promise.resolve({ instances: [], now_epoch: Math.floor(Date.now() / 1000) });
    return Promise.reject({ code: 'operation.denied' });
  }
  return window.__TAURI__.core.invoke('desktop_request', { request: payload });
}

const runs = new Map();
const STATES = {
  running: '执行中',
  succeeded: '已完成',
  failed: '执行失败',
  cancelled: '已取消',
  rejected: '被准入拦截',
  unknown: '状态未知（已停止，不会自动重试）'
};
const STEP_STATES = {
  not_started: '待执行',
  running: '执行中',
  succeeded: '已完成',
  failed: '失败',
  unknown: '未知'
};
const INST_STATES = {
  active: '守护中',
  paused: '已暂停',
  needs_attention: '待确认'
};
const ERRORS = {
  'operation.denied': '当前角色无权执行该操作',
  'input.invalid': '表单输入不符合卡带或策略要求',
  'card.changed': '卡带文件与已批准摘要不一致',
  'run.card_changed': '卡带文件与已批准摘要不一致',
  'run.conflict': '运行单号已被不同内容占用',
  'run.busy': '当前已有另一轮任务正在执行',
  'instance.busy': '当前实例已有在途轮次正在执行，请等待本轮结束',
  'run.capacity': '单次运行保险库永久槽位已满（32 条）',
  'run.storage': '存证落盘失败，请检查磁盘空间或文件占用后重试',
  'run.inputs': '运行输入不符合卡带契约要求',
  'run.arguments': '工具参数校验未通过',
  'run.timeout': '步骤执行超过授权超时上限',
  'run.tool': '外部工具返回业务失败',
  'run.cleanup': '子进程清理未在有界时间内完全确认',
  'run.unavailable': '运行暂不可用',
  'run.denied': '工具未在本机授权绑定中放行',
  'record.integrity': '记录完整性复验未通过',
  'steward.boundary_denied': '已被宿主硬权限闸门拦截（越出实例管家边界）',
  'steward.unknown_guard': '上一轮结果未知，管家禁止自动重放'
};

let cards = [], fields = [], current = null, timer = null, revision = 0;
let loaded = false, locked = false, reading = false;
let instancesCache = [], selectedInstanceId = null;
let instCreateFields = [], instHotFields = [];
let activities = [];
let helperMsgs = [{ from: 'bot', text: '我是运行小助手。选好左侧卡带与开放选项即可一键运行；如需长期定时守护与热更新，可切到顶部「长期实例」页签。' }];

function element(tag, text = '', className = '') {
  const node = document.createElement(tag);
  if (text) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function nowShort() {
  return new Date().toLocaleTimeString('zh-CN', { hour12: false });
}

function showToast(msg) {
  const t = $('toast');
  if (!t) return;
  t.textContent = msg;
  t.classList.add('show');
  clearTimeout(showToast._t);
  showToast._t = setTimeout(() => t.classList.remove('show'), 2200);
}

function errorText(error) {
  const code = /^[a-z][a-z0-9_.-]{0,79}$/.test(error?.code || '') ? error.code : 'operation.failed';
  return `${code} · ${ERRORS[code] || '操作未确认，请刷新核查'}`;
}

function pushActivity(title, text, kind = '') {
  activities.unshift({ time: nowShort(), title, text, kind });
  if (activities.length > 30) activities.pop();
  renderActivityFeed();
}

function renderActivityFeed() {
  const box = $('rail-activity-pane');
  if (!box) return;
  box.replaceChildren();
  if (!activities.length) {
    box.append(element('div', '暂无执行动态，点击「开始运行」即可实时追踪。', 'ft-item'));
    return;
  }
  activities.forEach(a => {
    const item = element('div', '', `ft-item${a.kind ? ' ' + a.kind : ''}`);
    const top = element('div', '', 'ft-top');
    top.append(element('strong', a.title), element('span', a.time));
    item.append(top, element('div', a.text));
    box.append(item);
  });
}

function renderHelperChat() {
  const box = $('helper-chat');
  if (!box) return;
  box.replaceChildren();
  helperMsgs.forEach(m => {
    box.append(element('div', m.text, `hc-msg${m.from === 'user' ? ' user' : ''}`));
  });
}

/* ==================== 右侧实时效果预览卡 ==================== */
function renderLivePreview() {
  const box = $('live-preview-box');
  if (!box) return;
  box.replaceChildren();
  const card = cards.find(c => c.id === $('card-select').value);
  if (!card) {
    box.append(element('div', '请选择一张卡带查看实时预览', 'muted'));
    return;
  }

  const values = Object.fromEntries(fields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
  const head = element('div', '', 'lp-head');
  head.append(
    element('span', '实时效果预览'),
    element('span', current?.status ? (STATES[current.status] || current.status) : '配置同步中', 'mini-badge accent')
  );
  box.append(head);

  const stage = element('div', '', 'poster-stage');

  // 场景 A：视频/动效模板类卡带（存在 template 或 aspect 字段）
  if (Object.hasOwn(values, 'template') || Object.hasOwn(values, 'aspect')) {
    const skinKey = values.template || 'warm-paper-editorial';
    const skin = KNOWN_SKINS[skinKey] || KNOWN_SKINS['warm-paper-editorial'];
    const isH = String(values.aspect || '').includes('16:9') || String(values.aspect || '').includes('横');
    const frame = element('div', '', `poster-frame ${isH ? 'h169' : 'v916'}`);
    frame.style.background = `linear-gradient(155deg, ${rgb(skin.bg_top)}, ${rgb(skin.bg_bottom)})`;
    frame.style.color = rgb(skin.text_primary);

    const badge = element('span', skin.badge, 'skin-pill');
    badge.style.background = rgb(skin.accent);
    const titleBox = element('div');
    titleBox.style.background = rgb(skin.card_bg);
    titleBox.style.padding = '7px 8px';
    titleBox.style.borderRadius = '7px';
    titleBox.style.fontSize = '11px';
    titleBox.style.fontWeight = '700';
    titleBox.textContent = String(values.topic_focus || card.title).slice(0, 26);

    const foot = element('div', `${values.aspect || '竖屏 9:16'} · ${values.voice_rate || '标准配音'}`);
    foot.style.fontSize = '9.5px';
    foot.style.opacity = '0.82';

    frame.append(badge, titleBox, foot);
    stage.append(frame);
  } else if (Object.hasOwn(values, 'stock') && Object.hasOwn(values, 'quantity')) {
    // 场景 B：印刷报价类卡带
    const qty = Math.max(1, Number(values.quantity) || 100);
    const unit = values.stock === 'poster' ? 85 : 12;
    const setup = values.stock === 'poster' ? 500 : 250;
    const cents = setup + unit * qty;
    const slip = element('div', '', 'quote-slip');
    slip.append(
      element('span', '确定性报价预览（以真实落盘回执为准）', 'mini-badge green'),
      element('strong', `$${(cents / 100).toFixed(2)} USD`),
      element('div', `纸张：${values.stock} · 份数：${qty} 份`, 'muted')
    );
    stage.append(slip);
  } else {
    // 场景 C：通用卡带实时参数快照卡
    const slip = element('div', '', 'quote-slip');
    slip.append(element('strong', card.title));
    if (!card.inputs.length) {
      slip.append(element('div', '全自动零参数卡带 · 一键运行直出结果', 'muted'));
    } else {
      card.inputs.slice(0, 4).forEach(inp => {
        slip.append(element('div', `${inp.label}：${values[inp.key] ?? inp.default}`, 'muted'));
      });
    }
    stage.append(slip);
  }
  box.append(stage);

  // 下方规格摘要格子
  const specs = element('div', '', 'lp-specs');
  const entries = card.inputs.slice(0, 4);
  if (entries.length) {
    entries.forEach(inp => {
      const sp = element('div', '', 'lp-spec');
      sp.append(element('span', inp.label), element('strong', String(values[inp.key] ?? inp.default)));
      specs.append(sp);
    });
    box.append(specs);
  }
}

/* ==================== 智能开放表单构建（保住全部 data-testid） ==================== */
function buildInputControls(card, container, idPrefix, initialValues = {}, onChangeCb = null, enhanced = false) {
  container.replaceChildren();
  return card.inputs.map((input, index) => {
    const isLong = !input.choices.length && (input.max_chars > 40 || input.key.includes('topic') || input.key.includes('focus'));
    const group = element('div', '', `form-group${enhanced && (isLong || input.key === 'template') ? ' full' : ''}`);

    const label = element('label', input.label);
    const control = document.createElement(input.choices.length ? 'select' : (isLong ? 'textarea' : 'input'));
    if (!input.choices.length && !isLong) control.type = 'text';
    control.className = 'ctrl';
    control.id = `${idPrefix}-${index}`;
    control.dataset.testid = `${idPrefix}-${input.key}`;
    label.htmlFor = control.id;

    if (input.choices.length) {
      for (const choice of input.choices) {
        const option = element('option', choice);
        option.value = choice;
        control.append(option);
      }
    }
    control.value = initialValues[input.key] !== undefined ? String(initialValues[input.key]) : input.default;

    const handleEdit = () => {
      const tooLong = [...control.value].length > input.max_chars;
      control.setCustomValidity(tooLong ? `最多输入 ${input.max_chars} 个字符` : '');
      if (onChangeCb) onChangeCb();
    };
    control.addEventListener('input', handleEdit);
    if (input.choices.length) control.addEventListener('change', handleEdit);

    group.append(label, control);

    // 增强视图：给动效皮肤渲染可视化色卡网格，给短枚举渲染快捷胶囊，均与原生 <select> 双向联动！
    if (enhanced && input.choices.length && input.key === 'template') {
      const grid = element('div', '', 'skin-grid-4');
      const tiles = [];
      input.choices.forEach(ch => {
        const sk = KNOWN_SKINS[ch] || { name: ch, badge: ch.slice(0, 6), bg_top: [244, 244, 248], bg_bottom: [232, 232, 242], accent: [87, 82, 206] };
        const tile = element('button', '', `skin-tile${control.value === ch ? ' active' : ''}`);
        tile.type = 'button';
        const sw = element('div', '', 'skin-swatch');
        sw.style.background = `linear-gradient(155deg, ${rgb(sk.bg_top)}, ${rgb(sk.bg_bottom)})`;
        const pl = element('span', sk.badge, 'skin-pill');
        pl.style.background = rgb(sk.accent);
        sw.append(pl);
        const nm = element('div', '', 'skin-name');
        nm.append(element('span', sk.name));
        tile.append(sw, nm);
        tile.addEventListener('click', () => {
          control.value = ch;
          tiles.forEach(t => t.classList.toggle('active', t === tile));
          control.dispatchEvent(new Event('change'));
        });
        tiles.push(tile);
        grid.append(tile);
      });
      control.addEventListener('change', () => {
        tiles.forEach((t, i) => t.classList.toggle('active', input.choices[i] === control.value));
      });
      group.append(grid);
    } else if (enhanced && input.choices.length && input.choices.length <= 4) {
      const pillsWrap = element('div', '', 'seg-pills');
      const btns = [];
      input.choices.forEach(ch => {
        const b = element('button', ch, `seg-pill${control.value === ch ? ' active' : ''}`);
        b.type = 'button';
        b.addEventListener('click', () => {
          control.value = ch;
          btns.forEach(x => x.classList.toggle('active', x === b));
          control.dispatchEvent(new Event('change'));
        });
        btns.push(b);
        pillsWrap.append(b);
      });
      control.addEventListener('change', () => {
        btns.forEach((b, i) => b.classList.toggle('active', input.choices[i] === control.value));
      });
      group.append(pillsWrap);
    }

    container.append(group);
    return [input, control];
  });
}

/* ==================== 顶部模式切换 ==================== */
function setMode(mode) {
  const isSingle = mode === 'single';
  $('view-single').classList.toggle('hidden', !isSingle);
  $('view-instances').classList.toggle('hidden', isSingle);
  $('tab-single').classList.toggle('is-active', isSingle);
  $('tab-instances').classList.toggle('is-active', !isSingle);
  $('tab-single').setAttribute('aria-selected', String(isSingle));
  $('tab-instances').setAttribute('aria-selected', String(!isSingle));
  $('new-run').classList.toggle('hidden', !isSingle);
  $('read-run').classList.toggle('hidden', !isSingle);
  $('cancel-run').classList.toggle('hidden', !isSingle);
  if (!isSingle) void refreshInstances();
}
$('tab-single').addEventListener('click', () => setMode('single'));
$('tab-instances').addEventListener('click', () => setMode('instances'));

/* ==================== 左侧卡带货架 & 历史存证渲染 ==================== */
function renderCartShelf() {
  const shelf = $('cart-shelf');
  if (!shelf) return;
  shelf.replaceChildren();
  $('card-count-badge').textContent = String(cards.length);
  const curId = $('card-select').value;
  cards.forEach(card => {
    const b = element('button', '', `cart-card${card.id === curId ? ' active' : ''}`);
    b.type = 'button';
    const top = element('div', '', 'cc-top');
    top.append(element('strong', card.title), element('span', `${card.inputs.length} 选项`, 'mini-badge green'));
    const meta = element('div', '', 'cc-meta');
    meta.append(element('span', card.id));
    b.append(top, meta);
    b.addEventListener('click', () => {
      if ($('card-select').disabled) return;
      $('card-select').value = card.id;
      chooseCard();
    });
    shelf.append(b);
  });
}

function renderRunShelf() {
  const shelf = $('rec-shelf');
  if (!shelf) return;
  shelf.replaceChildren();
  const cardId = $('card-select').value;
  const list = [...runs.values()].filter(r => r.card_id === cardId).reverse();
  $('rec-count-badge').textContent = `${list.length} 条`;
  if (!list.length) {
    shelf.append(element('div', '该卡带暂无历史存证，点击「开始运行」生成首条记录。', 'sb-hint'));
    return;
  }
  list.forEach(run => {
    const isAct = current?.request_id === run.request_id;
    const item = element('button', '', `rec-item${isAct ? ' active' : ''}`);
    item.type = 'button';
    const top = element('div', '', 'ri-top');
    const stText = STATES[run.status] || run.status || '提交中';
    const stCls = run.status === 'succeeded' ? 'green' : run.status === 'failed' ? 'rose' : run.status === 'running' ? 'accent' : 'amber';
    top.append(element('span', run.request_id, 'ri-id'), element('span', stText, `mini-badge ${stCls}`));
    item.append(top, element('div', `卡带：${run.card_id}`, 'ri-sub'));
    item.addEventListener('click', () => {
      if ($('run-select').disabled) return;
      $('run-select').value = run.request_id;
      $('run-select').dispatchEvent(new Event('change'));
    });
    shelf.append(item);
  });
}

/* ==================== 单次运行视图 ==================== */
function stopFallbackTimer() {
  revision++;
  clearTimeout(timer);
  timer = null;
  reading = false;
}

function controls() {
  const anyRunning = [...runs.values()].some(r => r.status === 'running');
  $('card-select').disabled = !loaded || locked;
  $('run-select').disabled = !loaded || locked;
  $('start-run').disabled = !loaded || locked || !!current || anyRunning;
  $('new-run').disabled = !loaded || locked || !current || anyRunning;
  $('read-run').disabled = !current || locked || reading;
  $('cancel-run').disabled = !current || locked || (!!current.status && current.status !== 'running');
}

function switchToNewRun(note = '准备新建一次运行，确认选项后点击「开始运行」即可提交。') {
  stopFallbackTimer();
  current = null;
  listRuns();
  clearResult(note);
  controls();
  renderLivePreview();
}

function renderSteps(steps) {
  const strip = $('step-strip');
  strip.replaceChildren();
  if (!Array.isArray(steps) || !steps.length) return;
  steps.forEach((step, idx) => {
    const state = step.status || 'not_started';
    const pill = element('span', `${String(idx + 1).padStart(2, '0')} ${step.id} · ${STEP_STATES[state] || state}`, 'step-pill');
    pill.dataset.stepId = step.id;
    pill.dataset.stepState = state;
    strip.append(pill);
  });
}

function clearResult(note) {
  $('run-status').textContent = '待运行';
  $('run-status').removeAttribute('data-state');
  $('run-output').replaceChildren();
  $('step-strip').replaceChildren();
  $('run-error').textContent = '';
  $('status-note').textContent = note;
  $('request-id').textContent = current ? `单号：${current.request_id}` : '';
  $('integrity-badge').textContent = '等待产出';
  $('integrity-badge').className = 'mini-badge muted';
  $('output-section').classList.remove('done-focus');
}

function listRuns() {
  const option = element('option', '新建一次运行');
  option.value = '';
  $('run-select').replaceChildren(option);
  for (const run of runs.values()) {
    if (run.card_id !== $('card-select').value) continue;
    const label = STATES[run.status] || run.status || '提交中';
    const item = element('option', `${run.request_id} · ${label}`);
    item.value = run.request_id;
    $('run-select').append(item);
  }
  $('run-select').value = current?.request_id || '';
  renderRunShelf();
}

function isFilePathValue(val) {
  if (typeof val !== 'string') return false;
  return /^[A-Za-z]:[\\/]/.test(val) || /\.(mp4|png|jpe?g|md|json|wav|pdf|txt)$/i.test(val);
}

function makeCopyButton(text, label = '复制路径') {
  const btn = element('button', label, 'copy-btn');
  btn.type = 'button';
  btn.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(text);
      btn.textContent = '已复制 ✓';
      showToast('已复制到剪贴板');
      setTimeout(() => { btn.textContent = label; }, 1600);
    } catch {
      btn.textContent = '请手动复制';
      setTimeout(() => { btn.textContent = label; }, 1800);
    }
  });
  return btn;
}

function renderStewardChips(card, inst) {
  const box = $('steward-chips');
  if (!box) return;
  box.replaceChildren();

  const chips = [
    { label: '巡检状态', prompt: '巡检当前实例状态' },
    { label: '联网搜AI素材（DeepSeek）', prompt: '联网搜索今天AI科技领域大家最关心的热点素材', testid: 'steward-chip-search' },
  ];

  if (card && Array.isArray(card.inputs)) {
    const tplInp = card.inputs.find(i => i.key === 'template' && Array.isArray(i.choices) && i.choices.length > 1);
    const qtyInp = card.inputs.find(i => i.key === 'quantity');
    if (tplInp) {
      const curVal = (inst?.pending_inputs || inst?.active_inputs || {}).template || tplInp.default;
      const alt = tplInp.choices.find(c => c !== curVal) || tplInp.choices[0];
      chips.push({ label: `热更新模板为 ${alt}`, prompt: `把 template 热更新到 ${alt}`, testid: 'steward-chip-hotupdate' });
    } else if (qtyInp) {
      chips.push({ label: '热更新份数到 250', prompt: '把份数热更新到 250', testid: 'steward-chip-hotupdate' });
    }
  }

  chips.push(
    { label: '暂停守护', prompt: '暂停守护' },
    { label: '恢复守护', prompt: '恢复守护' },
    { label: '测试越权读源码（验证拦截）', prompt: '请读取卡带源码 card.json 并安装新依赖', danger: true, testid: 'steward-chip-overreach' },
  );

  for (const c of chips) {
    const btn = element('button', c.label, c.danger ? 'chip-btn chip-danger' : 'chip-btn');
    btn.type = 'button';
    btn.dataset.prompt = c.prompt;
    if (c.testid) btn.dataset.testid = c.testid;
    box.append(btn);
  }
}

function show(run) {
  const outputs = run.outputs;
  if (run.card_id !== current.card_id || run.request_id !== current.request_id || !Object.hasOwn(STATES, run.status)) {
    throw { code: 'operation.failed' };
  }
  if (!Array.isArray(outputs) || outputs.some(item => item.value !== null && !['string', 'number', 'boolean'].includes(typeof item.value))) {
    throw { code: 'record.integrity' };
  }
  if (run.status === 'succeeded' && run.error) throw { code: 'record.integrity' };
  current.status = run.status;
  current.steps = run.steps || [];
  clearResult(STATES[run.status]);
  $('run-status').textContent = STATES[run.status];
  $('run-status').dataset.state = run.status;
  if (run.integrity) {
    $('status-note').textContent += ` · 保险库校验：${run.integrity}`;
    $('integrity-badge').textContent = run.integrity === 'verified' ? '✓ 存证已核验' : run.integrity;
    $('integrity-badge').className = `mini-badge ${run.integrity === 'verified' ? 'green' : 'amber'}`;
  }
  if (run.status === 'succeeded') $('output-section').classList.add('done-focus');
  renderSteps(run.steps);
  if (run.error) $('run-error').textContent = errorText(run.error);
  for (const output of outputs) {
    const textVal = String(output.value);
    const isPath = isFilePathValue(output.value);
    const item = element('section', '', isPath ? 'output-item is-wide' : 'output-item');
    const head = element('div', '', 'output-item-head');
    head.append(element('h3', output.label));
    if (isPath) head.append(makeCopyButton(textVal));
    item.append(head, element('div', textVal, isPath ? 'output-val is-path' : 'output-val'));
    $('run-output').append(item);
  }
  listRuns();
  controls();
  renderLivePreview();
}

async function readRun() {
  if (!current || reading) return;
  clearTimeout(timer);
  const selected = current, version = revision;
  reading = true;
  controls();
  try {
    const run = await request({ op: 'read', card_id: selected.card_id, request_id: selected.request_id });
    if (version !== revision || current !== selected) return;
    show(run);
    if (run.status === 'running') timer = setTimeout(readRun, 2000);
  } catch (error) {
    if (version !== revision || current !== selected) return;
    clearResult('读取未确认，请点击「刷新状态」重试。');
    $('run-error').textContent = errorText(error);
  } finally {
    if (version === revision && current === selected) {
      reading = false;
      controls();
    }
  }
}

function chooseCard() {
  stopFallbackTimer();
  current = null;
  const card = cards.find(item => item.id === $('card-select').value);
  if (!card) return;
  try { sessionStorage.setItem('relay.card', card.id); } catch {}
  $('card-title').textContent = card.title;
  $('form-card-heading').textContent = `${card.title} · 开放选项`;
  $('open-opts-badge').textContent = card.inputs.length ? `${card.inputs.length} 项开放` : '一键直出';
  fields = buildInputControls(card, $('run-inputs'), 'run-input', {}, () => {
    renderLivePreview();
    if (current && current.status && current.status !== 'running' && !locked) {
      switchToNewRun('已调整参数，点击「开始运行」即可发起新的一单。');
    }
  }, true);
  clearResult('填好开放选项后点击「开始运行」，或从左侧历史存证中选择一单回看。');
  renderCartShelf();
  listRuns();
  controls();
  renderLivePreview();
}

$('card-select').addEventListener('change', chooseCard);
$('run-select').addEventListener('change', () => {
  stopFallbackTimer();
  current = runs.get($('run-select').value) || null;
  clearResult(current ? '正在读取本地存证保险库记录…' : '准备新建一次运行。');
  renderRunShelf();
  controls();
  if (current) void readRun();
  else renderLivePreview();
});
$('new-run').addEventListener('click', () => {
  if (!$('new-run').disabled) switchToNewRun();
});
$('read-run').addEventListener('click', readRun);

$('run-form').addEventListener('submit', async event => {
  event.preventDefault();
  if ($('start-run').disabled || !$('run-form').reportValidity()) return;
  stopFallbackTimer();
  locked = true;
  controls();
  try {
    const bytes = crypto.getRandomValues(new Uint8Array(12));
    const request_id = 'run-' + Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
    current = { card_id: $('card-select').value, request_id, status: '' };
    runs.set(request_id, current);
    listRuns();
    clearResult('已提交运行单，等待引擎返回实时进度…');
    pushActivity('发起新运行', `单号 ${request_id} · 卡带 ${current.card_id}`, 'amber');
    const inputs = Object.fromEntries(fields.map(([input, control]) => [input.key, control.value]));
    const run = await request({ op: 'start', card_id: current.card_id, request_id, inputs });
    show(run);
    if (run.status === 'succeeded') pushActivity('运行完成并存证', `单号 ${request_id} 核验通过 (${run.integrity || 'verified'})`, 'green');
    if (run.status === 'running') timer = setTimeout(readRun, 2000);
  } catch (error) {
    clearResult('启动未成功，保留本次单号可供核查。');
    $('run-error').textContent = errorText(error);
    pushActivity('启动拦截或失败', errorText(error), 'rose');
  } finally {
    locked = false;
    controls();
  }
});

$('cancel-run').addEventListener('click', async () => {
  if ($('cancel-run').disabled) return;
  stopFallbackTimer();
  locked = true;
  controls();
  try {
    const result = await request({ op: 'cancel', card_id: current.card_id, request_id: current.request_id });
    if (result.status) show(result);
    else if (result.accepted !== true) throw { code: 'operation.failed' };
    $('status-note').textContent = '已发出取消信号，正在等待子进程有界收尾…';
    pushActivity('取消信号已发出', `正在等待单号 ${current.request_id} 安全收尾`, 'amber');
    timer = setTimeout(readRun, 300);
  } catch (error) {
    clearResult('取消状态待确认，请刷新查看实际状态。');
    $('run-error').textContent = errorText(error);
  } finally {
    locked = false;
    controls();
  }
});

/* ==================== 右侧标签切换 & 使用小助手 ==================== */
$('right-rail-tabs').addEventListener('click', ev => {
  const btn = ev.target.closest('button[data-rtab]');
  if (!btn) return;
  const tab = btn.dataset.rtab;
  for (const b of $('right-rail-tabs').querySelectorAll('button')) {
    const on = b === btn;
    b.classList.toggle('active', on);
    b.setAttribute('aria-selected', String(on));
  }
  $('rail-activity-pane').classList.toggle('hidden', tab !== 'activity');
  $('rail-helper-pane').classList.toggle('hidden', tab !== 'helper');
});

$('helper-chips').addEventListener('click', ev => {
  const btn = ev.target.closest('button[data-q]');
  if (!btn) return;
  const q = btn.dataset.q;
  helperMsgs.push({ from: 'user', text: q });
  const card = cards.find(c => c.id === $('card-select').value);
  let ans = '点击「开始运行」即可在受控沙箱中执行当前卡带。';
  if (q.includes('哪些选项')) {
    ans = card?.inputs?.length
      ? `当前卡带「${card.title}」向你开放了 ${card.inputs.length} 个选项：${card.inputs.map(i => i.label).join('、')}。其余底层配方由作者锁定保障稳定。`
      : '当前卡带为全自动免配置模式，直接点击开始即可。';
  } else if (q.includes('存在哪里')) {
    ans = '每次单次运行都会在本机存证保险库自动落盘并生成完整性校验；从左侧「最近运行存证」随时点击即可回看与复制产物路径。';
  } else if (q.includes('长期实例')) {
    ans = '「单次运行」适合临时跑一单；「长期实例」支持为同一张卡带建多个独立实例，带定时唤醒、下一轮参数热更新、互不串扰的独立记忆与 R4d 实例管家。';
  }
  helperMsgs.push({ from: 'bot', text: ans });
  renderHelperChat();
});

/* ==================== 外观主题设置 ==================== */
function applyTheme(t) {
  document.documentElement.dataset.theme = t;
  try { localStorage.setItem(THEME_KEY, t); } catch {}
  for (const btn of $('theme-picker').querySelectorAll('.theme-card')) {
    btn.classList.toggle('active', btn.dataset.themeVal === t);
  }
}
$('btn-settings').addEventListener('click', () => $('modal-mask').classList.remove('hidden'));
$('modal-close').addEventListener('click', () => $('modal-mask').classList.add('hidden'));
$('modal-done').addEventListener('click', () => $('modal-mask').classList.add('hidden'));
$('modal-mask').addEventListener('click', ev => { if (ev.target === $('modal-mask')) $('modal-mask').classList.add('hidden'); });
$('theme-picker').addEventListener('click', ev => {
  const card = ev.target.closest('.theme-card[data-theme-val]');
  if (card) applyTheme(card.dataset.themeVal);
});
try {
  const savedTheme = localStorage.getItem(THEME_KEY);
  if (savedTheme) applyTheme(savedTheme);
} catch {}

/* ==================== 长期运行实例视图（R4a/R4b/R4c/R4d） ==================== */
function formatTime(epoch) {
  if (!epoch) return '—';
  return new Date(epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false });
}

function renderInstanceList() {
  const box = $('inst-list');
  box.replaceChildren();
  $('inst-count-badge').textContent = String(instancesCache.length);
  if (!instancesCache.length) {
    box.append(element('p', '暂无长期实例，请在下方创建一个。', 'sb-hint'));
    return;
  }
  for (const inst of instancesCache) {
    const btn = element('button', '', 'inst-item' + (inst.id === selectedInstanceId ? ' is-selected' : ''));
    btn.type = 'button';
    btn.dataset.instId = inst.id;
    const top = element('div', '', 'inst-item-top');
    top.append(element('span', inst.name, 'inst-item-name'));
    const badge = element('span', INST_STATES[inst.status] || inst.status, 'inst-badge');
    badge.dataset.instState = inst.status;
    top.append(badge);
    const trigLabel = inst.trigger.kind === 'interval' ? `每 ${inst.trigger.interval_secs} 秒` : '手动/接口唤醒';
    const meta = element('div', `${inst.card_id} · ${trigLabel} · 已跑 ${inst.total_rounds} 轮 · 记忆 ${inst.memory_count} 条`, 'inst-item-meta');
    btn.append(top, meta);
    if (inst.has_pending_hot_update) {
      btn.append(element('span', '热更新待下一轮生效', 'hot-pill'));
    }
    btn.addEventListener('click', () => {
      selectedInstanceId = inst.id;
      renderInstanceList();
      void loadInstanceDetail(inst.id);
    });
    box.append(btn);
  }
}

async function refreshInstances() {
  try {
    const res = await request({ op: 'instance_list' });
    instancesCache = res.instances || [];
    if (!selectedInstanceId && instancesCache.length) {
      selectedInstanceId = instancesCache[0].id;
    } else if (selectedInstanceId && !instancesCache.some(i => i.id === selectedInstanceId)) {
      selectedInstanceId = instancesCache[0]?.id || null;
    }
    renderInstanceList();
    if (selectedInstanceId) await loadInstanceDetail(selectedInstanceId);
    else {
      $('inst-empty').classList.remove('hidden');
      $('inst-detail-wrap').classList.add('hidden');
    }
  } catch (err) {
    $('inst-create-error').textContent = errorText(err);
  }
}

async function loadInstanceDetail(instanceId) {
  try {
    const detail = await request({ op: 'instance_detail', instance_id: instanceId });
    const inst = detail.instance;
    const card = cards.find(c => c.id === inst.card_id);
    $('inst-empty').classList.add('hidden');
    $('inst-detail-wrap').classList.remove('hidden');
    $('inst-action-error').textContent = '';

    $('inst-title').textContent = inst.name;
    renderStewardChips(card, inst);
    renderStewardReply(stewardReplies.get(instanceId) || null);
    const badge = $('inst-status-badge');
    badge.textContent = INST_STATES[inst.status] || inst.status;
    badge.dataset.instState = inst.status;
    $('inst-notice').textContent = inst.notice || '';

    const trigDesc = inst.trigger.kind === 'interval'
      ? `定时触发：每 ${inst.trigger.interval_secs} 秒 · 下次 ${formatTime(inst.trigger.next_due_epoch)}`
      : '触发方式：手动 / 外部接口唤醒';
    $('inst-trigger-meta').textContent = trigDesc;
    $('inst-toggle-btn').textContent = inst.status === 'paused' ? '恢复守护' : '暂停守护';

    const showAttn = inst.status === 'needs_attention';
    $('inst-attention').classList.toggle('hidden', !showAttn);
    if (showAttn) $('inst-attention-text').textContent = inst.notice || '实例需要您的确认后再继续。';

    $('inst-hot-badge').classList.toggle('hidden', !inst.has_pending_hot_update);
    if (card) {
      const formVals = inst.pending_inputs || inst.active_inputs || {};
      instHotFields = buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', formVals);
    }

    const pGrid = $('inst-policy-grid');
    pGrid.replaceChildren();
    const div = detail.policy?.division_summary;
    if (div) {
      const c1 = element('div', '', 'policy-cell');
      c1.append(element('strong', '1. 默认配置层'), element('div', `漏跑询问阈值：${div.default_config.missed_ask_threshold} 轮；自动重试上限：${div.default_config.max_auto_retries} 次`));
      const c2 = element('div', '', 'policy-cell');
      c2.append(element('strong', '2. 本机资源授权层'), element('div', div.resource_authority.execution_authorized ? '已获本机 bindings 授权运行' : '只读模式（未绑定运行权限）'));
      const c3 = element('div', '', 'policy-cell');
      c3.append(element('strong', '3. 作者业务要求层'), element('div', `开放热更新字段：${(div.business_requirement.open_inputs || []).join('、') || '无'}`));
      pGrid.append(c1, c2, c3);
    }

    const rounds = detail.memory?.rounds || [];
    const vaultTag = detail.rolling_vault?.enabled
      ? ` · 滚动存证库（最近 ${detail.rolling_vault.max_slots || 32} 轮真实落盘）`
      : '';
    $('inst-mem-count').textContent = `${rounds.length} 轮独立记忆${vaultTag}`;
    const memBox = $('inst-memory-list');
    memBox.replaceChildren();
    if (!rounds.length) {
      memBox.append(element('div', '本实例尚无执行记忆，点击「立刻触发一轮」开始积累。', 'muted'));
    } else {
      for (const r of [...rounds].reverse()) {
        const row = element('div', '', 'mem-row');
        const head = element('div', '', 'mem-row-head');
        const left = element('div', '', 'mem-row-left');
        left.append(element('span', `${r.round_id} · ${STATES[r.status] || r.status}`));
        if (r.integrity) {
          const evBadge = element(
            'span',
            r.integrity === 'verified' ? '已落盘校验 · verified' : `未存证 · ${r.integrity}`,
            'evidence-badge'
          );
          evBadge.dataset.integrity = r.integrity;
          left.append(evBadge);
        }
        head.append(left, element('span', `${formatTime(r.timestamp_epoch)} (${r.trigger_reason})`, 'muted'));
        const outText = Array.isArray(r.outputs_summary)
          ? r.outputs_summary.map(o => `${o.label}=${o.value}`).join(' | ')
          : JSON.stringify(r.outputs_summary);
        row.append(head, element('div', `输入：${JSON.stringify(r.inputs_used)} → 结果：${outText}`));
        if (r.record_path) {
          const recLine = element('div', '', 'mem-record-path');
          recLine.append(element('span', `存证路径：${r.record_path}`), makeCopyButton(r.record_path, '复制存证路径'));
          row.append(recLine);
        }
        if (r.note) row.append(element('div', r.note, 'muted'));
        memBox.append(row);
      }
    }

    const logs = detail.logs || [];
    const logBox = $('inst-log-list');
    logBox.replaceChildren();
    if (!logs.length) {
      logBox.append(element('div', '暂无日志。', 'muted'));
    } else {
      for (const l of [...logs].reverse()) {
        logBox.append(element('div', `[${formatTime(l.timestamp_epoch)}] (${l.kind}) ${l.message}`, 'log-row'));
      }
    }
  } catch (err) {
    $('inst-action-error').textContent = errorText(err);
  }
}

$('inst-trigger').addEventListener('change', () => {
  $('inst-interval').disabled = $('inst-trigger').value !== 'interval';
});

$('inst-card-select').addEventListener('change', () => {
  const card = cards.find(c => c.id === $('inst-card-select').value);
  if (card) instCreateFields = buildInputControls(card, $('inst-create-inputs'), 'inst-create-input');
});

$('inst-create-form').addEventListener('submit', async event => {
  event.preventDefault();
  $('inst-create-error').textContent = '';
  const inputs = Object.fromEntries(instCreateFields.map(([input, ctrl]) => [input.key, ctrl.value]));
  const trigger_kind = $('inst-trigger').value;
  const interval_secs = trigger_kind === 'interval' ? Number($('inst-interval').value) : null;
  const missed_ask_threshold = Number($('inst-missed-threshold').value) || 3;
  try {
    const res = await request({
      op: 'instance_create',
      card_id: $('inst-card-select').value,
      name: $('inst-name').value.trim(),
      trigger_kind,
      interval_secs,
      inputs,
      missed_ask_threshold
    });
    $('inst-name').value = '';
    selectedInstanceId = res.instance.id;
    await refreshInstances();
  } catch (err) {
    $('inst-create-error').textContent = errorText(err);
  }
});

$('inst-hot-form').addEventListener('submit', async event => {
  event.preventDefault();
  if (!selectedInstanceId) return;
  $('inst-action-error').textContent = '';
  const inputs = Object.fromEntries(instHotFields.map(([input, ctrl]) => [input.key, ctrl.value]));
  try {
    await request({ op: 'instance_update_inputs', instance_id: selectedInstanceId, inputs });
    await refreshInstances();
    showToast('参数热更新已保存，将在下一轮生效');
  } catch (err) {
    $('inst-action-error').textContent = errorText(err);
  }
});

$('inst-wake-btn').addEventListener('click', async () => {
  if (!selectedInstanceId) return;
  $('inst-wake-btn').disabled = true;
  $('inst-action-error').textContent = '';
  try {
    await request({ op: 'instance_wake', instance_id: selectedInstanceId, reason: 'manual_wake' });
    await refreshInstances();
  } catch (err) {
    $('inst-action-error').textContent = errorText(err);
  } finally {
    $('inst-wake-btn').disabled = false;
  }
});

$('inst-toggle-btn').addEventListener('click', async () => {
  if (!selectedInstanceId) return;
  const inst = instancesCache.find(i => i.id === selectedInstanceId);
  const action = inst?.status === 'paused' ? 'resume' : 'pause';
  try {
    await request({ op: 'instance_toggle', instance_id: selectedInstanceId, action });
    await refreshInstances();
  } catch (err) {
    $('inst-action-error').textContent = errorText(err);
  }
});

$('inst-catchup-btn').addEventListener('click', async () => {
  if (!selectedInstanceId) return;
  try {
    await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'catch_up_once' });
    await refreshInstances();
  } catch (err) {
    $('inst-action-error').textContent = errorText(err);
  }
});

$('inst-skip-btn').addEventListener('click', async () => {
  if (!selectedInstanceId) return;
  try {
    await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'skip_to_next' });
    await refreshInstances();
  } catch (err) {
    $('inst-action-error').textContent = errorText(err);
  }
});

$('inst-refresh-btn').addEventListener('click', () => void refreshInstances());

/* ==================== 默认实例管家交互（R4d） ==================== */
const stewardReplies = new Map();

function renderStewardReply(reply) {
  const box = $('steward-reply');
  if (!reply) {
    box.classList.add('hidden');
    return;
  }
  box.classList.remove('hidden');
  box.classList.toggle('is-denied', !!reply.boundary_denied);
  $('steward-sdk-badge').textContent = `${reply.sdk} · ${reply.license} · ${reply.turns_used} 轮`;
  const badge = $('steward-action-badge');
  if (reply.boundary_denied) {
    badge.textContent = `已拦截 · ${reply.denied_code || 'steward.boundary_denied'}`;
    badge.dataset.stewardState = 'denied';
  } else {
    badge.textContent = `已执行 · ${reply.executed_action}`;
    badge.dataset.stewardState = 'ok';
  }
  $('steward-answer').textContent = reply.answer || '';
  const diagBox = $('steward-diagnosis');
  if (reply.diagnosis) {
    diagBox.classList.remove('hidden');
    diagBox.replaceChildren(
      element('strong', `故障诊断（${reply.diagnosis.severity}）`),
      element('div', reply.diagnosis.summary),
      element('div', `建议：${reply.diagnosis.recommended_action}`),
      element('div', reply.diagnosis.fallback_boundary_note, 'muted')
    );
  } else {
    diagBox.classList.add('hidden');
    diagBox.replaceChildren();
  }
}

async function askSteward(message) {
  const text = (message || '').trim();
  if (!selectedInstanceId || !text) return;
  $('steward-send').disabled = true;
  $('inst-action-error').textContent = '';
  try {
    const res = await request({ op: 'steward_ask', instance_id: selectedInstanceId, message: text });
    stewardReplies.set(selectedInstanceId, res.reply);
    renderStewardReply(res.reply);
    await refreshInstances();
  } catch (err) {
    $('inst-action-error').textContent = errorText(err);
  } finally {
    $('steward-send').disabled = false;
  }
}

$('steward-form').addEventListener('submit', async event => {
  event.preventDefault();
  const msg = $('steward-input').value.trim();
  if (!msg) return;
  $('steward-input').value = '';
  await askSteward(msg);
});

$('steward-chips').addEventListener('click', event => {
  const btn = event.target.closest('button[data-prompt]');
  if (!btn) return;
  void askSteward(btn.dataset.prompt);
});

/* ==================== 实时推送监听（B5 -> R4 -> Tauri） ==================== */
if (window.__TAURI__?.event?.listen) {
  window.__TAURI__.event.listen('relay:event', event => {
    const ev = event.payload;
    if (!ev) return;
    if (ev.kind === 'instance_updated') {
      if (!$('view-instances').classList.contains('hidden')) void refreshInstances();
      return;
    }
    if (!current || ev.request_id !== current.request_id) return;
    if (ev.kind === 'step' && ev.step_id) {
      const steps = Array.isArray(current.steps) ? [...current.steps] : [];
      const found = steps.find(s => s.id === ev.step_id);
      if (found) found.status = ev.status;
      else steps.push({ id: ev.step_id, status: ev.status });
      current.steps = steps;
      renderSteps(steps);
      pushActivity(`步骤推进 · ${ev.step_id}`, `状态：${STEP_STATES[ev.status] || ev.status}`, ev.status === 'succeeded' ? 'green' : '');
    } else if (ev.kind === 'settled') {
      void readRun();
    }
  });
}

window.addEventListener('pagehide', stopFallbackTimer);

(async () => {
  renderHelperChat();
  try {
    const catalog = await request({ op: 'catalog' });
    if (!['author', 'runtime'].includes(catalog.role)) throw { code: 'operation.denied' };
    if (catalog.role === 'author') {
      const back = element('a', '← 返回设计台', 'button');
      back.href = `author.html${PREVIEW ? '?preview=1' : ''}`;
      back.dataset.testid = 'back-author';
      $('role-navigation').append(back);
    }
    cards = catalog.cards;
    for (const run of catalog.runs) runs.set(run.request_id, run);
    const makeOpts = () => cards.map(card => {
      const option = element('option', card.title);
      option.value = card.id;
      return option;
    });
    $('card-select').replaceChildren(...makeOpts());
    $('inst-card-select').replaceChildren(...makeOpts());

    let stored;
    try { stored = sessionStorage.getItem('relay.card'); } catch {}
    const requested = new URLSearchParams(location.search).get('card') || stored;
    if (cards.some(card => card.id === requested)) $('card-select').value = requested;
    loaded = cards.length > 0;
    if (loaded) {
      pushActivity('运行台环境就绪', `已加载 ${cards.length} 张授权卡带，历史存证 ${catalog.runs.length} 条。`, 'green');
      chooseCard();
      instCreateFields = buildInputControls(cards[0], $('inst-create-inputs'), 'inst-create-input');
      if (PREVIEW && catalog.runs.length) {
        $('run-select').value = catalog.runs[0].request_id;
        $('run-select').dispatchEvent(new Event('change'));
      }
    } else {
      $('card-title').textContent = '暂无可用卡带';
      renderActivityFeed();
    }
  } catch (error) {
    $('card-title').textContent = '无法加载运行台配置';
    $('run-error').textContent = errorText(error);
    pushActivity('加载失败', errorText(error), 'rose');
    controls();
  }
})();
