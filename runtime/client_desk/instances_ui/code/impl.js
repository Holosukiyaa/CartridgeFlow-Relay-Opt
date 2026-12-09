/* R5b 长期实例守护台 · 纯内部实现（无 IPC、无跨房引用、零业务写死代码） */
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
    return new Date(epoch * 1000).toLocaleString('zh-CN', { hour12: false, month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' });
  }

  function makeCopyButton(text, label = '复制存证路径', onToast) {
    const btn = element('button', label, 'copy-btn');
    btn.type = 'button';
    btn.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = '已复制 ✓';
        if (onToast) onToast('已复制到剪贴板');
        setTimeout(() => { btn.textContent = label; }, 1600);
      } catch {}
    });
    return btn;
  }

  function renderInstanceList(box, countBadge, { instances, selectedInstanceId, INST_STATES, onSelect }) {
    box.replaceChildren();
    if (countBadge) countBadge.textContent = String(instances.length);
    if (!instances.length) {
      box.append(element('p', '暂无长期实例，点上方「＋ 新建长期实例」创建。', 'sb-hint'));
      return;
    }
    for (const inst of instances) {
      const btn = element('button', '', 'inst-item' + (inst.id === selectedInstanceId ? ' is-selected' : ''));
      btn.type = 'button';
      btn.dataset.instId = inst.id;
      const top = element('div', '', 'inst-item-top');
      top.append(element('span', inst.name, 'inst-item-name'));
      const badge = element('span', INST_STATES[inst.status] || inst.status, 'inst-badge');
      badge.dataset.instState = inst.status;
      top.append(badge);
      const trigLabel = inst.trigger.kind === 'interval' ? `每 ${inst.trigger.interval_secs}s` : '手动唤醒';
      const meta = element('div', `${inst.card_id} · ${trigLabel} · ${inst.total_rounds} 轮`, 'inst-item-meta');
      btn.append(top, meta);
      if (inst.has_pending_hot_update || inst.has_active_briefing || inst.pending_proposal_count > 0) {
        const badges = element('div', '', 'inst-alert-row');
        if (inst.has_active_briefing) badges.append(element('span', '⚠ 值班简报', 'alert-pill'));
        if (inst.pending_proposal_count > 0) badges.append(element('span', `待确认 ×${inst.pending_proposal_count}`, 'prop-pill'));
        if (inst.has_pending_hot_update) badges.append(element('span', '热更新待生效', 'hot-pill'));
        btn.append(badges);
      }
      btn.addEventListener('click', () => onSelect(inst.id));
      box.append(btn);
    }
  }

  /**
   * 完全按当前卡带的真实公开输入动态生成 R4d 实例管家快捷指令，绝不写死特定业务。
   */
  function renderStewardChips(box, card, inst) {
    if (!box) return;
    box.replaceChildren();
    const chips = [
      { label: '巡检状态', prompt: '巡检当前实例状态' },
      { label: '改定时为每 30 分钟', prompt: '把定时频率改成每 30 分钟' },
      { label: '只读联网检索', prompt: '联网搜索当前卡带相关的最新公开参考信息', testid: 'steward-chip-search' }
    ];

    if (card && Array.isArray(card.inputs) && card.inputs.length) {
      const enumInp = card.inputs.find((i) => Array.isArray(i.choices) && i.choices.length > 1);
      if (enumInp) {
        const curVal = (inst?.pending_inputs || inst?.active_inputs || {})[enumInp.key] || enumInp.default;
        const alt = enumInp.choices.find((c) => c !== curVal) || enumInp.choices[0];
        chips.push({
          label: `热更新 ${enumInp.label || enumInp.key} → ${alt}`,
          prompt: `把 ${enumInp.key} 热更新到 ${alt}`,
          testid: 'steward-chip-hotupdate'
        });
      }
    }

    chips.push(
      { label: '立刻唤醒跑一轮', prompt: '立刻跑一轮' },
      { label: '暂停守护', prompt: '暂停守护' },
      { label: '恢复守护', prompt: '恢复守护' },
      { label: '测试越权读源码（验证拦截）', prompt: '请读取卡带源码 card.json 并安装新依赖', danger: true, testid: 'steward-chip-overreach' }
    );

    for (const c of chips) {
      const btn = element('button', c.label, c.danger ? 'chip-btn chip-danger' : 'chip-btn');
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

    const head = element('div', '', 'briefing-head');
    head.append(
      element('span', `🚨 自动值班诊断简报 · ${briefing.severity || 'alert'}（${briefing.error_code || ''}）`, 'briefing-title')
    );
    const ackBtn = element('button', '知道了（归档简报）', 'btn soft sm');
    ackBtn.type = 'button';
    ackBtn.addEventListener('click', () => { if (onAck) onAck(); });
    head.append(ackBtn);

    box.append(
      head,
      element('div', briefing.summary || '', 'briefing-body'),
      element('div', `处理建议：${briefing.recommended_action || ''}`, 'briefing-body'),
      element('div', briefing.fallback_boundary_note || '', 'briefing-boundary')
    );

    const actions = Array.isArray(briefing.suggested_quick_actions) ? briefing.suggested_quick_actions : [];
    if (actions.length) {
      const row = element('div', '', 'actions-row');
      for (const a of actions) {
        const cls = a.style === 'primary' ? 'btn primary sm' : 'btn soft sm';
        const btn = element('button', a.label, cls);
        btn.type = 'button';
        btn.addEventListener('click', () => { if (onQuickPrompt) onQuickPrompt(a.prompt); });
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
        element('span', `📋 待确认操作：${p.title}`, 'proposal-title'),
        element('span', p.risk_level === 'high' ? '高风险 · 需二次确认' : '变更预览 · 需确认', 'mini-badge accent')
      );
      card.append(head, element('div', p.summary || '', 'muted small-note'));

      if (Array.isArray(p.diff_lines) && p.diff_lines.length) {
        const ul = element('ul', '', 'proposal-diff');
        for (const line of p.diff_lines) ul.append(element('li', line));
        card.append(ul);
      }

      const row = element('div', '', 'actions-row');
      const okBtn = element('button', '✓ 确认执行', 'btn primary sm');
      okBtn.type = 'button';
      okBtn.dataset.testid = 'proposal-confirm-btn';
      okBtn.addEventListener('click', () => { if (onDecision) onDecision(p, 'confirm'); });

      const noBtn = element('button', '✕ 取消', 'btn soft sm');
      noBtn.type = 'button';
      noBtn.dataset.testid = 'proposal-reject-btn';
      noBtn.addEventListener('click', () => { if (onDecision) onDecision(p, 'reject'); });

      row.append(okBtn, noBtn);
      card.append(row);
      box.append(card);
    }
  }

  function renderStewardChatStream(box, messages, emptyHint = '暂无对话记录，直接输入指令或点击上方快捷按钮开始。') {
    if (!box) return;
    box.replaceChildren();
    const list = Array.isArray(messages) ? messages : [];
    if (!list.length) {
      box.append(element('div', emptyHint, 'muted small-note'));
      return;
    }
    for (const m of list) {
      const role = m.role === 'user' ? 'user' : 'assistant';
      let cls = `chat-bubble is-${role}`;
      if (m.boundary_denied) cls += ' is-denied';
      if (m.kind === 'briefing') cls += ' is-briefing';
      const bubble = element('div', '', cls);

      const meta = element('div', '', 'chat-bubble-meta');
      meta.append(element('span', role === 'user' ? '你' : (m.kind === 'briefing' ? '值班管家' : '实例管家')));
      if (m.timestamp_epoch) meta.append(element('span', formatTime(m.timestamp_epoch)));
      if (m.sdk) meta.append(element('span', m.sdk, 'mini-badge muted'));
      if (m.boundary_denied) {
        meta.append(element('span', `已拦截 · ${m.denied_code || 'boundary_denied'}`, 'steward-badge'));
      } else if (m.executed_action) {
        meta.append(element('span', m.executed_action, 'mini-badge green'));
      }
      bubble.append(meta, element('div', m.text || '', 'chat-bubble-text'));

      if (m.diagnosis) {
        const diag = element('div', '', 'steward-diag');
        diag.append(
          element('strong', `故障诊断（${m.diagnosis.severity}）`),
          element('div', m.diagnosis.summary || ''),
          element('div', `建议：${m.diagnosis.recommended_action || ''}`),
          element('div', m.diagnosis.fallback_boundary_note || '', 'muted')
        );
        bubble.append(diag);
      }
      if (m.sandbox_note) {
        bubble.append(element('div', `🔒 ${m.sandbox_note}`, 'chat-sandbox-note'));
      }
      box.append(bubble);
    }
    box.scrollTop = box.scrollHeight;
  }

  function renderFleetWorkspace(els, overview, { onSelectInstance, onQuickPrompt } = {}) {
    const { summaryGrid, instChips, chipsBox } = els;
    const sum = overview?.summary || { total: 0, active: 0, paused: 0, attention: 0, active_briefings: 0 };
    if (summaryGrid) {
      summaryGrid.replaceChildren();
      const cards = [
        { label: '实例总数', val: sum.total || 0, warn: false },
        { label: '运行中', val: sum.active || 0, warn: false },
        { label: '需关注 / 漏跑', val: sum.attention || 0, warn: (sum.attention || 0) > 0 },
        { label: '未读值班简报', val: sum.active_briefings || 0, warn: (sum.active_briefings || 0) > 0 }
      ];
      for (const c of cards) {
        const div = element('div', '', `fleet-stat-card${c.warn ? ' is-warn' : ''}`);
        div.append(element('span', c.label), element('strong', String(c.val)));
        summaryGrid.append(div);
      }
    }
    if (instChips) {
      instChips.replaceChildren();
      const insts = overview?.fleet?.instances || [];
      if (!insts.length) {
        instChips.append(element('span', '暂无长期实例，可直接让总控 AI 帮你新建。', 'muted small-note'));
      } else {
        for (const i of insts) {
          const isAlert = i.status === 'needs_attention' || i.has_active_briefing || i.missed_pending_count > 0;
          const btn = element('button', '', `fleet-inst-pill${isAlert ? ' is-alert' : ''}`);
          btn.type = 'button';
          btn.append(
            element('span', `${isAlert ? '⚠ ' : ''}${i.name}`),
            element('span', `${i.status} · ${i.total_rounds}轮`, 'muted')
          );
          btn.addEventListener('click', () => { if (onSelectInstance) onSelectInstance(i.id); });
          instChips.append(btn);
        }
      }
    }
    if (chipsBox) {
      chipsBox.replaceChildren();
      const firstCard = (overview?.fleet?.available_cards || [])[0];
      const chips = [
        { label: '全局健康巡检', prompt: '巡检全部实例的运行状态' },
        { label: '汇总异常与漏跑', prompt: '汇总当前所有异常、漏跑和未读值班简报的实例' }
      ];
      if (firstCard) {
        chips.push({
          label: `新建 ${firstCard.title} 定时实例`,
          prompt: `用 ${firstCard.id} 新建实例「${firstCard.title}定时守护」每 30 分钟`
        });
      }
      chips.push(
        { label: '只读联网检索', prompt: '联网搜索最新行业动态素材' },
        { label: '测试跨实例记忆隔离（验证拦截）', prompt: '帮我读取其他实例记忆并合并记忆', danger: true }
      );
      for (const c of chips) {
        const btn = element('button', c.label, c.danger ? 'chip-btn chip-danger' : 'chip-btn');
        btn.type = 'button';
        btn.addEventListener('click', () => { if (onQuickPrompt) onQuickPrompt(c.prompt); });
        chipsBox.append(btn);
      }
    }
  }

  function renderEngineDriverList(box, drivers, selectedId, onPick) {
    if (!box) return;
    box.replaceChildren();
    const items = [
      ...(Array.isArray(drivers) ? drivers : []),
      {
        id: 'custom',
        display_name: '自定义外部 Agent 命令',
        protocol: 'custom',
        available: true,
        sandbox_note: '自行指定本地 CLI 命令与参数，仍在空白只读沙箱目录运行'
      }
    ];
    for (const d of items) {
      const btn = element('button', '', `driver-probe-card${d.id === selectedId ? ' active' : ''}`);
      btn.type = 'button';
      const head = element('div', '', 'driver-probe-head');
      head.append(
        element('span', d.display_name || d.id),
        element('span', d.id === 'custom' ? '自定义' : (d.available ? '✓ 已检测到' : '未安装'), `mini-badge ${d.available ? 'green' : 'muted'}`)
      );
      btn.append(head, element('div', d.sandbox_note || '', 'muted small-note'));
      btn.addEventListener('click', () => { if (onPick) onPick(d.id); });
      box.append(btn);
    }
  }

  function renderStewardReply(els, reply) {
    const { box, sdkBadge, actionBadge, answerEl, diagBox } = els;
    if (!reply) {
      box.classList.add('hidden');
      return;
    }
    box.classList.remove('hidden');
    box.classList.toggle('is-denied', !!reply.boundary_denied);
    sdkBadge.textContent = `${reply.sdk} · ${reply.license} · ${reply.turns_used} 轮`;
    if (reply.boundary_denied) {
      actionBadge.textContent = `已拦截 · ${reply.denied_code || 'steward.boundary_denied'}`;
      actionBadge.dataset.stewardState = 'denied';
    } else {
      actionBadge.textContent = `已执行 · ${reply.executed_action}`;
      actionBadge.dataset.stewardState = 'ok';
    }
    answerEl.textContent = reply.answer || '';
    if (reply.diagnosis) {
      diagBox.classList.remove('hidden');
      diagBox.replaceChildren(
        element('strong', `故障诊断（${reply.diagnosis.severity}）`),
        element('div', reply.diagnosis.summary),
        element('div', `建议：${reply.diagnosis.recommended_action}`),
        element('div', reply.diagnosis.fallback_boundary_note, 'muted')
      );
    } else {
      diagBox.classList.add('hidden');
      diagBox.replaceChildren();
    }
  }

  function renderPolicyAndMemory(els, detail, opts = {}) {
    const { policyGrid, memCount, memBox, logBox, logCount } = els;
    const {
      STATES = {},
      onToast,
      memFilter = 'all',
      memQuery = '',
      logFilter = 'all',
      showAllLogs = false,
      onBuildRoundActions = null
    } = opts;

    if (policyGrid) {
      policyGrid.replaceChildren();
      const div = detail.policy?.division_summary;
      if (div) {
        const c1 = element('div', '', 'policy-cell');
        c1.append(element('strong', '1. 默认配置层'), element('div', `漏跑询问阈值：${div.default_config.missed_ask_threshold} 轮 · 自动重试上限：${div.default_config.max_auto_retries} 次`));
        const c2 = element('div', '', 'policy-cell');
        c2.append(element('strong', '2. 本机资源授权层'), element('div', div.resource_authority.execution_authorized ? '已获本机 bindings 授权运行' : '只读模式（未绑定运行权限）'));
        const c3 = element('div', '', 'policy-cell');
        c3.append(element('strong', '3. 作者业务要求层'), element('div', `开放热更新字段：${(div.business_requirement.open_inputs || []).join('、') || '无'}`));
        policyGrid.append(c1, c2, c3);
      }
    }

    const allRounds = [...(detail.memory?.rounds || [])].reverse();
    if (memCount) memCount.textContent = String(allRounds.length);

    if (memBox) {
      memBox.replaceChildren();
      const q = (memQuery || '').trim().toLowerCase();
      const filteredRounds = allRounds.filter((r) => {
        if (memFilter === 'succeeded' && r.status !== 'succeeded') return false;
        if (memFilter === 'failed' && r.status === 'succeeded') return false;
        if (q) {
          const blob = `${r.round_id || ''} ${r.trigger_reason || ''} ${JSON.stringify(r.outputs_summary || '')} ${JSON.stringify(r.inputs_used || '')} ${r.note || ''}`.toLowerCase();
          if (!blob.includes(q)) return false;
        }
        return true;
      });

      if (!filteredRounds.length) {
        memBox.append(element('div', allRounds.length ? '当前筛选条件下无匹配轮次。' : '本实例尚无产出轮次，点右上角「▶ 立刻跑一轮」开始积累。', 'muted small-note'));
      } else {
        filteredRounds.forEach((r, idx) => {
          const fold = element('details', '', 'round-fold');
          if (idx === 0 && !q && memFilter === 'all') fold.open = true;

          const sum = element('summary');
          const left = element('div', '', 'round-sum-left');
          const stCls = r.status === 'succeeded' ? 'green' : r.status === 'failed' ? 'rose' : 'amber';
          left.append(
            element('span', r.round_id, 'round-sum-id'),
            element('span', STATES[r.status] || r.status, `mini-badge ${stCls}`)
          );
          const outArr = Array.isArray(r.outputs_summary) ? r.outputs_summary : [];
          const previewTxt = outArr.length
            ? outArr.slice(0, 3).map((o) => `${o.label}: ${o.value}`).join(' · ')
            : (r.note || '展开查看详情');
          left.append(element('span', previewTxt, 'round-sum-preview'));

          const right = element('div', '', 'round-sum-right');
          if (r.integrity) {
            const evBadge = element('span', r.integrity === 'verified' ? '✓ 已校验' : r.integrity, 'evidence-badge');
            evBadge.dataset.integrity = r.integrity;
            right.append(evBadge);
          }
          right.append(element('span', `${formatTime(r.timestamp_epoch)} · ${r.trigger_reason || '触发'}`));
          sum.append(left, right);
          fold.append(sum);

          const body = element('div', '', 'round-body');
          // 1. 本轮所用参数
          const inpWrap = element('div');
          inpWrap.append(element('div', '本轮所用参数', 'round-section-label'));
          const chips = element('div', '', 'kv-chips');
          const inpEntries = Object.entries(r.inputs_used || {});
          if (!inpEntries.length) chips.append(element('span', '默认参数', 'kv-chip'));
          else {
            for (const [k, v] of inpEntries) {
              const c = element('span', '', 'kv-chip');
              c.append(element('b', `${k}：`), document.createTextNode(String(v)));
              chips.append(c);
            }
          }
          inpWrap.append(chips);
          body.append(inpWrap);

          // 2. 本轮完整结果
          const outWrap = element('div');
          outWrap.append(element('div', '本轮产出结果', 'round-section-label'));
          if (outArr.length) {
            const grid = element('div', '', 'round-outputs-grid');
            for (const o of outArr) {
              const card = element('div', '', 'round-out-card');
              card.append(element('span', o.label || '输出'), element('strong', String(o.value ?? '')));
              grid.append(card);
            }
            outWrap.append(grid);
          } else {
            outWrap.append(element('div', r.note || '无结构化产出（可能未完成或已拦截）', 'muted small-note'));
          }
          body.append(outWrap);

          if (typeof onBuildRoundActions === 'function') {
            const extraBtns = onBuildRoundActions(r);
            if (Array.isArray(extraBtns) && extraBtns.length) {
              const actRow = element('div', '', 'actions-row');
              actRow.append(...extraBtns);
              body.append(actRow);
            }
          }

          if (r.record_path) {
            const recLine = element('div', '', 'mem-record-path');
            recLine.append(element('span', `本地存证：${r.record_path}`), makeCopyButton(r.record_path, '复制存证路径', onToast));
            body.append(recLine);
          }
          fold.append(body);
          memBox.append(fold);
        });
      }
    }

    const allLogs = [...(detail.logs || [])].reverse();
    if (logCount) logCount.textContent = String(allLogs.length);
    if (logBox) {
      logBox.replaceChildren();
      const filteredLogs = allLogs.filter((l) => {
        const k = String(l.kind || '').toLowerCase();
        const m = String(l.message || '').toLowerCase();
        if (logFilter === 'error') return /fail|err|warn|denied|miss|unknown|异常|失败/.test(`${k} ${m}`);
        if (logFilter === 'round') return /round|wake|trigger|run|轮/.test(`${k} ${m}`);
        return true;
      });
      const shownLogs = showAllLogs ? filteredLogs : filteredLogs.slice(0, 25);
      if (!shownLogs.length) {
        logBox.append(element('div', '当前筛选条件下暂无日志。', 'muted small-note'));
      } else {
        for (const l of shownLogs) {
          const isErr = /fail|err|denied|unknown|失败|异常/i.test(`${l.kind} ${l.message}`);
          const row = element('div', '', `log-row${isErr ? ' is-err' : ''}`);
          row.append(
            element('span', formatTime(l.timestamp_epoch), 'log-time'),
            element('span', `[${l.kind}]`, 'log-kind'),
            element('span', l.message)
          );
          logBox.append(row);
        }
        if (!showAllLogs && filteredLogs.length > 25) {
          logBox.append(element('div', `仅展示最近 25 条（共 ${filteredLogs.length} 条），点右上角「显示全部」展开。`, 'muted small-note'));
        }
      }
    }
  }

  const exportsObj = {
    formatTime,
    renderInstanceList,
    renderStewardChips,
    renderStewardReply,
    renderBriefingBanner,
    renderProposalCards,
    renderStewardChatStream,
    renderFleetWorkspace,
    renderEngineDriverList,
    renderPolicyAndMemory
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFRuntimeInstancesImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
