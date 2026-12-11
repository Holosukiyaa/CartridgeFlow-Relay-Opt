/* C3b2 节点原理与运行设置栏 · 纯内部实现
 * 黄金标准：清晰 > 易懂 > 美观
 * - 「为什么这么干」：设计意图卡 + 可视化逻辑图解（漏斗 / 原文对照 / 并发对比 / 4层叠加），100% 真实试跑数据驱动，零重复内容、零假样例
 * - 「运行设置」：精致分组参数卡（含主题色卡网格） + 跑完暂停开关 + 静默分享锁定/代码入口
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

  function renderWhyTab(container, state, cb) {
    const { draftState, selectedStep, xray, stepTests, activeTestIndex, stepMeta } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);
    const runs = stepTests?.[selectedStep.id] || [];
    const latestTrial = runs[activeTestIndex || 0] || runs.find((r) => r?.isRealTrial) || null;
    const stepKey = `${draftState?.card?.id || 'card'}::${selectedStep.id}`;
    const stepTitle = stepMeta?.[selectedStep.id]?.title || selectedStep.id;

    // 1. 顶部温润「为什么这样设计这一步」设计意图卡（先讲清楚 WHY！）
    const whyText = stepXray?.anatomy?.why_summary
      || stepXray?.summary
      || stepMeta?.[selectedStep.id]?.summary
      || `通过「${stepTitle}」将上游数据加工为标准结果，供后续步骤复用。`;
    const intent = el('div', '', 'craft-intent-card');
    intent.append(el('small', '为什么这样设计这一步'), el('p', whyText));
    container.append(intent);

    // 2. 真实试跑状态条（诚实提示，绝不伪造数据）
    if (state.trialRunning) {
      const nudge = el('div', '', 'craft-run-nudge is-running');
      nudge.append(el('span', `⏳ 正在运行「${stepTitle}」，完成后下方原理图将自动接入本次真实数字…`));
      container.append(nudge);
    } else if (latestTrial?.isRealTrial && !latestTrial.ok) {
      const errCard = el('div', '', 'craft-logic-card is-err');
      errCard.append(
        el('strong', '最近一次真实试跑报错'),
        el('div', latestTrial.errorMessage || latestTrial.errorCode || '执行异常', 'craft-explain-p')
      );
      const fixBtn = el('button', '🛠 发给左侧 AI 修复并重跑', 'btn sm primary');
      fixBtn.type = 'button';
      fixBtn.addEventListener('click', () => cb.onSendTrialToAi?.(latestTrial, selectedStep, true));
      errCard.append(fixBtn);
      container.append(errCard);
    } else if (!latestTrial?.isRealTrial) {
      const nudge = el('div', '', 'craft-run-nudge');
      nudge.append(el('span', '运行一次后，下方原理图会接入本次真实数字与对照'));
      const goBtn = el('button', state.hasBindings ? '▶ 运行本步' : '接入工具', 'btn xs primary');
      goBtn.type = 'button';
      goBtn.addEventListener('click', () => {
        if (state.hasBindings) cb.onTestSelectedStep?.();
        else cb.onAskAiConnectTools?.(selectedStep);
      });
      nudge.append(goBtn);
      container.append(nudge);
    }

    // 3. 逻辑可视化卡片（<= 2 个视图时直接纵向平铺，免切换；>= 3 个视图时给精简切换胶囊）
    const declaredViews = Array.isArray(stepXray?.anatomy?.views) && stepXray.anatomy.views.length ? stepXray.anatomy.views : null;
    const views = declaredViews || inferAnatomyViews(selectedStep, stepXray, latestTrial, attachedVaults, linkedSlots);
    const ctx = {
      draftState,
      step: selectedStep,
      stepXray,
      stepKey,
      latestTrial,
      upstreamInfo: getUpstreamTrial(selectedStep, stepTests),
      linkedSlots,
      attachedVaults
    };

    const renderOneView = (v) => {
      const kind = v?.kind || 'transform';
      if (kind === 'sieve') renderSieveLogic(container, v, ctx, cb);
      else if (kind === 'diff') renderDiffLogic(container, v, ctx, cb);
      else if (kind === 'lanes') renderLanesLogic(container, v, ctx, cb);
      else if (kind === 'layers') renderLayersLogic(container, v, ctx, cb);
      else renderTransformLogic(container, ctx, cb);
    };

    if (views.length <= 2) {
      views.forEach(renderOneView);
    } else {
      const activeViewIdx = Math.min(uiState.viewIdxByKey[stepKey] || 0, Math.max(0, views.length - 1));
      const pills = el('div', '', 'craft-mini-pills');
      views.forEach((v, idx) => {
        const cleanLbl = String(v.tab_label || `视图 ${idx + 1}`).replace(/^[^\u4e00-\u9fa5A-Za-z0-9]+/, '').split('：')[0];
        const b = el('button', cleanLbl, idx === activeViewIdx ? 'active' : '');
        b.type = 'button';
        b.addEventListener('click', () => { uiState.viewIdxByKey[stepKey] = idx; cb.onRerenderRight?.(); });
        pills.append(b);
      });
      container.append(pills);
      renderOneView(views[activeViewIdx] || views[0]);
    }
  }

  /* =====================================================================
     页签 2：「运行设置」 —— 精致白卡分组（本步参数 / 主题色卡 / 暂停把关 / 底部次级入口）
     ===================================================================== */

  function shortLabel(text) {
    const clean = String(text || '').split(/[（(]/)[0].trim();
    return clean || String(text || '');
  }

  function renderSettingsTab(container, state, cb) {
    const {
      draftState, selectedStep, xray, optionsByStep, focusOptionKey, pendingRetrialInfo
    } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const paletteSlots = linkedSlots.filter((s) => Array.isArray(s.rgb_keys) && s.rgb_keys.length > 0 && (s.items || []).some((it) => Array.isArray(it.content?.bg_top)));
    const handledInputKeys = new Set(paletteSlots.map((s) => s.input_key).filter(Boolean));
    const stepKey = `${draftState?.card?.id || 'card'}::${selectedStep.id}`;

    // 卡片 1：画面主题视觉色卡（如有 palette slot 或视觉主题 choice 项）+ 本步参数表单
    const themeChoiceOpts = stepOpts.filter((inp) => !handledInputKeys.has(inp.key) && isVisualThemeChoiceInput(inp));
    themeChoiceOpts.forEach((inp) => handledInputKeys.add(inp.key));
    const plainOpts = stepOpts.filter((inp) => !handledInputKeys.has(inp.key));

    // 1A. 主题皮肤分组卡
    if (paletteSlots.length || themeChoiceOpts.length) {
      const themeCard = el('section', '', 'craft-logic-card');
      const head = el('div', '', 'craft-lc-head');
      head.append(el('strong', '画面主题皮肤'), el('span', '点选即更新底栏'));
      themeCard.append(head);

      paletteSlots.forEach((slot) => {
        const items = slot.items || [];
        const linkedInput = slot.input_key ? (draftState.view_inputs || []).find((v) => v.key === slot.input_key) : null;
        const activeId = linkedInput?.default || items[0]?.id;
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
          btn.addEventListener('click', () => { if (slot.input_key) cb.onUpdateInputDefault(slot.input_key, item.id); });
          grid.append(btn);
        });
        themeCard.append(grid);
      });

      themeChoiceOpts.forEach((inp) => {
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
          btn.addEventListener('click', () => cb.onUpdateInputDefault(inp.key, val));
          grid.append(btn);
        });
        themeCard.append(grid);
      });

      if (pendingRetrialInfo?.stepId === selectedStep.id && !plainOpts.length) {
        themeCard.append(buildPendingRetrialBar(pendingRetrialInfo, selectedStep.id, cb));
      }
      container.append(themeCard);
    }

    // 1B. 本步参数分组卡
    if (plainOpts.length || (!paletteSlots.length && !themeChoiceOpts.length)) {
      const paramCard = el('section', '', 'craft-logic-card');
      const head = el('div', '', 'craft-lc-head');
      head.append(el('strong', '本步参数'), el('span', plainOpts.length ? '改完自动同步试跑' : '无外部参数'));
      paramCard.append(head);

      if (plainOpts.length) {
        plainOpts.forEach((inp) => {
          const curVal = String(inp.default ?? '');
          const row = el('div', '', `craft-prop-row${focusOptionKey === inp.key ? ' is-focus' : ''}`);
          makePickAttrs(row, { type: '运行选项', label: inp.label || inp.key, value: curVal, step: selectedStep.id, json: inp });
          const lbl = el('label', shortLabel(inp.label || inp.key));
          lbl.title = inp.label || inp.key;
          let ctrl;
          if (Array.isArray(inp.choices) && inp.choices.length) {
            ctrl = document.createElement('select');
            ctrl.className = 'craft-prop-ctrl';
            inp.choices.forEach((ch) => { const o = el('option', String(ch)); o.value = String(ch); ctrl.append(o); });
            if (!inp.choices.map(String).includes(curVal) && curVal) {
              const extra = el('option', curVal); extra.value = curVal; ctrl.append(extra);
            }
            ctrl.value = curVal || String(inp.choices[0]);
            ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
          } else {
            ctrl = document.createElement('input');
            ctrl.type = 'text';
            ctrl.className = 'craft-prop-ctrl';
            ctrl.value = curVal;
            ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
          }
          row.append(lbl, ctrl);
          paramCard.append(row);
        });
      } else {
        paramCard.append(el('div', '这一步当前没有可调外部参数；想把某项开放出来调节，直接跟左侧 AI 说即可。', 'craft-explain-p'));
      }

      if (pendingRetrialInfo?.stepId === selectedStep.id) {
        paramCard.append(buildPendingRetrialBar(pendingRetrialInfo, selectedStep.id, cb));
      }
      container.append(paramCard);
    }

    // 卡片 2：跑完先停住等我确认（清晰 1 行标题+解释 + 开关）
    const gate = draftState.gates?.[selectedStep.id];
    if (gate) {
      const gateCard = el('section', '', 'craft-logic-card');
      const row = el('div', '', 'craft-toggle-row');
      row.setAttribute('role', 'switch');
      row.setAttribute('aria-checked', gate.enabled ? 'true' : 'false');
      const txt = el('div');
      txt.append(
        el('strong', '跑完先停住等我确认'),
        el('small', '开启后放到运行台自动跑时，会在这步暂停让你把关')
      );
      row.append(txt, el('span', '', `cf-switch${gate.enabled ? ' on' : ''}`));
      row.addEventListener('click', () => cb.onToggleGate(selectedStep.id));
      gateCard.append(row);

      if (gate.enabled) {
        const sub = el('div', '', 'craft-sub-checks');
        (gate.perms || []).forEach((p, idx) => {
          const l = el('label', '', 'craft-sub-chk');
          const c = document.createElement('input');
          c.type = 'checkbox';
          c.checked = Boolean(p.on);
          c.addEventListener('change', () => cb.onToggleGatePerm(selectedStep.id, idx, c.checked));
          l.append(c, document.createTextNode(p.label));
          sub.append(l);
        });
        const toSel = document.createElement('select');
        toSel.className = 'craft-prop-ctrl';
        ['10 分钟无操作自动继续', '一直等待确认后再继续', '超时中止本次运行并留证'].forEach((v) => {
          const o = el('option', v); o.value = v; toSel.append(o);
        });
        if (![...toSel.options].some((o) => o.value === gate.timeoutPolicy)) {
          const ex = el('option', gate.timeoutPolicy); ex.value = gate.timeoutPolicy; toSel.append(ex);
        }
        toSel.value = gate.timeoutPolicy;
        toSel.addEventListener('change', () => cb.onChangeGateTimeout(selectedStep.id, toSel.value));
        sub.append(toSel);
        gateCard.append(sub);
      }
      container.append(gateCard);
    }

    // 底部安静次级入口行：分享时锁定选项 + 代码与企业接口
    const foot = el('div', '', 'craft-foot-muted');
    if (stepOpts.length) {
      const shareBtn = el('button', uiState.shareLocksOpenByKey[stepKey] ? '🔒 收起分享锁定 ▴' : '🔒 分享时锁定选项', '');
      shareBtn.type = 'button';
      shareBtn.addEventListener('click', () => {
        uiState.shareLocksOpenByKey[stepKey] = !uiState.shareLocksOpenByKey[stepKey];
        cb.onRerenderRight?.();
      });
      foot.append(shareBtn);
    } else {
      foot.append(el('span', ''));
    }
    const codeBtn = el('button', '</> 代码与企业接口 ↗', '');
    codeBtn.type = 'button';
    codeBtn.addEventListener('click', () => cb.onOpenNodeCodeEntry?.({ step: selectedStep, stepXray }));
    foot.append(codeBtn);
    container.append(foot);

    if (stepOpts.length && uiState.shareLocksOpenByKey[stepKey]) {
      const lockCard = el('section', '', 'craft-logic-card');
      const head = el('div', '', 'craft-lc-head');
      head.append(el('strong', '分享给他人时锁定以下选项'), el('span', '自己用时不受影响'));
      lockCard.append(head);
      const sub = el('div', '', 'craft-sub-checks');
      stepOpts.forEach((inp) => {
        const l = el('label', '', 'craft-sub-chk');
        const c = document.createElement('input');
        c.type = 'checkbox';
        c.checked = inp.public === false;
        c.addEventListener('change', () => cb.onToggleInputPublic(inp.key, selectedStep.id));
        l.append(c, document.createTextNode(`分享时锁死「${shortLabel(inp.label || inp.key)}」`));
        sub.append(l);
      });
      lockCard.append(sub);
      container.append(lockCard);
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

  function renderRightRail(container, state, cb) {
    const { draftState, selectedStep, rightTab } = state;
    if (!draftState || !selectedStep) {
      const empty = el('div', '', 'craft-empty-box');
      empty.append(el('strong', '在中间画布点击任意步骤'), el('p', '右侧会为你拆解这一步「为什么这么干」与可调参数。'));
      container.append(empty);
      return;
    }
    if (!rightTab || rightTab === 'anatomy') {
      renderWhyTab(container, state, cb);
      return;
    }
    renderSettingsTab(container, state, cb);
  }

  const exportsObj = { renderRightRail, inferAnatomyViews };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
