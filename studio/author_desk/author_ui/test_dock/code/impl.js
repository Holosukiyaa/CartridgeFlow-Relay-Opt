/* C3b3 单步试跑与契约台 · 纯内部实现（无 IPC、无跨房引用、零业务写死假数据） */
(function (global) {
  'use strict';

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

  function setBtnIco(btn, iconName, text, size = 12) {
    if (!btn) return;
    btn.replaceChildren();
    if (iconName) btn.append(ico(iconName, size, ''));
    if (text) btn.append(el('span', text));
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

  /**
   * 静态契约探针（无 bindings 或离线时降级使用）。
   */
  function buildContractProbeRun({ draftState, step, xray, validation, timeStr }) {
    const stepXray = xray?.steps?.[step.id] || {};
    const toolDef = draftState.card?.tools?.[step.tool] || { role: '?', name: step.tool };
    const viewInputs = draftState.view_inputs || [];
    const argsEntries = Object.entries(step.args || {});

    const inputs = [];
    for (const [argName, ref] of argsEntries) {
      if (ref && Object.hasOwn(ref, 'input')) {
        const inp = viewInputs.find((v) => v.key === ref.input);
        inputs.push({ label: `${inp?.label || ref.input}: ${inp?.default ?? ''}`, filterKey: `input:${ref.input}` });
      } else if (ref && Object.hasOwn(ref, 'step')) {
        inputs.push({ label: `上游 ${ref.step}`, filterKey: `step:${ref.step}` });
      } else if (ref && Object.hasOwn(ref, 'literal')) {
        inputs.push({ label: `${argName}=${JSON.stringify(ref.literal)}`, filterKey: `lit:${argName}` });
      }
    }
    if (!inputs.length) inputs.push({ label: '无显式入参' });

    const c1Ok = validation ? validation.valid === true : null;
    const c1Tag = c1Ok === true ? 'C1 校验通过' : c1Ok === false ? `C1 拦截: ${validation.error?.code || 'invalid'}` : '待校验';

    const items = [];
    items.push({
      title: `工具绑定与入参契约 · ${toolDef.role} / ${toolDef.name}`,
      sourceKey: inputs[0]?.filterKey || '',
      provenance: `${stepXray.freedom || 'locked'} · ${c1Tag}`,
      meta: `${timeStr} · 步骤 ID: ${step.id} · 入参 ${argsEntries.length} 项`,
      snippet: stepXray.summary || `本步将通过授权角色 ${toolDef.role} 调用工具 ${toolDef.name}。`,
      fullText: [
        `步骤 ID：${step.id}`,
        `授权工具：${toolDef.role} / ${toolDef.name}（别名 ${step.tool}）`,
        `自由度边界：${stepXray.label || stepXray.freedom || 'locked'}`,
        `微调指引：${stepXray.vibe_guidance || '无'}`,
        `C1 契约校验：${c1Tag}${validation?.digest ? `\n卡带指纹：${validation.digest}` : ''}`,
        `\n解析后的入参映射：\n${JSON.stringify(step.args || {}, null, 2)}`
      ].join('\n'),
      tags: [step.tool, stepXray.freedom || 'locked', c1Tag],
      raw: { step, tool: toolDef, xray: stepXray, validation }
    });

    const linkedIds = stepXray.slot_ids || [];
    const linkedSlots = (xray?.slots || []).filter((s) => linkedIds.includes(s.id));
    linkedSlots.forEach((slot) => {
      const slotItems = Array.isArray(slot.items) ? slot.items : [];
      items.push({
        title: `有界插槽实盘：${slot.title}（${slotItems.length} 项）`,
        sourceKey: slot.input_key ? `input:${slot.input_key}` : '',
        provenance: `slot · ${slot.id}`,
        meta: `${timeStr} · 路径：${slot.dir || slot.file || '-'}`,
        snippet: slot.description || `包含条目：${slotItems.map((i) => i.display_name || i.id).join('、')}`,
        fullText: JSON.stringify(slotItems.map((i) => ({ id: i.id, name: i.display_name, path: i.path, content: i.content })), null, 2),
        tags: [slot.id, `${slotItems.length} 个实盘项`],
        raw: slot
      });
    });

    if (stepXray.output_contract) {
      items.push({
        title: 'AI 现场生成输出契约（output_contract）',
        sourceKey: '',
        provenance: 'vibe · 强结构约束',
        meta: `${timeStr} · 运行期由引擎按此契约校验 AI 产出`,
        snippet: `必填顶层字段：${(stepXray.output_contract.required_top_keys || []).join('、') || '见原始 JSON'}`,
        fullText: JSON.stringify(stepXray.output_contract, null, 2),
        tags: ['output_contract', 'vibe'],
        raw: stepXray.output_contract
      });
    }

    return {
      isRealTrial: false,
      time: timeStr,
      summaryTag: `${items.length} 项契约探针 · ${c1Tag}`,
      inputs,
      items,
      images: [],
      annotations: []
    };
  }

  /**
   * 将 C3d 真实试跑回执（author_step_trial / author_trial_read）转为试跑台展示对象。
   */
  function buildRealTrialRun(detail, { timeStr } = {}) {
    const tStr = timeStr || (detail.epoch ? new Date(detail.epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false }) : '');
    const ok = detail.ok === true;
    const trialId = detail.trial_id || 'trial';
    const elapsed = detail.elapsed_ms ?? 0;
    const images = Array.isArray(detail.images) ? detail.images : [];
    const steps = Array.isArray(detail.steps) ? detail.steps : [];
    const annotations = Array.isArray(detail.annotations) ? detail.annotations : [];
    const upstream = detail.upstream_sources || {};

    const inputs = [];
    Object.entries(upstream).forEach(([dep, src]) => {
      inputs.push({ label: `上游 ${dep}: ${src}`, filterKey: `step:${dep}` });
    });
    if (!inputs.length) inputs.push({ label: `模式: ${detail.mode || 'single'}` });

    const items = steps.map((st) => {
      const checksTxt = st.checks && Object.keys(st.checks).length ? JSON.stringify(st.checks, null, 2) : '';
      const outTxt = st.output ? JSON.stringify(st.output, null, 2) : '';
      const titleSuffix = st.variant ? ` [${st.variant}]` : '';
      return {
        title: `${st.ok ? '✓' : '✗'} ${st.step_id}${titleSuffix} · ${st.tool_name || ''}`,
        sourceKey: '',
        provenance: st.ok ? `真实执行 · ${st.elapsed_ms ?? 0}ms` : `失败 · ${st.error_code || 'error'}`,
        meta: `${trialId} · ${tStr} · exit=${st.exit_code ?? '-'}`,
        snippet: st.ok
          ? (st.checks?.physics_summary || st.checks?.summary || st.checks?.style_summary || `执行成功（${st.elapsed_ms ?? 0}ms）`)
          : (st.error_message || '步骤执行失败'),
        fullText: st.ok
          ? [checksTxt ? `检查摘要：\n${checksTxt}` : '', outTxt ? `步骤产出：\n${outTxt}` : ''].filter(Boolean).join('\n\n')
          : `错误码：${st.error_code || ''}\n真实原因：\n${st.error_message || ''}`,
        tags: [trialId, st.step_id, st.ok ? '通过' : '报错'],
        raw: st
      };
    });

    const imgNote = images.length ? ` · ${images.length}图` : '';
    const lockNote = detail.is_locked ? ' · 🔒已锁定' : '';
    const errNote = ok ? `✓ ${elapsed}ms` : `✗ ${detail.error_code || detail.error?.code || '失败'}`;
    const mediaLinks = Array.isArray(detail.media_links) ? detail.media_links : [];
    const targetStep = steps.find((s) => s.step_id === detail.step_id) || steps[steps.length - 1] || null;
    const primaryOutput = targetStep?.output || null;

    return {
      isRealTrial: true,
      trialId,
      stepId: detail.step_id,
      mode: detail.mode || 'single',
      presetId: detail.preset_id || null,
      presetName: detail.preset_name || null,
      stopAfter: detail.stop_after || null,
      skippedSteps: detail.skipped_steps && typeof detail.skipped_steps === 'object' ? detail.skipped_steps : {},
      ok,
      isLocked: detail.is_locked === true,
      elapsedMs: elapsed,
      exitCode: detail.exit_code ?? null,
      errorCode: detail.error_code || detail.error?.code || null,
      errorMessage: detail.error_message || detail.error?.message || null,
      stderrTail: detail.stderr_tail || detail.error?.stderr_tail || detail.stderr_summary?.tail || '',
      stderrFull: detail.stderr_full || '',
      stderrTruncated: Boolean(detail.stderr_truncated || detail.stderr_summary?.truncated),
      stderrTotalBytes: detail.stderr_total_bytes ?? detail.stderr_summary?.total_bytes ?? 0,
      upstreamSources: upstream,
      diffVsPrev: detail.diff_vs_prev || null,
      diffVsLocked: detail.diff_vs_locked || null,
      prevTrialId: detail.prev_trial_id || null,
      lockedTrialId: detail.locked_trial_id || null,
      time: tStr,
      summaryTag: `${trialId} · ${errNote}${imgNote}${lockNote}`,
      inputs,
      items,
      images,
      mediaLinks,
      primaryOutput,
      inputsUsed: detail.inputs_used && typeof detail.inputs_used === 'object' ? detail.inputs_used : {},
      annotations,
      rawDetail: detail
    };
  }

  /**
   * 通用零业务硬编码：从任意真实步骤输出 JSON 中提取人类可读的数据条目列表（新闻/事件/条目/镜头等）与关键标量摘要。
   */
  function extractHumanOutput(outputObj) {
    if (!outputObj || typeof outputObj !== 'object') {
      return { kpis: [], records: [], recordsKey: '', textPreview: '' };
    }
    const kpis = [];
    let bestArr = [];
    let bestKey = '';
    const texts = [];

    const walkForBestArray = (obj, prefix = '', depth = 0) => {
      if (!obj || typeof obj !== 'object' || depth > 2) return;
      for (const [k, v] of Object.entries(obj)) {
        if (k === 'data_trace' || k === 'dropped_samples' || k === 'dropped' || k === 'seed_shots' || k === 'quality_gate' || k.startsWith('_')) continue;
        if (Array.isArray(v) && v.length > 0) {
          const objItems = v.filter((x) => x && typeof x === 'object' && !Array.isArray(x));
          if (objItems.length > 0 && objItems.length >= bestArr.length) {
            bestArr = objItems;
            bestKey = prefix ? `${prefix}.${k}` : k;
          }
        } else if (v && typeof v === 'object' && !Array.isArray(v)) {
          walkForBestArray(v, prefix ? `${prefix}.${k}` : k, depth + 1);
        }
      }
    };
    walkForBestArray(outputObj);

    const labelHint = (k) => ({
      episode_title: '标题',
      title: '标题',
      summary: '摘要',
      topic: '主题',
      count: '条目数',
      item_count: '条目数',
      news_count: '条目数',
      web_sources_count: '联网素材数',
      duration_sec: '时长 (秒)',
      template_name: '模板',
      voice_engine: '配音引擎',
      total: '总计',
      generated_at: '生成时间',
      status: '状态'
    }[k] || k);

    for (const [k, v] of Object.entries(outputObj)) {
      if (v === null || v === undefined) continue;
      if (typeof v === 'string') {
        const trimmed = v.trim();
        if (!trimmed) continue;
        if (trimmed.length > 140) {
          texts.push({ key: labelHint(k), text: trimmed });
        } else if (!/^[A-Za-z]:[\\/]|^\/[^/\s]+\//.test(trimmed)) {
          kpis.push({ label: labelHint(k), value: trimmed });
        }
      } else if (typeof v === 'number' || typeof v === 'boolean') {
        kpis.push({ label: labelHint(k), value: String(v) });
      }
    }

    const WRAPPER_KINDS = new Set(['morning_opener', 'agenda_rail', 'takeaway_closing']);
    const meaningfulArr = bestArr.filter((rec) => !WRAPPER_KINDS.has(String(rec?.kind || '')));
    const displayArr = meaningfulArr.length ? meaningfulArr : bestArr;

    const records = displayArr.slice(0, 20).map((rec, i) => {
      const title = rec.zh_title || rec.title || rec.headline || rec.chart_title || rec.question || rec.chapter || rec.name || rec.label || rec.topic || rec.id || `条目 #${i + 1}`;
      const summary = rec.speech || rec.voiceover || rec.narration || rec.narration_fact || rec.script || rec.summary || rec.zh_summary || rec.description || rec.snippet || rec.content || rec.text || rec.body || '';
      const source = rec.source || rec.source_name || rec.source_tag || rec.site || rec.domain || rec.author || rec.category || '';
      const shotTag = rec.kind || rec.shot_id || rec.motion_template || rec.shot_type || rec.tag || '';
      const url = rec.url || rec.link || rec.source_url || rec.href || '';
      const metaParts = [];
      if (rec.published_at || rec.pub_date || rec.date || rec.time) metaParts.push(String(rec.published_at || rec.pub_date || rec.date || rec.time));
      if (rec.heat_score !== undefined) metaParts.push(`热度 ${rec.heat_score}`);
      if (rec.score !== undefined) metaParts.push(`${rec.score}分`);
      if (typeof rec.duration_sec === 'number') metaParts.push(`${rec.duration_sec.toFixed(1)}s`);
      else if (typeof rec.a === 'number' && typeof rec.b === 'number') metaParts.push(`${Math.max(0.1, rec.b - rec.a).toFixed(1)}s`);
      return {
        index: i,
        title: String(title),
        summary: typeof summary === 'string' ? summary : (summary ? JSON.stringify(summary) : ''),
        source: source ? String(source) : '',
        shotTag: shotTag ? String(shotTag) : '',
        url: typeof url === 'string' && /^https?:\/\//i.test(url) ? url : '',
        meta: metaParts.join(' · '),
        raw: rec
      };
    });

    return {
      kpis: kpis.slice(0, 8),
      records,
      recordsKey: bestKey,
      textPreview: texts[0]?.text || ''
    };
  }

  /**
   * 统一提炼一步真实试跑的人话摘要胶囊（画布节点底条与底部试跑台顶栏共用，杜绝错报内部隐藏数组条数）。
   */
  function getTracePrimaryStage(trace, selectedSubstepId = null) {
    const stages = Array.isArray(trace?.stages) ? trace.stages : [];
    if (!stages.length) return null;
    if (selectedSubstepId) {
      const hit = stages.find((s) => s.node_id === selectedSubstepId);
      if (hit) return hit;
    }
    return stages.find((s) => s.kind === 'pairs' && !s.skipped)
      || stages.find((s) => s.kind === 'filter' && !s.skipped)
      || stages[0];
  }

  function summarizeTrialFact(out, curRun, parsed) {
    const videoLink = (curRun?.mediaLinks || []).find((m) => m.kind === 'video');
    const audioLink = (curRun?.mediaLinks || []).find((m) => m.kind === 'audio');
    if (videoLink) {
      const vd = typeof out.duration_sec === 'number' ? ` ${out.duration_sec.toFixed(1)}s` : '';
      return `✓ 成片 ${out.resolution || '1080p'}${vd}`;
    }
    if (audioLink) {
      const ad = typeof out.duration_sec === 'number' ? ` ${out.duration_sec.toFixed(1)}s` : '';
      const segCnt = Array.isArray(out.segments) ? out.segments.length : (Array.isArray(out.chapters) ? out.chapters.length : parsed.records.length);
      return `✓ ${segCnt || 1} 段音频${ad}`;
    }
    const primaryStage = getTracePrimaryStage(out?.data_trace, null);
    if (primaryStage) {
      if (primaryStage.badge) return `✓ ${primaryStage.badge}`;
      if (primaryStage.kind === 'pairs' && Array.isArray(primaryStage.pairs) && primaryStage.pairs.length) {
        return `✓ ${primaryStage.pairs.length} 项内容`;
      }
      if (primaryStage.kind === 'filter') {
        const k = Array.isArray(primaryStage.kept) ? primaryStage.kept.length : 0;
        const d = Array.isArray(primaryStage.dropped) ? primaryStage.dropped.length : 0;
        return d > 0 ? `✓ 保留 ${k} / 筛除 ${d}` : `✓ ${k} 项通过`;
      }
      if (primaryStage.kind === 'records' && Array.isArray(primaryStage.records)) {
        return `✓ ${primaryStage.records.length} 条记录`;
      }
    }
    if (typeof out.story_count === 'number') return `✓ ${out.story_count} 条产出`;
    if (parsed.records.length) return `✓ ${parsed.records.length} 条产出`;
    if (curRun?.images?.length) return `✓ ${curRun.images.length} 张预览图`;
    return '✓ 真实产出';
  }

  /**
   * 为中央画布节点底条生成简洁的真实试跑缩略信号（缩略图 + 一句人话状态）。
   */
  function summarizeRealTrialForCard(run) {
    if (!run || !run.isRealTrial) return null;
    if (!run.ok) {
      return { ok: false, text: `✗ 报错 · ${run.errorCode || 'failed'}`, thumbUrl: null };
    }
    const out = run.primaryOutput || {};
    const thumbUrl = run.images?.[0]?.data_url || null;
    const sec = run.elapsedMs >= 1000 ? `${(run.elapsedMs / 1000).toFixed(1)}s` : `${run.elapsedMs}ms`;
    if (Array.isArray(out.relay_items) && out.relay_items.length) {
      const total = out.relay_items.length;
      const done = typeof out.relay_completed === 'number'
        ? out.relay_completed
        : out.relay_items.filter((it) => it?.submitted_path || it?.status === 'approved').length;
      if (out.relay_status === 'awaiting_human') {
        return { ok: true, isRelayWaiting: true, text: `✋ 待接力 ${done}/${total}`, thumbUrl };
      }
      return { ok: true, text: `✓ 已交棒 ${done}/${total}`, thumbUrl };
    }
    const parsed = extractHumanOutput(out);
    const fact = summarizeTrialFact(out, run, parsed);
    return { ok: true, text: `${fact} · ${sec}`, thumbUrl };
  }

  /**
   * 方案 A 核心：右侧「▶ 试跑与真结果」舞台
   * - 顶部：本步试跑临时参数（不污染交付默认值）+ 一键真实试跑 / 向下级联 / 历史快照
   * - 中央：绝不用假仿真冒充试跑；按人眼可读形态呈现真实视频/音频/预览图/数据卡片列表
   * - 底部：一键把本次真结果反馈给左侧 AI 继续调整；原始 JSON 与日志折叠收纳
   */
  function renderRightTrialStage(container, state, cb) {
    const {
      selectedStep,
      stepMeta,
      optionsByStep,
      stepTests,
      activeTestIndex,
      trialRunning,
      hasBindings,
      trialOverrides,
      showStaticProbe
    } = state;
    if (!selectedStep) {
      container.append(el('div', '在中央画布点击任意步骤，即可在这里真实试跑并查看真数据与画面。', 'muted-empty'));
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepTitle = meta.title || selectedStep.id;
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];
    const runs = stepTests?.[selectedStep.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs.length ? runs[curIdx] : null;
    const compareRun = curRun ? findCompareRun(runs, curIdx) : null;

    // 1. 顶部：本次试跑临时入参 + 真实试跑触发条
    const runner = el('section', '', 'trial-runner-card');
    const rHead = el('div', '', 'trial-runner-head');
    rHead.append(el('strong', `▶ 试跑「${stepTitle}」`));
    if (runs.length) {
      const sel = document.createElement('select');
      sel.className = 'bd-history-select';
      sel.title = '切换本次会话的历史试跑记录';
      runs.forEach((r, idx) => {
        const opt = el('option', `#${runs.length - idx} · ${r.time} · ${r.summaryTag}`);
        opt.value = String(idx);
        sel.append(opt);
      });
      sel.value = String(curIdx);
      sel.addEventListener('change', (ev) => cb.onSelectTestRunIndex?.(Number(ev.target.value) || 0));
      rHead.append(sel);
    } else {
      rHead.append(el('span', hasBindings ? '真工具已连接' : '待连接真工具', `pill${hasBindings ? '' : ' dirty'}`));
    }
    runner.append(rHead);

    if (stepOpts.length) {
      const ovGrid = el('div', '', 'trial-overrides-grid');
      stepOpts.forEach((inp) => {
        const isWide = !(Array.isArray(inp.choices) && inp.choices.length);
        const f = el('div', '', `trial-ov-field${isWide ? ' full' : ''}`);
        f.append(el('label', `${inp.label || inp.key}（仅本次试跑）`));
        const curVal = trialOverrides && Object.hasOwn(trialOverrides, inp.key)
          ? trialOverrides[inp.key]
          : (inp.default ?? '');
        let ctrl;
        if (Array.isArray(inp.choices) && inp.choices.length) {
          ctrl = document.createElement('select');
          ctrl.className = 'ctrl';
          inp.choices.forEach((ch) => {
            const o = el('option', String(ch));
            o.value = String(ch);
            ctrl.append(o);
          });
          if (!inp.choices.map(String).includes(String(curVal))) {
            const extra = el('option', String(curVal));
            extra.value = String(curVal);
            ctrl.append(extra);
          }
          ctrl.value = String(curVal);
          ctrl.addEventListener('change', () => cb.onUpdateTrialOverride?.(inp.key, ctrl.value));
        } else {
          ctrl = document.createElement('input');
          ctrl.type = 'text';
          ctrl.className = 'ctrl';
          ctrl.value = String(curVal);
          ctrl.placeholder = `试跑样本值（默认：${inp.default ?? ''}）`;
          ctrl.addEventListener('input', () => cb.onUpdateTrialOverride?.(inp.key, ctrl.value));
        }
        f.append(ctrl);
        ovGrid.append(f);
      });
      runner.append(ovGrid);
    }

    const acts = el('div', '', 'trial-runner-acts');
    const goBtn = el('button', trialRunning ? '⏳ 正在真实试跑…' : '▶ 真实试跑本步', 'btn primary');
    goBtn.type = 'button';
    goBtn.disabled = Boolean(trialRunning);
    goBtn.addEventListener('click', () => cb.onTestSelectedStep?.());
    const downBtn = el('button', '⤵ 跑到终点', 'btn soft');
    downBtn.type = 'button';
    downBtn.title = '从当前步骤一路向下级联真跑，直接看最终成品';
    downBtn.disabled = Boolean(trialRunning);
    downBtn.addEventListener('click', () => cb.onRunDownstreamTrial?.());
    acts.append(goBtn, downBtn);
    runner.append(acts);
    container.append(runner);

    // 2. 诚实提示：尚未接入真实工具时绝不用假仿真冒充试跑
    if (!hasBindings && (!curRun || !curRun.isRealTrial)) {
      const nb = el('section', '', 'trial-no-bindings-card');
      nb.append(
        el('strong', '⚡ 本卡带尚未连接真实执行工具（bindings.json）'),
        el('p', '我们不再用静态 JSON 探针冒充真实试跑。点击下方按钮让左侧 AI 自动生成/接入真实工具并真跑一次，你就能在这里直接看到真实抓取的数据、音频或成片。')
      );
      const nbActs = el('div', '', 'trial-nb-acts');
      const askAiBtn = el('button', '✨ 让左侧 AI 接入真工具并试跑', 'btn primary sm');
      askAiBtn.type = 'button';
      askAiBtn.addEventListener('click', () => cb.onAskAiConnectTools?.(selectedStep));
      const probeBtn = el('button', showStaticProbe ? '收起静态契约结构' : '仅查看静态契约结构', 'btn soft sm');
      probeBtn.type = 'button';
      probeBtn.addEventListener('click', () => cb.onToggleStaticProbe?.());
      nbActs.append(askAiBtn, probeBtn);
      nb.append(nbActs);
      container.append(nb);

      if (!showStaticProbe || !curRun) return;
    }

    // 3. 尚未有真实试跑记录
    if (!curRun) {
      const empty = el('div', '', 'opt-card');
      empty.append(
        el('strong', `点击上方「▶ 真实试跑本步」立即看「${stepTitle}」的真实产出`),
        el('p', '使用正式同源 MCP 工具真跑（隔离草稿沙箱，不污染正式存证库）。改上面的试跑参数即可快速拿不同样本校准。', 'opt-help')
      );
      container.append(empty);
      return;
    }

    // 4. 真实报错面板（未脱敏，第一时间可修）
    renderUnsanitizedErrorBox(container, curRun);
    if (curRun.isRealTrial && !curRun.ok) {
      const fixBar = el('div', '', 'trial-feedback-bar');
      fixBar.append(el('span', '真实运行出错了？一键连同报错日志发给左侧 AI 修复'));
      const fixBtn = el('button', '🛠 发给 AI 排查修复', 'btn primary sm');
      fixBtn.type = 'button';
      fixBtn.addEventListener('click', () => cb.onSendTrialToAi?.(curRun, selectedStep, true));
      fixBar.append(fixBtn);
      container.append(fixBar);
    }

    // 5. 真实视频 / 音频播放器（来自 C3 本地 Range-206 媒体桥）
    if (curRun.isRealTrial && Array.isArray(curRun.mediaLinks) && curRun.mediaLinks.length) {
      curRun.mediaLinks.forEach((m) => {
        const box = el('div', '', 'trial-media-box');
        const mHead = el('div', '', 'trial-media-head');
        mHead.append(
          el('span', `${m.kind === 'video' ? '🎬 真实视频产出' : '🎙 真实音频产出'} · ${m.label}`),
          el('span', m.path.split(/[\\/]/).pop() || '', 'pill')
        );
        box.append(mHead);
        if (m.kind === 'video') {
          const v = document.createElement('video');
          v.controls = true;
          v.preload = 'metadata';
          v.src = m.url;
          box.append(v);
        } else {
          const a = document.createElement('audio');
          a.controls = true;
          a.preload = 'metadata';
          a.src = m.url;
          box.append(a);
        }
        container.append(box);
      });
    }

    // 6. 视觉预览图与拉框批注舞台
    if (curRun.isRealTrial && curRun.images?.length) {
      renderVisualStage(container, curRun, compareRun, state, cb);
    }

    // 7. 人类可读结构化真数据（自动提取新闻/记录卡片与关键 KPI，不甩 JSON 墙）
    const parsed = curRun.isRealTrial ? extractHumanOutput(curRun.primaryOutput) : { kpis: [], records: [], recordsKey: '', textPreview: '' };
    if (parsed.kpis.length) {
      const kGrid = el('div', '', 'human-kpi-grid');
      parsed.kpis.forEach((k) => {
        const tile = el('div', '', 'human-kpi-tile');
        tile.append(el('small', k.label), el('strong', k.value));
        tile.title = `${k.label}: ${k.value}`;
        kGrid.append(tile);
      });
      container.append(kGrid);
    }

    if (parsed.records.length) {
      const feed = el('div', '', 'human-data-feed');
      const fHead = el('div', '', 'human-feed-head');
      fHead.append(
        el('span', `📰 真实产出明细（${parsed.records.length} 条 · ${parsed.recordsKey || 'items'}）`),
        el('span', `${curRun.elapsedMs}ms`, 'pill')
      );
      feed.append(fHead);

      parsed.records.forEach((rec) => {
        const card = el('article', '', 'human-item-card');
        makePickAttrs(card, {
          type: '真实产出条目',
          label: rec.title,
          value: rec.source || `#${rec.index + 1}`,
          step: selectedStep.id,
          hint: rec.summary.slice(0, 140),
          json: rec.raw
        });
        const top = el('div', '', 'hi-top');
        top.append(el('span', `${rec.index + 1}. ${rec.title}`, 'hi-title'));
        if (rec.source) top.append(el('span', rec.source, 'hi-source'));
        card.append(top);
        if (rec.summary) card.append(el('p', rec.summary, 'hi-summary'));
        const foot = el('div', '', 'hi-foot');
        const leftMeta = el('span', rec.meta || '');
        const rightBtns = el('div', '', 'trial-nb-acts');
        if (rec.url) {
          const a = el('a', '↗ 原文', 'hi-link');
          a.href = rec.url;
          a.target = '_blank';
          a.rel = 'noopener noreferrer';
          rightBtns.append(a);
        }
        const tweakBtn = el('button', '🎯 让 AI 改这条', 'btn xs soft');
        tweakBtn.type = 'button';
        tweakBtn.addEventListener('click', () => cb.onSendItemToAi?.({
          title: rec.title,
          provenance: rec.source || selectedStep.id,
          snippet: rec.summary,
          raw: rec.raw
        }, selectedStep.id));
        rightBtns.append(tweakBtn);
        foot.append(leftMeta, rightBtns);
        card.append(foot);
        feed.append(card);
      });
      container.append(feed);
    } else if (parsed.textPreview) {
      const box = el('div', parsed.textPreview, 'ed-summary-box');
      container.append(box);
    } else if (!curRun.isRealTrial) {
      // 仅当用户主动展开静态契约结构时展示
      curRun.items.forEach((item) => {
        const card = el('div', '', 'opt-card');
        card.append(el('strong', item.title), el('p', item.snippet, 'opt-help'));
        container.append(card);
      });
    }

    // 8. 一句话迭代闭环条（Figma 式快速反馈）
    if (curRun.isRealTrial && curRun.ok) {
      const fb = el('div', '', 'trial-feedback-bar');
      fb.append(el('span', '✨ 不满意这次产出？直接发给左侧 AI 边看边改'));
      const btn = el('button', '带入本次结果发给 AI', 'btn primary sm');
      btn.type = 'button';
      btn.addEventListener('click', () => cb.onSendTrialToAi?.(curRun, selectedStep, false));
      fb.append(btn);
      container.append(fb);
    }

    // 9. 原始 JSON 与执行详情折叠收纳（不抢占视觉）
    if (curRun.isRealTrial) {
      const det = el('details', '', 'raw-json');
      det.append(
        el('summary', `查看完整原始 JSON 与步骤回执（${curRun.trialId} · ${curRun.elapsedMs}ms）`),
        el('pre', JSON.stringify(curRun.primaryOutput || curRun.rawDetail?.steps || {}, null, 2))
      );
      container.append(det);
    }
  }

  /**
   * 渲染支持“单图拉框批注 / 并排对比 / 叠图（洋葱皮）对比”的试跑视觉画布。
   */
  function renderVisualStage(container, curRun, compareRun, state, cb, opts = {}) {
    const images = curRun.images || [];
    if (!images.length) return;
    const isFs = Boolean(opts.fullscreen);
    const zoom = state.trialZoom || 'fit';
    const imgIdx = Math.min(state.trialImageIdx || 0, images.length - 1);
    const curImg = images[imgIdx];
    const cmpImg = compareRun?.images?.[Math.min(imgIdx, Math.max(0, (compareRun.images || []).length - 1))] || null;
    const compareMode = state.trialCompareMode || 'single'; // 'single' | 'side' | 'onion'
    const alpha = typeof state.trialOverlayAlpha === 'number' ? state.trialOverlayAlpha : 0.5;

    const stage = el('div', '', `trial-visual-stage${isFs ? ' is-fullscreen' : ''}`);

    // 工具条：图片切换 + 对比模式 + 缩放(全屏) + 全屏看图 + 转正锁定
    const bar = el('div', '', 'trial-visual-bar');
    const left = el('div', '', 'tv-left');
    if (images.length > 1) {
      images.forEach((im, i) => {
        const b = el('button', `${i + 1}. ${im.label}`, `btn sm ${i === imgIdx ? 'primary' : 'soft'}`);
        b.type = 'button';
        b.addEventListener('click', () => cb.onSelectTrialImageIndex?.(i));
        left.append(b);
      });
    } else {
      left.append(el('span', `🖼 ${curImg.label}${curImg.width ? ` (${curImg.width}×${curImg.height})` : ''}`, 'pill'));
    }

    const right = el('div', '', 'tv-right');
    const seg = el('div', '', 'seg');
    [
      ['single', '单图批注'],
      ['side', '并排对比'],
      ['onion', '叠图对比']
    ].forEach(([m, lbl]) => {
      const b = el('button', lbl, compareMode === m ? 'active' : '');
      b.type = 'button';
      b.disabled = m !== 'single' && !cmpImg;
      if (b.disabled) b.title = '需要有上一次试跑或已锁定版本图片才能对比';
      b.addEventListener('click', () => cb.onSetTrialCompareMode?.(m));
      seg.append(b);
    });
    right.append(seg);

    if (compareMode === 'onion' && cmpImg) {
      const sliderWrap = el('label', '叠图透明度 ', 'tv-slider-lbl');
      const rng = document.createElement('input');
      rng.type = 'range';
      rng.min = '0';
      rng.max = '100';
      rng.value = String(Math.round(alpha * 100));
      rng.addEventListener('input', (ev) => cb.onSetTrialOverlayAlpha?.(Number(ev.target.value) / 100));
      sliderWrap.append(rng);
      right.append(sliderWrap);
    }

    if (isFs) {
      const zSeg = el('div', '', 'seg');
      [
        ['fit', '适配全屏'],
        [1, '100%'],
        [1.5, '150%'],
        [2, '200%']
      ].forEach(([zv, zlbl]) => {
        const zb = el('button', zlbl, zoom === zv ? 'active' : '');
        zb.type = 'button';
        zb.addEventListener('click', () => cb.onSetTrialZoom?.(zv));
        zSeg.append(zb);
      });
      right.append(zSeg);
    } else {
      const fsBtn = el('button', '⛶ 全屏看图', 'btn sm primary');
      fsBtn.type = 'button';
      fsBtn.title = '全屏高清查看素材，支持缩放、并排/叠图对比与拉框批注（也可双击图片进入）';
      fsBtn.addEventListener('click', () => cb.onOpenTrialFullscreen?.());
      right.append(fsBtn);
    }

    if (curRun.ok) {
      const promoBtn = el('button', curRun.isLocked ? '🔒 已转正锁定' : '🔒 确认转正锁定', `btn sm ${curRun.isLocked ? 'soft' : 'primary'}`);
      promoBtn.type = 'button';
      promoBtn.addEventListener('click', () => cb.onPromoteTrial?.(curRun.trialId, curRun.stepId));
      right.append(promoBtn);
    }
    bar.append(left, right);
    stage.append(bar);

    const annsForImg = (curRun.annotations || []).filter((a) => a.image_index === imgIdx);

    // 单图交互拉框画布构建器
    function buildAnnotatableImageBox(imgObj, badgeText, allowDraw) {
      const wrap = el('div', '', 'trial-img-col');
      if (badgeText) wrap.append(el('div', badgeText, 'trial-img-caption'));
      const isZoomed = isFs && typeof zoom === 'number';
      const box = el('div', '', `trial-img-box${allowDraw ? ' drawable' : ''}${isFs ? ' is-fs' : ''}${isZoomed ? ' is-zoomed' : ''}`);
      const img = document.createElement('img');
      img.src = imgObj.data_url || '';
      img.alt = imgObj.label || 'trial preview';
      img.draggable = false;
      if (isZoomed) {
        if (imgObj.width) {
          img.style.width = `${Math.round(imgObj.width * zoom)}px`;
        } else {
          img.addEventListener('load', () => {
            if (img.naturalWidth) img.style.width = `${Math.round(img.naturalWidth * zoom)}px`;
          }, { once: true });
        }
        img.style.maxWidth = 'none';
        img.style.maxHeight = 'none';
      }
      box.append(img);
      if (!isFs) {
        box.addEventListener('dblclick', (ev) => {
          if (ev.target.closest('.trial-ann-pop')) return;
          cb.onOpenTrialFullscreen?.();
        });
      }

      if (allowDraw) {
        // 已保存的人类框选批注叠加层
        annsForImg.forEach((a, idx) => {
          const b = el('div', '', `trial-bbox${a.resolved ? ' resolved' : ''}`);
          b.style.left = `${(a.bbox_norm.x * 100).toFixed(2)}%`;
          b.style.top = `${(a.bbox_norm.y * 100).toFixed(2)}%`;
          b.style.width = `${(a.bbox_norm.w * 100).toFixed(2)}%`;
          b.style.height = `${(a.bbox_norm.h * 100).toFixed(2)}%`;
          b.append(el('span', `#${idx + 1} ${a.note}`, 'trial-bbox-tag'));
          box.append(b);
        });

        // 实时拖拽新框
        let dragStart = null;
        let ghost = null;
        box.addEventListener('pointerdown', (ev) => {
          if (ev.button !== 0 || ev.target.closest('.trial-ann-pop')) return;
          const rect = box.getBoundingClientRect();
          if (rect.width < 10 || rect.height < 10) return;
          dragStart = {
            x: Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width)),
            y: Math.max(0, Math.min(1, (ev.clientY - rect.top) / rect.height)),
            rect
          };
          ghost = el('div', '', 'trial-bbox drawing');
          box.append(ghost);
          box.setPointerCapture(ev.pointerId);
        });
        box.addEventListener('pointermove', (ev) => {
          if (!dragStart || !ghost) return;
          const nx = Math.max(0, Math.min(1, (ev.clientX - dragStart.rect.left) / dragStart.rect.width));
          const ny = Math.max(0, Math.min(1, (ev.clientY - dragStart.rect.top) / dragStart.rect.height));
          const x = Math.min(dragStart.x, nx);
          const y = Math.min(dragStart.y, ny);
          const w = Math.abs(nx - dragStart.x);
          const h = Math.abs(ny - dragStart.y);
          ghost.style.left = `${(x * 100).toFixed(2)}%`;
          ghost.style.top = `${(y * 100).toFixed(2)}%`;
          ghost.style.width = `${(w * 100).toFixed(2)}%`;
          ghost.style.height = `${(h * 100).toFixed(2)}%`;
        });
        box.addEventListener('pointerup', (ev) => {
          if (!dragStart || !ghost) return;
          const nx = Math.max(0, Math.min(1, (ev.clientX - dragStart.rect.left) / dragStart.rect.width));
          const ny = Math.max(0, Math.min(1, (ev.clientY - dragStart.rect.top) / dragStart.rect.height));
          const bbox = {
            x: Math.min(dragStart.x, nx),
            y: Math.min(dragStart.y, ny),
            w: Math.abs(nx - dragStart.x),
            h: Math.abs(ny - dragStart.y)
          };
          dragStart = null;
          try { box.releasePointerCapture(ev.pointerId); } catch {}
          if (bbox.w < 0.02 || bbox.h < 0.02) {
            ghost.remove();
            ghost = null;
            return;
          }
          // 弹出就地输入框让用户直接写给 AI 的批注
          const oldPop = box.querySelector('.trial-ann-pop');
          if (oldPop) oldPop.remove();
          const pop = el('div', '', 'trial-ann-pop');
          const inp = document.createElement('input');
          inp.type = 'text';
          inp.className = 'ctrl';
          inp.placeholder = `批注 ${curRun.trialId}（如：耳朵太大）…`;
          const okBtn = el('button', '发给 AI', 'btn sm primary');
          okBtn.type = 'button';
          const cancelBtn = el('button', '取消', 'btn sm soft');
          cancelBtn.type = 'button';
          const cleanup = () => { pop.remove(); ghost?.remove(); ghost = null; };
          const submit = () => {
            const note = inp.value.trim();
            if (!note) return;
            cb.onAnnotateTrial?.(curRun.trialId, imgIdx, bbox, note);
            cleanup();
          };
          okBtn.addEventListener('click', submit);
          cancelBtn.addEventListener('click', cleanup);
          inp.addEventListener('keydown', (ke) => {
            if (ke.key === 'Enter') { ke.preventDefault(); submit(); }
            if (ke.key === 'Escape') cleanup();
          });
          pop.append(inp, okBtn, cancelBtn);
          box.append(pop);
          setTimeout(() => inp.focus(), 0);
        });
      }
      wrap.append(box);
      return wrap;
    }

    const canvasWrap = el('div', '', `trial-canvas-wrap${isFs ? ' is-fs' : ''}`);
    if (compareMode === 'side' && cmpImg) {
      const grid = el('div', '', 'trial-compare-grid');
      grid.append(
        buildAnnotatableImageBox(cmpImg, `对比基线 · ${compareRun.trialId}${compareRun.isLocked ? ' (已锁定)' : ''}`, false),
        buildAnnotatableImageBox(curImg, `当前试跑 · ${curRun.trialId}（可拖框批注）`, true)
      );
      canvasWrap.append(grid);
    } else if (compareMode === 'onion' && cmpImg) {
      const wrap = el('div', '', 'trial-img-col');
      wrap.append(el('div', `叠图对比：底图 ${compareRun.trialId} ⇄ 上层 ${curRun.trialId} (${Math.round(alpha * 100)}%)`, 'trial-img-caption'));
      const isZoomed = isFs && typeof zoom === 'number';
      const onion = el('div', '', `trial-onion-wrap${isFs ? ' is-fs' : ''}${isZoomed ? ' is-zoomed' : ''}`);
      const baseImg = document.createElement('img');
      baseImg.src = cmpImg.data_url || '';
      baseImg.className = 'onion-base';
      if (isZoomed) {
        if (cmpImg.width) {
          baseImg.style.width = `${Math.round(cmpImg.width * zoom)}px`;
        } else {
          baseImg.addEventListener('load', () => {
            if (baseImg.naturalWidth) baseImg.style.width = `${Math.round(baseImg.naturalWidth * zoom)}px`;
          }, { once: true });
        }
        baseImg.style.maxWidth = 'none';
        baseImg.style.maxHeight = 'none';
      }
      const topImg = document.createElement('img');
      topImg.src = curImg.data_url || '';
      topImg.className = 'onion-top';
      topImg.style.opacity = String(alpha);
      onion.append(baseImg, topImg);
      wrap.append(onion);
      canvasWrap.append(wrap);
    } else {
      const tip = isFs
        ? `全屏高清检视 · 按住鼠标拖框写修改意见发给 AI（${curRun.trialId}）`
        : `在图上按住鼠标拖框发批注，或双击图片 / 点右上「⛶ 全屏看图」（${curRun.trialId}）`;
      canvasWrap.append(buildAnnotatableImageBox(curImg, tip, true));
    }
    stage.append(canvasWrap);

    // 数值差异条 + 已有批注清单
    const diff = curRun.diffVsPrev || curRun.diffVsLocked;
    if (diff && Array.isArray(diff.changes) && diff.changes.length) {
      const dRow = el('div', '', 'trial-diff-row');
      dRow.append(el('span', `数值差异 (${diff.changed_count})：`, 'io-tag-lbl'));
      diff.changes.slice(0, 6).forEach((ch) => {
        const txt = ch.delta !== undefined && ch.delta !== null
          ? `${ch.path}: ${ch.before}→${ch.after} (${ch.delta >= 0 ? '+' : ''}${ch.delta})`
          : `${ch.path}: ${JSON.stringify(ch.before)}→${JSON.stringify(ch.after)}`;
        dRow.append(el('span', txt, 'io-chip'));
      });
      stage.append(dRow);
    }

    if (annsForImg.length) {
      const aList = el('div', '', 'trial-ann-list');
      annsForImg.forEach((a, i) => {
        const pxStr = a.bbox_px ? `${a.bbox_px.x},${a.bbox_px.y} ${a.bbox_px.w}×${a.bbox_px.h}px` : `${Math.round(a.bbox_norm.x * 100)}%,${Math.round(a.bbox_norm.y * 100)}%`;
        aList.append(el('span', `#${i + 1} [${a.id} · ${pxStr}] ${a.note}${a.resolved ? ' ✓' : ''}`, `trial-ann-pill${a.resolved ? ' resolved' : ''}`));
      });
      stage.append(aList);
    }

    container.append(stage);
  }

  function renderUnsanitizedErrorBox(container, curRun) {
    if (!curRun.isRealTrial || curRun.ok) return;
    const box = el('div', '', 'trial-err-panel');
    const head = el('div', '', 'trial-err-head');
    head.append(
      el('strong', `✗ 真实报错（未脱敏）· ${curRun.errorCode || 'trial.failed'}`),
      el('span', `exit=${curRun.exitCode ?? '-'} · ${curRun.elapsedMs}ms`, 'pill')
    );
    box.append(head, el('pre', curRun.errorMessage || '执行失败', 'trial-err-msg'));
    const stderrText = curRun.stderrFull || curRun.stderrTail;
    if (stderrText) {
      const lbl = curRun.stderrTruncated
        ? `stderr 尾行（总计 ${curRun.stderrTotalBytes} 字节，已截断；完整日志见 stderr.log）：`
        : `stderr（${curRun.stderrTotalBytes} 字节）：`;
      box.append(el('div', lbl, 'trial-err-sub'), el('pre', stderrText, 'trial-stderr-pre'));
    }
    container.append(box);
  }

  function renderInlineDetailView(container, run, idx, viewMode, stepId, cb, opts = {}) {
    const item = run.items[idx];
    const view = el('div', '', 'inline-detail-view');

    const bar = el('div', '', 'detail-toolbar');
    const left = el('div', '', 'dt-left');
    if (!opts.hideBack) {
      const backBtn = el('button', '← 返回列表', 'btn sm soft');
      backBtn.type = 'button';
      backBtn.addEventListener('click', () => cb.onCloseTestDetail());
      left.append(backBtn);
    }
    const pager = el('div', '', 'dt-nav-pager');
    const prevBtn = el('button', '‹');
    prevBtn.type = 'button';
    prevBtn.disabled = idx <= 0;
    prevBtn.addEventListener('click', () => cb.onOpenTestDetail(idx - 1));
    const nextBtn = el('button', '›');
    nextBtn.type = 'button';
    nextBtn.disabled = idx >= run.items.length - 1;
    nextBtn.addEventListener('click', () => cb.onOpenTestDetail(idx + 1));
    pager.append(prevBtn, el('span', `${idx + 1} / ${run.items.length}`), nextBtn);
    left.append(pager);

    const right = el('div', '', 'dt-right');
    const seg = el('div', '', 'seg');
    const bCard = el('button', '阅读卡片', viewMode === 'card' ? 'active' : '');
    bCard.type = 'button';
    bCard.addEventListener('click', () => cb.onSetTestDetailView('card'));
    const bJson = el('button', '原始 JSON', viewMode === 'json' ? 'active' : '');
    bJson.type = 'button';
    bJson.addEventListener('click', () => cb.onSetTestDetailView('json'));
    seg.append(bCard, bJson);
    const sendAiBtn = el('button', '🎯 发给 AI', 'btn sm soft');
    sendAiBtn.type = 'button';
    sendAiBtn.addEventListener('click', () => cb.onSendItemToAi(item, stepId));
    right.append(seg, sendAiBtn);
    bar.append(left, right);

    const scroll = el('div', '', 'detail-scroll');
    if (viewMode === 'json') {
      const shell = el('div', '', 'json-shell');
      const rawStr = JSON.stringify(item.raw || item, null, 2);
      const cpBtn = el('button', '复制 JSON', 'json-copy-float');
      cpBtn.type = 'button';
      cpBtn.addEventListener('click', () => copyText(rawStr, cpBtn));
      shell.append(cpBtn, el('pre', rawStr, 'raw-json-pre'));
      scroll.append(shell);
    } else {
      const ed = el('div', '', 'editorial-detail');
      const tRow = el('div', '', 'ed-title-row');
      tRow.append(el('h4', item.title, 'ed-title'), el('span', item.provenance, 'ed-prov-pill'));
      const mLine = el('div', '', 'ed-meta-line');
      if (item.meta) mLine.append(el('span', item.meta));
      const box = el('div', item.fullText || item.snippet, 'ed-summary-box');
      ed.append(tRow, mLine, box);
      if (Array.isArray(item.tags) && item.tags.length) {
        const tWrap = el('div', '', 'ed-tags-row');
        item.tags.forEach((t) => tWrap.append(el('span', t, 'ed-tag')));
        ed.append(tWrap);
      }
      scroll.append(ed);
    }

    view.append(bar, scroll);
    container.append(view);
  }

  function findCompareRun(runs, curIdx) {
    const cur = runs[curIdx];
    if (!cur?.isRealTrial) return null;
    if (cur.lockedTrialId && cur.lockedTrialId !== cur.trialId) {
      const hit = runs.find((r) => r.trialId === cur.lockedTrialId && r.images?.length);
      if (hit) return hit;
    }
    if (cur.prevTrialId && cur.prevTrialId !== cur.trialId) {
      const hit = runs.find((r) => r.trialId === cur.prevTrialId && r.images?.length);
      if (hit) return hit;
    }
    return runs.find((r, i) => i !== curIdx && r.isRealTrial && r.images?.length) || null;
  }

  function formatRunParamsSummary(step, inputsUsed, viewInputs) {
    if (!step || !inputsUsed || typeof inputsUsed !== 'object') return '';
    const parts = [];
    for (const ref of Object.values(step.args || {})) {
      if (ref && Object.hasOwn(ref, 'input')) {
        const k = ref.input;
        const val = inputsUsed[k];
        if (val !== undefined && String(val).trim() !== '') {
          const vi = (viewInputs || []).find((x) => x.key === k);
          const lbl = (vi?.short_label || vi?.label || k).split(/[（(]/)[0].trim();
          const rawVal = String(val).trim();
          const mapped = vi?.choice_labels?.[rawVal] ? String(vi.choice_labels[rawVal]).split(/[（(]/)[0].trim() : rawVal;
          const vStr = mapped.length > 96 ? `${mapped.slice(0, 95)}…` : mapped;
          parts.push(`${lbl}：${vStr}`);
        }
      }
    }
    return parts.join(' · ');
  }

  /**
   * 统一将 data_trace / extractHumanOutput 归一化为完整的单条溯源清单（兼容任意卡带）。
   */
  function normalizeTraceItems(curRun, parsed) {
    const out = curRun?.isRealTrial && curRun.ok ? (curRun.primaryOutput || {}) : {};
    const trace = out?.data_trace || null;
    if (Array.isArray(trace?.items) && trace.items.length) {
      return trace.items;
    }
    const stages = Array.isArray(trace?.stages) ? trace.stages : [];
    const pairsStage = stages.find((s) => s.kind === 'pairs');
    const filterStage = stages.find((s) => s.kind === 'filter');
    const recordsStage = stages.find((s) => s.kind === 'records');

    if (pairsStage?.pairs?.length || filterStage?.dropped?.length) {
      const list = [];
      const pairs = Array.isArray(pairsStage?.pairs) ? pairsStage.pairs : [];
      const dropped = Array.isArray(filterStage?.dropped) ? filterStage.dropped : [];
      const total = recordsStage?.records?.length || (pairs.length + dropped.length);
      pairs.forEach((p, idx) => {
        list.push({
          id: p.item_id || `item_${idx + 1}`,
          raw_rank: p.raw_rank || p.index || idx + 1,
          total_candidates: total,
          output_rank: p.index || idx + 1,
          status: 'kept',
          title: p.after_title || p.before_title || `条目 #${idx + 1}`,
          source: p.before_meta || '',
          tag: '',
          metric: '',
          url: p.before_url || '',
          source_file: trace?.source_label || '',
          raw_facts: p.before_text ? [p.before_text] : [],
          before_text: p.before_text || '',
          selection_rule: `通过「${trace?.preset_name || '当前预设'}」筛选，保留为第 ${p.index || idx + 1} 条。`,
          deep_context_note: '',
          rewrite: {
            action_label: p.action_label || '整理改写',
            guidance: '',
            after_text: p.after_text || '',
            after_caption: p.after_caption || ''
          },
          routing: p.after_badge ? { skipped: false, template: p.after_badge, badge: p.after_badge, caption: p.after_caption || '' } : null,
          journey: []
        });
      });
      dropped.forEach((d, idx) => {
        list.push({
          id: d.item_id || `drop_${idx + 1}`,
          raw_rank: d.raw_rank || pairs.length + idx + 1,
          total_candidates: total,
          output_rank: null,
          status: 'dropped',
          title: d.title || `筛除条目 #${idx + 1}`,
          source: d.source || '',
          tag: d.tag || '',
          metric: d.metric || '',
          url: '',
          source_file: trace?.source_label || '',
          raw_facts: [],
          before_text: '',
          selection_rule: d.reason || '被当前预设筛选规则过滤。',
          deep_context_note: '',
          rewrite: null,
          routing: null,
          journey: []
        });
      });
      return list;
    }

    if (parsed?.records?.length) {
      return parsed.records.map((rec, i) => ({
        id: `rec_${i + 1}`,
        raw_rank: i + 1,
        total_candidates: parsed.records.length,
        output_rank: i + 1,
        status: 'kept',
        title: rec.title,
        source: rec.source || '',
        tag: rec.shotTag || '',
        metric: rec.meta || '',
        url: rec.url || '',
        source_file: '',
        raw_facts: rec.summary ? [rec.summary] : [],
        before_text: rec.summary || '',
        selection_rule: `步骤直接产出条目（第 ${i + 1} / ${parsed.records.length} 条）。`,
        deep_context_note: '',
        rewrite: rec.summary ? { action_label: '产出内容', guidance: '', after_text: rec.summary, after_caption: '' } : null,
        routing: rec.shotTag ? { skipped: false, template: rec.shotTag, badge: rec.shotTag, caption: '' } : null,
        journey: []
      }));
    }
    return [];
  }

  function formatTimeMMSS(sec) {
    if (typeof sec !== 'number' || Number.isNaN(sec) || sec < 0) return '0:00';
    const m = Math.floor(sec / 60);
    const s = sec - m * 60;
    const whole = Math.floor(s);
    const frac = Math.round((s - whole) * 10);
    const sStr = String(whole).padStart(2, '0');
    return frac > 0 ? `${m}:${sStr}.${frac}` : `${m}:${sStr}`;
  }

  function resolveAudioMoodMeta(seg) {
    const mood = String(seg?.bgm_mood || seg?.mood || '').trim().toLowerCase();
    const sfx = String(seg?.sfx || '').trim();
    const map = {
      silence: { icon: 'volume-x', label: '硬切静音', cls: 'is-silence' },
      knife_vacuum: { icon: 'zap', label: '刀子抽空', cls: 'is-knife' },
      aftermath: { icon: 'music', label: '孤音+余震', cls: 'is-aftermath' },
      tension: { icon: 'clock', label: '压迫节拍', cls: 'is-tension' },
      warm: { icon: 'sun', label: '温情暖音', cls: 'is-warm' },
      hook: { icon: 'zap', label: '开场冲击', cls: 'is-hook' },
      deceptive: { icon: 'music', label: '轻快反差', cls: 'is-deceptive' }
    };
    if (mood && map[mood]) return map[mood];
    if (mood) return { icon: 'music', label: mood, cls: '' };
    if (sfx) return { icon: 'music', label: sfx, cls: '' };
    return null;
  }

  function itemHasExternalProvenance(item) {
    if (!item) return false;
    const p = item.provenance || null;
    return Boolean(
      p?.feed_url
      || p?.storage_kind === 'sqlite_db'
      || p?.vault_id
      || item.url
      || (item.before_text && item.rewrite?.after_text && item.before_text !== item.rewrite.after_text)
    );
  }

  /**
   * 渲染「该条数据的来路与加工明细」（100% 通用，零业务硬编码；仅对具备多阶段/外部信源来路的条目展示）。
   */
  function renderItemProvenancePane(parent, item, ctx, cb) {
    const { selectedStep, compact = false, onOpenWide } = ctx;
    const isKept = item.status !== 'dropped';
    const wrap = el('div', '', `prov-pane${compact ? ' is-compact' : ''}`);

    const hero = el('div', '', 'prov-hero');
    const metaRow = el('div', '', 'prov-hero-meta');
    metaRow.append(
      el('span', isKept ? `入选 #${item.output_rank || item.raw_rank}` : '已筛除', `prov-status-pill ${isKept ? 'is-kept' : 'is-drop'}`),
      el('span', `第 ${item.raw_rank} / ${item.total_candidates || item.raw_rank} 项`, 'prov-rank-txt')
    );
    const heroActs = el('div', '', 'prov-hero-acts');
    if (item.url) {
      const a = el('a', '查看原链接 ↗', 'prov-link-btn');
      a.href = item.url;
      a.target = '_blank';
      a.rel = 'noopener noreferrer';
      heroActs.append(a);
    }
    if (onOpenWide) {
      const wBtn = el('button', '⤢ 宽屏展开', 'btn xs soft');
      wBtn.type = 'button';
      wBtn.addEventListener('click', () => onOpenWide(item.id));
      heroActs.append(wBtn);
    }
    const aiBtn = el('button', isKept ? '让 AI 改这条' : '让 AI 放宽规则', 'btn xs soft');
    aiBtn.type = 'button';
    aiBtn.addEventListener('click', () => {
      if (isKept) {
        cb.onSendItemToAi?.({
          title: item.title,
          provenance: [item.source, item.tag].filter(Boolean).join(' · ') || selectedStep.id,
          snippet: item.rewrite?.after_text || item.before_text || '',
          raw: item
        }, selectedStep.id);
      } else {
        cb.onPrefillAi?.(
          `请调整步骤 ${selectedStep.id} 的筛选策略，我想保留被筛掉的《${item.title}》（原原因：${item.selection_rule}）：`,
          { stepId: selectedStep.id, type: '筛除条目', label: item.title, json: item }
        );
      }
    });
    heroActs.append(aiBtn);
    const headTop = el('div', '', 'prov-hero-top');
    headTop.append(metaRow, heroActs);
    hero.append(headTop, el('h4', item.title, 'prov-title'));

    const subBits = [item.source, item.tag, item.metric, item.source_file ? `数据文件：${item.source_file}` : ''].filter(Boolean);
    if (subBits.length) hero.append(el('div', subBits.join(' · '), 'prov-subline'));
    wrap.append(hero);

    const timeline = el('div', '', 'prov-timeline');
    let stepNo = 1;
    const nextNo = () => String(stepNo++).padStart(2, '0');

    // ① 加工后产出（内容优先置顶）
    if (isKept && item.rewrite?.after_text) {
      const sOut = el('section', '', 'prov-step-card is-accent');
      const sOutHead = el('div', '', 'prov-sc-head');
      sOutHead.append(
        el('span', nextNo(), 'prov-sc-num is-accent'),
        el('strong', item.before_text ? `加工前后对照 · ${item.rewrite.action_label || '内容加工'}` : '本次产出内容'),
        item.routing?.template ? el('span', item.routing.template, 'prov-sc-tag is-mono') : el('span', '')
      );
      sOut.append(sOutHead);
      if (item.before_text && item.before_text !== item.rewrite.after_text) {
        const ba = el('div', '', 'prov-ba-grid');
        const bBox = el('div', '', 'prov-ba-col is-before');
        bBox.append(el('small', '加工前输入'), el('p', item.before_text));
        const aBox = el('div', '', 'prov-ba-col is-after');
        aBox.append(el('small', '加工后产出'), el('p', item.rewrite.after_text));
        if (item.rewrite.after_caption) aBox.append(el('div', item.rewrite.after_caption, 'prov-ba-cap'));
        ba.append(bBox, aBox);
        sOut.append(ba);
      } else {
        const mainP = el('p', item.rewrite.after_text, 'prov-sc-p is-main-out');
        sOut.append(mainP);
        if (item.rewrite.after_caption) {
          sOut.append(el('div', item.rewrite.after_caption, 'prov-ba-cap'));
        }
      }
      if (item.rewrite.guidance) {
        sOut.append(el('div', `当前预设口径：${item.rewrite.guidance}`, 'prov-guidance-note'));
      }
      timeline.append(sOut);
    }

    // ② 数据来源与落盘（仅当存在真实来源/URL/仓库时展示）
    const prov = item.provenance || null;
    const origUrl = prov?.source_url || item.url || '';
    const vaultId = prov?.vault_id || '';
    const facts = Array.isArray(item.raw_facts) && item.raw_facts.length ? item.raw_facts : [];
    if (prov || origUrl || item.source_file || facts.length) {
      const s1 = el('section', '', 'prov-step-card');
      const s1Head = el('div', '', 'prov-sc-head');
      s1Head.append(
        el('span', nextNo(), 'prov-sc-num'),
        el('strong', '数据来源与原始记录'),
        el('span', `候选 #${item.raw_rank}`, 'prov-sc-tag')
      );
      s1.append(s1Head);

      if (prov || origUrl || item.source_file) {
        const oBox = el('div', '', 'prov-origin-box');
        const storeTxt = prov?.storage_kind === 'sqlite_db'
          ? `${prov.storage_label || 'datastore.db'} · ${prov.record_id || ''}`
          : `${prov?.storage_label || item.source_file || '上游输入'}${prov?.record_id ? ` · ${prov.record_id}` : ''}`;
        const r1 = el('div', '', 'prov-origin-row');
        r1.append(el('span', '数据落盘', 'prov-origin-k'));
        const r1v = el('div', '', 'prov-origin-v');
        r1v.append(el('code', storeTxt, 'prov-code-chip'));
        r1.append(r1v);
        oBox.append(r1);

        if (prov?.feed_url || prov?.feed_name) {
          const r2 = el('div', '', 'prov-origin-row');
          r2.append(el('span', '采集地址', 'prov-origin-k'));
          const r2v = el('div', '', 'prov-origin-v');
          if (prov.feed_name) r2v.append(el('strong', `${prov.feed_name}${prov.adapter ? ` (${prov.adapter})` : ''}`));
          if (prov.feed_url) r2v.append(el('code', prov.feed_url, 'prov-code-chip is-url'));
          r2.append(r2v);
          oBox.append(r2);
        }

        if (origUrl) {
          const r3 = el('div', '', 'prov-origin-row');
          r3.append(el('span', '原始链接', 'prov-origin-k'));
          const r3v = el('div', '', 'prov-origin-v');
          r3v.append(el('code', origUrl, 'prov-code-chip is-url'));
          const openA = el('a', '打开 ↗', 'craft-link-btn');
          openA.href = origUrl;
          openA.target = '_blank';
          openA.rel = 'noopener noreferrer';
          r3v.append(openA);
          r3.append(r3v);
          oBox.append(r3);
        }

        if (vaultId && cb.onOpenVault) {
          const actRow = el('div', '', 'prov-origin-acts');
          const openDbBtn = el('button', '🗂 打开数据仓查看原数据', 'btn xs soft');
          openDbBtn.type = 'button';
          openDbBtn.addEventListener('click', () => cb.onOpenVault?.(vaultId, { tab: 'records', source: prov?.feed_name || '' }));
          const editFeedBtn = el('button', '✎ 调整采集地址', 'btn xs soft');
          editFeedBtn.type = 'button';
          editFeedBtn.addEventListener('click', () => cb.onOpenVault?.(vaultId, { tab: 'sources', highlightSourceId: prov?.feed_id || '' }));
          actRow.append(openDbBtn, editFeedBtn);
          oBox.append(actRow);
        }
        s1.append(oBox);
      }

      if (facts.length) {
        const ul = el('ul', '', 'prov-fact-list');
        facts.forEach((f) => ul.append(el('li', f)));
        s1.append(ul);
      }
      timeline.append(s1);
    }

    // ③ 筛选与路由判定（仅在确实有筛选说明或被筛除时展示）
    if (!isKept || (item.selection_rule && !item.selection_rule.startsWith('步骤直接产出'))) {
      const s2 = el('section', '', `prov-step-card ${isKept ? 'is-pass' : 'is-drop'}`);
      const s2Head = el('div', '', 'prov-sc-head');
      s2Head.append(
        el('span', nextNo(), 'prov-sc-num'),
        el('strong', '规则判定'),
        el('span', isKept ? '✓ 通过' : '✕ 筛除', `prov-sc-tag ${isKept ? 'is-kept' : 'is-drop'}`)
      );
      s2.append(s2Head, el('p', item.selection_rule || (isKept ? '通过当前预设规则。' : '未通过当前预设筛选规则。'), 'prov-sc-p'));
      timeline.append(s2);
    }

    if (isKept && item.deep_context_note) {
      const isDeepSkipped = item.deep_context_note.includes('已跳过');
      const s3 = el('section', '', `prov-step-card${isDeepSkipped ? ' is-muted' : ''}`);
      const s3Head = el('div', '', 'prov-sc-head');
      s3Head.append(
        el('span', nextNo(), 'prov-sc-num'),
        el('strong', '补充上下文'),
        el('span', isDeepSkipped ? '本预设跳过' : '已补充', 'prov-sc-tag')
      );
      s3.append(s3Head, el('p', item.deep_context_note, 'prov-sc-p'));
      timeline.append(s3);
    }

    wrap.append(timeline);
    parent.append(wrap);
  }

  /**
   * 音频时间轴舞台（底栏与展开详情 100% 共用）：
   * - 顶部播放器 + 总时长/引擎 + 声场曲线摘要
   * - 均衡宽屏 3 列分镜音频卡（9 镜刚好 3×3 铺满，消除右下空白与截断）
   * - 点击任意分镜卡直接 seek 跳转到该句起止时间并播放，且随播放进度自动高亮当前句
   */
  function renderAudioTimelineStage(container, out, audioLink, curRun, selectedStep, cb, { expanded = false } = {}) {
    const aStage = el('div', '', `cf-audio-stage${expanded ? ' is-expanded' : ''}`);
    const hero = el('div', '', 'cf-audio-hero');
    const heroTop = el('div', '', 'cf-audio-hero-row');

    const aud = document.createElement('audio');
    aud.controls = true;
    aud.preload = 'metadata';
    aud.src = audioLink.url;

    const metaCol = el('div', '', 'cah-meta');
    metaCol.append(
      el('strong', typeof out.duration_sec === 'number' ? `${out.duration_sec.toFixed(1)}s` : '真实音频'),
      el('small', out.voice_label || curRun.inputsUsed?.voice || audioLink.label || '主音轨')
    );

    const tweakBtn = el('button', '让 AI 调配音', 'btn xs soft');
    tweakBtn.type = 'button';
    tweakBtn.addEventListener('click', () => cb.onSendTrialToAi?.(curRun, selectedStep, false));

    heroTop.append(aud, metaCol, tweakBtn);
    hero.append(heroTop);

    if (out.bgm_curve) {
      hero.append(el('div', `声场情绪曲线：${out.bgm_curve}`, 'cf-audio-curve'));
    }
    aStage.append(hero);

    const segs = Array.isArray(out.segments) ? out.segments : (Array.isArray(out.chapters) ? out.chapters : []);
    if (segs.length) {
      const grid = el('div', '', `cf-audio-grid${expanded ? ' is-expanded' : ''}`);
      const cardEntries = [];

      segs.forEach((seg, i) => {
        const startSec = typeof seg.start_sec === 'number' ? seg.start_sec : (typeof seg.a === 'number' ? seg.a : null);
        const endSec = typeof seg.end_sec === 'number' ? seg.end_sec : (typeof seg.b === 'number' ? seg.b : null);
        const durNum = typeof seg.duration_sec === 'number'
          ? seg.duration_sec
          : (startSec !== null && endSec !== null ? Math.max(0.1, endSec - startSec) : null);

        const card = el('article', '', `cf-audio-seg${startSec !== null ? ' is-seekable' : ''}`);
        card.tabIndex = 0;
        card.setAttribute('role', 'button');
        card.title = startSec !== null ? `点击从 ${formatTimeMMSS(startSec)} 开始试听本段` : (seg.label || `分段 #${i + 1}`);
        makePickAttrs(card, {
          type: '音频分段',
          label: seg.label || `分段 #${i + 1}`,
          value: durNum !== null ? `${durNum.toFixed(1)}s` : '',
          step: selectedStep.id,
          hint: String(seg.text || seg.voiceover || seg.narration || '').slice(0, 120),
          json: seg
        });

        const top = el('div', '', 'cas-top');
        const tLeft = el('div', '', 'cas-title-wrap');
        const playDot = el('span', '', 'cas-play-dot');
        playDot.append(ico('play', 9, '▶'));
        tLeft.append(
          playDot,
          el('strong', seg.label || `分段 #${i + 1}`, 'cas-label')
        );
        const timeText = startSec !== null && endSec !== null
          ? `${formatTimeMMSS(startSec)}–${formatTimeMMSS(endSec)}`
          : (durNum !== null ? `${durNum.toFixed(1)}s` : (seg.timecode || `#${i + 1}`));
        const tRight = el('div', '', 'cas-time-wrap');
        tRight.append(el('span', timeText, 'cas-time'));
        if (durNum !== null && startSec !== null && endSec !== null) {
          tRight.append(el('span', `${durNum.toFixed(1)}s`, 'cas-dur'));
        }
        top.append(tLeft, tRight);
        card.append(top);

        const text = seg.text || seg.voiceover || seg.narration || seg.title || '';
        if (text) {
          card.append(el('p', String(text), 'cas-text'));
        }

        const foot = el('div', '', 'cas-foot');
        const moodMeta = resolveAudioMoodMeta(seg);
        if (moodMeta) {
          const pill = el('span', '', `cas-mood-pill ${moodMeta.cls}`);
          if (moodMeta.icon) pill.append(ico(moodMeta.icon, 11, ''));
          pill.append(el('span', moodMeta.label));
          foot.append(pill);
        } else {
          foot.append(el('span', `#${String(i + 1).padStart(2, '0')}`, 'cas-idx-muted'));
        }
        const segAiBtn = el('button', '让 AI 改', 'cf-kv-ai-btn');
        segAiBtn.type = 'button';
        segAiBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onSendItemToAi?.({
            title: seg.label || `分段 #${i + 1}`,
            provenance: `${timeText}${moodMeta ? ` · ${moodMeta.label}` : ''}`,
            snippet: String(text),
            raw: seg
          }, selectedStep.id);
        });
        foot.append(segAiBtn);
        card.append(foot);

        const seekToSeg = () => {
          cardEntries.forEach((e) => e.card.classList.remove('is-playing'));
          card.classList.add('is-playing');
          if (startSec !== null) {
            try {
              aud.currentTime = Math.max(0, startSec);
              const p = aud.play();
              if (p && typeof p.catch === 'function') p.catch(() => {});
            } catch {}
          }
        };
        card.addEventListener('click', seekToSeg);
        card.addEventListener('keydown', (ev) => {
          if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); seekToSeg(); }
        });

        cardEntries.push({ card, startSec, endSec });
        grid.append(card);
      });

      aud.addEventListener('timeupdate', () => {
        const t = aud.currentTime;
        cardEntries.forEach((e) => {
          const active = e.startSec !== null && e.endSec !== null && t >= e.startSec - 0.05 && t < e.endSec;
          e.card.classList.toggle('is-playing', active);
        });
      });

      aStage.append(grid);
    }

    container.append(aStage);
  }

  /**
   * 视频成片舞台（底栏与展开详情 100% 共用，章节支持点击 seek 跳转）。
   */
  function renderVideoStage(container, out, videoLink, curRun, parsed, selectedStep, stepTitle, cb, { expanded = false } = {}) {
    const stage = el('div', '', `craft-video-stage${expanded ? ' is-expanded' : ''}`);
    const vWrap = el('div', '', 'craft-video-player');
    const v = document.createElement('video');
    v.controls = true;
    v.playsInline = true;
    v.preload = 'metadata';
    v.src = videoLink.url;
    if (curRun.images?.[0]?.data_url) {
      v.poster = curRun.images[0].data_url;
    }
    const errNote = el('div', '', 'craft-video-err hidden');
    v.addEventListener('error', () => {
      const code = v.error?.code || 0;
      errNote.textContent = `视频加载受限 (code=${code})，可点右侧复制本地路径用系统播放器查看。`;
      errNote.classList.remove('hidden');
    });
    vWrap.append(v, errNote);

    const manifest = el('div', '', 'craft-video-manifest');
    const mTop = el('div', '', 'cvm-title');
    mTop.append(el('strong', out.title || out.episode_title || stepTitle));
    const mActs = el('div', '', 'cvm-acts');
    if (videoLink.path) {
      const cpPathBtn = el('button', '复制视频路径', 'btn xs soft');
      cpPathBtn.type = 'button';
      cpPathBtn.title = videoLink.path;
      cpPathBtn.addEventListener('click', () => copyText(videoLink.path, cpPathBtn));
      mActs.append(cpPathBtn);
    }
    const tweakBtn = el('button', '让 AI 调整成片', 'btn xs');
    tweakBtn.type = 'button';
    tweakBtn.addEventListener('click', () => cb.onSendTrialToAi?.(curRun, selectedStep, false));
    mActs.append(tweakBtn);
    mTop.append(mActs);
    manifest.append(mTop);

    const specs = el('div', '', 'cvm-specs');
    if (out.resolution) specs.append(el('span', out.resolution, 'cvm-spec'));
    if (typeof out.duration_sec === 'number') specs.append(el('span', `时长 ${out.duration_sec.toFixed(1)} 秒`, 'cvm-spec'));
    if (out.theme || curRun.inputsUsed?.theme) specs.append(el('span', `主题：${out.theme || curRun.inputsUsed.theme}`, 'cvm-spec'));
    if (out.voice_label || curRun.inputsUsed?.voice) specs.append(el('span', `声线：${out.voice_label || curRun.inputsUsed.voice}`, 'cvm-spec'));
    if (out.slide_count || out.shot_count) specs.append(el('span', `${out.slide_count || out.shot_count} 个镜头`, 'cvm-spec'));
    if (specs.childElementCount) manifest.append(specs);

    const chapList = Array.isArray(out.chapters)
      ? out.chapters
      : (Array.isArray(out.segments) ? out.segments : (parsed.records.length ? parsed.records : []));
    if (chapList.length) {
      const chWrap = el('div', '', 'cvm-chaps');
      (expanded ? chapList : chapList.slice(0, 6)).forEach((ch, idx) => {
        const row = el('div', '', `cvm-chap${typeof ch.start_sec === 'number' ? ' is-seekable' : ''}`);
        const name = ch.label || ch.title || `镜头 #${idx + 1}`;
        const right = ch.timecode || (typeof ch.start_sec === 'number' ? formatTimeMMSS(ch.start_sec) : (ch.shotTag || ch.meta || ''));
        row.append(el('span', `${String(idx + 1).padStart(2, '0')}  ${name}`), el('span', right));
        if (typeof ch.start_sec === 'number') {
          row.title = `跳至 ${formatTimeMMSS(ch.start_sec)}`;
          row.addEventListener('click', () => {
            try {
              v.currentTime = Math.max(0, ch.start_sec);
              const p = v.play();
              if (p && typeof p.catch === 'function') p.catch(() => {});
            } catch {}
          });
        }
        chWrap.append(row);
      });
      manifest.append(chWrap);
    } else if (out.chapters_summary) {
      manifest.append(el('div', out.chapters_summary, 'cvm-summary'));
    }

    stage.append(vWrap, manifest);
    container.append(stage);
  }

  /**
   * 统一内容优先数据轨迹视图（底栏与「⤢ 展开详情」100% 共用，彻底消除两套界面割裂与新闻文案硬编码）：
   * - 单阶段：省略多余 tab 栏，顶部仅保留 1 行精炼摘要，把空间全部让给真实内容
   * - 内容蓝图 / 键值对 / 分镜稿：窄左弱标签（~152px）+ 宽右清晰大号主正文（14.5px），零空白鸿沟
   * - 真实前→后改写（存在 before_text 或外部信源时）：通用「输入来源 → 整理产出」对照，支持按需展开通用来路明细
   * - 门禁/筛选结果：0 筛除时 100% 铺满通过清单，绝不留半屏空盒
   */
  function renderUnifiedDataTrace(container, trace, curRun, parsed, state, cb, { expanded = false } = {}) {
    const { selectedStep, selectedSubstepId, selectedTraceItemId } = state;
    const stages = Array.isArray(trace?.stages) ? trace.stages : [];
    if (!stages.length) return false;

    const allItems = normalizeTraceItems(curRun, parsed);
    const itemsById = new Map(allItems.map((it) => [it.id, it]));

    // 仅当用户主动点击了「来路明细」按钮进入某条带外部来路的条目时，呈现通用溯源明细 + 一键返回
    const activeItem = selectedTraceItemId ? (itemsById.get(selectedTraceItemId) || null) : null;
    if (activeItem) {
      const topBar = el('div', '', 'cf-prov-backbar');
      const backBtn = el('button', '← 返回本次产出清单', 'btn xs soft');
      backBtn.type = 'button';
      backBtn.addEventListener('click', () => cb.onCloseTraceItem?.());
      topBar.append(backBtn, el('span', activeItem.title || '', 'cf-prov-back-title'));
      container.append(topBar);
      renderItemProvenancePane(container, activeItem, { selectedStep, compact: !expanded }, cb);
      return true;
    }

    const activeStage = getTracePrimaryStage(trace, selectedSubstepId);
    if (!activeStage) return false;

    // 1. 多阶段才显示阶段切换条；单阶段仅显示 1 行安静的内容摘要条（零视觉浪费）
    if (stages.length > 1) {
      const rail = el('div', '', 'dt-rail');
      stages.forEach((st, idx) => {
        if (idx > 0) rail.append(el('span', '›', 'dt-rail-arrow'));
        const isAct = st.node_id === activeStage.node_id;
        const btn = el('button', '', `dt-stage-tab${isAct ? ' active' : ''}${st.skipped ? ' is-skip' : ''}`);
        btn.type = 'button';
        if (st.summary) btn.title = st.summary;
        btn.append(
          el('span', st.label || st.node_id, 'dst-name'),
          el('span', st.badge || (st.skipped ? '跳过' : `${st.out_count ?? ''}`), 'dst-badge')
        );
        btn.addEventListener('click', () => cb.onSelectSubstep?.(st.node_id));
        rail.append(btn);
      });
      container.append(rail);
    }
    if (activeStage.summary) {
      const sumStrip = el('div', '', 'cf-trace-summary');
      if (activeStage.badge && stages.length === 1) {
        sumStrip.append(el('span', activeStage.badge, 'cf-ts-badge'));
      }
      sumStrip.append(el('span', activeStage.summary, 'cf-ts-text'));
      container.append(sumStrip);
    }

    // 2. 阶段跳过态
    if (activeStage.skipped) {
      const box = el('div', '', 'dt-skip-box is-compact');
      box.append(
        el('strong', `「${activeStage.label}」在当前预设下已跳过`),
        el('p', activeStage.summary || '当前预设未启用此环节，可点击节点上的 ⚙ 按钮恢复启用。')
      );
      container.append(box);
      return true;
    }

    const openItemProvenance = (itemId, fallbackTitle) => {
      if (itemId && itemsById.has(itemId)) {
        cb.onSelectTraceItem?.(itemId);
        return;
      }
      const byTitle = allItems.find((x) => x.title === fallbackTitle);
      if (byTitle) cb.onSelectTraceItem?.(byTitle.id);
    };

    // 3A. pairs 形态：自动区分「内容优先键值/分镜卡」与「前→后改写对照」
    if (activeStage.kind === 'pairs' && Array.isArray(activeStage.pairs) && activeStage.pairs.length) {
      const hasTrueRewriteDiff = activeStage.pairs.some((p) => Boolean(p.before_text && p.after_text && p.before_text !== p.after_text))
        || stages.some((s) => s.kind === 'records' && Array.isArray(s.records) && s.records.length > 0);

      if (!hasTrueRewriteDiff) {
        // 内容优先视图：窄左弱标签（~158px）+ 完整清晰正文与画面分镜（绝不省略截断）
        const outShots = Array.isArray(curRun?.primaryOutput?.shots) ? curRun.primaryOutput.shots : [];
        const list = el('div', '', `cf-kv-list${expanded ? ' is-expanded' : ''}`);
        activeStage.pairs.forEach((p, idx) => {
          const itemObj = (p.item_id && itemsById.get(p.item_id)) || null;
          const matchedShot = outShots.find((s) => (p.item_id && s?.id === p.item_id) || (p.index && s?.index === p.index)) || null;
          const canTrace = itemHasExternalProvenance(itemObj);
          const row = el('div', '', 'cf-kv-row');
          makePickAttrs(row, {
            type: activeStage.label || '产出内容',
            label: p.before_title || `#${p.index || idx + 1}`,
            value: p.after_badge || '',
            step: selectedStep.id,
            hint: (p.after_text || '').slice(0, 140),
            json: p
          });

          // 左列：弱化小号标签（绝不抢主内容视觉权重，绝不留大段空白）
          const lblCol = el('div', '', 'cf-kv-label');
          const lblTop = el('div', '', 'cf-kv-ltop');
          lblTop.append(
            el('span', String(p.index || idx + 1).padStart(2, '0'), 'cf-kv-num'),
            el('span', p.before_title || `第 ${idx + 1} 项`, 'cf-kv-key')
          );
          lblCol.append(lblTop);
          const cleanMeta = String(p.before_meta || '')
            .replace(/来源：gold_catalog/g, '精选剧本库')
            .replace(/来源：topic_bank_meta/g, '12 集选题库')
            .replace(/来源：custom_premise/g, '自定义梗概');
          if (cleanMeta) {
            lblCol.append(el('span', cleanMeta, 'cf-kv-sub'));
          }

          // 中列：绝对主角（14.5px 完整高可读正文 + 完整不截断的画面分镜描述）
          const contentCol = el('div', '', 'cf-kv-content');
          const mainText = el('p', p.after_text || p.before_text || '', 'cf-kv-main');
          contentCol.append(mainText);
          let captionText = p.after_caption || '';
          if ((!captionText || /[…]$|\.\.\.$/.test(captionText.trim())) && matchedShot?.visual) {
            captionText = `画面：${matchedShot.visual}`;
          } else if (!captionText && p.after_badge && String(p.after_badge).startsWith('画面：')) {
            captionText = String(p.after_badge);
          }
          if (captionText) {
            contentCol.append(el('div', captionText, 'cf-kv-caption'));
          }

          // 右列：克制的动作区（仅在有外部来路时显示来路按钮；悬浮显示「让 AI 改」，展开态附带复制）
          const actsCol = el('div', '', 'cf-kv-acts');
          if (canTrace) {
            const trBtn = el('button', '来路', 'cf-kv-sub-btn');
            trBtn.type = 'button';
            trBtn.title = '查看原始采集地址与筛选依据';
            trBtn.addEventListener('click', (ev) => {
              ev.stopPropagation();
              openItemProvenance(p.item_id, p.before_title);
            });
            actsCol.append(trBtn);
          }
          if (expanded && p.after_text) {
            const cpBtn = el('button', '', 'cf-kv-sub-btn');
            cpBtn.type = 'button';
            cpBtn.append(ico('copy', 11, ''), el('span', '复制'));
            cpBtn.addEventListener('click', (ev) => {
              ev.stopPropagation();
              copyText(p.after_text, cpBtn);
            });
            actsCol.append(cpBtn);
          }
          const tweakBtn = el('button', '', 'cf-kv-ai-btn');
          tweakBtn.type = 'button';
          tweakBtn.append(ico('sparkles', 11, ''), el('span', '让 AI 改'));
          tweakBtn.addEventListener('click', (ev) => {
            ev.stopPropagation();
            cb.onSendItemToAi?.({
              title: p.after_title || p.before_title,
              provenance: cleanMeta || selectedStep.id,
              snippet: p.after_text || '',
              raw: p
            }, selectedStep.id);
          });
          actsCol.append(tweakBtn);

          row.append(lblCol, contentCol, actsCol);
          list.append(row);
        });
        container.append(list);
        return true;
      }

      // 真实前→后改写对照表（通用无硬编码：如晨报从多条外部新闻改写为摘要稿）
      const table = el('div', '', `dt-compact-table${expanded ? ' is-expanded' : ''}`);
      const thead = el('div', '', 'dt-ct-head');
      const rightTh = el('div', '', 'dt-ct-th-right');
      rightTh.append(el('span', '加工后产出'), el('em', '点任意行看来源明细'));
      thead.append(el('span', '输入条目'), el('span', ''), rightTh);
      table.append(thead);

      activeStage.pairs.forEach((p, idx) => {
        const row = el('div', '', 'dt-crow is-clickable');
        row.tabIndex = 0;
        row.setAttribute('role', 'button');
        row.title = '点击查看该条数据来源与加工明细';
        makePickAttrs(row, {
          type: '加工前后对照',
          label: p.before_title || `#${p.index || idx + 1}`,
          value: p.after_badge || '',
          step: selectedStep.id,
          hint: (p.after_text || '').slice(0, 120),
          json: p
        });
        row.addEventListener('click', () => openItemProvenance(p.item_id, p.before_title));
        row.addEventListener('keydown', (ev) => {
          if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); openItemProvenance(p.item_id, p.before_title); }
        });

        const cBefore = el('div', '', 'dt-crow-before');
        const bTop = el('div', '', 'dt-cb-top');
        bTop.append(
          el('span', String(p.index || idx + 1).padStart(2, '0'), 'dt-idx'),
          el('span', p.before_title || '', 'dt-cb-title')
        );
        cBefore.append(bTop);
        if (p.before_meta) cBefore.append(el('div', p.before_meta, 'dt-cb-meta'));

        const cMid = el('span', '→', 'dt-crow-arrow');

        const cAfter = el('div', '', 'dt-crow-after');
        cAfter.append(el('p', p.after_text || '', 'dt-ca-text'));
        const aRight = el('div', '', 'dt-ca-tags');
        if (p.after_badge) {
          aRight.append(el('span', p.after_badge, 'dt-shot-pill'));
        }
        const tweakBtn = el('button', '让 AI 改', 'dt-inline-act');
        tweakBtn.type = 'button';
        tweakBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onSendItemToAi?.({
            title: p.after_title || p.before_title,
            provenance: p.after_badge || selectedStep.id,
            snippet: p.after_text || '',
            raw: p
          }, selectedStep.id);
        });
        aRight.append(tweakBtn);
        cAfter.append(aRight);

        row.append(cBefore, cMid, cAfter);
        table.append(row);
      });
      container.append(table);
      return true;
    }

    // 3B. filter / 质检门禁视图（0 筛除时 100% 铺满通过清单，绝不留半屏空箱）
    if (activeStage.kind === 'filter') {
      const kept = Array.isArray(activeStage.kept) ? activeStage.kept : [];
      const dropped = Array.isArray(activeStage.dropped) ? activeStage.dropped : [];

      if (!dropped.length) {
        const grid = el('div', '', `cf-gate-grid${expanded ? ' is-expanded' : ''}`);
        kept.forEach((k, idx) => {
          const card = el('div', '', 'cf-gate-card is-pass');
          const top = el('div', '', 'cgc-top');
          top.append(
            el('span', '✓', 'cgc-mark'),
            el('strong', k.title || `校验项 #${idx + 1}`, 'cgc-title')
          );
          card.append(top);
          if (k.source || k.tag) {
            card.append(el('p', k.source || k.tag, 'cgc-detail'));
          }
          grid.append(card);
        });
        container.append(grid);
        return true;
      }

      const split = el('div', '', `dt-filter-split${expanded ? '' : ' is-compact'}`);
      const left = el('div', '', 'dt-fcol is-kept');
      left.append(el('div', `✓ 通过 / 保留（${kept.length} 项）`, 'dt-fcol-head'));
      kept.forEach((k, idx) => {
        const it = el('div', '', 'dt-fline is-clickable');
        it.addEventListener('click', () => openItemProvenance(k.item_id, k.title));
        it.append(
          el('span', String(k.index || idx + 1).padStart(2, '0'), 'dt-idx'),
          el('span', k.title || '', 'dt-fl-title'),
          el('small', k.source || k.tag || '', 'dt-fl-meta')
        );
        left.append(it);
      });

      const right = el('div', '', 'dt-fcol is-dropped');
      right.append(el('div', `✕ 拦截 / 筛除（${dropped.length} 项）`, 'dt-fcol-head'));
      dropped.forEach((d, idx) => {
        const it = el('div', '', 'dt-fline is-drop is-clickable');
        it.addEventListener('click', () => openItemProvenance(d.item_id, d.title));
        it.append(
          el('span', String(d.raw_rank || kept.length + idx + 1).padStart(2, '0'), 'dt-idx'),
          el('span', d.title || '', 'dt-fl-title'),
          el('span', d.reason || '未通过', 'dt-fl-reason')
        );
        right.append(it);
      });

      split.append(left, right);
      container.append(split);
      return true;
    }

    // 3C. records 清单
    if (activeStage.kind === 'records' && Array.isArray(activeStage.records)) {
      const grid = el('div', '', `dt-rec-compact-grid${expanded ? ' is-expanded' : ''}`);
      activeStage.records.forEach((rec, idx) => {
        const row = el('div', '', `dt-fline is-card is-clickable${rec.status === 'dropped' ? ' is-drop-dim' : ''}`);
        row.addEventListener('click', () => openItemProvenance(rec.item_id, rec.title));
        row.append(
          el('span', String(rec.index || idx + 1).padStart(2, '0'), 'dt-idx'),
          el('span', rec.title || '', 'dt-fl-title'),
          el('small', rec.source || '', 'dt-fl-meta'),
          rec.status ? el('span', rec.status === 'kept' ? '入选' : '筛除', `dt-rec-status ${rec.status === 'kept' ? 'is-kept' : 'is-drop'}`) : el('span', '')
        );
        grid.append(row);
      });
      container.append(grid);
      return true;
    }

    // 3D. routing 分配视图
    if (activeStage.kind === 'routing' && Array.isArray(activeStage.assignments)) {
      const grid = el('div', '', `dt-rec-compact-grid${expanded ? ' is-expanded' : ''}`);
      activeStage.assignments.forEach((a, idx) => {
        const card = el('div', '', 'dt-fline is-card is-clickable');
        card.addEventListener('click', () => openItemProvenance(a.item_id, a.title));
        card.append(
          el('span', String(a.index || idx + 1).padStart(2, '0'), 'dt-idx'),
          el('span', a.title || '', 'dt-fl-title'),
          el('span', a.target || '', 'dt-shot-pill')
        );
        grid.append(card);
      });
      container.append(grid);
      return true;
    }

    return false;
  }

  /**
   * 统一产出内容渲染引擎（底栏试跑台 与 「⤢ 展开详情」100% 走同一套视图，仅展开态取消行数截断并提供更大画幅）。
   */
  function renderUnifiedTrialContent(container, ctx, cb) {
    const {
      state,
      selectedStep,
      stepTitle,
      curRun,
      compareRun,
      out,
      parsed,
      relayCfg,
      hasRelayItems,
      expanded = false
    } = ctx;

    // 1. 人工接力工作台
    if (hasRelayItems) {
      renderHumanRelayStage(container, {
        selectedStep,
        out,
        relayCfg,
        relayState: state.relayStatesByStep?.[selectedStep.id] || null,
        relayDownloadsScan: state.relayDownloadsScan,
        relayVaultPickerItemId: state.relayVaultPickerItemId,
        relayTweakItemId: state.relayTweakItemId,
        relayTweakDraft: state.relayTweakDraft,
        expanded,
        trialRunning: state.trialRunning
      }, cb);
      return;
    }

    const videoLink = (curRun.mediaLinks || []).find((m) => m.kind === 'video');
    const audioLink = (curRun.mediaLinks || []).find((m) => m.kind === 'audio');

    // 2. 视频成片舞台
    if (videoLink) {
      renderVideoStage(container, out, videoLink, curRun, parsed, selectedStep, stepTitle, cb, { expanded });
      return;
    }

    // 3. 音频时间轴舞台（点击分镜卡即刻 seek 播放）
    if (audioLink) {
      renderAudioTimelineStage(container, out, audioLink, curRun, selectedStep, cb, { expanded });
      return;
    }

    // 4. 预览图舞台（若同时存在 data_trace，图片与结构化产出一起展示）
    if (curRun.images?.length) {
      renderVisualStage(container, curRun, compareRun, state, cb, { expanded });
    }

    // 5. 结构化内容轨迹（relay.step-trace/1）
    if (out?.data_trace?.stages?.length) {
      const rendered = renderUnifiedDataTrace(container, out.data_trace, curRun, parsed, state, cb, { expanded });
      if (rendered) return;
    }

    // 6. 通用提取条目卡片
    if (parsed.records.length) {
      const cardsGrid = el('div', '', `craft-story-grid${expanded ? ' is-expanded' : ''}`);
      parsed.records.forEach((rec) => {
        const card = el('article', '', 'craft-story-card');
        makePickAttrs(card, {
          type: '真实产出条目',
          label: rec.title,
          value: rec.source || rec.shotTag || `#${rec.index + 1}`,
          step: selectedStep.id,
          hint: rec.summary.slice(0, 140),
          json: rec.raw
        });
        const tweakBtn = el('button', '让 AI 改', 'craft-hover-act');
        tweakBtn.type = 'button';
        tweakBtn.addEventListener('click', () => cb.onSendItemToAi?.({
          title: rec.title,
          provenance: rec.source || rec.shotTag || selectedStep.id,
          snippet: rec.summary,
          raw: rec.raw
        }, selectedStep.id));
        card.append(tweakBtn);

        const top = el('div', '', 'csc-head');
        top.append(el('span', String(rec.index + 1).padStart(2, '0'), 'csc-num'), el('h4', rec.title, 'csc-title'));
        card.append(top);
        if (rec.summary) card.append(el('p', rec.summary, 'csc-script'));

        const foot = el('div', '', 'csc-foot');
        const leftMeta = [rec.source, rec.meta].filter(Boolean).join(' · ');
        foot.append(el('span', leftMeta || `条目 #${rec.index + 1}`));
        if (rec.shotTag) {
          foot.append(el('span', rec.shotTag, 'csc-shot-tag'));
        } else if (rec.url) {
          const a = el('a', '原文 ↗', 'calm-orig-link');
          a.href = rec.url;
          a.target = '_blank';
          a.rel = 'noopener noreferrer';
          foot.append(a);
        }
        card.append(foot);
        cardsGrid.append(card);
      });
      container.append(cardsGrid);
      return;
    }

    // 7. 纯文本 / KPI 摘要兜底
    if (!curRun.images?.length) {
      const txt = parsed.textPreview
        || (parsed.kpis.length ? parsed.kpis.slice(0, 8).map((k) => `${k.label}：${k.value}`).join('\n') : '已产出真实结果（可切至「原始回执」查看完整 JSON）。');
      container.append(el('div', txt, 'craft-text-card'));
    }
  }

  function formatBytesShort(n) {
    const num = Number(n) || 0;
    if (num >= 1024 * 1024) return `${(num / (1024 * 1024)).toFixed(1)} MB`;
    if (num >= 1024) return `${Math.round(num / 1024)} KB`;
    return `${num} B`;
  }

  function formatRelEpoch(epochSec) {
    const e = Number(epochSec) || 0;
    if (!e) return '';
    const diff = Math.max(0, Math.floor(Date.now() / 1000) - e);
    if (diff < 60) return '刚刚';
    if (diff < 3600) return `${Math.floor(diff / 60)}分钟前`;
    if (diff < 86400) return `${Math.floor(diff / 3600)}小时前`;
    return `${Math.floor(diff / 86400)}天前`;
  }

  /**
   * 平台原生：通用「人工接力工作台（human_relay）」
   * 左发工具提示词+参考图 / 右收上传·拖拽·下载目录一键回填·共享仓复用 / 单项满意锁定或不满意发给 AI 只改一项 / 素材齐备一键继续下游
   */
  function renderHumanRelayStage(parent, opts, cb) {
    const {
      selectedStep,
      out,
      relayCfg,
      relayState,
      relayDownloadsScan,
      relayVaultPickerItemId,
      relayTweakItemId,
      relayTweakDraft,
      expanded,
      trialRunning
    } = opts;
    const stepId = selectedStep?.id || '';
    const items = Array.isArray(out?.relay_items) ? out.relay_items : [];
    if (!items.length) return false;

    const stateItems = (relayState && typeof relayState.items === 'object') ? relayState.items : {};
    const refUrls = (relayState && typeof relayState.ref_urls === 'object') ? relayState.ref_urls : {};
    const lockedVaultAssets = Array.isArray(relayState?.locked_vault_assets) ? relayState.locked_vault_assets : [];

    const vaultId = out?.vault_id || relayCfg?.vault_id || '';
    const vaultRole = relayCfg?.vault_role || (vaultId ? 'read_write' : '');
    const canWriteVault = Boolean(vaultId && (vaultRole === 'write' || vaultRole === 'read_write'));
    const canReadVault = Boolean(vaultId && (vaultRole === 'read' || vaultRole === 'read_write'));
    const extToolName = out?.external_tool_name || relayCfg?.external_tool_name || '外部创作工具';
    const extToolUrl = out?.external_tool_url || relayCfg?.external_tool_url || '';
    const modeKind = out?.relay_mode || relayCfg?.mode || items[0]?.media_kind || 'image';

    // 合并后端 relayState 与工具本轮返回的 submitted 信息
    const mergedList = items.map((it) => {
      const st = stateItems[it.id] || null;
      const hasLiveFile = Boolean(st?.exists && st?.file_path);
      const filePath = hasLiveFile ? st.file_path : (it.submitted_path || '');
      const url = hasLiveFile ? (st.url || '') : (refUrls[filePath]?.url || '');
      const origName = hasLiveFile ? (st.orig_name || '') : (it.submitted_name || '');
      const mediaKind = (hasLiveFile ? st.media_kind : '') || it.media_kind || modeKind || 'image';
      const status = st?.status || (filePath ? (it.status || 'pending') : 'empty');
      const feedbackNote = st?.feedback_note || '';
      const vaultAssetId = st?.vault_asset_id || it.vault_asset_id || '';
      const sizeBytes = st?.size_bytes || 0;
      return {
        raw: it,
        id: it.id,
        title: it.title || it.id,
        category: it.category || 'asset',
        mediaKind,
        prompt: it.prompt || '',
        promptZh: it.prompt_zh || '',
        cameraNotes: it.camera_notes || '',
        dialogue: it.dialogue || '',
        durationSec: it.duration_sec,
        refImages: Array.isArray(it.ref_images) ? it.ref_images : [],
        required: it.required !== false,
        hasFile: Boolean(filePath),
        filePath,
        url,
        origName,
        status,
        feedbackNote,
        vaultAssetId,
        sizeBytes
      };
    });

    const totalCnt = mergedList.length;
    const filledCnt = mergedList.filter((x) => x.hasFile).length;
    const approvedCnt = mergedList.filter((x) => x.hasFile && x.status === 'approved').length;
    const emptyItems = mergedList.filter((x) => !x.hasFile);
    const allFilled = filledCnt >= mergedList.filter((x) => x.required).length && totalCnt > 0;
    const allApproved = approvedCnt >= mergedList.filter((x) => x.required).length && totalCnt > 0;

    const shell = el('div', '', `hr-shell${expanded ? ' is-expanded' : ''}`);

    // 1. 顶部接力总控条（进度 + 一键打开外部工具 + 一键扫描下载目录 + 共享仓 + 继续往下跑）
    const bar = el('div', '', 'hr-topbar');
    const barLeft = el('div', '', 'hr-tb-left');
    barLeft.append(
      el(
        'span',
        allApproved ? `✓ 已全部满意 (${approvedCnt}/${totalCnt})` : (allFilled ? `✋ 已回填 ${filledCnt}/${totalCnt}（已满意 ${approvedCnt}）` : `✋ 待人工接力 ${filledCnt}/${totalCnt}`),
        `hr-status-pill${allApproved ? ' is-ready' : allFilled ? ' is-filled' : ' is-wait'}`
      )
    );
    const hintText = relayCfg?.instructions || out?.relay_summary || `复制左侧提示词去 ${extToolName} 生成后，在右侧拖入或点「扫描下载」回填`;
    barLeft.append(el('span', hintText, 'hr-tb-hint'));

    const barRight = el('div', '', 'hr-tb-right');
    if (extToolUrl) {
      const extBtn = el('button', `↗ 打开 ${extToolName}`, 'btn xs soft');
      extBtn.type = 'button';
      extBtn.title = extToolUrl;
      extBtn.addEventListener('click', () => cb.onOpenExternalUrl?.(extToolUrl));
      barRight.append(extBtn);
    }

    const dlOpen = Boolean(relayDownloadsScan?.open);
    const scanBtn = el(
      'button',
      relayDownloadsScan?.loading ? '⏳ 扫描下载中…' : (dlOpen ? '📥 刷新最新下载' : '📥 扫描最新下载'),
      `btn xs${dlOpen ? ' primary' : ' soft'}`
    );
    scanBtn.type = 'button';
    scanBtn.title = '自动发现系统 Downloads 目录中刚刚保存的图片/视频，一键填入空槽';
    scanBtn.addEventListener('click', () => cb.onRelayScanDownloads?.({
      stepId,
      mediaKind: modeKind,
      targetItemId: emptyItems[0]?.id || mergedList[0]?.id || ''
    }));
    barRight.append(scanBtn);

    if (vaultId) {
      const vBtn = el('button', `📦 共享资产仓 (${lockedVaultAssets.length})`, 'btn xs soft');
      vBtn.type = 'button';
      vBtn.title = '打开跨卡带共享媒体资产仓，管理可复用的角色/场景资产';
      vBtn.addEventListener('click', () => cb.onOpenVault?.(vaultId));
      barRight.append(vBtn);
    }

    const contLabel = trialRunning
      ? '⏳ 交棒中…'
      : (allFilled
        ? (expanded ? '✓ 素材齐了，继续往下跑 ▶' : '✓ 继续往下跑 ▶')
        : (expanded ? `▶ 按当前 ${filledCnt}/${totalCnt} 同步并检查下游` : `▶ 检查下游 (${filledCnt}/${totalCnt})`));
    const contBtn = el('button', contLabel, `btn xs ${allFilled ? 'hr-btn-go' : 'primary'}`);
    contBtn.type = 'button';
    contBtn.disabled = Boolean(trialRunning);
    contBtn.addEventListener('click', () => cb.onRelayContinueDownstream?.(selectedStep));
    barRight.append(contBtn);

    bar.append(barLeft, barRight);
    shell.append(bar);

    // 2. Downloads 下载目录自动发现快填条（点「📥 扫描最新下载」展开，零翻文件夹）
    if (dlOpen) {
      const dlPanel = el('div', '', 'hr-dl-tray');
      const dlHead = el('div', '', 'hr-dl-head');
      const targetItem = mergedList.find((x) => x.id === relayDownloadsScan?.targetItemId) || emptyItems[0] || mergedList[0];
      const dlLeft = el('div', '', 'hr-dl-hleft');
      dlLeft.append(
        el('strong', '📥 下载目录最新素材（点卡片即一键拷贝入槽）'),
        el('span', relayDownloadsScan?.downloadsDir || 'Downloads', 'hr-dl-dir')
      );
      const dlActs = el('div', '', 'hr-dl-hright');
      const dlItems = Array.isArray(relayDownloadsScan?.items) ? relayDownloadsScan.items : [];
      if (emptyItems.length > 1 && dlItems.length > 0) {
        const batchCnt = Math.min(emptyItems.length, dlItems.length);
        const batchBtn = el('button', `⚡ 按顺序一键填满 ${batchCnt} 个空槽`, 'btn xs primary');
        batchBtn.type = 'button';
        batchBtn.title = '将最新的下载文件按时间正序依次填入所有剩余空槽';
        batchBtn.addEventListener('click', () => {
          const picked = dlItems.slice(0, batchCnt).reverse();
          const pairs = emptyItems.slice(0, batchCnt).map((slot, i) => ({
            itemId: slot.id,
            dlItem: picked[i]
          }));
          cb.onRelayBatchFillDownloads?.(stepId, pairs, vaultId);
        });
        dlActs.append(batchBtn);
      }
      if (targetItem) {
        const sel = document.createElement('select');
        sel.className = 'ctrl hr-dl-target-sel';
        sel.title = '选择点击下方文件后要填入的目标槽位';
        mergedList.forEach((slot, i) => {
          const o = el('option', `目标槽位：${String(i + 1).padStart(2, '0')} ${slot.title}${slot.hasFile ? ' (已填)' : ' (空)'}`);
          o.value = slot.id;
          sel.append(o);
        });
        sel.value = targetItem.id;
        sel.addEventListener('change', () => cb.onRelaySetDownloadTarget?.(sel.value));
        dlActs.append(sel);
      }
      const closeDl = el('button', '收起', 'btn xs soft');
      closeDl.type = 'button';
      closeDl.addEventListener('click', () => cb.onRelayCloseDownloads?.());
      dlActs.append(closeDl);
      dlHead.append(dlLeft, dlActs);
      dlPanel.append(dlHead);

      if (relayDownloadsScan?.error) {
        dlPanel.append(el('div', `⚠ ${relayDownloadsScan.error}`, 'hr-dl-empty'));
      } else if (!dlItems.length) {
        dlPanel.append(el('div', `下载目录中暂无匹配的${modeKind === 'video' ? '视频 (.mp4/.mov/.webm)' : '图片 (.png/.jpg/.webp)'}文件。去 ${extToolName} 保存后点「刷新最新下载」即可自动发现。`, 'hr-dl-empty'));
      } else {
        const strip = el('div', '', 'hr-dl-strip');
        dlItems.slice(0, 12).forEach((f) => {
          const card = el('button', '', 'hr-dl-card');
          card.type = 'button';
          card.title = `点击一键填入「${targetItem?.title || ''}」：${f.name}`;
          const thumb = el('div', '', 'hr-dl-thumb');
          if (f.media_kind === 'image' && f.url) {
            const img = document.createElement('img');
            img.src = f.url;
            img.alt = f.name;
            thumb.append(img);
          } else if (f.media_kind === 'video' && f.url) {
            const vid = document.createElement('video');
            vid.src = f.url;
            vid.muted = true;
            vid.preload = 'metadata';
            thumb.append(vid, el('span', '🎬 MP4', 'hr-dl-vid-tag'));
          } else {
            thumb.append(el('span', f.ext?.toUpperCase() || 'FILE', 'hr-dl-ext'));
          }
          const meta = el('div', '', 'hr-dl-meta');
          meta.append(
            el('div', f.name, 'hr-dl-name'),
            el('div', `${formatRelEpoch(f.modified_epoch)} · ${formatBytesShort(f.size_bytes)}`, 'hr-dl-sub')
          );
          card.append(thumb, meta);
          card.addEventListener('click', () => {
            const tid = targetItem?.id || emptyItems[0]?.id || mergedList[0]?.id;
            if (tid) cb.onRelayAttachDownload?.(stepId, tid, f, vaultId);
          });
          strip.append(card);
        });
        dlPanel.append(strip);
      }
      shell.append(dlPanel);
    }

    // 3. 逐项双栏接力卡列表（左出提示词+参考图 / 右收素材+满意闭环）
    const list = el('div', '', `hr-items-list${expanded ? ' is-expanded' : ''}`);
    mergedList.forEach((it, idx) => {
      const card = el(
        'article',
        '',
        `hr-item-card${it.status === 'approved' && it.hasFile ? ' is-approved' : it.status === 'needs_tweak' ? ' is-tweak' : it.hasFile ? ' is-filled' : ''}`
      );

      // 左列：Outgoing Kit（发给外部工具）
      const left = el('div', '', 'hr-col-out');
      const lHead = el('div', '', 'hr-item-head');
      const lTitleWrap = el('div', '', 'hr-item-title-wrap');
      lTitleWrap.append(
        el('span', String(idx + 1).padStart(2, '0'), 'hr-idx'),
        el('strong', it.title, 'hr-item-title'),
        el('span', it.mediaKind === 'video' ? '🎬 视频' : it.mediaKind === 'audio' ? '🎙 音频' : '🖼 图片', 'hr-kind-pill')
      );
      if (it.durationSec) {
        lTitleWrap.append(el('span', `${it.durationSec}s`, 'hr-meta-pill'));
      }
      const copyPromptBtn = el('button', '📋 复制提示词', 'btn xs primary');
      copyPromptBtn.type = 'button';
      copyPromptBtn.addEventListener('click', () => copyText(it.prompt || it.promptZh, copyPromptBtn));
      lHead.append(lTitleWrap, copyPromptBtn);
      left.append(lHead);

      if (it.prompt) {
        const pBox = el('div', it.prompt, 'hr-prompt-box');
        pBox.title = it.prompt;
        left.append(pBox);
      }
      if (it.promptZh) {
        left.append(el('div', `中文说明：${it.promptZh}`, 'hr-prompt-zh'));
      }
      if (it.cameraNotes || it.dialogue) {
        const noteBits = [];
        if (it.cameraNotes) noteBits.push(`运镜：${it.cameraNotes}`);
        if (it.dialogue) noteBits.push(`台词：「${it.dialogue}」`);
        left.append(el('div', noteBits.join('  ·  '), 'hr-note-line'));
      }

      // 参考图缩略图（如已锁定的角色定妆图 / 首帧图）
      if (it.refImages.length) {
        const refRow = el('div', '', 'hr-ref-row');
        refRow.append(el('span', '参考图：', 'hr-ref-lbl'));
        it.refImages.forEach((rf) => {
          const p = typeof rf === 'string' ? rf : (rf.path || '');
          const lbl = typeof rf === 'string' ? (p.split(/[\\/]/).pop() || '参考图') : (rf.label || p.split(/[\\/]/).pop() || '参考图');
          const resolved = refUrls[p] || null;
          const chip = el('button', '', 'hr-ref-chip');
          chip.type = 'button';
          chip.title = `点击在文件管理器定位参考图：${p}`;
          if (resolved?.url) {
            const im = document.createElement('img');
            im.src = resolved.url;
            im.alt = lbl;
            chip.append(im);
          }
          chip.append(el('span', lbl));
          chip.addEventListener('click', () => cb.onOpenLocalFile?.(p, true));
          refRow.append(chip);
        });
        left.append(refRow);
      }

      // 右列：Incoming Drop Slot + 满意验收微闭环
      const right = el('div', '', 'hr-col-in');
      const fileInput = document.createElement('input');
      fileInput.type = 'file';
      fileInput.className = 'hidden';
      fileInput.accept = it.mediaKind === 'video' ? 'video/*' : it.mediaKind === 'audio' ? 'audio/*' : 'image/*,video/*';
      fileInput.addEventListener('change', () => {
        const f = fileInput.files?.[0];
        if (f) cb.onRelayUploadFile?.(stepId, it.id, f, vaultId);
        fileInput.value = '';
      });
      right.append(fileInput);

      const bindDropHandlers = (zone) => {
        zone.addEventListener('dragover', (ev) => {
          ev.preventDefault();
          zone.classList.add('is-dragover');
        });
        zone.addEventListener('dragleave', () => zone.classList.remove('is-dragover'));
        zone.addEventListener('drop', (ev) => {
          ev.preventDefault();
          zone.classList.remove('is-dragover');
          const f = ev.dataTransfer?.files?.[0];
          if (f) cb.onRelayUploadFile?.(stepId, it.id, f, vaultId);
        });
      };

      if (!it.hasFile) {
        const dz = el('div', '', 'hr-dropzone');
        bindDropHandlers(dz);
        dz.append(
          el('div', `拖入${it.mediaKind === 'video' ? '生成的视频 (.mp4)' : '生成的图片 (.png/.jpg)'}，或点击上传`, 'hr-dz-title')
        );
        const dzActs = el('div', '', 'hr-dz-acts');
        const upBtn = el('button', '📁 选本地文件', 'btn xs soft');
        upBtn.type = 'button';
        upBtn.addEventListener('click', () => fileInput.click());
        const fromDlBtn = el('button', '📥 选最新下载', 'btn xs soft');
        fromDlBtn.type = 'button';
        fromDlBtn.addEventListener('click', () => cb.onRelayScanDownloads?.({
          stepId,
          mediaKind: it.mediaKind,
          targetItemId: it.id
        }));
        dzActs.append(upBtn, fromDlBtn);
        if (canReadVault && lockedVaultAssets.length) {
          const isPickOpen = relayVaultPickerItemId === it.id;
          const vPickBtn = el('button', isPickOpen ? '收起共享仓' : `📦 从共享仓选 (${lockedVaultAssets.length})`, `btn xs${isPickOpen ? ' primary' : ' soft'}`);
          vPickBtn.type = 'button';
          vPickBtn.addEventListener('click', () => cb.onRelayToggleVaultPicker?.(it.id));
          dzActs.append(vPickBtn);
        }
        dz.append(dzActs);
        right.append(dz);

        // 内联共享仓快速挑选面板（零跳转，1 键复用已定妆角色/场景）
        if (canReadVault && relayVaultPickerItemId === it.id && lockedVaultAssets.length) {
          const vp = el('div', '', 'hr-vpick-strip');
          lockedVaultAssets.slice(0, 8).forEach((va) => {
            const vb = el('button', '', 'hr-vpick-card');
            vb.type = 'button';
            vb.title = `复用共享仓资产「${va.name}」`;
            if (va.media_kind === 'image' && va.url) {
              const im = document.createElement('img');
              im.src = va.url;
              im.alt = va.name;
              vb.append(im);
            }
            vb.append(el('span', `⭐ ${va.name}`));
            vb.addEventListener('click', () => cb.onRelayPickVaultAsset?.(stepId, it.id, va, vaultId));
            vp.append(vb);
          });
          right.append(vp);
        }
      } else {
        // 已回填素材预览区
        const prevWrap = el('div', '', 'hr-preview-wrap');
        bindDropHandlers(prevWrap);
        const mediaStage = el('div', '', 'hr-media-stage');
        if (it.mediaKind === 'video' && it.url) {
          const vid = document.createElement('video');
          vid.controls = true;
          vid.playsInline = true;
          vid.preload = 'metadata';
          vid.src = it.url;
          mediaStage.append(vid);
        } else if (it.mediaKind === 'audio' && it.url) {
          const aud = document.createElement('audio');
          aud.controls = true;
          aud.preload = 'metadata';
          aud.src = it.url;
          mediaStage.append(aud);
        } else if (it.url) {
          const img = document.createElement('img');
          img.src = it.url;
          img.alt = it.title;
          img.title = '点击在系统中查看原图';
          img.addEventListener('click', () => cb.onOpenLocalFile?.(it.filePath, false));
          mediaStage.append(img);
        } else {
          mediaStage.append(el('div', it.origName || it.filePath.split(/[\\/]/).pop() || '已附素材', 'hr-file-fallback'));
        }

        const pInfo = el('div', '', 'hr-preview-info');
        const pTop = el('div', '', 'hr-pi-top');
        pTop.append(
          el('span', it.origName || it.filePath.split(/[\\/]/).pop() || '已上传', 'hr-pi-name'),
          it.sizeBytes ? el('span', formatBytesShort(it.sizeBytes), 'hr-pi-size') : el('span', '')
        );
        const pTools = el('div', '', 'hr-pi-tools');
        const repBtn = el('button', '↻ 换文件', 'btn xs soft');
        repBtn.type = 'button';
        repBtn.addEventListener('click', () => fileInput.click());
        const clrBtn = el('button', '×', 'btn xs soft');
        clrBtn.type = 'button';
        clrBtn.title = '清空本槽位素材';
        clrBtn.addEventListener('click', () => cb.onRelayClearItem?.(stepId, it.id, vaultId));
        pTools.append(repBtn, clrBtn);
        pTop.append(pTools);
        pInfo.append(pTop);

        // 满意验收微闭环按钮组
        const satRow = el('div', '', 'hr-sat-row');
        const isApp = it.status === 'approved';
        const appBtn = el('button', isApp ? '✓ 已满意锁定' : '✓ 满意锁定', `btn xs ${isApp ? 'hr-btn-approved' : 'soft'}`);
        appBtn.type = 'button';
        appBtn.addEventListener('click', () => cb.onRelaySetItemStatus?.(stepId, it.id, isApp ? 'pending' : 'approved', '', vaultId));
        satRow.append(appBtn);

        if (canWriteVault) {
          const inVault = Boolean(it.vaultAssetId);
          const svBtn = el('button', inVault ? '⭐ 已存共享仓' : '⭐ 存共享仓复用', `btn xs ${inVault ? 'hr-btn-vaulted' : 'soft'}`);
          svBtn.type = 'button';
          svBtn.title = '存入跨卡带共享媒体资产仓并锁定，后续剧集或其他卡带直接复用';
          svBtn.addEventListener('click', () => cb.onRelaySaveItemToVault?.({
            stepId,
            itemId: it.id,
            vaultId,
            name: it.title,
            category: it.category || 'character',
            prompt: it.prompt || it.promptZh || ''
          }));
          satRow.append(svBtn);
        }

        const isTweakOpen = relayTweakItemId === it.id;
        const twBtn = el('button', isTweakOpen ? '收起修改意见' : '↺ 不满意要改', `btn xs ${it.status === 'needs_tweak' ? 'hr-btn-tweak' : 'soft'}`);
        twBtn.type = 'button';
        twBtn.addEventListener('click', () => cb.onRelayToggleTweak?.(it.id, it.feedbackNote || ''));
        satRow.append(twBtn);

        pInfo.append(satRow);
        prevWrap.append(mediaStage, pInfo);
        right.append(prevWrap);
      }

      // 若点击「↺ 不满意要改」（无论空槽还是已有图，都可反馈给 AI 只改这一项的提示词！）
      if (relayTweakItemId === it.id) {
        const twBox = el('div', '', 'hr-tweak-box');
        const twInp = document.createElement('input');
        twInp.type = 'text';
        twInp.className = 'ctrl hr-tweak-inp';
        twInp.placeholder = '说说哪里不满意（如：脸太幼、换成冷冽短发、镜头拉远点）…';
        twInp.value = (relayTweakDraft && Object.hasOwn(relayTweakDraft, it.id))
          ? relayTweakDraft[it.id]
          : (it.feedbackNote || '');
        twInp.addEventListener('input', () => cb.onRelayUpdateTweakDraft?.(it.id, twInp.value));
        const sendTw = () => {
          const note = twInp.value.trim();
          if (!note) { twInp.focus(); return; }
          cb.onRelaySendTweakToAi?.({
            stepId,
            item: it,
            note,
            vaultId
          });
        };
        twInp.addEventListener('keydown', (ev) => {
          if (ev.key === 'Enter') { ev.preventDefault(); sendTw(); }
        });
        const sendBtn = el('button', '发给 AI 只改这项 →', 'btn xs primary');
        sendBtn.type = 'button';
        sendBtn.addEventListener('click', sendTw);
        twBox.append(twInp, sendBtn);
        right.append(twBox);
      } else if (it.status === 'needs_tweak' && it.feedbackNote) {
        right.append(el('div', `↺ 待调整意见：${it.feedbackNote}`, 'hr-tweak-saved'));
      }

      card.append(left, right);
      list.append(card);
    });

    shell.append(list);
    parent.append(shell);
    return true;
  }

  function renderBottomDock(els, state, cb) {
    const { headLeft, historySelect, compareBtn, runBtn, downstreamBtn, expandBtn, body } = els;
    const {
      draftState,
      selectedStep,
      selectedSubstep,
      stepMeta,
      stepTests,
      activeTestIndex,
      trialRunning,
      hasBindings,
      activePreset,
      presetPlan,
      xray,
      relayStatesByStep,
      relayDownloadsScan,
      relayVaultPickerItemId,
      relayTweakItemId,
      relayTweakDraft
    } = state;
    if (!selectedStep) {
      headLeft.replaceChildren(el('strong', '本次试跑结果', 'bd-title'));
      historySelect?.classList.add('hidden');
      compareBtn?.classList.add('hidden');
      body.replaceChildren();
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepTitle = meta.title || selectedStep.id;
    const pStep = presetPlan?.steps?.[selectedStep.id] || null;
    const isStepSkipped = pStep?.action === 'skipped_by_preset';
    const presetName = activePreset?.name || '默认全链';
    const runs = stepTests?.[selectedStep.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs.length ? runs[curIdx] : null;
    const compareRun = curRun ? findCompareRun(runs, curIdx) : null;
    const hasRealOk = Boolean(curRun?.isRealTrial && curRun.ok);
    const out = hasRealOk ? (curRun.primaryOutput || {}) : {};
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const relayCfg = stepXray?.human_relay?.enabled ? stepXray.human_relay : null;
    const hasRelayItems = Boolean(hasRealOk && Array.isArray(out?.relay_items) && out.relay_items.length > 0);
    const parsed = hasRealOk ? extractHumanOutput(out) : { kpis: [], records: [], recordsKey: '', textPreview: '' };
    const videoLink = hasRealOk ? (curRun.mediaLinks || []).find((m) => m.kind === 'video') : null;
    const audioLink = hasRealOk ? (curRun.mediaLinks || []).find((m) => m.kind === 'audio') : null;

    // 顶栏左侧：精简标题 + 子环节焦点 + 1 条高清晰度实跑回执胶囊（不挤占右侧按钮空间）
    headLeft.replaceChildren();
    headLeft.append(el('strong', stepTitle, 'bd-title'));
    if (selectedSubstep?.label) {
      const subCrumb = el('button', `${selectedSubstep.label} ×`, 'bd-sub-crumb');
      subCrumb.type = 'button';
      subCrumb.title = '当前聚焦右侧内部子环节（点击返回整步视图）';
      subCrumb.addEventListener('click', () => cb.onSelectSubstep?.(null));
      headLeft.append(subCrumb);
    }
    if (trialRunning) {
      headLeft.append(el('span', `正在按「${presetName}」执行真实试跑…`, 'craft-receipt is-running'));
    } else if (isStepSkipped) {
      headLeft.append(el('span', `当前预设「${presetName}」跳过本步`, 'craft-receipt is-skip'));
    } else if (hasRealOk) {
      const durStr = `${(curRun.elapsedMs / 1000).toFixed(1)}s`;
      const runPresetLbl = curRun.presetName || (curRun.presetId ? curRun.presetId : presetName);
      const isStalePreset = Boolean(curRun.presetId && activePreset?.id && curRun.presetId !== activePreset.id);
      let mainFact = summarizeTrialFact(out, curRun, parsed);
      if (hasRelayItems) {
        const rState = relayStatesByStep?.[selectedStep.id]?.items || {};
        const total = out.relay_items.length;
        const filled = out.relay_items.filter((it) => (rState[it.id]?.exists && rState[it.id]?.file_path) || it.submitted_path).length;
        mainFact = out.relay_status === 'awaiting_human'
          ? `✋ 人工接力 ${filled}/${total}`
          : `✓ 已交棒 ${filled}/${total}`;
      }
      const rc = el('span', '', `craft-receipt${isStalePreset ? ' is-stale' : ''}`);
      rc.append(el('span', mainFact));
      if (runPresetLbl) {
        rc.append(el('span', '·', 'sep'), el('span', runPresetLbl, 'preset'));
      }
      rc.append(el('span', '·', 'sep'), el('span', durStr));
      if (isStalePreset) {
        rc.title = `当前展示的是「${runPresetLbl}」的历史实跑结果，点右侧重跑即可生成「${presetName}」的新数据`;
      }
      headLeft.append(rc);
    } else if (curRun?.isRealTrial && !curRun.ok) {
      headLeft.append(el('span', `✗ 试跑报错 · ${curRun.errorCode || '异常'}`, 'craft-receipt is-err'));
    } else {
      headLeft.append(el('span', hasBindings ? `预设：${presetName} · 尚未运行` : '待接入工具', 'bd-head-meta'));
    }

    if (runBtn) {
      const isStalePreset = Boolean(hasRealOk && curRun?.presetId && activePreset?.id && curRun.presetId !== activePreset.id);
      runBtn.disabled = Boolean(trialRunning);
      setBtnIco(
        runBtn,
        trialRunning ? 'clock' : (isStalePreset ? 'play' : (hasRealOk ? 'rotate-cw' : 'play')),
        trialRunning ? '运行中…' : (isStalePreset ? '按新预设重跑' : (hasRealOk ? '重跑本步' : '运行本步')),
        12
      );
      runBtn.className = (!hasRealOk || isStalePreset) ? 'btn sm primary' : 'btn sm';
    }
    if (downstreamBtn) {
      const stopId = presetPlan?.stop_after || null;
      const lastActive = presetPlan?.last_active_step || null;
      const atEnd = Boolean((stopId && selectedStep.id === stopId) || (!stopId && lastActive && selectedStep.id === lastActive));
      downstreamBtn.classList.toggle('hidden', atEnd || isStepSkipped);
      downstreamBtn.disabled = Boolean(trialRunning || isStepSkipped || atEnd);
      if (stopId && !atEnd) {
        const stopTitle = stepMeta?.[stopId]?.title || stopId;
        downstreamBtn.textContent = `跑到终点 (${stopTitle})`;
      } else {
        downstreamBtn.textContent = '跑到终点';
      }
    }
    if (expandBtn) {
      setBtnIco(expandBtn, 'maximize', runs.length > 1 ? `展开详情 (${runs.length})` : '展开详情', 12);
    }
    // 历史切换与跨预设对比统一收进「⤢ 展开详情」顶栏，避免把底栏挤爆裁切
    if (compareBtn) compareBtn.classList.add('hidden');
    if (historySelect) historySelect.classList.add('hidden');

    body.replaceChildren();
    const scroll = el('div', '', `bd-stage-scroll craft-bd-stage${trialRunning ? ' is-updating' : ''}`);

    // 0. 若当前步骤在当前预设下已跳过（且无当前预设下的试跑结果），清晰告知并给一键跳转终点
    if (isStepSkipped && (!curRun || !curRun.isRealTrial || curRun.presetId !== activePreset?.id)) {
      const endStepId = presetPlan?.stop_after || presetPlan?.last_active_step;
      const endTitle = stepMeta?.[endStepId]?.title || endStepId || '上游终点';
      const skipBox = el('div', '', 'craft-empty-box');
      skipBox.append(
        el('strong', `⏭ 「${stepTitle}」在当前预设「${presetName}」下已跳过`),
        el('p', pStep?.skip_reason === 'stop_after'
          ? `当前预设已设定在「${endTitle}」提前止步交付，不会执行本步骤，节省等待与算力。`
          : '当前预设已旁路跳过本步骤。你也可以切换回全链路预设或在此临时单步预览。')
      );
      const acts = el('div', '', 'craft-empty-acts');
      if (endStepId && endStepId !== selectedStep.id) {
        const jumpBtn = el('button', `去看预设终点「${endTitle}」`, 'btn sm primary');
        jumpBtn.type = 'button';
        jumpBtn.addEventListener('click', () => cb.onSelectStepId?.(endStepId));
        acts.append(jumpBtn);
      }
      const restoreBtn = el('button', '在当前预设恢复执行本步', 'btn sm');
      restoreBtn.type = 'button';
      restoreBtn.addEventListener('click', () => cb.onRestoreStepInPreset?.(selectedStep.id));
      acts.append(restoreBtn);
      skipBox.append(acts);
      scroll.append(skipBox);
      body.append(scroll);
      return;
    }

    // 0B. 子环节聚焦轻提示条（仅在无 data_trace 时显示；有 data_trace 时阶段条已自带高亮，避免重复占高度）
    if (selectedSubstep?.label && hasRealOk && !out?.data_trace?.stages?.length) {
      const focusBar = el('div', '', 'bd-substep-focus');
      const presetApplied = out.preset_applied && typeof out.preset_applied === 'object' ? out.preset_applied : null;
      const extraInfo = presetApplied?.mode
        ? `当前做法：${presetApplied.mode}${presetApplied.guidance ? ' · 口径已生效' : ''}`
        : (selectedSubstep.summary || '');
      focusBar.append(
        el('span', `聚焦子环节：${selectedSubstep.label}`, 'bsf-title'),
        el('small', extraInfo, 'bsf-desc')
      );
      scroll.append(focusBar);
    }

    // 1. 未连接真工具
    if (!hasBindings && (!curRun || !curRun.isRealTrial)) {
      const empty = el('div', '', 'craft-empty-box');
      empty.append(
        el('strong', '当前卡带尚未接入可执行工具'),
        el('p', '让左侧 AI 接好真实工具并运行一次，这里会立刻呈现清晰的真实产出卡片或成片预览。')
      );
      const askAiBtn = el('button', '✨ 让左侧 AI 接入并试跑', 'btn sm primary');
      askAiBtn.type = 'button';
      askAiBtn.addEventListener('click', () => cb.onAskAiConnectTools?.(selectedStep));
      empty.append(askAiBtn);
      scroll.append(empty);
      body.append(scroll);
      return;
    }

    // 2. 尚未试跑空态
    if (!curRun || !curRun.isRealTrial) {
      const empty = el('div', '', 'craft-empty-box');
      empty.append(
        el('strong', relayCfg
          ? `✋ 「${stepTitle}」是人工接力节点 · 点「▶ 运行本步」生成发给 ${relayCfg.external_tool_name || '外部工具'} 的提示词包`
          : `点「▶ 运行本步」，当场看清「${stepTitle}」跑出了什么`),
        el('p', relayCfg
          ? (relayCfg.instructions || '运行后会在本工作台列出可一键复制的提示词、参考图与右侧回填槽（支持拖入文件、扫描 Downloads 自动发现、共享资产仓复用与单项满意闭环）。')
          : '直接真跑并在这里完整展示本次真实条目、音频分段或 1080p 成片，无需切去运行台验证。')
      );
      const acts = el('div', '', 'craft-empty-acts');
      const goBtn = el('button', '▶ 运行本步', 'btn sm primary');
      goBtn.type = 'button';
      goBtn.disabled = Boolean(trialRunning);
      goBtn.addEventListener('click', () => cb.onTestSelectedStep?.());
      const downBtn = el('button', '跑到终点看最终成片', 'btn sm');
      downBtn.type = 'button';
      downBtn.disabled = Boolean(trialRunning);
      downBtn.addEventListener('click', () => cb.onRunDownstreamTrial?.());
      acts.append(goBtn, downBtn);
      empty.append(acts);
      scroll.append(empty);
      body.append(scroll);
      return;
    }

    // 3. 真实报错
    if (!curRun.ok) {
      renderUnsanitizedErrorBox(scroll, curRun);
      const fixRow = el('div', '', 'calm-err-foot');
      const fixBtn = el('button', '🛠 发给左侧 AI 修复并重跑', 'btn sm primary');
      fixBtn.type = 'button';
      fixBtn.addEventListener('click', () => cb.onSendTrialToAi?.(curRun, selectedStep, true));
      fixRow.append(fixBtn);
      scroll.append(fixRow);
      body.append(scroll);
      return;
    }

    // 4. 统一产出内容渲染（底栏与「⤢ 展开详情」100% 同一套内容优先渲染引擎）
    renderUnifiedTrialContent(scroll, {
      state,
      selectedStep,
      stepTitle,
      curRun,
      compareRun,
      out,
      parsed,
      relayCfg,
      hasRelayItems,
      expanded: false
    }, cb);
    body.append(scroll);
  }

  function renderWorkbenchModal(boxEl, state, cb, buildModalHead) {
    const {
      selectedStep,
      stepMeta,
      stepTests,
      activeTestIndex,
      testDetailIdx,
      testDetailView,
      workbenchTab
    } = state;
    const title = stepMeta?.[selectedStep?.id]?.title || selectedStep?.id || '当前步骤';
    const runs = stepTests?.[selectedStep?.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs[curIdx] || null;
    const compareRun = curRun ? findCompareRun(runs, curIdx) : null;
    const activeTab = workbenchTab || 'trace';

    const hasRealOk = Boolean(curRun?.isRealTrial && curRun.ok);
    const out = hasRealOk ? (curRun.primaryOutput || {}) : {};
    const stepXray = state.xray?.steps?.[selectedStep?.id] || null;
    const relayCfg = stepXray?.human_relay?.enabled ? stepXray.human_relay : null;
    const hasRelayItems = Boolean(hasRealOk && Array.isArray(out?.relay_items) && out.relay_items.length > 0);
    const parsed = hasRealOk ? extractHumanOutput(out) : { kpis: [], records: [], recordsKey: '', textPreview: '' };
    const allItems = hasRealOk ? normalizeTraceItems(curRun, parsed) : [];

    const factLabel = hasRealOk
      ? (hasRelayItems ? `${out.relay_items.length} 项人工接力素材` : summarizeTrialFact(out, curRun, parsed).replace(/^✓\s*/, ''))
      : (curRun?.summaryTag || '尚未试跑');
    const subText = curRun
      ? [curRun.presetName || '', factLabel, `${(curRun.elapsedMs / 1000).toFixed(1)}s`].filter(Boolean).join(' · ')
      : '尚未试跑';

    const head = buildModalHead(
      hasRelayItems ? `✋ 人工接力 · ${title}` : `${title} · 试跑详情`,
      subText,
      cb.closeModal
    );
    const tabSeg = el('div', '', 'wb-head-seg');
    [
      { id: 'trace', label: hasRelayItems ? '✋ 人工接力' : '真实产出' },
      { id: 'history', label: `试跑历史 (${runs.length})` },
      { id: 'raw', label: '原始回执' }
    ].forEach((t) => {
      const b = el('button', t.label, activeTab === t.id ? 'active' : '');
      b.type = 'button';
      b.addEventListener('click', () => cb.onSetWorkbenchTab?.(t.id));
      tabSeg.append(b);
    });
    const closeBtn = head.querySelector('.close-x');
    if (closeBtn) head.insertBefore(tabSeg, closeBtn);
    else head.append(tabSeg);
    boxEl.append(head);

    const body = el('div', '', `modal-body no-pad wb-modal-body${activeTab === 'trace' ? ' is-unified' : ''}`);

    if (!curRun) {
      const empty = el('div', '', 'wb-empty-wrap');
      const card = el('div', '', 'craft-empty-box');
      card.append(
        el('strong', `「${title}」还没有真实试跑数据`),
        el('p', '先运行一次本步，即可在这里宽屏查看完整产出、音频时间轴或逐项细节。')
      );
      const goBtn = el('button', '▶ 立即真实试跑', 'btn sm primary');
      goBtn.type = 'button';
      goBtn.addEventListener('click', () => { cb.closeModal?.(); cb.onTestSelectedStep?.(); });
      card.append(goBtn);
      empty.append(card);
      body.append(empty);
      boxEl.append(body);
      return;
    }

    // ============ 视角 1：真实产出（与底栏 100% 统一的内容优先展开视图！） ============
    if (activeTab === 'trace') {
      const wrap = el('div', '', 'wb-unified-scroll');
      if (!curRun.ok) {
        renderUnsanitizedErrorBox(wrap, curRun);
        const fixRow = el('div', '', 'calm-err-foot');
        const fixBtn = el('button', '🛠 发给左侧 AI 修复并重跑', 'btn sm primary');
        fixBtn.type = 'button';
        fixBtn.addEventListener('click', () => { cb.closeModal?.(); cb.onSendTrialToAi?.(curRun, selectedStep, true); });
        fixRow.append(fixBtn);
        wrap.append(fixRow);
      } else {
        renderUnifiedTrialContent(wrap, {
          state,
          selectedStep,
          stepTitle: title,
          curRun,
          compareRun,
          out,
          parsed,
          relayCfg,
          hasRelayItems,
          expanded: true
        }, cb);
      }
      body.append(wrap);
      boxEl.append(body);
      return;
    }

    // ============ 视角 2：试跑历史对比 ============
    if (activeTab === 'history') {
      const split = el('div', '', 'wb-split');
      const rail = el('aside', '', 'wb-master');
      rail.append(el('div', `历史试跑记录 (${runs.length})`, 'wb-master-head'));
      const thList = el('div', '', 'wb-master-scroll');
      runs.forEach((r, i) => {
        const item = el('button', '', `wb-item-row${i === curIdx ? ' active' : ''}`);
        item.type = 'button';
        const top = el('div', '', 'wb-ir-top');
        top.append(
          el('span', `#${runs.length - i}`, `wb-ir-num${i === curIdx ? ' is-accent' : ''}`),
          el('span', r.presetName || r.trialId || `试跑 #${runs.length - i}`, 'wb-ir-title')
        );
        const bot = el('div', '', 'wb-ir-bot');
        bot.append(
          el('span', r.summaryTag || '', 'wb-ir-meta'),
          el('span', r.time || '', 'wb-ir-meta')
        );
        item.append(top, bot);
        item.addEventListener('click', () => cb.onSelectTestRunIndex(i));
        thList.append(item);
      });
      rail.append(thList);

      const right = el('section', '', 'wb-detail');
      const dScroll = el('div', '', 'wb-detail-scroll');
      if (!curRun.ok) {
        renderUnsanitizedErrorBox(dScroll, curRun);
      } else {
        const sumBar = el('div', '', 'cf-trace-summary');
        sumBar.append(
          el('span', curRun.presetName || '默认预设', 'cf-ts-badge'),
          el('span', `试跑编号 ${curRun.trialId || '-'} · 耗时 ${(curRun.elapsedMs / 1000).toFixed(2)}s · ${factLabel}`, 'cf-ts-text')
        );
        dScroll.append(sumBar);
        renderUnifiedTrialContent(dScroll, {
          state,
          selectedStep,
          stepTitle: title,
          curRun,
          compareRun,
          out,
          parsed,
          relayCfg,
          hasRelayItems,
          expanded: true
        }, cb);
      }
      right.append(dScroll);
      split.append(rail, right);
      body.append(split);
      boxEl.append(body);
      return;
    }

    // ============ 视角 3：开发者原始回执（JSON / 检查摘要 / stderr） ============
    const rawWrap = el('div', '', 'wb-raw-wrap');
    const selIdx = testDetailIdx !== null && curRun.items[testDetailIdx] ? testDetailIdx : 0;
    if (curRun.items[selIdx]) {
      renderInlineDetailView(rawWrap, curRun, selIdx, testDetailView || 'json', selectedStep.id, cb, { hideBack: true });
    } else {
      rawWrap.append(el('pre', JSON.stringify(curRun.rawDetail || curRun, null, 2), 'raw-json-pre'));
    }
    body.append(rawWrap);
    boxEl.append(body);
  }

  /**
   * 97vw × 95vh 全屏高清看图 / 缩放 / 对比 / 拉框批注浮层。
   */
  function renderFullscreenModal(boxEl, state, cb, buildModalHead) {
    const { selectedStep, stepMeta, stepTests, activeTestIndex } = state;
    const title = stepMeta?.[selectedStep?.id]?.title || selectedStep?.id || '当前步骤';
    const runs = stepTests?.[selectedStep?.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs[curIdx] || null;
    const compareRun = curRun ? findCompareRun(runs, curIdx) : null;

    const head = buildModalHead(
      `⛶ 全屏素材检视与批注 · ${title}`,
      curRun ? `${curRun.trialId || ''} · ${curRun.summaryTag || ''}` : '暂无预览图',
      cb.closeModal
    );
    if (runs.length > 1) {
      const sel = document.createElement('select');
      sel.className = 'bd-history-select';
      sel.title = '切换试跑历史版本';
      runs.forEach((r, idx) => {
        const opt = el('option', `#${runs.length - idx} · ${r.summaryTag || r.time}`);
        opt.value = String(idx);
        sel.append(opt);
      });
      sel.value = String(curIdx);
      sel.addEventListener('change', (ev) => cb.onSelectTestRunIndex?.(Number(ev.target.value) || 0));
      const closeBtn = head.querySelector('.close-x');
      if (closeBtn) head.insertBefore(sel, closeBtn);
      else head.append(sel);
    }
    boxEl.append(head);

    const body = el('div', '', 'modal-body trial-fs-body');
    if (!curRun || !curRun.images?.length) {
      const empty = el('div', '', 'test-empty');
      empty.append(el('strong', '当前试跑没有可全屏查看的图片素材。'));
      body.append(empty);
      boxEl.append(body);
      return;
    }
    renderVisualStage(body, curRun, compareRun, state, cb, { fullscreen: true });
    boxEl.append(body);
  }

  function bindResizer(resizerEl, dockEl) {
    if (!resizerEl || !dockEl) return;
    let startY = null;
    let startH = 260;
    resizerEl.addEventListener('pointerdown', (ev) => {
      startY = ev.clientY;
      startH = dockEl.getBoundingClientRect().height;
      resizerEl.setPointerCapture(ev.pointerId);
    });
    resizerEl.addEventListener('pointermove', (ev) => {
      if (startY === null) return;
      const next = Math.max(150, Math.min(580, startH + (startY - ev.clientY)));
      dockEl.style.height = `${Math.round(next)}px`;
    });
    resizerEl.addEventListener('pointerup', (ev) => {
      if (startY === null) return;
      startY = null;
      try { resizerEl.releasePointerCapture(ev.pointerId); } catch {}
    });
  }

  const exportsObj = {
    buildContractProbeRun,
    buildRealTrialRun,
    extractHumanOutput,
    summarizeRealTrialForCard,
    renderRightTrialStage,
    renderBottomDock,
    renderWorkbenchModal,
    renderFullscreenModal,
    bindResizer
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorTestDockImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
