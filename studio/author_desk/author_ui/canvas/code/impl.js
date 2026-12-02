/* C3b1 蓝图自由画布 · 纯内部实现（无限画布 DAG 排布、节点原地展开/收起、动态端口贝塞尔连线、平移/缩放/拖拽）
 * 严格遵守 FBP 边界：不引用任何其他房间，展开区内容通过 onRenderExpanded 回调注入。 */
(function (global) {
  'use strict';

  const NODE_WIDTH = 248;
  const EXPANDED_WIDTH = 388;
  const NODE_PORT_Y = 52;
  const COL_STEP_X = 328;
  const ROW_STEP_Y = 188;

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
      positions.set(id, { x: 48 + col * COL_STEP_X, y: 64 + row * ROW_STEP_Y });
    }

    return { ordered, edges, positions };
  }

  function computeEdgeGeometry(fromPos, toPos, skipIndex, fromWidth = NODE_WIDTH) {
    const sx = fromPos.x + fromWidth;
    const sy = fromPos.y + NODE_PORT_Y;
    const tx = toPos.x;
    const ty = toPos.y + NODE_PORT_Y;
    const isSkipSameRow = (tx - fromPos.x) > (fromWidth + 150) && Math.abs(ty - sy) < 64;

    if (isSkipSameRow) {
      const arcY = Math.min(fromPos.y, toPos.y) - 38 - (skipIndex % 3) * 26;
      return {
        isSkip: true,
        d: `M ${sx} ${sy} C ${sx + 48} ${arcY}, ${tx - 48} ${arcY}, ${tx - 3} ${ty}`,
        mx: (sx + tx) / 2,
        my: arcY + 14
      };
    }

    const dx = Math.max(52, Math.abs(tx - sx) * 0.45);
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

  function createCanvas({ viewport, world, zoomLabel, onSelectStep, onRenderExpanded }) {
    let scale = 1;
    let tx = 48;
    let ty = 104;
    let currentCard = null;
    let currentPlan = [];
    let currentSelectedId = null;
    let currentXray = null;
    let positions = new Map();
    let edges = [];
    const expandedIds = new Set();

    function applyTransform() {
      world.style.transform = `translate(${Math.round(tx)}px, ${Math.round(ty)}px) scale(${scale})`;
      if (zoomLabel) zoomLabel.textContent = `${Math.round(scale * 100)}%`;
    }

    function cardWidthOf(stepId) {
      const cardEl = world.querySelector(`.work-card[data-node-id="${CSS.escape(stepId)}"]`);
      if (cardEl && cardEl.offsetWidth > 0) return cardEl.offsetWidth;
      return expandedIds.has(stepId) ? EXPANDED_WIDTH : NODE_WIDTH;
    }

    function drawEdgesOnly() {
      const oldSvg = world.querySelector('.graph-svg');
      if (oldSvg) oldSvg.remove();
      const maxX = Math.max(960, ...[...positions.values()].map((p) => p.x + EXPANDED_WIDTH + 120));
      const maxY = Math.max(540, ...[...positions.values()].map((p) => p.y + 420));
      const svg = svgEl('svg', { class: 'graph-svg', width: maxX, height: maxY, 'aria-label': '步骤连接关系' });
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
        const fromW = cardWidthOf(edge.from);
        const geom = computeEdgeGeometry(from, to, skipIndex, fromW);
        if (geom.isSkip) skipIndex += 1;
        const active = currentSelectedId && (edge.from === currentSelectedId || edge.to === currentSelectedId);

        const path = svgEl('path', {
          d: geom.d,
          class: `graph-edge${active ? ' is-active' : ''}`,
          'marker-end': active ? 'url(#cf-arrow-active)' : 'url(#cf-arrow)'
        }, svg);
        svgEl('title', {}, path).textContent = `${edge.from} → ${edge.to}`;
        path.addEventListener('click', (ev) => {
          ev.stopPropagation();
          select(edge.to);
        });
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

    function mountExpandedContent(cardEl, step) {
      const existing = cardEl.querySelector('.node-expand-body');
      if (existing) existing.remove();
      const isExp = expandedIds.has(step.id);
      cardEl.classList.toggle('is-expanded', isExp);
      const toggleBtn = cardEl.querySelector('.expand-toggle');
      if (toggleBtn) toggleBtn.textContent = isExp ? '收起 ▴' : '展开详情 ▾';

      if (isExp && typeof onRenderExpanded === 'function') {
        const body = el('div', '', 'node-expand-body');
        // 阻止展开区内的表单点击/拖拽触发卡片拖动
        body.addEventListener('pointerdown', (ev) => ev.stopPropagation());
        onRenderExpanded(body, currentCard, step, currentXray);
        cardEl.append(body);
      }
      requestAnimationFrame(drawEdgesOnly);
    }

    function toggleExpand(stepId, forceState) {
      const next = typeof forceState === 'boolean' ? forceState : !expandedIds.has(stepId);
      if (next) expandedIds.add(stepId);
      else expandedIds.delete(stepId);
      const cardEl = world.querySelector(`.work-card[data-node-id="${CSS.escape(stepId)}"]`);
      const step = (currentCard?.steps || []).find((s) => s.id === stepId);
      if (cardEl && step) mountExpandedContent(cardEl, step);
      if (next) select(stepId);
    }

    function focusStep(stepId, expand = true) {
      if (expand) toggleExpand(stepId, true);
      else select(stepId);
      const p = positions.get(stepId);
      if (!p) return;
      const rect = viewport.getBoundingClientRect();
      const w = cardWidthOf(stepId);
      tx = rect.width / 2 - (p.x + w / 2) * scale;
      ty = Math.max(40, rect.height * 0.34 - p.y * scale);
      applyTransform();
    }

    function fitView() {
      if (!positions.size) return;
      const rect = viewport.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      const xs = [...positions.values()].map((p) => p.x);
      const ys = [...positions.values()].map((p) => p.y);
      const minX = Math.min(...xs);
      const minY = Math.min(...ys);
      const maxX = Math.max(...[...positions.entries()].map(([id, p]) => p.x + cardWidthOf(id)));
      const maxY = Math.max(...ys) + 188;
      const contentW = Math.max(260, maxX - minX);
      const contentH = Math.max(180, maxY - minY);
      const padX = 64;
      const padTop = 76;
      const padBottom = 86;
      const availW = Math.max(200, rect.width - padX * 2);
      const availH = Math.max(160, rect.height - padTop - padBottom);
      scale = Math.min(1.08, Math.max(0.5, Math.min(availW / contentW, availH / contentH)));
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
      expandedIds.clear();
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
      currentXray = opts.xray || null;
      const xraySteps = currentXray?.steps || {};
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

      // 清理已删除步骤的展开记录
      const validSet = new Set(currentPlan);
      for (const id of [...expandedIds]) {
        if (!validSet.has(id)) expandedIds.delete(id);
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
          ? '可换插槽'
          : freedom === 'vibe'
            ? 'AI 现场发挥'
            : '固定步骤';

        const isAgentTouched = highlightedStepId && highlightedStepId === step.id;
        const cardEl = el(
          'article',
          '',
          `work-card is-freedom-${freedom}${isAgentTouched ? ' agent-touched' : ''}`
        );
        cardEl.dataset.nodeId = step.id;
        cardEl.setAttribute('role', 'button');
        cardEl.setAttribute('tabindex', '0');
        cardEl.style.left = `${pos.x}px`;
        cardEl.style.top = `${pos.y}px`;

        const main = el('div', '', 'work-card-main');
        const head = el('div', '', 'work-card-head');
        const headLeft = el('div', '', 'work-card-head-left');
        headLeft.append(
          el('span', String(index + 1).padStart(2, '0'), 'node-number'),
          el('span', step.id, 'node-title')
        );
        head.append(headLeft, el('span', freedomText, `freedom-badge is-${freedom}`));

        const summaryText = stepXray?.summary
          ? stepXray.summary
          : `调用工具 ${toolDef.name}`;
        const summaryEl = el('p', summaryText, 'node-summary-line');
        main.append(head, summaryEl);

        if (isAgentTouched) {
          const tagRow = el('div', '', 'badge-row');
          tagRow.append(el('span', 'AI 助手刚修改', 'agent-tag'));
          main.append(tagRow);
        }

        const strip = el('div', '', 'recipe-strip');
        const slotCount = Array.isArray(stepXray?.slot_ids) ? stepXray.slot_ids.length : 0;
        const hintLeft = slotCount
          ? `含 ${slotCount} 个可换插槽`
          : (freedom === 'vibe' ? '支持 AI 现场创作' : `${toolDef.name}`);
        const expandBtn = el('button', expandedIds.has(step.id) ? '收起 ▴' : '展开详情 ▾', 'expand-toggle');
        expandBtn.type = 'button';
        expandBtn.addEventListener('pointerdown', (ev) => ev.stopPropagation());
        expandBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          toggleExpand(step.id);
        });
        strip.append(el('span', hintLeft, 'strip-hint'), expandBtn);

        cardEl.append(main, strip, el('span', '', 'port port-in'), el('span', '', 'port port-out'));

        if (expandedIds.has(step.id)) {
          mountExpandedContent(cardEl, step);
        }

        let dragStart = null;
        let moved = false;
        cardEl.addEventListener('pointerdown', (ev) => {
          if (ev.button !== 0) return;
          if (ev.target.closest('.node-expand-body') || ev.target.closest('.expand-toggle')) return;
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
        cardEl.addEventListener('dblclick', (ev) => {
          if (ev.target.closest('.node-expand-body')) return;
          ev.stopPropagation();
          toggleExpand(step.id);
        });
        cardEl.addEventListener('keydown', (ev) => {
          if (ev.key === 'Enter') { ev.preventDefault(); toggleExpand(step.id); }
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
      // 如果鼠标在展开节点内部可滚动区，优先滚动内部内容，不缩放画布
      const expScroll = ev.target.closest('.node-expand-body');
      if (expScroll && expScroll.scrollHeight > expScroll.clientHeight) {
        const atTop = expScroll.scrollTop <= 0 && ev.deltaY < 0;
        const atBottom = expScroll.scrollTop + expScroll.clientHeight >= expScroll.scrollHeight - 1 && ev.deltaY > 0;
        if (!atTop && !atBottom) return;
      }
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
      toggleExpand,
      focusStep,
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
