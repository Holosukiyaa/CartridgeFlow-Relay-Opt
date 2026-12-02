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
    const viewInputs = catalogInputs.length
      ? catalogInputs.map((inp) => ({
          key: inp.key,
          label: inp.label || inp.key,
          default: inp.default ?? '',
          choices: Array.isArray(inp.choices) ? [...inp.choices] : [],
          max_chars: inp.max_chars || 64,
          public: true
        }))
      : Object.entries(cardInputs).map(([key, spec]) => ({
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
    recordBranchCommit
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorShellImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
