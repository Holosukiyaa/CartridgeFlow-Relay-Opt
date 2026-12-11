/* C3b2 节点真视觉解剖与双渠道检查器 · 纯内部实现（100% 由 card.json + slots.json + X-Ray + 真实试跑产出动态驱动，零业务硬编码） */
(function (global) {
  'use strict';

  // 模块局部轻交互态（按 card_id::step_id 隔离，避免污染草稿数据）
  const uiState = {
    viewIdxByKey: {},
    diffSampleByKey: {},
    layerHiddenByKey: {},
    previewModeByKey: {},
    playingAudioEl: null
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

  function appendHighlightedText(parent, rawText, highlights, side) {
    const text = String(rawText || '');
    if (!Array.isArray(highlights) || !highlights.length) {
      parent.textContent = text;
      return;
    }
    const tokens = highlights
      .map((h, idx) => ({
        needle: String(h?.[side] || '').trim(),
        tone: h?.tone || (idx % 3 === 0 ? 'a' : idx % 3 === 1 ? 'b' : 'c')
      }))
      .filter((t) => t.needle.length > 0);
    if (!tokens.length) {
      parent.textContent = text;
      return;
    }
    let cursor = 0;
    let guard = 0;
    while (cursor < text.length && guard < 40) {
      guard += 1;
      let bestPos = -1;
      let bestTok = null;
      for (const tok of tokens) {
        const p = text.indexOf(tok.needle, cursor);
        if (p >= 0 && (bestPos < 0 || p < bestPos)) {
          bestPos = p;
          bestTok = tok;
        }
      }
      if (bestPos < 0 || !bestTok) {
        parent.append(document.createTextNode(text.slice(cursor)));
        break;
      }
      if (bestPos > cursor) {
        parent.append(document.createTextNode(text.slice(cursor, bestPos)));
      }
      parent.append(el('span', bestTok.needle, `an-hl an-hl-${bestTok.tone}`));
      cursor = bestPos + bestTok.needle.length;
    }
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
      c1.append(el('b', '原版'), el('span', '24 GB'));
      const c2 = el('div', '', 'an-spec-cell is-accent');
      c2.append(el('b', '优化'), el('span', '-42%'));
      grid.append(c1, c2);
      art.append(grid);
    } else if (kind === 'lens') {
      const ring = el('div', '60fps', 'an-lens-circle');
      art.append(ring);
    } else if (kind === 'ring') {
      const ring = el('div', '1.8x', 'an-metric-ring');
      art.append(ring);
    } else {
      const bars = el('div', '', 'an-editorial-lines');
      bars.append(el('span', '', 'l1'), el('span', '', 'l2'), el('span', '', 'l3'));
      art.append(bars);
    }
    if (artLabel) art.append(el('div', artLabel, 'an-mini-art-lbl'));
    return art;
  }

  /**
   * 100% 通用自动推理引擎：当某卡带尚未在 slots.json 声明 anatomy 时，
   * 根据真实试跑产物、挂载外挂仓、插槽色板与自由度自动合成最直观的真视觉解剖积木。
   */
  function inferAnatomyViews(step, stepXray, draftState, latestTrial, attachedVaults, linkedSlots) {
    const out = latestTrial?.isReal && latestTrial.ok ? latestTrial.primaryOutput : null;
    const mediaLinks = Array.isArray(latestTrial?.mediaLinks) ? latestTrial.mediaLinks : [];
    const hasVideo = mediaLinks.some((m) => m.kind === 'video');
    const hasAudio = mediaLinks.some((m) => m.kind === 'audio');
    const hasWorkbenchVault = attachedVaults.some((v) => v.kind === 'workbench');
    const hasPaletteSlot = linkedSlots.some((s) => Array.isArray(s.rgb_keys) && s.rgb_keys.length > 0);
    const freedom = stepXray?.freedom || 'locked';
    const stepLabel = stepXray?.label || step.id;

    if (hasVideo || hasWorkbenchVault || hasPaletteSlot) {
      const firstPalette = linkedSlots.find((s) => Array.isArray(s.rgb_keys) && s.rgb_keys.length > 0)?.items?.[0]?.content;
      const bgHex = firstPalette?.bg_top ? rgb(firstPalette.bg_top) : '#f8f6f1';
      return [{
        kind: 'layers',
        widget_badge: '自动推断积木：爆炸图层叠叠乐',
        hint: '点下方任意图层的 👁 眼睛开关，直观查看每一层在最终画面里的职责：',
        preview: {
          badge: `${step.id} · VISUAL STACK`,
          headline: draftState?.card?.title || stepLabel,
          subline: (typeof out?.summary === 'string' && out.summary) || '最终视觉与字幕叠加输出层',
          bg_color: bgHex,
          art_kind: 'bars',
          art_label: hasWorkbenchVault ? (attachedVaults[0]?.title || '动效层') : '主视觉层',
          audio_badge: hasAudio || hasVideo ? '🔊 同步音轨' : ''
        },
        layers: [
          { id: 'l4', slot: 'sub', icon: '💬', swatch_bg: '#1e202c', swatch_fg: '#fff', name: 'L4 · 字幕与标注前景层', desc: '按节奏叠加文字与标题条', default_on: true, prompt: `请调整步骤 ${step.id} 的前景字幕/文字排版样式。` },
          { id: 'l3', slot: 'motion', icon: '📊', swatch_bg: '#eeedfc', swatch_fg: '#5752ce', name: 'L3 · 主视觉 / 动效模板层', desc: hasWorkbenchVault ? `挂载自 ${attachedVaults[0]?.title}` : '核心图文卡片与动画组件', default_on: true, prompt: `请调整步骤 ${step.id} 的主视觉卡片或动效风格。` },
          { id: 'l2', slot: 'bg', icon: '🖼', swatch_bg: bgHex, swatch_fg: '#5d574b', name: 'L2 · 背景底板与配色层', desc: hasPaletteSlot ? '由有界配色插槽控制底色与边框' : '整帧画面背景与刊头布局', default_on: true, prompt: `请更换步骤 ${step.id} 的整体背景配色底板。` },
          { id: 'l1', slot: 'audio', icon: '🔊', swatch_bg: '#eaf6f0', swatch_fg: '#24724f', name: 'L1 · 同步音轨 / 节拍轴', desc: '对齐每个镜头切换时长', default_on: true, prompt: `请调整步骤 ${step.id} 的音轨节奏或背景音量。` }
        ]
      }];
    }

    const segsFound = extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'audio_tracks', 'timeline', 'voice_segments']);
    if (hasAudio || segsFound) {
      const list = segsFound?.list || mediaLinks.filter((m) => m.kind === 'audio');
      const lanes = (list.length ? list : [1, 2, 3]).slice(0, 6).map((seg, i) => ({
        tag: `#${i + 1}`,
        label: pickFirstStr(seg, ['title', 'headline', 'label', 'id']) || `分轨 #${i + 1}`,
        duration: seg?.duration_sec ? `${Number(seg.duration_sec).toFixed(1)}s` : (pickFirstStr(seg, ['duration', 'dur']) || '同步轨'),
        seed: i + 2,
        audio_url: seg?.url || '',
        prompt: `请调整步骤 ${step.id} 第 ${i + 1} 条轨道的节奏、音色或参数。`
      }));
      return [{
        kind: 'lanes',
        widget_badge: '自动推断积木：并行波形时间轨',
        header_knob: {
          label: `🎤 多轨处理 · 共 ${lanes.length} 条轨道`,
          action_label: '✎ 点改配置',
          prompt: `请调整步骤 ${step.id} 的声音/多轨合成配置。`
        },
        lanes_title: `⚡ ${lanes.length} 路轨道并行/分段处理`,
        lanes_hint: '点任意轨可直接让 AI 微调',
        lanes,
        stitch_title: '拼接主时间轴（点橙色间隔可调停顿）：',
        stitch_gap: { label: '气口', prompt: `请调整步骤 ${step.id} 各分段之间的停顿间隔。` }
      }];
    }

    const keptFound = extractArrayByCandidateKeys(out, ['stories', 'items', 'dossiers', 'clusters', 'articles', 'records', 'results', 'slides']);
    const droppedFound = extractArrayByCandidateKeys(out, ['dropped', 'rejected', 'filtered', 'discarded', 'skipped']);
    if (keptFound || droppedFound) {
      const keepItems = (keptFound?.list || []).slice(0, 5).map((it, i) => ({
        title: pickFirstStr(it, ['title', 'headline', 'name', 'id']) || `保留条目 #${i + 1}`,
        meta: pickFirstStr(it, ['source', 'domain', 'category', 'motion_template', 'template']) || keptFound.key,
        badge: pickFirstStr(it, ['score', 'heat_score', 'tag']) || `#${i + 1}`,
        prompt: `请调整步骤 ${step.id} 对「${pickFirstStr(it, ['title', 'headline', 'id']) || `#${i + 1}`}」这类条目的筛选或展示规则。`
      }));
      const dropItems = (droppedFound?.list || []).slice(0, 4).map((it, i) => ({
        title: pickFirstStr(it, ['title', 'headline', 'name', 'id']) || `已过滤条目 #${i + 1}`,
        meta: pickFirstStr(it, ['source', 'domain']) || '过滤样本',
        stamp: pickFirstStr(it, ['reason', 'stamp', 'status']) || '已过滤',
        prompt: `请检查步骤 ${step.id} 过滤掉「${pickFirstStr(it, ['reason', 'stamp']) || '此类条目'}」的条件并按我要求放宽或收紧。`
      }));
      if (!dropItems.length) {
        dropItems.push({
          title: '未命中主题或超出截断上限的候选条目',
          meta: '按步骤规则自动筛除',
          stamp: '规则筛除',
          prompt: `请给我看看并调整步骤 ${step.id} 的筛选、去重与排序规则。`
        });
      }
      return [{
        kind: 'sieve',
        widget_badge: '自动推断积木：筛子留弃对照图',
        hint: '左边是真实留下的条目，右边是被过滤的条件——点任意卡片或红章可让 AI 改筛法：',
        keep_title: `✓ 保留 ${keptFound?.list?.length || keepItems.length} 条`,
        drop_title: '✕ 过滤 / 截断规则',
        keep_stat: latestTrial?.isReal ? '来自本次真试跑' : '样例',
        drop_stat: '点红章改规则',
        keep_items: keepItems,
        drop_items: dropItems
      }];
    }

    if (freedom === 'vibe') {
      const argSummary = Object.entries(step.args || {})
        .map(([k, v]) => (v && v.step ? `${k} ← 步骤 ${v.step}` : v && v.input ? `${k} ← 参数 ${v.input}` : `${k}`))
        .join(' · ') || '上游输入上下文';
      const outSummary = (out && (pickFirstStr(out, ['summary', 'episode_title', 'opening_hook', 'title']) || JSON.stringify(out).slice(0, 220)))
        || '点击底部「▶ 真实试跑本步」，这里会自动展示 AI 现场生成的真实对比产出。';
      return [{
        kind: 'diff',
        widget_badge: '自动推断积木：AI 加工前后 Diff',
        prompt_knob: {
          label: `💬 AI 生成要求：${(stepXray?.vibe_guidance || '按卡带输出契约现场创作').slice(0, 44)}`,
          action_label: '✎ 点改口径',
          prompt: `请调整步骤 ${step.id} 的 AI 生成口径与风格要求：`
        },
        before_title: '📥 送进来的上游原料',
        after_title: '📤 AI 现场产出',
        before_text: argSummary,
        after_text: outSummary,
        proof_note: stepXray?.output_contract?.required_top_keys?.length
          ? `受运行期强校验契约保护，必填字段：${stepXray.output_contract.required_top_keys.join(' / ')}`
          : 'AI 在受控契约内生成，随时可点上方虚线框改语气与要求。'
      }];
    }

    // 兜底万能视觉积木：3 段式「原料 → 规则引擎 → 真产出」
    const inItems = Object.entries(step.args || {}).map(([k, v]) => {
      if (v && Object.hasOwn(v, 'step')) return `上游步骤 ${v.step} (${k})`;
      if (v && Object.hasOwn(v, 'input')) {
        const vi = (draftState?.view_inputs || []).find((x) => x.key === v.input);
        return `${vi?.label || v.input} = ${vi?.default ?? ''}`;
      }
      return k;
    });
    return [{
      kind: 'transform',
      widget_badge: '通用可视积木：原料 → 处理 → 产出',
      inputs: inItems.length ? inItems : ['无额外外部入参（直接按步骤内置配置执行）'],
      engine_label: `${stepXray?.label || '执行工具'} · ${step.tool}`,
      engine_note: stepXray?.summary || `调用授权工具 ${step.tool} 完成这一步的确定性处理。`,
      vaults: attachedVaults.map((v) => `${v.kind === 'datastore' ? '🗄' : '✦'} ${v.title || v.id}`),
      output_summary: out
        ? (pickFirstStr(out, ['summary', 'episode_title', 'title', 'status']) || `已完成（产出 ${Object.keys(out).length} 个字段）`)
        : '尚未试跑 · 点底部「▶ 真实试跑本步」即可在这里同步看到真实产出信号'
    }];
  }

  /* ===== 5 种通用可视化解剖积木渲染器 ===== */

  function renderSieveWidget(container, view, ctx, cb) {
    const { step, latestTrial } = ctx;
    const out = latestTrial?.isReal && latestTrial.ok ? latestTrial.primaryOutput : null;

    let keepItems = Array.isArray(view.keep_items) ? view.keep_items : [];
    let dropItems = Array.isArray(view.drop_items) ? view.drop_items : [];
    let isLiveFused = false;
    let keepTotal = keepItems.length;

    if (out) {
      const bindKeys = view.live_bind?.kept_keys || ['stories', 'items', 'dossiers', 'clusters', 'articles', 'slides', 'records', 'results'];
      const found = extractArrayByCandidateKeys(out, bindKeys);
      if (found && found.list.length) {
        isLiveFused = true;
        keepTotal = found.list.length;
        keepItems = found.list.slice(0, 5).map((it, i) => {
          const title = pickFirstStr(it, view.live_bind?.title_keys || ['title', 'headline', 'zh_title', 'name', 'id']) || `保留条目 #${i + 1}`;
          const meta = pickFirstStr(it, view.live_bind?.meta_keys || ['source', 'publisher', 'domain', 'motion_template', 'template', 'tag']) || found.key;
          const badge = pickFirstStr(it, view.live_bind?.badge_keys || ['score', 'heat_score', 'weight', 'rank']) || `#${i + 1}`;
          return {
            title,
            meta,
            badge,
            prompt: `关于步骤 ${step.id} 这次真实留下的「${title}」，我想调整它的筛选优先级或展示方式：`
          };
        });
      }
      const dropBindKeys = view.live_bind?.dropped_keys || ['dropped', 'rejected', 'filtered', 'discarded', 'skipped'];
      const dropFound = extractArrayByCandidateKeys(out, dropBindKeys);
      if (dropFound && dropFound.list.length) {
        dropItems = dropFound.list.slice(0, 5).map((it, i) => {
          const title = pickFirstStr(it, ['title', 'headline', 'name', 'id']) || `被过滤条目 #${i + 1}`;
          const stamp = pickFirstStr(it, ['reason', 'stamp', 'tag', 'status']) || '规则筛除';
          return {
            title,
            meta: pickFirstStr(it, ['source', 'domain']) || '本次被踢样本',
            stamp,
            prompt: `步骤 ${step.id} 因「${stamp}」过滤掉了《${title}》，请帮我调整这项筛选门槛。`
          };
        });
      }
    }

    const hintRow = el('div', '', 'an-hint-row');
    hintRow.append(
      el('span', view.hint || '左边是留下来的真结果，右边是被筛掉的样本——点任意卡片或红章可直接让 AI 改筛法：', 'an-hint-txt'),
      el('span', isLiveFused ? '● 已同步本次真试跑' : '样例视图 · 试跑后自动换真数据', `an-live-pill${isLiveFused ? ' is-live' : ''}`)
    );
    container.append(hintRow);

    const grid = el('div', '', 'an-sieve-grid');

    // 左列：留下
    const keepCol = el('div', '', 'an-sieve-col keep');
    const keepHead = el('div', '', 'an-sieve-head');
    keepHead.append(
      el('span', isLiveFused ? `✓ 留下 ${keepTotal} 条` : (view.keep_title || `✓ 留下 ${keepItems.length} 条`)),
      el('span', view.keep_stat || '')
    );
    keepCol.append(keepHead);
    keepItems.forEach((it) => {
      const card = el('button', '', 'an-sieve-card');
      card.type = 'button';
      makePickAttrs(card, { type: '筛子保留项', label: it.title, value: it.badge || '', step: step.id, json: it });
      card.append(el('strong', it.title));
      const meta = el('div', '', 'an-sieve-meta');
      meta.append(el('span', it.meta || ''), el('b', it.badge || '保留'));
      card.append(meta);
      card.addEventListener('click', () => {
        cb.onPrefillAi?.(it.prompt || `请解释或调整步骤 ${step.id} 为什么保留「${it.title}」：`, {
          stepId: step.id,
          type: '筛子保留规则',
          label: it.title
        });
      });
      keepCol.append(card);
    });

    // 右列：踢掉
    const dropCol = el('div', '', 'an-sieve-col drop');
    const dropHead = el('div', '', 'an-sieve-head');
    dropHead.append(
      el('span', view.drop_title || '✕ 筛掉 / 踢除规则'),
      el('span', view.drop_stat || '点红章改规则')
    );
    dropCol.append(dropHead);
    dropItems.forEach((d) => {
      const card = el('button', '', 'an-sieve-card dropped');
      card.type = 'button';
      makePickAttrs(card, { type: '筛子踢除规则', label: d.stamp || d.title, value: d.title, step: step.id, json: d });
      card.append(el('span', d.title, 'an-strike'));
      const meta = el('div', '', 'an-sieve-meta');
      meta.append(el('span', d.meta || ''), el('span', d.stamp || '已过滤', 'an-stamp'));
      card.append(meta);
      card.addEventListener('click', () => {
        cb.onPrefillAi?.(d.prompt || `请调整步骤 ${step.id} 中「${d.stamp || d.title}」对应的过滤规则：`, {
          stepId: step.id,
          type: '筛子过滤红章',
          label: d.stamp || d.title
        });
      });
      dropCol.append(card);
    });

    grid.append(keepCol, dropCol);
    container.append(grid);
  }

  function renderDiffWidget(container, view, ctx, cb) {
    const { step, stepKey, latestTrial } = ctx;
    const out = latestTrial?.isReal && latestTrial.ok ? latestTrial.primaryOutput : null;

    if (view.prompt_knob) {
      const knob = el('button', '', 'an-prompt-knob');
      knob.type = 'button';
      knob.append(
        el('span', view.prompt_knob.label || '💬 给 AI 的人话要求'),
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

    // 多样本切换（优先从真实试跑数组合成样本，否则用声明的 samples 或单组 before/after）
    let samples = Array.isArray(view.samples) && view.samples.length
      ? view.samples
      : [{
          tag: '#1',
          before_text: view.before_text || '',
          after_text: view.after_text || '',
          highlights: view.highlights || []
        }];

    let isLiveFused = false;
    if (out) {
      const found = extractArrayByCandidateKeys(out, ['stories', 'items', 'slides', 'dossiers', 'records']);
      if (found && found.list.length) {
        const liveSamples = found.list.slice(0, 4).map((it, i) => {
          const afterTxt = pickFirstStr(it, ['narration', 'script', 'narration_fact', 'summary', 'zh_summary', 'takeaway', 'title', 'headline']);
          const beforeTxt = pickFirstStr(it, ['raw_title', 'orig_title', 'original_text', 'source_excerpt', 'raw_summary', 'title', 'headline']);
          const fallbackSample = samples[i] || samples[0] || {};
          return {
            tag: `#${i + 1}`,
            before_text: beforeTxt || fallbackSample.before_text || '',
            after_text: afterTxt || fallbackSample.after_text || '',
            highlights: afterTxt === fallbackSample.after_text ? (fallbackSample.highlights || []) : []
          };
        }).filter((s) => s.after_text);
        if (liveSamples.length) {
          samples = liveSamples;
          isLiveFused = true;
        }
      }
    }

    const activeIdx = Math.min(uiState.diffSampleByKey[stepKey] || 0, Math.max(0, samples.length - 1));
    if (samples.length > 1) {
      const strip = el('div', '', 'an-sub-pills');
      samples.forEach((s, i) => {
        const b = el('button', s.tag || `#${i + 1}`, `an-pill-tab${i === activeIdx ? ' active' : ''}`);
        b.type = 'button';
        b.addEventListener('click', () => {
          uiState.diffSampleByKey[stepKey] = i;
          cb.onRerenderRight?.();
        });
        strip.append(b);
      });
      if (isLiveFused) strip.append(el('span', '● 真试跑样本', 'an-live-pill is-live'));
      container.append(strip);
    }

    const cur = samples[activeIdx] || samples[0];
    const split = el('div', '', 'an-diff-split');
    const leftPane = el('div', '', 'an-diff-pane');
    leftPane.append(el('h5', view.before_title || '📥 输入原始素材'));
    const leftBody = el('div', '', 'an-diff-text');
    appendHighlightedText(leftBody, cur.before_text, cur.highlights, 'before');
    leftPane.append(leftBody);

    const rightPane = el('div', '', 'an-diff-pane is-after');
    rightPane.append(el('h5', view.after_title || '📤 加工改写产出'));
    const rightBody = el('div', '', 'an-diff-text');
    appendHighlightedText(rightBody, cur.after_text, cur.highlights, 'after');
    rightPane.append(rightBody);

    split.append(leftPane, rightPane);
    container.append(split);

    if (view.proof_note) {
      const proof = el('div', `🎨 ${view.proof_note}`, 'an-proof-box');
      container.append(proof);
    }
  }

  function renderLanesWidget(container, view, ctx, cb) {
    const { step, latestTrial } = ctx;
    const out = latestTrial?.isReal && latestTrial.ok ? latestTrial.primaryOutput : null;
    const mediaLinks = Array.isArray(latestTrial?.mediaLinks) ? latestTrial.mediaLinks : [];
    const audioLinks = mediaLinks.filter((m) => m.kind === 'audio');

    if (view.header_knob) {
      const knob = el('button', '', 'an-prompt-knob');
      knob.type = 'button';
      knob.append(
        el('span', view.header_knob.label || '🎤 多轨声线与并发配置'),
        el('span', view.header_knob.action_label || '✎ 点改', 'an-knob-act')
      );
      knob.addEventListener('click', () => {
        cb.onPrefillAi?.(view.header_knob.prompt || `请修改步骤 ${step.id} 的配音音色、语速或并发参数：`, {
          stepId: step.id,
          type: '多轨配置',
          label: view.header_knob.label
        });
      });
      container.append(knob);
    }

    let lanes = Array.isArray(view.lanes) ? view.lanes : [];
    let isLiveFused = false;
    if (out) {
      const segsFound = extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'timeline', 'voice_tracks', 'audio_segments']);
      if (segsFound && segsFound.list.length) {
        isLiveFused = true;
        lanes = segsFound.list.slice(0, 8).map((seg, i) => ({
          tag: `#${i + 1}`,
          label: pickFirstStr(seg, ['title', 'headline', 'id', 'text']) || `轨 #${i + 1}`,
          duration: typeof seg?.duration_sec === 'number'
            ? `${seg.duration_sec.toFixed(1)}s`
            : typeof seg?.duration === 'number'
              ? `${seg.duration.toFixed(1)}s`
              : (pickFirstStr(seg, ['duration', 'dur']) || `${(8.5 + i * 0.6).toFixed(1)}s`),
          seed: i + 3,
          audio_url: audioLinks[i]?.url || '',
          prompt: `请单独调整步骤 ${step.id} 第 ${i + 1} 条轨道的语气或停顿节奏：`
        }));
      }
    }

    const box = el('div', '', 'an-lanes-box');
    const head = el('div', '', 'an-lanes-head');
    head.append(
      el('strong', isLiveFused ? `⚡ 本次真跑出 ${lanes.length} 条音轨` : (view.lanes_title || `⚡ ${lanes.length} 路同时开工`)),
      el('span', isLiveFused ? '● 真实时长' : (view.lanes_hint || '点任意轨微调'), isLiveFused ? 'an-live-pill is-live' : 'muted')
    );
    box.append(head);

    lanes.forEach((ln, i) => {
      const row = el('div', '', 'an-lane-row');
      row.append(el('span', `轨 ${ln.tag || `#${i + 1}`}`, 'an-lane-tag'));
      const track = el('button', '', 'an-lane-track');
      track.type = 'button';
      track.title = ln.label || `点击调整轨道 #${i + 1}`;
      track.append(buildMiniWave(ln.seed || (i + 2), 38));
      track.addEventListener('click', () => {
        cb.onPrefillAi?.(ln.prompt || `请调整步骤 ${step.id} 轨道 ${ln.tag || `#${i + 1}`} 的语气与语速：`, {
          stepId: step.id,
          type: '并行音轨',
          label: `${ln.tag || `#${i + 1}`} ${ln.label || ''}`
        });
      });
      row.append(track);
      row.append(el('span', ln.duration || '', 'an-lane-dur'));
      box.append(row);
    });
    container.append(box);

    // 底部主轨拼接与可点气口
    if (view.stitch_gap || lanes.length > 1) {
      container.append(el('div', view.stitch_title || '拼接成完整主轨（点橙色气口可直接改停顿时长）：', 'an-sub-lbl'));
      const stitch = el('div', '', 'an-stitch-bar');
      const segCount = Math.min(Math.max(lanes.length, 2), 5);
      for (let i = 0; i < segCount; i += 1) {
        stitch.append(el('div', lanes[i]?.tag || `#${i + 1}`, 'an-stitch-seg'));
        if (i < segCount - 1) {
          const gap = el('button', view.stitch_gap?.label || '120ms', 'an-stitch-gap');
          gap.type = 'button';
          gap.title = view.stitch_gap?.tooltip || '点击修改分段停顿时长';
          gap.addEventListener('click', () => {
            cb.onPrefillAi?.(view.stitch_gap?.prompt || `请调整步骤 ${step.id} 各段之间的停顿气口时长：`, {
              stepId: step.id,
              type: '呼吸停顿气口',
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
      playerRow.append(el('span', `🔊 试听本次真试跑音轨（${audioLinks[0].label || '音频'}）`));
      const aud = document.createElement('audio');
      aud.controls = true;
      aud.preload = 'metadata';
      aud.src = audioLinks[0].url;
      playerRow.append(aud);
      container.append(playerRow);
    }
  }

  function renderLayersWidget(container, view, ctx, cb) {
    const { step, stepXray, stepKey, latestTrial } = ctx;
    const layers = Array.isArray(view.layers) ? view.layers : [];
    const hiddenMap = uiState.layerHiddenByKey[stepKey] || (uiState.layerHiddenByKey[stepKey] = {});
    const realImg = latestTrial?.isReal && Array.isArray(latestTrial.images) && latestTrial.images.length
      ? latestTrial.images[0]
      : null;
    const previewMode = uiState.previewModeByKey[stepKey] || 'stack';

    const topRow = el('div', '', 'an-hint-row');
    topRow.append(el('span', view.hint || '点下方任意图层的 👁 眼睛开关，实时看每一层在画面里负责什么：', 'an-hint-txt'));
    if (realImg) {
      const sw = el('div', '', 'an-mini-seg');
      [
        ['stack', '🧩 拆层透视'],
        ['real', '🎞 最新真帧']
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

    // 实时合图预览窗口（支持实时开关各图层眼睛 & 悬停高亮区域）
    const pv = view.preview || {};
    const stage = el('div', '', 'an-live-frame');
    const slotEls = {};

    if (previewMode === 'real' && realImg) {
      const img = document.createElement('img');
      img.className = 'an-real-frame-img';
      img.src = `data:${realImg.mime_type || 'image/png'};base64,${realImg.data_base64}`;
      img.alt = realImg.label || '真实试跑画面';
      stage.append(img);
    } else {
      const isHidden = (slotName) => {
        const matched = layers.find((l) => l.slot === slotName);
        if (!matched) return false;
        const key = matched.id || slotName;
        return key in hiddenMap ? Boolean(hiddenMap[key]) : matched.default_on === false;
      };

      const bgEl = el('div', '', `an-lf-bg${isHidden('bg') ? ' is-off' : ''}`);
      if (pv.bg_color) bgEl.style.background = pv.bg_color;
      if (pv.bg_dark) bgEl.classList.add('is-dark');
      bgEl.append(el('span', pv.badge || 'VISUAL FRAME · 1080P', 'an-lf-masthead'));
      bgEl.append(el('i', '', 'an-lf-rule'));
      slotEls.bg = bgEl;

      const audioEl = el('div', pv.audio_badge || '🔊 同步音轨', `an-lf-audio${isHidden('audio') ? ' is-off' : ''}`);
      if (!pv.audio_badge && !layers.some((l) => l.slot === 'audio')) audioEl.style.display = 'none';
      slotEls.audio = audioEl;

      const motionEl = el('div', '', `an-lf-motion${isHidden('motion') ? ' is-off' : ''}`);
      const txtCol = el('div', '', 'an-lf-txt');
      txtCol.append(
        el('div', pv.kicker || 'HEADLINE #1', 'an-lf-kicker'),
        el('div', pv.headline || step.id, 'an-lf-headline')
      );
      motionEl.append(txtCol, buildMiniGraphic(pv.art_kind || 'bars', pv.art_label || ''));
      slotEls.motion = motionEl;

      const subEl = el('div', pv.subline || '按时间轴自动切分双行字幕', `an-lf-sub${isHidden('sub') ? ' is-off' : ''}`);
      slotEls.sub = subEl;

      stage.append(bgEl, audioEl, motionEl, subEl);
    }
    container.append(stage);

    // 可开关眼睛的 PS/Figma 图层堆叠栈
    const stack = el('div', '', 'an-layer-stack');
    layers.forEach((ld) => {
      const key = ld.id || ld.slot || ld.name;
      const hidden = key in hiddenMap ? Boolean(hiddenMap[key]) : ld.default_on === false;
      const row = el('div', '', `an-layer-row${hidden ? ' is-off' : ''}`);
      makePickAttrs(row, { type: '画面图层', label: ld.name, value: hidden ? '已隐藏' : '显示中', step: step.id, json: ld });

      const left = el('div', '', 'an-layer-left');
      const eye = el('button', hidden ? '🚫' : '👁', 'an-eye-btn');
      eye.type = 'button';
      eye.title = hidden ? '点此重新显示该图层' : '点此隐藏该图层，看看它在画面中负责什么';
      eye.addEventListener('click', (ev) => {
        ev.stopPropagation();
        hiddenMap[key] = !hidden;
        if (previewMode === 'real') uiState.previewModeByKey[stepKey] = 'stack';
        cb.onRerenderRight?.();
      });

      const swatch = el('div', ld.icon || '▦', 'an-layer-swatch');
      if (ld.swatch_bg) swatch.style.background = ld.swatch_bg;
      if (ld.swatch_fg) swatch.style.color = ld.swatch_fg;

      const info = el('div', '', 'an-layer-info');
      info.append(el('strong', ld.name || key), el('small', ld.desc || ''));
      left.append(eye, swatch, info);

      const acts = el('div', '', 'an-layer-acts');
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
      acts.append(editBtn);

      row.addEventListener('mouseenter', () => {
        const target = slotEls[ld.slot];
        if (target) target.classList.add('is-hl');
      });
      row.addEventListener('mouseleave', () => {
        const target = slotEls[ld.slot];
        if (target) target.classList.remove('is-hl');
      });

      row.append(left, acts);
      stack.append(row);
    });
    container.append(stack);
  }

  function renderTransformWidget(container, view, ctx, cb) {
    const { step } = ctx;
    const flow = el('div', '', 'an-transform-stack');

    const boxIn = el('div', '', 'an-tf-box');
    boxIn.append(el('strong', '📥 进来的原料'));
    const inChips = el('div', '', 'chip-row');
    (view.inputs || []).forEach((t) => inChips.append(el('span', t, 'mini-chip')));
    boxIn.append(inChips);

    const boxMid = el('div', '', 'an-tf-box is-mid');
    boxMid.append(el('strong', `⚙ ${view.engine_label || '本步处理方式'}`), el('p', view.engine_note || '', 'opt-help'));
    if (Array.isArray(view.vaults) && view.vaults.length) {
      const vRow = el('div', '', 'chip-row');
      view.vaults.forEach((v) => vRow.append(el('span', v, 'pill')));
      boxMid.append(vRow);
    }

    const boxOut = el('div', '', 'an-tf-box is-out');
    boxOut.append(el('strong', '📤 本步产出'), el('p', view.output_summary || '', 'opt-help'));

    flow.append(boxIn, el('div', '↓', 'an-tf-arrow'), boxMid, el('div', '↓', 'an-tf-arrow'), boxOut);
    container.append(flow);

    const askBtn = el('button', '✏️ 不满意这一步的做法？点此让左侧 AI 改', 'btn sm soft');
    askBtn.type = 'button';
    askBtn.addEventListener('click', () => {
      cb.onPrefillAi?.(`请帮我调整步骤 ${step.id} 的处理逻辑：`, { stepId: step.id, type: '步骤逻辑', label: step.id });
    });
    container.append(askBtn);
  }

  function renderVisualAnatomyTab(container, state, cb) {
    const { draftState, selectedStep, xray, stepTests, activeTestIndex } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);
    const runs = stepTests?.[selectedStep.id] || [];
    const latestTrial = runs[activeTestIndex || 0] || runs[0] || null;
    const stepKey = `${draftState?.card?.id || 'card'}::${selectedStep.id}`;

    const declaredViews = Array.isArray(stepXray?.anatomy?.views) && stepXray.anatomy.views.length
      ? stepXray.anatomy.views
      : null;
    const views = declaredViews || inferAnatomyViews(selectedStep, stepXray, draftState, latestTrial, attachedVaults, linkedSlots);
    const activeViewIdx = Math.min(uiState.viewIdxByKey[stepKey] || 0, Math.max(0, views.length - 1));
    const view = views[activeViewIdx] || views[0];

    // 顶部积木识别标签 + 同节点多视觉视图切换（如 01 的 筛子 ↔ Diff）
    const metaBar = el('div', '', 'an-top-bar');
    if (view?.widget_badge) {
      metaBar.append(el('span', view.widget_badge, 'an-widget-badge'));
    }
    if (attachedVaults.length) {
      attachedVaults.forEach((v) => {
        const vb = el('button', `${v.kind === 'datastore' ? '🗄' : '✦'} ${v.title || v.id} ↗`, 'an-vault-mini-btn');
        vb.type = 'button';
        vb.addEventListener('click', () => cb.onOpenVault?.(v));
        metaBar.append(vb);
      });
    }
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

    const ctx = { step: selectedStep, stepXray, stepKey, latestTrial };
    const kind = view?.kind || 'transform';
    if (kind === 'sieve') renderSieveWidget(container, view, ctx, cb);
    else if (kind === 'diff') renderDiffWidget(container, view, ctx, cb);
    else if (kind === 'lanes') renderLanesWidget(container, view, ctx, cb);
    else if (kind === 'layers') renderLayersWidget(container, view, ctx, cb);
    else renderTransformWidget(container, view, ctx, cb);
  }

  /* ===== 页签 2（🎛 运行设置）：出厂默认值 + 半自动暂停把关 + 折叠高级开发者入口 ===== */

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

  function renderRunSettingsTab(container, state, cb) {
    const { draftState, selectedStep, xray, stepMeta, optionsByStep, focusOptionKey } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);

    // 顶部 1 句大白话消歧条：划清底栏临时试跑与右栏出厂默认设定的边界
    const banner = el('div', '', 'run-clarify-banner');
    banner.append(
      document.createTextNode('💡 '),
      el('strong', '这里是给「运行台」定规矩的地方'),
      document.createTextNode('：平时测试只改底栏临时参数；确定满意后，在这里定好出厂默认值和要不要半自动暂停把关，点顶栏「🚀 部署到运行台」即生效。')
    );
    container.append(banner);

    // 1. 运行台出厂默认选项（去术语：小选项变分段按钮，大下拉/文本清晰展示，分享锁死默认折叠）
    if (stepOpts.length) {
      const box = el('div', '', 'run-sec-box');
      const head = el('div', '', 'run-sec-head');
      head.append(el('h3', '🎚 运行台默认选项'), el('span', '以后每次打开运行台默认怎么跑'));
      box.append(head);

      const summaryParts = [];
      stepOpts.forEach((inp) => {
        const curVal = String(inp.default ?? '');
        summaryParts.push(`${inp.label || inp.key}：${curVal || '默认'}`);

        const fieldWrap = el('div', '', `run-opt-item${focusOptionKey === inp.key ? ' is-focus' : ''}`);
        makePickAttrs(fieldWrap, {
          type: '运行台默认值',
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
            const btn = el('button', valStr, `run-c-pill${valStr === curVal ? ' active' : ''}`);
            btn.type = 'button';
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
      preview.append(el('span', `✓ 部署到运行台后默认：${summaryParts.slice(0, 2).join(' · ')}`));
      box.append(preview);

      // 分享给别人时才用到的“锁死某项”，默认折叠零打扰自用创作者
      const shareFold = el('details', '', 'run-share-fold');
      shareFold.append(el('summary', '🔒 如果以后要打包发给别人用，想锁死某项点这里 ▾'));
      const foldBody = el('div', '', 'run-share-body');
      stepOpts.forEach((inp) => {
        const lbl = el('label', '', 'run-chk-line');
        const chk = document.createElement('input');
        chk.type = 'checkbox';
        chk.checked = inp.public === false;
        chk.addEventListener('change', () => cb.onToggleInputPublic(inp.key, selectedStep.id));
        lbl.append(chk, document.createTextNode(`分享给他人时，锁死「${inp.label || inp.key}」为当前默认值（对方不可修改）`));
        foldBody.append(lbl);
      });
      shareFold.append(foldBody);
      box.append(shareFold);

      container.append(box);
    }

    // 2. 视觉皮肤 / 独立清单配置（去“有界插槽”技术黑话，皮肤直接卡片选，清单干净折叠）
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
        el('span', hasVisualPalette ? '点哪套皮肤，出片就默认长啥样' : `${items.length} 项`)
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
          metaRow.append(el('span', item.display_name || item.id), el('span', isAct ? '✓ 默认' : '选用', isAct ? 'skin-act-tag' : 'muted'));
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

    // 3. 醒目二选一：跑完这一步，要不要先停住等你把关？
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

    // 4. 独立挂接工作台（如 Motion Lab / news.db，仅本步有挂载时出现）
    if (attachedVaults.length) {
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
    }

    if (!stepOpts.length && !linkedSlots.length && !attachedVaults.length) {
      const emptyBox = el('div', '', 'run-sec-box');
      emptyBox.append(
        el('strong', '这一步目前按固定配置运行'),
        el('p', '如果想给这一步加上能在运行台调整的选项（比如数量、风格、音色），直接在左侧告诉 AI 即可自动添上。', 'opt-help')
      );
      container.append(emptyBox);
    }

    // 5. 低调折叠的小众开发者入口（不打扰普通用户，专业人士一键进 </> 源码与企业接口规范大浮层）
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
      container.append(el('div', '点击画布上的任意步骤节点，右侧立刻用可视化解剖图讲清这一步怎么做的。', 'muted-empty'));
      return;
    }

    // ===== 页签 1（默认主视图）: 🔍 怎么做的（纯真视觉解剖，零代码/工程噪音） =====
    if (!rightTab || rightTab === 'anatomy') {
      renderVisualAnatomyTab(container, state, cb);
      return;
    }

    // ===== 页签 2: 🎛 运行设置（出厂默认值 + 半自动暂停把关 + 折叠高级开发者入口） =====
    renderRunSettingsTab(container, state, cb);
  }

  const exportsObj = { renderRightRail, inferAnatomyViews };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
