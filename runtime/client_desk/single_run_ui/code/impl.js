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

  function renderVaultStrip(box, { card, vaults, onOpenVault, heading = '下挂原料与文档仓（点击直读，绝不盲盒）' }) {
    if (!box) return;
    const list = Array.isArray(vaults) && vaults.length ? vaults : (Array.isArray(card?.attached_vaults) ? card.attached_vaults : []);
    if (!list.length) {
      box.classList.add('hidden');
      box.replaceChildren();
      return;
    }
    box.classList.remove('hidden');
    box.replaceChildren();
    if (heading) {
      const h = element('div', '', 'ops-vs-head');
      const left = element('span', '', 'ops-vs-title');
      if (global.CFIcons?.el) left.append(global.CFIcons.el('folder-open', { size: 13 }));
      left.append(element('span', heading));
      h.append(left, element('span', `${list.length} 个仓 · 只读安全预览`, 'muted small-note'));
      box.append(h);
    }
    const grid = element('div', '', 'ops-vaults-row');
    for (const v of list) {
      const kind = v.kind || 'docs_vault';
      const iconName = kind === 'datastore' ? 'database' : (kind === 'media_vault' ? 'layers' : 'book-open');
      const kindLabel = kind === 'datastore' ? '数据原料库' : (kind === 'media_vault' ? '共享素材仓' : (kind === 'workbench' ? '独立工作台' : '规则/文档仓'));
      const btn = element('button', '', `ops-vault-card is-${kind}`);
      btn.type = 'button';
      const top = element('div', '', 'ovc-top');
      const nameWrap = element('span', '', 'ovc-name');
      if (global.CFIcons?.el) nameWrap.append(global.CFIcons.el(iconName, { size: 14 }));
      nameWrap.append(element('strong', v.title || v.id));
      const countTxt = (typeof v.item_count === 'number' && (v.item_count > 0 || kind !== 'workbench'))
        ? `${v.item_count} ${kind === 'datastore' ? '条' : '项'}`
        : kindLabel;
      const badgeCls = kind === 'datastore' && v.item_count > 0 ? 'mini-badge green' : 'mini-badge muted';
      top.append(nameWrap, element('span', countTxt, badgeCls));
      btn.append(top);
      if (v.subtitle) btn.append(element('div', v.subtitle, 'ovc-sub'));
      const foot = element('div', '', 'ovc-foot');
      foot.append(element('span', kindLabel, 'ovc-kind'), element('span', '查看仓内内容 →', 'ovc-cta'));
      btn.append(foot);
      btn.addEventListener('click', () => onOpenVault?.(v, card));
      grid.append(btn);
    }
    box.append(grid);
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
      const valStr = shortChoiceLabel(card, k, v);
      chip.append(b, document.createTextNode(valStr.length > 28 ? `${valStr.slice(0, 28)}…` : valStr));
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

  /**
   * 通用流程拓扑与虚线松管外挂仓视图（100% 由卡带公开结构与 slots.json.attached_vaults 驱动，零业务写死）。
   */
  function renderFlowTopology(box, { flow, onOpenVault }) {
    if (!box) return;
    const steps = Array.isArray(flow?.steps) ? flow.steps : [];
    const vaults = Array.isArray(flow?.attached_vaults) ? flow.attached_vaults : [];
    if (!steps.length && !vaults.length) {
      box.classList.add('hidden');
      box.replaceChildren();
      return;
    }
    box.classList.remove('hidden');
    box.replaceChildren();

    const head = element('div', '', 'flow-map-head');
    head.append(element('h3', '卡带主流程与松管外挂仓'));
    const legend = element('div', '', 'flow-legend');
    const l1 = element('span', '', 'flow-legend-item');
    l1.append(element('span', '', 'legend-line-solid'), document.createTextNode(`实线 · 强管控执行步骤 (${steps.length})`));
    legend.append(l1);
    if (vaults.length) {
      const l2 = element('span', '', 'flow-legend-item');
      l2.append(element('span', '', 'legend-line-dashed'), document.createTextNode(`虚线 · 无生命周期松管仓 (${vaults.length})`));
      legend.append(l2);
    }
    head.append(legend);
    box.append(head);

    const buildVaultCard = (v) => {
      const isDs = v.kind === 'datastore';
      const card = element('button', '', `vault-node-card${isDs ? ' is-datastore' : ''}`);
      card.type = 'button';
      card.dataset.testid = `vault-node-${v.id}`;
      const top = element('div', '', 'vault-node-top');
      top.append(
        element('span', `${isDs ? '🗂 ' : '✦ '}${v.title || v.id}`, 'vault-node-title'),
        element('span', v.lifecycle === 'stateless' ? '无生命周期 · 松管' : '松管挂件', 'vault-loose-pill')
      );
      card.append(top);
      if (v.description) {
        card.append(element('div', v.description, 'vault-node-desc'));
      }
      const foot = element('div', '', 'vault-node-foot');
      let statText = isDs ? '只读共享数据仓' : '独立工作台 · 实时验收';
      if (!isDs && v.state_summary) {
        const app = Number(v.state_summary.approved || 0);
        const twk = Number(v.state_summary.needs_tweak || 0);
        const trk = Number(v.state_summary.total_tracked || 0);
        if (trk > 0) {
          statText = `已验收 ${app} 项${twk > 0 ? ` · 待调优 ${twk}` : ''}`;
        }
      }
      foot.append(
        element('span', statText, 'vault-stat-pill'),
        element('span', isDs ? '打开数据面板 ↗' : '打开实时工作台 ↗', 'vault-cta-link')
      );
      card.append(foot);
      card.addEventListener('click', () => {
        if (onOpenVault) onOpenVault(v);
      });
      return card;
    };

    const byStep = new Map();
    const orphans = [];
    const stepIdSet = new Set(steps.map((s) => s.id));
    for (const v of vaults) {
      if (v.attached_to_step && stepIdSet.has(v.attached_to_step)) {
        if (!byStep.has(v.attached_to_step)) byStep.set(v.attached_to_step, []);
        byStep.get(v.attached_to_step).push(v);
      } else {
        orphans.push(v);
      }
    }

    if (steps.length) {
      const backbone = element('div', '', 'flow-backbone');
      steps.forEach((st, idx) => {
        if (idx > 0) {
          const arrow = element('div', '', 'flow-solid-arrow');
          arrow.setAttribute('aria-hidden', 'true');
          backbone.append(arrow);
        }
        const col = element('div', '', 'flow-step-col');
        const node = element('div', '', 'flow-step-node');
        const top = element('div', '', 'flow-step-top');
        const idWrap = element('span', '', 'flow-step-id');
        idWrap.append(
          element('span', String(st.index || idx + 1).padStart(2, '0'), 'flow-step-idx'),
          document.createTextNode(st.id || '')
        );
        const freedom = st.freedom || 'locked';
        const fCls = freedom === 'vibe' ? 'accent' : freedom === 'slot' ? 'green' : 'muted';
        top.append(idWrap, element('span', freedom, `mini-badge ${fCls}`));
        node.append(top);
        if (st.description) {
          node.append(element('div', st.description, 'flow-step-desc'));
        }
        col.append(node);

        const attached = byStep.get(st.id) || [];
        if (attached.length) {
          const branch = element('div', '', 'flow-vault-branch');
          const stem = element('div', '', 'flow-dashed-stem');
          stem.setAttribute('aria-hidden', 'true');
          const stack = element('div', '', 'flow-vault-stack');
          attached.forEach((v) => stack.append(buildVaultCard(v)));
          branch.append(stem, stack);
          col.append(branch);
        }
        backbone.append(col);
      });
      box.append(backbone);
    }

    if (orphans.length) {
      const row = element('div', '', 'flow-orphan-vaults');
      orphans.forEach((v) => row.append(buildVaultCard(v)));
      box.append(row);
    }
  }

  const exportsObj = {
    isFilePathValue,
    isPreviewableInput,
    makeCopyButton,
    humanChoiceLabel,
    shortChoiceLabel,
    buildInputControls,
    renderPresetBar,
    renderVaultStrip,
    renderLastRunGuide,
    renderParamResultMap,
    renderLivePreview,
    renderCartShelf,
    renderRunShelf,
    renderSteps,
    renderOutputs,
    renderActivityFeed,
    renderHelperChat,
    renderFlowTopology
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFRuntimeSingleImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
