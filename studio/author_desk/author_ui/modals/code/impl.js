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

  // 1. 全流程策略预设管理工作台 & 本机定时实例托管（针对整个流程的特定用途特调）
  function renderRuntimeMirrorModal(boxEl, state, cb) {
    const {
      draftState,
      xray,
      stepMeta,
      optionsByStep,
      presetsDoc,
      activePreset,
      presetPlan,
      presetModalTab,
      creatorInstances,
      presetDirty
    } = state;
    const tab = presetModalTab || 'presets';
    const presets = presetsDoc?.presets || [];
    const defaultId = presetsDoc?.default_preset_id || presets[0]?.id || '';
    const cardTitle = draftState?.card?.title || draftState?.card?.id || '当前卡带';
    const steps = draftState?.card?.steps || [];

    const head = buildModalHead(
      `全流程策略预设管理 · ${cardTitle}`,
      `${presets.length} 套用途预设`,
      cb.closeModal
    );
    const tabSeg = el('div', '', 'wb-head-seg');
    [
      ['presets', `全流程预设 (${presets.length})`],
      ['instances', `定时实例托管 (${(creatorInstances || []).length})`]
    ].forEach(([k, label]) => {
      const b = el('button', label, tab === k ? 'active' : '');
      b.type = 'button';
      b.addEventListener('click', () => cb.onSetPresetModalTab?.(k));
      tabSeg.append(b);
    });
    const closeBtn = head.querySelector('.close-x');
    if (closeBtn) head.insertBefore(tabSeg, closeBtn);
    else head.append(tabSeg);
    boxEl.append(head);

    // ============ 页签 1：全流程策略预设管理（左预设库 + 右整条流程各节点特调） ============
    if (tab === 'presets') {
      const body = el('div', '', 'modal-body no-pad wb-modal-body');
      const split = el('div', '', 'wb-split pm-studio-split');

      // 左栏：用途预设库 + 一键新建特定用途预设
      const master = el('aside', '', 'wb-master');
      const mHead = el('div', '', 'wb-master-head');
      mHead.append(el('strong', '全套流程预设'), el('span', '按用途切换'));
      master.append(mHead);

      const quickNew = el('div', '', 'pm-quick-new');
      const newNameIn = document.createElement('input');
      newNameIn.type = 'text';
      newNameIn.className = 'pm-qn-input';
      newNameIn.placeholder = '新用途名（如：周五深读版）';
      const newBtn = el('button', '＋ 新建', 'btn xs primary');
      newBtn.type = 'button';
      const triggerCreate = () => {
        const nm = newNameIn.value.trim() || `特定用途预设 ${presets.length + 1}`;
        newNameIn.value = '';
        cb.onSaveAsNewPreset?.(nm, '基于当前流程克隆的特定用途策略预设');
      };
      newBtn.addEventListener('click', triggerCreate);
      newNameIn.addEventListener('keydown', (ev) => {
        if (ev.key === 'Enter') { ev.preventDefault(); triggerCreate(); }
      });
      quickNew.append(newNameIn, newBtn);
      master.append(quickNew);

      const mScroll = el('div', '', 'wb-master-scroll');
      presets.forEach((p, idx) => {
        const isAct = p.id === activePreset?.id;
        const isDef = p.id === defaultId;
        const displayObj = isAct ? activePreset : p;
        const stopStep = displayObj.stop_after
          ? (stepMeta?.[displayObj.stop_after]?.title || displayObj.stop_after)
          : '';
        const row = el('button', '', `wb-item-row pm-lib-item${isAct ? ' active' : ''}`);
        row.type = 'button';
        const top = el('div', '', 'wb-ir-top');
        top.append(
          el('span', String(idx + 1).padStart(2, '0'), `wb-ir-num${isAct ? ' is-accent' : ''}`),
          el('span', `${displayObj.name || p.id}${isAct && presetDirty ? ' *' : ''}`, 'wb-ir-title')
        );
        if (isDef) top.append(el('span', '默认', 'wb-ir-pill is-kept'));
        row.append(top);
        if (displayObj.purpose) {
          row.append(el('div', displayObj.purpose, 'pm-lib-purpose'));
        }
        const bot = el('div', '', 'wb-ir-bot');
        bot.append(
          el('span', stopStep ? `提前止步：${stopStep}` : `全链路 ${steps.length} 步`, 'wb-ir-meta'),
          el('span', isAct ? '正在编辑' : '点击配置', 'wb-ir-meta')
        );
        row.append(bot);
        row.addEventListener('click', () => {
          if (!isAct) cb.onSelectPreset?.(p.id);
        });
        mScroll.append(row);
      });
      master.append(mScroll);

      // 右栏：当前预设的「特定用途定义 + 整条流程各节点策略矩阵」
      const detail = el('section', '', 'wb-detail');
      if (!activePreset) {
        detail.append(el('div', '暂无预设', 'muted-empty'));
      } else {
        const isDef = activePreset.id === defaultId;
        const eBar = el('div', '', 'wb-detail-bar pm-editor-bar');
        const ebLeft = el('div', '', 'pm-eb-left');
        ebLeft.append(
          el('strong', activePreset.name || activePreset.id),
          el('span', presetPlan?.summary_text || `全链路 ${steps.length} 步标准执行`, 'preset-diff-pill')
        );
        if (presetDirty) {
          ebLeft.append(el('span', '有未保存修改', 'pm-dirty-tag'));
        }

        const ebRight = el('div', '', 'pm-eb-right');
        if (!isDef) {
          const defBtn = el('button', '设为默认', 'btn xs soft');
          defBtn.type = 'button';
          defBtn.addEventListener('click', () => cb.onSetDefaultPreset?.(activePreset.id));
          ebRight.append(defBtn);
        }
        if (presets.length > 1) {
          const delBtn = el('button', '删除', 'btn xs soft');
          delBtn.type = 'button';
          delBtn.addEventListener('click', () => cb.onDeletePreset?.(activePreset.id));
          ebRight.append(delBtn);
        }
        const runWfBtn = el('button', '▶ 按此预设试跑流程', 'btn sm soft');
        runWfBtn.type = 'button';
        runWfBtn.addEventListener('click', () => cb.onRunPresetWorkflow?.());
        const saveBtn = el('button', presetDirty ? '保存预设修改' : '已保存', 'btn sm primary');
        saveBtn.type = 'button';
        saveBtn.addEventListener('click', () => cb.onSaveActivePreset?.(false));
        ebRight.append(runWfBtn, saveBtn);
        eBar.append(ebLeft, ebRight);
        detail.append(eBar);

        const dScroll = el('div', '', 'wb-detail-scroll pm-editor-scroll');

        // 区块 A：特定用途与全流程终点
        const metaCard = el('section', '', 'pm-meta-card');
        const mcGrid = el('div', '', 'pm-meta-grid');

        const fName = el('div', '', 'pm-field');
        fName.append(el('label', '预设名称'));
        const nameCtrl = document.createElement('input');
        nameCtrl.type = 'text';
        nameCtrl.className = 'craft-prop-ctrl';
        nameCtrl.value = activePreset.name || '';
        nameCtrl.addEventListener('input', () => cb.onUpdatePresetMeta?.({ name: nameCtrl.value }, { silent: true }));
        nameCtrl.addEventListener('change', () => cb.onUpdatePresetMeta?.({ name: nameCtrl.value }));
        fName.append(nameCtrl);

        const fStop = el('div', '', 'pm-field');
        fStop.append(el('label', '全流程执行范围（终点控制）'));
        const stopSel = document.createElement('select');
        stopSel.className = 'craft-prop-ctrl';
        const fullOpt = el('option', `全流程跑到底（执行全部 ${steps.length} 个节点）`);
        fullOpt.value = '';
        stopSel.append(fullOpt);
        steps.forEach((st, idx) => {
          if (idx === steps.length - 1) return;
          const stFlow = xray?.steps?.[st.id]?.internal_flow;
          if (stFlow && stFlow.stop_after_allowed === false) return;
          const stTitle = stepMeta?.[st.id]?.title || st.id;
          const skipCnt = steps.length - 1 - idx;
          const opt = el('option', `在「${String(idx + 1).padStart(2, '0')} ${stTitle}」交付止步（跳过后续 ${skipCnt} 步）`);
          opt.value = st.id;
          stopSel.append(opt);
        });
        stopSel.value = activePreset.stop_after || '';
        stopSel.addEventListener('change', () => cb.onUpdatePresetMeta?.({ stop_after: stopSel.value || null }));
        fStop.append(stopSel);

        mcGrid.append(fName, fStop);
        metaCard.append(mcGrid);

        const fPurpose = el('div', '', 'pm-field');
        fPurpose.append(el('label', '特定用途 / 适用场景（说明这套流程预设解决什么具体场景）'));
        const purpCtrl = document.createElement('input');
        purpCtrl.type = 'text';
        purpCtrl.className = 'craft-prop-ctrl';
        purpCtrl.placeholder = '例如：早高峰 60s 通勤速览 / 团队群纯文字内参（省去配音渲染） / 周五深度复盘演播';
        purpCtrl.value = activePreset.purpose || '';
        purpCtrl.addEventListener('input', () => cb.onUpdatePresetMeta?.({ purpose: purpCtrl.value }, { silent: true }));
        purpCtrl.addEventListener('change', () => cb.onUpdatePresetMeta?.({ purpose: purpCtrl.value }));
        fPurpose.append(purpCtrl);
        metaCard.append(fPurpose);

        // 一句话让 AI 调配全流程预设
        const aiRow = el('div', '', 'pm-ai-bar');
        const aiIn = document.createElement('input');
        aiIn.type = 'text';
        aiIn.className = 'pm-ai-input';
        aiIn.placeholder = '用一句话告诉 AI 你想要什么用途的预设（如：适合睡前听的 3 条深度慢语速版，跑完剧本先暂停让我审稿）…';
        const aiGo = el('button', '让 AI 自动调配', 'btn xs soft');
        aiGo.type = 'button';
        aiGo.addEventListener('click', () => {
          const goal = aiIn.value.trim() || `针对「${activePreset.name}」用途优化整条流程的各节点策略`;
          cb.closeModal?.();
          cb.onPrefillAi?.(
            `请通过 cf_draft_update(preset_upsert) 为当前卡带新增或更新一套针对该用途的全流程策略预设：${goal}`,
            { type: '全流程预设调配', label: activePreset.name, json: activePreset }
          );
        });
        aiRow.append(aiIn, aiGo);
        metaCard.append(aiRow);
        dScroll.append(metaCard);

        // 区块 B：全流程各节点特调流水线（01 → 02 → 03 全景贯通配置）
        const pipeWrap = el('div', '', 'pm-pipeline');
        const pipeTitle = el('div', '', 'pm-pipe-head');
        pipeTitle.append(
          el('strong', `全流程各节点策略配置（${steps.length} 个步骤）`),
          el('span', '同一套流程在不同预设下，每个节点可独立设定做法、参数、口径与启停')
        );
        pipeWrap.append(pipeTitle);

        steps.forEach((st, idx) => {
          const numStr = String(idx + 1).padStart(2, '0');
          const stTitle = stepMeta?.[st.id]?.title || st.id;
          const stXray = xray?.steps?.[st.id] || {};
          const flow = stXray.internal_flow || {};
          const modes = Array.isArray(flow.modes) ? flow.modes : [];
          const optNodes = (Array.isArray(flow.nodes) ? flow.nodes : []).filter((n) => n.optional);
          const pStep = presetPlan?.steps?.[st.id] || {};
          const isSkipped = pStep.action === 'skipped_by_preset';
          const isStopHere = Boolean(pStep.is_stop_after);
          const disabledSet = new Set(pStep.disabled_substeps || []);
          const stepInputs = optionsByStep?.get(st.id) || [];
          const gate = draftState?.gates?.[st.id] || null;
          const hasAi = stXray.freedom === 'vibe' || (Array.isArray(flow.nodes) && flow.nodes.some((n) => n.kind === 'ai' || n.freedom === 'vibe'));

          if (idx > 0) {
            const arrow = el('div', '↓', `pm-pipe-arrow${isSkipped ? ' is-dim' : ''}`);
            pipeWrap.append(arrow);
          }

          const sCard = el('section', '', `pm-step-card${isSkipped ? ' is-skipped' : ''}${isStopHere ? ' is-stop' : ''}`);
          const sHead = el('div', '', 'pm-sc-head');
          const shLeft = el('div', '', 'pm-sc-left');
          shLeft.append(
            el('span', numStr, `mf-step-idx${!isSkipped ? ' is-accent' : ''}`),
            el('strong', stTitle, 'pm-sc-title')
          );
          if (isStopHere) {
            shLeft.append(el('span', '本预设终点', 'prov-status-pill is-kept'));
          } else if (isSkipped) {
            shLeft.append(el('span', pStep.skip_reason === 'bypass' ? '本预设旁路跳过' : '提前止步后跳过', 'prov-status-pill is-drop'));
          } else {
            shLeft.append(el('span', '执行', 'pm-exec-tag'));
          }

          const shRight = el('div', '', 'pm-sc-right');
          if (flow.bypassable && pStep.skip_reason !== 'stop_after') {
            const bpOn = pStep.skip_reason === 'bypass';
            const bpBtn = el('button', bpOn ? '已旁路跳过' : '旁路此步', `mf-qpill${bpOn ? ' is-amber' : ''}`);
            bpBtn.type = 'button';
            bpBtn.addEventListener('click', () => cb.onToggleStepBypass?.(st.id));
            shRight.append(bpBtn);
          }
          if (gate && !isSkipped) {
            const gBtn = el('button', gate.enabled ? '跑完等我确认：开' : '跑完等我确认', `mf-qpill${gate.enabled ? ' is-amber' : ''}`);
            gBtn.type = 'button';
            gBtn.title = '开启后，全自动运行完这一步会先暂停，等你核验放行后再继续下一步';
            gBtn.addEventListener('click', () => cb.onToggleGate?.(st.id));
            shRight.append(gBtn);
          }
          sHead.append(shLeft, shRight);
          sCard.append(sHead);

          if (isSkipped) {
            const skipNote = el('div', '', 'pm-skip-note');
            skipNote.append(
              el('span', pStep.skip_reason === 'stop_after'
                ? '因上游节点已设为本预设终点，运行时不会执行此步骤，省去等待与算力消耗。'
                : '本预设已旁路跳过此步骤，数据直接流向下游。')
            );
            const extendBtn = el('button', pStep.skip_reason === 'stop_after' ? '延展执行到此步' : '恢复执行此步', 'craft-link-btn');
            extendBtn.type = 'button';
            extendBtn.addEventListener('click', () => {
              if (pStep.skip_reason === 'stop_after') {
                cb.onUpdatePresetMeta?.({ stop_after: idx === steps.length - 1 ? null : st.id });
              } else {
                cb.onRestoreStepInPreset?.(st.id);
              }
            });
            skipNote.append(extendBtn);
            sCard.append(skipNote);
          } else {
            const sBody = el('div', '', 'pm-sc-body');

            // 1) 内部做法模式 & 可选子环节
            if (modes.length >= 2 || optNodes.length) {
              const modeRow = el('div', '', 'pm-row-block');
              if (modes.length >= 2) {
                const mWrap = el('div', '', 'pm-inline-line');
                mWrap.append(el('span', '处理做法', 'pm-row-lbl'));
                const seg = el('div', '', 'mf-mode-seg pm-mode-seg');
                const activeModeId = pStep.mode || modes[0].id;
                modes.forEach((m) => {
                  const b = el('button', m.label || m.id, m.id === activeModeId ? 'active' : '');
                  b.type = 'button';
                  b.title = m.summary || m.label;
                  b.addEventListener('click', () => cb.onSelectStepMode?.(st.id, m.id, m.disabled_nodes || []));
                  seg.append(b);
                });
                mWrap.append(seg);
                modeRow.append(mWrap);
              }
              if (optNodes.length) {
                const subWrap = el('div', '', 'pm-sub-checks');
                subWrap.append(el('span', '可选环节', 'pm-row-lbl'));
                optNodes.forEach((on) => {
                  const lbl = document.createElement('label');
                  lbl.className = 'pm-sub-chk';
                  const chk = document.createElement('input');
                  chk.type = 'checkbox';
                  chk.checked = !disabledSet.has(on.id);
                  chk.addEventListener('change', () => cb.onToggleSubstepEnabled?.(st.id, on.id));
                  lbl.append(chk, el('span', on.label || on.id));
                  subWrap.append(lbl);
                });
                modeRow.append(subWrap);
              }
              sBody.append(modeRow);
            }

            // 2) 本节点绑定参数
            if (stepInputs.length) {
              const pGrid = el('div', '', 'pm-params-grid');
              stepInputs.forEach((inp) => {
                const pVal = activePreset.inputs && Object.hasOwn(activePreset.inputs, inp.key)
                  ? String(activePreset.inputs[inp.key])
                  : String(inp.default ?? '');
                const cell = el('div', '', 'pm-param-cell');
                const cleanLbl = String(inp.label || inp.key).split(/[（(]/)[0].trim();
                cell.append(el('label', cleanLbl));
                let ctrl;
                if (Array.isArray(inp.choices) && inp.choices.length) {
                  ctrl = document.createElement('select');
                  ctrl.className = 'craft-prop-ctrl';
                  inp.choices.forEach((ch) => {
                    const o = el('option', String(ch)); o.value = String(ch); ctrl.append(o);
                  });
                  if (!inp.choices.map(String).includes(pVal) && pVal) {
                    const ex = el('option', pVal); ex.value = pVal; ctrl.append(ex);
                  }
                  ctrl.value = pVal || String(inp.choices[0]);
                  ctrl.addEventListener('change', () => cb.onUpdatePresetInput?.(inp.key, ctrl.value));
                } else {
                  ctrl = document.createElement('input');
                  ctrl.type = 'text';
                  ctrl.className = 'craft-prop-ctrl';
                  ctrl.value = pVal;
                  ctrl.addEventListener('change', () => cb.onUpdatePresetInput?.(inp.key, ctrl.value));
                }
                cell.append(ctrl);
                pGrid.append(cell);
              });
              sBody.append(pGrid);
            }

            // 3) 特定用途 AI 口径
            if (hasAi || pStep.guidance) {
              const gBox = el('div', '', 'pm-guidance-row');
              gBox.append(el('label', '本用途专属口径'));
              const ta = document.createElement('textarea');
              ta.className = 'mf-guidance-input';
              ta.rows = 2;
              ta.placeholder = stXray.vibe_guidance || '填写此预设用途下对本节点的整理风格或生成要求…';
              ta.value = pStep.guidance || '';
              ta.addEventListener('change', () => cb.onUpdateStepGuidance?.(st.id, ta.value));
              gBox.append(ta);
              sBody.append(gBox);
            }

            if (!sBody.childElementCount) {
              sBody.append(el('div', stXray.summary || `按默认绑定工具 ${st.tool} 执行。`, 'pm-plain-note'));
            }
            sCard.append(sBody);
          }
          pipeWrap.append(sCard);
        });

        dScroll.append(pipeWrap);
        detail.append(dScroll);
      }

      split.append(master, detail);
      body.append(split);
      boxEl.append(body);
      return;
    }

    // ============ 页签 2：本机定时实例托管（基于任意用途预设一键挂载长期运行） ============
    const body = el('div', '', 'modal-body');
    const insts = creatorInstances || [];
    const topBar = el('div', '', 'pm-inst-bar');
    topBar.append(el('span', `当前激活预设：「${activePreset?.name || '默认'}」—— 可直接按此预设挂载为本机定时运行实例，或推送至无头服务 (VPS) 长期运行。`, 'opt-help'));
    const createRow = el('div', '', 'pm-inst-create');
    const trigSel = document.createElement('select');
    trigSel.className = 'ctrl';
    trigSel.style.maxWidth = '200px';
    [
      ['manual', '手动触发'],
      ['interval:3600', '每 1 小时自动跑'],
      ['interval:21600', '每 6 小时自动跑'],
      ['interval:86400', '每 24 小时自动跑']
    ].forEach(([val, lbl]) => {
      const o = el('option', lbl); o.value = val; trigSel.append(o);
    });
    const addInstBtn = el('button', `＋ 用「${activePreset?.name || '当前预设'}」新建实例`, 'btn sm primary');
    addInstBtn.type = 'button';
    addInstBtn.addEventListener('click', () => cb.onCreateInstanceFromPreset?.(trigSel.value));
    const toDeployBtn = el('button', '推送到无头服务 / 分享', 'btn sm soft');
    toDeployBtn.type = 'button';
    toDeployBtn.addEventListener('click', () => cb.openModal?.('export'));
    createRow.append(trigSel, addInstBtn, toDeployBtn);
    topBar.append(createRow);
    body.append(topBar);

    if (!insts.length) {
      body.append(el('div', '当前还没有定时运行实例。先在「全流程预设」配好特定用途预设，再点击上方按钮即可建立本机长期实例。', 'mirror-locked-bar'));
    } else {
      const iList = el('div', '', 'pm-preset-list');
      insts.forEach((inst) => {
        const row = el('div', '', 'opt-card pm-preset-card');
        const top = el('div', '', 'pm-pc-head');
        const left = el('div', '', 'pm-pc-title');
        left.append(
          el('strong', inst.title || inst.instance_id),
          el('span', inst.status || 'active', `pill${inst.status === 'active' ? ' primary' : ''}`)
        );
        const acts = el('div', '', 'pm-pc-acts');
        const wakeBtn = el('button', '▶ 立即跑一轮', 'btn xs primary');
        wakeBtn.type = 'button';
        wakeBtn.addEventListener('click', () => cb.onWakeCreatorInstance?.(inst.instance_id));
        const toggleBtn = el('button', inst.status === 'paused' ? '恢复' : '暂停', 'btn xs soft');
        toggleBtn.type = 'button';
        toggleBtn.addEventListener('click', () => cb.onToggleCreatorInstancePause?.(inst.instance_id, inst.status !== 'paused'));
        acts.append(wakeBtn, toggleBtn);
        top.append(left, acts);
        row.append(top);
        const trigTxt = inst.trigger?.kind === 'interval' ? `每 ${inst.trigger.interval_secs || 3600}s 自动触发` : '手动触发';
        row.append(el('div', `卡带：${inst.card_id} · ${trigTxt} · 已完成 ${inst.rounds_total || 0} 轮`, 'pm-pc-meta'));
        iList.append(row);
      });
      body.append(iList);
    }

    boxEl.append(body);
    const foot = el('div', '', 'modal-foot');
    const backBtn = el('button', '返回工作台', 'btn primary');
    backBtn.type = 'button';
    backBtn.addEventListener('click', cb.closeModal);
    foot.append(el('span', '策略预设持久化于卡带目录 presets.json，画布、内部数据流、试跑与无头部署共享同一真相源。', 'opt-help'), backBtn);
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

  function fmtBytes(n) {
    const v = Number(n) || 0;
    if (v <= 0) return '0 B';
    if (v < 1024) return `${v} B`;
    if (v < 1024 * 1024) return `${(v / 1024).toFixed(1)} KB`;
    return `${(v / (1024 * 1024)).toFixed(2)} MB`;
  }

  function fmtEpochShort(sec) {
    const v = Number(sec) || 0;
    if (v <= 0) return '—';
    const d = new Date(v * 1000);
    const pad = (x) => String(x).padStart(2, '0');
    return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  function shortUrlHost(raw) {
    try {
      const u = new URL(String(raw || ''));
      const p = u.pathname && u.pathname !== '/' ? u.pathname.slice(0, 32) : '';
      return `${u.hostname.replace(/^www\./, '')}${p}`;
    } catch {
      return String(raw || '').slice(0, 46);
    }
  }

  function findSourceForRecord(rec, sourcesList) {
    const list = Array.isArray(sourcesList) ? sourcesList : [];
    const sn = String(rec?.source || rec?.primary_source_name || '').trim().toLowerCase();
    const ru = String(rec?.primary_source_url || rec?.url || '').trim().toLowerCase();
    for (const s of list) {
      const name = String(s?.name || '').trim().toLowerCase();
      if (name && sn && name === sn) return s;
    }
    for (const s of list) {
      const id = String(s?.id || '').toLowerCase();
      const su = String(s?.url || '').toLowerCase();
      if (sn.includes('github') && (id.includes('github') || su.includes('github.com'))) return s;
      if ((sn.includes('hacker news') || ru.includes('ycombinator')) && (id.includes('hn') || su.includes('hacker-news'))) return s;
      if (sn.includes('openai') && su.includes('openai')) return s;
      if (sn.includes('huggingface') && su.includes('huggingface')) return s;
      if (sn.includes('arxiv') && su.includes('arxiv')) return s;
      if (sn.includes('google') && su.includes('blog.google')) return s;
      if (sn.includes('techcrunch') && su.includes('techcrunch')) return s;
      if (sn.includes('simon') && su.includes('simonwillison')) return s;
    }
    return null;
  }

  function renderDatastoreExplorerModal(boxEl, state, cb) {
    const v = state.activeVaultModal;
    const ds = state.activeDatastoreState || {};
    const data = ds.data || null;
    const title = v?.vault?.title || v?.vault?.id || '数据素材仓';
    const dbName = data?.db_path ? String(data.db_path).split(/[\\/]/).pop() : 'news.db';
    const badge = data
      ? (data.db_exists ? `${dbName} · ${fmtBytes(data.db_size_bytes)}` : `${dbName} · 尚未入库`)
      : '读取数据仓中…';

    const head = buildModalHead(`🗂 ${title}`, badge, cb.closeModal);
    const headTools = el('div', '', 'ds-head-tools');

    const totalRec = data?.flag_counts?.all ?? data?.total_rows ?? 0;
    const draftSources = ds.draftSources || data?.sources_config || null;
    const srcCount = Array.isArray(draftSources?.sources) ? draftSources.sources.length : 0;

    const tabs = el('div', '', 'ds-tab-seg');
    const recTab = el('button', `库内数据${data ? ` (${totalRec})` : ''}`, `ds-tab-btn${ds.tab !== 'sources' ? ' active' : ''}`);
    recTab.type = 'button';
    recTab.addEventListener('click', () => cb.onDatastoreSwitchTab?.('records'));
    const srcTab = el('button', `数据获取地址${srcCount ? ` (${srcCount})` : ''}${ds.sourcesDirty ? ' ●' : ''}`, `ds-tab-btn${ds.tab === 'sources' ? ' active' : ''}`);
    srcTab.type = 'button';
    srcTab.addEventListener('click', () => cb.onDatastoreSwitchTab?.('sources'));
    tabs.append(recTab, srcTab);
    headTools.append(tabs);

    if (data?.db_exists && v?.vault?.attached_to_step === 'build_deck') {
      const useBtn = el('button', '▶ 用库内数据试跑本步', 'btn sm primary');
      useBtn.type = 'button';
      useBtn.title = '直接以当前 news.db 真实数据试跑整理晨报剧本（自动优先选用已置顶条目、跳过已忽略条目）';
      useBtn.addEventListener('click', () => cb.onDatastoreUseInTrial?.());
      headTools.append(useBtn);
    }

    const closeX = head.querySelector('.close-x');
    if (closeX) head.insertBefore(headTools, closeX);
    else head.append(headTools);
    boxEl.append(head);

    const body = el('div', '', 'modal-body no-pad ds-modal-body');

    if (ds.lastError) {
      const errBar = el('div', `⚠ ${ds.lastError}`, 'ds-err-banner');
      body.append(errBar);
    }

    // ==================== TAB 1：库内数据（真实 .db 浏览器） ====================
    if (ds.tab !== 'sources') {
      const toolbar = el('div', '', 'ds-toolbar is-stacked');
      const tbTop = el('div', '', 'ds-tb-top');

      const tblRow = el('div', '', 'ds-table-pills');
      const tables = Array.isArray(data?.tables) ? data.tables : [];
      if (tables.length) {
        tables.forEach((t) => {
          const active = t.name === (ds.table || data?.active_table);
          const b = el('button', '', `ds-tbl-pill${active ? ' active' : ''}`);
          b.type = 'button';
          b.append(el('span', t.name), el('small', String(t.rows ?? 0)));
          b.addEventListener('click', () => cb.onDatastoreQuery?.({ table: t.name, source: '', flag: '' }));
          tblRow.append(b);
        });
      } else {
        tblRow.append(el('span', ds.loading ? '正在扫描数据表…' : '暂无数据表', 'ds-muted-note'));
      }
      tbTop.append(tblRow);

      const searchInp = document.createElement('input');
      searchInp.type = 'search';
      searchInp.className = 'ctrl ds-search';
      searchInp.placeholder = '搜标题 / 来源 / URL（回车搜索）…';
      searchInp.value = ds.q || '';
      searchInp.addEventListener('keydown', (ev) => {
        if (ev.key === 'Enter') cb.onDatastoreQuery?.({ q: searchInp.value.trim() });
      });

      const tbActs = el('div', '', 'ds-tb-acts');
      const refBtn = el('button', ds.loading ? '刷新中…' : '↻ 刷新', 'btn xs soft');
      refBtn.type = 'button';
      refBtn.disabled = Boolean(ds.loading);
      refBtn.addEventListener('click', () => cb.onDatastoreQuery?.({ q: searchInp.value.trim() }));
      tbActs.append(refBtn);

      if (data?.producer_card) {
        const fetchBtn = el('button', ds.fetching ? '⏳ 拉取中…' : '⚡ 拉取最新数据', 'btn xs primary');
        fetchBtn.type = 'button';
        fetchBtn.disabled = Boolean(ds.fetching);
        fetchBtn.title = `立即执行上游采集卡带「${data.producer_card} :: ${data.producer_step || 'fetch_sources'}」刷新本库`;
        fetchBtn.addEventListener('click', () => cb.onDatastoreFetchNow?.());
        tbActs.append(fetchBtn);
      }
      tbTop.append(tbActs);
      toolbar.append(tbTop);

      const filterRow = el('div', '', 'ds-filter-row');
      filterRow.append(searchInp);

      const searchGo = el('button', '搜索', 'btn xs soft');
      searchGo.type = 'button';
      searchGo.addEventListener('click', () => cb.onDatastoreQuery?.({ q: searchInp.value.trim() }));
      filterRow.append(searchGo);

      if (data?.mode === 'news_rich') {
        const srcSel = document.createElement('select');
        srcSel.className = 'ctrl ds-sel';
        srcSel.append(el('option', '全部采集来源'));
        srcSel.options[0].value = '';
        (data.sources_facets || []).forEach((f) => {
          const o = el('option', `${f.name} (${f.count})`);
          o.value = f.name;
          srcSel.append(o);
        });
        srcSel.value = ds.source || '';
        srcSel.addEventListener('change', () => cb.onDatastoreQuery?.({ source: srcSel.value }));
        filterRow.append(srcSel);

        const flagSel = document.createElement('select');
        flagSel.className = 'ctrl ds-sel';
        [
          ['', `全部状态 (${data.flag_counts?.all ?? 0})`],
          ['pinned', `📌 已置顶 (${data.flag_counts?.pinned ?? 0})`],
          ['normal', '✓ 正常'],
          ['ignored', `✕ 已忽略 (${data.flag_counts?.ignored ?? 0})`]
        ].forEach(([val, lbl]) => {
          const o = el('option', lbl);
          o.value = val;
          flagSel.append(o);
        });
        flagSel.value = ds.flag || '';
        flagSel.addEventListener('change', () => cb.onDatastoreQuery?.({ flag: flagSel.value }));
        filterRow.append(flagSel);
      }

      toolbar.append(filterRow);
      body.append(toolbar);

      if (ds.loading && !data) {
        body.append(el('div', '正在读取本地 SQLite 数据仓…', 'ds-empty-box'));
      } else if (!data?.db_exists) {
        const empty = el('div', '', 'ds-empty-box');
        empty.append(
          el('strong', `本地数据仓尚未生成（${data?.db_path || 'news.db'}）`),
          el('p', '可以先切换到「数据获取地址」检查或添加你想抓取的网站/RSS 地址，再点「拉取最新数据」实时入库。')
        );
        const eActs = el('div', '', 'ds-empty-acts');
        const goSrc = el('button', '✎ 查看与编辑抓取地址', 'btn sm soft');
        goSrc.type = 'button';
        goSrc.addEventListener('click', () => cb.onDatastoreSwitchTab?.('sources'));
        eActs.append(goSrc);
        if (data?.producer_card) {
          const goFetch = el('button', '⚡ 立刻拉取最新数据', 'btn sm primary');
          goFetch.type = 'button';
          goFetch.addEventListener('click', () => cb.onDatastoreFetchNow?.());
          eActs.append(goFetch);
        }
        empty.append(eActs);
        body.append(empty);
      } else {
        const items = Array.isArray(data.items) ? data.items : [];
        if (!items.length) {
          const empty = el('div', '', 'ds-empty-box');
          empty.append(
            el('strong', `表「${data.active_table}」当前没有匹配记录`),
            el('p', ds.q || ds.source || ds.flag
              ? '尝试清空搜索词或筛选条件，或切换到其他数据表查看。'
              : '可以切换到其他非空表（例如 news_items），或点右上角「拉取最新数据」填充。')
          );
          body.append(empty);
        } else if (data.mode === 'news_rich') {
          const split = el('div', '', 'ds-split');

          // 左栏：记录列表
          const left = el('div', '', 'ds-list-pane');
          const listMeta = el('div', '', 'ds-list-meta');
          listMeta.append(
            el('span', `显示 ${items.length} / ${data.matched_rows} 条`),
            el('span', data.active_table, 'mono')
          );
          left.append(listMeta);

          const rowKeyOf = (it, i) => String(it?.id ?? it?.cluster_id ?? i);
          let activeRec = items[0];
          items.forEach((it, idx) => {
            const rk = rowKeyOf(it, idx);
            const isSel = rk === ds.selectedRowKey || (!ds.selectedRowKey && idx === 0);
            if (isSel) activeRec = it;
            const flag = it.editorial_flag || 'normal';
            const row = el('button', '', `ds-row${isSel ? ' active' : ''}${flag === 'ignored' ? ' is-ignored' : ''}${flag === 'pinned' ? ' is-pinned' : ''}`);
            row.type = 'button';

            const top = el('div', '', 'ds-row-top');
            const badges = el('div', '', 'ds-row-badges');
            if (flag === 'pinned') badges.append(el('span', '📌 置顶', 'ds-flag-pill is-pinned'));
            else if (flag === 'ignored') badges.append(el('span', '忽略', 'ds-flag-pill is-ignored'));
            badges.append(el('span', it.source || it.primary_source_name || '未知来源', 'ds-src-pill'));
            top.append(badges);

            const scoreVal = it.heat_score ?? it.score;
            const rightMeta = [];
            if (scoreVal !== undefined && scoreVal !== null && Number(scoreVal) > 0) {
              rightMeta.push(`分 ${Math.round(Number(scoreVal))}`);
            }
            if (it.fetched_at) rightMeta.push(fmtEpochShort(it.fetched_at));
            top.append(el('span', rightMeta.join(' · '), 'ds-row-time'));

            const titleTxt = it.zh_title || it.zh_headline || it.title || it.headline || '(无标题)';
            row.append(
              top,
              el('div', titleTxt, 'ds-row-title'),
              el('div', shortUrlHost(it.primary_source_url || it.url || ''), 'ds-row-host')
            );
            row.addEventListener('click', () => cb.onDatastoreSelectRow?.(rk));
            left.append(row);
          });
          split.append(left);

          // 右栏：单条完整来路与库内详情
          const right = el('div', '', 'ds-detail-pane');
          if (activeRec) {
            const flag = activeRec.editorial_flag || 'normal';
            const dHead = el('div', '', 'ds-d-head');
            const dTitle = el('h4', activeRec.zh_title || activeRec.zh_headline || activeRec.title || activeRec.headline || '(无标题)');
            dHead.append(dTitle);
            if (activeRec.zh_title && activeRec.title && activeRec.zh_title !== activeRec.title) {
              dHead.append(el('div', activeRec.title, 'ds-d-orig-title'));
            }

            const flagBar = el('div', '', 'ds-flag-bar');
            [
              ['pinned', '📌 置顶优先'],
              ['normal', '✓ 正常'],
              ['ignored', '✕ 忽略屏蔽']
            ].forEach(([fVal, fLbl]) => {
              const fb = el('button', fLbl, `btn xs ${flag === fVal ? 'primary' : 'soft'}`);
              fb.type = 'button';
              fb.addEventListener('click', () => cb.onDatastoreSetFlag?.({
                id: activeRec.id ?? null,
                cluster_id: activeRec.cluster_id || '',
                flag: fVal
              }));
              flagBar.append(fb);
            });
            dHead.append(flagBar);
            right.append(dHead);

            // 「这条数据怎么来的」溯源信息卡
            const provCard = el('section', '', 'ds-prov-card');
            provCard.append(el('div', '数据来路与抓取地址', 'ds-card-kicker'));

            const matchedSrc = findSourceForRecord(activeRec, draftSources?.sources || []);
            const recIdLbl = activeRec.id !== undefined
              ? `${data.active_table} #${activeRec.id}`
              : `${data.active_table} :: ${activeRec.cluster_id || ''}`;

            const addProvRow = (k, valNode) => {
              const r = el('div', '', 'ds-prov-row');
              r.append(el('span', k, 'ds-prov-k'));
              const vWrap = el('div', '', 'ds-prov-v');
              if (typeof valNode === 'string') vWrap.textContent = valNode;
              else vWrap.append(valNode);
              r.append(vWrap);
              provCard.append(r);
            };

            const locBox = el('div', '', 'ds-prov-inline');
            locBox.append(el('code', `${dbName} :: ${recIdLbl}`, 'ds-code-chip'));
            const cpDb = el('button', '复制库路径', 'craft-link-btn');
            cpDb.type = 'button';
            cpDb.addEventListener('click', () => copyText(data.db_path || '', cpDb));
            locBox.append(cpDb);
            addProvRow('存储位置', locBox);

            const feedBox = el('div', '', 'ds-prov-inline');
            const srcLabel = matchedSrc
              ? `${matchedSrc.name} (${matchedSrc.adapter || 'rss'})`
              : (activeRec.source || activeRec.primary_source_name || '未知来源');
            feedBox.append(el('strong', srcLabel));
            if (matchedSrc?.url) {
              feedBox.append(el('code', matchedSrc.url, 'ds-code-chip is-url'));
            }
            const editSrcBtn = el('button', '✎ 改这个抓取地址 →', 'btn xs soft');
            editSrcBtn.type = 'button';
            editSrcBtn.addEventListener('click', () => cb.onDatastoreSwitchTab?.('sources', { highlightSourceId: matchedSrc?.id || '' }));
            feedBox.append(editSrcBtn);
            addProvRow('抓取通道', feedBox);

            const origUrl = activeRec.primary_source_url || activeRec.url || '';
            if (origUrl) {
              const urlBox = el('div', '', 'ds-prov-inline');
              urlBox.append(el('code', origUrl, 'ds-code-chip is-url'));
              const cpUrl = el('button', '复制', 'craft-link-btn');
              cpUrl.type = 'button';
              cpUrl.addEventListener('click', () => copyText(origUrl, cpUrl));
              const openUrl = el('a', '原文 ↗', 'craft-link-btn');
              openUrl.href = origUrl;
              openUrl.target = '_blank';
              openUrl.rel = 'noopener noreferrer';
              urlBox.append(cpUrl, openUrl);
              addProvRow('一手原文', urlBox);
            }

            const metaBits = [
              activeRec.category ? `分类：${activeRec.category}` : '',
              (activeRec.heat_score ?? activeRec.score) ? `热度分：${Math.round(Number(activeRec.heat_score ?? activeRec.score))}` : '',
              activeRec.fetched_at ? `入库时间：${fmtEpochShort(activeRec.fetched_at)}` : '',
              activeRec.used_in_video ? `已用于成片：${activeRec.used_in_video}` : '尚未用于成片'
            ].filter(Boolean);
            addProvRow('采集元数据', metaBits.join(' · '));
            right.append(provCard);

            const sumTxt = activeRec.key_takeaway || activeRec.summary || '';
            if (sumTxt) {
              const sumCard = el('section', '', 'ds-text-card');
              sumCard.append(el('div', '入库摘要', 'ds-card-kicker'), el('p', sumTxt));
              right.append(sumCard);
            }
            if (activeRec.content && activeRec.content !== sumTxt) {
              const bodyCard = el('section', '', 'ds-text-card');
              bodyCard.append(el('div', '抓取正文节选', 'ds-card-kicker'), el('p', activeRec.content));
              right.append(bodyCard);
            }
            if (Array.isArray(activeRec.quotes) && activeRec.quotes.length) {
              const qCard = el('section', '', 'ds-text-card');
              qCard.append(el('div', `关联一线原话 (${activeRec.quotes.length})`, 'ds-card-kicker'));
              activeRec.quotes.forEach((q) => {
                const qb = el('div', '', 'ds-quote-item');
                qb.append(
                  el('strong', `${q.speaker || '评论者'}${q.role_or_channel ? ` · ${q.role_or_channel}` : ''}`),
                  el('p', q.zh_translation || q.quote_text || '')
                );
                qCard.append(qb);
              });
              right.append(qCard);
            }
          }
          split.append(right);
          body.append(split);
        } else {
          // 通用 SQLite 表格视图（支持 source_states 及任何卡带的自定义表）
          const tblWrap = el('div', '', 'ds-generic-wrap');
          const tbl = document.createElement('table');
          tbl.className = 'ds-generic-table';
          const cols = Array.isArray(data.columns) && data.columns.length
            ? data.columns
            : Object.keys(items[0] || {});
          const thead = document.createElement('thead');
          const htr = document.createElement('tr');
          cols.forEach((c) => htr.append(el('th', c)));
          thead.append(htr);
          tbl.append(thead);
          const tbody = document.createElement('tbody');
          items.forEach((rowObj) => {
            const tr = document.createElement('tr');
            cols.forEach((c) => {
              const val = rowObj[c];
              const txt = val === null || val === undefined ? '—' : (typeof val === 'object' ? JSON.stringify(val) : String(val));
              tr.append(el('td', txt));
            });
            tbody.append(tr);
          });
          tbl.append(tbody);
          tblWrap.append(tbl);
          body.append(tblWrap);
        }
      }
      boxEl.append(body);
      return;
    }

    // ==================== TAB 2：数据获取地址（sources.json 可视化编辑） ====================
    const srcWrap = el('div', '', 'ds-sources-wrap');
    const srcFileDisplay = data?.sources_file
      ? String(data.sources_file).replace(/\\/g, '/').replace(/^.*cards\//i, 'cards/')
      : 'sources.json';

    const sBar = el('div', '', 'ds-toolbar');
    const sLeft = el('div', '', 'ds-src-bar-left');
    sLeft.append(
      el('code', srcFileDisplay, 'ds-code-chip'),
      el('span', `共 ${srcCount} 个抓取地址`, 'ds-muted-note')
    );
    if (ds.sourcesDirty) {
      sLeft.append(el('span', '● 未保存修改', 'ds-dirty-pill'));
    }
    sBar.append(sLeft);

    const sActs = el('div', '', 'ds-src-bar-acts');
    const addBtn = el('button', '+ 新增抓取地址', 'btn xs soft');
    addBtn.type = 'button';
    addBtn.addEventListener('click', () => {
      const base = draftSources ? JSON.parse(JSON.stringify(draftSources)) : { sources: [], ai_relevance_keywords: [], noise_keywords: [] };
      if (!Array.isArray(base.sources)) base.sources = [];
      const newId = `custom-src-${Date.now().toString(36).slice(-4)}`;
      base.sources.unshift({
        id: newId,
        name: '新信源',
        adapter: 'rss',
        url: 'https://',
        tier: 2,
        weight: 2.0,
        category: 'general',
        interval_mins: 60,
        max_items: 10,
        require_ai_match: false
      });
      cb.onDatastoreSwitchTab?.('sources', { highlightSourceId: newId });
      cb.onDatastoreUpdateDraftSources?.(base, true);
    });
    const aiBtn = el('button', '✨ 让 AI 帮我配新信源', 'btn xs soft');
    aiBtn.type = 'button';
    aiBtn.addEventListener('click', () => {
      cb.closeModal?.();
      cb.onPrefillAi?.(
        `请帮我查看并调整数据仓的抓取信源配置（${srcFileDisplay}），我想增加或替换以下数据获取地址：`,
        { stepId: v?.vault?.attached_to_step || '', type: '数据获取地址', label: srcFileDisplay }
      );
    });
    const saveBtn = el('button', ds.saving ? '保存中…' : '💾 保存配置', `btn xs ${ds.sourcesDirty ? 'primary' : 'soft'}`);
    saveBtn.type = 'button';
    saveBtn.disabled = Boolean(ds.saving || !draftSources);
    saveBtn.addEventListener('click', () => cb.onDatastoreSaveSources?.({ fetchAfter: false }));
    sActs.append(addBtn, aiBtn, saveBtn);

    if (data?.producer_card) {
      const saveFetchBtn = el('button', ds.fetching ? '⏳ 正在拉取…' : '⚡ 保存并立即拉取', 'btn xs primary');
      saveFetchBtn.type = 'button';
      saveFetchBtn.disabled = Boolean(ds.saving || ds.fetching || !draftSources);
      saveFetchBtn.addEventListener('click', () => cb.onDatastoreSaveSources?.({ fetchAfter: true }));
      sActs.append(saveFetchBtn);
    }
    sBar.append(sActs);
    srcWrap.append(sBar);

    const srcScroll = el('div', '', 'ds-sources-scroll');
    if (!draftSources) {
      const empty = el('div', '', 'ds-empty-box');
      empty.append(
        el('strong', '当前数据仓尚未绑定信源配置文件（sources.json）'),
        el('p', '点击右上角「+ 新增抓取地址」可新建信源清单，或让左侧 AI 帮你接入目标网站/接口。')
      );
      srcScroll.append(empty);
    } else {
      const statesById = new Map();
      (data?.source_states || []).forEach((st) => {
        if (st?.source_id) statesById.set(st.source_id, st);
      });
      const mutateDraft = (fn, rerender = false) => {
        const next = JSON.parse(JSON.stringify(draftSources));
        fn(next);
        cb.onDatastoreUpdateDraftSources?.(next, rerender);
      };

      const ADAPTERS = [
        ['rss', 'RSS / Atom 订阅'],
        ['hn_api', 'Hacker News API'],
        ['hf_papers', 'HuggingFace Papers'],
        ['github_trending', 'GitHub Trending']
      ];

      (draftSources.sources || []).forEach((src, idx) => {
        const isHi = ds.highlightSourceId && src.id === ds.highlightSourceId;
        const isOff = src.enabled === false;
        const card = el('div', '', `ds-src-card${isHi ? ' is-highlight' : ''}${isOff ? ' is-disabled' : ''}`);

        const rTop = el('div', '', 'ds-sc-top');
        const enLbl = el('label', '', 'ds-en-check');
        const enChk = document.createElement('input');
        enChk.type = 'checkbox';
        enChk.checked = !isOff;
        enChk.addEventListener('change', () => mutateDraft((d) => { d.sources[idx].enabled = enChk.checked; }, true));
        enLbl.append(enChk, el('span', enChk.checked ? '启用' : '暂停'));

        const nameInp = document.createElement('input');
        nameInp.type = 'text';
        nameInp.className = 'ctrl ds-name-inp';
        nameInp.value = src.name || '';
        nameInp.placeholder = '信源名称（如 OpenAI Official）';
        nameInp.addEventListener('input', () => mutateDraft((d) => { d.sources[idx].name = nameInp.value; }, false));

        const adSel = document.createElement('select');
        adSel.className = 'ctrl ds-ad-sel';
        const hasCur = ADAPTERS.some(([k]) => k === src.adapter);
        const adList = hasCur ? ADAPTERS : [...ADAPTERS, [src.adapter || 'rss', src.adapter || 'rss']];
        adList.forEach(([k, lbl]) => {
          const o = el('option', lbl);
          o.value = k;
          adSel.append(o);
        });
        adSel.value = src.adapter || 'rss';
        adSel.addEventListener('change', () => mutateDraft((d) => { d.sources[idx].adapter = adSel.value; }, false));

        const st = statesById.get(src.id);
        let stTxt = '未拉取';
        let stCls = 'ds-st-pill';
        if (st?.last_error) {
          stTxt = `⚠ 失败 ${st.consecutive_failures || 1} 次`;
          stCls += ' is-warn';
        } else if (st?.last_success_at) {
          stTxt = `✓ 已入库 ${st.total_fetched ?? 0} 条 · ${fmtEpochShort(st.last_success_at)}`;
          stCls += ' is-ok';
        }
        const stPill = el('span', stTxt, stCls);
        if (st?.last_error) stPill.title = st.last_error;

        const delBtn = el('button', '✕', 'btn xs soft ds-del-btn');
        delBtn.type = 'button';
        delBtn.title = '删除这个抓取地址';
        delBtn.addEventListener('click', () => mutateDraft((d) => { d.sources.splice(idx, 1); }, true));

        rTop.append(enLbl, nameInp, adSel, stPill, delBtn);
        card.append(rTop);

        const rUrl = el('div', '', 'ds-sc-url-row');
        rUrl.append(el('label', '抓取地址'));
        const urlInp = document.createElement('input');
        urlInp.type = 'url';
        urlInp.className = 'ctrl ds-url-inp';
        urlInp.value = src.url || '';
        urlInp.placeholder = 'https://example.com/rss.xml';
        urlInp.addEventListener('input', () => mutateDraft((d) => { d.sources[idx].url = urlInp.value; }, false));
        const cpBtn = el('button', '复制', 'btn xs soft');
        cpBtn.type = 'button';
        cpBtn.addEventListener('click', () => copyText(urlInp.value, cpBtn));
        rUrl.append(urlInp, cpBtn);
        card.append(rUrl);

        const rMeta = el('div', '', 'ds-sc-meta-row');
        const catField = el('label', '', 'ds-mini-field');
        catField.append(el('span', '分类'));
        const catInp = document.createElement('input');
        catInp.type = 'text';
        catInp.className = 'ctrl ds-mini-inp';
        catInp.value = src.category || 'general';
        catInp.addEventListener('input', () => mutateDraft((d) => { d.sources[idx].category = catInp.value; }, false));
        catField.append(catInp);

        const maxField = el('label', '', 'ds-mini-field');
        maxField.append(el('span', '单次条数'));
        const maxInp = document.createElement('input');
        maxInp.type = 'number';
        maxInp.min = '1';
        maxInp.max = '100';
        maxInp.className = 'ctrl ds-mini-num';
        maxInp.value = String(src.max_items ?? 12);
        maxInp.addEventListener('input', () => mutateDraft((d) => { d.sources[idx].max_items = Math.max(1, Number(maxInp.value) || 10); }, false));
        maxField.append(maxInp);

        const intField = el('label', '', 'ds-mini-field');
        intField.append(el('span', '冷却(分)'));
        const intInp = document.createElement('input');
        intInp.type = 'number';
        intInp.min = '5';
        intInp.max = '1440';
        intInp.className = 'ctrl ds-mini-num';
        intInp.value = String(src.interval_mins ?? 60);
        intInp.addEventListener('input', () => mutateDraft((d) => { d.sources[idx].interval_mins = Math.max(5, Number(intInp.value) || 60); }, false));
        intField.append(intInp);

        const aiField = el('label', '', 'ds-mini-check');
        const aiChk = document.createElement('input');
        aiChk.type = 'checkbox';
        aiChk.checked = Boolean(src.require_ai_match);
        aiChk.addEventListener('change', () => mutateDraft((d) => { d.sources[idx].require_ai_match = aiChk.checked; }, false));
        aiField.append(aiChk, el('span', '仅保留匹配相关关键词的条目'));

        rMeta.append(catField, maxField, intField, aiField);
        card.append(rMeta);
        srcScroll.append(card);
      });

      // 关键词过滤配置
      const kwCard = el('section', '', 'ds-kw-card');
      kwCard.append(el('div', '入库关键词过滤（逗号分隔，保存后对下次拉取生效）', 'ds-card-kicker'));
      const kwGrid = el('div', '', 'ds-kw-grid');

      const relBox = el('div', '', 'ds-kw-col');
      relBox.append(el('label', '关注关键词（ai_relevance_keywords）'));
      const relTa = document.createElement('textarea');
      relTa.className = 'ctrl ds-kw-ta';
      relTa.rows = 3;
      relTa.value = (draftSources.ai_relevance_keywords || []).join(', ');
      relTa.addEventListener('input', () => mutateDraft((d) => {
        d.ai_relevance_keywords = relTa.value.split(/[,，\n]+/).map((s) => s.trim()).filter(Boolean);
      }, false));
      relBox.append(relTa);

      const badBox = el('div', '', 'ds-kw-col');
      badBox.append(el('label', '噪音屏蔽词（noise_keywords）'));
      const badTa = document.createElement('textarea');
      badTa.className = 'ctrl ds-kw-ta';
      badTa.rows = 3;
      badTa.value = (draftSources.noise_keywords || []).join(', ');
      badTa.addEventListener('input', () => mutateDraft((d) => {
        d.noise_keywords = badTa.value.split(/[,，\n]+/).map((s) => s.trim()).filter(Boolean);
      }, false));
      badBox.append(badTa);

      kwGrid.append(relBox, badBox);
      kwCard.append(kwGrid);
      srcScroll.append(kwCard);
    }

    srcWrap.append(srcScroll);
    body.append(srcWrap);
    boxEl.append(body);
  }

  // 5B. 平台原生：跨卡带共享媒体资产仓浏览器（media_vault — 角色/场景/道具/首帧/片段统一入库与锁定复用）
  function renderMediaVaultModal(boxEl, state, cb) {
    const mv = state.activeMediaVaultState || {};
    const vault = mv.vault || state.activeVaultModal?.vault || {};
    const data = mv.data || null;
    const items = Array.isArray(data?.items) ? data.items : [];
    const totalCnt = data?.total_count ?? items.length;
    const lockedCnt = data?.locked_count ?? items.filter((x) => x.locked_for_reuse).length;
    const title = vault.title || mv.vaultId || '跨卡带共享媒体资产仓';
    const categories = Array.isArray(vault.categories) && vault.categories.length
      ? vault.categories
      : ['character', 'scene', 'prop', 'frame', 'clip'];
    const catLabelMap = {
      all: '全部',
      character: '角色定妆',
      scene: '场景设定',
      prop: '关键道具',
      frame: '分镜首帧',
      clip: '视频片段',
      general: '通用素材'
    };

    const head = buildModalHead(
      `📦 ${title}`,
      `跨卡带共享 · 共 ${totalCnt} 项 · ⭐ ${lockedCnt} 项已锁定复用`,
      cb.closeModal
    );
    const hTools = el('div', '', 'ds-head-tools');
    if (data?.vault_dir) {
      const openDirBtn = el('button', '📂 打开资产仓目录', 'btn xs soft');
      openDirBtn.type = 'button';
      openDirBtn.title = data.vault_dir;
      openDirBtn.addEventListener('click', () => {
        if (items[0]?.abs_path) cb.onOpenLocalFile?.(items[0].abs_path, true);
        else cb.showToast?.(`共享仓目录：${data.vault_dir}`);
      });
      hTools.append(openDirBtn);
    }
    const refBtn = el('button', mv.loading ? '刷新中…' : '↻ 刷新', 'btn xs soft');
    refBtn.type = 'button';
    refBtn.disabled = Boolean(mv.loading);
    refBtn.addEventListener('click', () => cb.onMediaVaultQuery?.({}));
    hTools.append(refBtn);
    const closeX = head.querySelector('.close-x');
    if (closeX) head.insertBefore(hTools, closeX);
    else head.append(hTools);
    boxEl.append(head);

    const body = el('div', '', 'modal-body no-pad ds-modal-body mv-modal-body');
    if (mv.lastError) {
      body.append(el('div', `⚠ ${mv.lastError}`, 'ds-err-banner'));
    }

    // 顶部筛选与入库操作栏
    const bar = el('div', '', 'ds-toolbar mv-toolbar');
    const leftGroup = el('div', '', 'mv-tb-left');

    const catPills = el('div', '', 'mv-cat-pills');
    ['all', ...categories].forEach((c) => {
      const active = (mv.category || 'all') === c;
      const cnt = c === 'all' ? totalCnt : (data?.category_counts?.[c] || 0);
      const b = el('button', `${catLabelMap[c] || c}${cnt ? ` (${cnt})` : ''}`, `mv-cat-pill${active ? ' active' : ''}`);
      b.type = 'button';
      b.addEventListener('click', () => cb.onMediaVaultQuery?.({ category: c }));
      catPills.append(b);
    });
    leftGroup.append(catPills);

    const lockOnlyBtn = el(
      'button',
      mv.lockedOnly ? '⭐ 仅看已锁定复用 ✓' : '☆ 仅看已锁定复用',
      `btn xs ${mv.lockedOnly ? 'primary' : 'soft'}`
    );
    lockOnlyBtn.type = 'button';
    lockOnlyBtn.addEventListener('click', () => cb.onMediaVaultQuery?.({ lockedOnly: !mv.lockedOnly }));
    leftGroup.append(lockOnlyBtn);

    const searchIn = document.createElement('input');
    searchIn.type = 'text';
    searchIn.className = 'ctrl mv-search';
    searchIn.placeholder = '搜索角色名、提示词或标签…';
    searchIn.value = mv.q || '';
    searchIn.addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter') cb.onMediaVaultQuery?.({ q: searchIn.value.trim() });
    });
    leftGroup.append(searchIn);

    const rightGroup = el('div', '', 'mv-tb-right');
    const upCatSel = document.createElement('select');
    upCatSel.className = 'ctrl mv-up-cat';
    upCatSel.title = '选择入库分类';
    categories.forEach((c) => {
      const o = el('option', `入库分类：${catLabelMap[c] || c}`);
      o.value = c;
      upCatSel.append(o);
    });
    upCatSel.value = mv.uploadCategory || categories[0] || 'character';
    upCatSel.addEventListener('change', () => cb.onMediaVaultSetUploadCategory?.(upCatSel.value));

    const dlBtn = el('button', mv.dlOpen ? '收起下载目录' : '📥 从下载目录入库', `btn xs ${mv.dlOpen ? 'primary' : 'soft'}`);
    dlBtn.type = 'button';
    dlBtn.addEventListener('click', () => cb.onMediaVaultToggleDownloads?.());

    const fileInput = document.createElement('input');
    fileInput.type = 'file';
    fileInput.className = 'hidden';
    fileInput.accept = 'image/*,video/*';
    fileInput.addEventListener('change', () => {
      const f = fileInput.files?.[0];
      if (f) cb.onMediaVaultUploadFile?.(f, upCatSel.value);
      fileInput.value = '';
    });
    const upBtn = el('button', '＋ 上传素材入库', 'btn xs primary');
    upBtn.type = 'button';
    upBtn.addEventListener('click', () => fileInput.click());

    rightGroup.append(upCatSel, dlBtn, upBtn, fileInput);
    bar.append(leftGroup, rightGroup);
    body.append(bar);

    // 可选：从系统 Downloads 目录一键入库条
    if (mv.dlOpen) {
      const dlTray = el('div', '', 'hr-dl-tray mv-dl-tray');
      const dlHead = el('div', '', 'hr-dl-head');
      dlHead.append(
        el('strong', `📥 点击任意最新下载文件即可直接存入「${title}」并锁定复用（分类：${catLabelMap[upCatSel.value] || upCatSel.value}）`)
      );
      dlTray.append(dlHead);
      const dlItems = Array.isArray(mv.dlItems) ? mv.dlItems : [];
      if (!dlItems.length) {
        dlTray.append(el('div', '下载目录中暂无可用的图片/视频文件。', 'hr-dl-empty'));
      } else {
        const strip = el('div', '', 'hr-dl-strip');
        dlItems.slice(0, 12).forEach((f) => {
          const c = el('button', '', 'hr-dl-card');
          c.type = 'button';
          const th = el('div', '', 'hr-dl-thumb');
          if (f.media_kind === 'image' && f.url) {
            const im = document.createElement('img');
            im.src = f.url;
            im.alt = f.name;
            th.append(im);
          } else {
            th.append(el('span', f.media_kind === 'video' ? '🎬 视频' : (f.ext || 'FILE').toUpperCase(), 'hr-dl-ext'));
          }
          const mt = el('div', '', 'hr-dl-meta');
          mt.append(el('div', f.name, 'hr-dl-name'));
          c.append(th, mt);
          c.addEventListener('click', () => cb.onMediaVaultImportDownload?.(f, upCatSel.value));
          strip.append(c);
        });
        dlTray.append(strip);
      }
      body.append(dlTray);
    }

    // 资产画廊主区域
    const galleryWrap = el('div', '', 'mv-gallery-scroll');
    if (mv.loading && !items.length) {
      galleryWrap.append(el('div', '⏳ 正在加载跨卡带共享媒体资产仓…', 'muted-empty'));
    } else if (!items.length) {
      const emp = el('div', '', 'craft-empty-box mv-empty-box');
      emp.append(
        el('strong', '共享资产仓目前为空'),
        el('p', '在任意卡带的人工接力节点里点击「⭐ 存共享仓复用」，或点上方「📥 从下载目录入库 / ＋ 上传素材入库」，即可把定妆满意的角色与场景固化在此，供所有续集和新卡带直接复用。')
      );
      galleryWrap.append(emp);
    } else {
      const grid = el('div', '', 'mv-gallery-grid');
      items.forEach((it) => {
        const locked = Boolean(it.locked_for_reuse);
        const card = el('article', '', `mv-asset-card${locked ? ' is-locked' : ''}`);
        const media = el('div', '', 'mv-asset-media');
        if (it.media_kind === 'video' && it.url) {
          const vid = document.createElement('video');
          vid.controls = true;
          vid.preload = 'metadata';
          vid.src = it.url;
          media.append(vid);
        } else if (it.url) {
          const img = document.createElement('img');
          img.src = it.url;
          img.alt = it.name || it.id;
          img.addEventListener('click', () => cb.onOpenLocalFile?.(it.abs_path, false));
          media.append(img);
        } else {
          media.append(el('div', it.ext?.toUpperCase() || 'ASSET', 'hr-dl-ext'));
        }
        if (locked) {
          media.append(el('span', '⭐ 已锁定复用', 'mv-lock-ribbon'));
        }
        card.append(media);

        const info = el('div', '', 'mv-asset-info');
        const top = el('div', '', 'mv-ai-top');
        top.append(
          el('strong', it.name || it.id, 'mv-asset-name'),
          el('span', catLabelMap[it.category] || it.category || '素材', 'mv-cat-tag')
        );
        info.append(top);

        if (it.source_card_id) {
          info.append(el('div', `来源卡带：${it.source_card_id}${it.source_step_id ? ` · ${it.source_step_id}` : ''}`, 'mv-asset-src'));
        }
        if (it.prompt) {
          const p = el('div', it.prompt, 'mv-asset-prompt');
          p.title = it.prompt;
          info.append(p);
        }

        const foot = el('div', '', 'mv-asset-foot');
        const lkBtn = el('button', locked ? '★ 取消锁定' : '☆ 锁定复用', `btn xs ${locked ? 'hr-btn-approved' : 'soft'}`);
        lkBtn.type = 'button';
        lkBtn.addEventListener('click', () => cb.onMediaVaultMutate?.({
          action: 'toggle_lock',
          asset_id: it.id,
          locked_for_reuse: !locked
        }));
        foot.append(lkBtn);

        if (it.prompt) {
          const cpBtn = el('button', '📋 Prompt', 'btn xs soft');
          cpBtn.type = 'button';
          cpBtn.addEventListener('click', () => copyText(it.prompt, cpBtn));
          foot.append(cpBtn);
        }

        const revBtn = el('button', '📂', 'btn xs soft');
        revBtn.type = 'button';
        revBtn.title = '在文件管理器定位此素材';
        revBtn.addEventListener('click', () => cb.onOpenLocalFile?.(it.abs_path, true));
        foot.append(revBtn);

        if (mv.pendingDeleteAssetId === it.id) {
          const cfmBtn = el('button', '确认删', 'btn xs danger-soft');
          cfmBtn.type = 'button';
          cfmBtn.addEventListener('click', () => cb.onMediaVaultMutate?.({ action: 'delete', asset_id: it.id }));
          const canBtn = el('button', '取消', 'btn xs soft');
          canBtn.type = 'button';
          canBtn.addEventListener('click', () => cb.onMediaVaultPendingDelete?.(null));
          foot.append(cfmBtn, canBtn);
        } else {
          const delBtn = el('button', '删', 'btn xs soft');
          delBtn.type = 'button';
          delBtn.title = '从共享仓删除此素材';
          delBtn.addEventListener('click', () => cb.onMediaVaultPendingDelete?.(it.id));
          foot.append(delBtn);
        }

        info.append(foot);
        card.append(info);
        grid.append(card);
      });
      galleryWrap.append(grid);
    }
    body.append(galleryWrap);
    boxEl.append(body);
  }

  function escHtml(s) {
    return String(s || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function renderDocsVaultMarkdownHtml(md, filePathsSet) {
    let src = String(md || '').replace(/\r\n/g, '\n');
    let out = '';
    const inline = (line) => escHtml(line)
      .replace(/`([^`]+)`/g, '<code>$1</code>')
      .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
      .replace(/\*([^*]+)\*/g, '<em>$1</em>')
      .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>')
      .replace(/\[([^\]]+)\]\((\.?\/?[^\s)]+\.(?:md|markdown|json|txt))\)/gi, (_, label, rawHref) => {
        const clean = rawHref.replace(/^\.\//, '');
        if (filePathsSet && filePathsSet.has(clean)) {
          return `<a href="#" class="dv-md-jump" data-dv-jump="${escHtml(clean)}">${label}</a>`;
        }
        return `<code>${label}</code>`;
      });

    const fm = src.match(/^---\n([\s\S]*?)\n---\n?/);
    if (fm) {
      src = src.slice(fm[0].length);
      const fmLines = fm[1].split('\n');
      const pairs = [];
      for (let k = 0; k < fmLines.length; k++) {
        const m = fmLines[k].match(/^([A-Za-z0-9_-]+):\s*(.*)$/);
        if (!m) continue;
        let val = m[2].trim();
        if (val === '>-' || val === '>' || val === '|-' || val === '|') {
          const cont = [];
          while (k + 1 < fmLines.length && /^\s+/.test(fmLines[k + 1])) {
            cont.push(fmLines[++k].trim());
          }
          val = cont.join(' ');
        }
        val = val.replace(/^["']|["']$/g, '');
        const keyLabel = m[1] === 'name' ? '名称' : (m[1] === 'description' ? '适用说明' : m[1]);
        if (val) pairs.push(`<span class="dv-fm-item"><strong>${escHtml(keyLabel)}：</strong>${escHtml(val)}</span>`);
      }
      if (pairs.length) out += `<div class="dv-frontmatter">${pairs.join('')}</div>`;
    }

    const lines = src.split('\n');
    let i = 0;
    const isTableSep = (l) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$/.test(l);
    const splitRow = (l) => l.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map((c) => c.trim());

    while (i < lines.length) {
      const line = lines[i];
      if (!line.trim()) { i++; continue; }
      if (/^\s*```/.test(line)) {
        const codeLines = [];
        i++;
        while (i < lines.length && !/^\s*```/.test(lines[i])) { codeLines.push(lines[i]); i++; }
        i++;
        out += `<pre><code>${escHtml(codeLines.join('\n'))}</code></pre>`;
        continue;
      }
      if (/^\s*(?:-{3,}|\*{3,}|_{3,})\s*$/.test(line)) { out += '<hr>'; i++; continue; }
      const hm = line.match(/^(#{1,4})\s+(.*)$/);
      if (hm) { out += `<h${hm[1].length}>${inline(hm[2].trim())}</h${hm[1].length}>`; i++; continue; }
      if (line.includes('|') && i + 1 < lines.length && isTableSep(lines[i + 1])) {
        const headers = splitRow(line);
        i += 2;
        const rows = [];
        while (i < lines.length && lines[i].includes('|') && lines[i].trim()) { rows.push(splitRow(lines[i])); i++; }
        out += '<div class="dv-table-wrap"><table><thead><tr>'
          + headers.map((h) => `<th>${inline(h)}</th>`).join('')
          + '</tr></thead><tbody>'
          + rows.map((r) => '<tr>' + headers.map((_, ci) => `<td>${inline(r[ci] || '')}</td>`).join('') + '</tr>').join('')
          + '</tbody></table></div>';
        continue;
      }
      if (/^\s*>\s?/.test(line)) {
        const qLines = [];
        while (i < lines.length && /^\s*>\s?/.test(lines[i])) { qLines.push(lines[i].replace(/^\s*>\s?/, '')); i++; }
        out += `<blockquote><p>${qLines.map(inline).join('<br>')}</p></blockquote>`;
        continue;
      }
      if (/^\s*[-*•]\s+/.test(line)) {
        const items = [];
        while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*[-*•]\s+/, '')); i++; }
        out += `<ul>${items.map((it) => `<li>${inline(it)}</li>`).join('')}</ul>`;
        continue;
      }
      const olMatch = line.match(/^\s*(\d+)\.\s+/);
      if (olMatch) {
        const startNum = Number(olMatch[1]) || 1;
        const items = [];
        while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*\d+\.\s+/, '')); i++; }
        out += `<ol start="${startNum}">${items.map((it) => `<li>${inline(it)}</li>`).join('')}</ol>`;
        continue;
      }
      const pLines = [];
      while (
        i < lines.length && lines[i].trim()
        && !/^(#{1,4}\s|```|\s*>\s?|\s*[-*•]\s+|\s*\d+\.\s+|\s*(?:-{3,}|\*{3,})\s*$)/.test(lines[i])
        && !(lines[i].includes('|') && i + 1 < lines.length && isTableSep(lines[i + 1]))
      ) {
        pLines.push(lines[i]);
        i++;
      }
      out += `<p>${pLines.map(inline).join('<br>')}</p>`;
    }
    return out;
  }

  function renderDocsJsonPreview(parent, content) {
    try {
      const parsed = JSON.parse(content || '{}');
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        parent.append(el('pre', JSON.stringify(parsed, null, 2), 'dv-raw-pre'));
        return;
      }
      const grid = el('div', '', 'dv-json-grid');
      const appendKvRow = (wrap, obj) => {
        const row = el('div', '', 'dv-jc-kv-row');
        Object.entries(obj).forEach(([ok, ov]) => {
          const pair = el('span', '', 'dv-jc-kv-pair');
          pair.append(el('em', `${ok}:`), el('strong', typeof ov === 'object' && ov !== null ? JSON.stringify(ov) : String(ov ?? '')));
          row.append(pair);
        });
        wrap.append(row);
      };
      Object.entries(parsed).forEach(([k, v]) => {
        const isWide = Array.isArray(v) || (v && typeof v === 'object');
        const card = el('div', '', `dv-json-card${isWide ? ' is-wide' : ''}`);
        card.append(el('div', k, 'dv-jc-key'));
        if (Array.isArray(v)) {
          const hasObj = v.some((item) => item && typeof item === 'object' && !Array.isArray(item));
          if (hasObj) {
            const box = el('div', '', 'dv-jc-obj-list');
            v.forEach((item) => {
              if (item && typeof item === 'object' && !Array.isArray(item)) appendKvRow(box, item);
              else box.append(el('div', String(item ?? ''), 'dv-jc-kv-row'));
            });
            card.append(box);
          } else {
            const ul = el('ul', '', 'dv-jc-list');
            v.forEach((item) => ul.append(el('li', String(item ?? ''))));
            card.append(ul);
          }
        } else if (v && typeof v === 'object') {
          const box = el('div', '', 'dv-jc-obj-list');
          Object.entries(v).forEach(([ok, ov]) => {
            const row = el('div', '', 'dv-jc-kv-row');
            const pair = el('span', '', 'dv-jc-kv-pair');
            pair.append(el('em', `${ok}:`), el('strong', typeof ov === 'object' && ov !== null ? JSON.stringify(ov) : String(ov ?? '')));
            row.append(pair);
            box.append(row);
          });
          card.append(box);
        } else {
          card.append(el('div', String(v ?? ''), 'dv-jc-val'));
        }
        grid.append(card);
      });
      parent.append(grid);
    } catch {
      parent.append(el('pre', content || '', 'dv-raw-pre'));
    }
  }

  // 平台原生文档/规则资产仓（kind: "docs_vault"）：零 HTML 手写，自动资产清单 + Markdown/JSON 富文本预览
  function renderDocsVaultModal(boxEl, state, cb) {
    const dv = state.activeDocsVaultState;
    const vault = dv?.vault || state.activeVaultModal?.vault || {};
    const title = vault.title || vault.id || '文档与规则仓';
    const files = Array.isArray(dv?.files) ? dv.files : [];
    const sub = `目录：${dv?.dir || '.'} · 共 ${files.length} 份可读资产${vault.attached_to_step ? ` · 挂接于 ${vault.attached_to_step}` : ''}`;
    boxEl.append(buildModalHead(title, sub, cb.closeModal));

    const body = el('div', '', 'modal-body no-pad dv-modal-body');
    const split = el('div', '', 'dv-split');

    // 左栏：仓内资产清单（这里放了什么）
    const rail = el('aside', '', 'dv-rail');
    const railHead = el('div', '', 'dv-rail-head');
    railHead.append(el('strong', `仓内资产清单 (${files.length})`));
    const searchInp = document.createElement('input');
    searchInp.type = 'search';
    searchInp.className = 'dv-search';
    searchInp.placeholder = '搜索文档名或说明…';
    searchInp.value = dv?.q || '';
    searchInp.addEventListener('input', () => cb.onDocsVaultSearch?.(searchInp.value));
    railHead.append(searchInp);
    rail.append(railHead);

    const railList = el('div', '', 'dv-rail-list');
    const q = String(dv?.q || '').trim().toLowerCase();
    const filtered = q
      ? files.filter((f) => `${f.title} ${f.rel_path} ${f.note || ''}`.toLowerCase().includes(q))
      : files;
    if (!filtered.length) {
      railList.append(el('div', '该目录下暂无匹配的文档文件。', 'dv-empty-note'));
    } else {
      filtered.forEach((f) => {
        const isActive = f.rel_path === dv?.activeRelPath;
        const btn = el('button', '', `dv-file-card${isActive ? ' active' : ''}`);
        btn.type = 'button';
        const top = el('div', '', 'dv-fc-top');
        const nameWrap = el('span', '', 'dv-fc-name');
        if (global.CFIcons?.el) {
          nameWrap.append(global.CFIcons.el(f.kind === 'json' ? 'code' : 'file-text', { size: 13 }));
        }
        nameWrap.append(el('strong', f.title || f.name));
        top.append(nameWrap, el('span', f.kind === 'markdown' ? 'MD' : f.kind.toUpperCase(), 'dv-fc-badge'));
        btn.append(top);
        if (f.note) btn.append(el('div', f.note, 'dv-fc-note'));
        const foot = el('div', '', 'dv-fc-foot');
        foot.append(el('code', f.rel_path), el('span', `${f.char_count || 0} 字`));
        btn.append(foot);
        btn.addEventListener('click', () => cb.onDocsVaultSelectFile?.(f.rel_path));
        railList.append(btn);
      });
    }
    rail.append(railList);

    // 右栏：富文本 Markdown / JSON 预览台
    const stage = el('section', '', 'dv-stage');
    const af = dv?.activeFile || null;
    const isRaw = dv?.mode === 'raw';

    const toolbar = el('div', '', 'dv-toolbar');
    const tbLeft = el('div', '', 'dv-tb-left');
    tbLeft.append(
      el('strong', af?.title || af?.name || '未选中文档'),
      af?.rel_path ? el('code', `${dv?.dir && dv.dir !== '.' ? `${dv.dir}/` : ''}${af.rel_path}`) : el('span', '')
    );
    const tbRight = el('div', '', 'dv-tb-right');
    const seg = el('div', '', 'seg seg-compact');
    const bPrev = el('button', '阅读预览', !isRaw ? 'active' : '');
    bPrev.type = 'button';
    bPrev.addEventListener('click', () => cb.onDocsVaultSetMode?.('preview'));
    const bRaw = el('button', '查看原文', isRaw ? 'active' : '');
    bRaw.type = 'button';
    bRaw.addEventListener('click', () => cb.onDocsVaultSetMode?.('raw'));
    seg.append(bPrev, bRaw);

    const cpBtn = el('button', '', 'btn xs soft');
    cpBtn.type = 'button';
    if (global.CFIcons?.el) cpBtn.append(global.CFIcons.el('copy', { size: 12 }));
    cpBtn.append(el('span', '复制全文'));
    cpBtn.disabled = !af?.content;
    cpBtn.addEventListener('click', () => copyText(af?.content || '', cpBtn));

    const aiBtn = el('button', '', 'btn xs soft');
    aiBtn.type = 'button';
    if (global.CFIcons?.el) aiBtn.append(global.CFIcons.el('sparkles', { size: 12 }));
    aiBtn.append(el('span', '让 AI 改这份文档'));
    aiBtn.disabled = !af?.rel_path;
    aiBtn.addEventListener('click', () => {
      const fullRel = dv?.dir && dv.dir !== '.' ? `${dv.dir}/${af.rel_path}` : af.rel_path;
      cb.closeModal?.();
      cb.onPrefillAi?.(
        `请帮我修改下挂文档仓「${title}」中的文件 ${fullRel}：`,
        { stepId: vault.attached_to_step || '', type: '文档仓文件', label: af.title || af.name, json: { vault_id: vault.id, path: fullRel } }
      );
    });

    tbRight.append(seg, cpBtn, aiBtn);
    toolbar.append(tbLeft, tbRight);
    stage.append(toolbar);

    const scroll = el('div', '', 'dv-scroll');
    if (dv?.loading) {
      scroll.append(el('div', '正在加载文档内容…', 'dv-empty-note'));
    } else if (dv?.lastError) {
      scroll.append(el('div', `加载失败：${dv.lastError}`, 'dv-empty-note is-err'));
    } else if (!af) {
      scroll.append(el('div', '请从左侧仓内资产清单选择一份文档进行阅读。', 'dv-empty-note'));
    } else if (isRaw || af.kind === 'text') {
      scroll.append(el('pre', af.content || '', 'dv-raw-pre'));
    } else if (af.kind === 'json') {
      renderDocsJsonPreview(scroll, af.content || '');
    } else {
      const art = el('article', '', 'dv-md-article');
      const relSet = new Set(files.map((x) => x.rel_path));
      art.innerHTML = renderDocsVaultMarkdownHtml(af.content || '', relSet);
      art.addEventListener('click', (ev) => {
        const link = ev.target?.closest?.('[data-dv-jump]');
        if (link) {
          ev.preventDefault();
          cb.onDocsVaultSelectFile?.(link.getAttribute('data-dv-jump'));
        }
      });
      scroll.append(art);
    }
    stage.append(scroll);

    split.append(rail, stage);
    body.append(split);
    boxEl.append(body);
  }

  // 6. 无生命周期松管外挂仓全屏内嵌工作台（Motion Lab 等 workbench、docs_vault 原生文档仓、media_vault 共享资产仓，以及 news.db 等 datastore 浏览器）
  function renderVaultWorkbenchModal(boxEl, state, cb) {
    const v = state.activeVaultModal;
    if (!v?.url && (v?.vault?.kind === 'docs_vault' || state.activeDocsVaultState)) {
      renderDocsVaultModal(boxEl, state, cb);
      return;
    }
    if (!v?.url && (v?.vault?.kind === 'media_vault' || state.activeMediaVaultState)) {
      renderMediaVaultModal(boxEl, state, cb);
      return;
    }
    if (!v?.url && (v?.vault?.kind === 'datastore' || state.activeDatastoreState)) {
      renderDatastoreExplorerModal(boxEl, state, cb);
      return;
    }
    const title = v?.vault?.title || v?.vault?.id || '松管外挂仓工作台';
    const stepTag = v?.vault?.attached_to_step ? `挂载于步骤 ${v.vault.attached_to_step} · 无生命周期松管` : '无生命周期松管仓';
    const head = buildModalHead(title, stepTag, cb.closeModal);
    if (v?.url) {
      const reloadBtn = el('button', '', 'btn sm soft');
      reloadBtn.type = 'button';
      if (global.CFIcons?.el) reloadBtn.append(global.CFIcons.el('rotate-cw', { size: 12 }));
      reloadBtn.append(el('span', '刷新工作台'));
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
