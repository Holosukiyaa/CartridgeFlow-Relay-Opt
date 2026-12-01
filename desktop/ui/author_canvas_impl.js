/* C3b1 蓝图自由画布 · 纯内部实现（DAG 自动排布、跨步拱形贝塞尔连线、平移/缩放/节点微调）
 * 严格遵守 FBP 边界：不引用任何其他房间，既可在浏览器中运行，也可在 Node 中直接单测布局算法。 */
(function (global) {
  'use strict';

  const NODE_WIDTH = 236;
  const NODE_PORT_Y = 56;
  const COL_STEP_X = 316;
  const ROW_STEP_Y = 196;

  function computeAutoLayout(card, plan) {
    const steps = new Map((card?.steps || []).map((s) => [s.id, s]));
    const ordered = Array.isArray(plan) && plan.length
      ? plan.filter((id) => steps.has(id))
      : [...steps.keys()];
    const edgeMap = new Map();

    for (const step of card?.steps || []) {
      for (const [argName, src] of Object.entries(step.args || {})) {
        if (!src || !Object.hasOwn(src, 'step') || !steps.has(src.step)) continue;
        const key = `${src.step}->${step.id}`;
        if (!edgeMap.has(key)) edgeMap.set(key, { from: src.step, to: step.id, args: [] });
        edgeMap.get(key).args.push(argName);
      }
    }

    const edges = [...edgeMap.values()];
    const colOf = new Map();
    const rowCount = new Map();
    const positions = new Map();

    for (const id of ordered) {
      const incoming = edges.filter((e) => e.to === id && colOf.has(e.from));
      const col = incoming.length ? Math.max(...incoming.map((e) => colOf.get(e.from) + 1)) : 0;
      const row = rowCount.get(col) || 0;
      colOf.set(id, col);
      rowCount.set(col, row + 1);
      positions.set(id, { x: 40 + col * COL_STEP_X, y: 40 + row * ROW_STEP_Y });
    }

    return { ordered, edges, positions };
  }

  function computeEdgeGeometry(fromPos, toPos, skipIndex) {
    const sx = fromPos.x + NODE_WIDTH;
    const sy = fromPos.y + NODE_PORT_Y;
    const tx = toPos.x;
    const ty = toPos.y + NODE_PORT_Y;
    const isSkipSameRow = (tx - fromPos.x) > 380 && Math.abs(ty - sy) < 60;

    if (isSkipSameRow) {
      const arcY = Math.min(fromPos.y, toPos.y) - 34 - (skipIndex % 3) * 26;
      return {
        isSkip: true,
        d: `M ${sx} ${sy} C ${sx + 48} ${arcY}, ${tx - 48} ${arcY}, ${tx - 3} ${ty}`,
        mx: (sx + tx) / 2,
        my: arcY + 14
      };
    }

    const dx = Math.max(56, Math.abs(tx - sx) * 0.45);
    return {
      isSkip: false,
      d: `M ${sx} ${sy} C ${sx + dx} ${sy}, ${tx - dx} ${ty}, ${tx - 3} ${ty}`,
      mx: (sx + tx) / 2,
      my: (sy + ty) / 2
    };
  }

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function svgEl(tag, attrs, parent) {
    const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [k, v] of Object.entries(attrs || {})) node.setAttribute(k, String(v));
    if (parent) parent.append(node);
    return node;
  }

  function describeInputs(step) {
    const entries = Object.entries(step.args || {});
    if (!entries.length) return '无显式入参';
    return entries.map(([k, v]) => {
      if (v && Object.hasOwn(v, 'input')) return `${k}←表单.${v.input}`;
      if (v && Object.hasOwn(v, 'step')) return `${k}←步骤.${v.step}`;
      return k;
    }).join('、');
  }

  function describeOutputs(card, stepId, edges) {
    const outs = Object.entries(card.outputs || {})
      .filter(([, spec]) => spec?.from?.step === stepId)
      .map(([k]) => k);
    if (outs.length) return `输出：${outs.join('、')}`;
    const down = edges.filter((e) => e.from === stepId).map((e) => e.to);
    return down.length ? `流向：${down.join('、')}` : '中间步骤';
  }

  function createCanvas({ viewport, world, zoomLabel, onSelectStep }) {
    let scale = 1;
    let tx = 48;
    let ty = 104;
    let currentCard = null;
    let currentPlan = [];
    let currentSelectedId = null;
    let isDraftMode = false;
    let positions = new Map();
    let edges = [];

    function applyTransform() {
      world.style.transform = `translate(${Math.round(tx)}px, ${Math.round(ty)}px) scale(${scale})`;
      if (zoomLabel) zoomLabel.textContent = `${Math.round(scale * 100)}%`;
    }

    function drawEdgesOnly() {
      const oldSvg = world.querySelector('.graph-svg');
      if (oldSvg) oldSvg.remove();
      const maxX = Math.max(820, ...[...positions.values()].map((p) => p.x + 320));
      const maxY = Math.max(460, ...[...positions.values()].map((p) => p.y + 240));
      const svg = svgEl('svg', { class: 'graph-svg', width: maxX, height: maxY, 'aria-label': '步骤依赖连线' });
      const defs = svgEl('defs', {}, svg);

      const m1 = svgEl('marker', {
        id: 'cf-arrow', viewBox: '0 0 10 10', refX: 8.5, refY: 5, markerWidth: 6.5, markerHeight: 6.5, orient: 'auto'
      }, defs);
      svgEl('path', { d: 'M 0 1 L 9 5 L 0 9 z', class: 'graph-arrow' }, m1);

      const m2 = svgEl('marker', {
        id: 'cf-arrow-active', viewBox: '0 0 10 10', refX: 8.5, refY: 5, markerWidth: 6.5, markerHeight: 6.5, orient: 'auto'
      }, defs);
      svgEl('path', { d: 'M 0 1 L 9 5 L 0 9 z', class: 'graph-arrow-active' }, m2);

      let skipIndex = 0;
      for (const edge of edges) {
        const from = positions.get(edge.from);
        const to = positions.get(edge.to);
        if (!from || !to) continue;
        const geom = computeEdgeGeometry(from, to, skipIndex);
        if (geom.isSkip) skipIndex += 1;
        const active = currentSelectedId && (edge.from === currentSelectedId || edge.to === currentSelectedId);

        const path = svgEl('path', {
          d: geom.d,
          class: `graph-edge${active ? ' is-active' : ''}`,
          'marker-end': active ? 'url(#cf-arrow-active)' : 'url(#cf-arrow)'
        }, svg);
        svgEl('title', {}, path).textContent = `${edge.from} → ${edge.to}（参数：${edge.args.join(', ')}）`;
        path.addEventListener('click', (ev) => {
          ev.stopPropagation();
          select(edge.to);
        });

        const lbl = edge.args.slice(0, 2).join(', ');
        if (lbl) {
          const pw = Math.max(42, lbl.length * 6.8 + 14);
          svgEl('rect', { x: geom.mx - pw / 2, y: geom.my - 10, width: pw, height: 19, rx: 9.5, class: 'edge-pill-bg' }, svg);
          svgEl('text', { x: geom.mx, y: geom.my + 3.5, 'text-anchor': 'middle', class: 'edge-pill-text' }, svg).textContent = lbl;
        }
      }
      world.prepend(svg);
    }

    function select(stepId) {
      currentSelectedId = stepId;
      for (const cardEl of world.querySelectorAll('.work-card')) {
        const isSel = cardEl.dataset.nodeId === stepId;
        cardEl.classList.toggle('selected', isSel);
        cardEl.setAttribute('aria-pressed', String(isSel));
      }
      drawEdgesOnly();
      if (onSelectStep && currentCard) {
        const step = (currentCard.steps || []).find((s) => s.id === stepId);
        if (step) onSelectStep(step);
      }
    }

    function fitView() {
      if (!positions.size) return;
      const rect = viewport.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      const xs = [...positions.values()].map((p) => p.x);
      const ys = [...positions.values()].map((p) => p.y);
      const minX = Math.min(...xs);
      const minY = Math.min(...ys);
      const maxX = Math.max(...xs) + NODE_WIDTH;
      const maxY = Math.max(...ys) + 174;
      const contentW = Math.max(260, maxX - minX);
      const contentH = Math.max(180, maxY - minY);
      const padX = 72;
      const padTop = 98;
      const padBottom = 86;
      const availW = Math.max(200, rect.width - padX * 2);
      const availH = Math.max(160, rect.height - padTop - padBottom);
      scale = Math.min(1.12, Math.max(0.55, Math.min(availW / contentW, availH / contentH)));
      tx = padX + (availW - contentW * scale) / 2 - minX * scale;
      ty = padTop + (availH - contentH * scale) / 2 - minY * scale;
      applyTransform();
    }

    function clear(emptyTitle, emptyDesc) {
      currentCard = null;
      currentPlan = [];
      currentSelectedId = null;
      positions = new Map();
      edges = [];
      world.replaceChildren();
      world.classList.add('is-empty');
      world.style.transform = '';
      const box = el('div', '', 'canvas-empty');
      box.append(el('strong', emptyTitle || '未加载卡带'), el('p', emptyDesc || ''));
      world.append(box);
    }

    function render(card, plan, opts = {}) {
      world.classList.remove('is-empty');
      const keepPositions = opts.keepPositions === true;
      isDraftMode = opts.draftMode === true;
      const xraySteps = opts.xray?.steps || {};
      const highlightedStepId = opts.highlightedStepId || null;
      currentCard = card;
      const layout = computeAutoLayout(card, plan);
      currentPlan = layout.ordered;
      edges = layout.edges;

      if (!keepPositions) {
        positions = layout.positions;
      } else {
        const next = new Map();
        for (const [id, p] of layout.positions.entries()) {
          next.set(id, positions.get(id) || p);
        }
        positions = next;
      }

      world.replaceChildren();
      const stepsById = new Map((card.steps || []).map((s) => [s.id, s]));

      currentPlan.forEach((stepId, index) => {
        const step = stepsById.get(stepId);
        const pos = positions.get(stepId);
        if (!step || !pos) return;
        const toolDef = card.tools?.[step.tool] || { role: '未声明角色', name: step.tool };
        const stepXray = xraySteps[step.id] || null;
        const freedom = stepXray?.freedom || 'locked';
        const freedomText = freedom === 'slot'
          ? '有界插槽 · 可换样例'
          : freedom === 'vibe'
            ? 'AI 现场生成口'
            : '固定配方';

        const isAgentTouched = highlightedStepId && highlightedStepId === step.id;
        const cardEl = el(
          'article',
          '',
          `work-card is-freedom-${freedom}${isDraftMode ? ' is-draft' : ''}${isAgentTouched ? ' agent-touched' : ''}`
        );
        cardEl.dataset.nodeId = step.id;
        cardEl.setAttribute('role', 'button');
        cardEl.setAttribute('tabindex', '0');
        cardEl.style.left = `${pos.x}px`;
        cardEl.style.top = `${pos.y}px`;

        const main = el('div', '', 'work-card-main');
        const head = el('div', '', 'work-card-head');
        head.append(
          el('span', String(index + 1).padStart(2, '0'), 'node-number'),
          el('span', step.id, 'node-title')
        );
        const toolLine = el('div', `${toolDef.role} / ${toolDef.name}`, 'node-tool-line');
        const details = el('div', '', 'canvas-real-details');
        details.append(
          el('span', `读：${describeInputs(step)}`),
          el('span', describeOutputs(card, step.id, edges))
        );
        const badgeRow = el('div', '', 'badge-row');
        badgeRow.append(el('span', freedomText, `freedom-badge is-${freedom}`));
        if (isDraftMode) badgeRow.append(el('span', '草稿', 'form-badge is-draft'));
        if (isAgentTouched) badgeRow.append(el('span', 'Agent 刚操作', 'agent-tag'));
        main.append(head, toolLine, details, badgeRow);

        const strip = el('div', '', 'recipe-strip');
        const slotCount = Array.isArray(stepXray?.slot_ids) ? stepXray.slot_ids.length : 0;
        strip.append(
          el('span', slotCount ? `插槽×${slotCount} · 别名 ${step.tool}` : `别名：${step.tool}`),
          el('span', isDraftMode ? '右侧编辑 ›' : '透视源码 ›')
        );

        cardEl.append(main, strip, el('span', '', 'port port-in'), el('span', '', 'port port-out'));

        let dragStart = null;
        let moved = false;
        cardEl.addEventListener('pointerdown', (ev) => {
          if (ev.button !== 0) return;
          ev.stopPropagation();
          dragStart = { x: ev.clientX, y: ev.clientY, ox: pos.x, oy: pos.y };
          moved = false;
          cardEl.setPointerCapture(ev.pointerId);
        });
        cardEl.addEventListener('pointermove', (ev) => {
          if (!dragStart) return;
          const dx = (ev.clientX - dragStart.x) / scale;
          const dy = (ev.clientY - dragStart.y) / scale;
          if (Math.hypot(dx, dy) > 4) moved = true;
          if (!moved) return;
          pos.x = Math.round(dragStart.ox + dx);
          pos.y = Math.round(dragStart.oy + dy);
          cardEl.style.left = `${pos.x}px`;
          cardEl.style.top = `${pos.y}px`;
          drawEdgesOnly();
        });
        cardEl.addEventListener('pointerup', (ev) => {
          if (!dragStart) return;
          dragStart = null;
          try { cardEl.releasePointerCapture(ev.pointerId); } catch {}
          if (!moved) select(step.id);
        });
        cardEl.addEventListener('keydown', (ev) => {
          if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); select(step.id); }
        });

        world.append(cardEl);
      });

      const nextSel = opts.selectedId && stepsById.has(opts.selectedId)
        ? opts.selectedId
        : (currentSelectedId && stepsById.has(currentSelectedId) ? currentSelectedId : currentPlan[0] || null);
      if (nextSel) select(nextSel);
      else drawEdgesOnly();

      if (!keepPositions) requestAnimationFrame(fitView);
      return { ordered: currentPlan, edgesCount: edges.length };
    }

    let panStart = null;
    viewport.addEventListener('pointerdown', (ev) => {
      if (ev.button !== 0 || !currentCard) return;
      if (ev.target.closest('.work-card')) return;
      panStart = { x: ev.clientX, y: ev.clientY, ox: tx, oy: ty };
      viewport.classList.add('is-panning');
      viewport.setPointerCapture(ev.pointerId);
    });
    viewport.addEventListener('pointermove', (ev) => {
      if (!panStart) return;
      tx = panStart.ox + (ev.clientX - panStart.x);
      ty = panStart.oy + (ev.clientY - panStart.y);
      applyTransform();
    });
    viewport.addEventListener('pointerup', (ev) => {
      if (!panStart) return;
      panStart = null;
      viewport.classList.remove('is-panning');
      try { viewport.releasePointerCapture(ev.pointerId); } catch {}
    });
    viewport.addEventListener('wheel', (ev) => {
      if (!currentCard) return;
      ev.preventDefault();
      const factor = ev.deltaY < 0 ? 1.1 : 0.9;
      const next = Math.min(1.75, Math.max(0.45, +(scale * factor).toFixed(3)));
      const rect = viewport.getBoundingClientRect();
      const mx = ev.clientX - rect.left;
      const my = ev.clientY - rect.top;
      tx = mx - ((mx - tx) / scale) * next;
      ty = my - ((my - ty) / scale) * next;
      scale = next;
      applyTransform();
    }, { passive: false });

    return {
      render,
      clear,
      select,
      fitView,
      zoomBy(delta) {
        if (!currentCard) return;
        scale = Math.min(1.75, Math.max(0.45, +(scale + delta).toFixed(2)));
        applyTransform();
      },
      getSelectedId() { return currentSelectedId; }
    };
  }

  const exportsObj = { computeAutoLayout, computeEdgeGeometry, createCanvas };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorCanvasImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
