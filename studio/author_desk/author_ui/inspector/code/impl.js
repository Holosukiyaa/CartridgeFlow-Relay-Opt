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

  function makePickAttrs(node, { type, label, value, step, hint, json }) {
    if (type) node.dataset.pickType = type;
    if (label) node.dataset.pickLabel = label;
    if (value !== undefined) node.dataset.pickValue = String(value);
    if (step) node.dataset.pickStep = step;
    if (hint) node.dataset.pickHint = hint;
    if (json !== undefined) node.dataset.pickJson = typeof json === 'string' ? json : JSON.stringify(json);
  }

  function createAccordion(title, countText, openDefault) {
    const details = el('details', '', 'acc-card');
    details.open = Boolean(openDefault);
    const sum = el('summary');
    const left = el('span', '', 'acc-left');
    left.append(el('span', '▸', 'acc-caret'), el('span', title));
    if (countText) left.append(el('span', countText, 'acc-cnt'));
    sum.append(left);
    const body = el('div', '', 'acc-body');
    details.append(sum, body);
    return { details, body };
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
      if (ld.code_anchor?.file || ld.code_anchor?.symbol) {
        const codeBtn = el('button', '</>', 'btn xs soft');
        codeBtn.type = 'button';
        codeBtn.title = `追溯该图层实现代码：${ld.code_anchor.file || ''} ${ld.code_anchor.symbol || ''}`;
        codeBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onOpenNodeCodeEntry?.({
            step,
            stepXray,
            file: ld.code_anchor.file,
            symbol: ld.code_anchor.symbol,
            lineHint: ld.code_anchor.line_hint,
            anchorLabel: ld.name
          });
        });
        acts.append(codeBtn);
      }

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

  /**
   * 单节点专业代码与企业接口规范专属入口卡片（常驻真视觉解剖底部，零打扰普通用户，专业/企业用户一键直达代码与接口对齐）
   */
  function renderNodeCodeEntryCard(container, step, stepXray, cb) {
    const ce = stepXray?.code_entry || {};
    const src = stepXray?.source || null;
    const file = ce.file || src?.file || '';
    const symbol = ce.symbol || src?.symbol || stepXray?.tool_name || step.tool;
    const startLine = ce.start_line || src?.start_line || null;
    const endLine = ce.end_line || src?.end_line || null;
    const anchors = Array.isArray(ce.anchors) ? ce.anchors : [];
    const spec = ce.interface_spec && typeof ce.interface_spec === 'object' ? ce.interface_spec : null;

    const card = el('div', '', 'an-code-portal');
    const head = el('div', '', 'an-code-portal-head');
    const titleWrap = el('div', '', 'an-code-portal-title');
    titleWrap.append(
      el('strong', '</> 单节点专业代码与接口规范入口'),
      el('span', spec ? '🔌 含企业接口规范' : '源码追溯', `an-code-badge${spec ? ' is-spec' : ''}`)
    );
    head.append(titleWrap);
    card.append(head);

    const locText = file
      ? `${file} · ${symbol}${startLine ? ` (L${startLine}${endLine ? `-L${endLine}` : ''})` : ''}`
      : `工具绑定：${ce.tool_binding?.role || 'role'}.${ce.tool_binding?.name || step.tool}（尚无本地脚本文件）`;
    card.append(el('div', locText, 'an-code-loc'));

    if (anchors.length) {
      const anchorBar = el('div', '', 'an-anchor-row');
      anchors.slice(0, 6).forEach((a) => {
        const chip = el(
          'button',
          `${a.label || a.symbol}${a.start_line ? ` · L${a.start_line}` : ''}`,
          'an-anchor-chip'
        );
        chip.type = 'button';
        chip.title = a.note || `跳转到 ${a.file || file}:${a.symbol}`;
        chip.addEventListener('click', () => {
          cb.onOpenNodeCodeEntry?.({
            step,
            stepXray,
            file: a.file || file,
            symbol: a.symbol,
            lineHint: a.start_line,
            anchorLabel: a.label || a.symbol
          });
        });
        anchorBar.append(chip);
      });
      card.append(anchorBar);
    }

    const actRow = el('div', '', 'an-code-portal-acts');
    const openBtn = el('button', '</> 查看源码与接口规范 ↗', 'btn sm primary');
    openBtn.type = 'button';
    openBtn.addEventListener('click', () => {
      cb.onOpenNodeCodeEntry?.({
        step,
        stepXray,
        file: file || 'card.json',
        symbol,
        lineHint: startLine,
        anchorLabel: symbol
      });
    });

    const alignBtn = el('button', '🤖 对齐企业接口', 'btn sm soft');
    alignBtn.type = 'button';
    alignBtn.title = '把当前节点的代码位置与接口契约带给左侧 AI，按你们公司接口/鉴权规范精准对齐';
    alignBtn.addEventListener('click', () => {
      const locRef = ce.abs_path
        ? `${ce.abs_path}${startLine ? `:L${startLine}-L${endLine || startLine}` : ''}`
        : (file || step.id);
      cb.onPrefillAi?.(
        `请帮我按企业接口规范对齐步骤「${step.id}」（代码入口：${locRef}，函数 ${symbol}）。我需要对齐的接口地址、鉴权方式与入出参字段规范如下：`,
        {
          stepId: step.id,
          type: '单节点代码与接口契约',
          label: `${step.id} · ${symbol}`,
          json: {
            step_id: step.id,
            code_entry: ce,
            output_contract: stepXray?.output_contract || null
          }
        }
      );
    });

    actRow.append(openBtn, alignBtn);
    card.append(actRow);
    container.append(card);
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

    // 底部常驻：单节点专业代码与企业接口规范专属入口
    renderNodeCodeEntryCard(container, selectedStep, stepXray, cb);
  }

  /* ===== 原有 Tab 2（参数与外挂仓）& Tab 3（源码与契约） ===== */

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

  function renderGenericSlotSection(container, slot, draftState, stepId, cb) {
    const items = Array.isArray(slot.items) ? slot.items : [];
    const hasVisualPalette = Array.isArray(slot.rgb_keys) && slot.rgb_keys.length > 0 && items.some((it) => {
      const c = it.content || {};
      return Array.isArray(c.bg_top) && Array.isArray(c.bg_bottom);
    });

    const acc = createAccordion(`有界插槽 · ${slot.title}`, `${items.length} 项`, true);
    if (slot.description) acc.body.append(el('p', slot.description, 'opt-help'));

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
          type: `插槽 · ${slot.id}`,
          label: item.display_name || item.id,
          value: isAct ? '当前默认' : item.id,
          step: stepId,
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
      acc.body.append(grid);
    }

    if (items.length) {
      const detWrap = el('details', '', 'raw-json');
      detWrap.open = !hasVisualPalette;
      detWrap.append(el('summary', `查看插槽条目明细与 JSON（${items.length} 项）`));
      const inner = el('div', '', 'acc-body');
      const chipBar = el('div', '', 'chip-row');
      const previewHost = el('div', '', 'recipe-fields-stack');
      const showItem = (item, activeBtn) => {
        for (const b of chipBar.querySelectorAll('button')) b.classList.remove('active');
        if (activeBtn) activeBtn.classList.add('active');
        previewHost.replaceChildren();
        const sw = renderSlotSwatches(item.content, slot.rgb_keys);
        if (sw) previewHost.append(sw);
        previewHost.append(el('pre', JSON.stringify(item.content, null, 2)));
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
      acc.body.append(detWrap);
    }

    if (slot.vibe_guidance) {
      acc.body.append(el('div', `扩展指引：${slot.vibe_guidance}`, 'xray-guidance'));
    }
    container.append(acc.details);
  }

  function renderVibeContractSection(container, step, stepXray, draftState, cb) {
    const acc = createAccordion('AI 现场生成口 · 契约与边界', 'vibe', true);
    makePickAttrs(acc.details, {
      type: 'AI 现场生成口',
      label: stepXray.label || step.id,
      value: 'vibe',
      step: step.id,
      hint: stepXray.vibe_guidance || stepXray.summary || '',
      json: { step_id: step.id, output_contract: stepXray.output_contract || null, vibe_guidance: stepXray.vibe_guidance || '' }
    });

    if (stepXray.vibe_guidance) {
      const quote = el('div', '', 'editorial-quote');
      quote.append(el('small', '本步骤自由度边界指引（来自 slots.json）'), el('p', stepXray.vibe_guidance));
      acc.body.append(quote);
    }

    if (stepXray.output_contract) {
      const keys = stepXray.output_contract.required_top_keys || [];
      if (keys.length) {
        const kWrap = el('div', '', 'rf-block');
        kWrap.append(el('strong', '运行期强校验必填字段', 'rf-sub-lbl'));
        const row = el('div', '', 'chip-row');
        keys.forEach((k) => row.append(el('span', k, 'mini-chip')));
        kWrap.append(row);
        acc.body.append(kWrap);
      }
      const det = el('details', '', 'raw-json');
      det.append(
        el('summary', '查看完整输出契约声明（output_contract）'),
        el('pre', JSON.stringify(stepXray.output_contract, null, 2))
      );
      acc.body.append(det);
    }

    const noteBlk = el('div', '', 'field');
    noteBlk.append(el('label', '给运行期 AI 的补充业务要求（写入交付包，不扩大权限）'));
    const ta = document.createElement('textarea');
    ta.className = 'ctrl';
    ta.rows = 3;
    ta.value = draftState.steward_note || '';
    ta.placeholder = '例如：强调某项风格要求或输出注意事项…';
    ta.addEventListener('change', () => cb.onUpdateDraftMeta({ stewardNote: ta.value }));
    noteBlk.append(ta);
    acc.body.append(noteBlk);

    container.append(acc.details);
  }

  function renderGateCardCompact(container, state, cb) {
    const { draftState, selectedStep, stepMeta } = state;
    const gate = draftState.gates?.[selectedStep.id];
    if (!gate) return;
    const title = stepMeta?.[selectedStep.id]?.title || selectedStep.id;

    const acc = createAccordion('运行期停顿确认口', gate.enabled ? '✋ 已开启' : '⚡ 自动直通', Boolean(gate.enabled));
    const toggleCard = el('div', '', `gate-toggle-card${gate.enabled ? ' on' : ''}`);
    makePickAttrs(toggleCard, {
      type: '运行期干预口',
      label: `${title} · ${gate.label}`,
      value: gate.enabled ? '已开启' : '全自动直通',
      step: selectedStep.id,
      hint: '决定运行到此步结束时是否暂停让你介入确认或微调。',
      json: gate
    });
    const txt = el('div');
    txt.append(
      el('strong', gate.enabled ? `✋ 跑完「${title}」暂停等我确认` : '⚡ 跑完本步自动流向下一节点'),
      el('p', gate.enabled
        ? '运行台执行完这一步后会暂停，按下方勾选权限让你筛选或改写后再继续。'
        : '默认不打断流程；如果你想在这步人工把关（如先挑新闻再出片），点此开启。')
    );
    const sw = el('button', gate.enabled ? '已开启' : '未开启', `opt-switch-btn ${gate.enabled ? 'pub' : 'fix'}`);
    sw.type = 'button';
    toggleCard.append(txt, sw);
    toggleCard.addEventListener('click', () => cb.onToggleGate(selectedStep.id));
    acc.body.append(toggleCard);

    if (gate.enabled) {
      const permSec = el('div', '', 'recipe-fields-stack');
      (gate.perms || []).forEach((p, idx) => {
        const row = el('label', '', 'perm-row');
        const info = el('div');
        info.append(el('strong', p.label), el('small', p.desc));
        const chk = document.createElement('input');
        chk.type = 'checkbox';
        chk.checked = Boolean(p.on);
        chk.addEventListener('change', () => cb.onToggleGatePerm(selectedStep.id, idx, chk.checked));
        row.append(info, chk);
        permSec.append(row);
      });
      acc.body.append(permSec);

      const toBlk = el('div', '', 'field');
      toBlk.append(el('label', '长时间未操作时的默认策略'));
      const toSel = document.createElement('select');
      toSel.className = 'ctrl';
      ['10 分钟无操作自动继续', '一直等待确认后再继续', '超时中止本次运行并留证', '自动流转（不停顿）'].forEach((val) => {
        const o = el('option', val); o.value = val; toSel.append(o);
      });
      if (![...toSel.options].some((o) => o.value === gate.timeoutPolicy)) {
        const extra = el('option', gate.timeoutPolicy); extra.value = gate.timeoutPolicy; toSel.append(extra);
      }
      toSel.value = gate.timeoutPolicy;
      toSel.addEventListener('change', () => cb.onChangeGateTimeout(selectedStep.id, toSel.value));
      toBlk.append(toSel);
      acc.body.append(toBlk);
    }
    container.append(acc.details);
  }

  function renderRightRail(container, state, cb) {
    const { draftState, selectedStep, xray, stepMeta, optionsByStep, rightTab, focusOptionKey } = state;
    if (!draftState || !selectedStep) {
      container.append(el('div', '点击画布上的任意步骤节点，右侧立刻用可视化解剖图讲清这一步怎么做的。', 'muted-empty'));
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const freedom = meta.freedom || stepXray?.freedom || 'locked';
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);

    // ===== Tab 1（默认主视图）: 🔍 真视觉解剖 =====
    if (!rightTab || rightTab === 'anatomy') {
      renderVisualAnatomyTab(container, state, cb);
      return;
    }

    // ===== Tab 2: 🎛 参数与外挂仓 =====
    if (rightTab === 'tune' || rightTab === 'design' || rightTab === 'gate') {
      if (attachedVaults.length) {
        const vAcc = createAccordion('挂接的无生命周期松管仓', `${attachedVaults.length} 个`, true);
        attachedVaults.forEach((v) => {
          const isDs = v.kind === 'datastore';
          const card = el('div', '', 'opt-card');
          const top = el('div', '', 'opt-top');
          top.append(
            el('strong', `${isDs ? '🗂 ' : '✦ '}${v.title || v.id}`),
            el('span', '无生命周期 · 松管', 'pill')
          );
          card.append(top);
          if (v.description) card.append(el('p', v.description, 'opt-help'));
          const openBtn = el('button', isDs ? '查看素材仓说明 ↗' : '打开实时交互工作台 ↗', 'btn primary sm');
          openBtn.type = 'button';
          openBtn.addEventListener('click', () => cb.onOpenVault?.(v));
          card.append(openBtn);
          vAcc.body.append(card);
        });
        container.append(vAcc.details);
      }

      if (stepOpts.length) {
        const acc = createAccordion('本步运行可调项', `${stepOpts.length} 项`, true);
        stepOpts.forEach((inp) => {
          const card = el('div', '', `opt-card${focusOptionKey === inp.key ? ' is-focus' : ''}`);
          makePickAttrs(card, {
            type: '可调项',
            label: inp.label || inp.key,
            value: String(inp.default ?? ''),
            step: selectedStep.id,
            hint: `运行参数 ${inp.key}`,
            json: inp
          });
          const top = el('div', '', 'opt-top');
          top.append(el('strong', inp.label || inp.key), el('span', inp.key, 'mono-step-id'));
          card.append(top);

          let ctrl;
          if (Array.isArray(inp.choices) && inp.choices.length) {
            ctrl = document.createElement('select');
            ctrl.className = 'ctrl';
            inp.choices.forEach((ch) => { const o = el('option', String(ch)); o.value = String(ch); ctrl.append(o); });
            ctrl.value = String(inp.default ?? inp.choices[0]);
            ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
          } else {
            ctrl = document.createElement('input');
            ctrl.type = 'text';
            ctrl.className = 'ctrl';
            ctrl.value = String(inp.default ?? '');
            ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
          }
          card.append(ctrl);

          const shareRow = el('div', '', 'opt-share-row');
          const lbl = document.createElement('label');
          const chk = document.createElement('input');
          chk.type = 'checkbox';
          chk.checked = inp.public === false;
          chk.addEventListener('change', () => cb.onToggleInputPublic(inp.key, selectedStep.id));
          lbl.append(chk, document.createTextNode('分享给他人时锁定此默认值'));
          shareRow.append(lbl, el('span', inp.public === false ? '🔒 分享时隐藏' : '运行台可调'));
          card.append(shareRow);

          acc.body.append(card);
        });
        container.append(acc.details);
      }

      linkedSlots.forEach((slot) => renderGenericSlotSection(container, slot, draftState, selectedStep.id, cb));
      renderGateCardCompact(container, state, cb);

      if (!stepOpts.length && !linkedSlots.length && !attachedVaults.length) {
        const hint = el('div', '', 'opt-card');
        hint.append(
          el('strong', '这一步目前按固定配方自动执行'),
          el('p', '如果你想给这一步增加新的可调参数（比如语气、模板或数量），直接在左侧告诉 AI 即可自动帮你加上。', 'opt-help')
        );
        container.append(hint);
      }
      return;
    }

    // ===== Tab 3: ⚙ 源码与契约 =====
    renderNodeCodeEntryCard(container, selectedStep, stepXray, cb);

    if (freedom === 'vibe' && stepXray) {
      renderVibeContractSection(container, selectedStep, stepXray, draftState, cb);
    }

    const structAcc = createAccordion('内部源码透视（X-Ray）与步骤结构', selectedStep.tool, true);
    if (stepXray) {
      const infoCard = el('div', '', 'xray-mini-box');
      infoCard.append(
        el('div', stepXray.summary || '', 'xray-summary'),
        el('div', `自由度边界：${stepXray.label || freedom} · ${stepXray.vibe_guidance || '遵循卡带契约边界'}`, 'xray-guidance')
      );
      if (stepXray.source?.snippet) {
        const src = stepXray.source;
        const srcDet = el('details', '', 'raw-json');
        srcDet.open = true;
        srcDet.append(
          el('summary', `源码：${src.file} · L${src.start_line}-L${src.end_line} (${src.symbol})`),
          el('pre', src.snippet)
        );
        infoCard.append(srcDet);
      }
      structAcc.body.append(infoCard);
    }

    const steps = draftState.card.steps || [];
    const idx = steps.indexOf(selectedStep);
    const toolAliases = Object.keys(draftState.card.tools || {});

    const editGrid = el('div', '', 'recipe-fields-stack');
    const fId = el('div', '', 'field');
    fId.append(el('label', '步骤 ID（英文标识）'));
    const idIn = document.createElement('input');
    idIn.className = 'ctrl';
    idIn.value = selectedStep.id;
    idIn.addEventListener('change', () => cb.onRenameStep(selectedStep, idIn.value.trim()));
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
    toolSel.value = selectedStep.tool;
    toolSel.addEventListener('change', () => cb.onChangeTool(selectedStep, toolSel.value));
    fTool.append(toolSel);

    const fDep = el('div', '', 'field');
    fDep.append(el('label', '上游依赖步骤'));
    const depSel = document.createElement('select');
    depSel.className = 'ctrl';
    const noneOpt = el('option', '无上游步骤依赖'); noneOpt.value = ''; depSel.append(noneOpt);
    steps.forEach((other) => {
      if (other === selectedStep) return;
      const o = el('option', `依赖：${other.id}`); o.value = other.id; depSel.append(o);
    });
    depSel.value = Object.values(selectedStep.args || {}).find((v) => v && Object.hasOwn(v, 'step'))?.step || '';
    depSel.addEventListener('change', () => cb.onChangeDep(selectedStep, depSel.value));
    fDep.append(depSel);

    const actRow = el('div', '', 'studio-footer-sub');
    const addStepBtn = el('button', '+ 新增下游步骤', 'btn sm soft');
    addStepBtn.type = 'button';
    addStepBtn.addEventListener('click', () => cb.onAddDownstreamStep());
    const delBtn = el('button', '删除当前步骤', 'btn sm danger-soft');
    delBtn.type = 'button';
    delBtn.disabled = steps.length <= 1;
    delBtn.addEventListener('click', () => cb.onDeleteStep(idx));
    actRow.append(addStepBtn, delBtn);

    editGrid.append(fId, fTool, fDep, actRow);
    structAcc.body.append(editGrid);
    container.append(structAcc.details);

    const gate = draftState.gates?.[selectedStep.id];
    if (gate) {
      const jsonDet = el('details', '', 'raw-json');
      jsonDet.append(
        el('summary', '干预口契约 JSON（intervention_gate）'),
        el('pre', JSON.stringify({
          step_id: selectedStep.id,
          enabled: gate.enabled,
          label: gate.label,
          allowed_actions: (gate.perms || []).filter((p) => p.on).map((p) => p.key),
          timeout_policy: gate.timeoutPolicy
        }, null, 2))
      );
      container.append(jsonDet);
    }
  }

  const exportsObj = { renderRightRail, inferAnatomyViews };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
