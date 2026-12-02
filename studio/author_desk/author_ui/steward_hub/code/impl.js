/* C3b5 AI 协同与全局拾取器 · 纯内部实现（无 IPC、无跨房引用、零业务写死提示词） */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function renderChatList(scrollEl, messages, channelFilter, cb) {
    scrollEl.replaceChildren();
    const filtered = (messages || []).filter((m) => channelFilter === 'all' || m.channel === channelFilter);
    if (!filtered.length) {
      scrollEl.append(el('div', '当前频道暂无消息。外部 Agent 通过 MCP 接入或你在下方输入需求后都会实时显示在这里。', 'muted-empty'));
      return;
    }
    filtered.forEach((m) => {
      const card = el('div', '', `chat-msg ${m.cls || ''}`);
      const meta = el('div', '', 'chat-meta');
      meta.append(el('strong', m.sender), el('span', m.time || ''));
      card.append(meta, el('div', m.text));
      if (m.stepId || m.rollbackRef) {
        const acts = el('div', '', 'chat-actions');
        if (m.stepId) {
          const jBtn = el('button', `定位到 ${m.stepId}`, 'chat-jump');
          jBtn.type = 'button';
          jBtn.addEventListener('click', () => cb.onFocusStep(m.stepId));
          acts.append(jBtn);
        }
        if (m.rollbackRef) {
          const rBtn = el('button', `↺ 一键回滚至 ${m.rollbackRef.commitId}`, 'chat-rollback');
          rBtn.type = 'button';
          rBtn.addEventListener('click', () => cb.onRollback(m.rollbackRef.branchId, m.rollbackRef.commitId));
          acts.append(rBtn);
        }
        card.append(acts);
      }
      scrollEl.append(card);
    });
    scrollEl.scrollTop = scrollEl.scrollHeight;
  }

  /**
   * 快捷指令完全按当前卡带的真实步骤与开放选项动态生成，绝不硬编码特定业务。
   */
  function renderComposerChips(slotEl, { step, draftState }, onPickPrompt) {
    slotEl.replaceChildren();
    const chips = [
      step ? `开启步骤 ${step.id} 的运行期干预口` : '打开运行台视角预览交付界面',
      '打开运行台视角预览交付界面'
    ];
    const openInputs = (draftState?.view_inputs || []).filter((v) => v.public);
    if (openInputs.length) {
      chips.splice(1, 0, `锁死参数「${openInputs[0].label || openInputs[0].key}」`);
    } else if ((draftState?.view_inputs || []).length) {
      chips.splice(1, 0, '将全部参数改为开放给运行台');
    }
    chips.forEach((txt) => {
      const b = el('button', txt, 'quick-chip');
      b.type = 'button';
      b.addEventListener('click', () => onPickPrompt(txt));
      slotEl.append(b);
    });
  }

  function renderPickedSlot(slotEl, pickedContext, onClear) {
    if (!pickedContext) {
      slotEl.classList.add('hidden');
      slotEl.replaceChildren();
      return;
    }
    slotEl.classList.remove('hidden');
    const card = el('div', '', 'picked-ctx-card');
    const top = el('div', '', 'picked-ctx-top');
    top.append(el('span', `🎯 ${pickedContext.type} · ${pickedContext.label}`, 'picked-badge'));
    const rm = el('button', '✕', 'btn xs soft');
    rm.type = 'button';
    rm.addEventListener('click', onClear);
    top.append(rm);
    card.append(top);
    if (pickedContext.json) {
      card.append(el('pre', pickedContext.json.slice(0, 260), 'picked-ctx-code'));
    }
    slotEl.replaceChildren(card);
  }

  function createGlobalPicker({ toggleBtn, bannerEl, cancelBtn, highlightEl, tagEl, onPicked }) {
    let active = false;

    function setActive(next) {
      active = Boolean(next);
      document.body.classList.toggle('picker-mode', active);
      toggleBtn?.classList.toggle('active', active);
      bannerEl?.classList.toggle('hidden', !active);
      if (!active) {
        highlightEl?.classList.add('hidden');
        tagEl?.classList.add('hidden');
      }
    }

    toggleBtn?.addEventListener('click', () => setActive(!active));
    cancelBtn?.addEventListener('click', () => setActive(false));

    document.addEventListener('mousemove', (ev) => {
      if (!active) return;
      const target = ev.target?.closest?.('[data-pick-type]');
      if (!target) {
        highlightEl?.classList.add('hidden');
        tagEl?.classList.add('hidden');
        return;
      }
      const r = target.getBoundingClientRect();
      if (highlightEl) {
        highlightEl.style.left = `${r.left - 3}px`;
        highlightEl.style.top = `${r.top - 3}px`;
        highlightEl.style.width = `${r.width + 6}px`;
        highlightEl.style.height = `${r.height + 6}px`;
        highlightEl.classList.remove('hidden');
      }
      if (tagEl) {
        tagEl.textContent = `🎯 ${target.dataset.pickType} · ${target.dataset.pickLabel || ''}`;
        tagEl.style.left = `${Math.max(8, Math.min(window.innerWidth - 260, r.left))}px`;
        tagEl.style.top = `${Math.max(8, r.top - 28)}px`;
        tagEl.classList.remove('hidden');
      }
    });

    document.addEventListener('click', (ev) => {
      if (!active) return;
      if (ev.target?.closest?.('#picker-cancel-btn') || ev.target?.closest?.('#btn-picker')) return;
      const target = ev.target?.closest?.('[data-pick-type]');
      if (!target) return;
      ev.preventDefault();
      ev.stopPropagation();
      const ctx = {
        type: target.dataset.pickType,
        label: target.dataset.pickLabel || '',
        value: target.dataset.pickValue || '',
        step: target.dataset.pickStep || '',
        hint: target.dataset.pickHint || '',
        json: target.dataset.pickJson || JSON.stringify({
          type: target.dataset.pickType,
          label: target.dataset.pickLabel,
          value: target.dataset.pickValue,
          hint: target.dataset.pickHint
        }, null, 2)
      };
      setActive(false);
      if (onPicked) onPicked(ctx);
    }, true);

    return {
      isActive: () => active,
      setActive
    };
  }

  async function requestRelayLlm(settings, { cardTitle, stepId, pickedContext, userText }) {
    const url = settings.protocol === 'anthropic'
      ? `${settings.baseUrl.replace(/\/$/, '')}/messages`
      : `${settings.baseUrl.replace(/\/$/, '')}/chat/completions`;
    let extraHdrs = {};
    try { extraHdrs = JSON.parse(settings.customHeaders || '{}'); } catch {}
    const sysPrompt = `你是 CartridgeFlow 设计台协同管家。当前卡带：${cardTitle || ''}，当前选中步骤：${stepId || ''}。请用简洁中文围绕卡带契约、公开边界、插槽和干预口给出可执行建议。`;
    const userContent = pickedContext
      ? `拾取元素：${pickedContext.type} · ${pickedContext.label}\n上下文 JSON：${pickedContext.json || ''}\n作者需求：${userText}`
      : userText;

    const headers = { 'Content-Type': 'application/json', ...extraHdrs };
    let body;
    if (settings.protocol === 'anthropic') {
      headers['x-api-key'] = settings.apiKey;
      headers['anthropic-version'] = '2023-06-01';
      body = { model: settings.model, max_tokens: 512, system: sysPrompt, messages: [{ role: 'user', content: userContent }] };
    } else {
      headers.Authorization = `Bearer ${settings.apiKey}`;
      body = {
        model: settings.model,
        temperature: settings.temperature ?? 0.35,
        messages: [{ role: 'system', content: sysPrompt }, { role: 'user', content: userContent }]
      };
    }

    const resp = await fetch(url, { method: 'POST', headers, body: JSON.stringify(body) });
    const data = await resp.json();
    return settings.protocol === 'anthropic'
      ? (data?.content?.[0]?.text || JSON.stringify(data))
      : (data?.choices?.[0]?.message?.content || JSON.stringify(data));
  }

  const exportsObj = {
    renderChatList,
    renderComposerChips,
    renderPickedSlot,
    createGlobalPicker,
    requestRelayLlm
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorStewardHubImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
