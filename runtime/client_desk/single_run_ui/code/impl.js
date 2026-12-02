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
    return /^[A-Za-z]:[\\/]/.test(val) || /\.(mp4|png|jpe?g|md|json|wav|pdf|txt)$/i.test(val);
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

  /**
   * 100% 由卡带公开视图（manifest view.inputs）动态生成开放表单控件，
   * 短枚举（<=4 项）自动同步渲染快捷胶囊，绝不硬编码任何业务字段名。
   */
  function buildInputControls(card, container, idPrefix, initialValues = {}, onChangeCb = null, enhanced = false) {
    container.replaceChildren();
    return (card?.inputs || []).map((input, index) => {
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

      container.append(group);
      return [input, control];
    });
  }

  /**
   * 通用实时参数与回执预览卡（完全读取当前卡带真实公开字段与运行状态，零特定业务硬编码）。
   */
  function renderLivePreview(box, { card, fields, current, STATES }) {
    if (!box) return;
    box.replaceChildren();
    if (!card) {
      box.append(element('div', '请选择一张卡带查看实时配置快照', 'muted'));
      return;
    }

    const values = Object.fromEntries((fields || []).map(([inp, ctrl]) => [inp.key, ctrl.value]));
    const head = element('div', '', 'lp-head');
    head.append(
      element('span', '当前配置与状态快照'),
      element('span', current?.status ? (STATES[current.status] || current.status) : '待运行', 'mini-badge accent')
    );
    box.append(head);

    const slip = element('div', '', 'quote-slip');
    slip.append(
      element('strong', card.title),
      element('div', `卡带标识：${card.id} · 公开选项：${(card.inputs || []).length} 项`, 'muted')
    );
    if (current?.request_id) {
      slip.append(element('div', `当前单号：${current.request_id}`, 'muted'));
    }
    box.append(slip);

    const specs = element('div', '', 'lp-specs');
    (card.inputs || []).slice(0, 6).forEach((inp) => {
      const sp = element('div', '', 'lp-spec');
      sp.append(element('span', inp.label || inp.key), element('strong', String(values[inp.key] ?? inp.default ?? '')));
      specs.append(sp);
    });
    if (specs.childElementCount) box.append(specs);
  }

  function renderCartShelf(shelf, countBadge, { cards, activeCardId, disabled, onSelectCard }) {
    if (!shelf) return;
    shelf.replaceChildren();
    if (countBadge) countBadge.textContent = String(cards.length);
    cards.forEach((card) => {
      const b = element('button', '', `cart-card${card.id === activeCardId ? ' active' : ''}`);
      b.type = 'button';
      const top = element('div', '', 'cc-top');
      top.append(element('strong', card.title), element('span', `${card.inputs.length} 选项`, 'mini-badge green'));
      const meta = element('div', '', 'cc-meta');
      meta.append(element('span', card.id));
      b.append(top, meta);
      b.addEventListener('click', () => { if (!disabled) onSelectCard(card.id); });
      shelf.append(b);
    });
  }

  function renderRunShelf(shelf, countBadge, { runsList, activeRequestId, disabled, STATES, onSelectRun }) {
    if (!shelf) return;
    shelf.replaceChildren();
    if (countBadge) countBadge.textContent = `${runsList.length} 条`;
    if (!runsList.length) {
      shelf.append(element('div', '该卡带暂无历史存证，点击「开始运行」生成首条记录。', 'sb-hint'));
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
      item.append(top, element('div', `卡带：${run.card_id}`, 'ri-sub'));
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
      box.append(element('div', '暂无执行动态，点击「开始运行」即可实时追踪。', 'ft-item'));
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
