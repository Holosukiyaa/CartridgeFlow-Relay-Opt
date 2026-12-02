/* C3b1 蓝图自由画布 · 纯内部实现（DAG 自动排布、跨步拱形贝塞尔连线、连线运行期干预口闸门、
 * 节点内嵌开放/锁死选项切换、平移/缩放/节点微调拖拽与全局拾取标注）。
 * 严格遵守 FBP 边界：不引用任何其他房间，不发起任何 IPC 请求。 */
(function (global) {
  'use strict';

  const NODE_WIDTH = 248;
  const NODE_PORT_Y = 54;
  const COL_STEP_X = 354;
  const ROW_STEP_Y = 224;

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
      positions.set(id, { x: 28 + col * COL_STEP_X, y: 66 + row * ROW_STEP_Y });
    }

    return { ordered, edges, positions };
  }

  function computeEdgeGeometry(fromPos, toPos, skipIndex) {
    const sx = fromPos.x + NODE_WIDTH;
    const sy = fromPos.y + NODE_PORT_Y;
    const tx = toPos.x;
    const ty = toPos.y + NODE_PORT_Y;
    const isSkipSameRow = (tx - fromPos.x) > 420 && Math.abs(ty - sy) < 60;

    if (isSkipSameRow) {
      const arcY = Math.min(fromPos.y, toPos.y) - 36 - (skipIndex % 3) * 26;
      return {
        isSkip: true,
        d: `M ${sx} ${sy} C ${sx + 52} ${arcY}, ${tx - 52} ${arcY}, ${tx - 3} ${ty}`,
        mx: (sx + tx) / 2,
        my: arcY + 14
      };
    }

    const dx = Math.max(48, Math.abs(tx - sx) * 0.44);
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

  function createCanvas({
    viewport,
    world,
    zoomLabel,
    onSelectStep,
    onToggleInputPublic,
    onFocusOption,
    onToggleGate,
    onTestStep,
    isPickerActive
  }) {
    let scale = 0.88;
    let tx = 28;
    let ty = 64;
    let currentCard = null;
    let currentPlan = [];
    let currentSelectedId = null;
    let currentGates = {};
    let currentOptionsByStep = new Map();
    let currentTestCounts = {};
    let currentStepMeta = {};
    let positions = new Map();
    let edges = [];

    function applyTransform() {
      world.style.transform = `translate(${Math.round(tx)}px, ${Math.round(ty)}px) scale(${scale})`;
      if (zoomLabel) zoomLabel.textContent = `${Math.round(scale * 100)}%`;
    }

    function drawEdgesOnly() {
      const oldSvg = world.querySelector('.graph-svg');
      if (oldSvg) oldSvg.remove();
      for (const oldGate of world.querySelectorAll('.edge-gate-pill')) oldGate.remove();

      const maxX = Math.max(920, ...[...positions.values()].map((p) => p.x + 360));
      const maxY = Math.max(520, ...[...positions.values()].map((p) => p.y + 280));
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

      const m3 = svgEl('marker', {
        id: 'cf-arrow-gate', viewBox: '0 0 10 10', refX: 8.5, refY: 5, markerWidth: 6.5, markerHeight: 6.5, orient: 'auto'
      }, defs);
      svgEl('path', { d: 'M 0 1 L 9 5 L 0 9 z', class: 'graph-arrow-gate' }, m3);

      let skipIndex = 0;
      const renderedGateForFrom = new Set();

      for (const edge of edges) {
        const from = positions.get(edge.from);
        const to = positions.get(edge.to);
        if (!from || !to) continue;
        const geom = computeEdgeGeometry(from, to, skipIndex);
        if (geom.isSkip) skipIndex += 1;

        const gate = currentGates[edge.from];
        const hasGate = Boolean(gate?.enabled);
        const active = currentSelectedId && (edge.from === currentSelectedId || edge.to === currentSelectedId);

        const path = svgEl('path', {
          d: geom.d,
          class: `graph-edge${hasGate ? ' has-gate' : active ? ' is-active' : ''}`,
          'marker-end': hasGate ? 'url(#cf-arrow-gate)' : active ? 'url(#cf-arrow-active)' : 'url(#cf-arrow)'
        }, svg);
        svgEl('title', {}, path).textContent = `${edge.from} → ${edge.to}（参数：${edge.args.join(', ')}）`;
        path.addEventListener('click', (ev) => {
          if (isPickerActive && isPickerActive()) return;
          ev.stopPropagation();
          select(edge.to);
        });

        // 在非跨步的主连线中点挂上可点击的「渠道 B：运行期干预口」闸门按钮
        if (!geom.isSkip && gate && !renderedGateForFrom.has(edge.from)) {
          renderedGateForFrom.add(edge.from);
          const gb = el('button', hasGate ? `✋ ${gate.label}` : '⚡ 直通', `edge-gate-pill${hasGate ? ' active' : ''}`);
          gb.type = 'button';
          gb.style.left = `${Math.round(geom.mx)}px`;
          gb.style.top = `${Math.round(geom.my)}px`;
          gb.title = `点击切换「${currentStepMeta[edge.from]?.title || edge.from}」跑完后是否留运行期人工干预口`;
          gb.dataset.pickType = '运行期干预口';
          gb.dataset.pickLabel = `${currentStepMeta[edge.from]?.title || edge.from} · ${gate.label}`;
          gb.dataset.pickValue = hasGate ? '已开启' : '全自动直通';
          gb.dataset.pickStep = edge.from;
          gb.dataset.pickHint = '作者决定交付给使用者后，运行到这一步结束时是否暂停让使用者受控介入。';
          gb.dataset.pickJson = JSON.stringify({
            step_id: edge.from,
            enabled: hasGate,
            label: gate.label,
            perms: (gate.perms || []).filter((p) => p.on).map((p) => p.key)
          });
          gb.addEventListener('pointerdown', (ev) => ev.stopPropagation());
          gb.addEventListener('click', (ev) => {
            if (isPickerActive && isPickerActive()) return;
            ev.stopPropagation();
            if (onToggleGate) onToggleGate(edge.from);
          });
          world.append(gb);
        }
      }
      world.prepend(svg);
    }

    function select(stepId, opts = {}) {
      currentSelectedId = stepId;
      for (const cardEl of world.querySelectorAll('.work-card')) {
        const isSel = cardEl.dataset.nodeId === stepId;
        cardEl.classList.toggle('selected', isSel);
        cardEl.setAttribute('aria-pressed', String(isSel));
      }
      drawEdgesOnly();
      if (!opts.silent && onSelectStep && currentCard) {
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
      const maxY = Math.max(...ys) + 218;
      const contentW = Math.max(280, maxX - minX);
      const contentH = Math.max(190, maxY - minY);
      const padX = 48;
      const padTop = 64;
      const padBottom = 56;
      const availW = Math.max(180, rect.width - padX * 2);
      const availH = Math.max(140, rect.height - padTop - padBottom);
      scale = Math.min(1.02, Math.max(0.46, Math.min(availW / contentW, availH / contentH)));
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
      const xraySteps = opts.xray?.steps || {};
      const highlightedStepId = opts.highlightedStepId || null;
      currentCard = card;
      currentGates = opts.gates || {};
      currentOptionsByStep = opts.optionsByStep || new Map();
      currentTestCounts = opts.testCounts || {};
      currentStepMeta = opts.stepMeta || {};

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

        const meta = currentStepMeta[step.id] || {};
        const stepXray = xraySteps[step.id] || null;
        const freedom = meta.freedom || stepXray?.freedom || 'locked';
        const freedomText = meta.ftext || (
          freedom === 'slot' ? '可换插槽' : freedom === 'vibe' ? 'AI 现场发挥' : '固定步骤'
        );
        const title = meta.title || step.id;
        const summary = meta.summary || stepXray?.summary || `调用工具 ${step.tool}`;
        const num = String(index + 1).padStart(2, '0');
        const isAgentTouched = highlightedStepId && highlightedStepId === step.id;

        const cardEl = el(
          'article',
          '',
          `work-card is-${freedom}${isAgentTouched ? ' ai-lit' : ''}`
        );
        cardEl.dataset.nodeId = step.id;
        cardEl.dataset.pickType = '流程节点';
        cardEl.dataset.pickLabel = `${num} ${title}`;
        cardEl.dataset.pickValue = freedomText;
        cardEl.dataset.pickStep = step.id;
        cardEl.dataset.pickHint = summary;
        cardEl.dataset.pickJson = JSON.stringify({
          step_id: step.id,
          title,
          freedom: freedomText,
          tool: step.tool,
          args: step.args || {}
        });
        cardEl.setAttribute('role', 'button');
        cardEl.setAttribute('tabindex', '0');
        cardEl.style.left = `${pos.x}px`;
        cardEl.style.top = `${pos.y}px`;

        const main = el('div', '', 'wc-main');
        const head = el('div', '', 'wc-head');
        const headLeft = el('div', '', 'wc-head-left');
        headLeft.append(el('span', num, 'wc-num'), el('span', title, 'wc-title'));
        head.append(headLeft, el('span', freedomText, `fbadge ${freedom}`));

        const sumEl = el('p', summary, 'wc-summary');
        main.append(head, sumEl);

        // 节点内嵌「开放 / 锁死」用户选项条（v8 核心体验）
        const stepOpts = currentOptionsByStep.get(step.id) || [];
        if (stepOpts.length) {
          const optBox = el('div', '', 'wc-options');
          stepOpts.forEach((o) => {
            const row = el('div', '', 'wc-opt-pill');
            const valPreview = o.displayValue ?? o.default ?? '';
            row.dataset.pickType = '可配选项';
            row.dataset.pickLabel = o.label || o.key;
            row.dataset.pickValue = `${valPreview} (${o.public ? '开放' : '锁死'})`;
            row.dataset.pickStep = step.id;
            row.dataset.pickHint = `参数键 ${o.key}，决定是否开放给运行台使用者填写。`;
            row.dataset.pickJson = JSON.stringify({
              key: o.key,
              label: o.label,
              value: o.default,
              public: !!o.public,
              choices: o.choices || []
            });

            const leftSpan = el('span', '', 'wc-opt-text');
            leftSpan.append(el('strong', o.label || o.key), el('span', String(valPreview), 'wc-opt-val'));

            const sw = el('button', o.public ? '开放' : '锁死', `opt-switch-btn ${o.public ? 'pub' : 'fix'}`);
            sw.type = 'button';
            sw.title = o.public ? '点击改为作者锁死默认值' : '点击改为对运行台使用者开放';
            sw.addEventListener('pointerdown', (ev) => ev.stopPropagation());
            sw.addEventListener('click', (ev) => {
              if (isPickerActive && isPickerActive()) return;
              ev.stopPropagation();
              if (onToggleInputPublic) onToggleInputPublic(o.key, step.id);
            });

            row.addEventListener('pointerdown', (ev) => ev.stopPropagation());
            row.addEventListener('click', (ev) => {
              if (isPickerActive && isPickerActive()) return;
              ev.stopPropagation();
              if (onFocusOption) onFocusOption(o.key, step.id);
            });

            row.append(leftSpan, sw);
            optBox.append(row);
          });
          main.append(optBox);
        } else if (meta.inlineTag) {
          const optBox = el('div', '', 'wc-options');
          const pill = el('div', '', 'wc-opt-pill');
          const leftSpan = el('span', '', 'wc-opt-text');
          leftSpan.append(el('strong', meta.inlineTag.label), el('span', meta.inlineTag.value, 'wc-opt-val'));
          pill.append(leftSpan, el('span', meta.inlineTag.badge || '透明可改', 'fbadge vibe'));
          pill.addEventListener('pointerdown', (ev) => ev.stopPropagation());
          pill.addEventListener('click', (ev) => {
            if (isPickerActive && isPickerActive()) return;
            ev.stopPropagation();
            select(step.id);
          });
          optBox.append(pill);
          main.append(optBox);
        }

        const foot = el('div', '', 'wc-foot');
        const testedCnt = currentTestCounts[step.id] || 0;
        foot.append(el('span', testedCnt ? `✓ 已试跑 ${testedCnt} 次` : (isAgentTouched ? 'Agent 刚联动' : '未试跑')));
        const runMini = el('button', meta.testBtn || '▶ 试跑', 'btn sm soft wc-run-btn');
        runMini.type = 'button';
        runMini.addEventListener('pointerdown', (ev) => ev.stopPropagation());
        runMini.addEventListener('click', (ev) => {
          if (isPickerActive && isPickerActive()) return;
          ev.stopPropagation();
          select(step.id);
          if (onTestStep) onTestStep(step);
        });
        foot.append(runMini);

        cardEl.append(main, foot, el('span', '', 'port port-in'), el('span', '', 'port port-out'));

        let dragStart = null;
        let moved = false;
        cardEl.addEventListener('pointerdown', (ev) => {
          if (ev.button !== 0 || (isPickerActive && isPickerActive()) || ev.target.closest('button')) return;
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
      if (nextSel) select(nextSel, { silent: opts.silentSelect === true });
      else drawEdgesOnly();

      if (!keepPositions) requestAnimationFrame(fitView);
      return { ordered: currentPlan, edgesCount: edges.length };
    }

    let panStart = null;
    viewport.addEventListener('pointerdown', (ev) => {
      if (ev.button !== 0 || !currentCard || (isPickerActive && isPickerActive())) return;
      if (ev.target.closest('.work-card') || ev.target.closest('.edge-gate-pill')) return;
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
      const next = Math.min(1.65, Math.max(0.45, +(scale * factor).toFixed(3)));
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
        scale = Math.min(1.65, Math.max(0.45, +(scale + delta).toFixed(2)));
        applyTransform();
      },
      getSelectedId() { return currentSelectedId; }
    };
  }

  const exportsObj = { computeAutoLayout, computeEdgeGeometry, createCanvas };
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorCanvasImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
