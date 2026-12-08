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
      if (inst.has_pending_hot_update) {
        btn.append(element('span', '热更新待下轮生效', 'hot-pill'));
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
    renderPolicyAndMemory
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFRuntimeInstancesImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
