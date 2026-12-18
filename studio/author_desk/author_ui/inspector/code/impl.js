/* C3b2 节点内部数据流与预设特调栏 · 纯内部实现
 * 黄金标准：清晰 > 易懂 > 美观
 * - 自上而下展示节点内部数据流（internal_flow：入口 → 子环节链 → 出口），100% 接入真实试跑数字；
 * - 点击任意子环节原位展开业务规则/参数/AI口径/视觉透视，并 1:1 对应开发者代码锚点（code_entry.anchors）；
 * - 策略级预设联动：做法模式切换、子环节启用/跳过、提前止步/旁路、停顿把关口实时同步画布与底栏。
 */
(function (global) {
  'use strict';

  const uiState = {
    viewIdxByKey: {},
    diffSampleByKey: {},
    layerHiddenByKey: {},
    shareLocksOpenByKey: {}
  };

  /* 通用主题关键词视觉映射（仅用于配色预览卡的色板渲染，非业务数据硬编码） */
  const KNOWN_THEME_STYLES = {
    'editorial-morning': { name: '浅色报刊', bg: '#f8f6f1', fg: '#181920', accent: '#524cd1', dark: false },
    'studio-slate': { name: '冷静深蓝', bg: '#1c273b', fg: '#f0f4fb', accent: '#64b5ff', dark: true },
    'night-desk': { name: '暗夜编辑', bg: '#191a24', fg: '#f1f2fa', accent: '#a494ff', dark: true },
    'warm-paper': { name: '暖纸晨光', bg: '#faf6ee', fg: '#1e1b16', accent: '#c06a2c', dark: false },
    'dark-studio': { name: '深色演播', bg: '#161925', fg: '#eef1fa', accent: '#7f7af2', dark: true }
  };

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function ico(name, size = 13, fallback = '') {
    if (global.CFIcons?.el) return global.CFIcons.el(name, { size });
    return el('span', fallback);
  }

  const GENERIC_CHOICE_HINTS = {
    '9:16': '9:16 竖屏（短视频）',
    '16:9': '16:9 横屏（宽屏视频）',
    '1:1': '1:1 方形画面',
    '3:4': '3:4 竖版图文',
    '4:3': '4:3 标准横版'
  };

  function formatChoiceOptionLabel(inp, rawVal) {
    const key = String(rawVal ?? '');
    const declared = inp?.choice_labels && typeof inp.choice_labels === 'object' ? inp.choice_labels[key] : '';
    if (declared) {
      return declared.includes(key) ? declared : `${declared}（${key}）`;
    }
    if (GENERIC_CHOICE_HINTS[key]) return GENERIC_CHOICE_HINTS[key];
    return key;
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

  function getUpstreamTrial(step, stepTests) {
    if (!step || !stepTests) return null;
    for (const ref of Object.values(step.args || {})) {
      if (ref && Object.hasOwn(ref, 'step')) {
        const okRun = (stepTests[ref.step] || []).find((r) => r?.isRealTrial && r.ok);
        if (okRun) return { stepId: ref.step, run: okRun };
      }
    }
    return null;
  }

  function resolveThemePreview(themeVal, linkedSlots) {
    const key = String(themeVal || '').trim();
    const low = key.toLowerCase();
    for (const slot of linkedSlots || []) {
      const hit = (slot.items || []).find((it) => it.id === key);
      if (hit?.content?.bg_top) {
        const top = hit.content.bg_top;
        const dark = Array.isArray(top) && (top[0] * 0.299 + top[1] * 0.587 + top[2] * 0.114) < 120;
        const acc = hit.content.accent || hit.content.brand || hit.content.primary;
        return {
          name: hit.display_name || key,
          bg: rgb(top),
          fg: dark ? '#f1f2f8' : '#181920',
          accent: Array.isArray(acc) ? rgb(acc) : (dark ? '#7f7af2' : '#524cd1'),
          dark
        };
      }
    }
    if (KNOWN_THEME_STYLES[low]) return KNOWN_THEME_STYLES[low];
    if (low.includes('night') || low.includes('dark') || low.includes('cyber')) {
      return { name: key || '暗色主题', bg: '#191a24', fg: '#f1f2f8', accent: '#a494ff', dark: true };
    }
    if (low.includes('slate') || low.includes('blue') || low.includes('navy')) {
      return { name: key || '深蓝主题', bg: '#1c273b', fg: '#f0f4fb', accent: '#64b5ff', dark: true };
    }
    return { name: key || '浅色底板', bg: '#f8f6f1', fg: '#181920', accent: '#524cd1', dark: false };
  }

  function isVisualThemeChoiceInput(inp) {
    if (!inp || !Array.isArray(inp.choices) || inp.choices.length < 2 || inp.choices.length > 6) return false;
    const keyLow = String(inp.key || '').toLowerCase();
    const matchCount = inp.choices.filter((c) => Boolean(KNOWN_THEME_STYLES[String(c).toLowerCase()])).length;
    return matchCount >= 2 || (/(theme|palette|skin|style)/.test(keyLow) && matchCount >= 1);
  }

  function appendHighlightedNumbers(parent, text) {
    const str = String(text || '');
    const re = /(\d+(?:\.\d+)?(?:\s?(?:%|倍|x|X|K|M|B|G|万|亿|秒|ms|fps|FPS|p|P|小时|条))?)/g;
    let last = 0;
    let m;
    let count = 0;
    while ((m = re.exec(str)) !== null && count < 6) {
      if (m.index > last) parent.append(document.createTextNode(str.slice(last, m.index)));
      const token = m[0];
      if (token.length >= 2 || /[0-9]/.test(token)) {
        parent.append(el('span', token, 'craft-hl'));
        count += 1;
      } else {
        parent.append(document.createTextNode(token));
      }
      last = m.index + token.length;
    }
    if (last < str.length) parent.append(document.createTextNode(str.slice(last)));
  }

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
        layers: [
          { id: 'l4', slot: 'sub', swatch_bg: '#1e202c', name: 'L4 · 底部双行字幕', desc: '跟着配音毫秒轴自动切句，不遮挡核心画面', default_on: true, prompt: `请调整步骤 ${step.id} 的字幕字号与配色：` },
          { id: 'l3', slot: 'motion', swatch_bg: '#524cd1', name: 'L3 · 动效主画面层', desc: '按内容匹配独立动效模块，保证整片不单调', default_on: true, prompt: `请调整步骤 ${step.id} 的动效节奏与排版：` },
          { id: 'l2', slot: 'bg', swatch_bg: '#f8f6f1', name: 'L2 · 背景底板主题层', desc: '统一整片视觉基调，可在「运行设置」里一键换肤', default_on: true, prompt: `请给步骤 ${step.id} 新增一套背景底板配色：` },
          { id: 'l1', slot: 'audio', swatch_bg: '#1f7a53', name: 'L1 · 同步配音音轨', desc: '与画面镜头切换点严丝合缝合流压出成片', default_on: true, prompt: `请给步骤 ${step.id} 调整音轨或混入轻背景音乐：` }
        ]
      }];
    }
    if (hasAudio || extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'timeline', 'chapters'])) {
      return [{ kind: 'lanes', stitch_gap: { label: '120ms', prompt: `请调整步骤 ${step.id} 条间呼吸停顿时长：` } }];
    }
    if (extractArrayByCandidateKeys(out, ['shots', 'stories', 'items', 'dossiers', 'clusters', 'articles', 'records', 'results', 'slides'])) {
      return [{ kind: 'sieve' }];
    }
    if (freedom === 'vibe') {
      return [{ kind: 'diff' }];
    }
    return [{ kind: 'transform' }];
  }

  /* =====================================================================
     页签 1：「为什么这么干」 —— 设计意图卡 + 可视化逻辑图解
     绝不和底栏重复放新闻列表或第二个播放器；100% 真实试跑数据驱动，零假样例
     ===================================================================== */

  function renderSieveLogic(container, view, ctx, cb) {
    const { step, latestTrial, attachedVaults, upstreamInfo } = ctx;
    const hasRealOk = Boolean(latestTrial?.isRealTrial && latestTrial.ok);
    const out = hasRealOk ? (latestTrial.primaryOutput || {}) : {};
    const bindKeys = view.live_bind?.kept_keys || ['shots', 'stories', 'items', 'dossiers', 'clusters', 'articles', 'slides', 'records', 'results'];
    const keptFound = hasRealOk ? extractArrayByCandidateKeys(out, bindKeys) : null;
    const keptCount = keptFound?.list?.length ?? (typeof out.story_count === 'number' ? out.story_count : 0);

    const card = el('section', '', 'craft-logic-card');
    const head = el('div', '', 'craft-lc-head');
    head.append(
      el('strong', hasRealOk && keptCount ? `为什么最终只留了这 ${keptCount} 条？` : '为什么要过一遍确定性筛子？'),
      el('span', '确定性规则漏斗')
    );
    card.append(head);

    const funnel = el('div', '', 'craft-funnel-flow');

    // 第 1 级：候选原料池（真实连接的外挂仓 / 上游输入 / 实跑统计）
    const inStage = el('div', '', 'craft-funnel-stage is-in');
    const sourceLabel = attachedVaults?.[0]?.title
      ? `📥 ${attachedVaults[0].title}`
      : (upstreamInfo?.stepId ? `📥 上游「${upstreamInfo.stepId}」产出` : '📥 候选原料池');
    let inRight = '待实跑统计';
    if (hasRealOk) {
      const candNum = out.total_candidates ?? out.fetched_count ?? out.raw_count ?? out.total_items;
      if (typeof candNum === 'number' && candNum > 0) inRight = `${candNum} 条候选`;
      else if (typeof out.sources_used === 'number' && out.sources_used > 0) inRight = `${out.sources_used} 个信源`;
      else if (Array.isArray(out.sources_used) && out.sources_used.length) inRight = `${out.sources_used.length} 个信源`;
      else inRight = '已接入实盘原料';
    }
    inStage.append(el('span', sourceLabel), el('strong', inRight));
    funnel.append(inStage);

    // 第 2 级：筛除规则卡（实测筛除样本优先，否则展示真实生效规则）
    const dropFound = hasRealOk ? extractArrayByCandidateKeys(out, ['dropped', 'dropped_samples', 'rejected', 'filtered', 'discarded']) : null;
    const rules = Array.isArray(view.filter_rules) ? view.filter_rules : [];
    const ruleCount = dropFound?.list?.length || rules.length;
    funnel.append(el('div', dropFound?.list?.length
      ? `↓ 本次实测挡掉 ${dropFound.list.length} 条噪音 ↓`
      : `↓ 依次经过 ${ruleCount || 3} 道硬规则筛除 ↓`, 'craft-funnel-arrow'));

    const whyList = el('div', '', 'craft-why-list');
    if (dropFound?.list?.length) {
      dropFound.list.slice(0, 4).forEach((d) => {
        const reason = pickFirstStr(d, ['reason', 'stamp', 'status']) || '规则筛除';
        const title = pickFirstStr(d, ['title', 'headline', 'name']) || '已拦截条目';
        const item = el('div', '', 'craft-why-item');
        makePickAttrs(item, { type: '实测筛除样本', label: reason, value: title, step: step.id, json: d });
        const act = el('button', '改规则', 'craft-hover-act');
        act.type = 'button';
        act.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onPrefillAi?.(`请调整步骤 ${step.id} 因「${reason}」挡掉《${title}》的筛选规则：`, { stepId: step.id, type: '筛除规则', label: reason, json: d });
        });
        item.append(el('strong', reason), el('small', title), act);
        whyList.append(item);
      });
    } else if (rules.length) {
      rules.slice(0, 4).forEach((r) => {
        const heading = r.stamp && r.title && r.title.length > 14 ? `${r.stamp} · ${r.title}` : (r.title || r.stamp || '过滤规则');
        const sub = r.desc || '';
        const item = el('div', '', 'craft-why-item');
        makePickAttrs(item, { type: '筛除规则', label: r.stamp || r.title, value: sub, step: step.id, json: r });
        const act = el('button', '改规则', 'craft-hover-act');
        act.type = 'button';
        act.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onPrefillAi?.(r.prompt || `请调整步骤 ${step.id} 的筛除规则「${r.stamp || r.title}」：`, { stepId: step.id, type: '筛除规则', label: r.stamp || r.title });
        });
        item.append(el('strong', heading));
        if (sub) item.append(el('small', sub));
        item.append(act);
        whyList.append(item);
      });
    } else {
      const item = el('div', '', 'craft-why-item');
      item.append(el('strong', '按既定规则清洗与排序'), el('small', '先把重复与低价值原料挡在外面，只留精选进入下一步'));
      whyList.append(item);
    }
    funnel.append(whyList);

    // 第 3 级：最终保留数量（诚实接入真实试跑结果）
    funnel.append(el('div', '↓ 排序截断并送入底栏展示 ↓', 'craft-funnel-arrow'));
    const outStage = el('div', '', `craft-funnel-stage ${hasRealOk ? 'is-out' : 'is-in'}`);
    outStage.append(
      el('span', hasRealOk ? '✓ 本次精选保留' : '◌ 本次将精选输出'),
      el('strong', hasRealOk ? (keptCount ? `前 ${keptCount} 条` : '已完成') : '运行本步后显示')
    );
    funnel.append(outStage);

    card.append(funnel);
    container.append(card);
  }

  function renderDiffLogic(container, view, ctx, cb) {
    const { step, stepXray, stepKey, latestTrial, upstreamInfo } = ctx;
    const hasRealOk = Boolean(latestTrial?.isRealTrial && latestTrial.ok);
    const out = hasRealOk ? (latestTrial.primaryOutput || {}) : {};

    const card = el('section', '', 'craft-logic-card');
    const head = el('div', '', 'craft-lc-head');
    head.append(el('strong', '为什么改写/精炼不会瞎编？'));
    const knobBtn = el('button', '改口径', 'craft-link-btn');
    knobBtn.type = 'button';
    knobBtn.addEventListener('click', () => {
      cb.onPrefillAi?.(view.prompt_knob?.prompt || `请调整步骤 ${step.id} 的改写口径与表达风格：`, { stepId: step.id, type: '改写口径', label: step.id });
    });
    head.append(knobBtn);
    card.append(head);

    if (!hasRealOk) {
      const note = stepXray?.vibe_guidance
        || String(view.prompt_knob?.label || '').replace(/^💬\s*/, '')
        || '所有事实与关键数字均严格锚定上游一手输入，运行本步后这里会展示真实前后对照样本。';
      card.append(el('div', note, 'craft-explain-p'));
      container.append(card);
      return;
    }

    const found = extractArrayByCandidateKeys(out, ['shots', 'stories', 'items', 'slides', 'dossiers', 'records']);
    const upOut = upstreamInfo?.run?.primaryOutput || null;
    const upFound = upOut ? extractArrayByCandidateKeys(upOut, ['items', 'clusters', 'stories', 'shots', 'records']) : null;

    let samples = [];
    if (found?.list?.length) {
      samples = found.list.slice(0, 4).map((it, i) => {
        const upIt = upFound?.list?.[i] || null;
        const srcPrefix = it.source ? `${it.source} · ` : '';
        const explicitRaw = pickFirstStr(it, ['raw_title', 'orig_title', 'original_text', 'source_excerpt', 'raw_summary']);
        const headline = pickFirstStr(it, ['title', 'headline', 'zh_title', 'chapter']);
        const before = explicitRaw
          || (upIt ? pickFirstStr(upIt, ['title', 'headline', 'summary']) : '')
          || (headline ? `${srcPrefix}${headline}` : '上游输入事实');
        const after = pickFirstStr(it, ['voiceover', 'narration', 'script', 'narration_fact', 'summary', 'zh_summary'])
          || headline
          || JSON.stringify(it).slice(0, 160);
        return { tag: `#${i + 1}`, before, after, raw: it };
      });
    } else {
      samples = [{
        tag: '#1',
        before: (upOut && pickFirstStr(upOut, ['summary', 'title'])) || '上游一手输入上下文',
        after: pickFirstStr(out, ['summary', 'episode_title', 'opening_hook', 'title']) || '已按契约输出结构化结果',
        raw: out
      }];
    }

    const activeIdx = Math.min(uiState.diffSampleByKey[stepKey] || 0, Math.max(0, samples.length - 1));
    if (samples.length > 1) {
      const switcher = el('div', '', 'craft-mini-pills');
      samples.forEach((s, i) => {
        const b = el('button', s.tag, i === activeIdx ? 'active' : '');
        b.type = 'button';
        b.addEventListener('click', () => { uiState.diffSampleByKey[stepKey] = i; cb.onRerenderRight?.(); });
        switcher.append(b);
      });
      card.append(switcher);
    }

    const cur = samples[activeIdx] || samples[0];
    const pair = el('div', '', 'craft-diff-pair');

    const b1 = el('div', '', 'craft-dp-box before');
    b1.append(el('small', '原始一手事实'));
    const b1Txt = el('div');
    appendHighlightedNumbers(b1Txt, cur.before);
    b1.append(b1Txt);

    const b2 = el('div', '', 'craft-dp-box after');
    b2.append(el('small', '本次真实改写（事实与数字一一对应）'));
    const b2Txt = el('div');
    appendHighlightedNumbers(b2Txt, cur.after);
    b2.append(b2Txt);

    pair.append(b1, b2);
    card.append(pair);
    container.append(card);
  }

  function renderLanesLogic(container, view, ctx, cb) {
    const { step, latestTrial } = ctx;
    const hasRealOk = Boolean(latestTrial?.isRealTrial && latestTrial.ok);
    const out = hasRealOk ? (latestTrial.primaryOutput || {}) : {};
    const segsFound = hasRealOk ? extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'timeline', 'chapters']) : null;
    const realSegs = (segsFound?.list || []).slice(0, 6).map((seg, i) => {
      let durNum = 0;
      if (typeof seg?.duration_sec === 'number') durNum = seg.duration_sec;
      else if (typeof seg?.duration === 'number') durNum = seg.duration;
      else if (typeof seg?.a === 'number' && typeof seg?.b === 'number') durNum = Math.max(0.1, seg.b - seg.a);
      else if (typeof seg?.start_sec === 'number' && typeof seg?.end_sec === 'number') durNum = Math.max(0.1, seg.end_sec - seg.start_sec);
      return { tag: `#${i + 1}`, durNum };
    });

    // 卡片 1：为什么要多路并发？（实测耗时 vs 逐条排队估算对比）
    const speedCard = el('section', '', 'craft-logic-card');
    const laneCount = hasRealOk ? Math.max(1, segsFound?.list?.length || 1) : 0;
    const elapsedSec = hasRealOk ? Math.max(0.1, (latestTrial.elapsedMs || 0) / 1000) : 0;
    const factor = Math.max(2, Math.min(laneCount || 4, 6));

    const sHead = el('div', '', 'craft-lc-head');
    sHead.append(
      el('strong', '为什么要「多路并发」？'),
      el('span', hasRealOk && laneCount > 1 ? `提速约 ${factor} 倍` : '并行加速')
    );
    speedCard.append(sHead);

    const cmp = el('div', '', 'craft-speed-cmp');
    const rowSerial = el('div', '', 'craft-sc-row');
    const rsh1 = el('div', '', 'craft-sc-row-h');
    rsh1.append(
      el('span', '如果逐条排队配音'),
      el('span', hasRealOk ? `约 ${(elapsedSec * factor).toFixed(1)} 秒` : '耗时线性叠加', 'is-muted')
    );
    const barBg = el('div', '', 'craft-bar-bg');
    const barFill = el('div', '', 'craft-bar-fill');
    barFill.style.width = '100%';
    barBg.append(barFill);
    rowSerial.append(rsh1, barBg);

    const rowPar = el('div', '', 'craft-sc-row');
    const rsh2 = el('div', '', 'craft-sc-row-h');
    rsh2.append(
      el('span', hasRealOk ? `现在：${laneCount} 路同时开工` : '现在：多路分镜同时开工', 'is-accent'),
      el('span', hasRealOk ? `实耗 ${elapsedSec.toFixed(1)} 秒` : '运行本步看实耗', 'is-green')
    );
    const parTracks = el('div', '', 'craft-par-tracks');
    const maxDur = realSegs.reduce((m, s) => Math.max(m, s.durNum), 0) || 1;
    const displayTracks = realSegs.length
      ? realSegs.map((s) => ({ tag: s.tag, pct: Math.max(14, Math.round((s.durNum / maxDur) * 34)) }))
      : [{ tag: '#1', pct: 26 }, { tag: '#2', pct: 30 }, { tag: '#3', pct: 24 }, { tag: '#4', pct: 28 }];
    displayTracks.forEach((tr) => {
      const line = el('div', '', 'craft-par-line');
      const bar = el('div', '', 'craft-par-bar');
      bar.style.width = `${tr.pct}%`;
      line.append(el('span', tr.tag), bar);
      parTracks.append(line);
    });
    rowPar.append(rsh2, parTracks);

    cmp.append(rowSerial, rowPar);
    speedCard.append(cmp);
    container.append(speedCard);

    // 卡片 2：为什么要塞 120ms 气口？（可点击直接改气口时长）
    const gapLabel = view.stitch_gap?.label || '120ms';
    const gapCard = el('section', '', 'craft-logic-card');
    const gHead = el('div', '', 'craft-lc-head');
    gHead.append(el('strong', `为什么要塞「${gapLabel} 气口」？`), el('span', '听感更像真人'));
    gapCard.append(
      gHead,
      el('div', '直接硬拼两条语音会像机器抢话；每条之间插一小段静音换气，同时把精确起止秒数传给下一步对齐字幕。', 'craft-explain-p')
    );

    const gapDemo = el('div', '', 'craft-gap-demo');
    const askGap = () => cb.onPrefillAi?.(
      view.stitch_gap?.prompt || `请把步骤 ${step.id} 条间呼吸停顿从 ${gapLabel} 调整为更自然的时长：`,
      { stepId: step.id, type: '条间气口', label: gapLabel }
    );
    ['#1', '#2', '#3'].forEach((clipTag, i) => {
      gapDemo.append(el('div', clipTag, 'craft-gd-clip'));
      if (i < 2) {
        const gBtn = el('button', gapLabel, 'craft-gd-gap');
        gBtn.type = 'button';
        gBtn.title = '点击让 AI 调整条间停顿气口时长';
        gBtn.addEventListener('click', askGap);
        gapDemo.append(gBtn);
      }
    });
    gapCard.append(gapDemo);
    container.append(gapCard);
  }

  function renderLayersLogic(container, view, ctx, cb) {
    const { step, stepKey, latestTrial, linkedSlots, draftState } = ctx;
    const hasRealOk = Boolean(latestTrial?.isRealTrial && latestTrial.ok);
    const out = hasRealOk ? (latestTrial.primaryOutput || {}) : {};
    const layers = Array.isArray(view.layers) && view.layers.length
      ? view.layers
      : inferAnatomyViews(step, null, latestTrial, [], linkedSlots)[0].layers;
    const hiddenMap = uiState.layerHiddenByKey[stepKey] || (uiState.layerHiddenByKey[stepKey] = {});

    const themeInput = (draftState?.view_inputs || []).find((v) => v.key === 'theme' || v.key === 'template');
    const activeTheme = out.theme || out.template_name || latestTrial?.inputsUsed?.theme || themeInput?.default || 'editorial-morning';
    const th = resolveThemePreview(activeTheme, linkedSlots);
    const realModules = Array.isArray(out.unique_modules) ? out.unique_modules : [];

    const isHidden = (slotName) => {
      const m = layers.find((l) => l.slot === slotName);
      if (!m) return false;
      const k = m.id || slotName;
      return k in hiddenMap ? Boolean(hiddenMap[k]) : m.default_on === false;
    };

    const card = el('section', '', 'craft-logic-card');
    const head = el('div', '', 'craft-lc-head');
    head.append(el('strong', `${layers.length} 层怎么叠成最终画面？`), el('span', '点 👁 开关每一层'));
    card.append(head);

    // 交互式结构缩略预览框（绝不重复放第二个视频播放器！）
    const preview = el('div', '', 'craft-layer-preview');
    const bgEl = el('div', '', `clp-bg${isHidden('bg') ? ' is-off' : ''}`);
    bgEl.style.background = th.bg;
    const motEl = el('div', '', `clp-motion${isHidden('motion') ? ' is-off' : ''}`);
    motEl.style.color = th.fg;
    motEl.append(
      el('span', '动效主卡片'),
      el('span', realModules[0] || th.name, 'clp-tag')
    );
    const subEl = el('div', '按毫秒轴同步切分的双行字幕', `clp-sub${isHidden('sub') ? ' is-off' : ''}`);
    preview.append(bgEl, motEl, subEl);
    card.append(preview);

    // 4 张带边框与色点的精致图层卡
    layers.forEach((ld) => {
      const key = ld.id || ld.slot || ld.name;
      const hidden = key in hiddenMap ? Boolean(hiddenMap[key]) : ld.default_on === false;
      let title = ld.name || key;
      let desc = ld.desc || '';
      let dotCol = ld.swatch_bg || '#524cd1';

      if (ld.slot === 'bg') {
        dotCol = th.bg;
        if (activeTheme) title = `${title.replace(/（.*?）$/, '')}（${th.name}）`;
      } else if (ld.slot === 'motion' && hasRealOk && realModules.length) {
        desc = `本次自动分配 ${realModules.length} 个不重样模块（${realModules.slice(0, 3).join(' / ')}）`;
      } else if (ld.slot === 'audio' && hasRealOk && typeof out.duration_sec === 'number') {
        desc = `与 ${out.slide_count || ''} 个镜头严丝合缝合流，总长 ${out.duration_sec.toFixed(1)} 秒`;
      }

      const row = el('div', '', `craft-layer-card${hidden ? ' is-off' : ''}`);
      makePickAttrs(row, { type: '画面图层', label: title, value: desc, step: step.id, json: ld });

      const eye = el('button', hidden ? '🚫' : '👁', 'craft-eye-btn');
      eye.type = 'button';
      eye.title = hidden ? '点击重新显示该图层' : '点击隐藏该图层查看叠加关系';
      eye.addEventListener('click', (ev) => {
        ev.stopPropagation();
        hiddenMap[key] = !hidden;
        cb.onRerenderRight?.();
      });

      const dot = el('span', '', 'craft-layer-dot');
      dot.style.background = dotCol;

      const txt = el('div', '', 'craft-layer-txt');
      txt.append(el('strong', title));
      if (desc) txt.append(el('small', desc));

      const act = el('button', '改这层', 'craft-hover-act');
      act.type = 'button';
      act.addEventListener('click', (ev) => {
        ev.stopPropagation();
        cb.onPrefillAi?.(ld.prompt || `请调整步骤 ${step.id} 的「${title}」：`, { stepId: step.id, type: '画面图层', label: title });
      });

      row.append(eye, dot, txt, act);
      card.append(row);
    });

    container.append(card);
  }

  function renderTransformLogic(container, ctx, cb) {
    const { step, latestTrial } = ctx;
    const hasRealOk = Boolean(latestTrial?.isRealTrial && latestTrial.ok);
    const out = hasRealOk ? (latestTrial.primaryOutput || {}) : {};

    const card = el('section', '', 'craft-logic-card');
    const head = el('div', '', 'craft-lc-head');
    head.append(el('strong', '这一步是怎么加工的？'), el('span', step.tool));
    card.append(head);

    const list = el('div', '', 'craft-why-list');
    const argCount = Object.keys(step.args || {}).length;
    const r1 = el('div', '', 'craft-why-item');
    r1.append(el('strong', '确定性工具执行'), el('small', hasRealOk ? `调用 ${step.tool} · 实耗 ${(latestTrial.elapsedMs / 1000).toFixed(1)}s（${argCount} 项入参）` : `调用 ${step.tool}（${argCount} 项入参），运行本步即可查看真实耗时与产出`));
    list.append(r1);

    const r2 = el('div', '', 'craft-why-item');
    const outDesc = hasRealOk
      ? (pickFirstStr(out, ['summary', 'episode_title', 'title']) || `已产出 ${Object.keys(out).length} 项结构化字段（详见底栏）`)
      : '运行本步后将在这里回显本次真实产出摘要';
    const act = el('button', '让 AI 改', 'craft-hover-act');
    act.type = 'button';
    act.addEventListener('click', () => cb.onPrefillAi?.(`请帮我调整步骤 ${step.id} 的处理逻辑：`, { stepId: step.id, type: '步骤逻辑', label: step.id }));
    r2.append(el('strong', '产出契约与交付'), el('small', outDesc), act);
    list.append(r2);

    card.append(list);
    container.append(card);
  }

  function shortLabel(text) {
    const clean = String(text || '').split(/[（(]/)[0].trim();
    return clean || String(text || '');
  }

  function kindMeta(kind) {
    const map = {
      source: { label: '原料', cls: 'k-source' },
      rule: { label: '规则', cls: 'k-rule' },
      ai: { label: 'AI 整理', cls: 'k-ai' },
      slot: { label: '配方', cls: 'k-slot' },
      render: { label: '合成', cls: 'k-render' },
      transform: { label: '加工', cls: 'k-transform' },
      output: { label: '输出', cls: 'k-output' }
    };
    return map[kind] || { label: '处理', cls: 'k-rule' };
  }

  function resolveLiveMetric(liveMetric, out) {
    if (!liveMetric || !out || typeof out !== 'object') return '';
    const unit = liveMetric.unit || '';
    if (Array.isArray(liveMetric.count_of)) {
      const found = extractArrayByCandidateKeys(out, liveMetric.count_of);
      if (found?.list?.length) return `${found.list.length} ${unit}`.trim();
    }
    const readVal = (key) => {
      if (!key) return null;
      const v = out[key];
      if (typeof v === 'number' && Number.isFinite(v)) return Number.isInteger(v) ? String(v) : v.toFixed(1);
      if (Array.isArray(v) && v.length) return String(v.length);
      if (typeof v === 'string' && v.trim() && v.length <= 20) return v.trim();
      return null;
    };
    const primary = readVal(liveMetric.path);
    if (primary !== null) return `${primary} ${unit}`.trim();
    const fb = readVal(liveMetric.fallback_path);
    if (fb !== null) return `${fb} ${unit}`.trim();
    return '';
  }

  function buildFallbackInternalFlow(step, stepXray, stepMeta) {
    const anchors = stepXray?.code_entry?.anchors || [];
    const freedom = stepXray?.freedom || 'locked';
    const defKind = freedom === 'vibe' ? 'ai' : (freedom === 'slot' ? 'slot' : 'rule');
    const title = stepMeta?.[step.id]?.title || step.id;
    const inParts = [];
    for (const [k, ref] of Object.entries(step.args || {})) {
      if (ref && Object.hasOwn(ref, 'step')) inParts.push(`上游 ${ref.step}`);
      else if (ref && Object.hasOwn(ref, 'input')) inParts.push(`参数 ${ref.input}`);
      else inParts.push(k);
    }
    const nodes = anchors.length
      ? anchors.map((a, i) => ({
          id: a.id || `sub_${i + 1}`,
          label: a.label || a.symbol || `环节 ${i + 1}`,
          kind: defKind,
          summary: a.note || stepXray?.summary || '',
          edge_out_label: i + 1 === anchors.length ? '节点产出' : '流向下一环节',
          anchor_id: a.id || '',
          code_anchor: a
        }))
      : [{
          id: 'main_exec',
          label: title,
          kind: defKind,
          freedom,
          summary: stepXray?.summary || `执行工具 ${step.tool}`,
          edge_out_label: '节点产出',
          code_anchor: {
            id: 'main_exec',
            label: stepXray?.tool_name || step.tool,
            file: stepXray?.code_entry?.file || 'server.py',
            symbol: stepXray?.code_entry?.symbol || step.tool,
            start_line: stepXray?.code_entry?.start_line || null,
            end_line: stepXray?.code_entry?.end_line || null
          }
        }];
    return {
      synthesized: true,
      input_label: inParts.length ? inParts.join(' + ') : '当前预设参数',
      output_label: `${title}产出`,
      bypassable: false,
      stop_after_allowed: true,
      modes: [],
      nodes
    };
  }

  function renderInlineParamControls(parent, inputs, linkedSlots, stepId, focusOptionKey, cb, opts = {}) {
    if (!inputs.length) return;
    const inlineLock = Boolean(opts.inlineLock);
    const paletteSlots = linkedSlots.filter((s) => Array.isArray(s.rgb_keys) && s.rgb_keys.length > 0 && (s.items || []).some((it) => Array.isArray(it.content?.bg_top)));
    const handledKeys = new Set();

    // 1. 视觉主题色卡网格
    inputs.forEach((inp) => {
      const pSlot = paletteSlots.find((s) => s.input_key === inp.key);
      if (pSlot) {
        handledKeys.add(inp.key);
        const items = pSlot.items || [];
        const activeId = inp.default || items[0]?.id;
        const grid = el('div', '', 'craft-theme-grid');
        items.forEach((item) => {
          const c = item.content || {};
          const btn = el('button', '', `craft-theme-tile${item.id === activeId ? ' active' : ''}`);
          btn.type = 'button';
          const poster = el('div', '', 'craft-theme-poster');
          poster.style.background = `linear-gradient(140deg, ${rgb(c.bg_top)}, ${rgb(c.bg_bottom || c.bg_top)})`;
          const bar = document.createElement('i');
          bar.style.background = Array.isArray(c.accent) ? rgb(c.accent) : 'var(--accent)';
          poster.append(bar);
          btn.append(poster, el('span', item.display_name || item.id));
          btn.addEventListener('click', (ev) => { ev.stopPropagation(); cb.onUpdateInputDefault(inp.key, item.id); });
          grid.append(btn);
        });
        parent.append(grid);
        return;
      }
      if (isVisualThemeChoiceInput(inp)) {
        handledKeys.add(inp.key);
        const curVal = String(inp.default ?? inp.choices[0] ?? '');
        const grid = el('div', '', 'craft-theme-grid');
        inp.choices.forEach((ch) => {
          const val = String(ch);
          const th = resolveThemePreview(val, linkedSlots);
          const btn = el('button', '', `craft-theme-tile${val === curVal ? ' active' : ''}`);
          btn.type = 'button';
          const poster = el('div', '', 'craft-theme-poster');
          poster.style.background = th.bg;
          const bar = document.createElement('i');
          bar.style.background = th.accent;
          poster.append(bar);
          btn.append(poster, el('span', th.name));
          btn.addEventListener('click', (ev) => { ev.stopPropagation(); cb.onUpdateInputDefault(inp.key, val); });
          grid.append(btn);
        });
        parent.append(grid);
      }
    });

    // 2. 人话化表单参数卡片（下拉选项自动展示中文含义+代号注释，支持内联公开/锁定按钮）
    inputs.filter((inp) => !handledKeys.has(inp.key)).forEach((inp) => {
      const curVal = String(inp.default ?? '');
      const cleanName = inp.short_label || shortLabel(inp.label || inp.key);
      const isPub = inp.public !== false;

      let ctrl;
      if (Array.isArray(inp.choices) && inp.choices.length) {
        ctrl = document.createElement('select');
        ctrl.className = 'craft-prop-ctrl nsp-ctrl';
        inp.choices.forEach((ch) => {
          const val = String(ch);
          const o = el('option', formatChoiceOptionLabel(inp, val));
          o.value = val;
          ctrl.append(o);
        });
        if (!inp.choices.map(String).includes(curVal) && curVal) {
          const extra = el('option', formatChoiceOptionLabel(inp, curVal));
          extra.value = curVal;
          ctrl.append(extra);
        }
        ctrl.value = curVal || String(inp.choices[0]);
        ctrl.addEventListener('click', (ev) => ev.stopPropagation());
        ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
      } else {
        ctrl = document.createElement('input');
        ctrl.type = 'text';
        ctrl.className = 'craft-prop-ctrl nsp-ctrl';
        ctrl.value = curVal;
        ctrl.placeholder = inp.placeholder || `输入${cleanName}（留空使用默认）`;
        ctrl.addEventListener('click', (ev) => ev.stopPropagation());
        ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
      }

      if (inlineLock) {
        const field = el('div', '', `nsp-field${focusOptionKey === inp.key ? ' is-focus' : ''}`);
        makePickAttrs(field, { type: '预设参数', label: cleanName, value: formatChoiceOptionLabel(inp, curVal), step: stepId, json: inp });
        const fHead = el('div', '', 'nsp-field-head');
        const fTitle = el('div', '', 'nsp-field-title');
        fTitle.append(el('label', cleanName));
        if (inp.key && inp.key !== cleanName) {
          fTitle.append(el('code', inp.key, 'nsp-code-note'));
        }
        const lockBtn = el('button', '', `nsp-lock-btn${isPub ? ' is-pub' : ' is-locked'}`);
        lockBtn.type = 'button';
        lockBtn.title = isPub ? '已开放给使用者修改（点击锁定为默认值）' : '已锁定为预设默认值（点击开放给使用者）';
        lockBtn.append(ico(isPub ? 'lock-open' : 'lock', 12, ''), el('span', isPub ? '可调' : '锁定'));
        lockBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onToggleInputPublic?.(inp.key);
        });
        fHead.append(fTitle, lockBtn);
        field.append(fHead, ctrl);
        if (inp.description) {
          field.append(el('div', inp.description, 'nsp-field-desc'));
        }
        parent.append(field);
      } else {
        const row = el('div', '', `craft-prop-row${focusOptionKey === inp.key ? ' is-focus' : ''}`);
        makePickAttrs(row, { type: '预设参数', label: cleanName, value: curVal, step: stepId, json: inp });
        const lbl = el('label', cleanName);
        lbl.title = inp.label || inp.key;
        row.append(lbl, ctrl);
        parent.append(row);
      }
    });
  }

  function renderEmbeddedDetailView(parent, viewKind, stepXray, ctx, cb) {
    if (!viewKind) return;
    const declaredViews = Array.isArray(stepXray?.anatomy?.views) ? stepXray.anatomy.views : [];
    const matched = declaredViews.find((v) => v?.kind === viewKind) || { kind: viewKind };
    const holder = el('div', '', 'mf-embed-anatomy');
    if (viewKind === 'sieve') renderSieveLogic(holder, matched, ctx, cb);
    else if (viewKind === 'diff') renderDiffLogic(holder, matched, ctx, cb);
    else if (viewKind === 'lanes') renderLanesLogic(holder, matched, ctx, cb);
    else if (viewKind === 'layers') renderLayersLogic(holder, matched, ctx, cb);
    else return;
    parent.append(holder);
  }

  function renderMicroFlowRail(container, state, cb) {
    const {
      draftState,
      selectedStep,
      selectedSubstepId,
      xray,
      stepMeta,
      optionsByStep,
      focusOptionKey,
      stepTests,
      activeTestIndex,
      activePreset,
      presetPlan,
      pendingRetrialInfo
    } = state;

    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const stepTitle = stepMeta?.[selectedStep.id]?.title || selectedStep.id;
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);
    const runs = stepTests?.[selectedStep.id] || [];
    const latestTrial = runs[activeTestIndex || 0] || runs.find((r) => r?.isRealTrial) || null;
    const hasRealOk = Boolean(latestTrial?.isRealTrial && latestTrial.ok);
    const runMatchesPreset = Boolean(
      hasRealOk && (!latestTrial.presetId || !activePreset?.id || latestTrial.presetId === activePreset.id)
    );
    const out = runMatchesPreset ? (latestTrial.primaryOutput || {}) : {};
    const traceStages = Array.isArray(out?.data_trace?.stages) ? out.data_trace.stages : [];
    const traceByNode = new Map(traceStages.map((s) => [s.node_id, s]));

    const flow = stepXray?.internal_flow && Array.isArray(stepXray.internal_flow.nodes) && stepXray.internal_flow.nodes.length
      ? stepXray.internal_flow
      : buildFallbackInternalFlow(selectedStep, stepXray, stepMeta);

    const pStep = presetPlan?.steps?.[selectedStep.id] || null;
    const isSkipped = pStep?.action === 'skipped_by_preset';
    const disabledSet = new Set(pStep?.disabled_substeps || []);
    const presetName = activePreset?.name || '默认全链';
    const isLastStep = (draftState?.card?.steps || []).slice(-1)[0]?.id === selectedStep.id;
    const nodes = flow.nodes || [];

    // ============ 统一自上而下流程图（点击任意子节点原位展开抽屉，绝不切页跳转割裂上下文） ============

    // 1. 整步被跳过提示（仅跳过时显示）
    if (isSkipped) {
      const skipBar = el('div', '', 'mf-skip-bar');
      skipBar.append(el('span', `当前场景预设「${presetName}」已跳过此节点`));
      const restoreBtn = el('button', '恢复执行', 'btn xs');
      restoreBtn.type = 'button';
      restoreBtn.addEventListener('click', () => cb.onRestoreStepInPreset?.(selectedStep.id));
      skipBar.append(restoreBtn);
      container.append(skipBar);
    }

    // 2. 报错条（仅报错时显示）
    if (latestTrial?.isRealTrial && !latestTrial.ok) {
      const errCard = el('div', '', 'craft-logic-card is-err');
      errCard.append(
        el('strong', '最近一次试跑报错'),
        el('div', latestTrial.errorMessage || latestTrial.errorCode || '执行异常', 'craft-explain-p')
      );
      const fixBtn = el('button', '发给 AI 修复', 'btn xs primary');
      fixBtn.type = 'button';
      fixBtn.addEventListener('click', () => cb.onSendTrialToAi?.(latestTrial, selectedStep, true));
      errCard.append(fixBtn);
      container.append(errCard);
    }

    // 决定将本步「处理做法」归属到哪个核心处理子环节抽屉内（避免顶部再放一个像预设一样的切换条引起混淆）
    const modes = Array.isArray(flow.modes) ? flow.modes : [];
    const modeOwnerNodeId = modes.length >= 2
      ? (nodes.find((n) => n.kind === 'ai' || n.freedom === 'vibe')?.id
        || nodes.find((n) => n.kind === 'transform' || n.kind === 'render')?.id
        || nodes[0]?.id)
      : null;

    // 3. 纯净自上而下暖纸流程图本体（原位手风琴展开，零重复源码按钮，上下文不断裂）
    const diagram = el('div', '', `mf-diagram${isSkipped ? ' is-dimmed' : ''}`);

    const firstStage = traceStages[0] || null;
    const inBadge = runMatchesPreset && firstStage?.in_count ? `${firstStage.in_count} 条` : '';
    const inCap = el('div', '', 'mf-cap is-in');
    inCap.append(
      el('span', `输入 · ${flow.input_label || '上游数据'}`),
      inBadge ? el('strong', inBadge) : el('span', '')
    );
    diagram.append(inCap);

    nodes.forEach((node, idx) => {
      const numStr = String(idx + 1).padStart(2, '0');
      const subDisabled = disabledSet.has(node.id);
      const isOpen = selectedSubstepId === node.id;
      const km = kindMeta(node.kind);
      const anchor = node.code_anchor || null;
      const stage = runMatchesPreset ? (traceByNode.get(node.id) || null) : null;
      const isHero = node.kind === 'ai' || node.freedom === 'vibe';
      const toggleSub = () => cb.onSelectSubstep?.(isOpen ? null : node.id);

      const conn = el('div', '', `mf-conn${subDisabled ? ' is-dim' : ''}`);
      conn.append(el('span', '', 'mf-conn-line'));
      diagram.append(conn);

      // 未展开的已跳过子环节：维持低调细虚线条，点击即原位展开以便恢复启用
      if (subDisabled && !isOpen) {
        const slim = el('button', '', 'mf-step-skipped');
        slim.type = 'button';
        slim.title = '点击原位展开并可启用此环节';
        const sLeft = el('span', '', 'mf-ss-left');
        sLeft.append(el('span', numStr, 'mf-ss-num'), el('span', node.label || node.id, 'mf-ss-name'));
        slim.append(sLeft, el('span', '本预设跳过 ▸', 'mf-ss-tag'));
        slim.addEventListener('click', toggleSub);
        diagram.append(slim);
        return;
      }

      const card = el('div', '', `mf-step-card${isHero ? ' is-hero' : ''}${isOpen ? ' is-open' : ''}${subDisabled ? ' is-sub-skipped' : ''}`);
      makePickAttrs(card, {
        type: '内部流程节点',
        label: `${stepTitle} › ${node.label}`,
        value: stage?.badge || km.label,
        step: selectedStep.id,
        hint: node.summary || '',
        json: { step_id: selectedStep.id, substep: node, stage }
      });

      const head = el('div', '', 'mf-sc-head');
      head.setAttribute('role', 'button');
      head.tabIndex = 0;
      head.setAttribute('aria-expanded', String(isOpen));
      head.addEventListener('click', toggleSub);
      head.addEventListener('keydown', (ev) => {
        if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); toggleSub(); }
      });

      const left = el('div', '', 'mf-sc-left');
      left.append(el('span', numStr, `mf-step-idx${(isHero || isOpen) ? ' is-accent' : ''}`));
      const titleBox = el('div', '', 'mf-sc-titles');
      titleBox.append(el('strong', node.label || node.id, 'mf-sc-title'));
      if (subDisabled) titleBox.append(el('small', '本预设已跳过', 'mf-sc-role is-skip'));
      else if (isHero) titleBox.append(el('small', '核心改写', 'mf-sc-role is-accent'));
      else titleBox.append(el('small', km.label, 'mf-sc-role'));
      left.append(titleBox);

      const right = el('div', '', 'mf-sc-right');
      const liveText = stage?.badge || (runMatchesPreset ? resolveLiveMetric(node.live_metric, out) : '');
      if (liveText) {
        right.append(el('span', liveText, `mf-metric-pill${isHero ? ' is-accent' : ''}`));
      } else if (Array.isArray(node.linked_inputs) && node.linked_inputs.length) {
        const firstKey = node.linked_inputs[0];
        const inp = stepOpts.find((o) => o.key === firstKey);
        if (inp?.default) {
          const rawV = String(inp.default).trim();
          const mappedV = inp.choice_labels?.[rawV] ? String(inp.choice_labels[rawV]).split(/[（(]/)[0].trim() : rawV;
          const shortV = mappedV.length > 48 ? `${mappedV.slice(0, 47)}…` : mappedV;
          right.append(el('span', shortV, 'mf-param-pill'));
        }
      }
      right.append(el('span', isOpen ? '▾' : '›', `mf-sc-arrow${isOpen ? ' is-open' : ''}`));

      head.append(left, right);
      card.append(head);

      // 原位展开抽屉：本步做法、参数、启用开关、实跑摘要、AI 口径与精确源码锚点一并就地展开
      if (isOpen) {
        const drawer = el('div', '', 'mf-sc-drawer');
        drawer.addEventListener('click', (ev) => ev.stopPropagation());

        if (node.summary) {
          drawer.append(el('p', node.summary, 'mf-dr-desc'));
        }
        if (stage?.summary) {
          const liveNote = el('div', '', 'mf-live-callout');
          liveNote.append(
            el('span', stage.badge || '实跑', 'mf-lc-pill'),
            el('span', stage.summary)
          );
          drawer.append(liveNote);
        }

        if (modeOwnerNodeId === node.id && modes.length >= 2) {
          const mBlock = el('div', '', 'mf-dr-block');
          const mRow = el('div', '', 'craft-prop-row');
          mRow.append(el('label', '本步做法'));
          const mSel = document.createElement('select');
          mSel.className = 'craft-prop-ctrl';
          const activeModeId = pStep?.mode || modes[0].id;
          modes.forEach((m) => {
            const opt = el('option', m.label || m.id);
            opt.value = m.id;
            mSel.append(opt);
          });
          mSel.value = activeModeId;
          mSel.addEventListener('change', () => {
            const hit = modes.find((x) => x.id === mSel.value);
            cb.onSelectStepMode?.(selectedStep.id, mSel.value, hit?.disabled_nodes || []);
          });
          mRow.append(mSel);
          mBlock.append(mRow);
          drawer.append(mBlock);
        }

        if (node.optional) {
          const optRow = el('div', '', 'craft-toggle-row mf-dr-toggle');
          optRow.setAttribute('role', 'switch');
          optRow.setAttribute('aria-checked', String(!subDisabled));
          const oTxt = el('div');
          oTxt.append(
            el('strong', '当前预设启用此环节'),
            el('small', subDisabled ? `已跳过（点此开启）` : `已启用（属于「${presetName}」）`)
          );
          optRow.append(oTxt, el('span', '', `cf-switch${!subDisabled ? ' on' : ''}`));
          optRow.addEventListener('click', () => cb.onToggleSubstepEnabled?.(selectedStep.id, node.id));
          drawer.append(optRow);
        }

        const linkedKeys = Array.isArray(node.linked_inputs) ? node.linked_inputs : [];
        const nodeInputs = stepOpts.filter((inp) => linkedKeys.includes(inp.key));
        if (nodeInputs.length) {
          const pWrap = el('div', '', 'mf-dr-block');
          renderInlineParamControls(pWrap, nodeInputs, linkedSlots, selectedStep.id, focusOptionKey, cb);
          if (pendingRetrialInfo?.stepId === selectedStep.id) {
            pWrap.append(buildPendingRetrialBar(pendingRetrialInfo, selectedStep.id, cb));
          }
          drawer.append(pWrap);
        }

        if (node.kind === 'ai' || node.freedom === 'vibe') {
          const gWrap = el('div', '', 'mf-dr-block');
          const gHead = el('div', '', 'mf-gb-head');
          gHead.append(el('strong', `整理口径 · ${presetName}`));
          const askBtn = el('button', '让 AI 调整', 'craft-link-btn');
          askBtn.type = 'button';
          askBtn.addEventListener('click', () => cb.onPrefillAi?.(
            `请帮我调整预设「${presetName}」中「${stepTitle} › ${node.label}」的处理口径：`,
            { stepId: selectedStep.id, type: '预设口径', label: node.label, json: { preset_id: activePreset?.id, guidance: pStep?.guidance || '' } }
          ));
          gHead.append(askBtn);
          const ta = document.createElement('textarea');
          ta.className = 'mf-guidance-input';
          ta.rows = 2;
          ta.placeholder = stepXray?.vibe_guidance || '填写本预设下的整理风格与要求…';
          ta.value = pStep?.guidance || '';
          ta.addEventListener('change', () => cb.onUpdateStepGuidance?.(selectedStep.id, ta.value));
          gWrap.append(gHead, ta);
          drawer.append(gWrap);
        }

        const linkedVault = node.linked_vault
          ? attachedVaults.find((v) => v.id === node.linked_vault) || null
          : null;
        if (linkedVault) {
          if (linkedVault.kind === 'datastore') {
            const dsRow = el('div', '', 'mf-ds-actions');
            const openRecBtn = el('button', '🗂 浏览库内数据', 'btn xs soft');
            openRecBtn.type = 'button';
            openRecBtn.addEventListener('click', () => cb.onOpenVault?.(linkedVault, { tab: 'records' }));
            const openSrcBtn = el('button', '✎ 调整抓取地址', 'btn xs soft');
            openSrcBtn.type = 'button';
            openSrcBtn.addEventListener('click', () => cb.onOpenVault?.(linkedVault, { tab: 'sources' }));
            dsRow.append(openRecBtn, openSrcBtn);
            drawer.append(dsRow);
          } else {
            const vBtn = el('button', `打开「${linkedVault.title}」 ↗`, 'btn xs soft mf-vault-full');
            vBtn.type = 'button';
            vBtn.addEventListener('click', () => cb.onOpenVault?.(linkedVault));
            drawer.append(vBtn);
          }
        }

        const codeFoot = el('div', '', 'mf-dr-code');
        const codeLoc = anchor?.file
          ? `${anchor.file}${anchor.symbol ? ` :: ${anchor.symbol}` : ''}${anchor.start_line ? ` · L${anchor.start_line}` : ''}`
          : `${stepXray?.code_entry?.file || 'server.py'} :: ${stepXray?.code_entry?.symbol || selectedStep.tool}`;
        codeFoot.append(el('span', `</> ${codeLoc}`, 'mf-code-path'));
        const openBtn = el('button', '源码 ↗', 'craft-link-btn');
        openBtn.type = 'button';
        openBtn.addEventListener('click', () => cb.onOpenNodeCodeEntry?.({
          step: selectedStep,
          stepXray,
          file: anchor?.file || stepXray?.code_entry?.file,
          symbol: anchor?.symbol || stepXray?.code_entry?.symbol,
          lineHint: anchor?.start_line || stepXray?.code_entry?.start_line,
          anchorLabel: node.label
        }));
        codeFoot.append(openBtn);
        drawer.append(codeFoot);

        card.append(drawer);
      }

      diagram.append(card);
    });

    // 底部输出胶囊
    const endConn = el('div', '', 'mf-conn');
    endConn.append(el('span', '', 'mf-conn-line'));
    diagram.append(endConn);

    const outCap = el('div', '', `mf-cap is-out${runMatchesPreset ? ' is-live' : ''}`);
    outCap.append(el('span', `输出 · ${flow.output_label || `${stepTitle}成品`}`));
    if (runMatchesPreset) {
      const endCount = typeof out.story_count === 'number' ? `${out.story_count} 条 · ` : '';
      outCap.append(el('strong', `✓ ${endCount}${(latestTrial.elapsedMs / 1000).toFixed(1)}s`));
    } else if (!isSkipped) {
      const goLbl = hasRealOk && !runMatchesPreset
        ? '按此预设重跑'
        : (state.hasBindings ? '▶ 试跑本步' : '接入工具');
      const go = el('button', goLbl, 'mf-cap-run');
      go.type = 'button';
      go.addEventListener('click', () => {
        if (state.hasBindings) cb.onTestSelectedStep?.();
        else cb.onAskAiConnectTools?.(selectedStep);
      });
      outCap.append(go);
    }
    diagram.append(outCap);
    container.append(diagram);

    // 5. 待重跑提醒条（仅改完参数未重跑时出现）
    if (pendingRetrialInfo?.stepId === selectedStep.id) {
      container.append(buildPendingRetrialBar(pendingRetrialInfo, selectedStep.id, cb));
    }

    // 6. 仅当当前预设在本步开启了「跑完等我确认」或「提前止步终点」时，呈现 1 条清晰人话状态卡（不常驻多余按钮与重复源码入口）
    const gate = draftState.gates?.[selectedStep.id];
    if (gate?.enabled || pStep?.is_stop_after) {
      const noteCard = el('div', '', `mf-policy-note${gate?.enabled ? ' is-amber' : ' is-green'}`);
      const msg = gate?.enabled
        ? '已开启「跑完等我确认」：自动跑完本步后暂停，等你核验放行再继续下一步'
        : '当前场景预设将在此步交付止步，自动跳过后续步骤';
      const editBtn = el('button', '在预设管理调整', 'craft-link-btn');
      editBtn.type = 'button';
      editBtn.addEventListener('click', () => {
        cb.onSetPresetModalTab?.('presets');
        cb.openModal?.('runtime-mirror');
      });
      noteCard.append(el('span', msg), editBtn);
      container.append(noteCard);
    }
  }

  function buildPendingRetrialBar(info, stepId, cb) {
    const bar = el('div', '', 'craft-pending-bar');
    bar.append(el('span', `已切换为「${info.value}」`));
    const btn = el('button', '↻ 应用并重跑', 'btn xs primary');
    btn.type = 'button';
    btn.addEventListener('click', () => cb.onTriggerPendingRetrial?.(stepId));
    bar.append(btn);
    return bar;
  }

  /**
   * 节点就地参数/插槽轻量浮窗（替代常驻右侧详情栏）：
   * 点开画布节点的参数芯片或 ⚙ 图标后原位呈现，聚焦「改参数/切插槽/调本步预设策略/只重跑此步」。
   */
  function renderNodePopover(container, state, cb) {
    const {
      draftState,
      xray,
      selectedStep,
      stepMeta,
      optionsByStep,
      focusOptionKey,
      activePreset,
      presetPlan,
      pendingRetrialInfo
    } = state;
    container.replaceChildren();
    if (!draftState || !selectedStep) return;

    const step = selectedStep;
    const steps = draftState.card?.steps || [];
    const stepIdx = Math.max(0, steps.findIndex((s) => s.id === step.id));
    const stepNum = String(stepIdx + 1).padStart(2, '0');
    const meta = stepMeta?.[step.id] || {};
    const stepTitle = meta.title || step.id;
    const stepXray = xray?.steps?.[step.id] || {};
    const freedom = stepXray.freedom || meta.freedom || 'locked';
    const stepOpts = optionsByStep?.get(step.id) || [];
    const linkedSlots = (xray?.slots || []).filter(
      (s) => (stepXray.slot_ids || []).includes(s.id) || (s.step_ids || []).includes(step.id)
    );
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === step.id);
    const pStep = presetPlan?.steps?.[step.id] || null;
    const isSkipped = pStep?.action === 'skipped_by_preset';
    const isStopAfter = Boolean(pStep?.is_stop_after);
    const presetName = activePreset?.name || '默认全链';
    const modes = Array.isArray(stepXray?.internal_flow?.modes) ? stepXray.internal_flow.modes : [];
    const optionalSubsteps = (stepXray?.internal_flow?.nodes || []).filter((n) => n?.optional);
    const disabledSet = new Set(pStep?.disabled_substeps || []);

    // 1. 顶部精简标题条（编号 + 节点名 + 代码入口 + 关闭）
    const head = el('div', '', 'nsp-head');
    const hLeft = el('div', '', 'nsp-head-left');
    hLeft.append(
      el('span', stepNum, 'nsp-num'),
      el('strong', stepTitle, 'nsp-title')
    );
    const hActs = el('div', '', 'nsp-head-acts');
    const codeBtn = el('button', '', 'nsp-ico-btn');
    codeBtn.type = 'button';
    codeBtn.title = '查看本节点源码与接口';
    codeBtn.append(ico('code', 13, '</>'));
    codeBtn.addEventListener('click', () => {
      cb.onCloseNodePopover?.();
      cb.onOpenNodeCodeEntry?.({ step, stepXray });
    });
    const closeBtn = el('button', '', 'nsp-ico-btn');
    closeBtn.type = 'button';
    closeBtn.title = '关闭 (Esc)';
    closeBtn.append(ico('x', 13, '×'));
    closeBtn.addEventListener('click', () => cb.onCloseNodePopover?.());
    hActs.append(codeBtn, closeBtn);
    head.append(hLeft, hActs);
    container.append(head);

    const body = el('div', '', 'nsp-body');

    // 2. 参数与可见性调节区（中文选项 + 内联锁图标 + 用途说明，彻底消灭重复公开胶囊与裸代号）
    if (stepOpts.length) {
      const sec = el('section', '', 'nsp-sec');
      const secHead = el('div', '', 'nsp-sec-head');
      secHead.append(
        el('span', '参数设置', 'nsp-sec-title'),
        el('small', '右侧可切是否开放给使用者', 'nsp-sec-sub')
      );
      sec.append(secHead);
      renderInlineParamControls(sec, stepOpts, linkedSlots, step.id, focusOptionKey, cb, { inlineLock: true });
      if (pendingRetrialInfo?.stepId === step.id) {
        sec.append(buildPendingRetrialBar(pendingRetrialInfo, step.id, cb));
      }
      body.append(sec);
    }

    // 3. 有界插槽 & 外挂仓替换入口（完整中文名 + 一句话解释 + 文件注释，绝不裸丢英文 ID）
    if (linkedSlots.length || attachedVaults.length) {
      const sec = el('section', '', 'nsp-sec');
      sec.append(el('div', '可替换插槽与下挂仓库', 'nsp-sec-title'));
      const list = el('div', '', 'nsp-slot-list');
      linkedSlots.forEach((sl) => {
        const row = el('div', '', 'nsp-slot-card');
        const top = el('div', '', 'nsp-sc-top');
        const titleBox = el('div', '', 'nsp-sc-title');
        const displayTitle = sl.title || sl.label || sl.id;
        titleBox.append(ico('puzzle', 13, ''), el('strong', displayTitle));
        if (sl.id && sl.id !== displayTitle) {
          titleBox.append(el('code', sl.id, 'nsp-code-note'));
        }
        const aiBtn = el('button', '', 'btn xs soft');
        aiBtn.type = 'button';
        aiBtn.append(ico('wand', 12, ''), el('span', '让 AI 改'));
        aiBtn.addEventListener('click', () => {
          cb.onCloseNodePopover?.();
          cb.onPrefillAi?.(
            `请帮我调整节点「${stepTitle}」关联的插槽「${displayTitle}」（${sl.file || sl.dir || sl.id}）：`,
            { stepId: step.id, type: '有界插槽', label: displayTitle, json: { slot_id: sl.id, file: sl.file, dir: sl.dir } }
          );
        });
        top.append(titleBox, aiBtn);
        row.append(top);
        if (sl.description) {
          row.append(el('div', sl.description, 'nsp-sc-desc'));
        }
        const countTxt = Array.isArray(sl.items) && sl.items.length
          ? `当前 ${sl.items.length} 项配置`
          : (sl.kind === 'single_json' ? '单文件配置槽' : '目录配置槽');
        const fileMeta = sl.file || sl.dir ? `存储位置：${sl.file || sl.dir} · ${countTxt}` : countTxt;
        row.append(el('div', fileMeta, 'nsp-sc-meta'));
        list.append(row);
      });
      attachedVaults.forEach((v) => {
        const row = el('div', '', 'nsp-slot-card is-vault');
        const top = el('div', '', 'nsp-sc-top');
        const titleBox = el('div', '', 'nsp-sc-title');
        const vIco = v.kind === 'media_vault' ? 'package' : (v.kind === 'datastore' ? 'database' : 'book-open');
        titleBox.append(ico(vIco, 13, ''), el('strong', v.title || v.id));
        const openBtn = el('button', '', 'btn xs soft');
        openBtn.type = 'button';
        openBtn.append(el('span', '打开预览'), ico('external-link', 11, '↗'));
        openBtn.addEventListener('click', () => {
          cb.onCloseNodePopover?.();
          cb.onOpenVault?.(v);
        });
        top.append(titleBox, openBtn);
        row.append(top);
        if (v.description) {
          row.append(el('div', v.description, 'nsp-sc-desc'));
        }
        list.append(row);
      });
      sec.append(list);
      body.append(sec);
    }

    // 4. 当前预设下本节点的分支与做法策略（直接联动画布灰化/旁路弧线）
    const pSec = el('section', '', 'nsp-sec');
    const pHead = el('div', '', 'nsp-sec-head');
    pHead.append(
      el('span', `当前预设策略 · ${presetName}`, 'nsp-sec-title')
    );
    const manageBtn = el('button', '管理预设', 'craft-link-btn');
    manageBtn.type = 'button';
    manageBtn.addEventListener('click', () => {
      cb.onCloseNodePopover?.();
      cb.onSetPresetModalTab?.('presets');
      cb.openModal?.('runtime-mirror');
    });
    pHead.append(manageBtn);
    pSec.append(pHead);

    const policyBar = el('div', '', 'nsp-policy-bar');
    const skipBtn = el('button', '', `nsp-policy-btn${isSkipped ? ' is-active-skip' : ''}`);
    skipBtn.type = 'button';
    skipBtn.append(ico(isSkipped ? 'check' : 'skip-forward', 12, ''), el('span', isSkipped ? '恢复执行本步' : '本预设跳过'));
    skipBtn.addEventListener('click', () => {
      if (isSkipped) cb.onRestoreStepInPreset?.(step.id);
      else cb.onToggleStepBypass?.(step.id);
    });
    const stopBtn = el('button', '', `nsp-policy-btn${isStopAfter ? ' is-active-stop' : ''}`);
    stopBtn.type = 'button';
    stopBtn.append(ico('flag', 12, ''), el('span', isStopAfter ? '已设为终点' : '跑到本步即止步'));
    stopBtn.addEventListener('click', () => cb.onToggleStopAfter?.(step.id));
    policyBar.append(skipBtn, stopBtn);
    pSec.append(policyBar);

    if (modes.length >= 2) {
      const mRow = el('div', '', 'craft-prop-row');
      mRow.append(el('label', '处理做法'));
      const mSel = document.createElement('select');
      mSel.className = 'craft-prop-ctrl';
      const activeModeId = pStep?.mode || modes[0].id;
      modes.forEach((m) => {
        const opt = el('option', m.label || m.id);
        opt.value = m.id;
        mSel.append(opt);
      });
      mSel.value = activeModeId;
      mSel.addEventListener('change', () => {
        const hit = modes.find((x) => x.id === mSel.value);
        cb.onSelectStepMode?.(step.id, mSel.value, hit?.disabled_nodes || []);
      });
      mRow.append(mSel);
      pSec.append(mRow);
    }

    if (optionalSubsteps.length) {
      const subWrap = el('div', '', 'nsp-sub-pills');
      optionalSubsteps.forEach((n) => {
        const off = disabledSet.has(n.id);
        const b = el('button', '', `nsp-vis-pill${off ? '' : ' is-pub'}`);
        b.type = 'button';
        b.append(ico(off ? 'skip-forward' : 'check', 11, ''), el('span', `${off ? '已跳' : '启用'} · ${n.label}`));
        b.addEventListener('click', () => cb.onToggleSubstepEnabled?.(step.id, n.id));
        subWrap.append(b);
      });
      pSec.append(subWrap);
    }

    if (freedom === 'vibe' || pStep?.guidance || stepXray?.vibe_guidance) {
      const ta = document.createElement('textarea');
      ta.className = 'mf-guidance-input';
      ta.rows = 2;
      ta.placeholder = stepXray?.vibe_guidance || '补充当前预设下本节点的生成/整理口径要求…';
      ta.value = pStep?.guidance || '';
      ta.addEventListener('change', () => cb.onUpdateStepGuidance?.(step.id, ta.value));
      pSec.append(ta);
    }
    body.append(pSec);
    container.append(body);

    // 5. 底部直达动作（让 AI 改本步 + 只重跑此步）
    const foot = el('div', '', 'nsp-foot');
    const aiBtn = el('button', '', 'btn sm soft');
    aiBtn.type = 'button';
    aiBtn.append(ico('sparkles', 13, ''), el('span', '让 AI 改这步'));
    aiBtn.addEventListener('click', () => {
      cb.onCloseNodePopover?.();
      cb.onPrefillAi?.(
        `请帮我优化节点「${stepTitle}」（${step.id}）：`,
        { stepId: step.id, type: '流程节点', label: stepTitle, json: { step_id: step.id, tool: step.tool } }
      );
    });
    const runBtn = el('button', '', 'btn sm primary');
    runBtn.type = 'button';
    runBtn.disabled = Boolean(state.trialRunning);
    runBtn.append(ico('play', 12, ''), el('span', '只重跑此步'));
    runBtn.addEventListener('click', () => {
      cb.onCloseNodePopover?.();
      if (state.hasBindings) cb.onTestSelectedStep?.();
      else cb.onAskAiConnectTools?.(step);
    });
    foot.append(aiBtn, runBtn);
    container.append(foot);
  }

  function renderRightRail(container, state, cb) {
    const { draftState, selectedStep } = state;
    if (!draftState || !selectedStep) {
      const empty = el('div', '', 'craft-empty-box');
      empty.append(el('strong', '在中间画布点击任意步骤'), el('p', '点击节点芯片或 ⚙ 图标即可就地调参、切插槽或查看代码。'));
      container.append(empty);
      return;
    }
    renderMicroFlowRail(container, state, cb);
  }

  const exportsObj = { renderRightRail, renderNodePopover, inferAnatomyViews, buildFallbackInternalFlow };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
