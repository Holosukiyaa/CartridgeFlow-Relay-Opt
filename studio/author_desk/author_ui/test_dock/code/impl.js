/* C3b3 单步试跑与契约台 · 纯内部实现（无 IPC、无跨房引用、零业务写死假数据） */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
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

  /**
   * 完全基于当前真实卡带的步骤定义、公开/锁定入参、X-Ray 契约、关联插槽实盘内容及 C1 校验结果构造单步试跑快照。
   * 绝不硬编码任何特定业务（如新闻/报价）假数据。
   */
  function buildContractProbeRun({ draftState, step, xray, validation, timeStr }) {
    const stepXray = xray?.steps?.[step.id] || {};
    const toolDef = draftState.card?.tools?.[step.tool] || { role: '?', name: step.tool };
    const viewInputs = draftState.view_inputs || [];
    const argsEntries = Object.entries(step.args || {});

    const inputs = [];
    for (const [argName, ref] of argsEntries) {
      if (ref && Object.hasOwn(ref, 'input')) {
        const inp = viewInputs.find((v) => v.key === ref.input);
        inputs.push({
          label: `${inp?.label || ref.input}: ${inp?.default ?? ''}`,
          filterKey: `input:${ref.input}`
        });
      } else if (ref && Object.hasOwn(ref, 'step')) {
        inputs.push({ label: `上游 ${ref.step}`, filterKey: `step:${ref.step}` });
      } else if (ref && Object.hasOwn(ref, 'literal')) {
        inputs.push({ label: `${argName}=${JSON.stringify(ref.literal)}`, filterKey: `lit:${argName}` });
      }
    }
    if (!inputs.length) inputs.push({ label: '无显式入参' });

    const c1Ok = validation ? validation.valid === true : null;
    const c1Tag = c1Ok === true ? 'C1 校验通过' : c1Ok === false ? `C1 拦截: ${validation.error?.code || 'invalid'}` : '待校验';

    const items = [];
    // 1. 工具调用与入参契约快照
    items.push({
      title: `工具绑定与入参契约 · ${toolDef.role} / ${toolDef.name}`,
      sourceKey: inputs[0]?.filterKey || '',
      provenance: `${stepXray.freedom || 'locked'} · ${c1Tag}`,
      meta: `${timeStr} · 步骤 ID: ${step.id} · 入参 ${argsEntries.length} 项`,
      snippet: stepXray.summary || `本步将通过授权角色 ${toolDef.role} 调用工具 ${toolDef.name}。`,
      fullText: [
        `步骤 ID：${step.id}`,
        `授权工具：${toolDef.role} / ${toolDef.name}（别名 ${step.tool}）`,
        `自由度边界：${stepXray.label || stepXray.freedom || 'locked'}`,
        `微调指引：${stepXray.vibe_guidance || '无'}`,
        `C1 契约校验：${c1Tag}${validation?.digest ? `\n卡带指纹：${validation.digest}` : ''}`,
        `\n解析后的入参映射：\n${JSON.stringify(step.args || {}, null, 2)}`
      ].join('\n'),
      tags: [step.tool, stepXray.freedom || 'locked', c1Tag],
      raw: { step, tool: toolDef, xray: stepXray, validation }
    });

    // 2. 关联有界插槽实盘快照（若有）
    const linkedIds = stepXray.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedIds.includes(s.id));
    linkedSlots.forEach((slot) => {
      const slotItems = Array.isArray(slot.items) ? slot.items : [];
      items.push({
        title: `有界插槽实盘：${slot.title}（${slotItems.length} 项）`,
        sourceKey: slot.input_key ? `input:${slot.input_key}` : '',
        provenance: `slot · ${slot.id}`,
        meta: `${timeStr} · 路径：${slot.dir || slot.file || '-'}`,
        snippet: slot.description || `包含条目：${slotItems.map((i) => i.display_name || i.id).join('、')}`,
        fullText: JSON.stringify(slotItems.map((i) => ({ id: i.id, name: i.display_name, path: i.path, content: i.content })), null, 2),
        tags: [slot.id, `${slotItems.length} 个实盘项`],
        raw: slot
      });
    });

    // 3. 若步骤声明了 output_contract（如 vibe 编剧/生成口），展示输出契约校验规范
    if (stepXray.output_contract) {
      items.push({
        title: `AI 现场生成输出契约（output_contract）`,
        sourceKey: '',
        provenance: 'vibe · 强结构约束',
        meta: `${timeStr} · 运行期由引擎按此契约校验 AI 产出`,
        snippet: `必填顶层字段：${(stepXray.output_contract.required_top_keys || []).join('、') || '见原始 JSON'}`,
        fullText: JSON.stringify(stepXray.output_contract, null, 2),
        tags: ['output_contract', 'vibe'],
        raw: stepXray.output_contract
      });
    }

    return {
      time: timeStr,
      summaryTag: `${items.length} 项契约探针 · ${c1Tag}`,
      inputs,
      items
    };
  }

  function renderInlineDetailView(container, run, idx, viewMode, stepId, cb, opts = {}) {
    const item = run.items[idx];
    const view = el('div', '', 'inline-detail-view');

    const bar = el('div', '', 'detail-toolbar');
    const left = el('div', '', 'dt-left');
    if (!opts.hideBack) {
      const backBtn = el('button', '← 返回列表', 'btn sm soft');
      backBtn.type = 'button';
      backBtn.addEventListener('click', () => cb.onCloseTestDetail());
      left.append(backBtn);
    }
    const pager = el('div', '', 'dt-nav-pager');
    const prevBtn = el('button', '‹');
    prevBtn.type = 'button';
    prevBtn.disabled = idx <= 0;
    prevBtn.addEventListener('click', () => cb.onOpenTestDetail(idx - 1));
    const nextBtn = el('button', '›');
    nextBtn.type = 'button';
    nextBtn.disabled = idx >= run.items.length - 1;
    nextBtn.addEventListener('click', () => cb.onOpenTestDetail(idx + 1));
    pager.append(prevBtn, el('span', `${idx + 1} / ${run.items.length}`), nextBtn);
    left.append(pager);

    const right = el('div', '', 'dt-right');
    const seg = el('div', '', 'seg');
    const bCard = el('button', '阅读卡片', viewMode === 'card' ? 'active' : '');
    bCard.type = 'button';
    bCard.addEventListener('click', () => cb.onSetTestDetailView('card'));
    const bJson = el('button', '原始 JSON', viewMode === 'json' ? 'active' : '');
    bJson.type = 'button';
    bJson.addEventListener('click', () => cb.onSetTestDetailView('json'));
    seg.append(bCard, bJson);
    const sendAiBtn = el('button', '🎯 发给 AI', 'btn sm soft');
    sendAiBtn.type = 'button';
    sendAiBtn.addEventListener('click', () => cb.onSendItemToAi(item, stepId));
    right.append(seg, sendAiBtn);
    bar.append(left, right);

    const scroll = el('div', '', 'detail-scroll');
    if (viewMode === 'json') {
      const shell = el('div', '', 'json-shell');
      const rawStr = JSON.stringify(item.raw || item, null, 2);
      const cpBtn = el('button', '复制 JSON', 'json-copy-float');
      cpBtn.type = 'button';
      cpBtn.addEventListener('click', () => copyText(rawStr, cpBtn));
      shell.append(cpBtn, el('pre', rawStr, 'raw-json-pre'));
      scroll.append(shell);
    } else {
      const ed = el('div', '', 'editorial-detail');
      const tRow = el('div', '', 'ed-title-row');
      tRow.append(el('h4', item.title, 'ed-title'), el('span', item.provenance, 'ed-prov-pill'));
      const mLine = el('div', '', 'ed-meta-line');
      if (item.meta) mLine.append(el('span', item.meta));
      const box = el('div', item.fullText || item.snippet, 'ed-summary-box');
      ed.append(tRow, mLine, box);
      if (Array.isArray(item.tags) && item.tags.length) {
        const tWrap = el('div', '', 'ed-tags-row');
        item.tags.forEach((t) => tWrap.append(el('span', t, 'ed-tag')));
        ed.append(tWrap);
      }
      scroll.append(ed);
    }

    view.append(bar, scroll);
    container.append(view);
  }

  function renderBottomDock(els, state, cb) {
    const { headLeft, historySelect, runBtn, body } = els;
    const { selectedStep, stepMeta, stepTests, activeTestIndex, testDetailIdx, testDetailView, testSourceFilter } = state;
    if (!selectedStep) {
      headLeft.replaceChildren(el('strong', '🧪 单步试跑与契约台'));
      historySelect.classList.add('hidden');
      body.replaceChildren();
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepTitle = meta.title || selectedStep.id;
    const runs = stepTests?.[selectedStep.id] || [];
    const curRun = runs.length ? runs[Math.min(activeTestIndex || 0, runs.length - 1)] : null;

    headLeft.replaceChildren();
    headLeft.append(
      el('strong', `🧪 契约试跑台 · ${stepTitle}`),
      el('span', curRun ? `${curRun.time} · ${curRun.summaryTag}` : '尚未探针试跑', 'pill')
    );
    runBtn.textContent = '▶ 校验并试跑本步';

    if (runs.length) {
      historySelect.classList.remove('hidden');
      historySelect.replaceChildren();
      runs.forEach((r, idx) => {
        const opt = el('option', `#${runs.length - idx} · ${r.time} · ${r.summaryTag}`);
        opt.value = String(idx);
        historySelect.append(opt);
      });
      historySelect.value = String(Math.min(activeTestIndex || 0, runs.length - 1));
    } else {
      historySelect.classList.add('hidden');
    }

    body.replaceChildren();
    if (!curRun) {
      const empty = el('div', '', 'test-empty');
      const left = el('div');
      left.append(
        el('strong', `还没有「${stepTitle}」的契约试跑快照`),
        el('p', '点击右侧试跑按钮，将实时校验当前草稿（C1）并解析本步工具入参、实盘插槽与输出契约。')
      );
      const goBtn = el('button', '▶ 立即校验并试跑本步', 'btn primary');
      goBtn.type = 'button';
      goBtn.addEventListener('click', () => cb.onTestSelectedStep());
      empty.append(left, goBtn);
      body.append(empty);
      return;
    }

    if (testDetailIdx !== null && curRun.items[testDetailIdx]) {
      renderInlineDetailView(body, curRun, testDetailIdx, testDetailView || 'card', selectedStep.id, cb);
      return;
    }

    const ribbon = el('div', '', 'io-ribbon');
    ribbon.append(el('span', '本步入参', 'io-tag-lbl'));
    (curRun.inputs || []).forEach((inp) => {
      const isAct = testSourceFilter && testSourceFilter === inp.filterKey;
      const chip = el('span', inp.label, `io-chip${inp.filterKey ? ' clickable' : ''}${isAct ? ' active-filter' : ''}`);
      if (inp.filterKey) chip.addEventListener('click', () => cb.onToggleTestSourceFilter(inp.filterKey));
      ribbon.append(chip);
    });
    ribbon.append(
      el('span', '➔', 'io-arrow'),
      el('span', stepTitle, 'io-step-pill'),
      el('span', '➔', 'io-arrow'),
      el('span', `${curRun.items.length} 项快照`, 'io-out-count')
    );
    body.append(ribbon);

    const wrap = el('div', '', 'inline-results-wrap');
    curRun.items.forEach((item, idx) => {
      const dimmed = testSourceFilter && item.sourceKey && item.sourceKey !== testSourceFilter;
      const card = el('article', '', `result-card${dimmed ? ' dimmed' : ''}`);
      makePickAttrs(card, {
        type: '契约试跑项',
        label: item.title,
        value: item.provenance,
        step: selectedStep.id,
        hint: item.snippet,
        json: item.raw || item
      });
      const top = el('div', '', 'rc-top');
      top.append(el('span', item.title, 'rc-title'), el('span', item.provenance, 'rc-prov'));
      card.append(top, el('p', item.snippet, 'rc-snippet'));
      const foot = el('div', '', 'rc-foot');
      foot.append(el('span', item.meta || ''), el('span', '点击查看完整阅读卡 / JSON →', 'rc-open-hint'));
      card.append(foot);
      card.addEventListener('click', () => cb.onOpenTestDetail(idx));
      wrap.append(card);
    });
    body.append(wrap);
  }

  function renderWorkbenchModal(boxEl, state, cb, buildModalHead) {
    const { selectedStep, stepMeta, stepTests, activeTestIndex, testDetailIdx, testDetailView } = state;
    const title = stepMeta?.[selectedStep?.id]?.title || selectedStep?.id || '当前步骤';
    const runs = stepTests?.[selectedStep?.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs[curIdx] || null;

    boxEl.append(buildModalHead(`🧪 宽屏三栏契约对比 · ${title}`, `${runs.length} 次历史快照`, cb.closeModal));
    const body = el('div', '', 'modal-body no-pad');

    if (!curRun) {
      const empty = el('div', '', 'test-empty');
      empty.append(el('strong', '暂无试跑快照，先执行一次契约探针即可三栏对比。'));
      body.append(empty);
      boxEl.append(body);
      return;
    }

    const wb = el('div', '', 'modal-test-workbench');
    const rail = el('div', '', 'modal-history-rail');
    rail.append(el('div', `试跑历史 (${runs.length})`, 'th-head'));
    const thList = el('div', '', 'th-list');
    runs.forEach((r, i) => {
      const item = el('button', '', `th-item${i === curIdx ? ' active' : ''}`);
      item.type = 'button';
      const top = el('div', '', 'th-item-top');
      top.append(el('span', `#${runs.length - i}`), el('span', r.time));
      item.append(top, el('div', r.summaryTag, 'th-item-sub'));
      item.addEventListener('click', () => cb.onSelectTestRunIndex(i));
      thList.append(item);
    });
    rail.append(thList);

    const mid = el('div', '', 'inline-results-wrap');
    const selIdx = testDetailIdx !== null && curRun.items[testDetailIdx] ? testDetailIdx : 0;
    curRun.items.forEach((it, idx) => {
      const card = el('article', '', `result-card${idx === selIdx ? ' selected' : ''}`);
      const top = el('div', '', 'rc-top');
      top.append(el('span', it.title, 'rc-title'), el('span', it.provenance, 'rc-prov'));
      card.append(top, el('p', it.snippet, 'rc-snippet'));
      card.addEventListener('click', () => cb.onOpenTestDetail(idx));
      mid.append(card);
    });

    const right = el('div', '', 'modal-detail-col');
    renderInlineDetailView(right, curRun, selIdx, testDetailView || 'card', selectedStep.id, cb, { hideBack: true });

    wb.append(rail, mid, right);
    body.append(wb);
    boxEl.append(body);
  }

  function bindResizer(resizerEl, dockEl) {
    if (!resizerEl || !dockEl) return;
    let startY = null;
    let startH = 260;
    resizerEl.addEventListener('pointerdown', (ev) => {
      startY = ev.clientY;
      startH = dockEl.getBoundingClientRect().height;
      resizerEl.setPointerCapture(ev.pointerId);
    });
    resizerEl.addEventListener('pointermove', (ev) => {
      if (startY === null) return;
      const next = Math.max(150, Math.min(540, startH + (startY - ev.clientY)));
      dockEl.style.height = `${Math.round(next)}px`;
    });
    resizerEl.addEventListener('pointerup', (ev) => {
      if (startY === null) return;
      startY = null;
      try { resizerEl.releasePointerCapture(ev.pointerId); } catch {}
    });
  }

  const exportsObj = {
    buildContractProbeRun,
    renderBottomDock,
    renderWorkbenchModal,
    bindResizer
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorTestDockImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
