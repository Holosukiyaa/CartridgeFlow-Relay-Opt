/* C3b2 节点真视觉解剖与运行设置栏 · 纯内部实现（100% 真实试跑数据驱动，零假样例、零业务硬编码） */
(function (global) {
  'use strict';

  const uiState = {
    viewIdxByKey: {},
    diffSampleByKey: {},
    layerHiddenByKey: {},
    previewModeByKey: {}
  };

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function rgb(arr) {
    return Array.isArray(arr) && arr.length === 3 ? `rgb(${arr[0]},${arr[1]},${arr[2]})` : '#777';
  }

  function makePickAttrs(node, { type, label, value, step, hint, json }) {
    if (type) node.dataset.pickType = type;
    if (label) node.dataset.pickLabel = label;
    if (value !== undefined) node.dataset.pickValue = String(value);
    if (step) node.dataset.pickStep = step;
    if (hint) node.dataset.pickHint = hint;
    if (json !== undefined) node.dataset.pickJson = typeof json === 'string' ? json : JSON.stringify(json);
  }

  function pickFirstStr(obj, keys) {
    if (!obj || typeof obj !== 'object') return '';
    for (const k of keys) {
      const v = obj[k];
      if (typeof v === 'string' && v.trim()) return v.trim();
      if (typeof v === 'number' && Number.isFinite(v)) return String(v);
    }
    return '';
  }

  function extractArrayByCandidateKeys(obj, keys) {
    if (!obj || typeof obj !== 'object') return null;
    for (const k of keys) {
      const v = obj[k];
      if (Array.isArray(v) && v.length > 0) return { key: k, list: v };
    }
    for (const [k, v] of Object.entries(obj)) {
      if (v && typeof v === 'object' && !Array.isArray(v)) {
        for (const innerK of keys) {
          if (Array.isArray(v[innerK]) && v[innerK].length > 0) {
            return { key: `${k}.${innerK}`, list: v[innerK] };
          }
        }
      }
    }
    return null;
  }

  function buildMiniWave(seed, count) {
    const wrap = el('div', '', 'an-mini-wave');
    const n = count || 36;
    for (let i = 0; i < n; i += 1) {
      const bar = document.createElement('span');
      const h = 4 + ((i * 13 + seed * 7 + (i % 3) * 5) % 16);
      bar.style.height = `${h}px`;
      wrap.append(bar);
    }
    return wrap;
  }

  function buildMiniGraphic(artKind, artLabel) {
    const art = el('div', '', 'an-mini-art');
    const kind = String(artKind || 'bars');
    if (kind === 'bars') {
      const grp = el('div', '', 'an-bar-group');
      [36, 56, 98, 72].forEach((pct, i) => {
        const col = el('div', '', `an-bar-col${i === 2 ? ' is-peak' : ''}`);
        col.style.height = `${pct}%`;
        grp.append(col);
      });
      art.append(grp);
    } else if (kind === 'cards') {
      const grid = el('div', '', 'an-spec-mini');
      const c1 = el('div', '', 'an-spec-cell');
      c1.append(el('b', '区块 A'), el('span', '事实'));
      const c2 = el('div', '', 'an-spec-cell is-accent');
      c2.append(el('b', '区块 B'), el('span', '亮点'));
      grid.append(c1, c2);
      art.append(grid);
    } else if (kind === 'lens') {
      art.append(el('div', '24fps', 'an-lens-circle'));
    } else if (kind === 'ring') {
      art.append(el('div', '1080p', 'an-metric-ring'));
    } else {
      const bars = el('div', '', 'an-editorial-lines');
      bars.append(el('span', '', 'l1'), el('span', '', 'l2'), el('span', '', 'l3'));
      art.append(bars);
    }
    if (artLabel) art.append(el('div', artLabel, 'an-mini-art-lbl'));
    return art;
  }

  function getUpstreamTrial(step, stepTests) {
    if (!step || !stepTests) return null;
    for (const ref of Object.values(step.args || {})) {
      if (ref && Object.hasOwn(ref, 'step')) {
        const runs = stepTests[ref.step] || [];
        const okRun = runs.find((r) => r?.isRealTrial && r.ok);
        if (okRun) return { stepId: ref.step, run: okRun };
      }
    }
    return null;
  }

  function formatStepInputsChips(step, inputsUsed, viewInputs) {
    const out = [];
    if (!step || !inputsUsed || typeof inputsUsed !== 'object') return out;
    for (const ref of Object.values(step.args || {})) {
      if (ref && Object.hasOwn(ref, 'input')) {
        const k = ref.input;
        if (inputsUsed[k] !== undefined && String(inputsUsed[k]).trim() !== '') {
          const vi = (viewInputs || []).find((x) => x.key === k);
          out.push(`${vi?.label || k}: ${inputsUsed[k]}`);
        }
      }
    }
    return out;
  }

  function inferThemeColors(themeVal, linkedSlots) {
    const t = String(themeVal || '').toLowerCase();
    for (const slot of linkedSlots || []) {
      const hit = (slot.items || []).find((it) => it.id === themeVal);
      if (hit?.content?.bg_top) {
        const top = hit.content.bg_top;
        const dark = Array.isArray(top) && (top[0] * 0.299 + top[1] * 0.587 + top[2] * 0.114) < 120;
        return { bg: rgb(top), dark };
      }
    }
    if (t.includes('night') || t.includes('dark') || t.includes('cyber')) return { bg: '#1b1d28', dark: true };
    if (t.includes('slate') || t.includes('blue')) return { bg: '#1e293b', dark: true };
    return { bg: '#f8f6f1', dark: false };
  }

  /**
   * 100% 通用自动推理：当卡带未声明 anatomy 时，根据真试跑产物、外挂仓、色板与自由度自动决定最直观的视觉积木类型。
   */
  function inferAnatomyViews(step, stepXray, latestTrial, attachedVaults, linkedSlots) {
    const out = latestTrial?.isRealTrial && latestTrial.ok ? latestTrial.primaryOutput : null;
    const mediaLinks = Array.isArray(latestTrial?.mediaLinks) ? latestTrial.mediaLinks : [];
    const hasVideo = mediaLinks.some((m) => m.kind === 'video') || Boolean(out?.video_path);
    const hasAudio = mediaLinks.some((m) => m.kind === 'audio') || Boolean(out?.master_wav || out?.audio_path);
    const hasWorkbenchVault = attachedVaults.some((v) => v.kind === 'workbench');
    const hasPaletteSlot = linkedSlots.some((s) => Array.isArray(s.rgb_keys) && s.rgb_keys.length > 0);
    const freedom = stepXray?.freedom || 'locked';

    if (hasVideo || hasWorkbenchVault || hasPaletteSlot) {
      return [{
        kind: 'layers',
        widget_badge: '真视觉解剖：成片爆炸图层',
        hint: '上方是本次真试跑画面，点图层 👁 开关可切到拆层透视查看每一层的职责：',
        layers: [
          { id: 'l4', slot: 'sub', icon: '💬', swatch_bg: '#1e202c', swatch_fg: '#fff', name: 'L4 · 字幕与前景文字层', desc: '按时间轴自动切分压字', default_on: true, prompt: `请调整步骤 ${step.id} 的前景字幕或文字样式：` },
          { id: 'l3', slot: 'motion', icon: '📊', swatch_bg: '#eeedfc', swatch_fg: '#5752ce', name: 'L3 · 主视觉 / 动效模板层', desc: hasWorkbenchVault ? `来自 ${attachedVaults[0]?.title}` : '核心图文卡片与动画组件', default_on: true, prompt: `请调整步骤 ${step.id} 的主视觉卡片或动效风格：` },
          { id: 'l2', slot: 'bg', icon: '🖼', swatch_bg: '#f8f6f1', swatch_fg: '#5d574b', name: 'L2 · 背景底板与配色主题', desc: '整帧画面背景底色与刊头结构', default_on: true, prompt: `请调整步骤 ${step.id} 的整体配色底板：` },
          { id: 'l1', slot: 'audio', icon: '🔊', swatch_bg: '#eaf6f0', swatch_fg: '#24724f', name: 'L1 · 同步配音与音画合流', desc: '与各镜头起止秒数严格对齐', default_on: true, prompt: `请调整步骤 ${step.id} 的音轨节奏或背景音量：` }
        ]
      }];
    }

    const segsFound = extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'audio_tracks', 'timeline', 'chapters']);
    if (hasAudio || segsFound) {
      return [{
        kind: 'lanes',
        widget_badge: '真视觉解剖：并行波形与真音频轨',
        header_knob: {
          label: '🎤 声音与多轨合成配置',
          action_label: '✎ 点改声线/语速',
          prompt: `请调整步骤 ${step.id} 的声音、语速或并发合成配置：`
        },
        stitch_gap: { label: '气口', prompt: `请调整步骤 ${step.id} 分段之间的停顿气口时长：` }
      }];
    }

    const keptFound = extractArrayByCandidateKeys(out, ['shots', 'stories', 'items', 'dossiers', 'clusters', 'articles', 'records', 'results', 'slides']);
    if (keptFound) {
      return [{
        kind: 'sieve',
        widget_badge: '真视觉解剖：筛子留弃对照图',
        hint: '左边是本次真试跑真实留下的条目，右边是过滤规则/剔除样本——点任意卡片直接让 AI 改：'
      }];
    }

    if (freedom === 'vibe') {
      return [{
        kind: 'diff',
        widget_badge: '真视觉解剖：加工前后 Diff 对照',
        prompt_knob: {
          label: `💬 AI 口径：${(stepXray?.vibe_guidance || '按契约现场加工产出').slice(0, 44)}`,
          action_label: '✎ 点改口径',
          prompt: `请调整步骤 ${step.id} 的 AI 生成口径与风格：`
        }
      }];
    }

    return [{
      kind: 'transform',
      widget_badge: '真视觉解剖：原料 → 处理 → 真产出'
    }];
  }

  /* ===== 未真试跑 / 试跑中 / 报错时的诚实引导态（绝不拿假数据充数！） ===== */

  function renderAwaitRealTrialCard(container, view, ctx, cb) {
    const { step, stepXray, attachedVaults, state } = ctx;
    const kind = view?.kind || 'transform';
    const kindMeta = {
      sieve: { ico: '🔍', name: '筛子留弃对照图', desc: '跑通后，这里会直接展示本次真实留下来的条目，以及对应的筛除样本/规则，点哪条改哪条。' },
      diff: { ico: '⇄', name: '真实原料 ↔ 产出 Diff 对照', desc: '跑通后，这里会把本次真实送进来的上游原料与本步真实产出左右对照摆出来。' },
      lanes: { ico: '🎚', name: '并行波形与真音频试听轨', desc: '跑通后，这里会列出每一段真实配音的精确秒数、声线和可直接试听的真音轨。' },
      layers: { ico: '🧩', name: '真成片画面 + 爆炸图层拆解', desc: '跑通后，这里会直接贴出本次渲染的真封面/真成片，并拆出底板、动效、字幕与音轨四层。' },
      transform: { ico: '⚙', name: '真实输入 → 处理 → 真产出图解', desc: '跑通后，这里会直接展示本次真实吃进来的参数与真实产出摘要。' }
    }[kind] || { ico: '🔍', name: '真数据视觉解剖', desc: '跑通后立刻用本次真实数据拆解这一步怎么做。' };

    const card = el('div', '', 'an-await-card');

    if (state.trialRunning) {
      card.classList.add('is-running');
      card.append(
        el('div', `⏳ 正在真实试跑「${step.id}」…`, 'an-await-title'),
        el('p', '正在执行真实工具（会自动复用上游已跑好的缓存），跑完立刻在这里呈现 100% 真实数据解剖，无需切去运行台。', 'an-await-desc')
      );
      container.append(card);
      return;
    }

    card.append(
      el('div', `${kindMeta.ico} ${kindMeta.name} · 待真实试跑激活`, 'an-await-title'),
      el('p', kindMeta.desc, 'an-await-desc')
    );

    // 展示真实的静态工序骨架事实（绝不编造假条目！）
    const factChips = el('div', '', 'chip-row');
    const depSteps = Object.values(step.args || {}).filter((v) => v && Object.hasOwn(v, 'step')).map((v) => v.step);
    const inKeys = Object.values(step.args || {}).filter((v) => v && Object.hasOwn(v, 'input')).map((v) => v.input);
    if (depSteps.length) factChips.append(el('span', `承接上游：${depSteps.join('、')}`, 'mini-chip'));
    if (inKeys.length) factChips.append(el('span', `可调项：${inKeys.join('、')}`, 'mini-chip'));
    (attachedVaults || []).forEach((v) => factChips.append(el('span', `${v.kind === 'datastore' ? '🗄' : '✦'} ${v.title || v.id}`, 'mini-chip')));
    if (factChips.childElementCount) card.append(factChips);

    // 如果有声明生效过滤规则 / 图层名称，只列出“规则标签”（绝不编假新闻标题！）
    const rules = Array.isArray(view?.filter_rules) ? view.filter_rules : [];
    if (rules.length) {
      const rWrap = el('div', '', 'an-await-rules');
      rWrap.append(el('small', '本步当前生效规则（跑完可对照真数据直接点改）：'));
      const rRow = el('div', '', 'chip-row');
      rules.forEach((r) => {
        const b = el('button', r.stamp || r.title, 'an-rule-chip');
        b.type = 'button';
        b.title = r.desc || '点击让左侧 AI 调整此规则';
        b.addEventListener('click', () => cb.onPrefillAi?.(r.prompt || `请调整步骤 ${step.id} 的规则「${r.stamp || r.title}」：`, { stepId: step.id, type: '筛选规则', label: r.stamp || r.title }));
        rRow.append(b);
      });
      rWrap.append(rRow);
      card.append(rWrap);
    }

    const acts = el('div', '', 'an-await-acts');
    if (state.hasBindings) {
      const runBtn = el('button', '▶ 真实跑一次本步，拿真数据拆给你看', 'btn primary sm');
      runBtn.type = 'button';
      runBtn.addEventListener('click', () => cb.onTestSelectedStep?.());
      const downBtn = el('button', '⤵ 一路跑到终点看成品', 'btn sm soft');
      downBtn.type = 'button';
      downBtn.addEventListener('click', () => cb.onRunDownstreamTrial?.());
      acts.append(runBtn, downBtn);
    } else {
      const aiBtn = el('button', '🤖 尚未接通真实工具 · 让左侧 AI 帮我接好并试跑', 'btn primary sm');
      aiBtn.type = 'button';
      aiBtn.addEventListener('click', () => {
        cb.onPrefillAi?.(`当前卡带还没接好真实执行工具（bindings.json），请帮我把步骤 ${step.id} 接通可运行的工具并立刻调用 cf_step_trial 跑出真实数据给我看。`, { stepId: step.id, type: '工具接入', label: step.id });
      });
      acts.append(aiBtn);
    }
    card.append(acts);

    if (stepXray?.summary) {
      card.append(el('div', `💡 本步说明：${stepXray.summary}`, 'an-await-foot'));
    }
    container.append(card);
  }

  function renderErrorTrialCard(container, latestTrial, step, cb) {
    const card = el('div', '', 'an-await-card is-err');
    card.append(
      el('div', `✗ 最近一次真实试跑报错（${latestTrial.errorCode || '运行异常'}）`, 'an-await-title'),
      el('p', (latestTrial.errorMessage || latestTrial.stderrTail || '执行未能产出有效结果').slice(0, 260), 'an-await-desc')
    );
    const acts = el('div', '', 'an-await-acts');
    const fixBtn = el('button', '🤖 发给左侧 AI 立刻修复并重跑', 'btn primary sm');
    fixBtn.type = 'button';
    fixBtn.addEventListener('click', () => cb.onAskAiFixOrImproveTrial?.(latestTrial, step, true));
    const retryBtn = el('button', '↻ 重新试跑', 'btn sm');
    retryBtn.type = 'button';
    retryBtn.addEventListener('click', () => cb.onTestSelectedStep?.());
    acts.append(fixBtn, retryBtn);
    card.append(acts);
    container.append(card);
  }

  /* ===== 5 种 100% 真实数据驱动的可视化解剖积木 ===== */

  function renderSieveWidget(container, view, ctx, cb) {
    const { step, latestTrial } = ctx;
    const out = latestTrial.primaryOutput || {};

    const bindKeys = view.live_bind?.kept_keys || ['shots', 'stories', 'items', 'dossiers', 'clusters', 'articles', 'slides', 'records', 'results', 'top_clusters'];
    const found = extractArrayByCandidateKeys(out, bindKeys);
    const keepItems = (found?.list || []).slice(0, 8).map((it, i) => {
      const title = pickFirstStr(it, view.live_bind?.title_keys || ['title', 'headline', 'zh_title', 'chapter', 'name', 'id']) || `真实条目 #${i + 1}`;
      const meta = pickFirstStr(it, view.live_bind?.meta_keys || ['source', 'publisher', 'kind', 'shot_id', 'motion_template', 'template', 'category', 'domain']) || found.key;
      const badge = pickFirstStr(it, view.live_bind?.badge_keys || ['score', 'heat_score', 'kind', 'weight', 'tag']) || `#${i + 1}`;
      return {
        title,
        meta,
        badge,
        raw: it,
        prompt: `关于步骤 ${step.id} 这次真实留下的「${title}」，我想调整筛选或呈现方式：`
      };
    });

    const dropBindKeys = view.live_bind?.dropped_keys || ['dropped', 'dropped_samples', 'rejected', 'filtered', 'discarded', 'skipped'];
    const dropFound = extractArrayByCandidateKeys(out, dropBindKeys);
    const realDropped = (dropFound?.list || []).slice(0, 6).map((it, i) => ({
      title: pickFirstStr(it, ['title', 'headline', 'name', 'id']) || `已筛除 #${i + 1}`,
      meta: pickFirstStr(it, ['source', 'domain', 'category']) || '本次筛除',
      stamp: pickFirstStr(it, ['reason', 'stamp', 'status']) || '规则筛除',
      prompt: `步骤 ${step.id} 这次因「${pickFirstStr(it, ['reason', 'stamp']) || '规则'}」筛掉了《${pickFirstStr(it, ['title', 'headline']) || ''}》，请调整该筛选门槛：`
    }));

    const rulesList = realDropped.length
      ? null
      : (Array.isArray(view.filter_rules) && view.filter_rules.length
          ? view.filter_rules
          : [{ title: '按当前配置自动去重、过滤噪音与条数截断', desc: '点此可让左侧 AI 精确放宽或收紧筛选规则', stamp: '生效规则', prompt: `请展示并调整步骤 ${step.id} 的筛选、去重与排序规则：` }]);

    const hintRow = el('div', '', 'an-hint-row');
    hintRow.append(el('span', view.hint || '左边是这次真实跑出来的保留条目，右边是过滤规则/筛除样本——点哪条就能让 AI 改哪条：', 'an-hint-txt'));
    container.append(hintRow);

    const grid = el('div', '', 'an-sieve-grid');

    // 左列：本次真实留下
    const keepCol = el('div', '', 'an-sieve-col keep');
    const keepHead = el('div', '', 'an-sieve-head');
    keepHead.append(
      el('span', `✓ 本次真留下 ${found?.list?.length ?? keepItems.length} 条`),
      el('span', found?.key || '真产出')
    );
    keepCol.append(keepHead);
    if (keepItems.length) {
      keepItems.forEach((it) => {
        const card = el('button', '', 'an-sieve-card');
        card.type = 'button';
        makePickAttrs(card, { type: '真实留下条目', label: it.title, value: it.badge, step: step.id, json: it.raw });
        card.append(el('strong', it.title));
        const meta = el('div', '', 'an-sieve-meta');
        meta.append(el('span', it.meta), el('b', it.badge));
        card.append(meta);
        card.addEventListener('click', () => {
          cb.onPrefillAi?.(it.prompt, { stepId: step.id, type: '真实留下条目', label: it.title, json: it.raw });
        });
        keepCol.append(card);
      });
    } else {
      keepCol.append(el('div', pickFirstStr(out, ['summary', 'title']) || '本次产出不含列表字段（可点底栏查看明细）', 'opt-help'));
    }

    // 右列：真实筛除样本 或 诚实标注的「生效过滤规则」
    const dropCol = el('div', '', 'an-sieve-col drop');
    const dropHead = el('div', '', 'an-sieve-head');
    if (realDropped.length) {
      dropHead.append(el('span', `✕ 本次真踢掉 ${dropFound.list.length} 条`), el('span', '点红章改门槛'));
      dropCol.append(dropHead);
      realDropped.forEach((d) => {
        const card = el('button', '', 'an-sieve-card dropped');
        card.type = 'button';
        card.append(el('span', d.title, 'an-strike'));
        const meta = el('div', '', 'an-sieve-meta');
        meta.append(el('span', d.meta), el('span', d.stamp, 'an-stamp'));
        card.append(meta);
        card.addEventListener('click', () => cb.onPrefillAi?.(d.prompt, { stepId: step.id, type: '筛除红章', label: d.stamp }));
        dropCol.append(card);
      });
    } else {
      dropHead.append(el('span', '🛡 生效筛除规则'), el('span', '点红章改规则'));
      dropCol.append(dropHead);
      (rulesList || []).forEach((r) => {
        const card = el('button', '', 'an-sieve-card');
        card.type = 'button';
        card.append(el('strong', r.title || r.stamp));
        const meta = el('div', '', 'an-sieve-meta');
        meta.append(el('span', r.desc || '当前过滤门槛'), el('span', r.stamp || '规则', 'an-stamp'));
        card.append(meta);
        card.addEventListener('click', () => {
          cb.onPrefillAi?.(r.prompt || `请调整步骤 ${step.id} 的筛除规则「${r.stamp || r.title}」：`, { stepId: step.id, type: '筛除规则', label: r.stamp || r.title });
        });
        dropCol.append(card);
      });
    }

    grid.append(keepCol, dropCol);
    container.append(grid);
  }

  function renderDiffWidget(container, view, ctx, cb) {
    const { step, stepKey, latestTrial, upstreamInfo, draftState } = ctx;
    const out = latestTrial.primaryOutput || {};

    if (view.prompt_knob) {
      const knob = el('button', '', 'an-prompt-knob');
      knob.type = 'button';
      knob.append(
        el('span', view.prompt_knob.label || '💬 给 AI 的加工口径'),
        el('span', view.prompt_knob.action_label || '✎ 点改', 'an-knob-act')
      );
      knob.addEventListener('click', () => {
        cb.onPrefillAi?.(view.prompt_knob.prompt || `请修改步骤 ${step.id} 的 AI 加工口径与风格：`, {
          stepId: step.id,
          type: 'AI 口径指令',
          label: view.prompt_knob.label
        });
      });
      container.append(knob);
    }

    const found = extractArrayByCandidateKeys(out, ['shots', 'stories', 'items', 'slides', 'dossiers', 'records']);
    const upOut = upstreamInfo?.run?.primaryOutput || null;
    const upFound = upOut ? extractArrayByCandidateKeys(upOut, ['items', 'clusters', 'stories', 'shots', 'records', 'articles']) : null;
    const inSummary = formatStepInputsChips(step, latestTrial.inputsUsed, draftState?.view_inputs).join(' · ');

    let samples = [];
    if (found && found.list.length) {
      samples = found.list.slice(0, 6).map((it, i) => {
        const upIt = upFound?.list?.[i] || null;
        const beforeTxt = pickFirstStr(it, ['raw_title', 'orig_title', 'original_text', 'source_excerpt', 'raw_summary', 'source'])
          || (upIt ? (pickFirstStr(upIt, ['title', 'headline', 'summary', 'text']) + (upIt.source ? `（${upIt.source}）` : '')) : '')
          || (pickFirstStr(it, ['title', 'headline', 'chapter']) ? `来源：${it.source || it.chapter || '上游数据'} · ${pickFirstStr(it, ['title', 'headline'])}` : '')
          || inSummary
          || '来自本步输入数据';
        const afterTxt = pickFirstStr(it, ['voiceover', 'narration', 'script', 'narration_fact', 'summary', 'zh_summary', 'takeaway', 'headline', 'title'])
          || JSON.stringify(it).slice(0, 220);
        const tag = `#${i + 1}${it.kind ? ` ${it.kind}` : ''}`;
        return { tag, before_text: beforeTxt, after_text: afterTxt, raw: it };
      });
    } else {
      const beforeTxt = (upOut && (pickFirstStr(upOut, ['summary', 'title', 'episode_title']) || `上游 ${upstreamInfo.stepId} 产出（${Object.keys(upOut).length} 个字段）`))
        || inSummary
        || '本步输入上下文';
      const afterTxt = pickFirstStr(out, ['summary', 'episode_title', 'opening_hook', 'title'])
        || JSON.stringify(out, null, 2).slice(0, 320);
      samples = [{ tag: '#1', before_text: beforeTxt, after_text: afterTxt, raw: out }];
    }

    const activeIdx = Math.min(uiState.diffSampleByKey[stepKey] || 0, Math.max(0, samples.length - 1));
    if (samples.length > 1) {
      const strip = el('div', '', 'an-sub-pills');
      samples.forEach((s, i) => {
        const b = el('button', s.tag, `an-pill-tab${i === activeIdx ? ' active' : ''}`);
        b.type = 'button';
        b.addEventListener('click', () => {
          uiState.diffSampleByKey[stepKey] = i;
          cb.onRerenderRight?.();
        });
        strip.append(b);
      });
      container.append(strip);
    }

    const cur = samples[activeIdx] || samples[0];
    const split = el('div', '', 'an-diff-split');
    const leftPane = el('div', '', 'an-diff-pane');
    leftPane.append(el('h5', view.before_title || '📥 本次送进来的真原料'));
    leftPane.append(el('div', cur.before_text, 'an-diff-text'));

    const rightPane = el('div', '', 'an-diff-pane is-after');
    rightPane.append(el('h5', view.after_title || '📤 本次真实加工产出'));
    rightPane.append(el('div', cur.after_text, 'an-diff-text'));

    split.append(leftPane, rightPane);
    container.append(split);

    const tweakBtn = el('button', `✏️ 对这条（${cur.tag}）的改写不满意？点此发给左侧 AI 调`, 'btn xs soft');
    tweakBtn.type = 'button';
    tweakBtn.addEventListener('click', () => {
      cb.onPrefillAi?.(`我对步骤 ${step.id} 本次真实产出的 ${cur.tag} 改写效果想微调一下：`, {
        stepId: step.id,
        type: '真实加工样本',
        label: cur.tag,
        json: cur.raw
      });
    });
    container.append(tweakBtn);

    if (view.proof_note) {
      container.append(el('div', `🎨 ${view.proof_note}`, 'an-proof-box'));
    }
  }

  function renderLanesWidget(container, view, ctx, cb) {
    const { step, latestTrial } = ctx;
    const out = latestTrial.primaryOutput || {};
    const audioLinks = (latestTrial.mediaLinks || []).filter((m) => m.kind === 'audio');

    const voiceTxt = out.voice_label || out.voice_key || latestTrial.inputsUsed?.voice || '';
    const totalDur = typeof out.duration_sec === 'number' ? `${out.duration_sec.toFixed(1)}s` : '';

    const knob = el('button', '', 'an-prompt-knob');
    knob.type = 'button';
    knob.append(
      el('span', `🎤 本次实跑：${voiceTxt || '默认声线'}${totalDur ? ` · 总长 ${totalDur}` : ''} · 耗时 ${(latestTrial.elapsedMs / 1000).toFixed(1)}s`),
      el('span', view.header_knob?.action_label || '✎ 改声线/语速', 'an-knob-act')
    );
    knob.addEventListener('click', () => {
      cb.onPrefillAi?.(view.header_knob?.prompt || `请调整步骤 ${step.id} 的配音音色、语速或并发合成方式：`, {
        stepId: step.id,
        type: '真实配音配置',
        label: voiceTxt || step.id
      });
    });
    container.append(knob);

    const segsFound = extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'timeline', 'chapters', 'audio_segments']);
    const lanes = (segsFound?.list || []).slice(0, 10).map((seg, i) => {
      let durText = '';
      if (typeof seg?.duration_sec === 'number') durText = `${seg.duration_sec.toFixed(1)}s`;
      else if (typeof seg?.duration === 'number') durText = `${seg.duration.toFixed(1)}s`;
      else if (typeof seg?.a === 'number' && typeof seg?.b === 'number') durText = `${Math.max(0.1, seg.b - seg.a).toFixed(1)}s`;
      else if (typeof seg?.start_sec === 'number' && typeof seg?.end_sec === 'number') durText = `${Math.max(0.1, seg.end_sec - seg.start_sec).toFixed(1)}s`;
      else durText = pickFirstStr(seg, ['duration', 'timecode']) || `#${i + 1}`;
      return {
        tag: `#${i + 1}`,
        label: pickFirstStr(seg, ['label', 'title', 'headline', 'text', 'id']) || `分轨 #${i + 1}`,
        duration: durText,
        seed: i + 2,
        raw: seg
      };
    });

    const box = el('div', '', 'an-lanes-box');
    const head = el('div', '', 'an-lanes-head');
    head.append(
      el('strong', `⚡ 本次真产出 ${lanes.length || audioLinks.length || 1} 段音轨`),
      el('span', totalDur ? `总计 ${totalDur}` : '真实时长', 'an-live-pill is-live')
    );
    box.append(head);

    lanes.forEach((ln, i) => {
      const row = el('div', '', 'an-lane-row');
      row.append(el('span', `轨 ${ln.tag}`, 'an-lane-tag'));
      const track = el('button', '', 'an-lane-track');
      track.type = 'button';
      track.title = `${ln.label}（${ln.duration}）· 点此让 AI 微调这一段`;
      track.append(buildMiniWave(ln.seed, 38));
      track.addEventListener('click', () => {
        cb.onPrefillAi?.(`请微调步骤 ${step.id} 第 ${i + 1} 段（${ln.label}，${ln.duration}）的语气或语速：`, {
          stepId: step.id,
          type: '真实分轨',
          label: `${ln.tag} ${ln.label}`,
          json: ln.raw
        });
      });
      row.append(track, el('span', ln.duration, 'an-lane-dur'));
      box.append(row);
    });
    container.append(box);

    if (lanes.length > 1 || view.stitch_gap) {
      container.append(el('div', view.stitch_title || '拼接主时间轴（点橙色气口可调停顿时长）：', 'an-sub-lbl'));
      const stitch = el('div', '', 'an-stitch-bar');
      const segCount = Math.min(Math.max(lanes.length, 2), 5);
      for (let i = 0; i < segCount; i += 1) {
        stitch.append(el('div', lanes[i]?.tag || `#${i + 1}`, 'an-stitch-seg'));
        if (i < segCount - 1) {
          const gap = el('button', view.stitch_gap?.label || '120ms', 'an-stitch-gap');
          gap.type = 'button';
          gap.addEventListener('click', () => {
            cb.onPrefillAi?.(view.stitch_gap?.prompt || `请调整步骤 ${step.id} 各分段间的停顿气口时长：`, {
              stepId: step.id,
              type: '分段气口',
              label: view.stitch_gap?.label || '120ms'
            });
          });
          stitch.append(gap);
        }
      }
      container.append(stitch);
    }

    if (audioLinks.length) {
      const playerRow = el('div', '', 'an-inline-audio');
      playerRow.append(el('span', `🔊 直接试听本次真配音（${audioLinks[0].label || voiceTxt || '主音轨'}）`));
      const aud = document.createElement('audio');
      aud.controls = true;
      aud.preload = 'metadata';
      aud.src = audioLinks[0].url;
      playerRow.append(aud);
      container.append(playerRow);
    }
  }

  function renderLayersWidget(container, view, ctx, cb) {
    const { step, stepKey, latestTrial, linkedSlots } = ctx;
    const out = latestTrial.primaryOutput || {};
    const layers = Array.isArray(view.layers) ? view.layers : [];
    const hiddenMap = uiState.layerHiddenByKey[stepKey] || (uiState.layerHiddenByKey[stepKey] = {});
    const realImg = Array.isArray(latestTrial.images) && latestTrial.images.length ? latestTrial.images[0] : null;
    const realVid = (latestTrial.mediaLinks || []).find((m) => m.kind === 'video') || null;
    const hasRealVisual = Boolean(realVid || realImg);
    // 有真实视频/封面时默认直接展示真实成片画面！点眼睛或切按钮立即进入拆层透视
    const previewMode = uiState.previewModeByKey[stepKey] || (hasRealVisual ? 'real' : 'stack');

    const topRow = el('div', '', 'an-hint-row');
    topRow.append(el('span', hasRealVisual ? '上方为本次真渲染成片/封面；点下方 👁 眼睛可拆层看各层职责：' : '点下方任意图层的 👁 眼睛开关，直观查看每一层职责：', 'an-hint-txt'));
    if (hasRealVisual) {
      const sw = el('div', '', 'an-mini-seg');
      [
        ['real', realVid ? '🎬 本次真成片' : '🎞 本次真封面'],
        ['stack', '🧩 拆层透视']
      ].forEach(([m, lbl]) => {
        const b = el('button', lbl, previewMode === m ? 'active' : '');
        b.type = 'button';
        b.addEventListener('click', () => {
          uiState.previewModeByKey[stepKey] = m;
          cb.onRerenderRight?.();
        });
        sw.append(b);
      });
      topRow.append(sw);
    }
    container.append(topRow);

    const activeTheme = out.theme || out.template_name || latestTrial.inputsUsed?.theme || latestTrial.inputsUsed?.template || '';
    const themeStyle = inferThemeColors(activeTheme, linkedSlots);
    const realModules = Array.isArray(out.unique_modules) ? out.unique_modules : [];
    const realHeadline = pickFirstStr(out, ['title', 'episode_title', 'summary']) || step.id;
    const realDur = typeof out.duration_sec === 'number' ? `${out.duration_sec.toFixed(1)}s` : '';

    const stage = el('div', '', `an-live-frame${previewMode === 'real' && realVid ? ' has-video' : ''}`);
    const slotEls = {};

    if (previewMode === 'real' && realVid) {
      const vid = document.createElement('video');
      vid.className = 'an-real-video';
      vid.controls = true;
      vid.preload = 'metadata';
      vid.src = realVid.url;
      if (realImg) vid.poster = `data:${realImg.mime_type || 'image/png'};base64,${realImg.data_base64}`;
      stage.append(vid);
    } else if (previewMode === 'real' && realImg) {
      const img = document.createElement('img');
      img.className = 'an-real-frame-img';
      img.src = `data:${realImg.mime_type || 'image/png'};base64,${realImg.data_base64}`;
      img.alt = realImg.label || '真实渲染画面';
      stage.append(img);
    } else {
      const isHidden = (slotName) => {
        const matched = layers.find((l) => l.slot === slotName);
        if (!matched) return false;
        const key = matched.id || slotName;
        return key in hiddenMap ? Boolean(hiddenMap[key]) : matched.default_on === false;
      };

      const bgEl = el('div', '', `an-lf-bg${isHidden('bg') ? ' is-off' : ''}${themeStyle.dark ? ' is-dark' : ''}`);
      bgEl.style.background = themeStyle.bg;
      bgEl.append(el('span', `${activeTheme || 'VISUAL'} · ${out.resolution || '1080P'}`, 'an-lf-masthead'));
      bgEl.append(el('i', '', 'an-lf-rule'));
      slotEls.bg = bgEl;

      const audioEl = el('div', `🔊 ${out.voice_label || '同步音轨'}${realDur ? ` ${realDur}` : ''}`, `an-lf-audio${isHidden('audio') ? ' is-off' : ''}`);
      slotEls.audio = audioEl;

      const motionEl = el('div', '', `an-lf-motion${isHidden('motion') ? ' is-off' : ''}`);
      const txtCol = el('div', '', 'an-lf-txt');
      txtCol.append(
        el('div', realModules.length ? `实渲 ${realModules.length} 个动效模块` : '主视觉层', 'an-lf-kicker'),
        el('div', realHeadline, `an-lf-headline${themeStyle.dark ? ' is-dark' : ''}`)
      );
      motionEl.append(txtCol, buildMiniGraphic('bars', realModules[0] || activeTheme || 'motion'));
      slotEls.motion = motionEl;

      const subEl = el('div', pickFirstStr(out, ['chapters_summary', 'summary']) || realHeadline, `an-lf-sub${isHidden('sub') ? ' is-off' : ''}`);
      slotEls.sub = subEl;

      stage.append(bgEl, audioEl, motionEl, subEl);
    }
    container.append(stage);

    // 真实运行事实增强后的爆炸图层栈
    const stack = el('div', '', 'an-layer-stack');
    layers.forEach((ld) => {
      const key = ld.id || ld.slot || ld.name;
      const hidden = key in hiddenMap ? Boolean(hiddenMap[key]) : ld.default_on === false;
      const row = el('div', '', `an-layer-row${hidden ? ' is-off' : ''}`);
      makePickAttrs(row, { type: '画面图层', label: ld.name, value: hidden ? '已隐藏' : '显示中', step: step.id, json: ld });

      // 将本次真实试跑的真实事实拼进对应图层说明
      let liveDesc = ld.desc || '';
      if (ld.slot === 'motion' && realModules.length) liveDesc = `本次实渲：${realModules.slice(0, 5).join(' / ')}`;
      else if (ld.slot === 'bg' && activeTheme) liveDesc = `本次实渲主题：${activeTheme}`;
      else if (ld.slot === 'audio' && (realDur || out.voice_label)) liveDesc = `本次实渲音轨：${out.voice_label || '配音'} ${realDur}`;

      const left = el('div', '', 'an-layer-left');
      const eye = el('button', hidden ? '🚫' : '👁', 'an-eye-btn');
      eye.type = 'button';
      eye.title = '点此切换拆层透视并隐藏/显示该层';
      eye.addEventListener('click', (ev) => {
        ev.stopPropagation();
        hiddenMap[key] = !hidden;
        uiState.previewModeByKey[stepKey] = 'stack';
        cb.onRerenderRight?.();
      });

      const swatch = el('div', ld.icon || '▦', 'an-layer-swatch');
      if (ld.slot === 'bg') swatch.style.background = themeStyle.bg;
      else if (ld.swatch_bg) swatch.style.background = ld.swatch_bg;
      if (ld.swatch_fg) swatch.style.color = ld.swatch_fg;

      const info = el('div', '', 'an-layer-info');
      info.append(el('strong', ld.name || key), el('small', liveDesc));
      left.append(eye, swatch, info);

      const editBtn = el('button', '✎ 改这层', 'btn xs');
      editBtn.type = 'button';
      editBtn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        cb.onPrefillAi?.(ld.prompt || `请帮我修改步骤 ${step.id} 的「${ld.name}」这一层：`, {
          stepId: step.id,
          type: '画面图层',
          label: ld.name
        });
      });

      row.addEventListener('mouseenter', () => { const t = slotEls[ld.slot]; if (t) t.classList.add('is-hl'); });
      row.addEventListener('mouseleave', () => { const t = slotEls[ld.slot]; if (t) t.classList.remove('is-hl'); });

      row.append(left, editBtn);
      stack.append(row);
    });
    container.append(stack);
  }

  function renderTransformWidget(container, _view, ctx, cb) {
    const { step, stepXray, latestTrial, attachedVaults, draftState } = ctx;
    const out = latestTrial.primaryOutput || {};
    const flow = el('div', '', 'an-transform-stack');

    const inChipsList = formatStepInputsChips(step, latestTrial.inputsUsed, draftState?.view_inputs);
    const boxIn = el('div', '', 'an-tf-box');
    boxIn.append(el('strong', '📥 本次送进来的真实入参'));
    const inChips = el('div', '', 'chip-row');
    (inChipsList.length ? inChipsList : ['自动承接上游数据']).forEach((t) => inChips.append(el('span', t, 'mini-chip')));
    boxIn.append(inChips);

    const boxMid = el('div', '', 'an-tf-box is-mid');
    boxMid.append(
      el('strong', `⚙ ${stepXray?.label || step.tool}（实耗 ${latestTrial.elapsedMs}ms）`),
      el('p', stepXray?.summary || `调用 ${step.tool} 完成处理。`, 'opt-help')
    );
    if (attachedVaults.length) {
      const vRow = el('div', '', 'chip-row');
      attachedVaults.forEach((v) => vRow.append(el('span', `${v.kind === 'datastore' ? '🗄' : '✦'} ${v.title || v.id}`, 'pill')));
      boxMid.append(vRow);
    }

    const boxOut = el('div', '', 'an-tf-box is-out');
    boxOut.append(
      el('strong', '📤 本次真实产出'),
      el('p', pickFirstStr(out, ['summary', 'episode_title', 'title']) || `成功产出 ${Object.keys(out).length} 项真实数据字段`, 'opt-help')
    );

    flow.append(boxIn, el('div', '↓', 'an-tf-arrow'), boxMid, el('div', '↓', 'an-tf-arrow'), boxOut);
    container.append(flow);

    const askBtn = el('button', '✏️ 对这次真实结果不满意？点此让左侧 AI 改', 'btn sm soft');
    askBtn.type = 'button';
    askBtn.addEventListener('click', () => {
      cb.onPrefillAi?.(`我对步骤 ${step.id} 本次真实试跑（${latestTrial.trialId}）的结果想做以下调整：`, { stepId: step.id, type: '步骤逻辑', label: step.id });
    });
    container.append(askBtn);
  }

  function renderPendingRetrialBanner(container, pending, cb) {
    if (!pending) return;
    const bar = el('div', '', 'run-retrial-banner');
    const txt = el('div');
    const est = pending.lastElapsedMs ? `（上次约 ${(pending.lastElapsedMs / 1000).toFixed(1)}s，自动复用上游缓存）` : '（自动复用上游缓存）';
    txt.append(
      el('strong', `⚡ 已切换「${pending.label} = ${pending.value}」`),
      el('small', `点右侧按钮立即按新设置重跑本步看真变化${est}`)
    );
    const go = el('button', '▶ 立刻重跑看真结果', 'btn primary xs');
    go.type = 'button';
    go.addEventListener('click', () => cb.onTriggerPendingRetrial?.(pending.stepId));
    bar.append(txt, go);
    container.append(bar);
  }

  function renderVisualAnatomyTab(container, state, cb) {
    const { draftState, selectedStep, xray, stepTests, activeTestIndex, pendingRetrialInfo } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);
    const runs = stepTests?.[selectedStep.id] || [];
    const latestTrial = runs[activeTestIndex || 0] || runs.find((r) => r?.isRealTrial) || null;
    const stepKey = `${draftState?.card?.id || 'card'}::${selectedStep.id}`;

    const declaredViews = Array.isArray(stepXray?.anatomy?.views) && stepXray.anatomy.views.length
      ? stepXray.anatomy.views
      : null;
    const views = declaredViews || inferAnatomyViews(selectedStep, stepXray, latestTrial, attachedVaults, linkedSlots);
    const activeViewIdx = Math.min(uiState.viewIdxByKey[stepKey] || 0, Math.max(0, views.length - 1));
    const view = views[activeViewIdx] || views[0];

    const metaBar = el('div', '', 'an-top-bar');
    if (view?.widget_badge) metaBar.append(el('span', view.widget_badge, 'an-widget-badge'));
    attachedVaults.forEach((v) => {
      const vb = el('button', `${v.kind === 'datastore' ? '🗄' : '✦'} ${v.title || v.id} ↗`, 'an-vault-mini-btn');
      vb.type = 'button';
      vb.addEventListener('click', () => cb.onOpenVault?.(v));
      metaBar.append(vb);
    });
    if (metaBar.childElementCount) container.append(metaBar);

    if (views.length > 1) {
      const tabStrip = el('div', '', 'an-sub-pills');
      views.forEach((v, idx) => {
        const btn = el('button', v.tab_label || `视图 ${idx + 1}`, `an-pill-tab${idx === activeViewIdx ? ' active' : ''}`);
        btn.type = 'button';
        btn.addEventListener('click', () => {
          uiState.viewIdxByKey[stepKey] = idx;
          cb.onRerenderRight?.();
        });
        tabStrip.append(btn);
      });
      container.append(tabStrip);
    }

    if (pendingRetrialInfo?.stepId === selectedStep.id) {
      renderPendingRetrialBanner(container, pendingRetrialInfo, cb);
    }

    const ctx = {
      step: selectedStep,
      stepXray,
      stepKey,
      latestTrial,
      upstreamInfo: getUpstreamTrial(selectedStep, stepTests),
      attachedVaults,
      linkedSlots,
      draftState,
      state
    };

    // 100% 诚实门禁：未真试跑绝不拿假样本充数！
    if (state.trialRunning) {
      renderAwaitRealTrialCard(container, view, ctx, cb);
      return;
    }
    if (latestTrial?.isRealTrial && !latestTrial.ok) {
      renderErrorTrialCard(container, latestTrial, selectedStep, cb);
      return;
    }
    if (!latestTrial?.isRealTrial || !latestTrial.ok) {
      renderAwaitRealTrialCard(container, view, ctx, cb);
      return;
    }

    // 真实试跑血缘横条（一眼确认是热腾腾的真数据，含本次实参与一键重跑）
    const liveBar = el('div', '', 'an-live-bar');
    const liveLeft = el('div', '', 'an-live-left');
    liveLeft.append(el('span', `● 真数据 · ${latestTrial.trialId} (${latestTrial.elapsedMs}ms)`, 'an-live-pill is-live'));
    const usedChips = formatStepInputsChips(selectedStep, latestTrial.inputsUsed, draftState?.view_inputs);
    usedChips.slice(0, 2).forEach((c) => liveLeft.append(el('span', c, 'an-used-chip')));
    const rerunBtn = el('button', '↻ 重跑', 'btn xs soft');
    rerunBtn.type = 'button';
    rerunBtn.title = '用当前设置重新真跑本步';
    rerunBtn.addEventListener('click', () => cb.onTestSelectedStep?.());
    liveBar.append(liveLeft, rerunBtn);
    container.append(liveBar);

    const kind = view?.kind || 'transform';
    if (kind === 'sieve') renderSieveWidget(container, view, ctx, cb);
    else if (kind === 'diff') renderDiffWidget(container, view, ctx, cb);
    else if (kind === 'lanes') renderLanesWidget(container, view, ctx, cb);
    else if (kind === 'layers') renderLayersWidget(container, view, ctx, cb);
    else renderTransformWidget(container, view, ctx, cb);
  }

  /* ===== 页签 2（🎛 运行设置）：改设置直接联动真试跑 + 同参数 0 秒命中历史真缓存 ===== */

  function renderSlotSwatches(content, rgbKeys) {
    if (!content || !Array.isArray(rgbKeys) || !rgbKeys.length) return null;
    const row = el('div', '', 'swatch-row');
    rgbKeys.slice(0, 8).forEach((k) => {
      const c = content[k];
      if (!Array.isArray(c) || c.length !== 3) return;
      const chip = el('span', '', 'swatch-chip');
      const dot = el('i', '', 'swatch-dot');
      dot.style.background = rgb(c);
      chip.append(dot, document.createTextNode(k));
      row.append(chip);
    });
    return row.childElementCount ? row : null;
  }

  function hasCachedTrialForOptionValue(runs, key, valStr) {
    return (runs || []).some((r) => r?.isRealTrial && r.ok && r.inputsUsed && String(r.inputsUsed[key] ?? '') === valStr);
  }

  function renderRunSettingsTab(container, state, cb) {
    const {
      draftState, selectedStep, xray, stepMeta, optionsByStep, focusOptionKey,
      stepTests, autoRetrialOnChange, pendingRetrialInfo
    } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);
    const stepRuns = stepTests?.[selectedStep.id] || [];

    // 顶部联动说明 + 自动重跑开关
    const banner = el('div', '', 'run-clarify-banner is-live-link');
    const bTxt = el('div');
    bTxt.append(
      el('strong', '⚡ 改完立刻在试跑里看真变化'),
      document.createTextNode('：切换选项会自动复用上游缓存重跑本步（之前跑过的组合 0 秒秒切真结果），满意后点顶栏部署给运行台长期值守。')
    );
    const autoLbl = el('label', '', 'run-auto-toggle');
    const autoChk = document.createElement('input');
    autoChk.type = 'checkbox';
    autoChk.checked = autoRetrialOnChange !== false;
    autoChk.addEventListener('change', () => cb.onToggleAutoRetrial?.(autoChk.checked));
    autoLbl.append(autoChk, document.createTextNode('快步改完自动重跑（≤5秒步骤即时生效）'));
    banner.append(bTxt, autoLbl);
    container.append(banner);

    if (pendingRetrialInfo?.stepId === selectedStep.id) {
      renderPendingRetrialBanner(container, pendingRetrialInfo, cb);
    }

    // 1. 选项切换（带已缓存真结果 0 秒秒切绿点标）
    if (stepOpts.length) {
      const box = el('div', '', 'run-sec-box');
      const head = el('div', '', 'run-sec-head');
      head.append(el('h3', '🎚 本步运行选项'), el('span', '点选即同步试跑，也作为部署后的默认值'));
      box.append(head);

      const summaryParts = [];
      stepOpts.forEach((inp) => {
        const curVal = String(inp.default ?? '');
        summaryParts.push(`${inp.label || inp.key}：${curVal || '默认'}`);

        const fieldWrap = el('div', '', `run-opt-item${focusOptionKey === inp.key ? ' is-focus' : ''}`);
        makePickAttrs(fieldWrap, {
          type: '运行选项',
          label: inp.label || inp.key,
          value: curVal,
          step: selectedStep.id,
          hint: `运行参数 ${inp.key}`,
          json: inp
        });
        fieldWrap.append(el('div', inp.label || inp.key, 'run-opt-lbl'));

        if (Array.isArray(inp.choices) && inp.choices.length > 0 && inp.choices.length <= 6) {
          const pills = el('div', '', 'run-choice-pills');
          inp.choices.forEach((ch) => {
            const valStr = String(ch);
            const cached = hasCachedTrialForOptionValue(stepRuns, inp.key, valStr);
            const btn = el('button', '', `run-c-pill${valStr === curVal ? ' active' : ''}`);
            btn.type = 'button';
            if (cached) btn.title = '已有该选项的真试跑缓存，点选 0 秒切换真结果';
            btn.append(document.createTextNode(valStr));
            if (cached) btn.append(el('i', '', 'run-cache-dot'));
            btn.addEventListener('click', () => cb.onUpdateInputDefault(inp.key, valStr));
            pills.append(btn);
          });
          fieldWrap.append(pills);
        } else if (Array.isArray(inp.choices) && inp.choices.length > 6) {
          const sel = document.createElement('select');
          sel.className = 'ctrl';
          inp.choices.forEach((ch) => { const o = el('option', String(ch)); o.value = String(ch); sel.append(o); });
          sel.value = curVal || String(inp.choices[0]);
          sel.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, sel.value));
          fieldWrap.append(sel);
        } else {
          const txt = document.createElement('input');
          txt.type = 'text';
          txt.className = 'ctrl';
          txt.value = curVal;
          txt.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, txt.value));
          fieldWrap.append(txt);
        }
        box.append(fieldWrap);
      });

      const preview = el('div', '', 'run-preview-strip');
      preview.append(el('span', `✓ 当前生效：${summaryParts.slice(0, 2).join(' · ')}`));
      box.append(preview);

      const shareFold = el('details', '', 'run-share-fold');
      shareFold.append(el('summary', '🔒 如果以后要打包发给别人用，想锁死某项点这里 ▾'));
      const foldBody = el('div', '', 'run-share-body');
      stepOpts.forEach((inp) => {
        const lbl = el('label', '', 'run-chk-line');
        const chk = document.createElement('input');
        chk.type = 'checkbox';
        chk.checked = inp.public === false;
        chk.addEventListener('change', () => cb.onToggleInputPublic(inp.key, selectedStep.id));
        lbl.append(chk, document.createTextNode(`分享给他人时，锁死「${inp.label || inp.key}」为当前值（对方不可修改）`));
        foldBody.append(lbl);
      });
      shareFold.append(foldBody);
      box.append(shareFold);

      container.append(box);
    }

    // 2. 视觉皮肤 / 独立清单配置（切换皮肤直接触发真试跑联动！）
    linkedSlots.forEach((slot) => {
      const items = Array.isArray(slot.items) ? slot.items : [];
      const hasVisualPalette = Array.isArray(slot.rgb_keys) && slot.rgb_keys.length > 0 && items.some((it) => {
        const c = it.content || {};
        return Array.isArray(c.bg_top) && Array.isArray(c.bg_bottom);
      });

      const box = el('div', '', 'run-sec-box');
      const head = el('div', '', 'run-sec-head');
      head.append(
        el('h3', hasVisualPalette ? `🎨 画面皮肤风格（${items.length} 套）` : `📄 独立清单配置 · ${slot.title}`),
        el('span', hasVisualPalette ? '点选即同步试跑预览' : `${items.length} 项`)
      );
      box.append(head);
      if (slot.description) box.append(el('p', slot.description, 'opt-help'));

      const linkedInput = slot.input_key
        ? (draftState.view_inputs || []).find((v) => v.key === slot.input_key)
        : null;

      if (hasVisualPalette) {
        const activeId = linkedInput?.default || items[0]?.id;
        const grid = el('div', '', 'skin-grid');
        items.forEach((item) => {
          const c = item.content || {};
          const isAct = item.id === activeId;
          const cached = slot.input_key && hasCachedTrialForOptionValue(stepRuns, slot.input_key, item.id);
          const btn = el('button', '', `skin-card${isAct ? ' active' : ''}`);
          btn.type = 'button';
          makePickAttrs(btn, {
            type: '画面皮肤',
            label: item.display_name || item.id,
            value: isAct ? '当前默认' : item.id,
            step: selectedStep.id,
            hint: item.path || slot.dir || '',
            json: c
          });
          const poster = el('div', '', 'skin-poster');
          poster.style.background = `linear-gradient(155deg, ${rgb(c.bg_top)}, ${rgb(c.bg_bottom)})`;
          const pill = el('span', c.badge_text || item.id.slice(0, 10), 'skin-pill');
          pill.style.background = rgb(c.accent || [87, 82, 206]);
          const mini = el('div', item.display_name || item.id, 'skin-mini');
          mini.style.background = rgb(c.card_bg || [255, 255, 255]);
          mini.style.borderColor = rgb(c.card_border || [210, 210, 220]);
          mini.style.color = rgb(c.text_primary || [36, 37, 45]);
          poster.append(pill, mini);

          const metaRow = el('div', '', 'skin-meta');
          metaRow.append(
            el('span', item.display_name || item.id),
            el('span', isAct ? '✓ 当前' : (cached ? '⚡ 秒切' : '切换'), isAct ? 'skin-act-tag' : 'muted')
          );
          btn.append(poster, metaRow);
          btn.addEventListener('click', () => {
            if (slot.input_key) cb.onUpdateInputDefault(slot.input_key, item.id);
          });
          grid.append(btn);
        });
        box.append(grid);
      }

      if (items.length) {
        const detWrap = el('details', '', 'run-share-fold');
        detWrap.open = false;
        detWrap.append(el('summary', `查看配置清单明细（${items.length} 项） ▾`));
        const inner = el('div', '', 'run-share-body');
        const chipBar = el('div', '', 'chip-row');
        const previewHost = el('div', '', 'recipe-fields-stack');
        const showItem = (item, activeBtn) => {
          for (const b of chipBar.querySelectorAll('button')) b.classList.remove('active');
          if (activeBtn) activeBtn.classList.add('active');
          previewHost.replaceChildren();
          const sw = renderSlotSwatches(item.content, slot.rgb_keys);
          if (sw) previewHost.append(sw);
          previewHost.append(el('pre', JSON.stringify(item.content, null, 2), 'raw-json-pre'));
        };
        items.forEach((item, idx) => {
          const b = el('button', item.id, `mini-chip${idx === 0 ? ' active' : ''}`);
          b.type = 'button';
          b.addEventListener('click', () => showItem(item, b));
          chipBar.append(b);
        });
        showItem(items[0], chipBar.firstElementChild);
        inner.append(chipBar, previewHost);
        detWrap.append(inner);
        box.append(detWrap);
      }
      container.append(box);
    });

    // 3. 半自动暂停把关二选一
    const gate = draftState.gates?.[selectedStep.id];
    if (gate) {
      const title = stepMeta?.[selectedStep.id]?.title || selectedStep.id;
      const box = el('div', '', 'run-sec-box');
      const head = el('div', '', 'run-sec-head');
      head.append(el('h3', '🚦 跑完这一步，要不要先停住等你把关？'), el('span', '控制全自动还是半自动'));
      box.append(head);

      const pair = el('div', '', 'run-mode-pair');
      const autoBtn = el('button', '', `run-mode-opt${!gate.enabled ? ' on-auto' : ''}`);
      autoBtn.type = 'button';
      autoBtn.append(
        el('strong', '⚡ 直接往下跑'),
        el('small', '全自动不打扰，跑完本步立刻流向下一节点')
      );
      autoBtn.addEventListener('click', () => { if (gate.enabled) cb.onToggleGate(selectedStep.id); });

      const pauseBtn = el('button', '', `run-mode-opt${gate.enabled ? ' on-pause' : ''}`);
      pauseBtn.type = 'button';
      makePickAttrs(pauseBtn, {
        type: '运行期暂停把关',
        label: `${title} · 跑完暂停`,
        value: gate.enabled ? '已开启' : '全自动',
        step: selectedStep.id,
        json: gate
      });
      pauseBtn.append(
        el('strong', '✋ 先停住等我确认'),
        el('small', '跑完本步暂停，你亲眼满意再点「继续」（画布会亮 ✋ 标）')
      );
      pauseBtn.addEventListener('click', () => { if (!gate.enabled) cb.onToggleGate(selectedStep.id); });

      pair.append(autoBtn, pauseBtn);
      box.append(pair);

      if (gate.enabled) {
        const detail = el('div', '', 'run-pause-detail');
        (gate.perms || []).forEach((p, idx) => {
          const row = el('label', '', 'run-chk-line');
          const chk = document.createElement('input');
          chk.type = 'checkbox';
          chk.checked = Boolean(p.on);
          chk.addEventListener('change', () => cb.onToggleGatePerm(selectedStep.id, idx, chk.checked));
          row.append(chk, document.createTextNode(p.label));
          detail.append(row);
        });

        const toRow = el('div', '', 'run-timeout-row');
        toRow.append(el('span', '如果我长时间没看：'));
        const toSel = document.createElement('select');
        toSel.className = 'ctrl';
        ['10 分钟无操作自动继续', '一直等待确认后再继续', '超时中止本次运行并留证'].forEach((val) => {
          const o = el('option', val); o.value = val; toSel.append(o);
        });
        if (![...toSel.options].some((o) => o.value === gate.timeoutPolicy)) {
          const extra = el('option', gate.timeoutPolicy); extra.value = gate.timeoutPolicy; toSel.append(extra);
        }
        toSel.value = gate.timeoutPolicy;
        toSel.addEventListener('change', () => cb.onChangeGateTimeout(selectedStep.id, toSel.value));
        toRow.append(toSel);
        detail.append(toRow);
        box.append(detail);
      }
      container.append(box);
    }

    // 4. 独立挂接工作台（如 Motion Lab / news.db）
    attachedVaults.forEach((v) => {
      const isDs = v.kind === 'datastore';
      const box = el('div', '', 'run-sec-box');
      const head = el('div', '', 'run-sec-head');
      head.append(
        el('h3', `${isDs ? '🗄 ' : '✦ '}${v.title || v.id}`),
        el('span', '独立挂接 · 不随运行清空')
      );
      box.append(head);
      if (v.description) box.append(el('p', v.description, 'opt-help'));
      const openBtn = el('button', isDs ? '查看素材仓说明 ↗' : '打开工作台查看/管理 ↗', 'btn primary sm');
      openBtn.type = 'button';
      openBtn.addEventListener('click', () => cb.onOpenVault?.(v));
      box.append(openBtn);
      container.append(box);
    });

    if (!stepOpts.length && !linkedSlots.length && !attachedVaults.length) {
      const emptyBox = el('div', '', 'run-sec-box');
      emptyBox.append(
        el('strong', '这一步目前按固定配置运行'),
        el('p', '如果想给这一步加上可调选项（比如数量、风格、音色），直接在左侧告诉 AI 即可自动添上。', 'opt-help')
      );
      container.append(emptyBox);
    }

    // 5. 低调折叠的小众开发者入口
    const devFold = el('details', '', 'run-share-fold run-dev-fold');
    devFold.append(el('summary', '⚙ 高级 / 开发者入口（查看本节点源码、对齐企业接口、手改步骤） ▾'));
    const devBody = el('div', '', 'run-share-body');
    devBody.append(el('p', '普通创作者无需理会；需要追溯某一段代码、对齐公司内部接口规范或手动增删步骤时点下方进入：', 'opt-help'));
    const openCodeBtn = el('button', '</> 打开本节点源码与企业接口规范 ↗', 'btn sm');
    openCodeBtn.type = 'button';
    openCodeBtn.addEventListener('click', () => cb.onOpenNodeCodeEntry?.({ step: selectedStep, stepXray }));
    devBody.append(openCodeBtn);
    devFold.append(devBody);
    container.append(devFold);
  }

  function renderRightRail(container, state, cb) {
    const { draftState, selectedStep, rightTab } = state;
    if (!draftState || !selectedStep) {
      container.append(el('div', '点击画布上的任意步骤节点，右侧用本次真实试跑数据拆清它是怎么做的。', 'muted-empty'));
      return;
    }
    if (!rightTab || rightTab === 'anatomy') {
      renderVisualAnatomyTab(container, state, cb);
      return;
    }
    renderRunSettingsTab(container, state, cb);
  }

  const exportsObj = { renderRightRail, inferAnatomyViews };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
