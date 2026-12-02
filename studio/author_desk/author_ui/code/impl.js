/* C3b 设计台前端总装 · 纯状态、草稿、风格配方、干预口与版本分支模型（无 DOM、无 IPC、无跨房引用） */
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

  function defaultStylePresets() {
    return [
      {
        id: '活人锐评',
        name: '活人锐评',
        tagline: '真实报道 + 一针见血大白话',
        persona: '一线科技博主，懂工程但不掉书袋，说话有温度、有立场，像下班后跟朋友聊今天最值得看的事。',
        structure: '① 5 秒反常识开场钩子 → ② 用具体数字讲清事实（不虚构）→ ③ 每条补一句“这事跟你有什么关系”的活人锐评。',
        rules: '禁用「值得注意的是 / 综上所述 / 赋能抓手」等官话；单句不超过 22 字，方便配音换气；数字与出处忠于上游信源。',
        sharpness: 4,
        colloquial: 5,
        sampleHook: '兄弟们，今天 AI 圈又出硬货了！响应压到 280 毫秒还不算狠，真正决定明年工具好不好用的是第二条——',
        promptTemplate: '你是「活人锐评」口播编剧。按“钩子→硬事实→一句大白话锐评”写 55 秒短视频分镜 JSON；保留上游原文数字，禁止公文套话，口语化拉满。'
      },
      {
        id: '克制专业',
        name: '克制专业',
        tagline: '冷静克制，重信号轻情绪',
        persona: '资深科技产业研究员，语调平实克制，只用事实和趋势说话，不煽动焦虑。',
        structure: '① 一句话点明今日核心脉络 → ② 按重要性依次拆解 3 条进展与行业含义 → ③ 冷静收尾给出后续观察指标。',
        rules: '禁用感叹号堆砌与网络热梗；每个判断必须对应上游信源；优先使用“信号 / 拐点 / 边界”等精准词汇。',
        sharpness: 2,
        colloquial: 2,
        sampleHook: '各位好，今天用一分钟梳理 AI 工程化最值得留意的三个信号：低延迟工具协议、桌面端权限隔离与长程任务存证。',
        promptTemplate: '你是冷静克制的科技产业分析师。以客观中立口吻生成 55 秒播报分镜 JSON：先提炼主线，再逐条给出事实与影响，严禁夸张标题党。'
      },
      {
        id: '极速快报',
        name: '极速快报',
        tagline: '30 秒高密速览，零废话',
        persona: '高节奏演播厅主播，语速利落，每 8 秒切换一条重磅动态，绝不铺垫寒暄。',
        structure: '① 直接报数开场（“今日 3 条硬核快讯”）→ ② 每条严格控制在 2 句话：发生了什么 + 核心数据 → ③ 干脆收尾。',
        rules: '开场禁止自我介绍与废话；每条不超过 35 字；必须前置主语与核心数字。',
        sharpness: 3,
        colloquial: 3,
        sampleHook: '30 秒刷完今日 AI 头条！第一条，实时工具延迟砍到 280 毫秒；第二条，桌面沙箱隔离成标配——',
        promptTemplate: '你是高密度快报主播。跳过一切寒暄，用最短句式把上游资讯压缩进紧凑分镜 JSON，每条必须前置关键数字与结论。'
      },
      {
        id: '毒舌吐槽',
        name: '毒舌吐槽',
        tagline: '反套路拆台，戳破营销泡沫',
        persona: '看透科技圈 PPT 套路的毒舌老炮，爱讲大实话、擅长类比吐槽，但对真正好用的工程突破从不吝啬夸奖。',
        structure: '① 先吐槽一个行业常见痛点引出话题 → ② 对比“厂商吹的 vs 实际能用的”→ ③ 给出毒辣但靠谱的结论。',
        rules: '吐槽必须建立在真实技术事实之上，不做人身攻击；每段留一个反差包袱；结尾落回实用价值。',
        sharpness: 5,
        colloquial: 5,
        sampleHook: '又来画大饼？别急，今天这三条里还真有俩不是 PPT——把 AI 自由度关进契约笼子这招，算他们想明白了！',
        promptTemplate: '你是反套路科技吐槽博主。结合上游事实写出有梗、有反差感的 55 秒分镜 JSON：先拆行业痛点，再讲真实亮点，犀利但不造谣。'
      }
    ];
  }

  function defaultSettings() {
    return {
      provider: 'relay_openai',
      protocol: 'openai_chat',
      baseUrl: '',
      apiKey: '',
      showApiKey: false,
      model: 'gpt-4.1',
      httpProxy: '',
      timeoutSec: 45,
      retries: 2,
      temperature: 0.35,
      customHeaders: '{\n  "X-Client-Name": "CartridgeFlow-DesignDesk"\n}',
      pingState: { ok: false, text: '尚未配置中转站，当前使用本机内置智能管家规则' },
      mcpAutoSnapshot: true,
      theme: 'warm',
      fontFamily: 'system',
      fontSize: '13px',
      showCanvasGrid: true,
      autoBranchOnAi: true,
      maxTestHistory: 10,
      stepTimeoutSec: 30
    };
  }

  function buildDefaultGatesForCard(card, xray) {
    const gates = {};
    const steps = card?.steps || [];
    const xraySteps = xray?.steps || {};
    steps.forEach((step, idx) => {
      const freedom = xraySteps[step.id]?.freedom || 'locked';
      const idLower = step.id.toLowerCase();
      if (idLower.includes('fetch') || idLower.includes('rss')) {
        gates[step.id] = {
          enabled: true,
          label: '选稿确认口',
          timeoutPolicy: '10 分钟无操作自动按规则继续',
          perms: [
            { key: 'select', label: '允许使用者勾选/剔除今日候选条目', desc: '抓完后暂停展示候选列表，让使用者拍板今天聊哪几条。', on: true },
            { key: 'inject_input', label: '允许使用者临时塞入 1 条指定链接', desc: '临时看到好文章可塞进来一起写进今天日报。', on: true },
            { key: 'edit_feeds', label: '允许使用者在运行期改 RSS 订阅源', desc: '关闭则锁死作者配好的信源，保证卡带口味稳定。', on: false }
          ]
        };
      } else if (freedom === 'vibe' || idLower.includes('script') || idLower.includes('write')) {
        gates[step.id] = {
          enabled: true,
          label: '改稿确认口',
          timeoutPolicy: '一直等待使用者确认后再继续',
          perms: [
            { key: 'edit_output', label: '允许使用者在继续前直接微调 AI 产出文本', desc: '避免个别句子不合心意导致白白消耗下游渲染时间。', on: true },
            { key: 'regen_tone', label: '允许使用者在预设风格白名单内切换重写一次', desc: '严格限定在作者设定的风格配方内重生成。', on: true }
          ]
        };
      } else if (idLower.includes('render') || idLower.includes('video')) {
        gates[step.id] = {
          enabled: false,
          label: '封面确认口',
          timeoutPolicy: '直接输出成片',
          perms: [
            { key: 'approve', label: '渲染完整视频前先出首帧封面给使用者确认', desc: '确认皮肤配色与标题排版无误后再跑完整合成。', on: true }
          ]
        };
      } else {
        gates[step.id] = {
          enabled: false,
          label: idx === steps.length - 1 ? '出单复核口' : '人工确认口',
          timeoutPolicy: '自动流转（不停顿）',
          perms: [
            { key: 'approve', label: '允许使用者确认放行或驳回本步结果', desc: '命中风险或需要人工拍板时暂停放行。', on: true },
            { key: 'edit_output', label: '允许使用者补充备注或微调产出字段', desc: '不改变底层公式与卡带契约。', on: false }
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
    // 未显式匹配到步骤 args 的公开输入挂到第一步
    if (steps.length) {
      for (const inp of viewInputs || []) {
        if (!assigned.has(inp.key)) map.get(steps[0].id).push(inp);
      }
    }
    return map;
  }

  function humanStepMeta(card, xray, scriptTone, stylePresets) {
    const out = {};
    const xraySteps = xray?.steps || {};
    const titleDict = {
      fetch_rss: ['抓取今日资讯', '▶ 试抓一下'],
      search_trends: ['联网查热点', '▶ 试搜一下'],
      write_script: ['AI 写口播稿', '▶ 试写一段'],
      render_video: ['渲染视频', '▶ 试出封面预览'],
      estimate: ['自动算印刷报价', '▶ 试算一单']
    };
    const activeStyle = (stylePresets || []).find((p) => p.id === scriptTone) || (stylePresets || [])[0];
    for (const step of card?.steps || []) {
      const xr = xraySteps[step.id] || {};
      const freedom = xr.freedom || 'locked';
      const pair = titleDict[step.id];
      const ftext = freedom === 'slot'
        ? ((xr.slot_ids || []).some((id) => id.includes('template') || id.includes('skin')) ? '可换皮肤' : '可换清单')
        : freedom === 'vibe' ? 'AI 现场发挥' : '固定步骤';
      out[step.id] = {
        title: pair ? pair[0] : (xr.label || step.id),
        testBtn: pair ? pair[1] : '▶ 试跑这一步',
        freedom,
        ftext,
        summary: xr.summary || `调用工具 ${step.tool} 执行本步逻辑。`,
        inlineTag: freedom === 'vibe' && activeStyle
          ? { label: '风格配方', value: `${activeStyle.name} · 犀利${activeStyle.sharpness}/5`, badge: '透明可改' }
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
      gates: buildDefaultGatesForCard(cardClone, xray),
      fetchRules: {
        boostWords: ['Agent', '开源'],
        blockWords: ['融资通稿'],
        fallback: '放宽至 48h 补足条数'
      },
      scriptTone: '活人锐评',
      stylePresets: defaultStylePresets()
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
      lines.push('- 建议操作：直接通过 CartridgeFlow Author MCP 依次调用 cf_slot_read → cf_slot_upsert → cf_validate_and_export(export=true)。');
    } else {
      lines.push(`- 建议操作：通过 CartridgeFlow Author MCP 调用 cf_step_xray("${step.id}") 确认契约后，再用 cf_draft_update 与 cf_validate_and_export 校验。`);
    }
    return lines.join('\n');
  }

  // ===== Figma 风格版本分支纯函数（基于完整 draftState 深拷贝快照） =====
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
    defaultStylePresets,
    defaultSettings,
    buildDefaultGatesForCard,
    mapOptionsToSteps,
    humanStepMeta,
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
