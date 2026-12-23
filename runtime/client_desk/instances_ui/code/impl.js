/* R5b 长期实例守护台 · 纯内部实现（内容优先产物舞台 + 极简卡片 + 零业务写死代码） */
(function (global) {
  'use strict';

  function element(tag, text = '', className = '') {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (className) node.className = className;
    return node;
  }

  function formatTime(epoch) {
    if (!epoch) return '—';
    return new Date(epoch * 1000).toLocaleString('zh-CN', {
      hour12: false,
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit'
    });
  }

  function formatDurationMs(ms) {
    if (typeof ms !== 'number' || !Number.isFinite(ms) || ms <= 0) return '';
    if (ms < 1000) return `${Math.round(ms)}ms`;
    const sec = ms / 1000;
    if (sec < 60) return `${sec.toFixed(1)}s`;
    const m = Math.floor(sec / 60);
    const rem = Math.round(sec % 60);
    return rem ? `${m}m ${rem}s` : `${m}m`;
  }

  function fmtBytes(n) {
    const num = Number(n || 0);
    if (num >= 1024 ** 3) return `${(num / 1024 ** 3).toFixed(2)} GB`;
    if (num >= 1024 ** 2) return `${(num / 1024 ** 2).toFixed(1)} MB`;
    if (num >= 1024) return `${(num / 1024).toFixed(1)} KB`;
    return `${num} B`;
  }

  function isLikelyPath(val) {
    if (typeof val !== 'string') return false;
    const s = val.trim();
    return /^[A-Za-z]:[\\/]/.test(s) || /^\/[^/\s]+\//.test(s) || /\.(mp4|mov|webm|png|jpe?g|webp|gif|mp3|wav|m4a|srt|vtt|md|json|pdf|txt)$/i.test(s);
  }

  function basenameOf(val) {
    if (typeof val !== 'string') return '';
    return val.replace(/\\/g, '/').split('/').pop() || '';
  }

  function makeCopyButton(text, label = '复制', onToast) {
    const btn = element('button', label, 'copy-btn');
    btn.type = 'button';
    btn.addEventListener('click', async (ev) => {
      ev.stopPropagation();
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = '已复制 ✓';
        if (onToast) onToast('已复制到剪贴板');
        setTimeout(() => { btn.textContent = label; }, 1500);
      } catch {}
    });
    return btn;
  }

  function formatTriggerShort(trigger) {
    if (!trigger) return '手动';
    if (trigger.kind === 'daily_at') return `每天 ${trigger.daily_time || '08:00'}`;
    if (trigger.kind === 'interval') {
      const s = Number(trigger.interval_secs || 60);
      if (s % 86400 === 0) return `每 ${s / 86400} 天`;
      if (s % 3600 === 0) return `每 ${s / 3600} 小时`;
      if (s % 60 === 0) return `每 ${s / 60} 分钟`;
      return `每 ${s} 秒`;
    }
    return '手动';
  }

  function formatRemainingCountdown(stopEpoch, nowEpoch) {
    const stop = Number(stopEpoch || 0);
    const now = Number(nowEpoch || Math.floor(Date.now() / 1000));
    if (!stop || stop <= now) return '';
    const rem = stop - now;
    const h = Math.floor(rem / 3600);
    const m = Math.max(1, Math.ceil((rem % 3600) / 60));
    if (h > 0) return m >= 60 ? `剩 ${h + 1}h` : `剩 ${h}h ${m}m`;
    return `剩 ${m}m`;
  }

  function unwrapStewardMessageText(raw) {
    const s = String(raw || '').trim();
    if (!s) return '';
    let cand = s;
    const fenced = cand.match(/^```(?:json)?\s*([\s\S]*?)```$/i);
    if (fenced) cand = fenced[1].trim();
    if (cand.startsWith('{') && cand.endsWith('}')) {
      try {
        const obj = JSON.parse(cand);
        if (obj && typeof obj === 'object') {
          const r = obj.reply || obj.answer || obj.message || obj.summary;
          if (typeof r === 'string' && r.trim()) return r.trim();
        }
      } catch {}
    }
    return s;
  }

  function extractRoundHeadline(outputs, fallback = '') {
    const arr = Array.isArray(outputs) ? outputs : [];
    const titled = arr.find((o) => o && !isLikelyPath(o.value) && /标题|剧集|名称|主题|title|headline|episode/i.test(String(o.label || '')));
    if (titled && String(titled.value ?? '').trim()) return String(titled.value).trim();
    const firstStr = arr.find((o) => o && typeof o.value === 'string' && !isLikelyPath(o.value) && o.value.trim().length > 1 && o.value.trim().length <= 80);
    if (firstStr) return firstStr.value.trim();
    const firstNonPath = arr.find((o) => o && !isLikelyPath(o.value) && String(o.value ?? '').trim());
    if (firstNonPath) return `${firstNonPath.label}：${firstNonPath.value}`;
    return fallback || '未命名产出';
  }

  function extractRoundSubMeta(outputs) {
    const arr = Array.isArray(outputs) ? outputs : [];
    const parts = [];
    for (const o of arr) {
      if (!o || isLikelyPath(o.value)) continue;
      if (/标题|剧集|名称|主题|title|headline|episode/i.test(String(o.label || ''))) continue;
      const val = String(o.value ?? '').trim();
      if (!val || val.length > 36) continue;
      if (/时长|duration/i.test(o.label || '') && !Number.isNaN(Number(val))) {
        parts.push(`${Number(val).toFixed(1)}s`);
      } else if (/分镜数|条数|数量|count/i.test(o.label || '')) {
        parts.push(`${o.label} ${val}`);
      } else {
        parts.push(val);
      }
      if (parts.length >= 3) break;
    }
    return parts.join(' · ');
  }

  function parseSrtPreview(raw) {
    const src = String(raw || '').replace(/\r\n/g, '\n').trim();
    if (!src) return [];
    const blocks = src.split(/\n{2,}/);
    const rows = [];
    for (const b of blocks) {
      const lines = b.split('\n').map((l) => l.trim()).filter(Boolean);
      if (!lines.length) continue;
      const tsIdx = lines.findIndex((l) => l.includes('-->'));
      if (tsIdx >= 0) {
        const startTs = lines[tsIdx].split('-->')[0].trim().replace(/,\d+$/, '').replace(/^00:/, '');
        const text = lines.slice(tsIdx + 1).join(' ').trim();
        if (text) rows.push({ ts: startTs, text });
      }
    }
    return rows;
  }

  function renderSimpleMarkdown(container, raw) {
    const src = String(raw || '').replace(/\r\n/g, '\n');
    const lines = src.split('\n');
    let i = 0;
    const appendInline = (parent, text) => {
      const parts = String(text || '').split(/(`[^`]+`|\*\*[^*]+\*\*)/g);
      for (const p of parts) {
        if (!p) continue;
        if (p.startsWith('`') && p.endsWith('`') && p.length > 2) {
          parent.append(element('code', p.slice(1, -1), 'md-inline-code'));
        } else if (p.startsWith('**') && p.endsWith('**') && p.length > 4) {
          parent.append(element('strong', p.slice(2, -2)));
        } else {
          parent.append(document.createTextNode(p));
        }
      }
    };
    while (i < lines.length) {
      const line = lines[i];
      if (!line.trim()) { i++; continue; }
      if (/^\s*```/.test(line)) {
        const codeLines = [];
        i++;
        while (i < lines.length && !/^\s*```/.test(lines[i])) { codeLines.push(lines[i]); i++; }
        i++;
        container.append(element('pre', codeLines.join('\n'), 'md-pre'));
        continue;
      }
      const hm = line.match(/^(#{1,4})\s+(.*)$/);
      if (hm) {
        const h = element(`h${Math.min(4, hm[1].length + 1)}`, '', 'md-h');
        appendInline(h, hm[2].trim());
        container.append(h);
        i++;
        continue;
      }
      if (/^\s*[-*•]\s+/.test(line)) {
        const ul = element('ul', '', 'md-list');
        while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i])) {
          const li = element('li');
          appendInline(li, lines[i].replace(/^\s*[-*•]\s+/, ''));
          ul.append(li);
          i++;
        }
        container.append(ul);
        continue;
      }
      if (/^\s*\d+\.\s+/.test(line)) {
        const ol = element('ol', '', 'md-list');
        while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
          const li = element('li');
          appendInline(li, lines[i].replace(/^\s*\d+\.\s+/, ''));
          ol.append(li);
          i++;
        }
        container.append(ol);
        continue;
      }
      const p = element('p', '', 'md-p');
      appendInline(p, line);
      container.append(p);
      i++;
    }
  }

  function renderInstanceList(box, countBadge, { instances, selectedInstanceId, INST_STATES, cards = [], onSelect }) {
    if (!box) return;
    box.replaceChildren();
    if (countBadge) countBadge.textContent = String(instances.length);
    if (!instances.length) {
      box.append(element('p', '暂无产线房间', 'small-note muted'));
      return;
    }
    const cardTitleMap = Object.fromEntries((cards || []).map((c) => [c.id, c.title || c.id]));
    for (const inst of instances) {
      const btn = element('button', '', 'rr-item' + (inst.id === selectedInstanceId ? ' is-selected' : ''));
      btn.type = 'button';
      btn.dataset.instId = inst.id;
      const top = element('div', '', 'rr-item-top');
      top.append(element('span', inst.name, 'rr-item-title'), element('span', INST_STATES[inst.status] || inst.status, 'rr-item-dur'));
      btn.append(top, element('div', `${cardTitleMap[inst.card_id] || inst.card_id} · ${formatTriggerShort(inst.trigger)}`, 'rr-item-sub'));
      btn.addEventListener('click', () => onSelect?.(inst.id));
      box.append(btn);
    }
  }

  function renderStewardChips(box, card, inst) {
    if (!box) return;
    box.replaceChildren();
    const chips = [
      { label: '巡检状态', prompt: '巡检当前实例状态与最近产出是否正常' },
      { label: '诊断最近异常', prompt: '诊断本实例最近一次异常或慢轮次并给出预防建议' },
      { label: '每 1 小时跑一次', prompt: '把定时频率改成每 60 分钟自动跑一次' }
    ];
    if (card && Array.isArray(card.inputs) && card.inputs.length) {
      const enumInp = card.inputs.find((i) => Array.isArray(i.choices) && i.choices.length > 1);
      if (enumInp) {
        const curVal = (inst?.pending_inputs || inst?.active_inputs || {})[enumInp.key] || enumInp.default;
        const alt = enumInp.choices.find((c) => c !== curVal) || enumInp.choices[0];
        const altLabel = card.input_meta?.[enumInp.key]?.choice_labels?.[alt] || alt;
        chips.push({
          label: `下轮改「${altLabel.slice(0, 12)}」`,
          prompt: `把 ${enumInp.key} 热更新到 ${alt}`,
          testid: 'steward-chip-hotupdate'
        });
      }
    }
    chips.push({ label: '跑一轮', prompt: '立刻跑一轮' });
    for (const c of chips) {
      const btn = element('button', c.label, 'chip-btn');
      btn.type = 'button';
      btn.dataset.prompt = c.prompt;
      if (c.testid) btn.dataset.testid = c.testid;
      box.append(btn);
    }
  }

  function renderBriefingBanner(box, briefing, { onQuickPrompt, onAck } = {}) {
    if (!box) return;
    if (!briefing || briefing.acknowledged) {
      box.classList.add('hidden');
      box.replaceChildren();
      return;
    }
    box.classList.remove('hidden');
    box.classList.toggle('is-warn', briefing.severity === 'warning');
    box.replaceChildren();

    const sevMap = { critical: '严重异常', alert: '异常告警', warning: '预警提示', info: '值班提醒' };
    const head = element('div', '', 'briefing-head');
    head.append(
      element('span', `${sevMap[briefing.severity] || '异常'}${briefing.error_code ? ` · ${briefing.error_code}` : ''}`, 'briefing-title')
    );
    const ackBtn = element('button', '知道了', 'btn ghost xs');
    ackBtn.type = 'button';
    ackBtn.addEventListener('click', () => onAck?.());
    head.append(ackBtn);

    box.append(head, element('div', briefing.summary || '', 'briefing-body'));
    if (briefing.recommended_action) {
      box.append(element('div', `建议：${briefing.recommended_action}`, 'briefing-boundary'));
    }

    const actions = Array.isArray(briefing.suggested_quick_actions) ? briefing.suggested_quick_actions : [];
    if (actions.length) {
      const row = element('div', '', 'actions-row');
      for (const a of actions) {
        const btn = element('button', a.label, a.style === 'primary' ? 'btn primary xs' : 'btn soft xs');
        btn.type = 'button';
        btn.addEventListener('click', () => onQuickPrompt?.(a.prompt));
        row.append(btn);
      }
      box.append(row);
    }
  }

  function renderProposalCards(box, proposals, { onDecision } = {}) {
    if (!box) return;
    const pending = (Array.isArray(proposals) ? proposals : []).filter((p) => p && p.status === 'pending');
    if (!pending.length) {
      box.classList.add('hidden');
      box.replaceChildren();
      return;
    }
    box.classList.remove('hidden');
    box.replaceChildren();

    for (const p of pending) {
      const card = element('div', '', `proposal-card${p.risk_level === 'high' ? ' is-high' : ''}`);
      card.dataset.proposalId = p.proposal_id;
      const head = element('div', '', 'proposal-head');
      head.append(
        element('span', p.title, 'proposal-title'),
        element('span', p.risk_level === 'high' ? '需确认' : '预览', 'mini-badge accent')
      );
      card.append(head);
      if (p.summary) card.append(element('div', p.summary, 'small-note muted'));
      if (Array.isArray(p.diff_lines) && p.diff_lines.length) {
        const ul = element('ul', '', 'proposal-diff');
        for (const line of p.diff_lines) ul.append(element('li', line));
        card.append(ul);
      }
      const row = element('div', '', 'actions-row');
      const okBtn = element('button', '确认执行', 'btn primary xs');
      okBtn.type = 'button';
      okBtn.dataset.testid = 'proposal-confirm-btn';
      okBtn.addEventListener('click', () => onDecision?.(p, 'confirm'));
      const noBtn = element('button', '取消', 'btn ghost xs');
      noBtn.type = 'button';
      noBtn.dataset.testid = 'proposal-reject-btn';
      noBtn.addEventListener('click', () => onDecision?.(p, 'reject'));
      row.append(okBtn, noBtn);
      card.append(row);
      box.append(card);
    }
  }

  function renderStewardChatStream(box, messages, emptyHint = '直接提问，或点下方快捷指令开始。') {
    if (!box) return;
    box.replaceChildren();
    const list = Array.isArray(messages) ? messages : [];
    if (!list.length) {
      const welcome = element('div', '', 'sd-welcome-card');
      welcome.append(element('strong', 'AI 管家在线'), element('p', emptyHint));
      box.append(welcome);
      return;
    }
    for (const m of list) {
      const role = m.role === 'user' ? 'user' : 'assistant';
      let cls = `chat-bubble is-${role}`;
      if (m.boundary_denied) cls += ' is-denied';
      if (m.kind === 'briefing') cls += ' is-briefing';
      if (m.kind === 'reflection') cls += ' is-reflection';
      const bubble = element('div', '', cls);

      const meta = element('div', '', 'chat-bubble-meta');
      const roleLabel = role === 'user'
        ? '你'
        : (m.kind === 'briefing' ? '看门狗简报' : (m.kind === 'reflection' ? '周期复盘' : '管家'));
      meta.append(element('span', roleLabel));
      if (m.timestamp_epoch) meta.append(element('span', formatTime(m.timestamp_epoch)));
      if (m.boundary_denied) {
        meta.append(element('span', `已拦截 · ${m.denied_code || 'denied'}`, 'steward-badge'));
      } else if (m.executed_action) {
        meta.append(element('span', m.executed_action, 'mini-badge green'));
      }
      const bodyEl = element('div', '', 'chat-bubble-text');
      const cleanText = role === 'user' ? (m.text || '') : unwrapStewardMessageText(m.text || '');
      if (role === 'user') bodyEl.textContent = cleanText;
      else renderSimpleMarkdown(bodyEl, cleanText);
      bubble.append(meta, bodyEl);

      if (m.diagnosis) {
        const diag = element('div', '', 'steward-diag');
        diag.append(
          element('strong', `诊断（${m.diagnosis.severity}）`),
          element('div', m.diagnosis.summary || ''),
          element('div', `建议：${m.diagnosis.recommended_action || ''}`)
        );
        bubble.append(diag);
      }
      box.append(bubble);
    }
    box.scrollTop = box.scrollHeight;
  }

  /** 首页顶栏行内轻指标（替代占半屏的 4 个空大盒子） */
  function renderFleetWorkspace(els, overview, { onQuickPrompt } = {}) {
    const { summaryGrid, chipsBox } = els;
    const sum = overview?.summary || { total: 0, active: 0, attention: 0, active_briefings: 0 };
    if (summaryGrid) {
      summaryGrid.replaceChildren();
      const mk = (label, val, warn = false) => {
        const span = element('span', '', `tb-stat-chip${warn ? ' is-warn' : ''}`);
        span.append(element('strong', String(val)), document.createTextNode(label));
        return span;
      };
      summaryGrid.append(mk(' 房间', sum.total || 0), mk(' 运行中', sum.active || 0));
      if ((sum.attention || 0) > 0) summaryGrid.append(mk(' 需关注', sum.attention, true));
      if ((sum.active_briefings || 0) > 0) summaryGrid.append(mk(' 简报', sum.active_briefings, true));
    }
    if (chipsBox) {
      chipsBox.replaceChildren();
      const firstCard = (overview?.fleet?.available_cards || [])[0];
      const chips = [
        { label: '巡检全部房间', prompt: '巡检全部实例的运行状态' },
        { label: '汇总异常与漏跑', prompt: '汇总当前所有异常、漏跑和未读值班简报的实例' }
      ];
      if (firstCard) {
        chips.push({
          label: `建「${firstCard.title.split('·')[0].trim()}」定时房`,
          prompt: `用 ${firstCard.id} 新建实例「${firstCard.title.split('·')[0].trim()}自动值班」每 60 分钟`
        });
      }
      chips.push({ label: '联网搜最新动态', prompt: '联网搜索最新行业动态素材，供上游采集参考' });
      for (const c of chips) {
        const btn = element('button', c.label, 'chip-btn');
        btn.type = 'button';
        btn.addEventListener('click', () => onQuickPrompt?.(c.prompt));
        chipsBox.append(btn);
      }
    }
  }

  function renderEngineDriverList(box, drivers, selectedId, onPick) {
    if (!box) return;
    box.replaceChildren();
    const items = [
      ...(Array.isArray(drivers) ? drivers : []),
      { id: 'custom', display_name: '自定义命令', available: true, sandbox_note: '空白只读沙箱运行本地 CLI' }
    ];
    for (const d of items) {
      const btn = element('button', '', `driver-probe-card${d.id === selectedId ? ' active' : ''}`);
      btn.type = 'button';
      const head = element('div', '', 'driver-probe-head');
      head.append(
        element('span', d.display_name || d.id),
        element('span', d.id === 'custom' ? '自定义' : (d.available ? '✓ 就绪' : '未安装'), `mini-badge ${d.available ? 'green' : 'muted'}`)
      );
      btn.append(head, element('div', d.sandbox_note || '', 'muted small-note'));
      btn.addEventListener('click', () => onPick?.(d.id));
      box.append(btn);
    }
  }

  function renderStewardReply(els, reply) {
    const { box, sdkBadge, actionBadge, answerEl, diagBox } = els || {};
    if (!box) return;
    if (!reply) { box.classList.add('hidden'); return; }
    box.classList.remove('hidden');
    if (sdkBadge) sdkBadge.textContent = `${reply.sdk || ''}`;
    if (actionBadge) actionBadge.textContent = reply.boundary_denied ? `已拦截 · ${reply.denied_code || ''}` : `${reply.executed_action || ''}`;
    if (answerEl) answerEl.textContent = reply.answer || '';
    if (diagBox) diagBox.replaceChildren();
  }

  const exportsObj = {
    formatTime,
    formatDurationMs,
    formatTriggerShort,
    formatRemainingCountdown,
    extractRoundHeadline,
    renderInstanceList,
    renderStewardChips,
    renderStewardReply,
    renderBriefingBanner,
    renderProposalCards,
    renderStewardChatStream,
    renderFleetWorkspace,
    renderEngineDriverList
  };

  Object.defineProperty(exportsObj, '_helpers', {
    value: {
      element,
      formatTime,
      formatDurationMs,
      fmtBytes,
      isLikelyPath,
      basenameOf,
      makeCopyButton,
      formatTriggerShort,
      formatRemainingCountdown,
      unwrapStewardMessageText,
      extractRoundHeadline,
      extractRoundSubMeta,
      parseSrtPreview,
      renderSimpleMarkdown
    },
    enumerable: false,
    configurable: true
  });

  global.CFRuntimeInstancesImpl = exportsObj;
  if (typeof module !== 'undefined' && module.exports) {
    if (typeof require === 'function') require('./stage.js')(exportsObj);
    module.exports = exportsObj;
  }
})(typeof window !== 'undefined' ? window : globalThis);
