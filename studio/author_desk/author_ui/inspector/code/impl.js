/* C3b2 节点与边界检查器 · 纯内部实现
 * 负责：
 * 1. 画布「节点展开」内部渲染（三档自由度说明、可视化皮肤海报卡片/插槽清单、上下游关系、一句话 AI 微调、折叠的编辑与源码）；
 * 2. 右侧精简全局栏（给使用者的公开边界表单、自动校验导出结果卡、AI 助手接入中心）。 */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function rgbCss(arr, fallback) {
    if (!Array.isArray(arr) || arr.length !== 3) return fallback;
    return `rgb(${arr[0]}, ${arr[1]}, ${arr[2]})`;
  }

  function describeRef(ref) {
    if (ref && Object.hasOwn(ref, 'input')) return ['使用者输入', ref.input];
    if (ref && Object.hasOwn(ref, 'step')) return ['上游步骤', ref.step];
    if (ref && Object.hasOwn(ref, 'literal')) return ['固定值', JSON.stringify(ref.literal)];
    return ['引用', JSON.stringify(ref)];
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

  function renderVisualSlotCards(slot, draftState, callbacks) {
    const wrap = el('div', '', 'node-slot-block');
    wrap.append(el('div', slot.title || slot.id, 'node-sec-title'));
    const items = Array.isArray(slot.items) ? slot.items : [];
    const inputKey = slot.input_key;
    const currentDefault = inputKey && draftState?.view_inputs
      ? draftState.view_inputs.find((i) => i.key === inputKey)?.default
      : null;

    // 动效皮肤类插槽：渲染所见即所得迷你海报卡，点击即可设为默认
    if (Array.isArray(slot.rgb_keys) && slot.rgb_keys.length && items.length) {
      const grid = el('div', '', 'node-skin-grid');
      items.forEach((item) => {
        const c = item.content || {};
        const isDefault = currentDefault && currentDefault === item.id;
        const btn = el('button', '', `node-skin-card${isDefault ? ' is-default' : ''}`);
        btn.type = 'button';

        const poster = el('div', '', 'node-skin-poster');
        poster.style.background = `linear-gradient(180deg, ${rgbCss(c.bg_top, '#f5f3ee')}, ${rgbCss(c.bg_bottom, '#eae6dc')})`;

        const pill = el('span', (c.badge_text || item.id).slice(0, 12), 'node-skin-pill');
        pill.style.background = rgbCss(c.accent, '#5752ce');
        pill.style.color = '#fff';

        const miniCard = el('div', '卡片配色预览', 'node-skin-mini');
        miniCard.style.background = rgbCss(c.card_bg, '#fff');
        miniCard.style.borderColor = rgbCss(c.card_border, '#ddd');
        miniCard.style.color = rgbCss(c.text_primary, '#222');

        const subBar = el('div', '', 'node-skin-sub');
        subBar.style.background = rgbCss(c.subtitle_bg, '#1a1a22');
        subBar.style.borderBottomColor = rgbCss(c.accent_warm, '#c46c4e');

        poster.append(pill, miniCard, subBar);

        const meta = el('div', '', 'node-skin-meta');
        meta.append(el('span', (item.display_name || item.id).split('·')[0].trim(), 'node-skin-name'));
        if (isDefault) meta.append(el('span', '默认', 'node-skin-tag'));
        btn.append(poster, meta);

        btn.addEventListener('click', () => {
          if (inputKey && callbacks?.onSelectSlotDefault) {
            callbacks.onSelectSlotDefault(inputKey, item.id);
          }
        });
        grid.append(btn);
      });
      wrap.append(grid);
      return wrap;
    }

    // 清单类插槽（如 feeds.json）：渲染可读频道条目，不再直接甩 JSON
    if (items.length === 1 && Array.isArray(items[0]?.content?.feeds)) {
      const list = el('div', '', 'node-feed-list');
      items[0].content.feeds.slice(0, 6).forEach((f) => {
        const row = el('div', '', 'node-feed-row');
        row.append(
          el('strong', f.name || '未命名频道'),
          el('span', f.url || '', 'mono-break muted')
        );
        list.append(row);
      });
      wrap.append(list);
      return wrap;
    }

    // 其他通用插槽：简洁胶囊列表
    const chips = el('div', '', 'slot-chip-row');
    items.forEach((item) => chips.append(el('span', item.display_name || item.id, 'slot-chip')));
    wrap.append(chips);
    return wrap;
  }

  /**
   * 节点原地展开区内容（替代原先把所有节点信息硬塞进右侧栏的做法）
   */
  function renderNodeExpanded(container, draftState, card, step, xray, callbacks) {
    container.replaceChildren();
    const stepXray = xray?.steps?.[step.id] || null;
    const allSlots = Array.isArray(xray?.slots) ? xray.slots : [];
    const linkedSlots = (stepXray?.slot_ids || [])
      .map((sid) => allSlots.find((s) => s.id === sid))
      .filter(Boolean);

    // 1. 人话微调指引
    if (stepXray?.vibe_guidance) {
      container.append(el('div', stepXray.vibe_guidance, 'node-guidance'));
    }

    // 2. 关联插槽（皮肤迷你海报卡 / 频道清单）
    for (const slot of linkedSlots) {
      container.append(renderVisualSlotCards(slot, draftState, callbacks));
    }

    // 3. 输入与流向（简洁胶囊，点下游可直接定位）
    const relBlock = el('div', '', 'node-rel-block');
    const argEntries = Object.entries(step.args || {});
    if (argEntries.length) {
      const inRow = el('div', '', 'node-rel-row');
      inRow.append(el('span', '输入来源', 'node-rel-lbl'));
      const inChips = el('div', '', 'node-rel-chips');
      for (const [, ref] of argEntries) {
        const [kind, target] = describeRef(ref);
        const tag = el('span', `${kind} · ${target}`, 'node-mini-tag');
        inChips.append(tag);
      }
      inRow.append(inChips);
      relBlock.append(inRow);
    }
    const downstream = (card.steps || [])
      .filter((s) => Object.values(s.args || {}).some((v) => v?.step === step.id))
      .map((s) => s.id);
    const outRow = el('div', '', 'node-rel-row');
    outRow.append(el('span', '流向下游', 'node-rel-lbl'));
    const outChips = el('div', '', 'node-rel-chips');
    if (downstream.length) {
      downstream.forEach((id) => {
        const b = el('button', `${id} →`, 'node-jump-chip');
        b.type = 'button';
        b.addEventListener('click', () => callbacks?.onFocusStep?.(id));
        outChips.append(b);
      });
    } else {
      const relatedOutputs = Object.keys(card.outputs || {}).filter((k) => card.outputs[k]?.from?.step === step.id);
      outChips.append(el('span', relatedOutputs.length ? `最终产出 · ${relatedOutputs.join('、')}` : '流程终点', 'node-mini-tag is-out'));
    }
    outRow.append(outChips);
    relBlock.append(outRow);
    container.append(relBlock);

    // 4. 一句话交给 AI 微调此节点
    if (callbacks?.onBuildAiBrief) {
      const aiRow = el('div', '', 'node-ai-row');
      const goalIn = document.createElement('input');
      goalIn.type = 'text';
      goalIn.placeholder = linkedSlots.length
        ? '想改这一步？如：加一套森林绿皮肤'
        : '想微调这一步？输入你的想法…';
      const cpBtn = el('button', '复制给 AI', 'button');
      cpBtn.type = 'button';
      cpBtn.addEventListener('click', () => {
        const brief = callbacks.onBuildAiBrief(card, step, stepXray, linkedSlots, goalIn.value.trim());
        copyText(brief, cpBtn);
      });
      aiRow.append(goalIn, cpBtn);
      container.append(aiRow);
    }

    // 5. 折叠：编辑步骤结构（新手不干扰，老手一键展开）
    if (draftState) {
      const steps = draftState.card.steps || [];
      const idx = steps.indexOf(step);
      const editFold = el('details', '', 'node-fold');
      editFold.append(el('summary', '编辑此步骤结构（改名 / 工具 / 依赖 / 删除）'));
      const editBody = el('div', '', 'node-fold-body');

      const fId = el('label', '', 'field');
      fId.append(el('span', '步骤标识'));
      const idIn = document.createElement('input');
      idIn.type = 'text';
      idIn.value = step.id;
      idIn.addEventListener('change', () => callbacks?.onRenameStep?.(step, idIn.value.trim()));
      fId.append(idIn);

      const fTool = el('label', '', 'field');
      fTool.append(el('span', '绑定工具'));
      const toolSel = document.createElement('select');
      for (const alias of Object.keys(draftState.card.tools || {})) {
        const t = draftState.card.tools[alias];
        const opt = el('option', `${t.name} (${t.role})`);
        opt.value = alias;
        toolSel.append(opt);
      }
      toolSel.value = step.tool;
      toolSel.addEventListener('change', () => callbacks?.onChangeTool?.(step, toolSel.value));
      fTool.append(toolSel);

      const fDep = el('label', '', 'field');
      fDep.append(el('span', '上游依赖'));
      const depSel = document.createElement('select');
      const noneOpt = el('option', '无上游依赖');
      noneOpt.value = '';
      depSel.append(noneOpt);
      for (const other of steps) {
        if (other === step) continue;
        const opt = el('option', `承接：${other.id}`);
        opt.value = other.id;
        depSel.append(opt);
      }
      depSel.value = Object.values(step.args || {}).find((v) => v && Object.hasOwn(v, 'step'))?.step || '';
      depSel.addEventListener('change', () => callbacks?.onChangeDep?.(step, depSel.value));
      fDep.append(depSel);

      const delBtn = el('button', '删除此步骤', 'button danger');
      delBtn.type = 'button';
      delBtn.disabled = steps.length <= 1;
      delBtn.addEventListener('click', () => callbacks?.onDeleteStep?.(idx));

      editBody.append(fId, fTool, fDep, delBtn);
      editFold.append(editBody);
      container.append(editFold);
    }

    // 6. 折叠：开发者源码与 JSON 透视
    const devFold = el('details', '', 'node-fold');
    const src = stepXray?.source;
    devFold.append(
      el('summary', src ? `查看底层源码（${src.file} · L${src.start_line}-L${src.end_line}）` : '查看步骤 JSON 声明')
    );
    const codeText = src?.snippet
      ? src.snippet
      : JSON.stringify({ id: step.id, tool: card.tools?.[step.tool] || step.tool, args: step.args }, null, 2);
    devFold.append(el('pre', codeText, 'node-code-pre'));
    container.append(devFold);
  }

  function renderDraftInputs(container, draftState, onMutate) {
    container.replaceChildren();
    if (!draftState?.view_inputs?.length) {
      container.append(el('p', '当前卡带没有需要配置的输入项。', 'muted'));
      return;
    }
    draftState.view_inputs.forEach((inp, idx) => {
      const card = el('div', '', 'draft-input-card');
      const head = el('div', '', 'draft-input-head');
      head.append(el('strong', inp.label || inp.key));

      const chkWrap = el('label', '', 'draft-check');
      const chk = document.createElement('input');
      chk.type = 'checkbox';
      chk.checked = !!inp.public;
      const tag = el('span', inp.public ? '开放' : '锁死', 'draft-pub-tag');
      tag.dataset.pubState = inp.public ? 'public' : 'fixed';
      chk.addEventListener('change', () => {
        draftState.view_inputs[idx].public = chk.checked;
        tag.textContent = chk.checked ? '开放' : '锁死';
        tag.dataset.pubState = chk.checked ? 'public' : 'fixed';
        if (onMutate) onMutate();
      });
      chkWrap.append(chk, tag);
      head.append(chkWrap);

      let defCtrl;
      if (Array.isArray(inp.choices) && inp.choices.length) {
        defCtrl = document.createElement('select');
        inp.choices.forEach((c) => {
          const opt = el('option', `默认：${c}`);
          opt.value = c;
          defCtrl.append(opt);
        });
        defCtrl.value = inp.default;
        defCtrl.addEventListener('change', () => {
          draftState.view_inputs[idx].default = defCtrl.value;
          if (onMutate) onMutate();
        });
      } else {
        defCtrl = document.createElement('input');
        defCtrl.type = 'text';
        defCtrl.value = inp.default;
        defCtrl.placeholder = '默认值';
        defCtrl.addEventListener('input', () => {
          draftState.view_inputs[idx].default = defCtrl.value;
          if (onMutate) onMutate();
        });
      }
      defCtrl.className = 'compact-ctrl';

      card.append(head, defCtrl);
      container.append(card);
    });
  }

  function renderValidationResult(box, res) {
    box.classList.remove('hidden');
    box.classList.toggle('is-ok', res.valid === true);
    box.classList.toggle('is-err', res.valid !== true);
    box.replaceChildren();
    if (res.valid === true) {
      box.classList.add('hidden');
    } else {
      box.append(
        el('strong', `导出前检查未通过（${res.error?.code || 'draft.invalid'}）`),
        el('div', res.error?.message || '请检查步骤依赖或参数配置')
      );
    }
  }

  function renderExportResult(box, ok, dataOrErr) {
    box.classList.remove('hidden', 'is-ok', 'is-err');
    box.classList.add(ok ? 'is-ok' : 'is-err');
    if (ok) {
      const cpBtn = el('button', '复制导出路径', 'button');
      cpBtn.type = 'button';
      cpBtn.style.marginTop = '4px';
      cpBtn.addEventListener('click', () => copyText(dataOrErr.export_dir || '', cpBtn));
      box.replaceChildren(
        el('strong', '✓ 打包导出成功（已自动通过整包核验）'),
        el('div', `目录：${dataOrErr.folder_name}`),
        el('div', dataOrErr.export_dir, 'mono-break'),
        cpBtn
      );
    } else {
      box.replaceChildren(
        el('strong', `导出失败（${dataOrErr?.code || 'input.invalid'}）`),
        el('div', dataOrErr?.message || '请修正配置后再试。')
      );
    }
  }

  function renderAgentHub(container, status) {
    container.replaceChildren();
    const connected = Boolean(status?.connected);
    const agent = status?.agent || {};

    const banner = el('div', '', `agent-status-banner ${connected ? 'is-online' : 'is-idle'}`);
    banner.append(
      el('strong', connected ? `● AI 助手已连接（${agent.client_name || 'MCP Agent'}）` : '○ 等待外部 AI 助手连接'),
      el('div', connected
        ? `最近操作：${agent.last_summary || agent.last_tool || '已就绪'}`
        : '复制下方配置贴给 Claude / Cursor 等工具，AI 改完皮肤和边界后会实时同步到当前画布。')
    );
    container.append(banner);

    const mcpJson = JSON.stringify(status?.mcp_config || {}, null, 2);
    const sec1 = el('div', '', 'detail-section');
    sec1.append(el('h3', '两步快速接入'));
    const btnRow = el('div', '', 'agent-btn-row');
    const copyCfgBtn = el('button', '1. 一键复制 MCP 接入配置', 'button primary');
    copyCfgBtn.type = 'button';
    copyCfgBtn.addEventListener('click', () => copyText(mcpJson, copyCfgBtn));

    const quickPrompt = '请先调用 cf_desk_overview 了解当前 CartridgeFlow 设计台的卡带与插槽，再按我的需求通过 cf_slot_read / cf_slot_upsert / cf_draft_update / cf_validate_and_export 完成修改与打包。';
    const copyPromptBtn = el('button', '2. 复制发给 AI 的上手口令', 'button');
    copyPromptBtn.type = 'button';
    copyPromptBtn.addEventListener('click', () => copyText(quickPrompt, copyPromptBtn));
    btnRow.append(copyCfgBtn, copyPromptBtn);
    sec1.append(btnRow);

    const fold = el('details', '', 'node-fold');
    fold.style.marginTop = '10px';
    fold.append(el('summary', '查看完整 MCP JSON 配置'), el('pre', mcpJson, 'code-block'));
    sec1.append(fold);
    container.append(sec1);

    const sec2 = el('div', '', 'detail-section');
    sec2.append(el('h3', '最近联动记录'));
    const actions = Array.isArray(agent.recent_actions) ? agent.recent_actions : [];
    if (!actions.length) {
      sec2.append(el('p', '暂未收到 AI 调用记录。连接后画布会自动实时刷新。', 'muted'));
    } else {
      const list = el('ul', '', 'agent-log-list');
      actions.slice(0, 6).forEach((act) => {
        const li = el('li', '', act.ok ? 'is-ok' : 'is-err');
        const t = act.epoch ? new Date(act.epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false }) : '';
        li.append(
          el('span', `${t} · ${act.tool}`, 'agent-log-time'),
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
    renderNodeExpanded,
    renderDraftInputs,
    renderValidationResult,
    renderExportResult,
    renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
