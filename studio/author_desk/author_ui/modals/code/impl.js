/* C3b4 版本分支与独立浮层 · 纯内部实现（无 IPC、无跨房引用、零业务写死代码） */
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

  function buildModalHead(title, badgeText, onClose) {
    const head = el('div', '', 'modal-head');
    const h3 = el('h3', title);
    if (badgeText) h3.append(el('span', badgeText, 'pill'));
    const closeBtn = el('button', '×', 'close-x');
    closeBtn.type = 'button';
    closeBtn.addEventListener('click', onClose);
    head.append(h3, closeBtn);
    return head;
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
        : '任意外部 Agent 接入下方 MCP 配置后，其新增插槽、改边界与打包动作都会实时同步到左侧联动流与当前画布。')
    );
    container.append(banner);

    const mcpJson = JSON.stringify(status?.mcp_config || {}, null, 2);
    const pre = el('pre', mcpJson, 'raw-json-pre');
    const btnRow = el('div', '', 'top-right');
    const copyCfgBtn = el('button', '复制 MCP 配置 JSON', 'btn sm primary');
    copyCfgBtn.type = 'button';
    copyCfgBtn.addEventListener('click', () => copyText(mcpJson, copyCfgBtn));
    const quickPrompt = '请先调用 cf_desk_overview 摸清当前 CartridgeFlow 设计台打开的卡带、三档自由度与插槽清单，再按我的需求通过 cf_slot_read / cf_slot_upsert / cf_draft_update / cf_validate_and_export 完成修改与打包。';
    const copyPromptBtn = el('button', '复制空白 AI 上手口令', 'btn sm soft');
    copyPromptBtn.type = 'button';
    copyPromptBtn.addEventListener('click', () => copyText(quickPrompt, copyPromptBtn));
    btnRow.append(copyCfgBtn, copyPromptBtn);
    container.append(pre, btnRow);

    const actions = Array.isArray(agent.recent_actions) ? agent.recent_actions : [];
    if (actions.length) {
      const list = el('ul', '', 'agent-log-list');
      actions.slice(0, 8).forEach((act) => {
        const li = el('li', '', act.ok ? 'is-ok' : 'is-err');
        const t = act.epoch ? new Date(act.epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false }) : '';
        li.append(el('span', t, 'agent-log-time'), el('code', act.tool, 'agent-log-tool'), el('span', act.summary || '', 'agent-log-msg'));
        list.append(li);
      });
      container.append(list);
    }
  }

  // 1. 轻量「运行台视角」WYSIWYG 实时镜像
  function renderRuntimeMirrorModal(boxEl, state, cb) {
    const { draftState, stepMeta } = state;
    const steps = draftState?.card?.steps || [];
    const inputs = draftState?.view_inputs || [];
    const openInputs = inputs.filter((i) => i.public);
    const lockedInputs = inputs.filter((i) => !i.public);
    const enabledGates = steps
      .map((s) => ({ step: s, gate: draftState.gates?.[s.id] }))
      .filter((x) => x.gate?.enabled);

    boxEl.append(buildModalHead(
      '👁 运行台视角 · 交付给使用者的真实界面镜像',
      `实时同步 · ${openInputs.length} 项开放 · ${enabledGates.length} 处干预口`,
      cb.closeModal
    ));

    const body = el('div', '', 'modal-body');
    const frame = el('div', '', 'mirror-frame');

    const chrome = el('div', '', 'mirror-chrome');
    const dots = el('div', '', 'mirror-dots');
    dots.append(el('i'), el('i'), el('i'), el('strong', `CartridgeFlow 运行台 · ${draftState.card.title || draftState.card.id}`, 'mirror-win-title'));
    chrome.append(dots, el('span', '使用者视角（无内部源码、仅见公开项）', 'pill'));
    frame.append(chrome);

    const mb = el('div', '', 'mirror-body');

    const stepper = el('div', '', 'mirror-stepper');
    steps.forEach((s, idx) => {
      const m = stepMeta?.[s.id] || {};
      const stEl = el('div', '', 'ms-step');
      stEl.append(el('span', String(idx + 1).padStart(2, '0'), 'wc-num'), document.createTextNode(m.title || s.id));
      stepper.append(stEl);
      if (idx < steps.length - 1) {
        const conn = el('div', '', 'ms-conn');
        const g = draftState.gates?.[s.id];
        if (g?.enabled) conn.append(el('span', `✋ ${g.label}`, 'ms-gate'));
        stepper.append(conn);
      }
    });
    mb.append(stepper);

    const cols = el('div', '', 'mirror-cols');

    const formCard = el('div', '', 'mirror-card');
    formCard.append(el('h4', '使用者开跑前看到的选项'));
    if (!openInputs.length) {
      formCard.append(el('div', '当前全部参数都被作者锁死，使用者打开即可「一键运行」。', 'mirror-locked-bar'));
    } else {
      openInputs.forEach((inp) => {
        const f = el('div', '', 'field');
        f.append(el('label', inp.label || inp.key));
        if (Array.isArray(inp.choices) && inp.choices.length) {
          const sel = document.createElement('select');
          sel.className = 'ctrl';
          inp.choices.forEach((c) => { const o = el('option', String(c)); o.value = String(c); sel.append(o); });
          sel.value = String(inp.default ?? inp.choices[0]);
          f.append(sel);
        } else {
          const input = document.createElement('input');
          input.className = 'ctrl';
          input.value = String(inp.default ?? '');
          f.append(input);
        }
        formCard.append(f);
      });
    }
    if (lockedInputs.length) {
      formCard.append(el('div', `🔒 已由作者锁死（运行台隐藏）：${lockedInputs.map((i) => `${i.label || i.key}=${i.default}`).join(' · ')}`, 'mirror-locked-bar'));
    }

    const gateCard = el('div', '', 'mirror-card');
    gateCard.append(el('h4', `运行期暂停干预口（已开启 ${enabledGates.length} 处）`));
    if (!enabledGates.length) {
      gateCard.append(el('div', '当前全流程直通：使用者点击运行后自动执行直至产出与本地存证。', 'mirror-locked-bar'));
    } else {
      enabledGates.forEach(({ step, gate }) => {
        const gBox = el('div', '', 'opt-card');
        const activePerms = (gate.perms || []).filter((p) => p.on);
        gBox.append(
          el('strong', `✋ ${stepMeta?.[step.id]?.title || step.id} 完成后暂停 · ${gate.label}`),
          el('p', activePerms.length ? `允许动作：${activePerms.map((p) => p.label).join('；')}` : '仅人工确认放行。', 'opt-help'),
          el('div', `兜底策略：${gate.timeoutPolicy}`, 'pill')
        );
        gateCard.append(gBox);
      });
    }

    cols.append(formCard, gateCard);
    mb.append(cols);
    frame.append(mb);
    body.append(frame);
    boxEl.append(body);

    const foot = el('div', '', 'modal-foot');
    const backBtn = el('button', '返回设计台继续打磨', 'btn primary');
    backBtn.type = 'button';
    backBtn.addEventListener('click', cb.closeModal);
    foot.append(el('span', '修改画布「开放/锁死」或连线「✋ 干预口」后，此处实时同步。', 'opt-help'), backBtn);
    boxEl.append(foot);
  }

  // 2. Figma 风格版本分支与无损回滚浮层
  function renderBranchesModal(boxEl, state, cb) {
    const store = state.branchStore;
    if (!store) return;
    const viewingBranch = store.branches.find((b) => b.id === (state.viewingBranchId || store.activeBranchId)) || store.branches[0];

    boxEl.append(buildModalHead('🌿 版本分支与无损回滚', `${store.branches.length} 条分支`, cb.closeModal));
    const body = el('div', '', 'modal-body no-pad');
    const split = el('div', '', 'split-pane-modal');

    const left = el('div', '', 'branch-sidebar');
    const bsHead = el('div', '', 'bs-head');
    const newBrBtn = el('button', '+ 新建实验分支', 'btn sm primary');
    newBrBtn.type = 'button';
    newBrBtn.addEventListener('click', () => cb.onCreateBranch());
    bsHead.append(el('strong', '分支列表'), newBrBtn);

    const bsList = el('div', '', 'bs-list');
    store.branches.forEach((b) => {
      const item = el('button', '', `br-item${b.id === viewingBranch.id ? ' viewing' : ''}${b.isMain ? '' : ' is-fork'}`);
      item.type = 'button';
      const top = el('div', '', 'br-item-top');
      top.append(
        el('span', `${b.isMain ? '🌿' : '↳'} ${b.name}`),
        b.id === store.activeBranchId ? el('span', '当前', 'pill') : el('span', `${b.commits.length} 版`, 'muted')
      );
      const meta = el('div', '', 'br-item-meta');
      meta.append(el('span', b.createdBy || ''), el('span', b.createdAt || ''));
      item.append(top, meta);
      item.addEventListener('click', () => cb.onViewBranch(b.id));
      bsList.append(item);
    });
    left.append(bsHead, bsList);

    const right = el('div', '', 'timeline-pane');
    const topBar = el('div', '', 'tl-branch-bar');
    const info = el('div');
    info.append(
      el('strong', `${viewingBranch.isMain ? '主线分支' : '实验分支'}：${viewingBranch.name}`),
      el('div', viewingBranch.parentBranch ? `分叉自 ${viewingBranch.parentBranch} (${viewingBranch.parentCommitId})` : '主交付基线', 'opt-help')
    );
    const barActs = el('div', '', 'top-right');
    const snapBtn = el('button', '📸 手动存快照', 'btn sm soft');
    snapBtn.type = 'button';
    snapBtn.addEventListener('click', () => cb.onManualSnapshot());
    barActs.append(snapBtn);
    if (!viewingBranch.isMain) {
      const mergeBtn = el('button', '⤝ 合并回 main', 'btn sm primary');
      mergeBtn.type = 'button';
      mergeBtn.addEventListener('click', () => cb.onMergeBranchToMain(viewingBranch.id));
      barActs.append(mergeBtn);
    }
    topBar.append(info, barActs);
    right.append(topBar);

    const list = el('div', '', 'tl-list');
    (viewingBranch.commits || []).forEach((c) => {
      const isCur = viewingBranch.id === store.activeBranchId && c.id === store.activeCommitId;
      const card = el('div', '', `commit-card${isCur ? ' is-current' : ''}`);
      card.append(el('span', '', 'commit-node'));
      const top = el('div', '', 'commit-top');
      const leftMeta = el('div', '', 'top-left');
      leftMeta.append(el('span', c.id, 'branch-ver-tag'), el('strong', c.title), el('span', c.actor, `actor-tag ${c.actorKind || ''}`));
      const rightMeta = el('div', '', 'top-right');
      rightMeta.append(el('span', c.time, 'opt-help'));
      if (!isCur) {
        const rb = el('button', '↺ 恢复此版本', 'btn xs soft');
        rb.type = 'button';
        rb.addEventListener('click', () => cb.onRollbackCommit(viewingBranch.id, c.id));
        rightMeta.append(rb);
      } else {
        rightMeta.append(el('span', '当前画布', 'pill'));
      }
      top.append(leftMeta, rightMeta);
      card.append(top);
      if (Array.isArray(c.changes) && c.changes.length) {
        const diff = el('div', '', 'commit-diff-list');
        c.changes.forEach((ch) => diff.append(el('span', ch, 'diff-chip')));
        card.append(diff);
      }
      list.append(card);
    });
    right.append(list);

    split.append(left, right);
    body.append(split);
    boxEl.append(body);
  }

  // 3. 双栏设置浮层（含可插拔代理驱动 SDK 管理）
  function renderSettingsModal(boxEl, state, cb) {
    const { settings, settingsTab, providerPresets, agentStatus, agentDrivers, activeDriverId } = state;
    const activeTab = settingsTab || 'drivers';

    boxEl.append(buildModalHead('⚙ 设计台设置与代理 SDK', '本机持久化生效', cb.closeModal));
    const body = el('div', '', 'modal-body no-pad');
    const split = el('div', '', 'split-pane-modal');

    const nav = el('nav', '', 'sp-nav');
    nav.append(el('div', 'AI 原生代理与驱动', 'sp-nav-group'));
    [
      ['drivers', '🧩 代理驱动 / 更换 SDK'],
      ['llm', '🤖 默认兜底引擎 API'],
      ['mcp', '🔌 外部 MCP 桥接中心']
    ].forEach(([k, label]) => {
      const b = el('button', label, `sp-nav-btn${activeTab === k ? ' active' : ''}`);
      b.type = 'button';
      b.addEventListener('click', () => cb.onSetSettingsTab(k));
      nav.append(b);
    });
    nav.append(el('div', '工作区偏好', 'sp-nav-group'));
    [['appearance', '🎨 外观与排版'], ['policy', '🌿 分支策略']].forEach(([k, label]) => {
      const b = el('button', label, `sp-nav-btn${activeTab === k ? ' active' : ''}`);
      b.type = 'button';
      b.addEventListener('click', () => cb.onSetSettingsTab(k));
      nav.append(b);
    });

    const content = el('div', '', 'sp-content');
    if (activeTab === 'drivers') {
      content.append(
        el('h4', '可插拔 AI 代理驱动（relay.agent-driver/1）', 'sp-section-title'),
        el('p', '只保留 1 套内置默认兜底引擎，随时一键热切换本机 Antigravity (agy) / Claude Code / Codex / 自定义 CLI 或 SDK，切换时自动附带跨引擎交接单且零污染全局配置。', 'sp-section-desc')
      );

      const listCard = el('div', '', 'set-card');
      const headRow = el('div', '', 'tl-branch-bar');
      headRow.append(el('h4', '1. 已探测驱动清单'));
      const refBtn = el('button', '↻ 重新探测本机 CLI', 'btn xs soft');
      refBtn.type = 'button';
      refBtn.addEventListener('click', () => cb.onRefreshDrivers());
      headRow.append(refBtn);
      listCard.append(headRow);

      const dGrid = el('div', '', 'driver-list-grid');
      (agentDrivers || []).forEach((item) => {
        const m = item.manifest || {};
        const isCurrent = m.id === activeDriverId;
        const card = el('div', '', `driver-card${isCurrent ? ' is-current' : ''}${item.available ? '' : ' is-missing'}`);
        const top = el('div', '', 'driver-card-top');
        const titleBox = el('div');
        titleBox.append(
          el('strong', `${m.name || m.id} `),
          el('span', m.vendor || '', 'opt-help')
        );
        const badges = el('div', '', 'driver-badges');
        badges.append(el('span', String(m.kind || '').toUpperCase(), 'pill'));
        if (m.supports_image) badges.append(el('span', '图片直传', 'pill'));
        if (m.supports_resume) badges.append(el('span', '断点续接', 'pill'));
        if (m.supports_fork) badges.append(el('span', '分支分叉', 'pill'));
        if (m.supports_terminal) badges.append(el('span', 'CLI终端', 'pill'));
        top.append(titleBox, badges);

        card.append(
          top,
          el('div', m.description || '', 'opt-help'),
          el('div', item.resolved_path ? `${item.status_hint} · ${item.resolved_path}` : item.status_hint, 'mono-break driver-path')
        );

        const acts = el('div', '', 'driver-card-acts');
        const useBtn = el('button', isCurrent ? '✓ 当前正在使用' : '切换为此驱动（带交接单）', `btn xs ${isCurrent ? 'soft' : 'primary'}`);
        useBtn.type = 'button';
        useBtn.disabled = isCurrent || !item.available;
        useBtn.addEventListener('click', () => cb.onSwitchDriver(m.id));
        acts.append(useBtn);

        if (item.is_custom) {
          const delBtn = el('button', '删除自定义驱动', 'btn xs soft');
          delBtn.type = 'button';
          delBtn.addEventListener('click', () => cb.onDeleteCustomDriver(m.id));
          acts.append(delBtn);
        }
        card.append(acts);
        dGrid.append(card);
      });
      listCard.append(dGrid);
      content.append(listCard);

      // 2. 开放自定义 Driver SDK 注册表单
      const customCard = el('div', '', 'set-card');
      customCard.append(
        el('h4', '2. 接入自定义代理 CLI / SDK（开放 Driver SDK 规范）'),
        el('p', '填写任意支持 ACP / stream-json / PTY 的代理 CLI 或 Python SDK Sidecar，保存后立刻持久化至 <runs_root>-sessions/drivers/ 并可一键切换。', 'opt-help')
      );
      const fg = el('div', '', 'field-grid');
      const mkField = (label, placeholder, defaultVal, full) => {
        const f = el('div', '', `field${full ? ' full' : ''}`);
        f.append(el('label', label));
        const input = document.createElement('input');
        input.className = 'ctrl';
        input.placeholder = placeholder;
        input.value = defaultVal || '';
        f.append(input);
        fg.append(f);
        return input;
      };
      const idIn = mkField('驱动 ID（英文标识）', 'my_opencode', '');
      const nameIn = mkField('显示名称', 'OpenCode / 自建 Agent SDK', '');
      const kindField = el('div', '', 'field');
      kindField.append(el('label', '接入协议类型'));
      const kindSel = document.createElement('select');
      kindSel.className = 'ctrl';
      [
        ['acp', 'ACP v1（双向 stdio JSON-RPC，推荐）'],
        ['stream_json', 'NDJSON 流式（stream-json）'],
        ['pty_only', '纯 CLI 终端（外弹原生终端）'],
        ['sdk_sidecar', '自定义语言 SDK Sidecar']
      ].forEach(([v, l]) => { const o = el('option', l); o.value = v; kindSel.append(o); });
      kindField.append(kindSel);
      fg.append(kindField);
      const exeIn = mkField('可执行程序名或绝对路径', 'opencode 或 C:\\path\\to\\agent.exe', '');
      const argsIn = mkField('协议启动参数（空格分隔）', 'acp --stdio', 'acp --stdio', true);
      const resumeIn = mkField('续接参数名（可选）', '--resume', '--resume', false);
      const descIn = mkField('简短说明', '自定义卡带设计代理', '', false);
      customCard.append(fg);

      const saveRow = el('div', '', 'ping-bar');
      const saveBtn = el('button', '+ 保存自定义驱动并探测', 'btn sm primary');
      saveBtn.type = 'button';
      saveBtn.addEventListener('click', () => {
        const splitArgs = (s) => s.trim() ? s.trim().split(/\s+/) : [];
        const k = kindSel.value;
        cb.onSaveCustomDriver({
          schema: 'relay.agent-driver/1',
          id: idIn.value.trim(),
          name: nameIn.value.trim() || idIn.value.trim(),
          vendor: 'Custom SDK',
          description: descIn.value.trim() || '用户自定义可插拔代理驱动',
          kind: k,
          executable: exeIn.value.trim(),
          fallback_paths: [],
          acp_args: k === 'acp' ? splitArgs(argsIn.value) : [],
          stream_args: k === 'stream_json' ? splitArgs(argsIn.value) : [],
          pty_args: k === 'pty_only' ? splitArgs(argsIn.value) : [],
          resume_flag: resumeIn.value.trim() || null,
          system_prompt_flag: null,
          mcp_injection: k === 'acp' ? 'acp_native' : 'mcp_config_file',
          system_prompt_mode: k === 'acp' ? 'acp_meta_append' : 'bootstrap_turn',
          supports_resume: Boolean(resumeIn.value.trim()),
          supports_fork: k === 'acp',
          supports_image: k === 'acp',
          supports_terminal: true,
          safe_tune_extra_args: [],
          card_dev_extra_args: []
        });
      });
      saveRow.append(el('span', '符合 relay.agent-driver/1 契约，支持零污染会话挂载。', 'opt-help'), saveBtn);
      customCard.append(saveRow);
      content.append(customCard);
    } else if (activeTab === 'llm') {
      content.append(
        el('h4', '大模型接口与中转站配置', 'sp-section-title'),
        el('p', '支持 OpenAI 兼容中转站、DeepSeek、Anthropic、本地 Ollama 或自定义接口。', 'sp-section-desc')
      );
      const pCard = el('div', '', 'set-card');
      pCard.append(el('h4', '1. 协议与中转预设'));
      const pGrid = el('div', '', 'provider-grid');
      Object.entries(providerPresets || {}).forEach(([k, p]) => {
        const b = el('button', '', `provider-card${settings.provider === k ? ' active' : ''}`);
        b.type = 'button';
        b.append(el('strong', p.name), el('span', p.sub));
        b.addEventListener('click', () => cb.onSelectProviderPreset(k));
        pGrid.append(b);
      });
      pCard.append(pGrid);
      content.append(pCard);

      const cCard = el('div', '', 'set-card');
      cCard.append(el('h4', '2. 接口地址、API Key 与模型 ID'));
      const fg = el('div', '', 'field-grid');

      const fProto = el('div', '', 'field');
      fProto.append(el('label', '请求协议'));
      const protoSel = document.createElement('select');
      protoSel.className = 'ctrl';
      [['openai_chat', 'OpenAI Chat (/chat/completions)'], ['anthropic', 'Anthropic (/messages)']].forEach(([v, l]) => {
        const o = el('option', l); o.value = v; protoSel.append(o);
      });
      protoSel.value = settings.protocol || 'openai_chat';
      protoSel.addEventListener('change', () => cb.onUpdateSetting('protocol', protoSel.value));
      fProto.append(protoSel);

      const fModel = el('div', '', 'field');
      fModel.append(el('label', '模型 ID'));
      const modelIn = document.createElement('input');
      modelIn.className = 'ctrl';
      modelIn.value = settings.model || '';
      modelIn.addEventListener('change', () => cb.onUpdateSetting('model', modelIn.value.trim()));
      const chips = el('div', '', 'chip-row');
      (providerPresets?.[settings.provider]?.models || []).forEach((m) => {
        const mc = el('button', m, `mini-chip${settings.model === m ? ' active' : ''}`);
        mc.type = 'button';
        mc.addEventListener('click', () => cb.onUpdateSetting('model', m, true));
        chips.append(mc);
      });
      fModel.append(modelIn, chips);

      const fUrl = el('div', '', 'field full');
      fUrl.append(el('label', 'Base URL（含 /v1）'));
      const urlIn = document.createElement('input');
      urlIn.className = 'ctrl';
      urlIn.value = settings.baseUrl || '';
      urlIn.placeholder = 'https://api.your-relay.com/v1';
      urlIn.addEventListener('change', () => cb.onUpdateSetting('baseUrl', urlIn.value.trim()));
      fUrl.append(urlIn);

      const fKey = el('div', '', 'field full');
      fKey.append(el('label', 'API Key（仅存本机）'));
      const keyRow = el('div', '', 'input-group');
      const keyIn = document.createElement('input');
      keyIn.className = 'ctrl';
      keyIn.type = settings.showApiKey ? 'text' : 'password';
      keyIn.value = settings.apiKey || '';
      keyIn.placeholder = 'sk-...';
      keyIn.addEventListener('change', () => cb.onUpdateSetting('apiKey', keyIn.value.trim()));
      const eyeBtn = el('button', settings.showApiKey ? '隐藏' : '显示', 'btn sm soft');
      eyeBtn.type = 'button';
      eyeBtn.addEventListener('click', () => cb.onUpdateSetting('showApiKey', !settings.showApiKey, true));
      keyRow.append(keyIn, eyeBtn);
      fKey.append(keyRow);

      fg.append(fProto, fModel, fUrl, fKey);
      cCard.append(fg);

      const ping = el('div', '', 'ping-bar');
      const pingBtn = el('button', '测试中转连通性', 'btn sm primary');
      pingBtn.type = 'button';
      pingBtn.addEventListener('click', () => cb.onTestLlmConnection());
      ping.append(el('span', settings.pingState?.text || '未检测', 'opt-help'), pingBtn);
      cCard.append(ping);
      content.append(cCard);
    } else if (activeTab === 'mcp') {
      content.append(
        el('h4', '外部 Agent MCP 实时桥接中心（C3c）', 'sp-section-title'),
        el('p', '粘贴下方 MCP 配置到外部 AI 客户端，其改槽与打包动作将实时联动画布。', 'sp-section-desc')
      );
      const hubHost = el('div', '', 'set-card');
      renderAgentHub(hubHost, agentStatus || { connected: false, mcp_config: {}, agent: {} });
      content.append(hubHost);
    } else if (activeTab === 'appearance') {
      content.append(el('h4', '外观主题与排版', 'sp-section-title'));
      const tCard = el('div', '', 'set-card');
      const tGrid = el('div', '', 'theme-cards');
      [['warm', '暖纸编辑风', '#f5f5f3', '#f9f9f7'], ['pure', '纯白极简', '#fcfcfd', '#f7f8fa'], ['dark', '深邃夜间', '#1e2028', '#181920']].forEach(([id, name, c1, c2]) => {
        const b = el('button', '', `theme-card${settings.theme === id ? ' active' : ''}`);
        b.type = 'button';
        const sw = el('div', '', 'theme-swatch');
        const s1 = el('div'); s1.style.background = c1;
        const s2 = el('div'); s2.style.background = c2;
        sw.append(s1, s2);
        b.append(sw, el('strong', name));
        b.addEventListener('click', () => cb.onUpdateSetting('theme', id, true));
        tGrid.append(b);
      });
      tCard.append(tGrid);

      const gridRow = el('label', '', 'switch-row');
      const gInfo = el('div');
      gInfo.append(el('strong', '画布点阵网格'), el('small', '关闭后画布呈纯色暖纸底'));
      const gChk = document.createElement('input');
      gChk.type = 'checkbox';
      gChk.checked = settings.showCanvasGrid !== false;
      gChk.addEventListener('change', () => cb.onUpdateSetting('showCanvasGrid', gChk.checked, true));
      gridRow.append(gInfo, gChk);
      tCard.append(gridRow);

      const szField = el('div', '', 'field');
      szField.append(el('label', '基础字号'));
      const szSel = document.createElement('select');
      szSel.className = 'ctrl';
      [['12px', '紧凑 12px'], ['13px', '标准 13px'], ['14px', '舒展 14px']].forEach(([v, l]) => {
        const o = el('option', l); o.value = v; szSel.append(o);
      });
      szSel.value = settings.fontSize || '13px';
      szSel.addEventListener('change', () => cb.onUpdateSetting('fontSize', szSel.value, true));
      szField.append(szSel);
      tCard.append(szField);
      content.append(tCard);
    } else {
      content.append(el('h4', '分支保护策略', 'sp-section-title'));
      const pCard = el('div', '', 'set-card');
      const sw1 = el('label', '', 'switch-row');
      const d1 = el('div');
      d1.append(el('strong', 'AI / 外部 MCP 改稿前自动留存快照'), el('small', '确保主线底稿随时可一键回滚'));
      const c1 = document.createElement('input');
      c1.type = 'checkbox';
      c1.checked = settings.autoBranchOnAi !== false;
      c1.addEventListener('change', () => cb.onUpdateSetting('autoBranchOnAi', c1.checked, true));
      sw1.append(d1, c1);
      pCard.append(sw1);
      content.append(pCard);
    }

    split.append(nav, content);
    body.append(split);
    boxEl.append(body);
  }

  // 4. 一键部署到运行台 & 分享导出浮层（直连真实 C1 / C2a / C3a IPC）
  function renderExportModal(boxEl, state, cb) {
    const { draftState, lastValidation, lastExport, lastDeploy, deployModalTab } = state;
    const activeTab = deployModalTab || 'deploy';
    boxEl.append(buildModalHead('🚀 部署到运行台 · 或导出分享包', 'C1 + C2a 真实校验', cb.closeModal));
    const body = el('div', '', 'modal-body');

    const tabs = el('div', '', 'rail-channel-tabs');
    tabs.style.gridTemplateColumns = '1fr 1fr';
    [
      ['deploy', '🚀 一键部署到本机运行台（自用推荐）'],
      ['share', '📦 导出分享包（发给别人用 · 可锁死参数）']
    ].forEach(([tid, tlbl]) => {
      const b = el('button', tlbl, activeTab === tid ? 'active' : '');
      b.type = 'button';
      b.addEventListener('click', () => cb.onSetDeployTab?.(tid));
      tabs.append(b);
    });
    body.append(tabs);

    const valBox = el('div', '', 'result-card hidden');
    const expBox = el('div', '', 'result-card hidden');
    if (lastValidation) renderValidationResult(valBox, lastValidation);

    if (activeTab === 'deploy') {
      const hero = el('div', '', 'deploy-hero');
      hero.append(
        el('strong', `把「${draftState.card.title || draftState.card.id}」一键部署到本机运行台`),
        el('p', '校验通过后自动同步脚本、外挂仓（Motion Lab 等）与 bindings.json 到同级运行台工作区（runtime.json），自用无需反复折腾开放/锁死或手动搬运文件。')
      );
      body.append(hero);

      const metaCard = el('div', '', 'set-card');
      const fg = el('div', '', 'field-grid');
      const fTitle = el('div', '', 'field');
      fTitle.append(el('label', '在运行台显示的卡带名称'));
      const tIn = document.createElement('input');
      tIn.className = 'ctrl';
      tIn.value = draftState.card.title || '';
      tIn.addEventListener('input', () => cb.onUpdateDraftMeta({ title: tIn.value }));
      fTitle.append(tIn);

      const fNote = el('div', '', 'field');
      fNote.append(el('label', '给运行台实例管家的提示（可选）'));
      const nIn = document.createElement('input');
      nIn.className = 'ctrl';
      nIn.value = draftState.steward_note || '';
      nIn.placeholder = '例如：每天早上 8 点跑，优先关注大模型发布…';
      nIn.addEventListener('input', () => cb.onUpdateDraftMeta({ stewardNote: nIn.value }));
      fNote.append(nIn);
      fg.append(fTitle, fNote);
      metaCard.append(fg);
      body.append(metaCard);

      if (lastDeploy) {
        expBox.classList.remove('hidden', 'is-ok', 'is-err');
        expBox.classList.add(lastDeploy.ok ? 'is-ok' : 'is-err');
        if (lastDeploy.ok) {
          const d = lastDeploy.data || {};
          expBox.replaceChildren(
            el('strong', `✓ 已成功部署到本机运行台（共 ${d.files_count || 0} 个文件 · 运行台当前 ${d.cards_total || 1} 张卡带）`),
            el('div', `运行台配置：${d.runtime_config || ''}`, 'mono-break'),
            el('div', `卡带指纹：${d.digest || ''}`, 'mono-break'),
            el('div', '现在打开或刷新运行台（relay-runtime / serve-runtime）即可手动运行或创建定时守护实例。')
          );
        } else {
          expBox.replaceChildren(
            el('strong', `✗ 部署失败`),
            el('div', lastDeploy.error?.message || '请先修正卡带规则错误')
          );
        }
      }
      body.append(valBox, expBox);
      boxEl.append(body);

      const foot = el('div', '', 'modal-foot');
      const resetBtn = el('button', '↺ 重置底稿', 'btn sm soft');
      resetBtn.type = 'button';
      resetBtn.addEventListener('click', () => cb.onResetDraft());
      const rightActs = el('div', '', 'top-right');
      const valBtn = el('button', '规则校验', 'btn');
      valBtn.type = 'button';
      valBtn.addEventListener('click', () => cb.onRunValidate(valBox));
      const depBtn = el('button', '🚀 立即部署到运行台', 'btn primary');
      depBtn.type = 'button';
      depBtn.addEventListener('click', () => cb.onRunDeployToRuntime?.(valBox, expBox));
      rightActs.append(valBtn, depBtn);
      foot.append(resetBtn, rightActs);
      boxEl.append(foot);
      return;
    }

    // Tab 2: 导出分享包（把开放/锁死参数边界放在真正需要“发给别人用”的这一步！）
    const metaCard = el('div', '', 'set-card');
    metaCard.append(el('h4', '1. 分享前确认参数边界（勾选即对他人锁死默认值）'));
    const inputs = draftState.view_inputs || [];
    if (inputs.length) {
      inputs.forEach((inp) => {
        const row = el('div', '', 'opt-share-row');
        const lbl = document.createElement('label');
        const chk = document.createElement('input');
        chk.type = 'checkbox';
        chk.checked = inp.public === false;
        chk.addEventListener('change', () => cb.onToggleInputPublic(inp.key));
        lbl.append(chk, document.createTextNode(`锁死「${inp.label || inp.key}」（固定为 ${inp.default || '空'}）`));
        row.append(lbl, el('span', inp.public === false ? '🔒 对他人隐藏' : '运行台开放'));
        metaCard.append(row);
      });
    } else {
      metaCard.append(el('p', '当前卡带无额外参数，他人打开即可一键运行。', 'opt-help'));
    }

    const fg = el('div', '', 'field-grid');
    const fDir = el('div', '', 'field');
    fDir.append(el('label', '导出目录名（英文 / 数字 / 短横线）'));
    const dIn = document.createElement('input');
    dIn.className = 'ctrl';
    dIn.value = draftState.export_name || '';
    dIn.addEventListener('input', () => cb.onUpdateDraftMeta({ exportName: dIn.value }));
    fDir.append(dIn);
    const fTitle = el('div', '', 'field');
    fTitle.append(el('label', '交付标题'));
    const tIn = document.createElement('input');
    tIn.className = 'ctrl';
    tIn.value = draftState.card.title || '';
    tIn.addEventListener('input', () => cb.onUpdateDraftMeta({ title: tIn.value }));
    fTitle.append(tIn);
    fg.append(fTitle, fDir);
    metaCard.append(fg);
    body.append(metaCard);

    if (lastExport) renderExportResult(expBox, Boolean(lastExport.ok), lastExport.data || lastExport.error);
    body.append(valBox, expBox);
    boxEl.append(body);

    const foot = el('div', '', 'modal-foot');
    const rightActs = el('div', '', 'top-right');
    const valBtn = el('button', '1. C1 规则校验', 'btn');
    valBtn.type = 'button';
    valBtn.addEventListener('click', () => cb.onRunValidate(valBox));
    const expBtn = el('button', '2. 校验并打包导出', 'btn primary');
    expBtn.type = 'button';
    expBtn.addEventListener('click', () => cb.onRunExport(valBox, expBox));
    rightActs.append(valBtn, expBtn);
    foot.append(el('span', '导出标准 relay.package/1 便携包（带 SHA-256 整包摘要）', 'opt-help'), rightActs);
    boxEl.append(foot);
  }

  // 5. 一句话从零新建卡带浮层
  function renderNewCardModal(boxEl, _state, cb) {
    boxEl.append(buildModalHead('✨ 一句话新建卡带（从 0 到可真实试跑）', '自动配好工具骨架', cb.closeModal));
    const body = el('div', '', 'modal-body');

    const intro = el('p', '用一句大白话描述你想自动化的事。设计台会自动建好可真实试跑的卡带目录与绑定，并让左侧 AI 代理按你的目标接好真实数据源并跑出第一版真实结果。', 'opt-help');
    body.append(intro);

    const fGoal = el('div', '', 'field');
    fGoal.append(el('label', '你想做一个什么卡带？'));
    const goalTa = document.createElement('textarea');
    goalTa.className = 'ctrl';
    goalTa.rows = 4;
    goalTa.placeholder = '例如：每天抓取 Hacker News 和机器之心的 AI 热点新闻，整理成 3 条干货口播并导出 9:16 竖屏短视频，挂一个动效仓库方便我微调版式…';
    fGoal.append(goalTa);
    body.append(fGoal);

    const examples = [
      ['AI 科技日报短视频', '帮我搭建一个 AI 科技日报短视频卡带：先抓取真实最新 AI 科技新闻，整理成 3 条要点口播稿，再合成配音与短视频，并立刻真跑一次让我看真实新闻和画面。'],
      ['GitHub 热门项目周报', '帮我搭建一个 GitHub 热门项目调研卡带：抓取本周热门开源仓库，提取核心亮点、Star 增长与一句话点评，并立刻真跑一次让我看真实结果。'],
      ['竞品价格与公告监测', '帮我搭建一个竞品动态监控卡带：按我输入的关键词抓取最新官方更新与价格变动，输出结构化对比卡片并立刻真跑验真。']
    ];
    const exWrap = el('div', '', 'new-card-examples');
    examples.forEach(([t, g]) => {
      const b = el('button', `💡 ${t}`, 'example-pill');
      b.type = 'button';
      b.addEventListener('click', () => {
        titleIn.value = t;
        goalTa.value = g;
        goalTa.focus();
      });
      exWrap.append(b);
    });
    body.append(exWrap);

    const fTitle = el('div', '', 'field');
    fTitle.append(el('label', '卡带名称（可选，留空自动提取）'));
    const titleIn = document.createElement('input');
    titleIn.className = 'ctrl';
    titleIn.placeholder = '例如：我的 AI 日报短视频';
    fTitle.append(titleIn);
    body.append(fTitle);

    const errBanner = el('div', '', 'result-card is-err hidden');
    body.append(errBanner);
    boxEl.append(body);

    const foot = el('div', '', 'modal-foot');
    const cancelBtn = el('button', '取消', 'btn soft');
    cancelBtn.type = 'button';
    cancelBtn.addEventListener('click', cb.closeModal);
    const goBtn = el('button', '✨ 创建卡带并让 AI 搭建真流程', 'btn primary');
    goBtn.type = 'button';
    goBtn.addEventListener('click', async () => {
      const goal = goalTa.value.trim();
      const title = titleIn.value.trim();
      if (!goal && !title) {
        errBanner.textContent = '请先输入一句你想做的卡带描述。';
        errBanner.classList.remove('hidden');
        return;
      }
      goBtn.disabled = true;
      goBtn.textContent = '⏳ 正在初始化卡带与工具绑定…';
      errBanner.classList.add('hidden');
      const ok = await cb.onCreateNewCard?.({ title, goal });
      if (!ok) {
        goBtn.disabled = false;
        goBtn.textContent = '✨ 创建卡带并让 AI 搭建真流程';
      }
    });
    foot.append(cancelBtn, goBtn);
    boxEl.append(foot);
    setTimeout(() => goalTa.focus(), 20);
  }

  // 6. 无生命周期松管外挂仓全屏内嵌工作台（如 60FPS Motion Lab，不离开设计台！）
  function renderVaultWorkbenchModal(boxEl, state, cb) {
    const v = state.activeVaultModal;
    const title = v?.vault?.title || v?.vault?.id || '松管外挂仓工作台';
    const stepTag = v?.vault?.attached_to_step ? `挂载于步骤 ${v.vault.attached_to_step} · 无生命周期松管` : '无生命周期松管仓';
    const head = buildModalHead(`✦ ${title}`, stepTag, cb.closeModal);
    if (v?.url) {
      const reloadBtn = el('button', '↻ 刷新工作台', 'btn sm soft');
      reloadBtn.type = 'button';
      reloadBtn.addEventListener('click', () => {
        const ifr = boxEl.querySelector('iframe.vault-iframe-stage');
        if (ifr) ifr.src = v.url;
      });
      const closeX = head.querySelector('.close-x');
      if (closeX) head.insertBefore(reloadBtn, closeX);
      else head.append(reloadBtn);
    }
    boxEl.append(head);

    const body = el('div', '', 'modal-body no-pad');
    if (v?.url) {
      const ifr = document.createElement('iframe');
      ifr.className = 'vault-iframe-stage';
      ifr.title = title;
      ifr.src = v.url;
      body.append(ifr);
    } else {
      const info = el('div', '', 'modal-body');
      info.append(
        el('strong', `🗂 ${title}`),
        el('p', v?.vault?.description || '这是一个无生命周期只读共享数据仓（datastore），运行台与主流程步骤可直接读取其中的沉淀数据。', 'opt-help'),
        el('pre', JSON.stringify(v?.vault || {}, null, 2), 'raw-json-pre')
      );
      body.append(info);
    }
    boxEl.append(body);
  }

  // 7. 单节点专业代码与企业接口规范专属入口浮层（面向专业追溯与企业接口对齐）
  function renderNodeCodeEntryModal(boxEl, state, cb) {
    const ceState = state.activeCodeEntry || {};
    const step = ceState.step || state.selectedStep;
    const stepXray = ceState.stepXray || (step ? state.xray?.steps?.[step.id] : null) || {};
    const ce = stepXray.code_entry || {};
    const fileData = ceState.fileData || null;
    const stepId = step?.id || 'step';
    const curFile = fileData?.file || ceState.file || ce.file || stepXray.source?.file || 'server.py';
    const curSym = ceState.symbol || ce.symbol || stepXray.source?.symbol || stepXray.tool_name || '';
    const hlStart = fileData?.highlight_start || ceState.lineHint || ce.start_line || null;
    const hlEnd = fileData?.highlight_end || ce.end_line || hlStart || null;

    const rangeBadge = hlStart ? `${curFile} · L${hlStart}${hlEnd && hlEnd !== hlStart ? `-L${hlEnd}` : ''}` : curFile;
    boxEl.append(buildModalHead(`</> 单节点专业代码与企业接口规范 · ${stepId}`, rangeBadge, cb.closeModal));

    const body = el('div', '', 'modal-body no-pad code-entry-body');
    const split = el('div', '', 'code-entry-split');

    // 左栏：带行号高亮的源码精准追踪视口
    const leftCol = el('div', '', 'code-viewer-col');
    const toolbar = el('div', '', 'code-toolbar');
    const fileSel = document.createElement('select');
    fileSel.className = 'ctrl code-file-select';
    const filesList = Array.isArray(fileData?.card_files) && fileData.card_files.length
      ? fileData.card_files
      : [curFile];
    if (!filesList.includes(curFile)) filesList.unshift(curFile);
    filesList.forEach((f) => {
      const o = el('option', f);
      o.value = f;
      fileSel.append(o);
    });
    fileSel.value = curFile;
    fileSel.addEventListener('change', () => {
      cb.onSwitchCodeEntryFile?.({ file: fileSel.value, symbol: '', lineHint: null });
    });

    const absPath = fileData?.abs_path || ce.abs_path || curFile;
    const copyPathBtn = el('button', '📋 复制绝对路径', 'btn xs soft');
    copyPathBtn.type = 'button';
    copyPathBtn.addEventListener('click', () => copyText(absPath, copyPathBtn));

    const copySnippetBtn = el('button', '📋 复制高亮代码', 'btn xs soft');
    copySnippetBtn.type = 'button';
    copySnippetBtn.addEventListener('click', () => {
      const fullLines = String(fileData?.content || stepXray.source?.snippet || '').split(/\r?\n/);
      const slice = (fileData?.content && hlStart && hlEnd)
        ? fullLines.slice(Math.max(0, hlStart - 1), Math.min(fullLines.length, hlEnd)).join('\n')
        : fullLines.join('\n');
      copyText(slice, copySnippetBtn);
    });
    toolbar.append(fileSel, copyPathBtn, copySnippetBtn);
    leftCol.append(toolbar);

    // 节点代码锚点快捷跳转条（主入口 + 声明的各子函数/模块锚点）
    const anchors = [];
    if (ce.file && ce.symbol) {
      anchors.push({
        label: `主入口 ${ce.symbol}`,
        file: ce.file,
        symbol: ce.symbol,
        start_line: ce.start_line
      });
    }
    (Array.isArray(ce.anchors) ? ce.anchors : []).forEach((a) => {
      if (!anchors.some((x) => x.file === (a.file || ce.file) && x.symbol === a.symbol)) {
        anchors.push({
          label: a.label || a.symbol,
          file: a.file || ce.file || curFile,
          symbol: a.symbol || '',
          start_line: a.start_line
        });
      }
    });
    if (anchors.length) {
      const aBar = el('div', '', 'code-anchors-bar');
      anchors.forEach((a) => {
        const isCur = a.file === curFile && (!a.symbol || a.symbol === curSym);
        const btn = el('button', `${a.label}${a.start_line ? ` (L${a.start_line})` : ''}`, `an-anchor-chip${isCur ? ' active' : ''}`);
        btn.type = 'button';
        btn.addEventListener('click', () => {
          cb.onSwitchCodeEntryFile?.({ file: a.file, symbol: a.symbol, lineHint: a.start_line });
        });
        aBar.append(btn);
      });
      leftCol.append(aBar);
    }

    const codeScroll = el('div', '', 'code-lines-scroll');
    if (ceState.loading) {
      codeScroll.append(el('div', '⏳ 正在安全只读加载节点源码…', 'code-empty-msg'));
    } else if (fileData?.ok && typeof fileData.content === 'string') {
      const lines = fileData.content.split(/\r?\n/);
      const table = el('div', '', 'code-lines-table');
      let firstHlRow = null;
      lines.forEach((lineText, idx) => {
        const ln = idx + 1;
        const isHl = Boolean(hlStart && ln >= hlStart && ln <= (hlEnd || hlStart));
        const row = el('div', '', `code-line-row${isHl ? ' is-hl' : ''}`);
        row.append(el('span', String(ln), 'code-ln'), el('code', lineText || ' ', 'code-txt'));
        if (isHl && !firstHlRow) firstHlRow = row;
        table.append(row);
      });
      codeScroll.append(table);
      if (firstHlRow) {
        setTimeout(() => {
          try { firstHlRow.scrollIntoView({ block: 'center', behavior: 'instant' }); } catch {}
        }, 20);
      }
    } else if (stepXray.source?.snippet) {
      const baseLine = stepXray.source.start_line || 1;
      const table = el('div', '', 'code-lines-table');
      stepXray.source.snippet.split(/\r?\n/).forEach((lineText, idx) => {
        const row = el('div', '', 'code-line-row is-hl');
        row.append(el('span', String(baseLine + idx), 'code-ln'), el('code', lineText || ' ', 'code-txt'));
        table.append(row);
      });
      codeScroll.append(table);
    } else {
      codeScroll.append(el('div', ceState.error || '当前步骤暂未关联本地源码文件（可先由左侧 AI 生成工具脚本，或切换查看 card.json）。', 'code-empty-msg'));
    }
    leftCol.append(codeScroll);

    const pathFoot = el('div', absPath, 'code-path-foot');
    leftCol.append(pathFoot);

    // 右栏：企业级接口契约与规范对齐面板
    const rightCol = el('div', '', 'code-spec-col');
    const spec = ce.interface_spec && typeof ce.interface_spec === 'object' ? ce.interface_spec : null;
    const binding = ce.tool_binding || {};

    const bindCard = el('div', '', 'spec-card');
    bindCard.append(el('h4', '🔌 节点工具绑定与调用协议'));
    const kv = el('div', '', 'spec-kv-grid');
    [
      ['步骤 ID', stepId],
      ['工具 Role', binding.role || '-'],
      ['工具方法名', binding.name || step?.tool || '-'],
      ['接入协议', spec?.protocol || 'MCP stdio JSON-RPC 2.0']
    ].forEach(([k, v]) => {
      const item = el('div', '', 'spec-kv');
      item.append(el('small', k), el('strong', String(v)));
      kv.append(item);
    });
    bindCard.append(kv);
    if (spec?.endpoint) bindCard.append(el('div', `接口地址：${spec.endpoint}`, 'spec-meta-line'));
    if (Array.isArray(spec?.auth_env) && spec.auth_env.length) {
      const authRow = el('div', '', 'chip-row');
      authRow.append(el('span', '鉴权环境变量：', 'opt-help'));
      spec.auth_env.forEach((envName) => authRow.append(el('span', envName, 'mini-chip')));
      bindCard.append(authRow);
    }
    if (spec?.sla_note || spec?.compliance_note) {
      bindCard.append(el('div', spec.compliance_note || spec.sla_note, 'xray-guidance'));
    }
    rightCol.append(bindCard);

    // 入参对齐清单
    const argsCard = el('div', '', 'spec-card');
    argsCard.append(el('h4', '📥 入参映射与字段规范'));
    const stepArgs = Object.entries(step?.args || ce.step_args || {});
    if (stepArgs.length) {
      const list = el('div', '', 'spec-arg-list');
      stepArgs.forEach(([k, v]) => {
        const srcDesc = v && Object.hasOwn(v, 'input')
          ? `用户输入 input.${v.input}`
          : v && Object.hasOwn(v, 'step')
            ? `上游步骤 step.${v.step}`
            : JSON.stringify(v);
        const schemaHint = spec?.input_schema?.[k] ? ` · ${spec.input_schema[k]}` : '';
        const row = el('div', '', 'spec-arg-row');
        row.append(el('code', k), el('span', `${srcDesc}${schemaHint}`));
        list.append(row);
      });
      argsCard.append(list);
    } else {
      argsCard.append(el('p', '当前节点无显式入参映射。', 'opt-help'));
    }
    rightCol.append(argsCard);

    // 出参契约 / 企业规范 Schema
    const outCard = el('div', '', 'spec-card');
    outCard.append(el('h4', '📤 出参契约与企业规范 Schema'));
    const reqKeys = stepXray?.output_contract?.required_top_keys || [];
    if (reqKeys.length) {
      const kRow = el('div', '', 'chip-row');
      reqKeys.forEach((k) => kRow.append(el('span', k, 'mini-chip')));
      outCard.append(kRow);
    }
    if (spec?.output_schema || stepXray?.output_contract) {
      const schemaPayload = spec?.output_schema || stepXray.output_contract;
      outCard.append(el('pre', JSON.stringify(schemaPayload, null, 2), 'raw-json-pre'));
    } else {
      outCard.append(el('p', '尚未声明企业级出参 Schema；可在下方直接贴出你们公司的接口文档/OpenAPI 规范，让 AI 自动补齐强校验并改写该节点代码。', 'opt-help'));
    }
    if (Array.isArray(spec?.error_codes) && spec.error_codes.length) {
      const errRow = el('div', '', 'chip-row');
      errRow.append(el('span', '错误码约定：', 'opt-help'));
      spec.error_codes.forEach((ec) => errRow.append(el('span', String(ec), 'pill')));
      outCard.append(errRow);
    }
    rightCol.append(outCard);

    const alignCta = el('div', '', 'spec-align-cta');
    alignCta.append(
      el('strong', '需要对接企业内部 API / 字段规范 / 鉴权头？'),
      el('p', '点下方按钮会把当前节点精准代码位置和现行接口契约带入左侧 AI，你直接粘贴公司接口文档或字段要求即可精准改写该单节点。')
    );
    const goAiBtn = el('button', '🤖 带此代码与接口规范去让 AI 对齐', 'btn primary sm');
    goAiBtn.type = 'button';
    goAiBtn.addEventListener('click', () => {
      cb.closeModal?.();
      cb.onPrefillAi?.(
        `请针对单节点「${stepId}」（源码位置：${absPath}${hlStart ? `:L${hlStart}-L${hlEnd || hlStart}` : ''}，函数 ${curSym || stepId}）做企业接口规范对齐。请按以下接口地址/鉴权/字段标准调整代码并同步更新 slots.json 里的 code_entry.interface_spec：`,
        {
          stepId,
          type: '单节点源码与企业接口规范',
          label: `${stepId} · ${curFile}${hlStart ? `:L${hlStart}` : ''}`,
          json: {
            step_id: stepId,
            file: curFile,
            abs_path: absPath,
            symbol: curSym,
            lines: hlStart ? [hlStart, hlEnd || hlStart] : null,
            tool_binding: binding,
            step_args: step?.args || {},
            interface_spec: spec,
            output_contract: stepXray?.output_contract || null
          }
        }
      );
    });
    alignCta.append(goAiBtn);
    rightCol.append(alignCta);

    // 原第 3 栏的高级步骤结构编辑低调收纳于此（不打扰日常创作者，专业用户零功能损失）
    const draftState = state.draftState;
    if (draftState && step) {
      const steps = draftState.card?.steps || [];
      const idx = steps.indexOf(step);
      const toolAliases = Object.keys(draftState.card?.tools || {});
      const advFold = el('details', '', 'adv-fold');
      advFold.append(el('summary', '🛠 高级：手动编辑步骤结构与运行期管家备注 ▾'));
      const advBody = el('div', '', 'adv-body');

      if (stepXray?.vibe_guidance) {
        advBody.append(el('div', `自由度边界指引：${stepXray.vibe_guidance}`, 'xray-guidance'));
      }

      const fId = el('div', '', 'field');
      fId.append(el('label', '步骤英文 ID'));
      const idIn = document.createElement('input');
      idIn.className = 'ctrl';
      idIn.value = step.id;
      idIn.addEventListener('change', () => cb.onRenameStep?.(step, idIn.value.trim()));
      fId.append(idIn);

      const fTool = el('div', '', 'field');
      fTool.append(el('label', '绑定工具'));
      const toolSel = document.createElement('select');
      toolSel.className = 'ctrl';
      toolAliases.forEach((alias) => {
        const t = draftState.card.tools[alias];
        const o = el('option', `${alias} (${t.role} / ${t.name})`);
        o.value = alias;
        toolSel.append(o);
      });
      toolSel.value = step.tool;
      toolSel.addEventListener('change', () => cb.onChangeTool?.(step, toolSel.value));
      fTool.append(toolSel);

      const fDep = el('div', '', 'field');
      fDep.append(el('label', '上游依赖步骤'));
      const depSel = document.createElement('select');
      depSel.className = 'ctrl';
      const noneOpt = el('option', '无上游步骤依赖'); noneOpt.value = ''; depSel.append(noneOpt);
      steps.forEach((other) => {
        if (other === step) return;
        const o = el('option', `依赖：${other.id}`); o.value = other.id; depSel.append(o);
      });
      depSel.value = Object.values(step.args || {}).find((v) => v && Object.hasOwn(v, 'step'))?.step || '';
      depSel.addEventListener('change', () => cb.onChangeDep?.(step, depSel.value));
      fDep.append(depSel);

      const fNote = el('div', '', 'field');
      fNote.append(el('label', '给运行期实例管家的补充业务要求（不扩大权限）'));
      const noteTa = document.createElement('textarea');
      noteTa.className = 'ctrl';
      noteTa.rows = 2;
      noteTa.value = draftState.steward_note || '';
      noteTa.placeholder = '例如：强调某项风格要求或输出注意事项…';
      noteTa.addEventListener('change', () => cb.onUpdateDraftMeta?.({ stewardNote: noteTa.value }));
      fNote.append(noteTa);

      const actRow = el('div', '', 'studio-footer-sub');
      const addStepBtn = el('button', '+ 新增下游步骤', 'btn sm soft');
      addStepBtn.type = 'button';
      addStepBtn.addEventListener('click', () => { cb.onAddDownstreamStep?.(); cb.closeModal?.(); });
      const delBtn = el('button', '删除当前步骤', 'btn sm danger-soft');
      delBtn.type = 'button';
      delBtn.disabled = steps.length <= 1;
      delBtn.addEventListener('click', () => { cb.onDeleteStep?.(idx); cb.closeModal?.(); });
      actRow.append(addStepBtn, delBtn);

      advBody.append(fId, fTool, fDep, fNote, actRow);

      const gate = draftState.gates?.[step.id];
      if (gate) {
        const jsonDet = el('details', '', 'raw-json');
        jsonDet.append(
          el('summary', '查看暂停确认口契约 JSON（intervention_gate）'),
          el('pre', JSON.stringify({
            step_id: step.id,
            enabled: gate.enabled,
            label: gate.label,
            allowed_actions: (gate.perms || []).filter((p) => p.on).map((p) => p.key),
            timeout_policy: gate.timeoutPolicy
          }, null, 2))
        );
        advBody.append(jsonDet);
      }

      advFold.append(advBody);
      rightCol.append(advFold);
    }

    split.append(leftCol, rightCol);
    body.append(split);
    boxEl.append(body);
  }

  function renderChatExpandModal(boxEl, state, cb) {
    boxEl.append(buildModalHead('💬 协同管家与外部 MCP 联动全景日志', `${(state.chatMessages || []).length} 条`, cb.closeModal));
    const body = el('div', '', 'modal-body');
    (state.chatMessages || []).forEach((m) => {
      const card = el('div', '', `chat-msg ${m.cls || ''}`);
      const meta = el('div', '', 'chat-meta');
      meta.append(el('strong', m.sender), el('span', m.time || ''));
      card.append(meta, el('div', m.text));
      body.append(card);
    });
    boxEl.append(body);
  }

  function renderModal(boxEl, modalType, state, cb) {
    boxEl.className = 'modal-box';
    boxEl.replaceChildren();
    if (modalType === 'runtime-mirror') {
      boxEl.classList.add('wide');
      renderRuntimeMirrorModal(boxEl, state, cb);
    } else if (modalType === 'branches') {
      boxEl.classList.add('branch-modal');
      renderBranchesModal(boxEl, state, cb);
    } else if (modalType === 'settings') {
      boxEl.classList.add('settings-modal');
      renderSettingsModal(boxEl, state, cb);
    } else if (modalType === 'export') {
      renderExportModal(boxEl, state, cb);
    } else if (modalType === 'new-card') {
      renderNewCardModal(boxEl, state, cb);
    } else if (modalType === 'vault-workbench') {
      boxEl.classList.add('fullscreen');
      renderVaultWorkbenchModal(boxEl, state, cb);
    } else if (modalType === 'node-code-entry') {
      boxEl.classList.add('wide', 'code-entry-modal');
      renderNodeCodeEntryModal(boxEl, state, cb);
    } else if (modalType === 'chat-expand') {
      boxEl.classList.add('wide');
      renderChatExpandModal(boxEl, state, cb);
    }
  }

  const exportsObj = {
    buildModalHead,
    renderModal,
    renderValidationResult,
    renderExportResult,
    renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorModalsImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
