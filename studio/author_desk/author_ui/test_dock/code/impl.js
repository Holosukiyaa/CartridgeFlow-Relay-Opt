/* C3b3 单步试跑与契约台 · 纯内部实现（无 IPC、无跨房引用、零业务写死假数据） */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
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
      news_count: '新闻条数',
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

    const records = bestArr.slice(0, 20).map((rec, i) => {
      const title = rec.zh_title || rec.title || rec.headline || rec.chapter || rec.name || rec.label || rec.topic || rec.id || `条目 #${i + 1}`;
      const summary = rec.voiceover || rec.narration || rec.narration_fact || rec.script || rec.summary || rec.zh_summary || rec.description || rec.snippet || rec.content || rec.text || rec.body || '';
      const source = rec.source || rec.source_name || rec.site || rec.domain || rec.author || rec.category || '';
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
   * 为中央画布节点底条生成简洁的真实试跑缩略信号（缩略图 + 一句人话状态）。
   */
  function summarizeRealTrialForCard(run) {
    if (!run || !run.isRealTrial) return null;
    if (!run.ok) {
      return { ok: false, text: `✗ 报错 · ${run.errorCode || 'failed'}`, thumbUrl: null };
    }
    const thumbUrl = run.images?.[0]?.data_url || null;
    const sec = run.elapsedMs >= 1000 ? `${(run.elapsedMs / 1000).toFixed(1)}s` : `${run.elapsedMs}ms`;
    const parsed = extractHumanOutput(run.primaryOutput);
    if (run.mediaLinks?.some((m) => m.kind === 'video')) {
      return { ok: true, text: `✓ 真视频已出 · ${sec}`, thumbUrl };
    }
    if (run.mediaLinks?.some((m) => m.kind === 'audio')) {
      return { ok: true, text: `✓ 真音频已出 · ${sec}`, thumbUrl };
    }
    if (parsed.records.length) {
      return { ok: true, text: `✓ 真实产出 ${parsed.records.length} 条 · ${sec}`, thumbUrl };
    }
    if (run.images?.length) {
      return { ok: true, text: `✓ ${run.images.length} 张真图 · ${sec}`, thumbUrl };
    }
    return { ok: true, text: `✓ 真实通过 · ${sec}`, thumbUrl };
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
          const lbl = vi?.label ? vi.label.split(/[（(]/)[0].trim() : k;
          const vStr = String(val).length > 20 ? `${String(val).slice(0, 18)}…` : String(val);
          parts.push(`${lbl}：${vStr}`);
        }
      }
    }
    return parts.slice(0, 3).join(' · ');
  }

  function renderBottomDock(els, state, cb) {
    const { headLeft, historySelect, runBtn, downstreamBtn, body } = els;
    const {
      draftState,
      selectedStep,
      stepMeta,
      stepTests,
      activeTestIndex,
      trialRunning,
      hasBindings
    } = state;
    if (!selectedStep) {
      headLeft.replaceChildren(el('strong', '本次试跑结果', 'bd-title'));
      historySelect?.classList.add('hidden');
      body.replaceChildren();
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepTitle = meta.title || selectedStep.id;
    const runs = stepTests?.[selectedStep.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs.length ? runs[curIdx] : null;
    const compareRun = curRun ? findCompareRun(runs, curIdx) : null;
    const hasRealOk = Boolean(curRun?.isRealTrial && curRun.ok);
    const out = hasRealOk ? (curRun.primaryOutput || {}) : {};
    const parsed = hasRealOk ? extractHumanOutput(out) : { kpis: [], records: [], recordsKey: '', textPreview: '' };
    const videoLink = hasRealOk ? (curRun.mediaLinks || []).find((m) => m.kind === 'video') : null;
    const audioLink = hasRealOk ? (curRun.mediaLinks || []).find((m) => m.kind === 'audio') : null;

    // 顶栏左侧：标题 + 1 条高清晰度「本次实跑回执胶囊」（一眼看清这次跑了什么参数、产出了什么！）
    headLeft.replaceChildren();
    headLeft.append(el('strong', `本次试跑结果 · ${stepTitle}`, 'bd-title'));
    if (trialRunning) {
      headLeft.append(el('span', '⏳ 正在执行真实试跑…', 'craft-receipt is-running'));
    } else if (hasRealOk) {
      const durStr = `${(curRun.elapsedMs / 1000).toFixed(1)}s`;
      const paramStr = formatRunParamsSummary(selectedStep, curRun.inputsUsed, draftState?.view_inputs);
      let mainFact = '✓ 已产出真实结果';
      if (videoLink) {
        const vd = typeof out.duration_sec === 'number' ? ` (${out.duration_sec.toFixed(1)}s)` : '';
        mainFact = `✓ 成片 ${out.resolution || '1080p'}${vd}`;
      } else if (audioLink) {
        const ad = typeof out.duration_sec === 'number' ? ` (${out.duration_sec.toFixed(1)}s)` : '';
        const segCnt = Array.isArray(out.segments) ? out.segments.length : parsed.records.length;
        mainFact = `✓ 合成 ${segCnt || 1} 段音频${ad}`;
      } else if (parsed.records.length) {
        mainFact = `✓ 产出 ${parsed.records.length} 条结果`;
      }
      const rc = el('span', '', 'craft-receipt');
      rc.append(el('span', mainFact));
      if (paramStr) {
        rc.append(el('span', '|', 'sep'), el('span', paramStr, 'param'));
      }
      rc.append(el('span', '|', 'sep'), el('span', durStr));
      headLeft.append(rc);
    } else if (curRun?.isRealTrial && !curRun.ok) {
      headLeft.append(el('span', `✗ 试跑报错 · ${curRun.errorCode || '异常'}`, 'craft-receipt is-err'));
    } else {
      headLeft.append(el('span', hasBindings ? '尚未运行' : '待接入工具', 'bd-head-meta'));
    }

    if (runBtn) {
      runBtn.disabled = Boolean(trialRunning);
      runBtn.textContent = trialRunning ? '运行中…' : (hasRealOk ? '↻ 重跑本步' : '▶ 运行本步');
      runBtn.className = hasRealOk ? 'btn sm' : 'btn sm primary';
    }
    if (downstreamBtn) {
      downstreamBtn.disabled = Boolean(trialRunning);
    }

    if (historySelect) {
      if (runs.length > 1) {
        historySelect.classList.remove('hidden');
        historySelect.replaceChildren();
        runs.forEach((r, idx) => {
          const opt = el('option', `#${runs.length - idx} · ${r.time}`);
          opt.value = String(idx);
          historySelect.append(opt);
        });
        historySelect.value = String(curIdx);
      } else {
        historySelect.classList.add('hidden');
      }
    }

    body.replaceChildren();
    const scroll = el('div', '', `bd-stage-scroll craft-bd-stage${trialRunning ? ' is-updating' : ''}`);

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
        el('strong', `点「▶ 运行本步」，当场看清「${stepTitle}」跑出了什么`),
        el('p', '直接真跑并在这里完整展示本次真实条目、音频分段或 1080p 成片，无需切去运行台验证。')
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

    // 4. 成片视频舞台（左 16:9 播放器 + 右侧成片规格与章节清单）
    if (videoLink) {
      const stage = el('div', '', 'craft-video-stage');
      const vWrap = el('div', '', 'craft-video-player');
      const v = document.createElement('video');
      v.controls = true;
      v.preload = 'metadata';
      v.src = videoLink.url;
      if (curRun.images?.[0]?.data_url) {
        v.poster = curRun.images[0].data_url;
      }
      vWrap.append(v);

      const manifest = el('div', '', 'craft-video-manifest');
      const mTop = el('div', '', 'cvm-title');
      mTop.append(el('strong', out.title || out.episode_title || stepTitle));
      const tweakBtn = el('button', '让 AI 调整成片', 'btn xs');
      tweakBtn.type = 'button';
      tweakBtn.addEventListener('click', () => cb.onSendTrialToAi?.(curRun, selectedStep, false));
      mTop.append(tweakBtn);
      manifest.append(mTop);

      const specs = el('div', '', 'cvm-specs');
      if (out.resolution) specs.append(el('span', out.resolution, 'cvm-spec'));
      if (typeof out.duration_sec === 'number') specs.append(el('span', `时长 ${out.duration_sec.toFixed(1)} 秒`, 'cvm-spec'));
      if (out.theme || curRun.inputsUsed?.theme) specs.append(el('span', `主题：${out.theme || curRun.inputsUsed.theme}`, 'cvm-spec'));
      if (out.voice_label || curRun.inputsUsed?.voice) specs.append(el('span', `主播：${out.voice_label || curRun.inputsUsed.voice}`, 'cvm-spec'));
      if (Array.isArray(out.unique_modules) && out.unique_modules.length) specs.append(el('span', `${out.unique_modules.length} 个不重样动效`, 'cvm-spec'));
      if (out.slide_count) specs.append(el('span', `${out.slide_count} 个镜头`, 'cvm-spec'));
      if (specs.childElementCount) manifest.append(specs);

      const chapList = Array.isArray(out.chapters) ? out.chapters : (parsed.records.length ? parsed.records : []);
      if (chapList.length) {
        const chWrap = el('div', '', 'cvm-chaps');
        chapList.slice(0, 6).forEach((ch, idx) => {
          const row = el('div', '', 'cvm-chap');
          const name = ch.label || ch.title || `镜头 #${idx + 1}`;
          const right = ch.timecode || ch.shotTag || ch.meta || (typeof ch.start_sec === 'number' ? `${ch.start_sec.toFixed(1)}s` : '');
          row.append(el('span', `${String(idx + 1).padStart(2, '0')}  ${name}`), el('span', right));
          chWrap.append(row);
        });
        manifest.append(chWrap);
      } else if (out.chapters_summary) {
        manifest.append(el('div', out.chapters_summary, 'cvm-summary'));
      }

      stage.append(vWrap, manifest);
      scroll.append(stage);
      body.append(scroll);
      return;
    }

    // 5. 音频舞台（主播放器卡 + 清晰分镜时长与口播词网格）
    if (audioLink) {
      const aStage = el('div', '', 'craft-audio-stage');
      const hero = el('div', '', 'craft-audio-hero');
      const aud = document.createElement('audio');
      aud.controls = true;
      aud.preload = 'metadata';
      aud.src = audioLink.url;
      const metaCol = el('div', '', 'cah-meta');
      metaCol.append(
        el('strong', typeof out.duration_sec === 'number' ? `${out.duration_sec.toFixed(1)}s` : '真实音频'),
        el('small', out.voice_label || curRun.inputsUsed?.voice || audioLink.label || '主音轨')
      );
      const tweakBtn = el('button', '让 AI 调配音', 'btn xs');
      tweakBtn.type = 'button';
      tweakBtn.addEventListener('click', () => cb.onSendTrialToAi?.(curRun, selectedStep, false));
      hero.append(aud, metaCol, tweakBtn);
      aStage.append(hero);

      const segs = Array.isArray(out.segments) ? out.segments : (Array.isArray(out.chapters) ? out.chapters : []);
      if (segs.length) {
        const grid = el('div', '', 'craft-seg-grid');
        segs.slice(0, 12).forEach((seg, i) => {
          const card = el('div', '', 'craft-seg-card');
          const dur = typeof seg.duration_sec === 'number'
            ? `${seg.duration_sec.toFixed(1)}s`
            : (typeof seg.a === 'number' && typeof seg.b === 'number' ? `${Math.max(0.1, seg.b - seg.a).toFixed(1)}s` : (seg.timecode || `#${i + 1}`));
          const top = el('div', '', 'csc-top');
          top.append(el('strong', seg.label || `分镜 #${i + 1}`), el('span', dur));
          card.append(top);
          const text = seg.text || seg.voiceover || seg.narration || seg.title || '';
          if (text) card.append(el('p', String(text)));
          grid.append(card);
        });
        aStage.append(grid);
      }
      scroll.append(aStage);
      body.append(scroll);
      return;
    }

    // 6. 预览图舞台（非视频但有真实渲染截图/封面时）
    if (curRun.images?.length) {
      renderVisualStage(scroll, curRun, compareRun, state, cb);
    }

    // 7. 清晰立体分镜/新闻内容卡片（3 层视觉层级 + hover 才露「让 AI 改」）
    if (parsed.records.length) {
      const cardsGrid = el('div', '', 'craft-story-grid');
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
      scroll.append(cardsGrid);
    } else if (!curRun.images?.length) {
      const txt = parsed.textPreview
        || (parsed.kpis.length ? parsed.kpis.slice(0, 6).map((k) => `${k.label}：${k.value}`).join('\n') : '已产出真实结果（点右上角 ⤢ 可查看完整原始回执）。');
      scroll.append(el('div', txt, 'craft-text-card'));
    }

    body.append(scroll);
  }

  function renderWorkbenchModal(boxEl, state, cb, buildModalHead) {
    const { selectedStep, stepMeta, stepTests, activeTestIndex, testDetailIdx, testDetailView } = state;
    const title = stepMeta?.[selectedStep?.id]?.title || selectedStep?.id || '当前步骤';
    const runs = stepTests?.[selectedStep?.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs[curIdx] || null;
    const compareRun = curRun ? findCompareRun(runs, curIdx) : null;

    boxEl.append(buildModalHead(`🧪 宽屏试跑对比与框选批注台 · ${title}`, `${runs.length} 次历史试跑`, cb.closeModal));
    const body = el('div', '', 'modal-body no-pad');

    if (!curRun) {
      const empty = el('div', '', 'test-empty');
      empty.append(el('strong', '暂无试跑记录，先点击「▶ 真实试跑本步」即可在此并排/叠图对比并框选批注。'));
      body.append(empty);
      boxEl.append(body);
      return;
    }

    const wb = el('div', '', 'modal-test-workbench');
    const rail = el('div', '', 'modal-history-rail');
    rail.append(el('div', `试跑历史 (${runs.length})`, 'th-head'));
    const thList = el('div', '', 'th-list');
    runs.forEach((r, i) => {
      const item = el('button', '', `th-item${i === curIdx ? ' active' : ''}`);
      item.type = 'button';
      const top = el('div', '', 'th-item-top');
      top.append(el('span', r.trialId || `#${runs.length - i}`), el('span', r.time));
      item.append(top, el('div', r.summaryTag, 'th-item-sub'));
      item.addEventListener('click', () => cb.onSelectTestRunIndex(i));
      thList.append(item);
    });
    rail.append(thList);

    const mid = el('div', '', 'inline-results-wrap');
    renderUnsanitizedErrorBox(mid, curRun);
    if (curRun.isRealTrial && curRun.images?.length) {
      renderVisualStage(mid, curRun, compareRun, state, cb);
    }
    const selIdx = testDetailIdx !== null && curRun.items[testDetailIdx] ? testDetailIdx : 0;
    curRun.items.forEach((it, idx) => {
      const card = el('article', '', `result-card${idx === selIdx ? ' selected' : ''}`);
      const top = el('div', '', 'rc-top');
      top.append(el('span', it.title, 'rc-title'), el('span', it.provenance, 'rc-prov'));
      card.append(top, el('p', it.snippet, 'rc-snippet'));
      card.addEventListener('click', () => cb.onOpenTestDetail(idx));
      mid.append(card);
    });

    const right = el('div', '', 'modal-detail-col');
    if (curRun.items[selIdx]) {
      renderInlineDetailView(right, curRun, selIdx, testDetailView || 'card', selectedStep.id, cb, { hideBack: true });
    }

    wb.append(rail, mid, right);
    body.append(wb);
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
