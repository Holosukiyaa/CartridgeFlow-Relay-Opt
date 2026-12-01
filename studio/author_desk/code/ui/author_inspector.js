/* C3 作者设计台 · 右侧停靠检查器渲染（节点拆解 / 草稿步骤直编 / 公开边界 / C1+C2a 校验导出） */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function describeRef(ref) {
    if (ref && Object.hasOwn(ref, 'input')) return ['表单输入', ref.input];
    if (ref && Object.hasOwn(ref, 'step')) return ['上游步骤', ref.step];
    if (ref && Object.hasOwn(ref, 'literal')) return ['固定常量', JSON.stringify(ref.literal)];
    return ['引用', JSON.stringify(ref)];
  }

  function renderNodeInspect(container, card, step) {
    container.replaceChildren();
    const toolDef = card.tools?.[step.tool] || { role: '?', name: step.tool };

    const sec1 = el('div', '', 'detail-section');
    sec1.append(el('h3', '步骤与工具绑定'));
    const dl1 = el('dl', '', 'key-values');
    [
      ['步骤 ID', step.id],
      ['授权角色', toolDef.role],
      ['工具名称', `${toolDef.name}（别名 ${step.tool}）`]
    ].forEach(([k, v]) => {
      const row = el('div');
      row.append(el('dt', k), el('dd', v));
      dl1.append(row);
    });
    sec1.append(dl1);

    const sec2 = el('div', '', 'detail-section');
    sec2.append(el('h3', '输入参数来源'));
    const dl2 = el('dl', '', 'key-values');
    const entries = Object.entries(step.args || {});
    if (!entries.length) {
      sec2.append(el('p', '该步骤无需入参。', 'muted'));
    } else {
      for (const [argName, ref] of entries) {
        const [kind, target] = describeRef(ref);
        const row = el('div');
        const dd = el('dd');
        dd.append(el('span', kind, 'kv-tag'), document.createTextNode(target));
        row.append(el('dt', argName), dd);
        dl2.append(row);
      }
      sec2.append(dl2);
    }

    const sec3 = el('div', '', 'detail-section');
    sec3.append(el('h3', '流向下游与最终输出'));
    const relatedOutputs = Object.entries(card.outputs || {}).filter(([, spec]) => spec?.from?.step === step.id);
    const downstream = (card.steps || []).filter((s) => Object.values(s.args || {}).some((v) => v?.step === step.id)).map((s) => s.id);
    const dl3 = el('dl', '', 'key-values');
    const rOut = el('div');
    rOut.append(el('dt', '卡带输出'), el('dd', relatedOutputs.length ? relatedOutputs.map(([k, s]) => `outputs.${k} (${s.type || 'any'})`).join('、') : '非终态输出'));
    const rDown = el('div');
    rDown.append(el('dt', '下游步骤'), el('dd', downstream.length ? downstream.join('、') : '无后续依赖步骤'));
    dl3.append(rOut, rDown);
    sec3.append(dl3);

    const raw = el('details', '', 'raw-json');
    raw.append(el('summary', '查看原始 JSON 声明'), el('pre', JSON.stringify({ id: step.id, tool: toolDef, args: step.args }, null, 2)));

    container.append(sec1, sec2, sec3, raw);
  }

  function renderNodeDraftEditor(container, draftState, step, callbacks) {
    container.replaceChildren();
    const steps = draftState.card.steps || [];
    const idx = steps.indexOf(step);
    const toolAliases = Object.keys(draftState.card.tools || {});

    const secEdit = el('div', '', 'detail-section');
    secEdit.append(el('h3', `编辑草稿节点（第 ${idx + 1} 步）`));

    const fId = el('label', '', 'field');
    fId.append(el('span', '步骤 ID（唯一英文标识）'));
    const idIn = document.createElement('input');
    idIn.type = 'text';
    idIn.value = step.id;
    idIn.addEventListener('change', () => callbacks.onRenameStep(step, idIn.value.trim()));
    fId.append(idIn);

    const fTool = el('label', '', 'field');
    fTool.append(el('span', '调用工具'));
    const toolSel = document.createElement('select');
    for (const alias of toolAliases) {
      const opt = el('option', `${alias} (${draftState.card.tools[alias].role} / ${draftState.card.tools[alias].name})`);
      opt.value = alias;
      toolSel.append(opt);
    }
    toolSel.value = step.tool;
    toolSel.addEventListener('change', () => callbacks.onChangeTool(step, toolSel.value));
    fTool.append(toolSel);

    const fDep = el('label', '', 'field');
    fDep.append(el('span', '上游依赖步骤'));
    const depSel = document.createElement('select');
    const noneOpt = el('option', '无上游步骤依赖');
    noneOpt.value = '';
    depSel.append(noneOpt);
    for (const other of steps) {
      if (other === step) continue;
      const opt = el('option', `依赖上游：${other.id}`);
      opt.value = other.id;
      depSel.append(opt);
    }
    const curDep = Object.values(step.args || {}).find((v) => v && Object.hasOwn(v, 'step'))?.step || '';
    depSel.value = curDep;
    depSel.addEventListener('change', () => callbacks.onChangeDep(step, depSel.value));
    fDep.append(depSel);

    const delBtn = el('button', '删除此步骤', 'button danger');
    delBtn.type = 'button';
    delBtn.disabled = steps.length <= 1;
    delBtn.addEventListener('click', () => callbacks.onDeleteStep(idx));

    secEdit.append(fId, fTool, fDep, delBtn);
    container.append(secEdit);

    // 下方继续附上只读参数明细，方便核对
    const readBox = el('div');
    renderNodeInspect(readBox, draftState.card, step);
    container.append(readBox);
  }

  function renderDraftInputs(container, draftState) {
    container.replaceChildren();
    if (!draftState?.view_inputs?.length) {
      container.append(el('p', '当前卡带无输入参数。', 'muted'));
      return;
    }
    draftState.view_inputs.forEach((inp, idx) => {
      const card = el('div', '', 'draft-input-card');
      const head = el('div', '', 'draft-input-head');
      head.append(el('strong', inp.key));
      const chkWrap = el('label', '', 'draft-check');
      const chk = document.createElement('input');
      chk.type = 'checkbox';
      chk.checked = !!inp.public;
      chk.dataset.testid = `draft-pub-${inp.key}`;
      const tag = el('span', inp.public ? '公开给运行台' : '作者锁定固定值', 'draft-pub-tag');
      tag.dataset.pubState = inp.public ? 'public' : 'fixed';
      chk.addEventListener('change', () => {
        draftState.view_inputs[idx].public = chk.checked;
        tag.textContent = chk.checked ? '公开给运行台' : '作者锁定固定值';
        tag.dataset.pubState = chk.checked ? 'public' : 'fixed';
      });
      chkWrap.append(chk, tag);
      head.append(chkWrap);

      const lblIn = document.createElement('input');
      lblIn.type = 'text';
      lblIn.value = inp.label;
      lblIn.placeholder = '显示名称';
      lblIn.addEventListener('input', () => { draftState.view_inputs[idx].label = lblIn.value; });

      const defIn = document.createElement('input');
      defIn.type = 'text';
      defIn.value = inp.default;
      defIn.placeholder = '默认值';
      defIn.addEventListener('input', () => { draftState.view_inputs[idx].default = defIn.value; });

      const row = el('div', '', 'inline-row');
      row.append(lblIn, defIn);
      card.append(head, row);
      container.append(card);
    });
  }

  function renderDraftStepsList(container, draftState, callbacks) {
    container.replaceChildren();
    const steps = draftState?.card?.steps || [];
    steps.forEach((step, idx) => {
      const card = el('div', '', 'draft-step-card');
      card.dataset.testid = `draft-step-${idx}`;
      const head = el('div', '', 'draft-step-head');
      const left = el('div');
      left.style.display = 'flex';
      left.style.alignItems = 'center';
      left.style.gap = '6px';
      left.append(el('span', String(idx + 1).padStart(2, '0'), 'directory-number'), el('strong', step.id));
      const jumpBtn = el('button', '在画布中编辑', 'button');
      jumpBtn.type = 'button';
      jumpBtn.addEventListener('click', () => callbacks.onFocusStep(step.id));
      head.append(left, jumpBtn);
      const toolDef = draftState.card.tools?.[step.tool] || { role: '?', name: step.tool };
      card.append(head, el('div', `${toolDef.role} / ${toolDef.name}`, 'node-tool-line'));
      container.append(card);
    });
  }

  global.CFAuthor = global.CFAuthor || {};
  global.CFAuthor.inspector = {
    renderNodeInspect,
    renderNodeDraftEditor,
    renderDraftInputs,
    renderDraftStepsList
  };
})(window);
