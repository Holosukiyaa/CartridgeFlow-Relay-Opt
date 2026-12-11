/* C3b2 极简节点详情与设置栏 · 纯内部实现（Figma 克制风，100% 真实试跑数据驱动，零横幅、零假样例、零业务硬编码） */
(function (global) {
  'use strict';

  const uiState = {
    viewIdxByKey: {},
    diffSampleByKey: {},
    layerHiddenByKey: {}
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

  function inferThemeColors(themeVal, linkedSlots) {
    const t = String(themeVal || '').toLowerCase();
    for (const slot of linkedSlots || []) {
      const hit = (slot.items || []).find((it) => it.id === themeVal);
      if (hit?.content?.bg_top) {
        const top = hit.content.bg_top;
        const dark = Array.isArray(top) && (top[0] * 0.299 + top[1] * 0.587 + top[2] * 0.114) < 120;
        return { bg: rgb(top), fg: dark ? '#f1f2f8' : '#1e1f26', dark };
      }
    }
    if (t.includes('night') || t.includes('dark') || t.includes('cyber')) return { bg: '#191a24', fg: '#f1f2f8', dark: true };
    if (t.includes('slate') || t.includes('blue')) return { bg: '#1c2638', fg: '#f1f4fa', dark: true };
    return { bg: '#f8f6f1', fg: '#1e1f26', dark: false };
  }

  function buildQuietRow(mainText, subText, onEdit) {
    const row = el('div', '', 'quiet-row');
    row.append(el('span', mainText, 'q-main'));
    if (subText) row.append(el('span', subText, 'q-sub'));
    if (onEdit) {
      const btn = el('button', '改', 'calm-hover-edit');
      btn.type = 'button';
      btn.addEventListener('click', (ev) => { ev.stopPropagation(); onEdit(); });
      row.append(btn);
    }
    return row;
  }

  function buildMiniWave(seed, count) {
    const wrap = el('div', '', 'calm-lane-bars');
    const n = count || 30;
    for (let i = 0; i < n; i += 1) {
      const bar = document.createElement('span');
      bar.style.height = `${4 + ((i * 11 + seed * 7) % 13)}px`;
      wrap.append(bar);
    }
    return wrap;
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
          { id: 'l4', slot: 'sub', name: '底部字幕', default_on: true, prompt: `请调整步骤 ${step.id} 的字幕样式：` },
          { id: 'l3', slot: 'motion', name: '动效主卡片', default_on: true, prompt: `请调整步骤 ${step.id} 的动效与排版：` },
          { id: 'l2', slot: 'bg', name: '背景底板', default_on: true, prompt: `请调整步骤 ${step.id} 的背景底板配色：` },
          { id: 'l1', slot: 'audio', name: '同步配音轨', default_on: true, prompt: `请调整步骤 ${step.id} 的音轨或背景音量：` }
        ]
      }];
    }
    if (hasAudio || extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'timeline', 'chapters'])) {
      return [{ kind: 'lanes', stitch_gap: { label: '120ms', prompt: `请调整步骤 ${step.id} 条间停顿时长：` } }];
    }
    if (extractArrayByCandidateKeys(out, ['shots', 'stories', 'items', 'dossiers', 'clusters', 'articles', 'records', 'results', 'slides'])) {
      return [{ kind: 'sieve' }];
    }
    if (freedom === 'vibe') {
      return [{ kind: 'diff' }];
    }
    return [{ kind: 'transform' }];
  }

  /* ===== 页签 1：「怎么做的」（纯安静阅读态，无套盒、无横幅、hover 才露「改」） ===== */

  function renderSieveCalm(container, view, ctx, cb) {
    const { step, latestTrial } = ctx;
    const out = latestTrial.primaryOutput || {};
    const bindKeys = view.live_bind?.kept_keys || ['shots', 'stories', 'items', 'dossiers', 'clusters', 'articles', 'slides', 'records', 'results'];
    const found = extractArrayByCandidateKeys(out, bindKeys);
    const kept = (found?.list || []).slice(0, 8);

    const secKeep = el('div');
    const lblKeep = el('div', '', 'calm-sec-lbl');
    lblKeep.append(el('span', '本次保留'), el('span', `${found?.list?.length ?? kept.length} 条`));
    secKeep.append(lblKeep);
    const keepList = el('div', '', 'quiet-list');
    if (kept.length) {
      kept.forEach((it, i) => {
        const title = pickFirstStr(it, view.live_bind?.title_keys || ['title', 'headline', 'zh_title', 'chapter', 'name', 'id']) || `条目 #${i + 1}`;
        const tag = pickFirstStr(it, view.live_bind?.badge_keys || ['score', 'heat_score', 'kind', 'tag']) || `#${i + 1}`;
        const row = buildQuietRow(title, tag, () => {
          cb.onPrefillAi?.(`关于步骤 ${step.id} 本次保留的「${title}」，我想调整选稿或呈现方式：`, { stepId: step.id, type: '保留条目', label: title, json: it });
        });
        keepList.append(row);
      });
    } else {
      keepList.append(el('div', pickFirstStr(out, ['summary', 'title']) || '已执行完成', 'calm-muted-line'));
    }
    secKeep.append(keepList);
    container.append(secKeep);

    // 筛除规则 / 真实筛除样本
    const dropFound = extractArrayByCandidateKeys(out, ['dropped', 'dropped_samples', 'rejected', 'filtered', 'discarded']);
    const rules = Array.isArray(view.filter_rules) ? view.filter_rules : [];
    if (dropFound?.list?.length || rules.length) {
      container.append(el('div', '', 'calm-divider'));
      const secDrop = el('div');
      const lblDrop = el('div', '', 'calm-sec-lbl');
      lblDrop.append(el('span', dropFound?.list?.length ? '本次筛除' : '筛除条件'), el('span', dropFound?.list?.length ? `${dropFound.list.length} 条` : '生效中'));
      secDrop.append(lblDrop);
      const dropList = el('div', '', 'quiet-list');
      if (dropFound?.list?.length) {
        dropFound.list.slice(0, 6).forEach((d) => {
          const title = pickFirstStr(d, ['title', 'headline', 'name']) || '已筛除';
          const reason = pickFirstStr(d, ['reason', 'stamp', 'status']) || '规则筛除';
          dropList.append(buildQuietRow(title, reason, () => {
            cb.onPrefillAi?.(`请调整步骤 ${step.id} 因「${reason}」筛除《${title}》的规则：`, { stepId: step.id, type: '筛除规则', label: reason });
          }));
        });
      } else {
        rules.forEach((r) => {
          dropList.append(buildQuietRow(r.stamp || r.title, r.desc || r.title, () => {
            cb.onPrefillAi?.(r.prompt || `请调整步骤 ${step.id} 的筛除规则「${r.stamp || r.title}」：`, { stepId: step.id, type: '筛除规则', label: r.stamp || r.title });
          }));
        });
      }
      secDrop.append(dropList);
      container.append(secDrop);
    }
  }

  function renderDiffCalm(container, view, ctx, cb) {
    const { step, stepKey, latestTrial, upstreamInfo } = ctx;
    const out = latestTrial.primaryOutput || {};

    if (view.prompt_knob?.label) {
      const cleanLabel = String(view.prompt_knob.label).replace(/^💬\s*/, '');
      container.append(buildQuietRow(cleanLabel, '', () => {
        cb.onPrefillAi?.(view.prompt_knob.prompt || `请修改步骤 ${step.id} 的改写口径：`, { stepId: step.id, type: '改写口径', label: cleanLabel });
      }));
    }

    const found = extractArrayByCandidateKeys(out, ['shots', 'stories', 'items', 'slides', 'dossiers', 'records']);
    const upOut = upstreamInfo?.run?.primaryOutput || null;
    const upFound = upOut ? extractArrayByCandidateKeys(upOut, ['items', 'clusters', 'stories', 'shots', 'records']) : null;

    let samples = [];
    if (found?.list?.length) {
      samples = found.list.slice(0, 6).map((it, i) => {
        const upIt = upFound?.list?.[i] || null;
        const before = pickFirstStr(it, ['raw_title', 'orig_title', 'original_text', 'source_excerpt', 'raw_summary'])
          || (upIt ? pickFirstStr(upIt, ['title', 'headline', 'summary']) : '')
          || pickFirstStr(it, ['title', 'headline', 'source'])
          || '上游输入数据';
        const after = pickFirstStr(it, ['voiceover', 'narration', 'script', 'narration_fact', 'summary', 'zh_summary', 'headline', 'title'])
          || JSON.stringify(it).slice(0, 180);
        return { tag: `#${i + 1}`, before, after, raw: it };
      });
    } else {
      samples = [{
        tag: '#1',
        before: (upOut && pickFirstStr(upOut, ['summary', 'title'])) || '上游输入上下文',
        after: pickFirstStr(out, ['summary', 'episode_title', 'opening_hook', 'title']) || '已生成结果',
        raw: out
      }];
    }

    const activeIdx = Math.min(uiState.diffSampleByKey[stepKey] || 0, Math.max(0, samples.length - 1));
    if (samples.length > 1) {
      const idxBar = el('div', '', 'calm-sub-links');
      samples.forEach((s, i) => {
        const b = el('button', s.tag, i === activeIdx ? 'active' : '');
        b.type = 'button';
        b.addEventListener('click', () => { uiState.diffSampleByKey[stepKey] = i; cb.onRerenderRight?.(); });
        idxBar.append(b);
      });
      container.append(idxBar);
    }

    const cur = samples[activeIdx] || samples[0];
    const blk = el('div', '', 'calm-diff-block');
    const b1 = el('div', '', 'calm-diff-box');
    b1.append(el('small', '原始素材'), el('div', cur.before));
    const b2 = el('div', '', 'calm-diff-box is-after');
    b2.append(el('small', '改写产出'), el('div', cur.after));
    blk.append(b1, b2);
    container.append(blk);
  }

  function renderLanesCalm(container, view, ctx, cb) {
    const { step, latestTrial } = ctx;
    const out = latestTrial.primaryOutput || {};
    const voiceTxt = out.voice_label || out.voice_key || latestTrial.inputsUsed?.voice || '';
    const segsFound = extractArrayByCandidateKeys(out, ['segments', 'tracks', 'clips', 'timeline', 'chapters']);
    const lanes = (segsFound?.list || []).slice(0, 8).map((seg, i) => {
      let dur = '';
      if (typeof seg?.duration_sec === 'number') dur = `${seg.duration_sec.toFixed(1)}s`;
      else if (typeof seg?.duration === 'number') dur = `${seg.duration.toFixed(1)}s`;
      else if (typeof seg?.a === 'number' && typeof seg?.b === 'number') dur = `${Math.max(0.1, seg.b - seg.a).toFixed(1)}s`;
      else if (typeof seg?.start_sec === 'number' && typeof seg?.end_sec === 'number') dur = `${Math.max(0.1, seg.end_sec - seg.start_sec).toFixed(1)}s`;
      else dur = pickFirstStr(seg, ['duration', 'timecode']) || `#${i + 1}`;
      return { tag: `#${i + 1}`, dur, seed: i + 2 };
    });

    const sec = el('div');
    const lbl = el('div', '', 'calm-sec-lbl');
    lbl.append(el('span', `${lanes.length || 1} 路并行配音`), el('span', voiceTxt || (typeof out.duration_sec === 'number' ? `${out.duration_sec.toFixed(1)}s` : '')));
    sec.append(lbl);

    const list = el('div', '', 'calm-lane-flat');
    (lanes.length ? lanes : [{ tag: '#1', dur: typeof out.duration_sec === 'number' ? `${out.duration_sec.toFixed(1)}s` : '', seed: 2 }]).forEach((ln) => {
      const row = el('div', '', 'calm-lane-item');
      row.append(el('span', ln.tag), buildMiniWave(ln.seed, 28), el('span', ln.dur, 'calm-mono-r'));
      list.append(row);
    });
    sec.append(list);
    container.append(sec);

    container.append(el('div', '', 'calm-divider'));
    const gapLabel = view.stitch_gap?.label || '120ms';
    container.append(buildQuietRow('条间自然停顿', gapLabel, () => {
      cb.onPrefillAi?.(view.stitch_gap?.prompt || `请调整步骤 ${step.id} 条间停顿时长：`, { stepId: step.id, type: '停顿气口', label: gapLabel });
    }));
  }

  function renderLayersCalm(container, view, ctx, cb) {
    const { step, stepKey, latestTrial, linkedSlots } = ctx;
    const out = latestTrial.primaryOutput || {};
    const layers = Array.isArray(view.layers) ? view.layers : [];
    const hiddenMap = uiState.layerHiddenByKey[stepKey] || (uiState.layerHiddenByKey[stepKey] = {});
    const activeTheme = out.theme || out.template_name || latestTrial.inputsUsed?.theme || latestTrial.inputsUsed?.template || '';
    const th = inferThemeColors(activeTheme, linkedSlots);
    const realModules = Array.isArray(out.unique_modules) ? out.unique_modules : [];

    const isHidden = (slotName) => {
      const m = layers.find((l) => l.slot === slotName);
      if (!m) return false;
      const k = m.id || slotName;
      return k in hiddenMap ? Boolean(hiddenMap[k]) : m.default_on === false;
    };

    // 轻量结构示意框（绝不和底栏重复放第二个视频播放器！）
    const schem = el('div', '', 'calm-schematic');
    const bgEl = el('div', '', `cs-bg${isHidden('bg') ? ' is-off' : ''}`);
    bgEl.style.background = th.bg;
    const motEl = el('div', '', `cs-motion${isHidden('motion') ? ' is-off' : ''}`);
    motEl.style.color = th.fg;
    motEl.append(el('span', '动效主画面'), el('span', realModules[0] || activeTheme || 'motion', 'cs-tag'));
    const subEl = el('div', '同步字幕层', `cs-sub${isHidden('sub') ? ' is-off' : ''}`);
    schem.append(bgEl, motEl, subEl);
    container.append(schem);

    // Figma 左侧风格平铺图层列表
    const sec = el('div');
    const lbl = el('div', '', 'calm-sec-lbl');
    lbl.append(el('span', '画面图层'), el('span', '点眼睛开关'));
    sec.append(lbl);

    layers.forEach((ld) => {
      const key = ld.id || ld.slot || ld.name;
      const hidden = key in hiddenMap ? Boolean(hiddenMap[key]) : ld.default_on === false;
      const cleanName = String(ld.name || key).replace(/^L\d\s*·\s*/, '');
      let dispName = cleanName;
      if (ld.slot === 'bg' && activeTheme) dispName = `底板 · ${activeTheme}`;
      else if (ld.slot === 'motion' && realModules.length) dispName = `动效 · ${realModules.length} 个模块`;

      const line = el('div', '', `calm-layer-line${hidden ? ' is-off' : ''}`);
      const eye = el('button', hidden ? '—' : '👁', 'calm-eye-ico');
      eye.type = 'button';
      eye.addEventListener('click', (ev) => {
        ev.stopPropagation();
        hiddenMap[key] = !hidden;
        cb.onRerenderRight?.();
      });
      const editBtn = el('button', '改', 'calm-hover-edit');
      editBtn.type = 'button';
      editBtn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        cb.onPrefillAi?.(ld.prompt || `请调整步骤 ${step.id} 的「${cleanName}」：`, { stepId: step.id, type: '画面图层', label: cleanName });
      });
      line.append(eye, el('span', dispName, 'q-main'), editBtn);
      sec.append(line);
    });
    container.append(sec);
  }

  function renderTransformCalm(container, ctx, cb) {
    const { step, stepXray, latestTrial } = ctx;
    const out = latestTrial.primaryOutput || {};
    const list = el('div', '', 'quiet-list');
    list.append(
      buildQuietRow('执行工具', `${step.tool} · ${(latestTrial.elapsedMs / 1000).toFixed(1)}s`, null),
      buildQuietRow('产出摘要', pickFirstStr(out, ['summary', 'episode_title', 'title']) || `${Object.keys(out).length} 项字段`, () => {
        cb.onPrefillAi?.(`请帮我调整步骤 ${step.id} 的处理结果：`, { stepId: step.id, type: '步骤逻辑', label: step.id });
      })
    );
    if (stepXray?.summary) container.append(el('p', stepXray.summary, 'calm-muted-line'));
    container.append(list);
  }

  function renderHowTab(container, state, cb) {
    const { draftState, selectedStep, xray, stepTests, activeTestIndex, stepMeta } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const attachedVaults = (xray?.attached_vaults || []).filter((v) => v.attached_to_step === selectedStep.id);
    const runs = stepTests?.[selectedStep.id] || [];
    const latestTrial = runs[activeTestIndex || 0] || runs.find((r) => r?.isRealTrial) || null;
    const stepKey = `${draftState?.card?.id || 'card'}::${selectedStep.id}`;
    const stepTitle = stepMeta?.[selectedStep.id]?.title || selectedStep.id;

    if (state.trialRunning) {
      const empty = el('div', '', 'calm-empty calm-empty-side');
      empty.append(el('p', `正在运行「${stepTitle}」…`));
      container.append(empty);
      return;
    }

    if (latestTrial?.isRealTrial && !latestTrial.ok) {
      const empty = el('div', '', 'calm-empty calm-empty-side');
      empty.append(el('p', latestTrial.errorMessage || '最近一次试跑报错'));
      const fixBtn = el('button', '发给 AI 修复', 'btn sm primary');
      fixBtn.type = 'button';
      fixBtn.addEventListener('click', () => cb.onSendTrialToAi?.(latestTrial, selectedStep, true));
      empty.append(fixBtn);
      container.append(empty);
      return;
    }

    if (!latestTrial?.isRealTrial || !latestTrial.ok) {
      const empty = el('div', '', 'calm-empty calm-empty-side');
      empty.append(el('p', `运行一次后，这里会用本次真实数据拆解「${stepTitle}」是怎么做的`));
      const btn = el('button', state.hasBindings ? '运行本步' : '让 AI 接入工具', 'btn sm primary');
      btn.type = 'button';
      btn.addEventListener('click', () => {
        if (state.hasBindings) cb.onTestSelectedStep?.();
        else cb.onAskAiConnectTools?.(selectedStep);
      });
      empty.append(btn);
      container.append(empty);
      return;
    }

    const declaredViews = Array.isArray(stepXray?.anatomy?.views) && stepXray.anatomy.views.length ? stepXray.anatomy.views : null;
    const views = declaredViews || inferAnatomyViews(selectedStep, stepXray, latestTrial, attachedVaults, linkedSlots);
    const activeViewIdx = Math.min(uiState.viewIdxByKey[stepKey] || 0, Math.max(0, views.length - 1));
    const view = views[activeViewIdx] || views[0];

    if (views.length > 1) {
      const subLinks = el('div', '', 'calm-sub-links');
      views.forEach((v, idx) => {
        const cleanLbl = String(v.tab_label || `视图 ${idx + 1}`).replace(/^[^\u4e00-\u9fa5A-Za-z0-9]+/, '').split('：')[0];
        const b = el('button', cleanLbl, idx === activeViewIdx ? 'active' : '');
        b.type = 'button';
        b.addEventListener('click', () => { uiState.viewIdxByKey[stepKey] = idx; cb.onRerenderRight?.(); });
        subLinks.append(b);
      });
      container.append(subLinks);
    }

    const ctx = {
      step: selectedStep,
      stepXray,
      stepKey,
      latestTrial,
      upstreamInfo: getUpstreamTrial(selectedStep, stepTests),
      linkedSlots
    };
    const kind = view?.kind || 'transform';
    if (kind === 'sieve') renderSieveCalm(container, view, ctx, cb);
    else if (kind === 'diff') renderDiffCalm(container, view, ctx, cb);
    else if (kind === 'lanes') renderLanesCalm(container, view, ctx, cb);
    else if (kind === 'layers') renderLayersCalm(container, view, ctx, cb);
    else renderTransformCalm(container, ctx, cb);
  }

  /* ===== 页签 2：「设置」（纯粹 Figma 右侧属性栏：平铺左标签+右控件、1 行开关、0 彩色横幅） ===== */

  function renderSettingsTab(container, state, cb) {
    const {
      draftState, selectedStep, xray, optionsByStep, focusOptionKey, pendingRetrialInfo
    } = state;
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];
    const linkedSlotIds = stepXray?.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
    const paletteSlots = linkedSlots.filter((s) => Array.isArray(s.rgb_keys) && s.rgb_keys.length > 0 && (s.items || []).some((it) => Array.isArray(it.content?.bg_top)));
    const paletteInputKeys = new Set(paletteSlots.map((s) => s.input_key).filter(Boolean));

    // 1. 皮肤小色块（若本步有配色主题插槽）
    paletteSlots.forEach((slot) => {
      const items = slot.items || [];
      const linkedInput = slot.input_key ? (draftState.view_inputs || []).find((v) => v.key === slot.input_key) : null;
      const activeId = linkedInput?.default || items[0]?.id;
      const sec = el('div');
      const lbl = el('div', '', 'calm-sec-lbl');
      lbl.append(el('span', '画面主题'), el('span', '切换即预览'));
      sec.append(lbl);
      const grid = el('div', '', 'calm-theme-swatches');
      items.forEach((item) => {
        const c = item.content || {};
        const isAct = item.id === activeId;
        const btn = el('button', '', `calm-swatch-opt${isAct ? ' active' : ''}`);
        btn.type = 'button';
        const sw = el('div', '', 'calm-swatch-box');
        sw.style.background = `linear-gradient(140deg, ${rgb(c.bg_top)}, ${rgb(c.bg_bottom || c.bg_top)})`;
        btn.append(sw, el('span', item.display_name || item.id));
        btn.addEventListener('click', () => {
          if (slot.input_key) cb.onUpdateInputDefault(slot.input_key, item.id);
        });
        grid.append(btn);
      });
      sec.append(grid);
      container.append(sec);
    });

    // 2. 极简属性行（左标签 + 右控件，跳过已由色块呈现的主题项）
    const plainOpts = stepOpts.filter((inp) => !paletteInputKeys.has(inp.key));
    if (plainOpts.length) {
      const grp = el('div', '', 'calm-prop-group');
      plainOpts.forEach((inp) => {
        const curVal = String(inp.default ?? '');
        const row = el('div', '', `calm-prop-row${focusOptionKey === inp.key ? ' is-focus' : ''}`);
        makePickAttrs(row, { type: '运行选项', label: inp.label || inp.key, value: curVal, step: selectedStep.id, json: inp });
        const lbl = el('label', inp.label || inp.key);
        lbl.title = inp.label || inp.key;
        let ctrl;
        if (Array.isArray(inp.choices) && inp.choices.length) {
          ctrl = document.createElement('select');
          ctrl.className = 'calm-prop-ctrl';
          inp.choices.forEach((ch) => { const o = el('option', String(ch)); o.value = String(ch); ctrl.append(o); });
          if (!inp.choices.map(String).includes(curVal) && curVal) {
            const extra = el('option', curVal); extra.value = curVal; ctrl.append(extra);
          }
          ctrl.value = curVal || String(inp.choices[0]);
          ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
        } else {
          ctrl = document.createElement('input');
          ctrl.type = 'text';
          ctrl.className = 'calm-prop-ctrl';
          ctrl.value = curVal;
          ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
        }
        row.append(lbl, ctrl);
        grp.append(row);
      });
      container.append(grp);
    }

    // 仅当重步（>5秒）改完设置等待确认重渲时，给 1 行极安静的文字触发按钮，不弹彩色大横幅
    if (pendingRetrialInfo?.stepId === selectedStep.id) {
      const applyRow = el('div', '', 'calm-apply-row');
      applyRow.append(el('span', `已改为「${pendingRetrialInfo.value}」`, 'calm-muted-line'));
      const goBtn = el('button', '应用并重跑 ↻', 'calm-inline-act');
      goBtn.type = 'button';
      goBtn.addEventListener('click', () => cb.onTriggerPendingRetrial?.(selectedStep.id));
      applyRow.append(goBtn);
      container.append(applyRow);
    }

    if (!stepOpts.length && !paletteSlots.length) {
      container.append(el('p', '这一步当前无外部参数，想加可调项直接跟左侧 AI 说即可。', 'calm-muted-line'));
    }

    // 3. 一行极简开关：跑完暂停等我确认
    const gate = draftState.gates?.[selectedStep.id];
    if (gate) {
      container.append(el('div', '', 'calm-divider'));
      const sec = el('div');
      const row = el('div', '', 'calm-toggle-row');
      row.setAttribute('role', 'switch');
      row.setAttribute('aria-checked', gate.enabled ? 'true' : 'false');
      row.append(el('span', '跑完暂停等我确认'), el('span', '', `cf-switch${gate.enabled ? ' on' : ''}`));
      row.addEventListener('click', () => cb.onToggleGate(selectedStep.id));
      sec.append(row);

      if (gate.enabled) {
        const sub = el('div', '', 'calm-sub-checks');
        (gate.perms || []).forEach((p, idx) => {
          const l = el('label', '', 'calm-sub-chk');
          const c = document.createElement('input');
          c.type = 'checkbox';
          c.checked = Boolean(p.on);
          c.addEventListener('change', () => cb.onToggleGatePerm(selectedStep.id, idx, c.checked));
          l.append(c, document.createTextNode(p.label));
          sub.append(l);
        });
        const toSel = document.createElement('select');
        toSel.className = 'calm-prop-ctrl';
        ['10 分钟无操作自动继续', '一直等待确认后再继续', '超时中止本次运行并留证'].forEach((v) => {
          const o = el('option', v); o.value = v; toSel.append(o);
        });
        if (![...toSel.options].some((o) => o.value === gate.timeoutPolicy)) {
          const ex = el('option', gate.timeoutPolicy); ex.value = gate.timeoutPolicy; toSel.append(ex);
        }
        toSel.value = gate.timeoutPolicy;
        toSel.addEventListener('change', () => cb.onChangeGateTimeout(selectedStep.id, toSel.value));
        sub.append(toSel);
        sec.append(sub);
      }
      container.append(sec);
    }

    // 4. 底部极淡的次级链接（分享锁死 + 开发者代码入口）
    container.append(el('div', '', 'calm-divider'));
    const foot = el('div', '', 'calm-foot-links');
    if (stepOpts.length) {
      const shareDet = el('details');
      shareDet.append(el('summary', '分享给他人时锁定选项 ▾'));
      const sub = el('div', '', 'calm-sub-checks');
      stepOpts.forEach((inp) => {
        const l = el('label', '', 'calm-sub-chk');
        const c = document.createElement('input');
        c.type = 'checkbox';
        c.checked = inp.public === false;
        c.addEventListener('change', () => cb.onToggleInputPublic(inp.key, selectedStep.id));
        l.append(c, document.createTextNode(`分享时锁死「${inp.label || inp.key}」`));
        sub.append(l);
      });
      shareDet.append(sub);
      foot.append(shareDet);
    }
    const codeLink = el('button', '查看节点代码与接口规范 ↗', 'calm-foot-btn');
    codeLink.type = 'button';
    codeLink.addEventListener('click', () => cb.onOpenNodeCodeEntry?.({ step: selectedStep, stepXray }));
    foot.append(codeLink);
    container.append(foot);
  }

  function renderRightRail(container, state, cb) {
    const { draftState, selectedStep, rightTab } = state;
    if (!draftState || !selectedStep) {
      const empty = el('div', '', 'calm-empty calm-empty-side');
      empty.append(el('p', '选择画布上的任意步骤'));
      container.append(empty);
      return;
    }
    if (!rightTab || rightTab === 'anatomy') {
      renderHowTab(container, state, cb);
      return;
    }
    renderSettingsTab(container, state, cb);
  }

  const exportsObj = { renderRightRail, inferAnatomyViews };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
