/* C3b 设计台前端总装 · 纯状态、草稿、通用干预口与版本分支模型（无 DOM、无 IPC、无跨房引用、零业务硬编码） */
(function (global) {
  'use strict';

  const clone = (obj) => JSON.parse(JSON.stringify(obj));

  const PROVIDER_PRESETS = {
    relay_openai: {
      name: 'OpenAI 兼容中转站',
      sub: 'OneAPI / NewAPI / 通用中转',
      protocol: 'openai_chat',
      baseUrl: 'https://api.openai.com/v1',
      models: ['gpt-4.1', 'claude-sonnet-4-5', 'deepseek-chat', 'gemini-2.5-pro']
    },
    deepseek: {
      name: 'DeepSeek 官方',
      sub: 'deepseek-chat / reasoner',
      protocol: 'openai_chat',
      baseUrl: 'https://api.deepseek.com/v1',
      models: ['deepseek-chat', 'deepseek-reasoner']
    },
    anthropic: {
      name: 'Anthropic 官方',
      sub: 'Claude 原生协议',
      protocol: 'anthropic',
      baseUrl: 'https://api.anthropic.com/v1',
      models: ['claude-sonnet-4-5', 'claude-opus-4-1', 'claude-haiku-3-5']
    },
    openai: {
      name: 'OpenAI 官方',
      sub: 'Chat / Responses API',
      protocol: 'openai_chat',
      baseUrl: 'https://api.openai.com/v1',
      models: ['gpt-4.1', 'gpt-4o', 'o3-mini']
    },
    ollama: {
      name: '本地 Ollama / LM Studio',
      sub: '纯离线本地推理',
      protocol: 'openai_chat',
      baseUrl: 'http://127.0.0.1:11434/v1',
      models: ['qwen2.5:14b', 'deepseek-r1:14b', 'llama3.3']
    },
    custom: {
      name: '完全自定义接口',
      sub: '自填 URL、协议与请求头',
      protocol: 'openai_chat',
      baseUrl: '',
      models: ['custom-model']
    }
  };

  function defaultSettings() {
    return {
      provider: 'relay_openai',
      protocol: 'openai_chat',
      baseUrl: '',
      apiKey: '',
      showApiKey: false,
      model: 'gpt-4.1',
      timeoutSec: 45,
      temperature: 0.35,
      customHeaders: '{}',
      pingState: { ok: false, text: '未配置外部中转站，当前使用本机规则管家' },
      theme: 'warm',
      fontSize: '13px',
      showCanvasGrid: true,
      autoBranchOnAi: true,
      maxTestHistory: 10
    };
  }

  /**
   * 100% 按步骤自由度（locked / slot / vibe）通用初始化运行期干预口，零业务硬编码。
   */
  function buildDefaultGatesForCard(card, xray) {
    const gates = {};
    const steps = card?.steps || [];
    const xraySteps = xray?.steps || {};
    steps.forEach((step, idx) => {
      const freedom = xraySteps[step.id]?.freedom || 'locked';
      if (freedom === 'vibe') {
        gates[step.id] = {
          enabled: true,
          label: 'AI 产出确认口',
          timeoutPolicy: '一直等待使用者确认后再继续',
          perms: [
            { key: 'edit_output', label: '允许使用者在流向下游前微调本步 AI 产出', desc: '仅编辑本步契约允许的字段，不改动底层工具。', on: true },
            { key: 'regen_once', label: '允许使用者在当前契约内重新生成一次', desc: '受同一 output_contract 强校验约束。', on: true }
          ]
        };
      } else {
        gates[step.id] = {
          enabled: false,
          label: idx === steps.length - 1 ? '交付前复核口' : '人工确认口',
          timeoutPolicy: '自动流转（不停顿）',
          perms: [
            { key: 'approve', label: '允许使用者确认放行或中止本步产出', desc: '在不破坏卡带契约的前提下由人工拍板放行。', on: true },
            { key: 'annotate', label: '允许使用者补充运行期备注参数', desc: '作为只读上下文透传给下一步。', on: false }
          ]
        };
      }
    });
    return gates;
  }

  function mapOptionsToSteps(card, viewInputs) {
    const map = new Map();
    const steps = card?.steps || [];
    for (const s of steps) map.set(s.id, []);
    const assigned = new Set();

    for (const step of steps) {
      for (const ref of Object.values(step.args || {})) {
        if (ref && Object.hasOwn(ref, 'input')) {
          const inp = (viewInputs || []).find((v) => v.key === ref.input);
          if (inp && !map.get(step.id).some((x) => x.key === inp.key)) {
            map.get(step.id).push(inp);
            assigned.add(inp.key);
          }
        }
      }
    }
    if (steps.length) {
      for (const inp of viewInputs || []) {
        if (!assigned.has(inp.key)) map.get(steps[0].id).push(inp);
      }
    }
    return map;
  }

  /**
   * 100% 从当前卡带的 slots.json (xray) 与 card.json 动态派生步骤展示元信息，绝不写死任何具体业务步骤名。
   */
  function buildStepMeta(card, xray) {
    const out = {};
    const xraySteps = xray?.steps || {};
    for (const step of card?.steps || []) {
      const xr = xraySteps[step.id] || {};
      const freedom = xr.freedom || 'locked';
      const ftext = freedom === 'slot' ? '有界插槽' : freedom === 'vibe' ? 'AI 现场生成口' : '固定配方';
      const cleanLabel = xr.label ? String(xr.label).split('·').pop().trim() : step.id;
      out[step.id] = {
        title: cleanLabel || step.id,
        testBtn: '▶ 校验试跑',
        freedom,
        ftext,
        summary: xr.summary || `调用授权工具 ${step.tool} 执行本步逻辑。`,
        inlineTag: freedom === 'vibe' && xr.output_contract
          ? { label: '输出契约', value: `${(xr.output_contract.required_top_keys || []).length} 项必填字段`, badge: '契约有界' }
          : null
      };
    }
    return out;
  }

  function createDraftFromInspect(loadedInspect, catalogCard, xray) {
    const cardClone = clone(loadedInspect.card);
    const catalogInputs = catalogCard?.inputs || [];
    const cardInputs = cardClone.inputs || {};
    const inputMetaMap = xray?.input_meta && typeof xray.input_meta === 'object' ? xray.input_meta : {};
    const enrichInput = (base) => {
      const m = inputMetaMap[base.key] && typeof inputMetaMap[base.key] === 'object' ? inputMetaMap[base.key] : {};
      return {
        ...base,
        short_label: m.label || '',
        description: m.description || '',
        placeholder: m.placeholder || '',
        choice_labels: m.choice_labels && typeof m.choice_labels === 'object' ? { ...m.choice_labels } : {}
      };
    };
    const viewInputs = catalogInputs.length
      ? catalogInputs.map((inp) => enrichInput({
          key: inp.key,
          label: inp.label || inp.key,
          default: inp.default ?? '',
          choices: Array.isArray(inp.choices) ? [...inp.choices] : [],
          max_chars: inp.max_chars || 64,
          public: true
        }))
      : Object.entries(cardInputs).map(([key, spec]) => enrichInput({
          key,
          label: spec?.label || key,
          default: spec?.default ?? '',
          choices: Array.isArray(spec?.enum) ? [...spec.enum] : [],
          max_chars: spec?.max_chars || 64,
          public: true
        }));

    const viewOutputs = (catalogCard?.outputs || []).map((out) => ({
      label: out.label,
      pointer: out.pointer
    }));

    return {
      card: cardClone,
      view_inputs: viewInputs,
      view_outputs: viewOutputs,
      steward_note: '',
      export_name: `${cardClone.id}-custom`,
      gates: buildDefaultGatesForCard(cardClone, xray)
    };
  }

  function syncFinalOutputToLastStep(draftState) {
    const steps = draftState?.card?.steps || [];
    if (!steps.length || !draftState?.card?.outputs) return;
    const lastId = steps[steps.length - 1].id;
    for (const outSpec of Object.values(draftState.card.outputs)) {
      if (outSpec && outSpec.from && Object.hasOwn(outSpec.from, 'step')) {
        outSpec.from.step = lastId;
      }
    }
  }

  function renameStep(draftState, step, nextId) {
    if (!nextId || !draftState) return false;
    const oldId = step.id;
    if (oldId === nextId) return false;
    step.id = nextId;
    for (const s of draftState.card.steps || []) {
      for (const v of Object.values(s.args || {})) {
        if (v && v.step === oldId) v.step = nextId;
      }
    }
    if (draftState.gates && draftState.gates[oldId]) {
      draftState.gates[nextId] = draftState.gates[oldId];
      delete draftState.gates[oldId];
    }
    syncFinalOutputToLastStep(draftState);
    return true;
  }

  function changeStepDependency(step, depId) {
    step.args = step.args || {};
    for (const [k, v] of Object.entries(step.args)) {
      if (v && Object.hasOwn(v, 'step')) delete step.args[k];
    }
    if (depId) step.args.prev = { step: depId };
  }

  function addDownstreamStep(draftState) {
    const steps = draftState.card.steps;
    const last = steps[steps.length - 1];
    const toolAliases = Object.keys(draftState.card.tools || {});
    const existing = new Set(steps.map((s) => s.id));
    let n = steps.length + 1;
    while (existing.has(`step_${n}`)) n += 1;
    const newId = `step_${n}`;
    const newArgs = {};
    for (const key of Object.keys(draftState.card.inputs || {})) {
      newArgs[key] = { input: key };
    }
    if (last) newArgs.prev = { step: last.id };
    steps.push({ id: newId, tool: toolAliases[0] || 'tool', args: newArgs });
    if (draftState.gates) {
      draftState.gates[newId] = {
        enabled: false,
        label: '人工确认口',
        timeoutPolicy: '自动流转（不停顿）',
        perms: [{ key: 'approve', label: '允许使用者确认放行', desc: '不改动底层工具逻辑。', on: true }]
      };
    }
    syncFinalOutputToLastStep(draftState);
    return newId;
  }

  function deleteStep(draftState, idx) {
    if (!draftState || (draftState.card.steps || []).length <= 1) return false;
    const removed = draftState.card.steps[idx]?.id;
    if (!removed) return false;
    draftState.card.steps.splice(idx, 1);
    for (const s of draftState.card.steps) {
      for (const [k, v] of Object.entries(s.args || {})) {
        if (v && v.step === removed) delete s.args[k];
      }
    }
    if (draftState.gates) delete draftState.gates[removed];
    syncFinalOutputToLastStep(draftState);
    return true;
  }

  function buildDraftPayload(draftState, overrides = {}) {
    if (typeof overrides.title === 'string') draftState.card.title = overrides.title.trim() || draftState.card.title;
    if (typeof overrides.exportName === 'string') draftState.export_name = overrides.exportName.trim();
    if (typeof overrides.stewardNote === 'string') draftState.steward_note = overrides.stewardNote.trim() || null;
    syncFinalOutputToLastStep(draftState);
    return {
      card: draftState.card,
      view_inputs: draftState.view_inputs,
      view_outputs: draftState.view_outputs,
      steward_note: draftState.steward_note || null,
      export_name: draftState.export_name || null
    };
  }

  function buildAiTweakBrief(card, step, stepXray, linkedSlots, userGoal) {
    const lines = [
      '# CartridgeFlow 节点微调指引',
      `- 卡带：${card.title || card.id} (\`${card.id}\`)`,
      `- 目标步骤：\`${step.id}\`（自由度：${stepXray?.label || stepXray?.freedom || 'locked'}）`
    ];
    if (userGoal) lines.push(`- 作者目标：${userGoal}`);
    if (stepXray?.source) {
      lines.push(`- 源码位置：\`${stepXray.source.abs_path}\`（L${stepXray.source.start_line}-L${stepXray.source.end_line}，函数 \`${stepXray.source.symbol}\`）`);
    }
    if (stepXray?.vibe_guidance) lines.push(`- 边界红线：${stepXray.vibe_guidance}`);
    if (Array.isArray(linkedSlots) && linkedSlots.length) {
      lines.push(`- 关联有界插槽：${linkedSlots.map((s) => `${s.id} (${s.dir || s.file})`).join('、')}`);
      lines.push('- 建议操作：通过 CartridgeFlow Author MCP 依次调用 cf_slot_read → cf_slot_upsert → cf_validate_and_export(export=true)。');
    } else {
      lines.push(`- 建议操作：通过 CartridgeFlow Author MCP 调用 cf_step_xray("${step.id}") 确认契约后，再用 cf_draft_update 与 cf_validate_and_export 校验。`);
    }
    return lines.join('\n');
  }

  function initBranchStore(draftState, actor = '初始底稿', timeStr = '') {
    const snap = clone(draftState);
    return {
      activeBranchId: 'main',
      activeCommitId: 'v1',
      branches: [
        {
          id: 'main',
          name: 'main',
          isMain: true,
          createdBy: actor,
          createdAt: timeStr || '初始',
          commits: [
            {
              id: 'v1',
              time: timeStr || '初始',
              actor,
              actorKind: 'base',
              title: `加载卡带底稿：${draftState.card?.title || draftState.card?.id || ''}`,
              changes: [`${(draftState.card?.steps || []).length} 个步骤 · ${(draftState.view_inputs || []).length} 个参数`],
              snapshot: snap
            }
          ]
        }
      ]
    };
  }

  function recordBranchCommit(store, draftState, { actor, actorKind, title, changes, forkBranchName, timeStr }) {
    let branch = store.branches.find((b) => b.id === store.activeBranchId) || store.branches[0];
    const prevBranchId = branch.id;
    const prevCommitId = store.activeCommitId;
    let forked = false;

    if (forkBranchName) {
      const newId = `br-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 5)}`;
      branch = {
        id: newId,
        name: forkBranchName,
        isMain: false,
        parentBranch: branch.name,
        parentCommitId: prevCommitId,
        createdBy: actor,
        createdAt: timeStr || '刚刚',
        commits: []
      };
      store.branches.push(branch);
      store.activeBranchId = newId;
      forked = true;
    }

    const nextVer = forked
      ? `${prevCommitId}-b${store.branches.length - 1}`
      : `v${branch.commits.length + 1}`;
    branch.commits.unshift({
      id: nextVer,
      time: timeStr || '刚刚',
      actor,
      actorKind,
      title,
      changes: Array.isArray(changes) ? changes : [],
      snapshot: clone(draftState)
    });
    store.activeCommitId = nextVer;
    return { branch, commitId: nextVer, prevBranchId, prevCommitId, forked };
  }

  function slugifyPresetId(raw) {
    const base = String(raw || '')
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 36);
    if (base && /^[a-z0-9]/.test(base)) return base;
    return `preset-${Date.now().toString(36).slice(-5)}`;
  }

  function normalizePresetsDoc(rawDoc, card, viewInputs) {
    const cardId = card?.id || '';
    const defaultInputs = {};
    for (const inp of viewInputs || []) {
      defaultInputs[inp.key] = String(inp.default ?? '');
    }
    if (rawDoc && Array.isArray(rawDoc.presets) && rawDoc.presets.length) {
      const cloned = clone(rawDoc);
      cloned.presets = cloned.presets.map((p, idx) => ({
        id: p.id || `preset-${idx + 1}`,
        name: p.name || p.id || `预设 ${idx + 1}`,
        purpose: p.purpose || '',
        badge: p.badge || '',
        inputs: { ...defaultInputs, ...(p.inputs && typeof p.inputs === 'object' ? p.inputs : {}) },
        stop_after: p.stop_after || null,
        steps: p.steps && typeof p.steps === 'object' ? p.steps : {},
        execution: p.execution && typeof p.execution === 'object' ? p.execution : {}
      }));
      if (!cloned.presets.some((p) => p.id === cloned.default_preset_id)) {
        cloned.default_preset_id = cloned.presets[0].id;
      }
      return cloned;
    }
    return {
      schema: 'relay.presets/1',
      card_id: cardId,
      default_preset_id: 'default',
      synthesized: true,
      presets: [
        {
          id: 'default',
          name: '默认全链',
          purpose: '按卡带默认参数与全链步骤执行',
          badge: '全链路默认',
          inputs: defaultInputs,
          stop_after: null,
          steps: {},
          execution: {}
        }
      ]
    };
  }

  /**
   * 0ms 本地预演编译策略预设：计算画布跳步虚线、旁路弧线、停顿口与每步有效策略摘要。
   */
  function compilePresetPlanLocal(card, xray, preset) {
    const steps = card?.steps || [];
    const orderedIds = steps.map((s) => s.id);
    const xraySteps = xray?.steps || {};
    const depsMap = new Map();
    const revMap = new Map();
    for (const s of steps) {
      const deps = [];
      for (const v of Object.values(s.args || {})) {
        if (v && Object.hasOwn(v, 'step') && !deps.includes(v.step)) {
          deps.push(v.step);
          if (!revMap.has(v.step)) revMap.set(v.step, []);
          revMap.get(v.step).push(s.id);
        }
      }
      depsMap.set(s.id, deps);
    }

    const pSteps = preset?.steps && typeof preset.steps === 'object' ? preset.steps : {};
    const stopAfter = preset?.stop_after && orderedIds.includes(preset.stop_after) ? preset.stop_after : null;
    const stopIdx = stopAfter ? orderedIds.indexOf(stopAfter) : -1;
    const skippedMap = {};

    if (stopIdx >= 0) {
      for (let i = stopIdx + 1; i < orderedIds.length; i += 1) {
        skippedMap[orderedIds[i]] = 'stop_after';
      }
    }
    for (const sid of orderedIds) {
      if (skippedMap[sid]) continue;
      if (pSteps[sid]?.enabled === false) {
        skippedMap[sid] = 'bypass';
      }
    }

    const activeSteps = [];
    const skippedSteps = [];
    const bypassEdges = [];
    const stepMap = {};
    let gatesEnabledCount = 0;
    let strategyChanges = 0;

    for (const sid of orderedIds) {
      const cfg = pSteps[sid] || {};
      const skipReason = skippedMap[sid] || null;
      const action = skipReason ? 'skipped_by_preset' : 'execute';
      if (skipReason) skippedSteps.push(sid);
      else activeSteps.push(sid);

      if (skipReason === 'bypass') {
        const parents = depsMap.get(sid) || [];
        const children = (revMap.get(sid) || []).filter((c) => !skippedMap[c]);
        for (const p of parents) {
          for (const ch of children) bypassEdges.push({ from: p, to: ch, via_skipped: sid });
        }
      }

      const flow = xraySteps[sid]?.internal_flow || {};
      const modeId = cfg.mode || null;
      const modeDef = (flow.modes || []).find((m) => m.id === modeId) || null;
      const disabledSubsteps = Array.isArray(cfg.disabled_substeps) ? [...cfg.disabled_substeps] : [];
      const guidance = typeof cfg.guidance === 'string' ? cfg.guidance : '';
      const rules = cfg.rules && typeof cfg.rules === 'object' ? cfg.rules : {};
      const params = cfg.params && typeof cfg.params === 'object' ? cfg.params : {};
      const gateEnabled = cfg.gate?.enabled === true && !skipReason;

      if (modeId) strategyChanges += 1;
      if (disabledSubsteps.length) strategyChanges += disabledSubsteps.length;
      if (guidance.trim()) strategyChanges += 1;
      if (Object.keys(rules).length) strategyChanges += 1;
      if (Object.keys(params).length) strategyChanges += 1;
      if (gateEnabled) gatesEnabledCount += 1;

      stepMap[sid] = {
        step_id: sid,
        action,
        skip_reason: skipReason,
        is_stop_after: stopAfter === sid,
        mode: modeId,
        mode_label: modeDef?.label || modeId || null,
        mode_summary: modeDef?.summary || '',
        disabled_substeps: disabledSubsteps,
        guidance,
        rules,
        params,
        gate: cfg.gate || null,
        bypassable: Boolean(flow.bypassable),
        stop_after_allowed: flow.stop_after_allowed !== false
      };
    }

    const summaryParts = [];
    if (skippedSteps.length) summaryParts.push(`跳 ${skippedSteps.length} 步`);
    if (gatesEnabledCount) summaryParts.push(`${gatesEnabledCount} 停顿`);
    if (strategyChanges) summaryParts.push(`${strategyChanges} 项特调`);

    return {
      preset_id: preset?.id || 'default',
      preset_name: preset?.name || '默认全链',
      stop_after: stopAfter,
      last_active_step: activeSteps[activeSteps.length - 1] || orderedIds[orderedIds.length - 1] || null,
      active_steps: activeSteps,
      skipped_steps: skippedSteps,
      skipped_map: skippedMap,
      bypass_edges: bypassEdges,
      gates_enabled_count: gatesEnabledCount,
      strategy_changes: strategyChanges,
      summary_text: summaryParts.join(' · '),
      steps: stepMap
    };
  }

  function applyPresetToDraft(draftState, preset, xray) {
    if (!draftState || !preset) return;
    const pInputs = preset.inputs && typeof preset.inputs === 'object' ? preset.inputs : {};
    for (const inp of draftState.view_inputs || []) {
      if (Object.hasOwn(pInputs, inp.key) && pInputs[inp.key] !== undefined && pInputs[inp.key] !== null) {
        inp.default = String(pInputs[inp.key]);
      }
    }
    const baseGates = buildDefaultGatesForCard(draftState.card, xray);
    const pSteps = preset.steps && typeof preset.steps === 'object' ? preset.steps : {};
    for (const [sid, g] of Object.entries(baseGates)) {
      const pg = pSteps[sid]?.gate;
      if (pg && typeof pg === 'object') {
        if (typeof pg.enabled === 'boolean') g.enabled = pg.enabled;
        if (typeof pg.label === 'string' && pg.label.trim()) g.label = pg.label.trim();
        if (typeof pg.timeoutPolicy === 'string' && pg.timeoutPolicy.trim()) g.timeoutPolicy = pg.timeoutPolicy.trim();
        if (typeof pg.timeout_policy === 'string' && pg.timeout_policy.trim()) g.timeoutPolicy = pg.timeout_policy.trim();
      } else {
        g.enabled = false;
      }
    }
    draftState.gates = baseGates;
  }

  const exportsObj = {
    PROVIDER_PRESETS,
    defaultSettings,
    buildDefaultGatesForCard,
    mapOptionsToSteps,
    buildStepMeta,
    createDraftFromInspect,
    syncFinalOutputToLastStep,
    renameStep,
    changeStepDependency,
    addDownstreamStep,
    deleteStep,
    buildDraftPayload,
    buildAiTweakBrief,
    initBranchStore,
    recordBranchCommit,
    slugifyPresetId,
    normalizePresetsDoc,
    compilePresetPlanLocal,
    applyPresetToDraft
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorShellImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
