/* C3b1 蓝图自由画布 · 纯内部实现（DAG 自动排布、跨步拱形贝塞尔连线、连线运行期干预口闸门、
 * 节点内嵌开放/锁死选项切换、平移/缩放/节点微调拖拽与全局拾取标注）。
 * 严格遵守 FBP 边界：不引用任何其他房间，不发起任何 IPC 请求。 */
(function (global) {
  'use strict';

  const NODE_WIDTH = 340;
  const NODE_PORT_Y = 54;
  const COL_STEP_X = 456;
  const ROW_STEP_Y = 276;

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

  function computeEdgeGeometry(fromPos, toPos, skipIndex, fromWidth) {
    const sx = fromPos.x + (fromWidth > 0 ? fromWidth : NODE_WIDTH);
    const sy = fromPos.y + NODE_PORT_Y;
    const tx = toPos.x;
    const ty = toPos.y + NODE_PORT_Y;
    const isSkipSameRow = (tx - fromPos.x) > Math.round(COL_STEP_X * 1.35) && Math.abs(ty - sy) < 60;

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

  function ico(name, size = 13, fallback = '') {
    if (global.CFIcons?.el) return global.CFIcons.el(name, { size });
    return el('span', fallback);
  }

  function formatChipValue(opt) {
    const raw = opt?.default;
    if (raw === undefined || raw === null || String(raw).trim() === '') return '';
    const s = String(raw).trim();
    const mapped = opt?.choice_labels && typeof opt.choice_labels === 'object' ? opt.choice_labels[s] : '';
    const base = mapped ? String(mapped).split(/[（(]/)[0].trim() : s;
    return base.length > 180 ? `${base.slice(0, 179)}…` : base;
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
    onOpenNodePopover,
    onOpenCodeEntry,
    onToggleGate,
    onTestStep,
    onOpenVault,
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
    let currentTrialSummaries = {};
    let currentStepMeta = {};
    let currentAttachedVaults = [];
    let currentPresetPlan = null;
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

      const maxX = Math.max(1080, ...[...positions.values()].map((p) => p.x + NODE_WIDTH + 180));
      const maxY = Math.max(760, ...[...positions.values()].map((p) => p.y + 620));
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
      const skippedMap = currentPresetPlan?.skipped_map || {};

      for (const edge of edges) {
        const from = positions.get(edge.from);
        const to = positions.get(edge.to);
        if (!from || !to) continue;
        const fromCardEl = world.querySelector(`.work-card[data-node-id="${CSS.escape(edge.from)}"]`);
        const fromW = (fromCardEl && fromCardEl.offsetWidth > 0) ? fromCardEl.offsetWidth : NODE_WIDTH;
        const geom = computeEdgeGeometry(from, to, skipIndex, fromW);
        if (geom.isSkip) skipIndex += 1;

        const edgeSkipped = Boolean(skippedMap[edge.from] || skippedMap[edge.to]);
        const gate = currentGates[edge.from];
        const hasGate = !edgeSkipped && Boolean(gate?.enabled);
        const active = !edgeSkipped && currentSelectedId && (edge.from === currentSelectedId || edge.to === currentSelectedId);

        const path = svgEl('path', {
          d: geom.d,
          class: `graph-edge${edgeSkipped ? ' is-skipped-edge' : hasGate ? ' has-gate' : active ? ' is-active' : ''}`,
          'marker-end': hasGate ? 'url(#cf-arrow-gate)' : active ? 'url(#cf-arrow-active)' : 'url(#cf-arrow)'
        }, svg);
        svgEl('title', {}, path).textContent = edgeSkipped
          ? `${edge.from} → ${edge.to}（当前预设已跳过）`
          : `${edge.from} → ${edge.to}（参数：${edge.args.join(', ')}）`;
        path.addEventListener('click', (ev) => {
          if (isPickerActive && isPickerActive()) return;
          ev.stopPropagation();
          select(edge.to);
        });

        // 在非跨步的主连线中点挂上可点击的「渠道 B：运行期干预口」闸门按钮（已跳过边不挂闸门）
        if (!geom.isSkip && !edgeSkipped && gate && !renderedGateForFrom.has(edge.from)) {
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
          gb.dataset.pickHint = '当前预设决定运行到这一步结束时是否暂停让使用者受控介入。';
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

      // 若当前预设存在中间旁路跳过（bypass），绘制拱形虚线旁路直通连线
      (currentPresetPlan?.bypass_edges || []).forEach((be, idx) => {
        const from = positions.get(be.from);
        const to = positions.get(be.to);
        if (!from || !to) return;
        const fromCardEl = world.querySelector(`.work-card[data-node-id="${CSS.escape(be.from)}"]`);
        const fromW = (fromCardEl && fromCardEl.offsetWidth > 0) ? fromCardEl.offsetWidth : NODE_WIDTH;
        const sx = from.x + fromW;
        const sy = from.y + NODE_PORT_Y;
        const tx = to.x;
        const ty = to.y + NODE_PORT_Y;
        const arcY = Math.min(from.y, to.y) - 44 - (idx % 2) * 24;
        const d = `M ${sx} ${sy} C ${sx + 56} ${arcY}, ${tx - 56} ${arcY}, ${tx - 3} ${ty}`;
        const arc = svgEl('path', {
          d,
          class: 'graph-edge is-bypass-arc',
          'marker-end': 'url(#cf-arrow-active)'
        }, svg);
        svgEl('title', {}, arc).textContent = `当前预设旁路跳过 ${be.via_skipped}：${be.from} ⏭ ${be.to}`;
      });

      // 为步骤下方垂挂的无生命周期松管外挂仓绘制虚线连接杆并基于真实 DOM 高度零缝隙贴合定位
      const vaultsByStep = new Map();
      for (const v of currentAttachedVaults || []) {
        const sid = v.attached_to_step || '';
        if (!positions.has(sid)) continue;
        if (!vaultsByStep.has(sid)) vaultsByStep.set(sid, []);
        vaultsByStep.get(sid).push(v);
      }
      const VAULT_GAP = 24;
      for (const [sid, vList] of vaultsByStep.entries()) {
        const stepPos = positions.get(sid);
        const stepCardEl = world.querySelector(`.work-card[data-node-id="${CSS.escape(sid)}"]`);
        const stepW = (stepCardEl && stepCardEl.offsetWidth > 0) ? stepCardEl.offsetWidth : NODE_WIDTH;
        const stepH = (stepCardEl && stepCardEl.offsetHeight > 0) ? stepCardEl.offsetHeight : 132;
        const anchorX = Math.round(stepPos.x + stepW / 2);
        let prevBottomY = stepPos.y + stepH;
        vList.forEach((v) => {
          const cardTop = Math.round(prevBottomY + VAULT_GAP);
          const vEl = world.querySelector(`.canvas-vault-card[data-vault-id="${CSS.escape(v.id)}"]`);
          let vH = 88;
          if (vEl) {
            const vW = vEl.offsetWidth > 0 ? vEl.offsetWidth : stepW;
            vEl.style.left = `${Math.round(stepPos.x + (stepW - vW) / 2)}px`;
            vEl.style.top = `${cardTop}px`;
            if (vEl.offsetHeight > 0) vH = vEl.offsetHeight;
          }
          const vaultDimmed = Boolean(skippedMap[sid]);
          svgEl('path', {
            d: `M ${anchorX} ${Math.round(prevBottomY)} L ${anchorX} ${cardTop}`,
            class: `graph-edge-vault${v.kind === 'datastore' ? ' is-datastore' : ''}${vaultDimmed ? ' is-dimmed' : ''}`
          }, svg);
          prevBottomY = cardTop + vH;
        });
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
      let minX = Infinity;
      let minY = Infinity;
      let maxX = -Infinity;
      let maxY = -Infinity;
      for (const [sid, p] of positions.entries()) {
        const cardEl = world.querySelector(`.work-card[data-node-id="${CSS.escape(sid)}"]`);
        const w = (cardEl && cardEl.offsetWidth > 0) ? cardEl.offsetWidth : NODE_WIDTH;
        const h = (cardEl && cardEl.offsetHeight > 0) ? cardEl.offsetHeight : 180;
        minX = Math.min(minX, p.x);
        minY = Math.min(minY, p.y);
        maxX = Math.max(maxX, p.x + w);
        maxY = Math.max(maxY, p.y + h);
      }
      for (const vEl of world.querySelectorAll('.canvas-vault-card')) {
        const vx = parseFloat(vEl.style.left) || 0;
        const vy = parseFloat(vEl.style.top) || 0;
        const vw = vEl.offsetWidth > 0 ? vEl.offsetWidth : NODE_WIDTH;
        const vh = vEl.offsetHeight > 0 ? vEl.offsetHeight : 96;
        minX = Math.min(minX, vx);
        minY = Math.min(minY, vy);
        maxX = Math.max(maxX, vx + vw);
        maxY = Math.max(maxY, vy + vh);
      }
      if (!Number.isFinite(minX)) return;
      const contentW = Math.max(320, maxX - minX);
      const contentH = Math.max(200, maxY - minY);
      const padX = 44;
      const padTop = 62;
      const padBottom = 52;
      const availW = Math.max(180, rect.width - padX * 2);
      const availH = Math.max(140, rect.height - padTop - padBottom);
      scale = Math.min(1.02, Math.max(0.38, Math.min(availW / contentW, availH / contentH)));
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
      currentTrialSummaries = opts.trialSummaries || {};
      currentStepMeta = opts.stepMeta || {};
      currentAttachedVaults = Array.isArray(opts.xray?.attached_vaults) ? opts.xray.attached_vaults : [];
      currentPresetPlan = opts.presetPlan || null;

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
        const relayCfg = stepXray?.human_relay?.enabled ? stepXray.human_relay : null;
        const freedom = meta.freedom || stepXray?.freedom || 'locked';
        const freedomText = relayCfg
          ? '人工接力'
          : (meta.ftext || (
            freedom === 'slot' ? '可换插槽' : freedom === 'vibe' ? 'AI 现场发挥' : '固定步骤'
          ));
        const title = meta.title || step.id;
        const summary = meta.summary || stepXray?.summary || `调用工具 ${step.tool}`;
        const num = String(index + 1).padStart(2, '0');
        const isAgentTouched = highlightedStepId && highlightedStepId === step.id;
        const pStep = currentPresetPlan?.steps?.[step.id] || null;
        const isSkipped = pStep?.action === 'skipped_by_preset';
        const isStopAfter = Boolean(pStep?.is_stop_after);

        const cardEl = el(
          'article',
          '',
          `work-card is-${freedom}${relayCfg ? ' is-human-relay' : ''}${isAgentTouched ? ' ai-lit' : ''}${isSkipped ? ' is-skipped-preset' : ''}${isStopAfter ? ' is-stop-after-preset' : ''}`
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
        const headRight = el('div', '', 'wc-head-right');
        headRight.append(
          el('span', relayCfg ? `✋ ${freedomText}` : freedomText, `fbadge ${relayCfg ? 'human-relay' : freedom}`)
        );
        const codeBtn = el('button', '', 'wc-code-btn');
        codeBtn.type = 'button';
        codeBtn.title = '查看本节点源码与接口';
        codeBtn.setAttribute('aria-label', `查看 ${title} 代码`);
        codeBtn.append(ico('code', 13, '</>'));
        codeBtn.addEventListener('pointerdown', (ev) => ev.stopPropagation());
        codeBtn.addEventListener('click', (ev) => {
          if (isPickerActive && isPickerActive()) return;
          ev.stopPropagation();
          select(step.id);
          if (onOpenCodeEntry) onOpenCodeEntry(step, stepXray);
        });
        headRight.append(codeBtn);
        head.append(headLeft, headRight);

        const sumEl = el('p', summary, 'wc-summary');
        main.append(head, sumEl);

        // 策略级预设状态条：一眼看清当前预设对本节点的裁枝、做法、子步跳过或口径特调
        if (pStep) {
          const pTags = [];
          if (isSkipped) {
            pTags.push({
              txt: pStep.skip_reason === 'bypass' ? '⏭ 旁路跳过' : '⏭ 提前止步跳过',
              cls: 'is-skip'
            });
          } else {
            if (isStopAfter) pTags.push({ txt: '🏁 本预设终点', cls: 'is-stop' });
            if (pStep.mode_label) pTags.push({ txt: `⚙ ${pStep.mode_label}`, cls: 'is-mode' });
            if (Array.isArray(pStep.disabled_substeps) && pStep.disabled_substeps.length) {
              pTags.push({ txt: `⏭ 内部跳 ${pStep.disabled_substeps.length} 子步`, cls: 'is-subskip' });
            }
            if (pStep.guidance && pStep.guidance.trim()) {
              pTags.push({ txt: `💬 口径：${pStep.guidance.trim()}`, cls: 'is-guide' });
            }
          }
          if (pTags.length) {
            const pBar = el('div', '', 'wc-preset-bar');
            pTags.forEach((t) => pBar.append(el('span', t.txt, `wc-preset-pill ${t.cls}`)));
            main.append(pBar);
          }
        }

        // 透明展示节点核心做法/规则说明（让 AI 筛选尺度或硬规则不再是黑盒）
        const recipeNote = (stepXray?.recipe_note || stepXray?.vibe_guidance || '').trim();
        if (recipeNote && !isSkipped) {
          main.append(el('div', recipeNote, 'wc-recipe-note'));
        }

        // 极简可调项标签（同步亮出当前预设中文人话取值，切换预设时画布即刻反馈）
        const stepOpts = currentOptionsByStep.get(step.id) || [];
        if (stepOpts.length) {
          const tuneRow = el('div', '', 'wc-tune-chips');
          stepOpts.forEach((o) => {
            const cleanLbl = String(o.short_label || o.label || o.key).split(/[（(]/)[0].trim();
            const valPreview = formatChipValue(o);
            const fullMapped = o.choice_labels?.[String(o.default ?? '')] || String(o.default ?? '');
            const chipText = valPreview ? `${cleanLbl}: ${valPreview}` : cleanLbl;
            const chip = el('button', '', `wc-tune-chip${o.public === false ? ' is-locked' : ''}`);
            chip.type = 'button';
            if (o.public === false) chip.append(ico('lock', 11, ''));
            chip.append(el('span', chipText));
            chip.title = `${cleanLbl} = ${fullMapped || '留空'}（代号 ${o.key}）· 点击就地调整参数与插槽`;
            chip.dataset.pickType = '预设参数';
            chip.dataset.pickLabel = cleanLbl;
            chip.dataset.pickValue = fullMapped;
            chip.dataset.pickStep = step.id;
            chip.dataset.pickHint = `步骤 ${step.id} 的参数 ${o.key}`;
            chip.dataset.pickJson = JSON.stringify({ key: o.key, label: o.label, default: o.default, choices: o.choices || [], public: o.public !== false });
            chip.addEventListener('pointerdown', (ev) => ev.stopPropagation());
            chip.addEventListener('click', (ev) => {
              if (isPickerActive && isPickerActive()) return;
              ev.stopPropagation();
              if (onFocusOption) onFocusOption(o.key, step.id, chip.getBoundingClientRect());
            });
            tuneRow.append(chip);
          });
          main.append(tuneRow);
        }

        const foot = el('div', '', 'wc-foot');
        const trialSummary = currentTrialSummaries[step.id] || null;
        const testedCnt = currentTestCounts[step.id] || 0;
        const strip = el('div', '', 'wc-trial-strip');
        if (trialSummary?.thumbUrl) {
          const th = document.createElement('img');
          th.src = trialSummary.thumbUrl;
          th.alt = title;
          th.className = 'wc-trial-thumb';
          strip.append(th);
        }
        const stTxt = isSkipped
          ? '⏭ 本预设已跳过'
          : (trialSummary
            ? trialSummary.text
            : (relayCfg
              ? `✋ 点试跑生成${relayCfg.external_tool_name ? ` ${relayCfg.external_tool_name} ` : ''}接力包`
              : (testedCnt ? `已试跑 ${testedCnt} 次` : (isAgentTouched ? '✨ AI 刚更新' : '点底部试跑真数据'))));
        const stCls = trialSummary
          ? (trialSummary.isRelayWaiting ? ' is-relay' : trialSummary.ok === true ? ' is-ok' : trialSummary.ok === false ? ' is-err' : '')
          : '';
        strip.append(el('span', stTxt, `wc-trial-txt${stCls}`));
        foot.append(strip);

        const footActs = el('div', '', 'wc-foot-acts');
        const tuneBtn = el('button', '', 'wc-tune-btn');
        tuneBtn.type = 'button';
        tuneBtn.title = '就地调整节点参数、插槽与当前预设策略';
        tuneBtn.setAttribute('aria-label', `配置 ${title}`);
        tuneBtn.append(ico('sliders', 12, '⚙'));
        tuneBtn.addEventListener('pointerdown', (ev) => ev.stopPropagation());
        tuneBtn.addEventListener('click', (ev) => {
          if (isPickerActive && isPickerActive()) return;
          ev.stopPropagation();
          select(step.id);
          if (onOpenNodePopover) onOpenNodePopover(step, cardEl.getBoundingClientRect());
        });

        const runMini = el('button', '', 'btn sm soft wc-run-btn');
        runMini.type = 'button';
        runMini.title = '真实试跑本步骤并在底部舞台查看结果';
        runMini.append(ico('play', 10, '▶'), el('span', '试跑'));
        runMini.addEventListener('pointerdown', (ev) => ev.stopPropagation());
        runMini.addEventListener('click', (ev) => {
          if (isPickerActive && isPickerActive()) return;
          ev.stopPropagation();
          select(step.id);
          if (onTestStep) onTestStep(step);
        });
        footActs.append(tuneBtn, runMini);
        foot.append(footActs);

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

      // 渲染垂挂在步骤下方的无生命周期松管外挂仓卡片（Motion Lab / SQLite 数据仓 / 跨卡带共享媒体资产仓），并联动当前预设明暗
      const skippedMapForVault = currentPresetPlan?.skipped_map || {};
      for (const v of currentAttachedVaults || []) {
        if (!v?.id || !positions.has(v.attached_to_step)) continue;
        const isDs = v.kind === 'datastore';
        const isMv = v.kind === 'media_vault';
        const isDv = v.kind === 'docs_vault';
        const isVaultDimmed = Boolean(skippedMapForVault[v.attached_to_step]);
        const vBtn = el(
          'button',
          '',
          `canvas-vault-card${isDs ? ' is-datastore' : ''}${isMv ? ' is-media-vault' : ''}${isDv ? ' is-docs-vault' : ''}${isVaultDimmed ? ' is-dimmed-preset' : ''}`
        );
        vBtn.type = 'button';
        vBtn.dataset.vaultId = v.id;
        vBtn.dataset.pickType = isMv ? '跨卡带共享媒体资产仓' : (isDv ? '原生文档规则仓' : '松管外挂仓');
        vBtn.dataset.pickLabel = v.title || v.id;
        vBtn.dataset.pickValue = isMv ? '跨卡带共享 · 资产复用' : (isDv ? '原生 Markdown 预览仓' : (v.lifecycle === 'stateless' ? '无生命周期 · 松管' : '松管仓'));
        vBtn.dataset.pickStep = v.attached_to_step;
        const vaultDesc = v.description || v.subtitle || '';
        vBtn.dataset.pickHint = vaultDesc || '挂载于该步骤的无生命周期资产/研收仓';
        vBtn.dataset.pickJson = JSON.stringify(v);

        const top = el('div', '', 'cv-top');
        const iconName = isMv ? 'package' : (isDs ? 'database' : 'book-open');
        const badge = isMv ? '跨卡带共享' : (isDv ? '文档仓 · 自动预览' : '无生命周期 · 松管');
        const titleWrap = el('span', '', 'cv-title');
        titleWrap.append(ico(iconName, 13, ''), el('span', v.title || v.id));
        top.append(
          titleWrap,
          el('span', badge, `cv-badge${isMv ? ' is-mv' : ''}`)
        );
        vBtn.append(top);
        if (vaultDesc) vBtn.append(el('div', vaultDesc, 'cv-desc'));
        const foot = el('div', '', 'cv-foot');
        const openTxt = el('span', '', 'cv-open-link');
        openTxt.append(
          el('span', isMv ? '管理共享资产' : (isDs ? '浏览数据 & 信源' : (isDv ? '阅读仓内文档' : '查看仓内详情'))),
          ico('external-link', 11, '↗')
        );
        foot.append(
          el('span', isMv ? '多卡带读写同一角色/场景资产库' : (isDs ? '随时浏览库内数据与抓取源' : (isDv ? '自动扫描清单 + Markdown 预览' : '查看规则 / 模板预览'))),
          openTxt
        );
        vBtn.append(foot);

        vBtn.addEventListener('pointerdown', (ev) => ev.stopPropagation());
        vBtn.addEventListener('click', (ev) => {
          if (isPickerActive && isPickerActive()) return;
          ev.stopPropagation();
          if (onOpenVault) onOpenVault(v);
        });
        world.append(vBtn);
      }

      const nextSel = opts.selectedId && stepsById.has(opts.selectedId)
        ? opts.selectedId
        : (currentSelectedId && stepsById.has(currentSelectedId) ? currentSelectedId : currentPlan[0] || null);
      if (nextSel) select(nextSel, { silent: opts.silentSelect === true });
      else drawEdgesOnly();

      requestAnimationFrame(() => {
        drawEdgesOnly();
        if (!keepPositions) fitView();
      });
      return { ordered: currentPlan, edgesCount: edges.length };
    }

    let panStart = null;
    viewport.addEventListener('pointerdown', (ev) => {
      if (ev.button !== 0 || !currentCard || (isPickerActive && isPickerActive())) return;
      if (ev.target.closest('.work-card') || ev.target.closest('.edge-gate-pill') || ev.target.closest('.canvas-vault-card')) return;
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
