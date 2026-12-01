/* 通用房间式可观测浏览器：动态全景结构图、室内流水线、左右连接流与轨迹点亮。所有文本经 textContent 写入。 */
(function () {
  "use strict";
  const SVG_NS = "http://www.w3.org/2000/svg";
  const $ = id => document.getElementById(id);
  const own = (object, key) => Object.prototype.hasOwnProperty.call(object, key);
  const TABS = {docs: "说明", connections: "连接", code: "代码"};
  const STATUS_CLASSES = {"骨架": "badge-skeleton", "已填示例": "badge-example", "组合": "badge-composite"};
  const STATUS_LABELS = {"骨架": "待填骨架", "已填示例": "干活房间", "组合": "统筹房间"};
  const PALETTES = [
    {bg: "#f4f8fe", stroke: "#8fb3e3", innerStroke: "#bfd4f0", leafFill: "#e8f2ff", accent: "#235da4", arrow: "url(#arrow-blue)"},
    {bg: "#f3faf6", stroke: "#83bfa0", innerStroke: "#a8d4bc", leafFill: "#e3f4ea", accent: "#1f7a53", arrow: "url(#arrow-teal)"},
    {bg: "#f7f4fe", stroke: "#b39ddb", innerStroke: "#cfc0ea", leafFill: "#ede7fb", accent: "#5e3fa3", arrow: "url(#arrow-purple)"},
    {bg: "#fef9f2", stroke: "#dfb078", innerStroke: "#ebd0aa", leafFill: "#fcf0df", accent: "#9e5c13", arrow: "url(#arrow-amber)"}
  ];

  const raw = window.ROOM_PROJECT_DATA || window.CF_PROJECT_DATA;
  const valid = raw && raw.schema_version === 2 && Array.isArray(raw.tree) && Array.isArray(raw.rooms);
  const data = valid ? raw : {tree: [], rooms: [], stats: {}, warnings: [], pending: true, config: {}};
  const config = (data.config && typeof data.config === "object") ? data.config : {};
  const DEMO_LABELS = (config.demo_labels && typeof config.demo_labels === "object") ? config.demo_labels : {};
  const rooms = new Map(data.rooms.map(room => [room.id, room]));
  const nodes = new Map();
  const roomNodes = new Map();
  const parentNodes = new Map();
  const rootIndexByPath = new Map();
  const expanded = new Set(data.tree.map(node => node.path));
  let selectedRoomId = null;
  let traceVersion = 0;
  let traceRecords = [];
  let traceMeta = null;
  let tracePage = 0;
  const TRACE_PAGE_SIZE = 40;

  if ($("brand-title")) $("brand-title").textContent = config.title || data.project_name || "项目结构全景";
  if ($("brand-subtitle")) $("brand-subtitle").textContent = config.subtitle || "从全景结构图逐层点进每间房，看清职责、连接与代码。";

  function el(tag, className, text) {
    const element = document.createElement(tag);
    if (className) element.className = className;
    if (text !== undefined && text !== null) element.textContent = String(text);
    return element;
  }
  function svgEl(tag, attrs = {}, text) {
    const element = document.createElementNS(SVG_NS, tag);
    Object.entries(attrs).forEach(([k, v]) => element.setAttribute(k, String(v)));
    if (text !== undefined && text !== null) element.textContent = String(text);
    return element;
  }
  function append(parent, ...children) {
    children.filter(Boolean).forEach(child => parent.append(child));
    return parent;
  }
  function note(text, className = "muted") { return el("p", className, text); }
  function routeRoom(id, tab = "docs") {
    return "#" + new URLSearchParams({room: id, tab}).toString();
  }
  function routeDirectory(path) { return "#" + new URLSearchParams({dir: path}).toString(); }
  function link(text, href, className) {
    const anchor = el("a", className, text);
    anchor.href = href;
    return anchor;
  }
  function badge(status) {
    return el("span", "badge " + (STATUS_CLASSES[status] || ""), STATUS_LABELS[status] || status);
  }
  function roomLink(id, className) {
    const room = rooms.get(id);
    return room ? link(room.name, routeRoom(id), className) : el("span", "muted", `${id}（不在当前快照）`);
  }
  function indexTree(list, parent = null, rootIdx = 0) {
    list.forEach((node, idx) => {
      const rIdx = parent ? rootIdx : idx;
      nodes.set(node.path, node);
      rootIndexByPath.set(node.path, rIdx);
      if (parent) parentNodes.set(node.path, parent);
      if (node.room_id) roomNodes.set(node.room_id, node);
      indexTree(node.children || [], node, rIdx);
    });
  }
  indexTree(data.tree);

  function paletteForRoom(room) {
    const node = roomNodes.get(room.id);
    const idx = node ? (rootIndexByPath.get(node.path) || 0) : 0;
    return PALETTES[idx % PALETTES.length];
  }
  function allRooms(node) {
    const list = [];
    if (node.room_id && rooms.has(node.room_id)) list.push(rooms.get(node.room_id));
    (node.children || []).forEach(child => list.push(...allRooms(child)));
    return list;
  }
  function ancestors(node) {
    const list = [];
    while (node) { list.unshift(node); node = parentNodes.get(node.path); }
    return list;
  }
  function expandAncestors(node) {
    ancestors(node).slice(0, -1).forEach(parent => expanded.add(parent.path));
  }
  function clipText(text, max) {
    const s = String(text || "");
    return s.length > max ? s.slice(0, max - 1) + "…" : s;
  }
  function orderedChildren(node) {
    const rawChildren = (node.children || []).filter(c => c.room_id && rooms.has(c.room_id));
    const room = node.room_id ? rooms.get(node.room_id) : null;
    if (!room) return rawChildren;
    const childIds = new Set(rawChildren.map(c => c.room_id));
    const callOrder = room.connections.filter(e => e.kind === "call" && childIds.has(e.to)).map(e => e.to);
    return [...rawChildren].sort((a, b) => {
      const ia = callOrder.indexOf(a.room_id), ib = callOrder.indexOf(b.room_id);
      return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
    });
  }

  /* 轨迹状态汇总：区分“通过 / 真正出错 / 向上传错 / 未经过” */
  function analyzeTrace() {
    if (!traceRecords.length) return null;
    const byRoom = new Map();
    let rootFailRoom = null;
    let rootFailMsg = "";
    traceRecords.forEach(ev => {
      if (!ev.roomId) return;
      if (!byRoom.has(ev.roomId)) byRoom.set(ev.roomId, {enters: 0, exits: 0, errors: 0, errorObj: null});
      const st = byRoom.get(ev.roomId);
      if (ev.state === "开始") st.enters++;
      else if (ev.state === "完成") st.exits++;
      else if (ev.state === "失败") {
        st.errors++;
        const err = ev.raw && typeof ev.raw === "object" ? ev.raw.error : null;
        if (!st.errorObj && err) st.errorObj = err;
        if (!rootFailRoom) {
          rootFailRoom = (err && typeof err === "object" && err.room_id) ? String(err.room_id) : ev.roomId;
          rootFailMsg = (err && typeof err === "object" && (err.message || err.code || err.type))
            ? String(err.message || err.code || err.type) : (typeof err === "string" ? err : "执行出错");
        }
      }
    });
    const statusMap = new Map();
    byRoom.forEach((st, id) => {
      let kind = "ok";
      if (id === rootFailRoom) kind = "fail";
      else if (st.errors > 0) kind = "prop";
      else if (st.exits === 0 && st.enters > 0) kind = "run";
      statusMap.set(id, {kind, visits: Math.max(st.enters, st.exits, st.errors), errorObj: st.errorObj});
    });
    return {statusMap, rootFailRoom, rootFailMsg};
  }

  function traceBoxStyle(roomId, baseOpts, traceInfo) {
    if (!traceInfo) return {opts: baseOpts, badgeText: null, badgeFill: null, badgeColor: null, dimmed: false};
    const st = traceInfo.statusMap.get(roomId);
    if (!st) {
      return {
        opts: {...baseOpts, fill: "#f6f7f9", stroke: "#d0d7e0", sw: 1.2},
        badgeText: "未经过", badgeFill: "#eef1f5", badgeColor: "#8a97a6", dimmed: true
      };
    }
    if (st.kind === "fail") {
      return {
        opts: {...baseOpts, fill: "#fff0ee", stroke: "#d63629", sw: 2.5},
        badgeText: "✕ 卡在这里", badgeFill: "#d63629", badgeColor: "#ffffff", dimmed: false
      };
    }
    if (st.kind === "prop") {
      return {
        opts: {...baseOpts, fill: "#fff7ed", stroke: "#d97a2b", sw: 2},
        badgeText: "↑ 传回错误", badgeFill: "#f5dfc6", badgeColor: "#9c4b0e", dimmed: false
      };
    }
    const countLabel = st.visits > 1 ? `✓ ×${st.visits}` : "✓ 通过";
    return {
      opts: {...baseOpts, fill: "#ebf8f0", stroke: "#218c5b", sw: 2},
      badgeText: countLabel, badgeFill: "#218c5b", badgeColor: "#ffffff", dimmed: false
    };
  }

  function drawTraceBadge(g, x, y, text, fill, color) {
    if (!text) return;
    const width = Math.max(46, text.length * 10.5 + 14);
    const bx = x - width;
    g.append(svgEl("rect", {x: bx, y, width, height: 20, rx: 10, fill}));
    g.append(svgEl("text", {
      x: bx + width / 2, y: y + 14, "text-anchor": "middle",
      fill: color, "font-size": 10.5, "font-weight": "700"
    }, text));
  }

  function clickableRoomGroup(roomId, onOpen) {
    const g = svgEl("g", {class: "svg-room", tabindex: "0", role: "link"});
    const room = rooms.get(roomId);
    if (room) g.setAttribute("aria-label", `进入房间：${room.name}`);
    const go = event => {
      event.stopPropagation();
      if (onOpen) onOpen();
      else if (rooms.has(roomId)) window.location.hash = routeRoom(roomId);
    };
    g.addEventListener("click", go);
    g.addEventListener("keydown", event => {
      if (event.key === "Enter" || event.key === " ") { event.preventDefault(); go(event); }
    });
    return g;
  }

  function addArrowDefs(svg) {
    const defs = svgEl("defs");
    [
      ["arrow-blue", "#235da4"],
      ["arrow-teal", "#1f7a53"],
      ["arrow-purple", "#5e3fa3"],
      ["arrow-amber", "#9e5c13"],
      ["arrow-green", "#218c5b"],
      ["arrow-red", "#d63629"],
      ["arrow-slate", "#7c8ea3"]
    ].forEach(([id, color]) => {
      const marker = svgEl("marker", {
        id, viewBox: "0 0 10 10", refX: "8.5", refY: "5",
        markerWidth: "7", markerHeight: "7", orient: "auto-start-reverse"
      });
      marker.append(svgEl("path", {d: "M 0 1.2 L 9 5 L 0 8.8 z", fill: color}));
      defs.append(marker);
    });
    svg.append(defs);
  }

  function buildTraceToolbar() {
    const demos = data.demoTraces && typeof data.demoTraces === "object" ? Object.keys(data.demoTraces) : [];
    if (!demos.length && !traceRecords.length) return null;
    const bar = el("div", "trace-toolbar");
    bar.append(el("span", "trace-toolbar-label", "点亮运行轨迹："));
    const labelKeys = Object.keys(DEMO_LABELS);
    const sorted = [...demos].sort((a, b) => {
      const ia = labelKeys.indexOf(a), ib = labelKeys.indexOf(b);
      if (ia !== -1 || ib !== -1) return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
      return a.localeCompare(b);
    });
    sorted.forEach(caseName => {
      const rawTrace = data.demoTraces[caseName];
      const isFailCase = rawTrace && rawTrace.status && rawTrace.status !== "completed" && rawTrace.status !== "passed" && rawTrace.status !== "ok";
      const btn = el("button", "trace-pill" + (isFailCase ? " is-danger" : ""), DEMO_LABELS[caseName] || caseName);
      btn.type = "button";
      if (traceMeta && traceMeta.caseKey === caseName) btn.classList.add("is-active");
      btn.addEventListener("click", () => loadDemoTrace(caseName));
      bar.append(btn);
    });
    if (traceRecords.length) {
      const clear = el("button", "trace-pill", "关闭高亮");
      clear.type = "button";
      clear.addEventListener("click", clearTrace);
      bar.append(clear);
    }
    return bar;
  }

  function buildTraceBanner(traceInfo) {
    if (!traceInfo) return null;
    const isFail = !!traceInfo.rootFailRoom;
    const banner = el("div", "trace-banner " + (isFail ? "is-fail" : "is-ok"));
    const label = traceMeta ? traceMeta.label : "已加载轨迹";
    if (isFail) {
      const failRoom = rooms.get(traceInfo.rootFailRoom);
      const roomName = failRoom ? failRoom.name : traceInfo.rootFailRoom;
      banner.append(el("span", "", `正在点亮轨迹【${label}】：停在「${roomName}」—— ${traceInfo.rootFailMsg}`));
      const actions = el("div", "trace-banner-actions");
      if (failRoom && selectedRoomId !== failRoom.id) {
        actions.append(link(`直达出错房间：${roomName}`, routeRoom(failRoom.id), "button"));
      }
      const openPanel = el("button", "secondary", "查看步骤详情");
      openPanel.type = "button";
      openPanel.addEventListener("click", () => toggleTrace(true));
      actions.append(openPanel);
      banner.append(actions);
    } else {
      banner.append(el("span", "", `正在点亮轨迹【${label}】：全部通过，共记录 ${traceRecords.length} 个执行事件（绿框为经过的房间）。`));
      const actions = el("div", "trace-banner-actions");
      const openPanel = el("button", "secondary", "查看步骤详情");
      openPanel.type = "button";
      openPanel.addEventListener("click", () => toggleTrace(true));
      actions.append(openPanel);
      banner.append(actions);
    }
    return banner;
  }

  /* 动态全景结构图：自动适应任意 1~4 个顶层工作台与任意层数嵌套房间 */
  function buildOverviewDiagram() {
    const traceInfo = analyzeTrace();
    const section = el("section", "diagram-card");
    const head = el("div", "diagram-head");
    head.append(el("h2", "", "全景结构图（点击任意房间进入）"));
    const legend = el("div", "diagram-legend");
    const legendItems = traceInfo
      ? [["#ebf8f0", "#218c5b", "已通过"], ["#fff0ee", "#d63629", "卡在这里"], ["#f6f7f9", "#d0d7e0", "未经过"]]
      : data.tree.map((n, i) => [PALETTES[i % PALETTES.length].leafFill, PALETTES[i % PALETTES.length].accent, n.name]);
    legendItems.forEach(([bg, border, label]) => {
      const item = el("span", "legend-item");
      const dot = el("span", "legend-dot");
      dot.style.background = bg;
      dot.style.border = `1.5px solid ${border}`;
      item.append(dot, el("span", "", label));
      legend.append(item);
    });
    head.append(legend);
    section.append(head);

    const toolbar = buildTraceToolbar();
    if (toolbar) section.append(toolbar);
    const banner = buildTraceBanner(traceInfo);
    if (banner) section.append(banner);

    if (!data.tree.length || !data.rooms.length) {
      section.append(note("生成浏览数据后，这里会自动画出完整的嵌套结构图。", "small muted"));
      return section;
    }

    const colCount = data.tree.length;
    const padOuter = 16;

    const HEADER_H = 56;
    const LEAF_H = 74;
    const CHILD_GAP = 22;
    const PAD_IN = 14;

    function measure(node) {
      const kids = orderedChildren(node);
      if (!kids.length) return {node, h: LEAF_H, kids: []};
      const measuredKids = kids.map(measure);
      const innerH = measuredKids.reduce((sum, k) => sum + k.h, 0) + Math.max(0, measuredKids.length - 1) * CHILD_GAP;
      return {node, h: HEADER_H + innerH + PAD_IN, kids: measuredKids};
    }

    const cols = data.tree.map(measure);
    const maxColH = Math.max(...cols.map(c => c.h), 240);

    // 预统计跨列主业务连线，多列或连线密集时改走顶部工作台桥接走廊，彻底避免线穿房间文字
    const rawCross = [];
    const colOfRoom = new Map();
    function indexCols(mNode, colIdx) {
      if (mNode.node.room_id) colOfRoom.set(mNode.node.room_id, colIdx);
      mNode.kids.forEach(k => indexCols(k, colIdx));
    }
    cols.forEach((c, idx) => indexCols(c, idx));
    const seenRawCross = new Set();
    data.rooms.forEach(from => {
      const cFrom = colOfRoom.get(from.id);
      if (cFrom === undefined) return;
      from.connections.forEach(edge => {
        if (edge.kind !== "call") return;
        const cTo = colOfRoom.get(edge.to);
        if (cTo === undefined || cFrom === cTo) return;
        const key = `${from.id}->${edge.to}`;
        if (seenRawCross.has(key)) return;
        seenRawCross.add(key);
        rawCross.push({from, edge, cFrom, cTo});
      });
    });

    const useTopBus = colCount >= 3 || rawCross.length > 4;
    const colGap = useTopBus ? 28 : (colCount <= 2 ? 96 : 64);
    const colW = colCount === 1 ? 680 : colCount === 2 ? 414 : 332;
    const totalW = padOuter * 2 + colCount * colW + Math.max(0, colCount - 1) * colGap;
    const topOffset = useTopBus ? 72 : 18;
    const totalH = topOffset + maxColH + 22;

    const svg = svgEl("svg", {class: "arch-svg", viewBox: `0 0 ${totalW} ${totalH}`, role: "img", "aria-label": "项目全景结构图"});
    addArrowDefs(svg);

    const boxRects = new Map();

    function drawTreeBox(parentEl, mNode, x, y, w, colIdx, depth) {
      const node = mNode.node;
      const room = node.room_id ? rooms.get(node.room_id) : null;
      const pal = PALETTES[colIdx % PALETTES.length];
      const isLeaf = mNode.kids.length === 0;
      const baseFill = depth === 0 ? pal.bg : (isLeaf ? pal.leafFill : "#ffffff");
      const baseStroke = depth === 0 ? pal.stroke : (isLeaf ? pal.accent : pal.innerStroke);
      const baseSw = depth === 0 || isLeaf ? 1.7 : 1.4;
      const styled = room ? traceBoxStyle(room.id, {fill: baseFill, stroke: baseStroke, sw: baseSw}, traceInfo)
        : {opts: {fill: baseFill, stroke: baseStroke, sw: baseSw}, badgeText: null, dimmed: false};

      const g = room ? clickableRoomGroup(room.id) : svgEl("g");
      if (styled.dimmed) g.setAttribute("opacity", "0.55");
      g.append(svgEl("rect", {
        x, y, width: w, height: mNode.h, rx: depth === 0 ? 12 : 8,
        fill: styled.opts.fill, stroke: styled.opts.stroke, "stroke-width": styled.opts.sw
      }));
      const titleText = room ? room.name : node.name;
      g.append(svgEl("text", {
        x: x + 14, y: y + 25, fill: "#1b2a3a",
        "font-size": depth === 0 ? 15.5 : 13.5, "font-weight": "700"
      }, titleText));
      const maxChars = Math.max(10, Math.floor((w - 28) / 12.2));
      if (room && room.summary) {
        g.append(svgEl("text", {
          x: x + 14, y: y + 45, fill: "#566678", "font-size": 11.5
        }, clipText(room.summary, maxChars)));
      }
      if (room) {
        drawTraceBadge(g, x + w - 10, y + 7, styled.badgeText, styled.badgeFill, styled.badgeColor);
        boxRects.set(room.id, {x, y, w, h: mNode.h, colIdx});
      }

      let curY = y + HEADER_H;
      mNode.kids.forEach((kid, idx) => {
        drawTreeBox(g, kid, x + PAD_IN, curY, w - PAD_IN * 2, colIdx, depth + 1);
        if (idx < mNode.kids.length - 1) {
          const midX = x + w / 2;
          const ay1 = curY + kid.h + 2;
          const ay2 = curY + kid.h + CHILD_GAP - 4;
          g.append(svgEl("path", {
            d: `M ${midX} ${ay1} L ${midX} ${ay2}`,
            stroke: pal.accent, "stroke-width": 1.6, fill: "none", "marker-end": pal.arrow
          }));
        }
        curY += kid.h + CHILD_GAP;
      });
      parentEl.append(g);
    }

    cols.forEach((col, colIdx) => {
      const x = padOuter + colIdx * (colW + colGap);
      drawTreeBox(svg, col, x, topOffset, colW, colIdx, 0);
    });

    if (useTopBus) {
      // 按工作台对聚合跨列调用，整齐画在顶部走廊（零遮挡、零穿盒）
      const pairMap = new Map();
      rawCross.forEach(({from, edge, cFrom, cTo}) => {
        const a = Math.min(cFrom, cTo);
        const b = Math.max(cFrom, cTo);
        const key = `${a}-${b}`;
        if (!pairMap.has(key)) pairMap.set(key, {a, b, forward: 0, backward: 0, items: []});
        const entry = pairMap.get(key);
        if (cFrom < cTo) entry.forward += 1;
        else entry.backward += 1;
        const target = rooms.get(edge.to);
        entry.items.push(`${from.name} → ${target ? target.name : edge.to}`);
      });
      const pairs = [...pairMap.values()].sort((p, q) => (p.b - p.a) - (q.b - q.a) || p.a - q.a);
      pairs.forEach((p, idx) => {
        const ax = padOuter + p.a * (colW + colGap) + colW / 2 + (p.b - p.a > 1 ? -46 : 42);
        const bx = padOuter + p.b * (colW + colGap) + colW / 2 + (p.b - p.a > 1 ? 46 : -42);
        const laneY = p.b - p.a > 1 ? 18 : (44 + (idx % 2) * 0);
        const g = svgEl("g");
        const tip = svgEl("title", {}, p.items.join("\n"));
        g.append(tip);
        const pathAttrs = {
          d: `M ${ax} ${topOffset} L ${ax} ${laneY} L ${bx} ${laneY} L ${bx} ${topOffset - 4}`,
          stroke: "#5c7087", "stroke-width": 1.7, "stroke-dasharray": "5 4",
          fill: "none"
        };
        if (p.forward > 0) pathAttrs["marker-end"] = "url(#arrow-slate)";
        g.append(svgEl("path", pathAttrs));
        const total = p.forward + p.backward;
        const dirText = p.forward > 0 && p.backward > 0 ? "双向协作" : (p.forward > 0 ? "向右调用" : "回查协作");
        const label = `${dirText} · ${total} 处`;
        const midX = Math.round((ax + bx) / 2);
        const pillW = Math.max(92, label.length * 10 + 18);
        g.append(svgEl("rect", {x: midX - pillW / 2, y: laneY - 11, width: pillW, height: 22, rx: 11, fill: "#ffffff", stroke: "#cfd8e3"}));
        g.append(svgEl("text", {
          x: midX, y: laneY + 4, "text-anchor": "middle", fill: "#435568", "font-size": 10.5, "font-weight": "600"
        }, label));
        svg.append(g);
      });
    } else {
      rawCross.forEach(({from, edge}, idx) => {
        const rFrom = boxRects.get(from.id);
        const rTo = boxRects.get(edge.to);
        if (!rFrom || !rTo) return;
        const goRight = rFrom.colIdx < rTo.colIdx;
        const sx = goRight ? rFrom.x + rFrom.w : rFrom.x;
        const tx = goRight ? rTo.x : rTo.x + rTo.w;
        const sy = rFrom.y + Math.min(34, rFrom.h / 2);
        const ty = rTo.y + Math.min(34, rTo.h / 2);
        const midX = Math.round((sx + tx) / 2) + ((idx % 2 === 0 ? -1 : 1) * Math.min(12, idx * 6));
        svg.append(svgEl("path", {
          d: `M ${sx} ${sy} L ${midX} ${sy} L ${midX} ${ty} L ${tx + (goRight ? -4 : 4)} ${ty}`,
          stroke: "#5c7087", "stroke-width": 1.7, "stroke-dasharray": "5 4",
          fill: "none", "marker-end": "url(#arrow-slate)"
        }));
        const ly = Math.round((sy + ty) / 2);
        const label = clipText(edge.what, 8);
        const pillW = Math.max(58, label.length * 11 + 14);
        svg.append(svgEl("rect", {x: midX - pillW / 2, y: ly - 11, width: pillW, height: 22, rx: 11, fill: "#ffffff", stroke: "#cfd8e3"}));
        svg.append(svgEl("text", {
          x: midX, y: ly + 4, "text-anchor": "middle", fill: "#435568", "font-size": 10.5, "font-weight": "600"
        }, label));
      });
    }

    const wrap = el("div", "diagram-wrap");
    wrap.append(svg);
    section.append(wrap);
    return section;
  }

  /* 单间房连接图：组合房画“室内流水线”，干活房画“左进右出主线”，日志等辅助边沉底 */
  function buildRoomDiagram(room, node) {
    const traceInfo = analyzeTrace();
    const children = orderedChildren(node).map(c => rooms.get(c.room_id)).filter(Boolean);
    const childIds = new Set(children.map(c => c.id));

    const businessIn = [];
    const auxIn = [];
    const seenBin = new Set();
    data.rooms.forEach(from => {
      if (childIds.has(from.id)) return;
      from.connections.forEach(edge => {
        if (edge.to !== room.id) return;
        if (edge.kind === "data") auxIn.push({room: from, edge});
        else if (!seenBin.has(from.id)) { seenBin.add(from.id); businessIn.push({room: from, edge}); }
      });
    });

    const businessOut = [];
    const auxOut = [];
    const seenBout = new Set();
    room.connections.forEach(edge => {
      const target = rooms.get(edge.to);
      if (!target) return;
      if (edge.kind === "data") auxOut.push({room: target, edge});
      else if (!childIds.has(edge.to) && !seenBout.has(edge.to)) {
        seenBout.add(edge.to);
        businessOut.push({room: target, edge});
      }
    });

    const isComposite = children.length > 0;
    const section = el("section", "diagram-card");
    const head = el("div", "diagram-head");
    head.append(el("h2", "", isComposite ? "室内流水线与进出连接" : "业务流向与协作关系"));
    head.append(el("span", "small muted", "只画主业务流，点击图中房间可跳转"));
    section.append(head);

    const toolbar = buildTraceToolbar();
    if (toolbar) section.append(toolbar);
    const banner = buildTraceBanner(traceInfo);
    if (banner) section.append(banner);

    const pal = paletteForRoom(room);
    const rowH = 56;
    const rowGap = 12;
    const leftCount = Math.max(1, businessIn.length);
    const rightCount = Math.max(1, businessOut.length);
    const sideH = Math.max(leftCount, rightCount) * rowH + Math.max(0, Math.max(leftCount, rightCount) - 1) * rowGap;

    const boxW = isComposite ? Math.max(360, children.length * 170 + Math.max(0, children.length - 1) * 32 + 36) : 300;
    const leftW = 176;
    const rightW = 176;
    const gapX = 54;
    const totalW = Math.max(860, leftW + gapX + boxW + gapX + rightW + 32);
    const leftX = 16;
    const centerX = Math.round((totalW - boxW) / 2);
    const rightX = totalW - rightW - 16;

    const centerH = isComposite ? 154 : 106;
    const totalH = Math.max(204, Math.max(centerH, sideH) + 64);

    const svg = svgEl("svg", {class: "arch-svg", viewBox: `0 0 ${totalW} ${totalH}`, role: "img", "aria-label": `${room.name} 连接图`});
    addArrowDefs(svg);

    svg.append(svgEl("text", {x: leftX + leftW / 2, y: 20, "text-anchor": "middle", fill: "#657282", "font-size": 12, "font-weight": "600"}, "进门来源"));
    svg.append(svgEl("text", {x: centerX + boxW / 2, y: 20, "text-anchor": "middle", fill: pal.accent, "font-size": 12, "font-weight": "700"}, isComposite ? "当前房间（室内流水线）" : "当前干活房间"));
    svg.append(svgEl("text", {x: rightX + rightW / 2, y: 20, "text-anchor": "middle", fill: "#657282", "font-size": 12, "font-weight": "600"}, businessOut.length ? "继续交给谁" : "出门结果"));

    const centerY = Math.round((totalH - centerH) / 2) + 12;
    const centerMidY = centerY + centerH / 2;

    const curStyled = traceBoxStyle(room.id, {fill: pal.bg, stroke: pal.accent, sw: 2}, traceInfo);
    const centerG = svgEl("g");
    if (curStyled.dimmed) centerG.setAttribute("opacity", "0.6");
    centerG.append(svgEl("rect", {
      x: centerX, y: centerY, width: boxW, height: centerH, rx: 12,
      fill: curStyled.opts.fill, stroke: curStyled.opts.stroke, "stroke-width": curStyled.opts.sw
    }));
    centerG.append(svgEl("text", {x: centerX + 16, y: centerY + 28, fill: "#1b2a3a", "font-size": 15, "font-weight": "700"}, room.name));
    centerG.append(svgEl("text", {x: centerX + 16, y: centerY + 48, fill: "#526273", "font-size": 12}, clipText(room.summary, isComposite ? 28 : 20)));
    drawTraceBadge(centerG, centerX + boxW - 12, centerY + 10, curStyled.badgeText, curStyled.badgeFill, curStyled.badgeColor);

    if (isComposite) {
      const innerPad = 18;
      const arrowSpan = 32;
      const childW = Math.floor((boxW - innerPad * 2 - arrowSpan * (children.length - 1)) / children.length);
      const childY = centerY + 64;
      const childH = 74;
      children.forEach((child, idx) => {
        const cx = centerX + innerPad + idx * (childW + arrowSpan);
        const childStyled = traceBoxStyle(child.id, {fill: "#ffffff", stroke: pal.accent, sw: 1.5}, traceInfo);
        const cg = clickableRoomGroup(child.id);
        if (childStyled.dimmed) cg.setAttribute("opacity", "0.55");
        cg.append(svgEl("rect", {x: cx, y: childY, width: childW, height: childH, rx: 8, fill: childStyled.opts.fill, stroke: childStyled.opts.stroke, "stroke-width": childStyled.opts.sw}));
        const stepPrefix = children.length > 1 ? `${idx + 1}. ` : "";
        cg.append(svgEl("text", {x: cx + 10, y: childY + 24, fill: "#1b2a3a", "font-size": 13, "font-weight": "700"}, stepPrefix + child.name));
        cg.append(svgEl("text", {x: cx + 10, y: childY + 46, fill: "#58687a", "font-size": 11}, clipText(child.summary, Math.max(10, Math.floor((childW - 20) / 11.5)))));
        drawTraceBadge(cg, cx + childW - 6, childY + 48, childStyled.badgeText, childStyled.badgeFill, childStyled.badgeColor);
        centerG.append(cg);
        if (idx < children.length - 1) {
          const ax1 = cx + childW + 2, ax2 = cx + childW + arrowSpan - 4, ay = childY + childH / 2;
          centerG.append(svgEl("path", {d: `M ${ax1} ${ay} L ${ax2} ${ay}`, stroke: pal.accent, "stroke-width": 1.8, fill: "none", "marker-end": pal.arrow}));
        }
      });
    } else if (traceInfo && traceInfo.rootFailRoom === room.id) {
      centerG.append(svgEl("text", {x: centerX + 16, y: centerY + 80, fill: "#c0392b", "font-size": 12, "font-weight": "600"}, clipText("原因：" + traceInfo.rootFailMsg, 26)));
    } else {
      centerG.append(svgEl("text", {x: centerX + 16, y: centerY + 80, fill: "#657282", "font-size": 11.5}, clipText("输入：" + (room.inputs[0] || "—"), 24)));
    }
    svg.append(centerG);

    const leftBlockH = businessIn.length ? businessIn.length * rowH + (businessIn.length - 1) * rowGap : rowH;
    const leftStartY = Math.round((totalH - leftBlockH) / 2) + 12;
    if (!businessIn.length) {
      svg.append(svgEl("rect", {x: leftX, y: leftStartY, width: leftW, height: rowH, rx: 8, fill: "#f8fafc", stroke: "#cfd8e3", "stroke-dasharray": "4 3"}));
      svg.append(svgEl("text", {x: leftX + leftW / 2, y: leftStartY + 24, "text-anchor": "middle", fill: "#364658", "font-size": 13, "font-weight": "600"}, "外部入口"));
      svg.append(svgEl("text", {x: leftX + leftW / 2, y: leftStartY + 42, "text-anchor": "middle", fill: "#657282", "font-size": 11}, clipText(room.inputs[0] || "直接传入请求", 13)));
      svg.append(svgEl("path", {d: `M ${leftX + leftW} ${leftStartY + rowH / 2} C ${leftX + leftW + 28} ${leftStartY + rowH / 2}, ${centerX - 28} ${centerMidY}, ${centerX - 4} ${centerMidY}`,
        stroke: pal.accent, "stroke-width": 1.8, fill: "none", "marker-end": pal.arrow}));
    } else {
      businessIn.forEach((item, idx) => {
        const y = leftStartY + idx * (rowH + rowGap);
        const st = traceBoxStyle(item.room.id, {fill: "#ffffff", stroke: "#b7c7d9", sw: 1.4}, traceInfo);
        const g = clickableRoomGroup(item.room.id);
        if (st.dimmed) g.setAttribute("opacity", "0.55");
        g.append(svgEl("rect", {x: leftX, y, width: leftW, height: rowH, rx: 8, fill: st.opts.fill, stroke: st.opts.stroke, "stroke-width": st.opts.sw}));
        g.append(svgEl("text", {x: leftX + leftW / 2, y: y + 24, "text-anchor": "middle", fill: "#1f2d3b", "font-size": 13, "font-weight": "600"}, item.room.name));
        g.append(svgEl("text", {x: leftX + leftW / 2, y: y + 42, "text-anchor": "middle", fill: "#657282", "font-size": 11}, clipText(item.edge.when || "调用本房", 13)));
        svg.append(g);
        const yMid = y + rowH / 2;
        svg.append(svgEl("path", {d: `M ${leftX + leftW} ${yMid} C ${leftX + leftW + 28} ${yMid}, ${centerX - 28} ${centerMidY}, ${centerX - 4} ${centerMidY}`,
          stroke: pal.accent, "stroke-width": 1.8, fill: "none", "marker-end": pal.arrow}));
      });
    }

    const rightBlockH = businessOut.length ? businessOut.length * rowH + (businessOut.length - 1) * rowGap : rowH;
    const rightStartY = Math.round((totalH - rightBlockH) / 2) + 12;
    if (!businessOut.length) {
      svg.append(svgEl("rect", {x: rightX, y: rightStartY, width: rightW, height: rowH, rx: 8, fill: "#f8fafc", stroke: "#cfd8e3", "stroke-dasharray": "4 3"}));
      svg.append(svgEl("text", {x: rightX + rightW / 2, y: rightStartY + 24, "text-anchor": "middle", fill: "#364658", "font-size": 13, "font-weight": "600"}, "交回处理结果"));
      svg.append(svgEl("text", {x: rightX + rightW / 2, y: rightStartY + 42, "text-anchor": "middle", fill: "#657282", "font-size": 11}, clipText(room.outputs[0] || "完成返回", 13)));
      svg.append(svgEl("path", {d: `M ${centerX + boxW} ${centerMidY} C ${centerX + boxW + 28} ${centerMidY}, ${rightX - 28} ${rightStartY + rowH / 2}, ${rightX - 4} ${rightStartY + rowH / 2}`,
        stroke: "#8e9eb0", "stroke-width": 1.6, fill: "none", "marker-end": "url(#arrow-slate)"}));
    } else {
      businessOut.forEach((item, idx) => {
        const y = rightStartY + idx * (rowH + rowGap);
        const st = traceBoxStyle(item.room.id, {fill: "#ffffff", stroke: "#b7c7d9", sw: 1.4}, traceInfo);
        const g = clickableRoomGroup(item.room.id);
        if (st.dimmed) g.setAttribute("opacity", "0.55");
        g.append(svgEl("rect", {x: rightX, y, width: rightW, height: rowH, rx: 8, fill: st.opts.fill, stroke: st.opts.stroke, "stroke-width": st.opts.sw}));
        g.append(svgEl("text", {x: rightX + rightW / 2, y: y + 24, "text-anchor": "middle", fill: "#1f2d3b", "font-size": 13, "font-weight": "600"}, item.room.name));
        g.append(svgEl("text", {x: rightX + rightW / 2, y: y + 42, "text-anchor": "middle", fill: "#657282", "font-size": 11}, clipText(item.edge.what || "交给它处理", 13)));
        svg.append(g);
        const yMid = y + rowH / 2;
        svg.append(svgEl("path", {d: `M ${centerX + boxW} ${centerMidY} C ${centerX + boxW + 28} ${centerMidY}, ${rightX - 28} ${yMid}, ${rightX - 4} ${yMid}`,
          stroke: pal.accent, "stroke-width": 1.8, fill: "none", "marker-end": pal.arrow}));
      });
    }

    const wrap = el("div", "diagram-wrap");
    wrap.append(svg);
    section.append(wrap);

    if (auxOut.length || auxIn.length) {
      const aux = el("div", "aux-bar");
      aux.append(el("span", "", "辅助通道（日志与共用规则）："));
      auxOut.forEach(({room: target, edge}) => {
        aux.append(link(`→ ${target.name}（${clipText(edge.what, 16)}）`, routeRoom(target.id), "aux-pill"));
      });
      auxIn.forEach(({room: from, edge}) => {
        aux.append(link(`← ${from.name}（${clipText(edge.what, 16)}）`, routeRoom(from.id), "aux-pill"));
      });
      section.append(aux);
    }
    return section;
  }

  function renderTree(selectedPath = null) {
    const traceInfo = analyzeTrace();
    const container = $("tree");
    container.replaceChildren();
    if (!data.tree.length) {
      container.append(note("生成浏览数据后，这里会显示项目的房间树。", "muted small"));
      return;
    }
    function branch(list) {
      const ul = el("ul", "tree-list");
      list.forEach(node => {
        const li = el("li");
        const row = el("div", "tree-row");
        const children = node.children || [];
        if (children.length) {
          const toggle = el("button", "tree-toggle", expanded.has(node.path) ? "▾" : "▸");
          toggle.type = "button";
          toggle.setAttribute("aria-label", `${expanded.has(node.path) ? "收合" : "展开"}${node.name}`);
          toggle.setAttribute("aria-expanded", String(expanded.has(node.path)));
          toggle.addEventListener("click", () => {
            expanded.has(node.path) ? expanded.delete(node.path) : expanded.add(node.path);
            renderTree(selectedPath);
            const replacement = Array.from(container.querySelectorAll("button[data-path]")).find(button => button.dataset.path === node.path);
            if (replacement) replacement.focus();
          });
          toggle.dataset.path = node.path;
          row.append(toggle);
        } else row.append(el("span", "tree-spacer"));
        const room = rooms.get(node.room_id);
        const anchor = link("", room ? routeRoom(room.id) : routeDirectory(node.path), "tree-link");
        if (traceInfo && room && traceInfo.statusMap.has(room.id)) {
          const kind = traceInfo.statusMap.get(room.id).kind;
          const dotClass = kind === "fail" ? "tree-dot-fail" : kind === "prop" ? "tree-dot-prop" : "tree-dot-ok";
          anchor.append(el("span", "tree-dot " + dotClass));
        }
        anchor.append(el("span", "", node.name));
        if (selectedPath === node.path) anchor.setAttribute("aria-current", "page");
        row.append(anchor);
        li.append(row);
        if (children.length && expanded.has(node.path)) li.append(branch(children));
        ul.append(li);
      });
      return ul;
    }
    container.append(branch(data.tree));
  }

  function renderSnapshot() {
    const snapshot = $("snapshot");
    const counts = data.stats || {};
    snapshot.append(note(`共 ${data.tree.length} 大模块 / ${data.rooms.length} 间房 / ${counts.files || 0} 个文件`, "small"));
    if (data.generated_at) snapshot.append(note(`快照时间：${data.generated_at}`, "small"));
  }

  function breadcrumbs(node) {
    const nav = el("nav", "breadcrumb");
    nav.setAttribute("aria-label", "当前位置");
    nav.append(link("首页", "#home"));
    ancestors(node).forEach((ancestor, index, list) => {
      nav.append(el("span", "", "/"));
      const room = rooms.get(ancestor.room_id);
      nav.append(index === list.length - 1 ? el("span", "", ancestor.name)
        : link(ancestor.name, room ? routeRoom(room.id) : routeDirectory(ancestor.path)));
    });
    return nav;
  }

  function nodeCard(node) {
    const room = rooms.get(node.room_id);
    const card = el("article", "card");
    card.append(link(room ? room.name : node.name, room ? routeRoom(room.id) : routeDirectory(node.path), "card-title"));
    if (room) {
      card.append(badge(room.status));
      card.append(note(room.summary, "small"));
    } else {
      const count = allRooms(node).length;
      card.append(note(`${count} 间房 · ${(node.children || []).length} 个子目录`, "small muted"));
    }
    const children = node.children || [];
    if (children.length) card.append(note(`里面还有：${children.map(child => child.name).join("、")}`, "small muted"));
    card.append(note(node.path, "path"));
    return card;
  }

  function showHome() {
    const content = $("content");
    content.replaceChildren();
    content.append(el("p", "eyebrow", config.eyebrow || data.tree.map(n => n.name).join(" → ") || "全景导览"));
    content.append(el("h1", "", config.title || data.project_name || "看看项目里面是怎么工作的"));
    content.append(note(config.intro || "点击全景图里的任意房间往里走，也可以点击上方轨迹按钮，直接看一次运行经过了哪些房间。", "summary"));
    if (data.pending) {
      content.append(note("请先运行 python tools/build_viewer_data.py，再刷新页面即可看到完整结构图。", "warning"));
    }

    const journey = Array.isArray(config.journey) ? config.journey.filter(item => item && rooms.has(item.room_id)) : [];
    if (journey.length) {
      const stripSection = el("section", "card");
      stripSection.append(el("h2", "", "一次运行怎么走完（按顺序点着看）"));
      const strip = el("div", "journey-strip");
      journey.forEach(item => {
        const a = link("", routeRoom(item.room_id), "journey-step" + (item.tone === "secondary" ? " is-secondary" : ""));
        a.append(el("span", "journey-num", item.step || ""), el("span", "journey-title", item.title || rooms.get(item.room_id).name), el("span", "journey-desc", item.desc || ""));
        strip.append(a);
      });
      stripSection.append(strip);
      content.append(stripSection);
    }

    content.append(buildOverviewDiagram());

    content.append(el("h2", "", "按模块浏览"));
    const grid = el("div", "grid root-grid");
    data.tree.forEach(node => {
      const card = nodeCard(node);
      if ((node.children || []).length) {
        const list = el("ul", "compact-list root-children");
        node.children.forEach(child => {
          const room = rooms.get(child.room_id);
          list.append(append(el("li"), link(child.name, room ? routeRoom(room.id) : routeDirectory(child.path))));
        });
        card.append(list);
      }
      grid.append(card);
    });
    if (!data.tree.length) grid.append(note("生成浏览数据后，可以从这里进入各个模块。", "muted"));
    content.append(grid);

    const rootNotes = data.rootNotes || [];
    if (rootNotes.length) {
      const evidence = el("section", "root-notes");
      evidence.append(el("h2", "", "为什么分成这些房间"));
      rootNotes.forEach(file => {
        const entry = el("article", "card");
        const href = safeFileLink(file.path);
        entry.append(href ? link(file.name + " · 打开原文档", href) : note(file.name));
        const details = el("details", "division-view");
        details.append(el("summary", "", "展开阅读完整拆分说明"));
        details.append(renderMarkdown(file.text));
        entry.append(details);
        evidence.append(entry);
      });
      content.append(evidence);
    }

    if ((data.warnings || []).length) {
      const details = el("details");
      details.append(el("summary", "", `生成提示（${data.warnings.length}）`));
      const list = el("ul", "compact-list");
      data.warnings.forEach(warning => list.append(el("li", "", warning)));
      details.append(list);
      content.append(details);
    }
  }

  function showDirectory(node) {
    const content = $("content");
    content.replaceChildren(breadcrumbs(node));
    content.append(el("h1", "", node.name), note(node.path, "path"));
    content.append(note(`这个目录里有 ${allRooms(node).length} 间房，点下面任意一张卡片继续往里看。`, "muted"));
    const grid = el("div", "grid");
    (node.children || []).forEach(child => grid.append(nodeCard(child)));
    if (!(node.children || []).length) grid.append(note("这个目录下暂时没有子房间。"));
    content.append(grid);
  }

  function listSection(title, values, isOut = false) {
    const box = el("section", "io-box" + (isOut ? " is-out" : ""));
    box.append(el("h3", "", title));
    if (!values.length) box.append(note("无", "small muted"));
    else {
      const list = el("ul", "io-list");
      values.forEach(value => list.append(el("li", "", value)));
      box.append(list);
    }
    return box;
  }

  function edgeView(from, edge, incoming) {
    const row = el("article", "edge");
    const top = el("div", "edge-top");
    const left = el("div", "edge-head-left");
    const kind = edge.kind === "call" ? "调用" : edge.kind === "data" ? "传递内容" : "关联";
    left.append(roomLink(incoming ? from.id : edge.to, "edge-room"), el("span", "badge", kind));
    top.append(left);
    if (edge.when) top.append(el("span", "edge-when", edge.when));
    row.append(top, el("p", "edge-what", edge.what));
    return row;
  }

  function recordedValue(value) {
    if (Array.isArray(value)) {
      const list = el("ul", "compact-list");
      value.forEach(item => list.append(append(el("li"), recordedValue(item))));
      if (!value.length) list.append(el("li", "muted", "[]"));
      return list;
    }
    if (value !== null && typeof value === "object") {
      const list = el("dl", "recorded-fields");
      Object.entries(value).forEach(([key, item]) => list.append(el("dt", "", key), append(el("dd"), recordedValue(item))));
      if (!Object.keys(value).length) list.append(el("dd", "muted", "{}"));
      return list;
    }
    return el("span", "recorded-text", typeof value === "string" ? value : JSON.stringify(value));
  }

  function sourcesView(room) {
    if (!room.sources || !room.sources.length) return null;
    const section = el("details");
    section.append(el("summary", "", `代码来源记录（${room.sources.length} 条）`));
    room.sources.forEach(source => section.append(recordedValue(source)));
    return section;
  }

  function divisionView(room) {
    const section = el("details", "division-view");
    section.append(el("summary", "", "为什么单独拆出这间房"));
    if (room.division && Object.keys(room.division).length) {
      section.append(recordedValue(room.division));
    } else {
      const docs = readableFiles((room.files && room.files.docs) || [], "docs")
        .filter(file => file.text.trim() && /\.md$/i.test(file.name));
      section.append(note(docs.length ? "拆分原因直接写在房间说明里：" : "暂无说明文件。", "small muted"));
      docs.forEach(file => {
        section.append(note(`说明：${file.path}`, "path"), renderMarkdown(file.text));
      });
    }
    return section;
  }

  function safeFileLink(path) {
    if (typeof path !== "string" || /[\\:]/.test(path) || path.startsWith("/")) return null;
    const pieces = path.split("/");
    if (pieces.some(piece => piece === ".." || piece === "." || piece === "")) return null;
    return "./" + pieces.map(encodeURIComponent).join("/");
  }

  function markdownInline(parent, text, strongAllowed = true) {
    const pattern = strongAllowed ? /(`+)([\s\S]*?)\1|\*\*(.+?)\*\*|__(.+?)__/g : /(`+)([\s\S]*?)\1/g;
    let offset = 0;
    for (const match of text.matchAll(pattern)) {
      if (match.index > offset) parent.append(el("span", "", text.slice(offset, match.index)));
      if (match[1]) parent.append(el("code", "", match[2]));
      else {
        const strong = el("strong");
        markdownInline(strong, match[3] ?? match[4], false);
        parent.append(strong);
      }
      offset = match.index + match[0].length;
    }
    if (offset < text.length) parent.append(el("span", "", text.slice(offset)));
  }

  function renderMarkdown(text) {
    const article = el("article", "docs-reader");
    const lines = String(text).replace(/\r\n?/g, "\n").split("\n");
    const heading = line => line.match(/^ {0,3}(#{1,6})(?:[ \t]+|$)(.*)$/);
    const fence = line => line.match(/^ {0,3}(`{3,}|~{3,})(.*)$/);
    const item = line => line.match(/^([ \t]*)([-+*]|\d+[.)])[ \t]+(.*)$/);
    let index = 0;
    while (index < lines.length) {
      const line = lines[index];
      if (!line.trim()) { index++; continue; }
      const fenced = fence(line);
      if (fenced) {
        const body = [];
        index++;
        while (index < lines.length) {
          const closing = lines[index].match(/^ {0,3}(`+|~+)[ \t]*$/);
          if (closing && closing[1][0] === fenced[1][0] && closing[1].length >= fenced[1].length) {
            index++;
            break;
          }
          body.push(lines[index++]);
        }
        article.append(append(el("pre", "docs-code"), el("code", "", body.join("\n"))));
        continue;
      }
      const title = heading(line);
      if (title) {
        const node = el("h" + Math.min(title[1].length + 1, 6));
        markdownInline(node, title[2].replace(/[ \t]+#+[ \t]*$/, ""));
        article.append(node);
        index++;
        continue;
      }
      if (item(line)) {
        const stack = [];
        while (index < lines.length) {
          const match = item(lines[index]);
          if (!match) break;
          const indent = match[1].replace(/\t/g, "    ").length;
          const kind = /^\d/.test(match[2]) ? "ol" : "ul";
          while (stack.length && (indent < stack[stack.length - 1].indent ||
            (indent === stack[stack.length - 1].indent && kind !== stack[stack.length - 1].kind))) stack.pop();
          let current = stack[stack.length - 1];
          if (!current || indent > current.indent) {
            const list = el(kind);
            if (kind === "ol") {
              const start = Number.parseInt(match[2], 10);
              if (Number.isSafeInteger(start) && start > 0) list.start = start;
            }
            (current ? current.last : article).append(list);
            current = {indent, kind, list, last: null};
            stack.push(current);
          }
          const entry = el("li");
          markdownInline(entry, match[3]);
          current.list.append(entry);
          current.last = entry;
          index++;
        }
        continue;
      }
      const paragraph = [line];
      index++;
      while (index < lines.length && lines[index].trim() &&
        !heading(lines[index]) && !fence(lines[index]) && !item(lines[index])) paragraph.push(lines[index++]);
      const node = el("p");
      markdownInline(node, paragraph.join("\n"));
      article.append(node);
    }
    if (!article.childNodes.length) article.append(note("说明文件暂无正文。", "muted"));
    return article;
  }

  function readableFiles(files, kind) {
    const codeExts = /\.(py|js|mjs|ts|tsx|jsx|go|rs|java|c|cpp|h|html|css)$/i;
    const priority = file => {
      const name = file.name.split("/").pop();
      const preferred = (kind === "docs" && (name === "room.md" || name === "房间说明.md"))
        || (kind === "code" && /^(impl|实际)\./.test(name))
        || (kind === "connections" && /^(entry|入口)\./.test(name));
      const readable = kind === "docs" ? name.endsWith(".md") : codeExts.test(name);
      return [!file.text.trim(), name === "__init__.py", !preferred, !readable].map(Number);
    };
    return [...files].sort((a, b) => {
      const left = priority(a), right = priority(b);
      for (let i = 0; i < left.length; i++) if (left[i] !== right[i]) return left[i] - right[i];
      return a.name.localeCompare(b.name);
    });
  }

  function filesView(room, kind, collapsed = false) {
    const files = readableFiles((room.files && room.files[kind]) || [], kind);
    const container = el(collapsed ? "details" : "section", "file-view");
    const isDocs = kind === "docs";
    container.append(el(collapsed ? "summary" : "h3", "", `${TABS[kind]}文件（${files.length}）`));
    if (!files.length) {
      container.append(note("这个房间里暂时没有相关文件。", "muted"));
      return container;
    }
    const tools = el("div", "file-tools");
    const label = el("label", "", "文件 ");
    const select = el("select", "file-picker");
    select.setAttribute("aria-label", `选择${TABS[kind]}文件`);
    files.forEach((file, index) => {
      const option = el("option", "", file.name + (file.text.trim() ? "" : "（空文件）"));
      option.value = String(index);
      if (index === 0) option.selected = true;
      select.append(option);
    });
    label.append(select);
    tools.append(label);
    const localLink = link("打开原文件", "#", "");
    localLink.target = "_blank";
    localLink.rel = "noopener noreferrer";
    const copy = el("button", "text-button", "复制全文");
    copy.type = "button";
    const sourceTools = isDocs ? el("div", "file-tools") : tools;
    sourceTools.append(localLink, copy);
    const sourceDetails = isDocs ? el("details", "docs-source") : null;
    const reader = isDocs ? el("div", "docs-content") : null;
    if (sourceDetails) sourceDetails.append(el("summary", "", "查看 Markdown 原文"));
    const path = note("", "path");
    const copyStatus = el("span", "small muted");
    copyStatus.setAttribute("role", "status");
    const emptyStatus = note("当前选中的是空文件，可以从上方列表切到其他文件。", "small muted");
    const pre = el("pre", kind === "docs" ? "document" : "");
    const code = el("code");
    pre.append(code);
    function update() {
      const file = files[Number(select.value) || 0];
      path.textContent = file.path;
      code.textContent = file.text;
      emptyStatus.hidden = !!file.text.trim();
      if (reader) {
        reader.replaceChildren(renderMarkdown(file.text));
        sourceDetails.open = false;
      }
      const href = safeFileLink(file.path);
      localLink.hidden = !href;
      if (href) localLink.href = href;
      copyStatus.textContent = "";
    }
    select.addEventListener("change", update);
    copy.addEventListener("click", async () => {
      try {
        if (!navigator.clipboard || !navigator.clipboard.writeText) throw new Error("不可用");
        await navigator.clipboard.writeText(files[Number(select.value) || 0].text);
        copyStatus.textContent = "已复制";
      } catch (_) { copyStatus.textContent = "当前环境限制了直接复制，请选中下方原文手动复制。"; }
    });
    if (isDocs) {
      sourceDetails.append(sourceTools, path, copyStatus, emptyStatus, pre);
      container.append(tools, reader, sourceDetails);
    } else container.append(tools, path, copyStatus, emptyStatus, pre);
    update();
    return container;
  }

  function connectionPanel(room, panel) {
    const io = el("div", "io-flow");
    io.append(
      listSection("送进来什么（输入）", room.inputs, false),
      el("div", "io-arrow", "➜"),
      listSection("交出去什么（输出）", room.outputs, true)
    );
    panel.append(io);

    const mainOut = room.connections.filter(e => e.kind !== "data");
    const auxOut = room.connections.filter(e => e.kind === "data");
    const allIn = [];
    data.rooms.forEach(from => from.connections.forEach(edge => { if (edge.to === room.id) allIn.push({from, edge}); }));
    const mainIn = allIn.filter(({edge}) => edge.kind !== "data");
    const auxIn = allIn.filter(({edge}) => edge.kind === "data");

    const flow = el("div", "conn-flow");
    const incoming = el("section", "conn-col" + (!mainIn.length ? " is-empty" : ""));
    incoming.append(el("h3", "", `谁会调用这里（${mainIn.length}）`));
    if (mainIn.length) {
      incoming.append(note("上游房间把活派到这里：", "small muted"));
      mainIn.forEach(({from, edge}) => incoming.append(edgeView(from, edge, true)));
    } else {
      incoming.append(el("p", "conn-empty-note", "顶层入口：直接接收外部传入的请求"));
    }

    const outgoing = el("section", "conn-col" + (!mainOut.length ? " is-empty" : ""));
    outgoing.append(el("h3", "", `它会调用谁（${mainOut.length}）`));
    if (mainOut.length) {
      outgoing.append(note("办到哪一步时，会把活继续转交给下面这些房间：", "small muted"));
      mainOut.forEach(edge => outgoing.append(edgeView(room, edge, false)));
    } else {
      outgoing.append(el("p", "conn-empty-note", "独立完成手头工作，不再往下游派活，结果直接交回给调用方"));
    }

    flow.append(incoming, el("div", "io-arrow", "➜"), outgoing);
    panel.append(flow);

    if (auxOut.length || auxIn.length) {
      const auxDetails = el("details", "aux-section");
      auxDetails.open = true;
      auxDetails.append(el("summary", "", `辅助通道：记录与共用规则（${auxOut.length + auxIn.length}）`));
      const auxGrid = el("div", "aux-grid");
      auxOut.forEach(edge => auxGrid.append(edgeView(room, edge, false)));
      auxIn.forEach(({from, edge}) => auxGrid.append(edgeView(from, edge, true)));
      auxDetails.append(auxGrid);
      panel.append(auxDetails);
    }

    const src = sourcesView(room);
    if (src) panel.append(src);
    panel.append(filesView(room, "connections", true));
  }

  function showRoom(room, tab) {
    const content = $("content");
    const node = roomNodes.get(room.id);
    content.replaceChildren(breadcrumbs(node));
    const heading = el("div", "title-row");
    heading.append(el("h1", "", room.name), badge(room.status));
    content.append(heading, note(room.summary, "summary"), note(room.path, "path"));
    content.append(buildRoomDiagram(room, node));
    const children = node?.children || [];
    if (room.parent_room_id || children.length) {
      const relation = el("div", "card");
      if (room.parent_room_id) append(relation, note("所属上级房间", "small muted"), roomLink(room.parent_room_id));
      if (children.length) {
        relation.append(el("h3", "", "继续往里走"));
        const links = el("div", "grid");
        children.forEach(child => links.append(nodeCard(child)));
        relation.append(links);
      }
      content.append(relation);
    }
    content.append(divisionView(room));
    const tabs = el("div", "tabs");
    tabs.setAttribute("role", "tablist");
    tabs.setAttribute("aria-label", "房间内容");
    Object.entries(TABS).forEach(([key, title]) => {
      const button = el("button", "tab", title);
      button.type = "button";
      button.id = "tab-" + key;
      button.setAttribute("role", "tab");
      button.setAttribute("aria-selected", String(key === tab));
      button.setAttribute("aria-controls", "room-panel");
      button.tabIndex = key === tab ? 0 : -1;
      button.addEventListener("click", () => { window.location.hash = routeRoom(room.id, key); });
      button.addEventListener("keydown", event => {
        const keys = Object.keys(TABS);
        const index = keys.indexOf(key);
        let target;
        if (event.key === "ArrowRight") target = keys[(index + 1) % keys.length];
        if (event.key === "ArrowLeft") target = keys[(index + keys.length - 1) % keys.length];
        if (event.key === "Home") target = keys[0];
        if (event.key === "End") target = keys[keys.length - 1];
        if (target) {
          event.preventDefault();
          window.location.hash = routeRoom(room.id, target);
          window.setTimeout(() => $("tab-" + target)?.focus(), 0);
        }
      });
      tabs.append(button);
    });
    const panel = el("section", "tab-panel");
    panel.id = "room-panel";
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", "tab-" + tab);
    panel.tabIndex = 0;
    if (tab === "connections") connectionPanel(room, panel);
    else {
      panel.append(filesView(room, tab));
      if (tab === "code") {
        const src = sourcesView(room);
        if (src) panel.append(src);
      }
    }
    content.append(tabs, panel);
    const related = traceRecords.filter(event => event.roomId === room.id);
    if (related.length) content.append(note(`当前点亮的轨迹中有 ${related.length} 条记录经过了这个房间，可点击右上角“回放运行轨迹”查看每步输入输出。`, "small muted"));
  }

  function render() {
    const params = new URLSearchParams(window.location.hash.slice(1));
    const roomId = params.get("room");
    const directory = params.get("dir");
    selectedRoomId = roomId;
    let selectedPath = null;
    const siteTitle = config.title || data.project_name || "项目结构全景";
    if (roomId && rooms.has(roomId)) {
      const room = rooms.get(roomId);
      const node = roomNodes.get(roomId);
      selectedPath = node?.path;
      expandAncestors(node);
      showRoom(room, own(TABS, params.get("tab")) ? params.get("tab") : "docs");
      document.title = `${room.name} · ${siteTitle}`;
    } else if (directory && nodes.has(directory)) {
      const node = nodes.get(directory);
      selectedPath = node.path;
      expandAncestors(node);
      expanded.add(node.path);
      showDirectory(node);
      document.title = `${node.name} · ${siteTitle}`;
    } else {
      if (window.location.hash === "#home" || !window.location.hash) {
        expanded.clear();
        data.tree.forEach(node => expanded.add(node.path));
      }
      showHome();
      if (roomId || directory) $("content").prepend(note("没找到这个入口，可以从全景图或左侧目录重新进入。", "warning"));
      document.title = siteTitle;
    }
    renderTree(selectedPath);
  }

  function toggleTrace(open) {
    $("trace-panel").hidden = !open;
    $("trace-toggle").setAttribute("aria-expanded", String(open));
  }
  function stringify(value) {
    return typeof value === "string" ? value : JSON.stringify(value, null, 2);
  }
  function traceField(parent, key, value, collapsed = false) {
    const section = el(collapsed ? "details" : "section");
    section.append(el(collapsed ? "summary" : "h4", "", key));
    section.append(el("pre", "document", stringify(value)));
    parent.append(section);
  }
  function renderTracePage(container) {
    container.replaceChildren();
    const pages = Math.max(1, Math.ceil(traceRecords.length / TRACE_PAGE_SIZE));
    const start = tracePage * TRACE_PAGE_SIZE;
    const controls = el("div", "file-tools");
    const previous = el("button", "secondary", "上一页");
    previous.type = "button";
    previous.disabled = tracePage === 0;
    previous.addEventListener("click", () => { tracePage--; renderTracePage(container); });
    const next = el("button", "secondary", "下一页");
    next.type = "button";
    next.disabled = tracePage + 1 >= pages;
    next.addEventListener("click", () => { tracePage++; renderTracePage(container); });
    controls.append(previous, el("span", "muted small", `第 ${tracePage + 1} / ${pages} 页 · 共 ${traceRecords.length} 条步骤`), next);
    container.append(controls);
    traceRecords.slice(start, start + TRACE_PAGE_SIZE).forEach((event, offset) => {
      const details = el("details", "trace-event");
      const summary = el("summary");
      const label = event.roomName || rooms.get(event.roomId)?.name || "通用事件";
      summary.append(el("span", "", `${start + offset + 1}. ${label} `),
        el("span", "badge " + (event.state === "失败" ? "badge-failure" : ""), event.state));
      if (event.elapsed !== null) summary.append(el("span", "small muted", ` · ${event.elapsed} ms`));
      details.append(summary);
      if (event.roomId) details.append(rooms.has(event.roomId)
        ? roomLink(event.roomId) : note(`房间 ${event.roomId} 不在当前快照中。`, "small muted"));
      if (event.raw && typeof event.raw === "object" && !Array.isArray(event.raw)) {
        [["input", "输入"], ["output", "输出"], ["error", "错误"]].forEach(([key, title]) => {
          if (own(event.raw, key)) traceField(details, title, event.raw[key]);
        });
      }
      traceField(details, "查看完整原始记录", event.raw, true);
      container.append(details);
    });
    if (!traceRecords.length) container.append(note("这份文件里没有运行步骤记录。", "muted"));
  }

  function showTrace(trace, fileName, caseKey = null) {
    traceRecords = trace.events;
    traceMeta = {label: DEMO_LABELS[caseKey] || fileName, caseKey};
    tracePage = 0;
    const content = $("trace-content");
    content.replaceChildren();
    content.append(note(`来源：${fileName}`, "path"));
    const summary = el("div", "trace-summary");
    summary.append(el("span", "", `场景：${own(trace.context, "case") ? stringify(trace.context.case) : "未注明"}`));
    summary.append(el("span", "", `结果：${own(trace.context, "status") ? stringify(trace.context.status) : "未注明"}`));
    content.append(summary);
    const counts = el("div", "stats");
    ["开始", "完成", "失败"].forEach(state => counts.append(el("span", "", `${state} ${trace.events.filter(event => event.state === state).length}`)));
    content.append(counts);
    if (trace.warnings.length) {
      const detail = el("details");
      detail.append(el("summary", "", `格式提示（${trace.warnings.length}）`));
      const ul = el("ul");
      trace.warnings.forEach(warning => ul.append(el("li", "", warning)));
      detail.append(ul);
      content.append(detail);
    }
    traceField(content, "查看其他上下文信息", trace.context, true);
    const events = el("section");
    content.append(events);
    renderTracePage(events);
    render();
  }

  function loadDemoTrace(caseName) {
    const rawTrace = data.demoTraces && data.demoTraces[caseName];
    if (!rawTrace) return;
    const trace = window.RoomTraceParser.normalize(rawTrace);
    const feedback = $("trace-feedback");
    feedback.className = "muted small";
    feedback.textContent = `已加载演示轨迹「${DEMO_LABELS[caseName] || caseName}」，地图已同步点亮。`;
    showTrace(trace, `traces/${caseName}/trace.json`, caseName);
  }

  function clearTrace() {
    traceRecords = [];
    traceMeta = null;
    $("trace-content").replaceChildren();
    $("trace-feedback").textContent = "";
    render();
  }

  $("trace-toggle").addEventListener("click", () => toggleTrace($("trace-panel").hidden));
  $("trace-close").addEventListener("click", () => toggleTrace(false));
  $("collapse-all").addEventListener("click", () => {
    expanded.clear();
    renderTree(selectedRoomId ? roomNodes.get(selectedRoomId)?.path : null);
  });
  $("trace-file").addEventListener("change", async event => {
    const file = event.target.files[0];
    if (!file) return;
    const version = ++traceVersion;
    const feedback = $("trace-feedback");
    feedback.className = "muted small";
    feedback.textContent = "正在读取轨迹文件……";
    traceRecords = [];
    traceMeta = null;
    $("trace-content").replaceChildren();
    render();
    try {
      if (file.size > 20 * 1024 * 1024) throw new Error("文件超过 20 MiB，请拆分后再选。");
      const text = (await file.text()).replace(/^\uFEFF/, "");
      const trace = window.RoomTraceParser.normalize(JSON.parse(text));
      if (version !== traceVersion) return;
      showTrace(trace, file.name, null);
      feedback.textContent = "轨迹已加载，地图与左侧目录已同步点亮。";
    } catch (error) {
      if (version !== traceVersion) return;
      feedback.className = "error";
      feedback.textContent = `读取失败：${error.message}`;
    }
  });
  window.addEventListener("hashchange", render);
  if (!valid) $("app-message").append(note("工程数据还没加载。请运行 python tools/build_viewer_data.py 后刷新页面。", "error"));
  renderSnapshot();
  render();
})();
