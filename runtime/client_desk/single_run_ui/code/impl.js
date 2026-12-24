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

  function humanChoiceLabel(card, key, val) {
    const raw = String(val ?? '');
    const meta = card?.input_meta?.[key];
    const mapped = meta?.choice_labels?.[raw];
    if (mapped && String(mapped).trim() && String(mapped).trim() !== raw) {
      return `${String(mapped).trim()}（${raw}）`;
    }
    return raw;
  }

  function shortChoiceLabel(card, key, val) {
    const raw = String(val ?? '');
    const mapped = card?.input_meta?.[key]?.choice_labels?.[raw];
    return (mapped && String(mapped).trim()) ? String(mapped).trim() : raw;
  }

  function isPreviewableInput(card, input, curVal) {
    const valStr = String(curVal ?? input.default ?? '').trim();
    const lbl = `${input.label || ''} ${input.key || ''}`.toLowerCase();
    if (/\.(json|md|markdown|txt)$/i.test(valStr)) return true;
    if (valStr.toLowerCase() === 'auto' && /(json|剧本|文件|库|素材|brief|script|feed|source)/.test(lbl)) return true;
    if (/(json|剧本|文件|brief_file|script_file|template)/.test(lbl)) return true;
    const slots = Array.isArray(card?.slots_public) ? card.slots_public : [];
    if (slots.some((sl) => sl.input_key && sl.input_key === input.key)) return true;
    return false;
  }

  function buildSingleFieldGroup(card, input, index, idPrefix, initialValues, onChangeCb, enhanced, onPreviewInput) {
    const isLong = !input.choices.length && (input.max_chars > 40);
    const group = element('div', '', `form-group${enhanced && isLong ? ' full' : ''}`);
    const meta = card?.input_meta?.[input.key] || null;
    const curVal = initialValues[input.key] !== undefined ? String(initialValues[input.key]) : (input.default ?? '');
    const canPreview = typeof onPreviewInput === 'function' && isPreviewableInput(card, input, curVal);

    const headRow = element('div', '', 'fg-label-row');
    const label = element('label', input.label || input.key);
    headRow.append(label);
    if (canPreview) {
      const pvBtn = element('button', '', 'btn xs soft fg-preview-btn');
      pvBtn.type = 'button';
      pvBtn.title = '打开只读预览，查看文件内容或从仓内直接挑选素材文件';
      if (global.CFIcons?.el) pvBtn.append(global.CFIcons.el('eye', { size: 12 }));
      pvBtn.append(element('span', curVal.toLowerCase() === 'auto' ? '查看库存 / 选文件' : '查看文件内容'));
      pvBtn.addEventListener('click', () => onPreviewInput({ card, input, control }));
      headRow.append(pvBtn);
    }

    const control = document.createElement(input.choices.length ? 'select' : (isLong ? 'textarea' : 'input'));
    if (!input.choices.length && !isLong) control.type = 'text';
    control.className = 'ctrl';
    control.id = `${idPrefix}-${index}`;
    control.dataset.testid = `${idPrefix}-${input.key}`;
    label.htmlFor = control.id;

    if (input.choices.length) {
      for (const choice of input.choices) {
        const option = element('option', humanChoiceLabel(card, input.key, choice));
        option.value = choice;
        control.append(option);
      }
    }
    control.value = curVal;

    const handleEdit = () => {
      const tooLong = [...control.value].length > input.max_chars;
      control.setCustomValidity(tooLong ? `最多输入 ${input.max_chars} 个字符` : '');
      if (onChangeCb) onChangeCb();
    };
    control.addEventListener('input', handleEdit);
    if (input.choices.length) control.addEventListener('change', handleEdit);
    group.append(headRow);
    if (meta?.description) {
      group.append(element('div', meta.description, 'fg-desc-hint'));
    }
    group.append(control);

    if (enhanced && input.choices.length && input.choices.length <= 4) {
      const pillsWrap = element('div', '', 'seg-pills');
      const btns = [];
      input.choices.forEach((ch) => {
        const b = element('button', shortChoiceLabel(card, input.key, ch), `seg-pill${control.value === ch ? ' active' : ''}`);
        b.type = 'button';
        b.title = humanChoiceLabel(card, input.key, ch);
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
   * 100% 由卡带公开视图（manifest view.inputs + slots.json input_meta）动态生成全人话开放表单；
   * 超过 4 项时自动将次要项收纳进折叠区，凡涉及 JSON/MD/素材文件参数自动附带「查看文件内容」按钮。
   */
  function buildInputControls(card, container, idPrefix, initialValues = {}, onChangeCb = null, enhanced = false, opts = {}) {
    container.replaceChildren();
    const list = card?.inputs || [];
    const pairs = [];
    const onPreviewInput = opts?.onPreviewInput || null;
    const primaryCount = enhanced && list.length > 4 ? 4 : list.length;

    for (let i = 0; i < primaryCount; i++) {
      const { group, pair } = buildSingleFieldGroup(card, list[i], i, idPrefix, initialValues, onChangeCb, enhanced, onPreviewInput);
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
        const { group, pair } = buildSingleFieldGroup(card, list[i], i, idPrefix, initialValues, onChangeCb, enhanced, onPreviewInput);
        body.append(group);
        pairs.push(pair);
      }
      fold.append(body);
      container.append(fold);
    }

    return pairs;
  }

  function renderPresetBar(box, { card, activePresetId, onPickPreset }) {
    if (!box) return;
    const presets = Array.isArray(card?.presets) ? card.presets : [];
    if (!presets.length) {
      box.classList.add('hidden');
      box.replaceChildren();
      return;
    }
    box.classList.remove('hidden');
    box.replaceChildren();
    const label = element('span', '', 'preset-strip-label');
    if (global.CFIcons?.el) label.append(global.CFIcons.el('layers', { size: 13 }));
    label.append(element('span', '场景预设'));
    box.append(label);
    const pills = element('div', '', 'preset-strip-pills');
    for (const p of presets) {
      const isAct = p.id === activePresetId;
      const btn = element('button', '', `preset-pill${isAct ? ' active' : ''}`);
      btn.type = 'button';
      const stopNote = p.stop_after ? `（提示：该预设的「止步于 ${p.stop_after}」仅在设计台单步试跑生效，运行台将执行完整流程）` : '';
      btn.title = `${p.description || p.purpose || p.name}${stopNote}`;
      btn.append(element('strong', p.name || p.id));
      if (p.stop_after) {
        btn.append(element('span', '运行台跑全流程', 'preset-pill-badge'));
      } else if (p.badge) {
        btn.append(element('span', p.badge, 'preset-pill-badge'));
      }
      btn.addEventListener('click', () => onPickPreset?.(p));
      pills.append(btn);
    }
    box.append(pills);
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

  const exportsObj = {
    isFilePathValue,
    isPreviewableInput,
    makeCopyButton,
    buildInputControls,
    renderPresetBar,
    renderSteps
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFRuntimeSingleImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
