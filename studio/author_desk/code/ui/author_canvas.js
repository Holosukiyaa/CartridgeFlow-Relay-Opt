/* C3 作者设计台 · Gray2/Gray3 风格自由画布引擎（平移、缩放、节点微调拖拽、SVG 贝塞尔依赖连线） */
(function (global) {
  'use strict';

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

  function createCanvas({ viewport, world, zoomLabel, onSelectStep }) {
    let scale = 1;
    let tx = 48;
    let ty = 112;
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

    function computeAutoLayout(card, plan) {
      const steps = new Map((card.steps || []).map((s) => [s.id, s]));
      const ordered = Array.isArray(plan) && plan.length ? plan.filter((id) => steps.has(id)) : [...steps.keys()];
      const edgeMap = new Map();
      for (const step of card.steps || []) {
        for (const [argName, src] of Object.entries(step.args || {})) {
          if (!src || !Object.hasOwn(src, 'step') || !steps.has(src.step)) continue;
          const key = `${src.step}->${step.id}`;
          if (!edgeMap.has(key)) edgeMap.set(key, { from: src.step, to: step.id, args: [] });
          edgeMap.get(key).args.push(argName);
        }
      }
      const nextEdges = [...edgeMap.values()];
      const colOf = new Map();
      const rowCount = new Map();
      const nextPos = new Map();
      for (const id of ordered) {
        const incoming = nextEdges.filter((e) => e.to === id && colOf.has(e.from));
        const col = incoming.length ? Math.max(...incoming.map((e) => colOf.get(e.from) + 1)) : 0;
        const row = rowCount.get(col) || 0;
        colOf.set(id, col);
        rowCount.set(col, row + 1);
        nextPos.set(id, { x: 40 + col * 316, y: 36 + row * 196 });
      }
      return { ordered, edges: nextEdges, positions: nextPos };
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

    function describeOutputs(card, stepId) {
      const outs = Object.entries(card.outputs || {}).filter(([, spec]) => spec?.from?.step === stepId).map(([k]) => k);
      if (outs.length) return `输出：${outs.join('、')}`;
      const down = edges.filter((e) => e.from === stepId).map((e) => e.to);
      return down.length ? `流向：${down.join('、')}` : '中间步骤';
    }

    function drawEdgesOnly() {
      const oldSvg = world.querySelector('.graph-svg');
      if (oldSvg) oldSvg.remove();
      const maxX = Math.max(820, ...[...positions.values()].map((p) => p.x + 320));
      const maxY = Math.max(460, ...[...positions.values()].map((p) => p.y + 240));
      const svg = svgEl('svg', { class: 'graph-svg', width: maxX, height: maxY, 'aria-label': '步骤依赖连线' });
      const defs = svgEl('defs', {}, svg);
      const m1 = svgEl('marker', { id: 'cf-arrow', viewBox: '0 0 10 10', refX: 8.5, refY: 5, markerWidth: 6.5, markerHeight: 6.5, orient: 'auto' }, defs);
      svgEl('path', { d: 'M 0 1 L 9 5 L 0 9 z', class: 'graph-arrow' }, m1);
      const m2 = svgEl('marker', { id: 'cf-arrow-active', viewBox: '0 0 10 10', refX: 8.5, refY: 5, markerWidth: 6.5, markerHeight: 6.5, orient: 'auto' }, defs);
      svgEl('path', { d: 'M 0 1 L 9 5 L 0 9 z', class: 'graph-arrow-active' }, m2);

      let skipIndex = 0;
      for (const edge of edges) {
        const from = positions.get(edge.from);
        const to = positions.get(edge.to);
        if (!from || !to) continue;
        const sx = from.x + 236;
        const sy = from.y + 56;
        const tx2 = to.x;
        const ty2 = to.y + 56;
        const isSkipSameRow = (tx2 - from.x) > 380 && Math.abs(ty2 - sy) < 60;
        const active = currentSelectedId && (edge.from === currentSelectedId || edge.to === currentSelectedId);

        let d, mx, my;
        if (isSkipSameRow) {
          const arcY = Math.min(from.y, to.y) - 34 - (skipIndex++ % 3) * 26;
          d = `M ${sx} ${sy} C ${sx + 48} ${arcY}, ${tx2 - 48} ${arcY}, ${tx2 - 3} ${ty2}`;
          mx = (sx + tx2) / 2;
          my = arcY + 14;
        } else {
          const dx = Math.max(56, Math.abs(tx2 - sx) * 0.45);
          d = `M ${sx} ${sy} C ${sx + dx} ${sy}, ${tx2 - dx} ${ty2}, ${tx2 - 3} ${ty2}`;
          mx = (sx + tx2) / 2;
          my = (sy + ty2) / 2;
        }
        const path = svgEl('path', {
          d,
          class: `graph-edge${active ? ' is-active' : ''}`,
          'data-testid': 'graph-edge',
          'marker-end': active ? 'url(#cf-arrow-active)' : 'url(#cf-arrow)'
        }, svg);
        svgEl('title', {}, path).textContent = `${edge.from} → ${edge.to}（参数：${edge.args.join(', ')}）`;
        path.addEventListener('click', (ev) => {
          ev.stopPropagation();
          select(edge.to);
        });

        // 在中点/弧顶放轻量参数标签
        const lbl = edge.args.slice(0, 2).join(', ');
        if (lbl) {
          const pw = Math.max(42, lbl.length * 6.8 + 14);
          svgEl('rect', { x: mx - pw / 2, y: my - 10, width: pw, height: 19, rx: 9.5, class: 'edge-pill-bg' }, svg);
          svgEl('text', { x: mx, y: my + 3.5, 'text-anchor': 'middle', class: 'edge-pill-text' }, svg).textContent = lbl;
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
      const maxX = Math.max(...xs) + 236;
      const maxY = Math.max(...ys) + 174;
      const contentW = Math.max(260, maxX - minX);
      const contentH = Math.max(180, maxY - minY);
      const padX = 72;
      const padTop = 108;
      const padBottom = 86;
      const availW = Math.max(200, rect.width - padX * 2);
      const availH = Math.max(160, rect.height - padTop - padBottom);
      scale = Math.min(1.12, Math.max(0.55, Math.min(availW / contentW, availH / contentH)));
      tx = padX + (availW - contentW * scale) / 2 - minX * scale;
      ty = padTop + (availH - contentH * scale) / 2 - minY * scale;
      applyTransform();
    }

    function render(card, plan, opts = {}) {
      const keepPositions = opts.keepPositions === true;
      isDraftMode = opts.draftMode === true;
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

        const cardEl = el('article', '', `work-card${isDraftMode ? ' is-draft' : ''}`);
        cardEl.dataset.testid = 'graph-node';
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
          el('span', describeOutputs(card, step.id))
        );
        const statusBadge = el(
          'span',
          isDraftMode ? '草稿步骤 · 可编辑' : '正式步骤 · 已校验',
          `form-badge${isDraftMode ? ' is-draft' : ''}`
        );
        main.append(head, toolLine, details, statusBadge);

        const strip = el('div', '', 'recipe-strip');
        strip.append(
          el('span', `别名：${step.tool}`),
          el('span', isDraftMode ? '右侧编辑 ›' : '查看拆解 ›')
        );

        cardEl.append(main, strip, el('span', '', 'port port-in'), el('span', '', 'port port-out'));

        // 支持轻拖微调节点位置，点击选中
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

    // 画布空白平移 + 滚轮缩放
    let panStart = null;
    viewport.addEventListener('pointerdown', (ev) => {
      if (ev.button !== 0) return;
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
      select,
      fitView,
      zoomBy(delta) {
        scale = Math.min(1.75, Math.max(0.45, +(scale + delta).toFixed(2)));
        applyTransform();
      },
      getSelectedId() { return currentSelectedId; }
    };
  }

  global.CFAuthor = global.CFAuthor || {};
  global.CFAuthor.createCanvas = createCanvas;
})(window);
