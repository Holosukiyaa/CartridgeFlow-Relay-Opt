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
    return new Date(epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false });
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
      box.append(element('p', '暂无长期实例，请在下方创建一个。', 'sb-hint'));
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
      const trigLabel = inst.trigger.kind === 'interval' ? `每 ${inst.trigger.interval_secs} 秒` : '手动/接口唤醒';
      const meta = element('div', `${inst.card_id} · ${trigLabel} · 已跑 ${inst.total_rounds} 轮 · 记忆 ${inst.memory_count} 条`, 'inst-item-meta');
      btn.append(top, meta);
      if (inst.has_pending_hot_update) {
        btn.append(element('span', '热更新待下一轮生效', 'hot-pill'));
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

  function renderPolicyAndMemory(els, detail, { STATES, onToast }) {
    const { policyGrid, memCount, memBox, logBox } = els;
    policyGrid.replaceChildren();
    const div = detail.policy?.division_summary;
    if (div) {
      const c1 = element('div', '', 'policy-cell');
      c1.append(element('strong', '1. 默认配置层'), element('div', `漏跑询问阈值：${div.default_config.missed_ask_threshold} 轮；自动重试上限：${div.default_config.max_auto_retries} 次`));
      const c2 = element('div', '', 'policy-cell');
      c2.append(element('strong', '2. 本机资源授权层'), element('div', div.resource_authority.execution_authorized ? '已获本机 bindings 授权运行' : '只读模式（未绑定运行权限）'));
      const c3 = element('div', '', 'policy-cell');
      c3.append(element('strong', '3. 作者业务要求层'), element('div', `开放热更新字段：${(div.business_requirement.open_inputs || []).join('、') || '无'}`));
      policyGrid.append(c1, c2, c3);
    }

    const rounds = detail.memory?.rounds || [];
    const vaultTag = detail.rolling_vault?.enabled
      ? ` · 滚动存证库（最近 ${detail.rolling_vault.max_slots || 32} 轮真实落盘）`
      : '';
    memCount.textContent = `${rounds.length} 轮独立记忆${vaultTag}`;
    memBox.replaceChildren();
    if (!rounds.length) {
      memBox.append(element('div', '本实例尚无执行记忆，点击「立刻触发一轮」开始积累。', 'muted'));
    } else {
      for (const r of [...rounds].reverse()) {
        const row = element('div', '', 'mem-row');
        const head = element('div', '', 'mem-row-head');
        const left = element('div', '', 'mem-row-left');
        left.append(element('span', `${r.round_id} · ${STATES[r.status] || r.status}`));
        if (r.integrity) {
          const evBadge = element('span', r.integrity === 'verified' ? '已落盘校验 · verified' : `未存证 · ${r.integrity}`, 'evidence-badge');
          evBadge.dataset.integrity = r.integrity;
          left.append(evBadge);
        }
        head.append(left, element('span', `${formatTime(r.timestamp_epoch)} (${r.trigger_reason})`, 'muted'));
        const outText = Array.isArray(r.outputs_summary)
          ? r.outputs_summary.map((o) => `${o.label}=${o.value}`).join(' | ')
          : JSON.stringify(r.outputs_summary);
        row.append(head, element('div', `输入：${JSON.stringify(r.inputs_used)} → 结果：${outText}`));
        if (r.record_path) {
          const recLine = element('div', '', 'mem-record-path');
          recLine.append(element('span', `存证路径：${r.record_path}`), makeCopyButton(r.record_path, '复制存证路径', onToast));
          row.append(recLine);
        }
        if (r.note) row.append(element('div', r.note, 'muted'));
        memBox.append(row);
      }
    }

    const logs = detail.logs || [];
    logBox.replaceChildren();
    if (!logs.length) {
      logBox.append(element('div', '暂无日志。', 'muted'));
    } else {
      for (const l of [...logs].reverse()) {
        logBox.append(element('div', `[${formatTime(l.timestamp_epoch)}] (${l.kind}) ${l.message}`, 'log-row'));
      }
    }
  }

  const exportsObj = {
    formatTime,
    renderInstanceList,
    renderStewardChips,
    renderStewardReply,
    renderPolicyAndMemory
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFRuntimeInstancesImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
