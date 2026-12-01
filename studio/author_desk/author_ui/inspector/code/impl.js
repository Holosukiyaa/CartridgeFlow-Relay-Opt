/* C3b2 节点与边界检查器 · 纯内部实现
 * 负责：节点拆解与三档自由度源码透视（Recipe X-Ray）、插槽样例色板预览、AI 微调指引复制、
 * 草稿步骤直编、公开参数边界表单、C1/C2a 校验与导出卡片、以及 Agent 接入中心面板渲染。 */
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

  function freedomBadgeMeta(freedom) {
    if (freedom === 'slot') return { text: '有界插槽 · 可按样例替换', cls: 'freedom-badge is-slot' };
    if (freedom === 'vibe') return { text: 'AI 现场生成口 · 契约有界', cls: 'freedom-badge is-vibe' };
    return { text: '固定配方 · 确定性管线', cls: 'freedom-badge is-locked' };
  }

  function copyText(text, btn) {
    const done = () => {
      const old = btn.textContent;
      btn.textContent = '✓ 已复制';
      setTimeout(() => { btn.textContent = old; }, 1600);
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(done).catch(() => fallbackCopy(text, done));
    } else {
      fallbackCopy(text, done);
    }
  }

  function fallbackCopy(text, onDone) {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.append(ta);
    ta.select();
    try { document.execCommand('copy'); } catch {}
    ta.remove();
    if (onDone) onDone();
  }

  function renderSlotSwatches(content, rgbKeys) {
    if (!content || !Array.isArray(rgbKeys) || !rgbKeys.length) return null;
    const row = el('div', '', 'swatch-row');
    rgbKeys.slice(0, 8).forEach((k) => {
      const rgb = content[k];
      if (!Array.isArray(rgb) || rgb.length !== 3) return;
      const chip = el('span', '', 'swatch-chip');
      const dot = el('i', '', 'swatch-dot');
      dot.style.background = `rgb(${rgb[0]}, ${rgb[1]}, ${rgb[2]})`;
      chip.append(dot, document.createTextNode(k));
      row.append(chip);
    });
    return row.childElementCount ? row : null;
  }

  function renderXraySections(container, card, step, xray, callbacks) {
    const stepXray = xray?.steps?.[step.id];
    if (!stepXray) return;

    const allSlots = Array.isArray(xray?.slots) ? xray.slots : [];
    const linkedSlots = (stepXray.slot_ids || [])
      .map((sid) => allSlots.find((s) => s.id === sid))
      .filter(Boolean);

    // 1. 三档自由度与微调边界说明
    const secFreedom = el('div', '', 'detail-section');
    secFreedom.append(el('h3', '自由度边界与内部透视（X-Ray）'));
    const fMeta = freedomBadgeMeta(stepXray.freedom);
    const metaBox = el('div', '', 'xray-meta-card');
    metaBox.append(
      el('span', fMeta.text, fMeta.cls),
      el('p', stepXray.summary || '', 'xray-summary'),
      el('div', `微调指引：${stepXray.vibe_guidance || ''}`, 'xray-guidance')
    );
    secFreedom.append(metaBox);

    // 2. 关联有界插槽与真实样例预览
    if (linkedSlots.length) {
      for (const slot of linkedSlots) {
        const slotBox = el('div', '', 'slot-preview-box');
        slotBox.append(
          el('div', `有界插槽：${slot.title}`, 'slot-preview-title'),
          el('p', slot.description || '', 'tool-help')
        );
        const items = Array.isArray(slot.items) ? slot.items : [];
        const chipBar = el('div', '', 'slot-chip-row');
        const previewHost = el('div', '', 'slot-json-host');

        const showItem = (item, activeBtn) => {
          for (const b of chipBar.querySelectorAll('button')) b.classList.remove('active');
          if (activeBtn) activeBtn.classList.add('active');
          previewHost.replaceChildren();
          const swatches = renderSlotSwatches(item.content, slot.rgb_keys);
          if (swatches) previewHost.append(swatches);
          const preWrap = el('details', '', 'raw-json');
          preWrap.open = items.length <= 1;
          preWrap.append(
            el('summary', `样例文件：${item.path}（点击展开 JSON 契约）`),
            el('pre', JSON.stringify(item.content, null, 2))
          );
          previewHost.append(preWrap);
        };

        items.forEach((item, idx) => {
          const btn = el('button', item.id, `slot-chip${idx === 0 ? ' active' : ''}`);
          btn.type = 'button';
          btn.title = item.display_name || item.id;
          btn.addEventListener('click', () => showItem(item, btn));
          chipBar.append(btn);
        });
        if (items.length) showItem(items[0], chipBar.firstElementChild);
        slotBox.append(chipBar, previewHost);
        secFreedom.append(slotBox);
      }
    }

    // 3. 源码实现片段（server.py 等）
    if (stepXray.source?.snippet) {
      const src = stepXray.source;
      const codeDetails = el('details', '', 'raw-json xray-source');
      codeDetails.append(
        el('summary', `查看内部实现源码：${src.file} · L${src.start_line}-L${src.end_line} (${src.symbol})`),
        el('pre', src.snippet)
      );
      secFreedom.append(codeDetails);
    }

    // 4. 一键生成「发给外部 AI 的微调指引」
    if (callbacks?.onBuildAiBrief) {
      const briefWrap = el('div', '', 'ai-brief-box');
      briefWrap.append(el('div', '交给外部 AI 微调此环节', 'ai-brief-title'));
      const goalInput = document.createElement('input');
      goalInput.type = 'text';
      goalInput.placeholder = linkedSlots.length
        ? '例如：照着样例加一套暖纸编辑风动效模板并设为默认'
        : '例如：把这一步的观点语气调得更克制、保留原契约';
      const copyBtn = el('button', '复制 AI 微调指引（含源码行号与契约）', 'button');
      copyBtn.type = 'button';
      copyBtn.addEventListener('click', () => {
        const brief = callbacks.onBuildAiBrief(card, step, stepXray, linkedSlots, goalInput.value.trim());
        copyText(brief, copyBtn);
      });
      briefWrap.append(goalInput, copyBtn);
      secFreedom.append(briefWrap);
    }

    container.append(secFreedom);
  }

  function renderNodeInspect(container, card, step, xray, callbacks) {
    container.replaceChildren();
    const toolDef = card.tools?.[step.tool] || { role: '?', name: step.tool };

    renderXraySections(container, card, step, xray, callbacks);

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
    const entries = Object.entries(step.args || {});
    if (!entries.length) {
      sec2.append(el('p', '该步骤无需入参。', 'muted'));
    } else {
      const dl2 = el('dl', '', 'key-values');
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
    const downstream = (card.steps || [])
      .filter((s) => Object.values(s.args || {}).some((v) => v?.step === step.id))
      .map((s) => s.id);
    const dl3 = el('dl', '', 'key-values');
    const rOut = el('div');
    rOut.append(
      el('dt', '卡带输出'),
      el('dd', relatedOutputs.length ? relatedOutputs.map(([k, s]) => `outputs.${k} (${s.type || 'any'})`).join('、') : '非终态输出')
    );
    const rDown = el('div');
    rDown.append(el('dt', '下游步骤'), el('dd', downstream.length ? downstream.join('、') : '无后续依赖步骤'));
    dl3.append(rOut, rDown);
    sec3.append(dl3);

    const raw = el('details', '', 'raw-json');
    raw.append(
      el('summary', '查看原始 JSON 声明'),
      el('pre', JSON.stringify({ id: step.id, tool: toolDef, args: step.args }, null, 2))
    );

    container.append(sec1, sec2, sec3, raw);
  }

  function renderNodeDraftEditor(container, draftState, step, callbacks, xray) {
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

    const readBox = el('div');
    renderNodeInspect(readBox, draftState.card, step, xray, callbacks);
    container.append(readBox);
  }

  function renderDraftInputs(container, draftState, onMutate) {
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
      const tag = el('span', inp.public ? '公开给运行台' : '作者锁定固定值', 'draft-pub-tag');
      tag.dataset.pubState = inp.public ? 'public' : 'fixed';
      chk.addEventListener('change', () => {
        draftState.view_inputs[idx].public = chk.checked;
        tag.textContent = chk.checked ? '公开给运行台' : '作者锁定固定值';
        tag.dataset.pubState = chk.checked ? 'public' : 'fixed';
        if (onMutate) onMutate();
      });
      chkWrap.append(chk, tag);
      head.append(chkWrap);

      const lblIn = document.createElement('input');
      lblIn.type = 'text';
      lblIn.value = inp.label;
      lblIn.placeholder = '显示名称';
      lblIn.addEventListener('input', () => {
        draftState.view_inputs[idx].label = lblIn.value;
        if (onMutate) onMutate();
      });

      const defIn = document.createElement('input');
      defIn.type = 'text';
      defIn.value = inp.default;
      defIn.placeholder = '默认值';
      defIn.addEventListener('input', () => {
        draftState.view_inputs[idx].default = defIn.value;
        if (onMutate) onMutate();
      });

      const row = el('div', '', 'inline-row');
      row.append(lblIn, defIn);
      card.append(head, row);
      if (Array.isArray(inp.choices) && inp.choices.length) {
        card.append(el('div', `可选枚举：${inp.choices.join(' · ')}`, 'muted mono-break'));
      }
      container.append(card);
    });
  }

  function renderDraftStepsList(container, draftState, callbacks) {
    container.replaceChildren();
    const steps = draftState?.card?.steps || [];
    steps.forEach((step, idx) => {
      const card = el('div', '', 'draft-step-card');
      const head = el('div', '', 'draft-step-head');
      const left = el('div', '', 'draft-step-title');
      left.append(el('span', String(idx + 1).padStart(2, '0'), 'directory-number'), el('strong', step.id));
      const jumpBtn = el('button', '在画布定位', 'button');
      jumpBtn.type = 'button';
      jumpBtn.addEventListener('click', () => callbacks.onFocusStep(step.id));
      head.append(left, jumpBtn);
      const toolDef = draftState.card.tools?.[step.tool] || { role: '?', name: step.tool };
      card.append(head, el('div', `${toolDef.role} / ${toolDef.name}`, 'node-tool-line'));
      container.append(card);
    });
  }

  function renderValidationResult(box, res) {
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
    } else {
      box.append(
        el('strong', `✗ 校验拦截（${res.error?.code || 'draft.invalid'}）`),
        el('div', res.error?.message || '草稿未通过规则检查')
      );
    }
  }

  function renderExportResult(box, ok, dataOrErr) {
    box.classList.remove('hidden', 'is-ok', 'is-err');
    box.classList.add(ok ? 'is-ok' : 'is-err');
    if (ok) {
      box.replaceChildren(
        el('strong', '✓ 已导出便携目录卡带包（C2a 整包复验通过）'),
        el('div', `目录名：${dataOrErr.folder_name}`),
        el('div', `整包摘要：${dataOrErr.package_digest}`, 'mono-break'),
        el('div', `输出路径：${dataOrErr.export_dir}`, 'mono-break'),
        el('div', `包含文件（${(dataOrErr.files || []).length} 个）：${(dataOrErr.files || []).join('、')}`)
      );
    } else {
      box.replaceChildren(
        el('strong', `✗ 导出失败（${dataOrErr?.code || 'input.invalid'}）`),
        el('div', dataOrErr?.message || '请先修正草稿校验错误再导出。')
      );
    }
  }

  function renderAgentHub(container, status) {
    container.replaceChildren();
    const connected = Boolean(status?.connected);
    const agent = status?.agent || {};

    const banner = el('div', '', `agent-status-banner ${connected ? 'is-online' : 'is-idle'}`);
    banner.append(
      el('strong', connected ? `● 外部 Agent 已连接（${agent.client_name || 'MCP Agent'}）` : '○ 等待外部 AI Agent 通过 MCP 接入'),
      el('div', connected
        ? `最近调用：${agent.last_tool || '-'} · ${agent.last_summary || ''}`
        : '设计台本身支持实时桥接：任意外部 Agent 接入下方 MCP 配置后，其新增模板、改边界与打包动作都会实时同步到当前画布。')
    );
    container.append(banner);

    const mcpJson = JSON.stringify(status?.mcp_config || {}, null, 2);
    const sec1 = el('div', '', 'detail-section');
    sec1.append(
      el('h3', '1. 一键接入 MCP 配置（粘贴到 Claude / Cursor / 任意 MCP 客户端）'),
      el('pre', mcpJson, 'code-block')
    );
    const btnRow = el('div', '', 'agent-btn-row');
    const copyCfgBtn = el('button', '复制 MCP 配置 JSON', 'button primary');
    copyCfgBtn.type = 'button';
    copyCfgBtn.addEventListener('click', () => copyText(mcpJson, copyCfgBtn));

    const quickPrompt = '请先调用 cf_desk_overview 摸清当前 CartridgeFlow 设计台打开的卡带、三档自由度与插槽清单，再按我的需求通过 cf_slot_read / cf_slot_upsert / cf_draft_update / cf_validate_and_export 完成修改与打包。';
    const copyPromptBtn = el('button', '复制空白 AI 极速上手口令', 'button');
    copyPromptBtn.type = 'button';
    copyPromptBtn.addEventListener('click', () => copyText(quickPrompt, copyPromptBtn));
    btnRow.append(copyCfgBtn, copyPromptBtn);
    sec1.append(btnRow);
    container.append(sec1);

    const sec2 = el('div', '', 'detail-section');
    sec2.append(el('h3', '2. 最近外部 Agent 控制记录（实时联动）'));
    const actions = Array.isArray(agent.recent_actions) ? agent.recent_actions : [];
    if (!actions.length) {
      sec2.append(el('p', '暂无调用记录。外部 Agent 连接并调用 cf_desk_overview 后，此处和画布将自动亮起。', 'muted'));
    } else {
      const list = el('ul', '', 'agent-log-list');
      actions.slice(0, 8).forEach((act) => {
        const li = el('li', '', act.ok ? 'is-ok' : 'is-err');
        const t = act.epoch ? new Date(act.epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false }) : '';
        li.append(
          el('span', t, 'agent-log-time'),
          el('code', act.tool, 'agent-log-tool'),
          el('span', act.summary || '', 'agent-log-msg')
        );
        list.append(li);
      });
      sec2.append(list);
    }
    container.append(sec2);
  }

  const exportsObj = {
    describeRef,
    renderNodeInspect,
    renderNodeDraftEditor,
    renderDraftInputs,
    renderDraftStepsList,
    renderValidationResult,
    renderExportResult,
    renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
