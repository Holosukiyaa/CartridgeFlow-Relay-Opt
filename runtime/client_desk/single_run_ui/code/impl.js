/* R5a 单次运行舞台 · 纯内部实现（无 IPC、无跨房引用、零业务写死代码） */
(function (global) {
  'use strict';

  function element(tag, text = '', className = '') {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (className) node.className = className;
    return node;
  }

  function isFilePathValue(val) {
    if (typeof val !== 'string') return false;
    return /^[A-Za-z]:[\\/]/.test(val) || /^\/[^/\s]+\//.test(val) || /\.(mp4|png|jpe?g|md|json|wav|pdf|txt)$/i.test(val);
  }

  function makeCopyButton(text, label = '复制路径', onToast) {
    const btn = element('button', label, 'copy-btn');
    btn.type = 'button';
    btn.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = '已复制 ✓';
        if (onToast) onToast('已复制到剪贴板');
        setTimeout(() => { btn.textContent = label; }, 1600);
      } catch {
        btn.textContent = '请手动复制';
        setTimeout(() => { btn.textContent = label; }, 1800);
      }
    });
    return btn;
  }

  function buildSingleFieldGroup(input, index, idPrefix, initialValues, onChangeCb, enhanced) {
    const isLong = !input.choices.length && (input.max_chars > 40);
    const group = element('div', '', `form-group${enhanced && isLong ? ' full' : ''}`);
    const label = element('label', input.label || input.key);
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
    control.value = initialValues[input.key] !== undefined ? String(initialValues[input.key]) : (input.default ?? '');

    const handleEdit = () => {
      const tooLong = [...control.value].length > input.max_chars;
      control.setCustomValidity(tooLong ? `最多输入 ${input.max_chars} 个字符` : '');
      if (onChangeCb) onChangeCb();
    };
    control.addEventListener('input', handleEdit);
    if (input.choices.length) control.addEventListener('change', handleEdit);
    group.append(label, control);

    if (enhanced && input.choices.length && input.choices.length <= 4) {
      const pillsWrap = element('div', '', 'seg-pills');
      const btns = [];
      input.choices.forEach((ch) => {
        const b = element('button', ch, `seg-pill${control.value === ch ? ' active' : ''}`);
        b.type = 'button';
        b.addEventListener('click', () => {
          control.value = ch;
          btns.forEach((x) => x.classList.toggle('active', x === b));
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
    return { group, pair: [input, control] };
  }

  /**
   * 100% 由卡带公开视图（manifest view.inputs）动态生成开放表单控件；
   * 超过 4 项时自动将次要项收纳进折叠区，确保首屏清爽。
   */
  function buildInputControls(card, container, idPrefix, initialValues = {}, onChangeCb = null, enhanced = false) {
    container.replaceChildren();
    const list = card?.inputs || [];
    const pairs = [];
    const primaryCount = enhanced && list.length > 4 ? 4 : list.length;

    for (let i = 0; i < primaryCount; i++) {
      const { group, pair } = buildSingleFieldGroup(list[i], i, idPrefix, initialValues, onChangeCb, enhanced);
      container.append(group);
      pairs.push(pair);
    }

    if (primaryCount < list.length) {
      const fold = element('details', '', 'fold-panel form-group full');
      const hasNonDefault = list.slice(primaryCount).some((inp) =>
        initialValues[inp.key] !== undefined && String(initialValues[inp.key]) !== String(inp.default ?? '')
      );
      if (hasNonDefault) fold.open = true;
      fold.append(element('summary', `展开更多可选参数（${list.length - primaryCount} 项）`));
      const body = element('div', '', 'fold-body form-2col');
      for (let i = primaryCount; i < list.length; i++) {
        const { group, pair } = buildSingleFieldGroup(list[i], i, idPrefix, initialValues, onChangeCb, enhanced);
        body.append(group);
        pairs.push(pair);
      }
      fold.append(body);
      container.append(fold);
    }

    return pairs;
  }

  function makeKvChips(card, inputsObj) {
    const wrap = element('div', '', 'kv-chips');
    const entries = Object.entries(inputsObj || {}).filter(([, v]) => v !== '' && v !== null && v !== undefined);
    if (!entries.length) {
      wrap.append(element('span', '默认参数', 'kv-chip'));
      return wrap;
    }
    const labelMap = Object.fromEntries((card?.inputs || []).map((i) => [i.key, i.label || i.key]));
    for (const [k, v] of entries.slice(0, 6)) {
      const chip = element('span', '', 'kv-chip');
      const b = element('b', `${labelMap[k] || k}：`);
      const valStr = String(v);
      chip.append(b, document.createTextNode(valStr.length > 26 ? `${valStr.slice(0, 26)}…` : valStr));
      wrap.append(chip);
    }
    return wrap;
  }

  /**
   * 运行页顶部引导：将「上次参数 ⇒ 上次对应结果」并排对照，让用户一眼看清参数与结果的关系。
   */
  function renderLastRunGuide(box, { card, lastRecord, STATES, onViewResult, onApplyParams }) {
    if (!box) return;
    if (!card || !lastRecord) {
      box.classList.add('hidden');
      box.replaceChildren();
      return;
    }
    box.classList.remove('hidden');
    box.replaceChildren();

    const head = element('div', '', 'guide-compare-head');
    const titleSpan = element('strong', `上次试跑对照 · ${lastRecord.label || lastRecord.request_id}`);
    const btns = element('div', '', 'actions-row');
    if (lastRecord.inputs && Object.keys(lastRecord.inputs).length && onApplyParams) {
      const applyBtn = element('button', '沿用这组参数', 'btn soft sm');
      applyBtn.type = 'button';
      applyBtn.addEventListener('click', () => onApplyParams(lastRecord.inputs));
      btns.append(applyBtn);
    }
    if (onViewResult) {
      const viewBtn = element('button', '直达上次结果 ↗', 'btn soft sm');
      viewBtn.type = 'button';
      viewBtn.addEventListener('click', () => onViewResult(lastRecord));
      btns.append(viewBtn);
    }
    head.append(titleSpan, btns);

    const grid = element('div', '', 'guide-compare-grid');
    const leftSide = element('div', '', 'guide-side');
    leftSide.append(element('div', '上次参数配方', 'guide-side-label'), makeKvChips(card, lastRecord.inputs));

    const arrow = element('div', '⇒', 'guide-arrow');

    const rightSide = element('div', '', 'guide-side');
    const stText = STATES[lastRecord.status] || lastRecord.status || '已完成';
    const stCls = lastRecord.status === 'succeeded' ? 'green' : lastRecord.status === 'failed' ? 'rose' : 'accent';
    const rHead = element('div', '', 'cc-top');
    rHead.append(element('span', '对应产出结果', 'guide-side-label'), element('span', stText, `mini-badge ${stCls}`));
    const sumEl = element('div', lastRecord.summary || '点击右侧「直达上次结果」查看完整交付物。', 'small-note');
    rightSide.append(rHead, sumEl);

    grid.append(leftSide, arrow, rightSide);
    box.append(head, grid);
  }

  /**
   * 结果页参数对照条：标明本次结果由哪组参数生成。
   */
  function renderParamResultMap(box, { card, inputsUsed }) {
    if (!box) return;
    if (!inputsUsed || !Object.keys(inputsUsed).length) {
      box.classList.add('hidden');
      box.replaceChildren();
      return;
    }
    box.classList.remove('hidden');
    box.replaceChildren(
      element('span', '本次参数配方：', 'muted'),
      makeKvChips(card, inputsUsed)
    );
  }

  function renderLivePreview(box, { card, fields, current, STATES }) {
    if (!box) return;
    box.replaceChildren();
    if (!card) return;
    const values = Object.fromEntries((fields || []).map(([inp, ctrl]) => [inp.key, ctrl.value]));
    box.append(element('strong', `${card.title} · ${current?.status ? (STATES[current.status] || current.status) : '待运行'}`), makeKvChips(card, values));
  }

  function renderCartShelf(shelf, countBadge, { cards, activeCardId, disabled, onSelectCard }) {
    if (!shelf) return;
    shelf.replaceChildren();
    if (countBadge) countBadge.textContent = String(cards.length);
    cards.forEach((card) => {
      const b = element('button', '', `cart-card${card.id === activeCardId ? ' active' : ''}`);
      b.type = 'button';
      const top = element('div', '', 'cc-top');
      top.append(element('strong', card.title), element('span', `${card.inputs.length} 项`, 'mini-badge green'));
      const meta = element('div', card.id, 'cc-meta');
      b.append(top, meta);
      b.addEventListener('click', () => { if (!disabled) onSelectCard(card.id); });
      shelf.append(b);
    });
  }

  function renderRunShelf(shelf, countBadge, { runsList, activeRequestId, disabled, STATES, summariesMap, onSelectRun }) {
    if (!shelf) return;
    shelf.replaceChildren();
    if (countBadge) countBadge.textContent = `${runsList.length} 条`;
    if (!runsList.length) {
      shelf.append(element('div', '暂无试跑记录，填写参数后点击「开始本次试跑」。', 'sb-hint'));
      return;
    }
    runsList.forEach((run) => {
      const isAct = activeRequestId === run.request_id;
      const item = element('button', '', `rec-item${isAct ? ' active' : ''}`);
      item.type = 'button';
      const top = element('div', '', 'ri-top');
      const stText = STATES[run.status] || run.status || '提交中';
      const stCls = run.status === 'succeeded' ? 'green' : run.status === 'failed' ? 'rose' : run.status === 'running' ? 'accent' : 'amber';
      top.append(element('span', run.request_id, 'ri-id'), element('span', stText, `mini-badge ${stCls}`));
      const cached = summariesMap && summariesMap[run.request_id];
      const subText = cached?.summary || `点击直达结果页 · ${run.card_id}`;
      item.append(top, element('div', subText, 'ri-sub'));
      item.addEventListener('click', () => { if (!disabled) onSelectRun(run.request_id); });
      shelf.append(item);
    });
  }

  function renderSteps(strip, steps, STEP_STATES) {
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

  function renderOutputs(container, outputs, onToast) {
    container.replaceChildren();
    for (const output of outputs || []) {
      const textVal = String(output.value);
      const isPath = isFilePathValue(output.value);
      const item = element('section', '', isPath ? 'output-item is-wide' : 'output-item');
      const head = element('div', '', 'output-item-head');
      head.append(element('h3', output.label));
      if (isPath) head.append(makeCopyButton(textVal, '复制路径', onToast));
      item.append(head, element('div', textVal, isPath ? 'output-val is-path' : 'output-val'));
      container.append(item);
    }
  }

  function renderActivityFeed(box, activities) {
    if (!box) return;
    box.replaceChildren();
    if (!activities.length) {
      box.append(element('div', '暂无执行轨迹。', 'ft-item'));
      return;
    }
    activities.forEach((a) => {
      const item = element('div', '', `ft-item${a.kind ? ' ' + a.kind : ''}`);
      const top = element('div', '', 'ft-top');
      top.append(element('strong', a.title), element('span', a.time));
      item.append(top, element('div', a.text));
      box.append(item);
    });
  }

  function renderHelperChat(box, msgs) {
    if (!box) return;
    box.replaceChildren();
    msgs.forEach((m) => box.append(element('div', m.text, `hc-msg${m.from === 'user' ? ' user' : ''}`)));
  }

  const exportsObj = {
    isFilePathValue,
    makeCopyButton,
    buildInputControls,
    renderLastRunGuide,
    renderParamResultMap,
    renderLivePreview,
    renderCartShelf,
    renderRunShelf,
    renderSteps,
    renderOutputs,
    renderActivityFeed,
    renderHelperChat
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFRuntimeSingleImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
