/* C3b5 AI 协同与全局拾取器 · 纯内部实现（无 IPC、无跨房引用、零业务写死提示词）
 * 职责：渲染默认现代 Agent 风格流式对话（折叠思考、实时工具卡、权限审批卡、结果血缘与回滚）、
 * 引擎/权限/会话断点续接栏、特调 CLI 终端启动面板、多模态参考附件槽与全局靶心拾取器。 */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function formatEpoch(epoch) {
    if (!epoch) return '';
    try {
      return new Date(epoch * 1000).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', hour12: false });
    } catch {
      return '';
    }
  }

  function statusMeta(status) {
    switch (status) {
      case 'ready': return { label: '已连接就绪', dot: 'green' };
      case 'running': return { label: '思考与执行中…', dot: 'indigo' };
      case 'starting': return { label: '正在拉起代理…', dot: 'amber' };
      case 'disconnected': return { label: '连接中断 · 可续接', dot: 'amber' };
      case 'error': return { label: '异常 · 可重试', dot: 'red' };
      case 'stopped': return { label: '已停止', dot: '' };
      default: return { label: '待启动', dot: '' };
    }
  }

  function renderDriverSelect(selectEl, drivers, activeDriverId) {
    if (!selectEl) return;
    selectEl.replaceChildren();
    (drivers || []).forEach((item) => {
      const m = item.manifest || item;
      const avail = item.available !== false;
      const opt = document.createElement('option');
      opt.value = m.id;
      const badge = m.id === 'antigravity' ? '⭐ ' : (m.kind === 'builtin' ? '⚡ ' : '');
      const state = avail ? (m.kind === 'acp' ? 'ACP' : m.kind === 'stream_json' ? '流式' : m.kind === 'builtin' ? '默认' : 'CLI') : '未安装';
      opt.textContent = `${badge}${m.name} (${state})`;
      if (!avail) opt.disabled = false; // 允许选中查看安装提示或切换
      selectEl.append(opt);
    });
    if (activeDriverId) selectEl.value = activeDriverId;
  }

  function renderSessionBar(barEl, disconnectEl, { session, activeDriver, pendingTurn, sessionsCount }, cb) {
    if (barEl) {
      barEl.replaceChildren();
      const st = statusMeta(pendingTurn ? 'running' : (session?.status || 'idle'));
      const left = el('div', '', 'session-bar-left');
      left.append(
        el('i', '', `dot ${st.dot}`),
        el('span', session ? `${st.label}` : '就绪', 'session-status-txt')
      );
      if (session?.native_session_id) {
        const shortId = String(session.native_session_id).slice(0, 7);
        const idBtn = el('button', `#${shortId}`, 'session-id-pill');
        idBtn.type = 'button';
        idBtn.title = '查看或切换历史会话 (/sessions)';
        idBtn.addEventListener('click', () => cb.onRunSlash?.('/sessions'));
        left.append(idBtn);
      }

      const right = el('div', '', 'session-bar-acts');
      const histBtn = el('button', `🗂 ${sessionsCount || 0}`, 'mini-act-btn');
      histBtn.type = 'button';
      histBtn.title = '查看本卡带与驱动原生历史会话 (/sessions)';
      histBtn.addEventListener('click', () => cb.onRunSlash?.('/sessions'));
      right.append(histBtn);

      if (session) {
        if (session.status === 'disconnected' || session.status === 'error' || session.status === 'stopped') {
          const rBtn = el('button', '↺', 'mini-act-btn accent');
          rBtn.type = 'button';
          rBtn.title = '断点续接当前会话';
          rBtn.addEventListener('click', () => cb.onResumeSession(session.session_id));
          right.append(rBtn);
        }
        const forkBtn = el('button', '⑂', 'mini-act-btn');
        forkBtn.type = 'button';
        forkBtn.title = '结合当前实验分支分叉一条独立代理会话';
        forkBtn.addEventListener('click', () => cb.onForkSession(session.session_id));
        right.append(forkBtn);
      }
      const newBtn = el('button', '＋', 'mini-act-btn');
      newBtn.type = 'button';
      newBtn.title = `使用当前引擎新建会话（共 ${sessionsCount || 0} 条记录）`;
      newBtn.addEventListener('click', () => cb.onNewSession());
      right.append(newBtn);

      barEl.append(left, right);
    }

    if (disconnectEl) {
      const showBanner = Boolean(session && (session.status === 'disconnected' || session.status === 'error'));
      disconnectEl.classList.toggle('hidden', !showBanner);
      disconnectEl.replaceChildren();
      if (showBanner) {
        const msg = el('div', '', 'disconnect-msg');
        const stepHint = session.last_step_id ? ` · 上次停在 ${session.last_step_id}` : '';
        msg.append(
          el('strong', `⚠ 会话已中断${stepHint}`),
          el('span', session.last_error || '服务端重启或进程退出，保留了原会话检查点。')
        );
        const acts = el('div', '', 'disconnect-acts');
        const resumeBtn = el('button', '↺ 一键断点续接', 'btn xs primary');
        resumeBtn.type = 'button';
        resumeBtn.addEventListener('click', () => cb.onResumeSession(session.session_id));
        const switchBtn = el('button', '换引擎交接', 'btn xs soft');
        switchBtn.type = 'button';
        switchBtn.addEventListener('click', () => cb.onOpenDriversModal());
        acts.append(resumeBtn, switchBtn);
        disconnectEl.append(msg, acts);
      }
    }
  }

  function renderAgentTimeline(scrollEl, { messages, liveTurn, pendingPermissions }, cb) {
    if (!scrollEl) return;
    scrollEl.replaceChildren();

    const list = Array.isArray(messages) ? messages : [];
    if (!list.length && !liveTurn && !(pendingPermissions || []).length) {
      const empty = el('div', '', 'agent-empty-state');
      empty.append(
        el('strong', '✨ AI 原生卡带设计台已就绪'),
        el('p', '直接输入需求，或敲 / 调出额度、会话、账号、模型与驱动命令；底部操控栏可随时免重启切换驱动与模型，支持拖拽右缘调宽、折叠或一键全屏沉浸对话。')
      );
      scrollEl.append(empty);
      return;
    }

    list.forEach((m) => {
      const roleCls = m.role === 'user' ? 'from-user' : (m.role === 'system' ? 'from-system' : (m.cls || 'from-agent'));
      const card = el('div', '', `chat-msg ${roleCls}`);
      const meta = el('div', '', 'chat-meta');
      meta.append(
        el('strong', m.sender || (m.role === 'user' ? '我' : 'Agent')),
        el('span', m.time || formatEpoch(m.epoch))
      );
      card.append(meta);

      if (m.thinking && String(m.thinking).trim()) {
        const details = document.createElement('details');
        details.className = 'thinking-box';
        details.append(
          el('summary', `💭 思考过程（${String(m.thinking).length} 字 · 点击展开）`),
          el('pre', m.thinking, 'thinking-pre')
        );
        card.append(details);
      }

      if (m.tool_name) {
        const tPill = el('div', '', `tool-pill is-${m.tool_status || 'completed'}`);
        tPill.append(el('code', m.tool_name), el('span', m.tool_status || 'done'));
        card.append(tPill);
      }

      if (m.text) {
        const body = el('div', m.text, 'chat-text');
        card.append(body);
      }

      if (m.rich_card && typeof m.rich_card === 'object') {
        const rc = renderRichCard(m.rich_card, cb);
        if (rc) card.append(rc);
      }

      if (Array.isArray(m.attachments) && m.attachments.length) {
        const attRow = el('div', '', 'msg-att-row');
        m.attachments.forEach((a) => {
          attRow.append(el('span', `📎 ${a.label || a.path}`, 'msg-att-chip'));
        });
        card.append(attRow);
      }

      const stepId = m.step_id || m.stepId;
      const trialId = m.trial_id || m.trialId;
      const rollbackRef = m.rollback_ref || m.rollbackRef;
      if (stepId || trialId || rollbackRef) {
        const acts = el('div', '', 'chat-actions');
        if (stepId) {
          const jBtn = el('button', `定位到 ${stepId}`, 'chat-jump');
          jBtn.type = 'button';
          jBtn.addEventListener('click', () => cb.onFocusStep(stepId));
          acts.append(jBtn);
        }
        if (trialId && cb.onFocusTrial) {
          const tBtn = el('button', `🧪 查看 ${trialId}`, 'chat-jump');
          tBtn.type = 'button';
          tBtn.addEventListener('click', () => cb.onFocusTrial(trialId, stepId));
          acts.append(tBtn);
        }
        if (rollbackRef && cb.onRollback) {
          const rBtn = el('button', `↺ 一键回滚至 ${rollbackRef.commitId}`, 'chat-rollback');
          rBtn.type = 'button';
          rBtn.addEventListener('click', () => cb.onRollback(rollbackRef.branchId, rollbackRef.commitId));
          acts.append(rBtn);
        }
        card.append(acts);
      }
      scrollEl.append(card);
    });

    // 实时流式输出卡片（思考 + 工具调用 + 增量文本）
    if (liveTurn) {
      const liveCard = el('div', '', 'chat-msg from-agent is-streaming');
      const meta = el('div', '', 'chat-meta');
      meta.append(el('strong', `${liveTurn.sender || 'Agent'} · 正在执行`), el('span', 'LIVE', 'live-badge'));
      liveCard.append(meta);

      if (liveTurn.thinking) {
        const det = document.createElement('details');
        det.className = 'thinking-box';
        det.open = false;
        det.append(
          el('summary', `💭 思考中（${liveTurn.thinking.length} 字）…`),
          el('pre', liveTurn.thinking, 'thinking-pre')
        );
        liveCard.append(det);
      }

      if (Array.isArray(liveTurn.tools) && liveTurn.tools.length) {
        const tWrap = el('div', '', 'live-tools-wrap');
        liveTurn.tools.forEach((tc) => {
          const pill = el('div', '', `tool-pill is-${tc.status || 'in_progress'}`);
          pill.append(el('code', tc.title || tc.tool_name || 'tool'), el('span', tc.status || 'running'));
          tWrap.append(pill);
        });
        liveCard.append(tWrap);
      }

      liveCard.append(el('div', liveTurn.text || '正在等待代理响应…', 'chat-text streaming-cursor'));
      scrollEl.append(liveCard);
    }

    // 待审批的 ACP 权限请求卡片
    (pendingPermissions || []).forEach((perm) => {
      const pCard = el('div', '', 'perm-card');
      pCard.append(
        el('strong', `🛡 权限确认：${perm.title || perm.tool_name}`),
        perm.description ? el('pre', String(perm.description).slice(0, 260), 'picked-ctx-code') : el('div', '外部代理请求执行上述受控动作。', 'opt-help')
      );
      const btnRow = el('div', '', 'perm-actions');
      const opts = Array.isArray(perm.options) && perm.options.length
        ? perm.options
        : [
            { optionId: 'allow_once', name: '允许本次', kind: 'allow_once' },
            { optionId: 'reject_once', name: '拒绝', kind: 'reject_once' }
          ];
      opts.forEach((o) => {
        const isReject = String(o.kind || '').includes('reject');
        const btn = el('button', o.name || o.optionId, `btn xs ${isReject ? 'soft' : 'primary'}`);
        btn.type = 'button';
        btn.addEventListener('click', () => cb.onReplyPermission(perm.session_id, perm.request_id, isReject ? null : o.optionId));
        btnRow.append(btn);
      });
      pCard.append(btnRow);
      scrollEl.append(pCard);
    });

    scrollEl.scrollTop = scrollEl.scrollHeight;
  }

  function renderCliPanel(paneEl, { activeDriver, session, terminalSpec }, cb) {
    if (!paneEl) return;
    paneEl.replaceChildren();
    const m = activeDriver?.manifest || {};
    const canTerminal = Boolean(m.supports_terminal);

    const card = el('div', '', 'cli-card');
    card.append(
      el('strong', `⌨ 原生 CLI 终端托管 · ${m.name || '未选择驱动'}`),
      el('p', canTerminal
        ? 'CF 已自动生成零污染会话级配置文件（挂好 author-mcp 10 工具、卡带工作区与断点续接参数），绝不修改你的全局 CLI 配置。'
        : '当前选中的是内置极简引擎，无外部 CLI；请在上方下拉框切换为 Antigravity (agy) / Claude Code / Codex 后即可一键启动特调终端。', 'opt-help')
    );

    if (canTerminal) {
      const acts = el('div', '', 'cli-act-row');
      const popBtn = el('button', '▶ 一键弹出特调原生终端', 'btn sm primary');
      popBtn.type = 'button';
      popBtn.disabled = !activeDriver?.available;
      popBtn.addEventListener('click', () => cb.onLaunchExternalTerminal(true));

      const genBtn = el('button', '刷新启动命令', 'btn sm soft');
      genBtn.type = 'button';
      genBtn.addEventListener('click', () => cb.onLaunchExternalTerminal(false));
      acts.append(popBtn, genBtn);
      card.append(acts);

      if (terminalSpec?.command_line) {
        card.append(
          el('div', terminalSpec.resuming ? `↺ 自动带入断点续接（${terminalSpec.native_session_id}）` : '✨ 新会话零污染特调命令', 'pill'),
          el('pre', terminalSpec.command_line, 'cli-cmd-pre')
        );
        const copyBtn = el('button', '复制完整启动命令', 'btn xs soft');
        copyBtn.type = 'button';
        copyBtn.addEventListener('click', () => {
          if (navigator.clipboard?.writeText) {
            navigator.clipboard.writeText(terminalSpec.command_line).then(() => {
              copyBtn.textContent = '✓ 已复制';
              setTimeout(() => { copyBtn.textContent = '复制完整启动命令'; }, 1200);
            }).catch(() => {});
          }
        });
        card.append(copyBtn);
      }

      if (session?.native_session_id) {
        card.append(el('div', `当前绑定原生会话：${session.native_session_id}`, 'opt-help'));
      }
      card.append(el('div', '提示：在弹出终端里改完插槽/跑完 cf_step_trial，右侧画布与试跑台会通过 author-mcp 实时亮灯同步。', 'cli-tip'));
    }
    paneEl.append(card);
  }

  function renderComposerChips(slotEl, { step, draftState, unresolvedCount }, onPickPrompt) {
    if (!slotEl) return;
    slotEl.replaceChildren();
    const chips = [
      step ? `分析步骤 ${step.id} 并用 cf_step_trial 跑一次验真` : '梳理当前卡带结构与插槽清单',
      unresolvedCount > 0 ? `查看未解决的 ${unresolvedCount} 条人类批注并修复` : '打开运行台视角预览交付界面'
    ];
    const openInputs = (draftState?.view_inputs || []).filter((v) => v.public);
    if (openInputs.length) {
      chips.splice(1, 0, `锁死参数「${openInputs[0].label || openInputs[0].key}」`);
    }
    chips.forEach((txt) => {
      const b = el('button', txt, 'quick-chip');
      b.type = 'button';
      b.addEventListener('click', () => onPickPrompt(txt));
      slotEl.append(b);
    });
  }

  function renderPickedSlot(slotEl, pickedContext, onClear) {
    if (!slotEl) return;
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

  function renderAttachmentsSlot(slotEl, { attachments, annotationIds }, cb) {
    if (!slotEl) return;
    const atts = attachments || [];
    const anns = annotationIds || [];
    if (!atts.length && !anns.length) {
      slotEl.classList.add('hidden');
      slotEl.replaceChildren();
      return;
    }
    slotEl.classList.remove('hidden');
    slotEl.replaceChildren();
    anns.forEach((aid) => {
      const chip = el('span', '', 'attach-chip is-ann');
      chip.append(el('span', `📌 批注 ${aid}`));
      const x = el('button', '×', 'chip-x');
      x.type = 'button';
      x.addEventListener('click', () => cb.onRemoveAnnotation(aid));
      chip.append(x);
      slotEl.append(chip);
    });
    atts.forEach((att, idx) => {
      const chip = el('span', '', 'attach-chip');
      chip.append(el('span', `📎 ${att.label || att.path}`));
      const x = el('button', '×', 'chip-x');
      x.type = 'button';
      x.addEventListener('click', () => cb.onRemoveAttachment(idx));
      chip.append(x);
      slotEl.append(chip);
    });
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

  function renderRichCard(rc, cb) {
    const kind = rc?.kind;
    if (!kind) return null;
    const box = el('div', '', 'rich-card');

    if (kind === 'usage_card') {
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `📊 ${rc.driver_name || rc.driver_id || '驱动'} · 配额与订阅`));
      if (rc.tier_name) head.append(el('span', rc.tier_name, 'rich-tier-pill'));
      box.append(head);

      if (rc.error) {
        box.append(el('div', `⚠ ${rc.error}`, 'opt-help'));
      }
      if (rc.note) {
        box.append(el('div', rc.note, 'opt-help'));
      }

      const groups = Array.isArray(rc.groups) ? rc.groups : [];
      groups.forEach((g) => {
        const grp = el('div', '', 'quota-group');
        grp.append(el('div', g.name || 'Model Group', 'quota-group-name'));
        (g.buckets || []).forEach((b) => {
          const frac = typeof b.remaining_fraction === 'number' ? Math.max(0, Math.min(1, b.remaining_fraction)) : 1;
          const pct = Math.round(frac * 100);
          const tone = pct <= 20 ? 'is-low' : (pct <= 55 ? 'is-mid' : 'is-high');
          const bEl = el('div', '', 'quota-bucket');
          const row = el('div', '', 'quota-bucket-row');
          row.append(el('span', b.name || b.window || 'Quota'), el('strong', `${pct}% 剩余`));
          const track = el('div', '', 'quota-bar-track');
          const fill = el('div', '', `quota-bar-fill ${tone}`);
          fill.style.width = `${pct}%`;
          track.append(fill);
          bEl.append(row, track);
          if (b.description) bEl.append(el('div', b.description, 'quota-reset'));
          grp.append(bEl);
        });
        box.append(grp);
      });

      if (rc.context_size > 0) {
        const usedPct = Math.min(100, Math.round((rc.context_used / rc.context_size) * 100));
        const grp = el('div', '', 'quota-group');
        grp.append(el('div', '当前会话上下文窗口', 'quota-group-name'));
        const row = el('div', '', 'quota-bucket-row');
        row.append(
          el('span', `${Number(rc.context_used).toLocaleString()} / ${Number(rc.context_size).toLocaleString()} tokens`),
          el('strong', `${usedPct}% 已用`)
        );
        const track = el('div', '', 'quota-bar-track');
        const fill = el('div', '', `quota-bar-fill ${usedPct > 80 ? 'is-low' : 'is-high'}`);
        fill.style.width = `${usedPct}%`;
        track.append(fill);
        grp.append(row, track);
        box.append(grp);
      }

      const acts = el('div', '', 'rich-actions');
      const refBtn = el('button', '🔄 刷新额度', 'mini-act-btn');
      refBtn.type = 'button';
      refBtn.addEventListener('click', () => cb.onRunSlash?.('/usage'));
      acts.append(refBtn);
      if (rc.can_login) {
        const loginBtn = el('button', '🔐 登入/切号', 'mini-act-btn');
        loginBtn.type = 'button';
        loginBtn.addEventListener('click', () => cb.onRunSlash?.('/login'));
        acts.append(loginBtn);
      }
      if (rc.can_logout) {
        const outBtn = el('button', '🚪 登出账号', 'mini-act-btn');
        outBtn.type = 'button';
        outBtn.addEventListener('click', () => cb.onRunSlash?.('/logout'));
        acts.append(outBtn);
      }
      box.append(acts);
      return box;
    }

    if (kind === 'sessions_card') {
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `🗂 会话历史 · ${rc.driver_name || ''}`));
      box.append(head);

      const cfList = Array.isArray(rc.cf_sessions) ? rc.cf_sessions : [];
      if (cfList.length) {
        box.append(el('div', `本卡带 CF 会话（${cfList.length}）`, 'config-group-lbl'));
        const listBox = el('div', '', 'sess-list-box');
        cfList.forEach((s) => {
          const row = el('div', '', 'sess-row-item');
          const info = el('div', '', 'sess-row-info');
          info.append(
            el('div', s.title || s.session_id, 'sess-row-title'),
            el('div', `${s.driver_id} · ${s.status} · ${s.message_count || 0} 条`, 'sess-row-meta')
          );
          const btn = el('button', s.session_id === rc.active_session_id ? '当前' : '↺ 续接', `mini-act-btn ${s.session_id === rc.active_session_id ? '' : 'accent'}`);
          btn.type = 'button';
          btn.disabled = s.session_id === rc.active_session_id;
          btn.addEventListener('click', () => cb.onResumeSession?.(s.session_id));
          row.append(info, btn);
          listBox.append(row);
        });
        box.append(listBox);
      }

      const natList = Array.isArray(rc.native_sessions) ? rc.native_sessions : [];
      if (natList.length) {
        box.append(el('div', `驱动原生历史会话（${natList.length}）`, 'config-group-lbl'));
        const listBox = el('div', '', 'sess-list-box');
        natList.forEach((s) => {
          const nid = s.sessionId || s.id || '';
          const row = el('div', '', 'sess-row-item');
          const info = el('div', '', 'sess-row-info');
          info.append(
            el('div', s.title || '(untitled)', 'sess-row-title'),
            el('div', `${String(nid).slice(0, 12)}… · ${s.updatedAt || ''}`, 'sess-row-meta')
          );
          const btn = el('button', '↺ 接管续接', 'mini-act-btn accent');
          btn.type = 'button';
          btn.addEventListener('click', () => cb.onAttachNativeSession?.(rc.driver_id, nid, s.title || ''));
          row.append(info, btn);
          listBox.append(row);
        });
        box.append(listBox);
      }
      return box;
    }

    if (kind === 'config_card') {
      const meta = rc.session_meta || {};
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `🧠 ${rc.driver_name || ''} · 实时模型与模式切换`));
      if (meta.tier_name) head.append(el('span', meta.tier_name, 'rich-tier-pill'));
      box.append(head);
      if (rc.note) box.append(el('div', rc.note, 'opt-help'));

      const models = Array.isArray(meta.available_models) ? meta.available_models : [];
      if (models.length) {
        const grp = el('div', '', 'config-group');
        grp.append(el('div', `模型（当前：${meta.current_model_id || '默认'}）`, 'config-group-lbl'));
        const row = el('div', '', 'config-pills-row');
        models.forEach((m) => {
          const mid = m.modelId || m.value || '';
          const b = el('button', m.name || mid, `config-pill-btn${mid === meta.current_model_id ? ' active' : ''}`);
          b.type = 'button';
          b.addEventListener('click', () => cb.onSetSessionConfig?.('model', null, mid));
          row.append(b);
        });
        grp.append(row);
        box.append(grp);
      }

      const thoughtOpt = (meta.config_options || []).find((o) => o.id === 'thought_level');
      if (thoughtOpt && Array.isArray(thoughtOpt.options)) {
        const grp = el('div', '', 'config-group');
        grp.append(el('div', `思考深度（当前：${thoughtOpt.currentValue || ''}）`, 'config-group-lbl'));
        const row = el('div', '', 'config-pills-row');
        thoughtOpt.options.forEach((o) => {
          const b = el('button', o.name || o.value, `config-pill-btn${o.value === thoughtOpt.currentValue ? ' active' : ''}`);
          b.type = 'button';
          b.addEventListener('click', () => cb.onSetSessionConfig?.('config', 'thought_level', o.value));
          row.append(b);
        });
        grp.append(row);
        box.append(grp);
      }

      const modes = Array.isArray(meta.available_modes) ? meta.available_modes : [];
      if (modes.length) {
        const grp = el('div', '', 'config-group');
        grp.append(el('div', `执行模式（当前：${meta.current_mode_id || 'default'}）`, 'config-group-lbl'));
        const row = el('div', '', 'config-pills-row');
        modes.forEach((m) => {
          const b = el('button', m.name || m.id, `config-pill-btn${m.id === meta.current_mode_id ? ' active' : ''}`);
          b.type = 'button';
          b.title = m.description || '';
          b.addEventListener('click', () => cb.onSetSessionConfig?.('mode', null, m.id));
          row.append(b);
        });
        grp.append(row);
        box.append(grp);
      }
      return box;
    }

    if (kind === 'auth_card') {
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `${rc.action === 'login' ? '🔐 官方账号登入' : '🚪 账号登出'} · ${rc.driver_name || ''}`));
      box.append(head);
      if (rc.detail) box.append(el('div', rc.detail, 'opt-help'));
      if (rc.note) box.append(el('div', rc.note, 'opt-help'));
      if (rc.launch_error) box.append(el('div', `⚠ ${rc.launch_error}`, 'opt-help'));
      if (rc.command_line) box.append(el('pre', rc.command_line, 'cli-cmd-pre'));
      const acts = el('div', '', 'rich-actions');
      if (rc.action === 'logout' && rc.can_login) {
        const b = el('button', '🔐 重新登入账号', 'mini-act-btn accent');
        b.type = 'button';
        b.addEventListener('click', () => cb.onRunSlash?.('/login'));
        acts.append(b);
      }
      const uBtn = el('button', '📊 查看额度 (/usage)', 'mini-act-btn');
      uBtn.type = 'button';
      uBtn.addEventListener('click', () => cb.onRunSlash?.('/usage'));
      acts.append(uBtn);
      box.append(acts);
      return box;
    }

    if (kind === 'status_card') {
      const meta = rc.session_meta || {};
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `🩺 ${rc.driver_name || ''} · 状态总览`));
      if (meta.tier_name) head.append(el('span', meta.tier_name, 'rich-tier-pill'));
      box.append(head);
      const lines = [
        `驱动类型：${rc.driver_kind || ''} · 卡带：${rc.card_id || ''} (${rc.branch_name || 'main'})`,
        meta.current_model_id ? `当前模型：${meta.current_model_id}` : null,
        meta.current_mode_id ? `执行模式：${meta.current_mode_id}` : null,
        meta.context_size > 0 ? `上下文窗口：${Number(meta.context_used || 0).toLocaleString()} / ${Number(meta.context_size).toLocaleString()} tokens` : null,
        rc.auth_status_text ? `认证状态：${rc.auth_status_text}` : null
      ].filter(Boolean);
      box.append(el('div', lines.join('\n'), 'chat-text'));
      return box;
    }

    if (kind === 'help_card') {
      box.append(el('strong', `❓ ${rc.driver_name || ''} · 全部可用 / 指令`));
      const all = [...(rc.host_commands || []), ...(rc.agent_commands || [])];
      const row = el('div', '', 'config-pills-row');
      all.forEach((c) => {
        const b = el('button', `${c.icon || '/'} /${c.name}`, 'config-pill-btn');
        b.type = 'button';
        b.title = c.description || '';
        b.addEventListener('click', () => cb.onPickSlashCommand?.(c));
        row.append(b);
      });
      box.append(row);
      return box;
    }
    return null;
  }

  function renderSlashPalette(elBox, { items, selectedIdx }, onPick) {
    if (!elBox) return;
    const list = Array.isArray(items) ? items : [];
    if (!list.length) {
      elBox.classList.add('hidden');
      elBox.replaceChildren();
      return;
    }
    elBox.classList.remove('hidden');
    elBox.replaceChildren();

    let lastScope = null;
    list.forEach((item, idx) => {
      if (item.scope !== lastScope) {
        lastScope = item.scope;
        elBox.append(el(
          'div',
          item.scope === 'host' ? '⚙ 宿主直执行命令（零 Token · 额度/账号/会话/模型）' : '⚡ 驱动原生 Agent 命令（走当前会话）',
          'slash-group-hdr'
        ));
      }
      const btn = el('button', '', `slash-item${idx === selectedIdx ? ' is-active' : ''}`);
      btn.type = 'button';
      btn.setAttribute('role', 'option');
      btn.append(el('span', item.icon || '/', 'slash-item-ico'));
      const body = el('div', '', 'slash-item-body');
      const top = el('div', '', 'slash-item-top');
      top.append(
        el('span', `/${item.name}`, 'slash-item-cmd'),
        el('span', item.scope === 'host' ? '本地直执行' : 'Agent 原生', 'slash-item-tag')
      );
      body.append(top, el('span', item.description || '', 'slash-item-desc'));
      btn.append(body);
      btn.addEventListener('mousedown', (ev) => {
        ev.preventDefault();
        if (onPick) onPick(item);
      });
      elBox.append(btn);
    });
  }

  function renderSdkMetaBar(_rowEl, modelSelectEl, usageBtnEl, { sessionMeta, activeDriver }) {
    if (!modelSelectEl) return;
    const models = Array.isArray(sessionMeta?.available_models) ? sessionMeta.available_models : [];
    const cur = sessionMeta?.current_model_id || '';
    modelSelectEl.replaceChildren();
    if (models.length) {
      modelSelectEl.disabled = false;
      models.forEach((m) => {
        const opt = document.createElement('option');
        opt.value = m.modelId || m.value || '';
        opt.textContent = m.name || opt.value;
        modelSelectEl.append(opt);
      });
      if (cur) modelSelectEl.value = cur;
    } else {
      modelSelectEl.disabled = true;
      const opt = document.createElement('option');
      opt.value = '';
      opt.textContent = activeDriver?.manifest?.kind === 'acp'
        ? '模型：发消息/新建会话后加载'
        : `模型：由 ${activeDriver?.manifest?.name || '当前引擎'} 托管`;
      modelSelectEl.append(opt);
    }
    if (usageBtnEl) {
      usageBtnEl.textContent = sessionMeta?.tier_name ? `📊 ${sessionMeta.tier_name.replace('Google AI ', '')}` : '📊 额度';
    }
  }

  function renderChatList(scrollEl, messages, _channelFilter, cb) {
    renderAgentTimeline(scrollEl, { messages, liveTurn: null, pendingPermissions: [] }, cb);
  }

  const exportsObj = {
    renderDriverSelect,
    renderSessionBar,
    renderAgentTimeline,
    renderRichCard,
    renderSlashPalette,
    renderSdkMetaBar,
    renderCliPanel,
    renderChatList,
    renderComposerChips,
    renderPickedSlot,
    renderAttachmentsSlot,
    createGlobalPicker
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorStewardHubImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
