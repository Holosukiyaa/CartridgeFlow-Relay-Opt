/* C3b 设计台前端总装 · 纯状态与草稿模型（无 DOM、无 IPC、无跨房引用，可直接单测） */
(function (global) {
  'use strict';

  function createDraftFromInspect(loadedInspect, catalogCard) {
    const cardClone = JSON.parse(JSON.stringify(loadedInspect.card));
    const viewInputs = (catalogCard?.inputs || []).map((inp) => ({
      key: inp.key,
      label: inp.label,
      default: inp.default,
      choices: Array.isArray(inp.choices) ? [...inp.choices] : [],
      max_chars: inp.max_chars || 64,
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
      export_name: `${cardClone.id}-custom`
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
    syncFinalOutputToLastStep(draftState);
    return true;
  }

  function buildDraftPayload(draftState, { title, exportName, stewardNote }) {
    draftState.card.title = (title || '').trim();
    draftState.export_name = (exportName || '').trim();
    draftState.steward_note = (stewardNote || '').trim() || null;
    syncFinalOutputToLastStep(draftState);
    return {
      card: draftState.card,
      view_inputs: draftState.view_inputs,
      view_outputs: draftState.view_outputs,
      steward_note: draftState.steward_note,
      export_name: draftState.export_name || null
    };
  }

  function buildAiTweakBrief(card, step, stepXray, linkedSlots, userGoal) {
    const lines = [
      `# CartridgeFlow 节点微调指引`,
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
      lines.push(`- 建议操作：直接通过 CartridgeFlow Author MCP 依次调用 cf_slot_read → cf_slot_upsert → cf_validate_and_export(export=true)。`);
    } else {
      lines.push(`- 建议操作：通过 CartridgeFlow Author MCP 调用 cf_step_xray("${step.id}") 确认契约后，再用 cf_draft_update 与 cf_validate_and_export 校验。`);
    }
    return lines.join('\n');
  }

  const exportsObj = {
    createDraftFromInspect,
    syncFinalOutputToLastStep,
    renameStep,
    changeStepDependency,
    addDownstreamStep,
    deleteStep,
    buildDraftPayload,
    buildAiTweakBrief
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorShellImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
