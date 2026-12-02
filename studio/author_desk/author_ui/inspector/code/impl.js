/* C3b2 双渠道节点检查器 · 纯内部实现（100% 由 card.json + slots.json + X-Ray 动态驱动，零业务硬编码） */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function rgb(arr) {
    return Array.isArray(arr) && arr.length === 3 ? `rgb(${arr[0]},${arr[1]},${arr[2]})` : '#777';
  }

  function copyText(text, btn) {
    const done = () => {
      if (!btn) return;
      const old = btn.textContent;
      btn.textContent = '✓ 已复制';
      setTimeout(() => { btn.textContent = old; }, 1400);
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(done).catch(() => {});
    }
  }

  function makePickAttrs(node, { type, label, value, step, hint, json }) {
    if (type) node.dataset.pickType = type;
    if (label) node.dataset.pickLabel = label;
    if (value !== undefined) node.dataset.pickValue = String(value);
    if (step) node.dataset.pickStep = step;
    if (hint) node.dataset.pickHint = hint;
    if (json !== undefined) node.dataset.pickJson = typeof json === 'string' ? json : JSON.stringify(json);
  }

  function createAccordion(title, countText, openDefault) {
    const details = el('details', '', 'acc-card');
    details.open = Boolean(openDefault);
    const sum = el('summary');
    const left = el('span', '', 'acc-left');
    left.append(el('span', '▸', 'acc-caret'), el('span', title));
    if (countText) left.append(el('span', countText, 'acc-cnt'));
    sum.append(left);
    const body = el('div', '', 'acc-body');
    details.append(sum, body);
    return { details, body };
  }

  function renderSlotSwatches(content, rgbKeys) {
    if (!content || !Array.isArray(rgbKeys) || !rgbKeys.length) return null;
    const row = el('div', '', 'swatch-row');
    rgbKeys.slice(0, 8).forEach((k) => {
      const c = content[k];
      if (!Array.isArray(c) || c.length !== 3) return;
      const chip = el('span', '', 'swatch-chip');
      const dot = el('i', '', 'swatch-dot');
      dot.style.background = rgb(c);
      chip.append(dot, document.createTextNode(k));
      row.append(chip);
    });
    return row.childElementCount ? row : null;
  }

  /**
   * 通用有界插槽卡片渲染：
   * - 若插槽声明了 rgb_keys 且条目有色板字段 -> 自动渲染可视化配色卡片网格 + 一键切换对应 input_key 默认值；
   * - 否则 -> 渲染通用插槽条目切换器 + JSON 契约预览。
   * 绝不写死任何具体业务名称。
   */
  function renderGenericSlotSection(container, slot, draftState, stepId, cb) {
    const items = Array.isArray(slot.items) ? slot.items : [];
    const hasVisualPalette = Array.isArray(slot.rgb_keys) && slot.rgb_keys.length > 0 && items.some((it) => {
      const c = it.content || {};
      return Array.isArray(c.bg_top) && Array.isArray(c.bg_bottom);
    });

    const acc = createAccordion(`有界插槽 · ${slot.title}`, `${items.length} 项`, true);
    if (slot.description) acc.body.append(el('p', slot.description, 'opt-help'));

    const linkedInput = slot.input_key
      ? (draftState.view_inputs || []).find((v) => v.key === slot.input_key)
      : null;

    if (hasVisualPalette) {
      const activeId = linkedInput?.default || items[0]?.id;
      const grid = el('div', '', 'skin-grid');
      items.forEach((item) => {
        const c = item.content || {};
        const isAct = item.id === activeId;
        const btn = el('button', '', `skin-card${isAct ? ' active' : ''}`);
        btn.type = 'button';
        makePickAttrs(btn, {
          type: `插槽 · ${slot.id}`,
          label: item.display_name || item.id,
          value: isAct ? '当前默认' : item.id,
          step: stepId,
          hint: item.path || slot.dir || '',
          json: c
        });

        const poster = el('div', '', 'skin-poster');
        poster.style.background = `linear-gradient(155deg, ${rgb(c.bg_top)}, ${rgb(c.bg_bottom)})`;
        const pill = el('span', c.badge_text || item.id.slice(0, 10), 'skin-pill');
        pill.style.background = rgb(c.accent || [87, 82, 206]);
        const mini = el('div', item.display_name || item.id, 'skin-mini');
        mini.style.background = rgb(c.card_bg || [255, 255, 255]);
        mini.style.borderColor = rgb(c.card_border || [210, 210, 220]);
        mini.style.color = rgb(c.text_primary || [36, 37, 45]);
        poster.append(pill, mini);

        const metaRow = el('div', '', 'skin-meta');
        metaRow.append(el('span', item.display_name || item.id), el('span', isAct ? '✓ 默认' : '选用', isAct ? 'skin-act-tag' : 'muted'));
        btn.append(poster, metaRow);
        btn.addEventListener('click', () => {
          if (slot.input_key) cb.onUpdateInputDefault(slot.input_key, item.id);
        });
        grid.append(btn);
      });
      acc.body.append(grid);
    }

    // 所有插槽均支持通用 JSON 样例浏览与 RGB 色块核查
    if (items.length) {
      const chipBar = el('div', '', 'chip-row');
      const previewHost = el('div', '', 'recipe-fields-stack');
      const showItem = (item, activeBtn) => {
        for (const b of chipBar.querySelectorAll('button')) b.classList.remove('active');
        if (activeBtn) activeBtn.classList.add('active');
        previewHost.replaceChildren();
        const sw = renderSlotSwatches(item.content, slot.rgb_keys);
        if (sw) previewHost.append(sw);
        const det = el('details', '', 'raw-json');
        det.open = !hasVisualPalette;
        det.append(
          el('summary', `样例文件：${item.path || item.id}（查看 JSON 契约）`),
          el('pre', JSON.stringify(item.content, null, 2))
        );
        previewHost.append(det);
      };
      items.forEach((item, idx) => {
        const b = el('button', item.id, `mini-chip${idx === 0 ? ' active' : ''}`);
        b.type = 'button';
        b.addEventListener('click', () => showItem(item, b));
        chipBar.append(b);
      });
      showItem(items[0], chipBar.firstElementChild);
      acc.body.append(chipBar, previewHost);
    }

    if (slot.vibe_guidance) {
      acc.body.append(el('div', `扩展指引：${slot.vibe_guidance}`, 'xray-guidance'));
    }
    container.append(acc.details);
  }

  /**
   * 通用 AI 现场生成口（freedom === 'vibe'）契约卡片：
   * 100% 读取当前卡带 slots.json 声明的 output_contract 与 vibe_guidance，绝不硬编码任何特定业务！
   */
  function renderVibeContractSection(container, step, stepXray, draftState, cb) {
    const acc = createAccordion('AI 现场生成口 · 契约与边界', 'vibe', true);
    makePickAttrs(acc.details, {
      type: 'AI 现场生成口',
      label: stepXray.label || step.id,
      value: 'vibe',
      step: step.id,
      hint: stepXray.vibe_guidance || stepXray.summary || '',
      json: { step_id: step.id, output_contract: stepXray.output_contract || null, vibe_guidance: stepXray.vibe_guidance || '' }
    });

    if (stepXray.vibe_guidance) {
      const quote = el('div', '', 'editorial-quote');
      quote.append(el('small', '本步骤自由度边界指引（来自 slots.json）'), el('p', stepXray.vibe_guidance));
      acc.body.append(quote);
    }

    if (stepXray.output_contract) {
      const keys = stepXray.output_contract.required_top_keys || [];
      if (keys.length) {
        const kWrap = el('div', '', 'rf-block');
        kWrap.append(el('strong', '运行期强校验必填字段', 'rf-sub-lbl'));
        const row = el('div', '', 'chip-row');
        keys.forEach((k) => row.append(el('span', k, 'mini-chip')));
        kWrap.append(row);
        acc.body.append(kWrap);
      }
      const det = el('details', '', 'raw-json');
      det.append(
        el('summary', '查看完整输出契约声明（output_contract）'),
        el('pre', JSON.stringify(stepXray.output_contract, null, 2))
      );
      acc.body.append(det);
    }

    // 通用作者补充约束（存入草稿 steward_note 或步骤备注）
    const noteBlk = el('div', '', 'field');
    noteBlk.append(el('label', '给运行期 AI 的补充业务要求（写入交付包，不扩大权限）'));
    const ta = document.createElement('textarea');
    ta.className = 'ctrl';
    ta.rows = 3;
    ta.value = draftState.steward_note || '';
    ta.placeholder = '例如：强调某项风格要求或输出注意事项…';
    ta.addEventListener('change', () => cb.onUpdateDraftMeta({ stewardNote: ta.value }));
    noteBlk.append(ta);
    acc.body.append(noteBlk);

    const probeBtn = el('button', '▶ 用当前契约试跑本步探针', 'btn primary');
    probeBtn.type = 'button';
    probeBtn.addEventListener('click', () => cb.onTestSelectedStep());
    acc.body.append(probeBtn);

    container.append(acc.details);
  }

  function renderGateChannel(container, state, cb) {
    const { draftState, selectedStep, stepMeta } = state;
    const gate = draftState.gates?.[selectedStep.id];
    if (!gate) {
      container.append(el('p', '该步骤暂未初始化运行期干预口。', 'opt-help'));
      return;
    }
    const title = stepMeta?.[selectedStep.id]?.title || selectedStep.id;

    const toggleCard = el('div', '', `gate-toggle-card${gate.enabled ? ' on' : ''}`);
    makePickAttrs(toggleCard, {
      type: '运行期干预口',
      label: `${title} · ${gate.label}`,
      value: gate.enabled ? '已开启' : '全自动直通',
      step: selectedStep.id,
      hint: '决定交付后运行到此步结束时是否暂停让使用者受控介入。',
      json: gate
    });
    const txt = el('div');
    txt.append(
      el('strong', gate.enabled ? `✋ 已开启：${gate.label}` : '⚡ 当前全自动直通（不打断使用者）'),
      el('p', gate.enabled
        ? `交付后，使用者跑完「${title}」将暂停并获得下方勾选的有界介入权限。`
        : '交付后，本步完成即直接流向下游；点击此处可为使用者留一个受控确认口。')
    );
    const sw = el('button', gate.enabled ? '已开启' : '未开启', `opt-switch-btn ${gate.enabled ? 'pub' : 'fix'}`);
    sw.type = 'button';
    toggleCard.append(txt, sw);
    toggleCard.addEventListener('click', () => cb.onToggleGate(selectedStep.id));
    container.append(toggleCard);

    const permSec = el('div', '', 'recipe-fields-stack');
    const permHdr = el('div', '', 'gate-sec-lbl');
    permHdr.append(document.createTextNode('运行期允许使用者做的动作'), el('span', '严格有界，不破坏卡带契约'));
    permSec.append(permHdr);

    (gate.perms || []).forEach((p, idx) => {
      const row = el('label', '', 'perm-row');
      const info = el('div');
      info.append(el('strong', p.label), el('small', p.desc));
      const chk = document.createElement('input');
      chk.type = 'checkbox';
      chk.checked = Boolean(p.on);
      chk.disabled = !gate.enabled;
      chk.addEventListener('change', () => cb.onToggleGatePerm(selectedStep.id, idx, chk.checked));
      row.append(info, chk);
      permSec.append(row);
    });
    container.append(permSec);

    const toBlk = el('div', '', 'field');
    toBlk.append(el('label', '使用者未操作时的兜底策略'));
    const toSel = document.createElement('select');
    toSel.className = 'ctrl';
    toSel.disabled = !gate.enabled;
    ['10 分钟无操作自动继续', '一直等待使用者确认后再继续', '超时中止本次运行并留证', '自动流转（不停顿）'].forEach((val) => {
      const o = el('option', val); o.value = val; toSel.append(o);
    });
    if (![...toSel.options].some((o) => o.value === gate.timeoutPolicy)) {
      const extra = el('option', gate.timeoutPolicy); extra.value = gate.timeoutPolicy; toSel.append(extra);
    }
    toSel.value = gate.timeoutPolicy;
    toSel.addEventListener('change', () => cb.onChangeGateTimeout(selectedStep.id, toSel.value));
    toBlk.append(toSel);
    container.append(toBlk);

    const mirrorBtn = el('button', '👁 预览交付后的运行台真实界面', 'btn primary');
    mirrorBtn.type = 'button';
    mirrorBtn.addEventListener('click', () => cb.openModal('runtime-mirror'));
    container.append(mirrorBtn);

    const contract = {
      step_id: selectedStep.id,
      intervention_gate: {
        enabled: gate.enabled,
        label: gate.label,
        allowed_actions: (gate.perms || []).filter((p) => p.on).map((p) => p.key),
        timeout_policy: gate.timeoutPolicy
      }
    };
    const jsonDet = el('details', '', 'raw-json');
    jsonDet.open = true;
    jsonDet.append(el('summary', '契约声明预览（intervention_gate）'), el('pre', JSON.stringify(contract, null, 2)));
    container.append(jsonDet);
  }

  function renderRightRail(container, state, cb) {
    container.replaceChildren();
    const { draftState, selectedStep, xray, stepMeta, optionsByStep, rightTab, focusOptionKey } = state;
    if (!draftState || !selectedStep) {
      container.append(el('div', '点击画布上的任意步骤节点，在此查看契约边界、插槽与运行期干预口。', 'muted-empty'));
      return;
    }

    if (rightTab === 'gate') {
      renderGateChannel(container, state, cb);
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const freedom = meta.freedom || stepXray?.freedom || 'locked';
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];

    // 1. 关联到该步骤的可配选项（开放 / 锁死）
    if (stepOpts.length) {
      const acc = createAccordion('给使用者的可配选项', `${stepOpts.filter((o) => o.public).length}/${stepOpts.length} 开放`, true);
      stepOpts.forEach((inp) => {
        const card = el('div', '', `opt-card${focusOptionKey === inp.key ? ' is-focus' : ''}`);
        makePickAttrs(card, {
          type: '可配选项',
          label: inp.label || inp.key,
          value: `${inp.default} (${inp.public ? '开放' : '锁死'})`,
          step: selectedStep.id,
          hint: `运行台参数 ${inp.key}`,
          json: inp
        });
        const top = el('div', '', 'opt-top');
        top.append(el('strong', inp.label || inp.key));
        const sw = el('button', inp.public ? '开放给使用者' : '作者锁死', `opt-switch-btn ${inp.public ? 'pub' : 'fix'}`);
        sw.type = 'button';
        sw.addEventListener('click', () => cb.onToggleInputPublic(inp.key, selectedStep.id));
        top.append(sw);
        card.append(top);

        let ctrl;
        if (Array.isArray(inp.choices) && inp.choices.length) {
          ctrl = document.createElement('select');
          ctrl.className = 'ctrl';
          inp.choices.forEach((ch) => { const o = el('option', String(ch)); o.value = String(ch); ctrl.append(o); });
          ctrl.value = String(inp.default ?? inp.choices[0]);
          ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
        } else {
          ctrl = document.createElement('input');
          ctrl.type = 'text';
          ctrl.className = 'ctrl';
          ctrl.value = String(inp.default ?? '');
          ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
        }
        card.append(ctrl, el('p', `参数键：${inp.key} · ${inp.public ? '运行台可见并可修改' : '交付后隐藏并固定此默认值'}`, 'opt-help'));
        acc.body.append(card);
      });
      container.append(acc.details);
    }

    // 2. 该步骤关联的真实有界插槽（100% 通用，零业务硬编码）
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    linkedSlots.forEach((slot) => renderGenericSlotSection(container, slot, draftState, selectedStep.id, cb));

    // 3. 若该步骤为 AI 现场生成口（freedom === 'vibe'），渲染其真实输出契约与边界指引
    if (freedom === 'vibe' && stepXray) {
      renderVibeContractSection(container, selectedStep, stepXray, draftState, cb);
    }

    // 4. 内部源码透视（X-Ray）与步骤结构直编
    const structAcc = createAccordion(
      '内部透视（X-Ray）与步骤结构',
      selectedStep.tool,
      !stepOpts.length && !linkedSlots.length && freedom !== 'vibe'
    );
    if (stepXray) {
      const infoCard = el('div', '', 'xray-mini-box');
      infoCard.append(
        el('div', stepXray.summary || '', 'xray-summary'),
        el('div', `边界指引：${stepXray.vibe_guidance || '遵循卡带契约边界'}`, 'xray-guidance')
      );
      if (stepXray.source?.snippet) {
        const src = stepXray.source;
        const srcDet = el('details', '', 'raw-json');
        srcDet.append(
          el('summary', `查看源码：${src.file} · L${src.start_line}-L${src.end_line} (${src.symbol})`),
          el('pre', src.snippet)
        );
        infoCard.append(srcDet);
      }
      structAcc.body.append(infoCard);
    }

    const steps = draftState.card.steps || [];
    const idx = steps.indexOf(selectedStep);
    const toolAliases = Object.keys(draftState.card.tools || {});

    const editGrid = el('div', '', 'recipe-fields-stack');
    const fId = el('div', '', 'field');
    fId.append(el('label', '步骤 ID（英文标识）'));
    const idIn = document.createElement('input');
    idIn.className = 'ctrl';
    idIn.value = selectedStep.id;
    idIn.addEventListener('change', () => cb.onRenameStep(selectedStep, idIn.value.trim()));
    fId.append(idIn);

    const fTool = el('div', '', 'field');
    fTool.append(el('label', '绑定工具'));
    const toolSel = document.createElement('select');
    toolSel.className = 'ctrl';
    toolAliases.forEach((alias) => {
      const t = draftState.card.tools[alias];
      const o = el('option', `${alias} (${t.role} / ${t.name})`);
      o.value = alias;
      toolSel.append(o);
    });
    toolSel.value = selectedStep.tool;
    toolSel.addEventListener('change', () => cb.onChangeTool(selectedStep, toolSel.value));
    fTool.append(toolSel);

    const fDep = el('div', '', 'field');
    fDep.append(el('label', '上游依赖步骤'));
    const depSel = document.createElement('select');
    depSel.className = 'ctrl';
    const noneOpt = el('option', '无上游步骤依赖'); noneOpt.value = ''; depSel.append(noneOpt);
    steps.forEach((other) => {
      if (other === selectedStep) return;
      const o = el('option', `依赖：${other.id}`); o.value = other.id; depSel.append(o);
    });
    depSel.value = Object.values(selectedStep.args || {}).find((v) => v && Object.hasOwn(v, 'step'))?.step || '';
    depSel.addEventListener('change', () => cb.onChangeDep(selectedStep, depSel.value));
    fDep.append(depSel);

    const actRow = el('div', '', 'studio-footer-sub');
    const addStepBtn = el('button', '+ 新增下游步骤', 'btn sm soft');
    addStepBtn.type = 'button';
    addStepBtn.addEventListener('click', () => cb.onAddDownstreamStep());
    const delBtn = el('button', '删除当前步骤', 'btn sm danger-soft');
    delBtn.type = 'button';
    delBtn.disabled = steps.length <= 1;
    delBtn.addEventListener('click', () => cb.onDeleteStep(idx));
    actRow.append(addStepBtn, delBtn);

    const copyBriefBtn = el('button', '📋 复制发给外部 AI 的微调指引（含源码行号）', 'btn sm soft');
    copyBriefBtn.type = 'button';
    copyBriefBtn.addEventListener('click', () => {
      const brief = cb.onBuildAiBrief(draftState.card, selectedStep, stepXray, linkedSlots, '');
      copyText(brief, copyBriefBtn);
    });

    editGrid.append(fId, fTool, fDep, actRow, copyBriefBtn);
    structAcc.body.append(editGrid);
    container.append(structAcc.details);
  }

  const exportsObj = { renderRightRail };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
