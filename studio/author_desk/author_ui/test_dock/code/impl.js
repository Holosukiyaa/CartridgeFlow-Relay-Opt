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
      annotations,
      rawDetail: detail
    };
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

  function renderBottomDock(els, state, cb) {
    const { headLeft, historySelect, runBtn, body } = els;
    const { selectedStep, stepMeta, stepTests, activeTestIndex, testDetailIdx, testDetailView, testSourceFilter, trialRunning } = state;
    if (!selectedStep) {
      headLeft.replaceChildren(el('strong', '🧪 节点试跑实验室'));
      historySelect.classList.add('hidden');
      body.replaceChildren();
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepTitle = meta.title || selectedStep.id;
    const runs = stepTests?.[selectedStep.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs.length ? runs[curIdx] : null;
    const compareRun = curRun ? findCompareRun(runs, curIdx) : null;

    headLeft.replaceChildren();
    headLeft.append(
      el('strong', `🧪 节点试跑台 · ${stepTitle}`),
      el('span', curRun ? `${curRun.time} · ${curRun.summaryTag}` : '草稿隔离 · 免 prepare 随时试跑', 'pill')
    );
    if (runBtn) {
      runBtn.disabled = Boolean(trialRunning);
      runBtn.textContent = trialRunning ? '⏳ 正在真实试跑…' : '▶ 真实试跑本步';
    }

    if (runs.length) {
      historySelect.classList.remove('hidden');
      historySelect.replaceChildren();
      runs.forEach((r, idx) => {
        const opt = el('option', `#${runs.length - idx} · ${r.time} · ${r.summaryTag}`);
        opt.value = String(idx);
        historySelect.append(opt);
      });
      historySelect.value = String(curIdx);
    } else {
      historySelect.classList.add('hidden');
    }

    body.replaceChildren();
    if (!curRun) {
      const empty = el('div', '', 'test-empty');
      const left = el('div');
      left.append(
        el('strong', `还没有「${stepTitle}」的真实试跑记录`),
        el('p', '直接以正式同源沙箱执行本步（免 prepare、不进正式存证库），出图后可在图上拖框批注给 AI，满意后一键转正锁定。')
      );
      const actions = el('div', '', 'trial-empty-actions');
      const goBtn = el('button', '▶ 真实试跑本步', 'btn primary');
      goBtn.type = 'button';
      goBtn.disabled = Boolean(trialRunning);
      goBtn.addEventListener('click', () => cb.onTestSelectedStep());
      const downBtn = el('button', '⤵ 从本步向下级联试跑', 'btn soft');
      downBtn.type = 'button';
      downBtn.disabled = Boolean(trialRunning);
      downBtn.addEventListener('click', () => cb.onRunDownstreamTrial?.());
      actions.append(goBtn, downBtn);
      empty.append(left, actions);
      body.append(empty);
      return;
    }

    if (testDetailIdx !== null && curRun.items[testDetailIdx]) {
      renderInlineDetailView(body, curRun, testDetailIdx, testDetailView || 'card', selectedStep.id, cb);
      return;
    }

    const ribbon = el('div', '', 'io-ribbon');
    ribbon.append(el('span', curRun.isRealTrial ? '上游来源' : '本步入参', 'io-tag-lbl'));
    (curRun.inputs || []).forEach((inp) => {
      const isAct = testSourceFilter && testSourceFilter === inp.filterKey;
      const chip = el('span', inp.label, `io-chip${inp.filterKey ? ' clickable' : ''}${isAct ? ' active-filter' : ''}`);
      if (inp.filterKey) chip.addEventListener('click', () => cb.onToggleTestSourceFilter(inp.filterKey));
      ribbon.append(chip);
    });
    ribbon.append(
      el('span', '➔', 'io-arrow'),
      el('span', stepTitle, 'io-step-pill')
    );
    const downBtn = el('button', '⤵ 向下级联', 'btn sm soft');
    downBtn.type = 'button';
    downBtn.disabled = Boolean(trialRunning);
    downBtn.addEventListener('click', () => cb.onRunDownstreamTrial?.());
    ribbon.append(downBtn);
    body.append(ribbon);

    renderUnsanitizedErrorBox(body, curRun);
    if (curRun.isRealTrial && curRun.images?.length) {
      renderVisualStage(body, curRun, compareRun, state, cb);
    }

    const wrap = el('div', '', 'inline-results-wrap');
    curRun.items.forEach((item, idx) => {
      const dimmed = testSourceFilter && item.sourceKey && item.sourceKey !== testSourceFilter;
      const card = el('article', '', `result-card${dimmed ? ' dimmed' : ''}`);
      makePickAttrs(card, {
        type: curRun.isRealTrial ? '真实试跑项' : '契约探针项',
        label: item.title,
        value: item.provenance,
        step: selectedStep.id,
        hint: item.snippet,
        json: item.raw || item
      });
      const top = el('div', '', 'rc-top');
      top.append(el('span', item.title, 'rc-title'), el('span', item.provenance, 'rc-prov'));
      card.append(top, el('p', item.snippet, 'rc-snippet'));
      const foot = el('div', '', 'rc-foot');
      foot.append(el('span', item.meta || ''), el('span', '点击查看完整产出 / JSON →', 'rc-open-hint'));
      card.append(foot);
      card.addEventListener('click', () => cb.onOpenTestDetail(idx));
      wrap.append(card);
    });
    body.append(wrap);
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
    renderBottomDock,
    renderWorkbenchModal,
    renderFullscreenModal,
    bindResizer
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorTestDockImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
