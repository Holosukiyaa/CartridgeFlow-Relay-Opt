/* 新一代房间式可观测浏览器 v2：
   - 更大画幅 + 停靠式护照抽屉（绝不遮挡全景图）+ 缩放/全屏控制
   - 卡片元数据行/标题行/双行摘要彻底分层 + 走廊避让路由与标签防重叠算法（零标签遮挡）
   - 小房间全览缩略定位图（📍你在全景图哪个部位）+ 一分钟职责/分工说明卡（干嘛的、为什么拆、相邻谁干嘛） */
(function () {
  "use strict";
  const SVG_NS = "http://www.w3.org/2000/svg";
  const $ = (id) => document.getElementById(id);
  const own = (obj, k) => Object.prototype.hasOwnProperty.call(obj, k);
  const TABS = { docs: "说明", connections: "连接", code: "代码" };
  const STATUS_CLASSES = { "骨架": "badge-skeleton", "已填示例": "badge-example", "组合": "badge-composite" };
  const STATUS_LABELS = { "骨架": "待填骨架", "已填示例": "干活房间", "组合": "统筹房间" };

  const THEMES = {
    dark: [
      { bg: "#101e31", stroke: "#38bdf8", innerStroke: "#264666", leafFill: "#13273e", accent: "#38bdf8", arrow: "url(#arrow-cyan)", text: "#f1f5f9", sub: "#9fb3cc" },
      { bg: "#0f2421", stroke: "#34d399", innerStroke: "#1f5449", leafFill: "#13312b", accent: "#34d399", arrow: "url(#arrow-emerald)", text: "#f1f5f9", sub: "#9fb3cc" },
      { bg: "#1c1833", stroke: "#a78bfa", innerStroke: "#413670", leafFill: "#241f43", accent: "#a78bfa", arrow: "url(#arrow-violet)", text: "#f1f5f9", sub: "#9fb3cc" },
      { bg: "#271d12", stroke: "#fbbf24", innerStroke: "#66491c", leafFill: "#332515", accent: "#fbbf24", arrow: "url(#arrow-amber)", text: "#f1f5f9", sub: "#9fb3cc" },
    ],
    light: [
      { bg: "#f1f7fe", stroke: "#0284c7", innerStroke: "#a9d4f0", leafFill: "#e4f1fd", accent: "#0369a1", arrow: "url(#arrow-cyan)", text: "#0f172a", sub: "#475569" },
      { bg: "#eefaf4", stroke: "#059669", innerStroke: "#9ad8bd", leafFill: "#dcf4e8", accent: "#047857", arrow: "url(#arrow-emerald)", text: "#0f172a", sub: "#475569" },
      { bg: "#f5f1fe", stroke: "#7c3aed", innerStroke: "#c7b3f5", leafFill: "#ebe2fd", accent: "#6d28d9", arrow: "url(#arrow-violet)", text: "#0f172a", sub: "#475569" },
      { bg: "#fef8ee", stroke: "#d97706", innerStroke: "#f0cb8b", leafFill: "#fcefd8", accent: "#b45309", arrow: "url(#arrow-amber)", text: "#0f172a", sub: "#475569" },
    ],
  };

  const raw = window.ROOM_PROJECT_DATA || window.CF_PROJECT_DATA;
  const valid = raw && raw.schema_version === 2 && Array.isArray(raw.tree) && Array.isArray(raw.rooms);
  const data = valid ? raw : { tree: [], rooms: [], stats: {}, warnings: [], pending: true, config: {} };
  const config = data.config && typeof data.config === "object" ? data.config : {};
  const DEMO_LABELS = config.demo_labels && typeof config.demo_labels === "object" ? config.demo_labels : {};
  const gitOverlay = data.gitOverlay && typeof data.gitOverlay === "object" ? data.gitOverlay : null;

  const rooms = new Map(data.rooms.map((r) => [r.id, r]));
  const nodes = new Map();
  const roomNodes = new Map();
  const parentNodes = new Map();
  const rootIndexByPath = new Map();
  const expanded = new Set(data.tree.map((n) => n.path));

  let currentTheme = localStorage.getItem("obs-theme") || "dark";
  let liveMotion = localStorage.getItem("obs-motion") === "live";
  let sidebarCollapsed = false;
  let diagramExpanded = false;
  let diagramZoom = 1.0; // 0.85 .. 1.5
  let activeLens = "all";
  let readingDepth = "read";
  let focusedRoomId = null;
  let reachDir = "both";
  let reachDepth = "direct"; // direct (1-hop, clean!) | full (transitive)
  let routeMode = false;
  let routeStart = null;
  let routeEnd = null;
  let activeRoute = null;
  let selectedRoomId = null;

  let traceVersion = 0;
  let traceRecords = [];
  let traceMeta = null;
  const TRACE_PAGE_SIZE = 40;

  function applyTheme(theme) {
    currentTheme = theme === "light" ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", currentTheme);
    localStorage.setItem("obs-theme", currentTheme);
    const btn = $("theme-toggle");
    if (btn) btn.textContent = currentTheme === "dark" ? "☀ 浅色" : "☾ 深色";
  }
  function applyMotion(live) {
    liveMotion = !!live;
    localStorage.setItem("obs-motion", liveMotion ? "live" : "still");
    const btn = $("motion-toggle");
    if (btn) {
      btn.textContent = liveMotion ? "动效：流光" : "动效：静止";
      btn.classList.toggle("is-active", liveMotion);
    }
  }
  function syncLayoutClasses() {
    const layout = $("app-layout");
    if (!layout) return;
    layout.classList.toggle("sidebar-collapsed", sidebarCollapsed);
    const passportVisible = $("passport") && !$("passport").hidden;
    layout.classList.toggle("has-passport", !!passportVisible);
  }
  applyTheme(currentTheme);
  applyMotion(liveMotion);

  if ($("brand-title")) $("brand-title").textContent = config.title || data.project_name || "项目结构全景";
  if ($("brand-subtitle")) $("brand-subtitle").textContent = config.subtitle || "房间即源码真相源 · 单击房间看定位与护照，双击进详情看代码。";

  function el(tag, className, text) {
    const e = document.createElement(tag);
    if (className) e.className = className;
    if (text !== undefined && text !== null) e.textContent = String(text);
    return e;
  }
  function svgEl(tag, attrs = {}, text) {
    const e = document.createElementNS(SVG_NS, tag);
    Object.entries(attrs).forEach(([k, v]) => e.setAttribute(k, String(v)));
    if (text !== undefined && text !== null) e.textContent = String(text);
    return e;
  }
  function append(parent, ...children) {
    children.filter(Boolean).forEach((c) => parent.append(c));
    return parent;
  }
  function note(text, className = "muted") { return el("p", className, text); }
  function routeRoom(id, tab = "docs") { return "#" + new URLSearchParams({ room: id, tab }).toString(); }
  function routeDirectory(path) { return "#" + new URLSearchParams({ dir: path }).toString(); }
  function link(text, href, className) { const a = el("a", className, text); a.href = href; return a; }
  function badge(status) { return el("span", "badge " + (STATUS_CLASSES[status] || ""), STATUS_LABELS[status] || status); }
  function safeFileLink(path) {
    if (typeof path !== "string" || /[\\:]/.test(path) || path.startsWith("/")) return null;
    const pieces = path.split("/");
    if (pieces.some((p) => p === ".." || p === "." || p === "")) return null;
    return "./" + pieces.map(encodeURIComponent).join("/");
  }

  // 按视觉宽度精确折行（中文算 2 单位，ASCII 算 1.05 单位），避免文字溢框或挡标签
  function wrapVisualLines(text, maxUnits, maxLines = 2) {
    const s = String(text || "").trim();
    if (!s) return [];
    const lines = [];
    let cur = "";
    let units = 0;
    for (const ch of s) {
      const w = /[\u2e80-\u9fff\uff00-\uffef]/.test(ch) ? 2 : 1.08;
      if (units + w > maxUnits) {
        if (lines.length + 1 >= maxLines) {
          lines.push(cur.slice(0, Math.max(1, cur.length - 1)) + "…");
          return lines;
        }
        lines.push(cur);
        cur = ch;
        units = w;
      } else {
        cur += ch;
        units += w;
      }
    }
    if (cur) lines.push(cur);
    return lines;
  }

  function visualWidthPx(text, fontSize = 11) {
    let units = 0;
    for (const ch of String(text || "")) {
      units += /[\u2e80-\u9fff\uff00-\uffef]/.test(ch) ? 1 : 0.56;
    }
    return Math.ceil(units * fontSize);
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

  // 真实依赖图（唯一真相源：ports/room.json）
  const outEdges = new Map();
  const inEdges = new Map();
  data.rooms.forEach((r) => { outEdges.set(r.id, []); inEdges.set(r.id, []); });
  data.rooms.forEach((r) => {
    (r.connections || []).forEach((edge) => {
      if (!rooms.has(edge.to)) return;
      outEdges.get(r.id).push({ from: r.id, to: edge.to, kind: edge.kind || "call", what: edge.what || "", when: edge.when || "" });
      inEdges.get(edge.to).push({ from: r.id, to: edge.to, kind: edge.kind || "call", what: edge.what || "", when: edge.when || "" });
    });
  });

  function ancestors(node) {
    const list = [];
    while (node) { list.unshift(node); node = parentNodes.get(node.path); }
    return list;
  }
  function expandAncestors(node) {
    ancestors(node).slice(0, -1).forEach((p) => expanded.add(p.path));
  }
  function orderedChildren(node) {
    const rawChildren = (node.children || []).filter((c) => c.room_id && rooms.has(c.room_id));
    const room = node.room_id ? rooms.get(node.room_id) : null;
    if (!room) return rawChildren;
    const childIds = new Set(rawChildren.map((c) => c.room_id));
    const callOrder = room.connections.filter((e) => e.kind === "call" && childIds.has(e.to)).map((e) => e.to);
    return [...rawChildren].sort((a, b) => {
      const ia = callOrder.indexOf(a.room_id), ib = callOrder.indexOf(b.room_id);
      return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
    });
  }

  /* === 1. 描述小房间在全览图中的精确位置 === */
  function describeRoomLocation(room) {
    const node = roomNodes.get(room.id);
    const chain = ancestors(node);
    const rootNode = chain[0];
    const rootIdx = node ? rootIndexByPath.get(node.path) || 0 : 0;
    const parentRoom = room.parent_room_id ? rooms.get(room.parent_room_id) : null;
    const parentNode = node ? parentNodes.get(node.path) : null;
    const siblings = parentNode ? orderedChildren(parentNode) : [];
    const stepIndex = siblings.findIndex((s) => s.room_id === room.id);

    const outs = outEdges.get(room.id) || [];
    const ins = inEdges.get(room.id) || [];
    let layerRole = "干活执行房间";
    if (room.status === "组合" || (node?.children || []).length > 0) layerRole = "统筹总控房间（内部包含子房间流水线）";
    else if (outs.length === 0 && ins.some((e) => e.kind === "data")) layerRole = "公共底座房间（被多个业务房共用的真相源）";
    else if (ins.length === 0) layerRole = "系统入口房间（直接接收外部请求/玩家操作）";
    else if (outs.length === 0) layerRole = "终端输出房间（承接结果输出/渲染，不再向下派活）";

    return {
      colNumber: rootIdx + 1,
      totalCols: data.tree.length,
      moduleName: rootNode ? rootNode.name : room.root_path,
      parentRoom,
      siblings: siblings.map((s) => rooms.get(s.room_id)).filter(Boolean),
      stepIndex,
      layerRole,
      pathChain: chain.map((n) => (n.room_id && rooms.get(n.room_id) ? `${n.room_id} ${rooms.get(n.room_id).name}` : n.name)),
    };
  }

  function countSubtreeRooms(node) {
    let n = node.room_id ? 1 : 0;
    (node.children || []).forEach((c) => { n += countSubtreeRooms(c); });
    return n;
  }

  // 把高模块的子项按 LPT 最均衡算法分配到 2 个内部子列，同时保留各子列内原有相对顺序，最大化压低垂直高度
  function splitIntoTwoSubCols(measuredKids, gap) {
    const indexed = measuredKids.map((k, idx) => ({ k, idx }));
    const byTall = [...indexed].sort((a, b) => b.k.h - a.k.h);
    const left = [], right = [];
    let lh = 0, rh = 0;
    byTall.forEach((item) => {
      if (lh <= rh) {
        left.push(item);
        lh += (left.length > 1 ? gap : 0) + item.k.h;
      } else {
        right.push(item);
        rh += (right.length > 1 ? gap : 0) + item.k.h;
      }
    });
    left.sort((a, b) => a.idx - b.idx);
    right.sort((a, b) => a.idx - b.idx);
    return {
      left: left.map((x) => x.k),
      right: right.map((x) => x.k),
      height: Math.max(lh, rh),
    };
  }

  /* === 2. 全览图缩略定位雷达（Mini Locator Map：重型模块自动双子列，31 房一屏看全零滚动） === */
  function buildMiniLocatorSvg(currentRoomId, onJump) {
    const upIds = new Set((inEdges.get(currentRoomId) || []).map((e) => e.from));
    const downIds = new Set((outEdges.get(currentRoomId) || []).map((e) => e.to));
    const pals = THEMES[currentTheme] || THEMES.dark;
    const dense = data.rooms.length > 14;

    const pad = 8;
    const colGap = 10;
    const baseColW = data.tree.length <= 2 ? 170 : 118;
    const headerH = dense ? 16 : 22;
    const leafH = dense ? 17 : 26;
    const childGap = dense ? 4 : 6;
    const padIn = dense ? 5 : 7;

    function measure(node, depth = 0) {
      const kids = orderedChildren(node);
      if (!kids.length) return { node, h: leafH, w: baseColW, kids: [], twoCol: null };
      const mk = kids.map((k) => measure(k, depth + 1));
      if (depth === 0 && countSubtreeRooms(node) >= 9 && mk.length >= 3) {
        const split = splitIntoTwoSubCols(mk, childGap);
        return { node, h: headerH + split.height + padIn, w: baseColW * 2 + padIn * 3, kids: mk, twoCol: split };
      }
      return { node, h: headerH + mk.reduce((s, k) => s + k.h, 0) + Math.max(0, mk.length - 1) * childGap + padIn, w: baseColW, kids: mk, twoCol: null };
    }
    const cols = data.tree.map((n) => measure(n, 0));
    const maxH = Math.max(...cols.map((c) => c.h), 110);
    const totalW = pad * 2 + cols.reduce((s, c) => s + c.w, 0) + Math.max(0, cols.length - 1) * colGap;
    const totalH = pad * 2 + maxH + 20;

    const svg = svgEl("svg", { class: "mini-map-svg", viewBox: `0 0 ${totalW} ${totalH}`, role: "img", "aria-label": "全览图定位雷达" });

    function drawMini(parentEl, mNode, x, y, w, colIdx, depth) {
      const node = mNode.node;
      const r = node.room_id ? rooms.get(node.room_id) : null;
      const pal = pals[colIdx % pals.length];
      const isCur = r && r.id === currentRoomId;
      const isUp = r && upIds.has(r.id);
      const isDown = r && downIds.has(r.id);

      let fill = currentTheme === "dark" ? "#132033" : "#edf2f8";
      let stroke = currentTheme === "dark" ? "#293c58" : "#cbd5e1";
      let sw = 1;
      let textColor = currentTheme === "dark" ? "#7e95b3" : "#64748b";
      if (depth === 0 && !r) { fill = pal.bg; stroke = pal.innerStroke; textColor = pal.sub; }
      if (isCur) {
        fill = currentTheme === "dark" ? "#0d3a54" : "#bae6fd";
        stroke = "#38bdf8"; sw = 2.4; textColor = currentTheme === "dark" ? "#ffffff" : "#0c4a6e";
      } else if (isUp) {
        fill = currentTheme === "dark" ? "#261d46" : "#ede9fe";
        stroke = "#a78bfa"; sw = 1.5; textColor = currentTheme === "dark" ? "#ddd6fe" : "#5b21b6";
      } else if (isDown) {
        fill = currentTheme === "dark" ? "#10352d" : "#d1fae5";
        stroke = "#34d399"; sw = 1.5; textColor = currentTheme === "dark" ? "#a7f3d0" : "#065f46";
      }

      const g = svgEl("g", r ? { class: "svg-room", tabindex: "0", role: "button" } : {});
      if (r && onJump) g.addEventListener("click", (ev) => { ev.stopPropagation(); onJump(r.id); });
      g.append(svgEl("rect", { x, y, width: w, height: mNode.h, rx: depth === 0 ? 7 : 5, fill, stroke, "stroke-width": sw }));
      const label = r ? `${r.id} ${wrapVisualLines(r.name, Math.floor((w - 14) / (dense ? 4.8 : 5.5)), 1)[0] || r.name}` : node.name;
      g.append(svgEl("text", { x: x + 5, y: y + (dense ? 12 : (depth === 0 ? 15 : 16.5)), fill: textColor, "font-size": dense ? 8.2 : (depth === 0 ? 9.5 : 9.2), "font-weight": isCur ? "800" : "600" }, label));

      if (isCur) {
        g.setAttribute("data-mini-current", "1");
        g.append(svgEl("circle", { cx: x + w - 7, cy: y + (dense ? 8.5 : 12), r: dense ? 3.2 : 4, fill: "#38bdf8" }));
      }
      if (mNode.twoCol) {
        const subW = Math.floor((w - padIn * 3) / 2);
        let ly = y + headerH;
        mNode.twoCol.left.forEach((kid) => { drawMini(g, kid, x + padIn, ly, subW, colIdx, depth + 1); ly += kid.h + childGap; });
        let ry = y + headerH;
        mNode.twoCol.right.forEach((kid) => { drawMini(g, kid, x + padIn * 2 + subW, ry, subW, colIdx, depth + 1); ry += kid.h + childGap; });
      } else {
        let curY = y + headerH;
        mNode.kids.forEach((kid) => {
          drawMini(g, kid, x + padIn, curY, w - padIn * 2, colIdx, depth + 1);
          curY += kid.h + childGap;
        });
      }
      parentEl.append(g);
    }

    let curX = pad;
    cols.forEach((col, idx) => {
      drawMini(svg, col, curX, pad, col.w, idx, 0);
      curX += col.w + colGap;
    });

    const ly = totalH - 6;
    [["#38bdf8", "● 当前房间"], ["#a78bfa", "● 直接上游"], ["#34d399", "● 直接下游"]].forEach(([color, text], i) => {
      svg.append(svgEl("text", { x: pad + i * 96, y: ly, fill: color, "font-size": 9.5, "font-weight": "700" }, text));
    });

    const wrap = el("div", "mini-map-wrap");
    wrap.append(svg);
    requestAnimationFrame(() => {
      const pin = svg.querySelector("[data-mini-current='1']");
      if (pin) {
        const box = pin.getBoundingClientRect();
        const wbox = wrap.getBoundingClientRect();
        if (box.bottom > wbox.bottom || box.top < wbox.top) {
          wrap.scrollTop += (box.top + box.height / 2) - (wbox.top + wbox.height / 2);
        }
      }
    });
    return wrap;
  }

  /* === 3. 构造「所在部位 + 职责分工」通用组件 === */
  function buildLocationBlock(room, onJump) {
    const loc = describeRoomLocation(room);
    const box = el("div", "locator-box");

    const meta = el("div", "locator-meta");
    meta.append(
      el("span", "badge badge-accent", `第 ${loc.colNumber}/${loc.totalCols} 列 · ${loc.moduleName}`),
      el("span", "badge", loc.layerRole)
    );
    box.append(meta);

    if (loc.parentRoom && loc.siblings.length > 1) {
      const p = el("div", "locator-chain");
      p.append(el("span", "muted", `在「${loc.parentRoom.id} ${loc.parentRoom.name}」内部工序：`));
      loc.siblings.forEach((sib, idx) => {
        if (idx > 0) p.append(el("span", "muted", " → "));
        if (sib.id === room.id) p.append(el("strong", "", `【${idx + 1}. ${sib.id} ${sib.name}】`));
        else p.append(el("span", "", `${idx + 1}. ${sib.id} ${sib.name}`));
      });
      box.append(p);
    } else {
      const p = el("div", "locator-chain");
      p.append(el("span", "muted", "结构坐标："), el("strong", "", loc.pathChain.join(" › ")));
      box.append(p);
    }

    box.append(buildMiniLocatorSvg(room.id, onJump));
    return box;
  }

  function buildRoleExplainList(room) {
    const dl = el("dl", "role-dl");
    const div = room.division && typeof room.division === "object" ? room.division : {};
    const rows = [
      ["这间房干嘛的", div["这间房负责什么"] || room.summary],
      ["为什么单独拆出来", div["为什么要单独拆一间"] || "按职责边界独立封装，避免与其他状态机纠缠。"],
      ["相邻房间各管什么", div["相邻房间负责什么"] || "上游传入请求，下游承接协作结果。"],
      ["输入 → 输出", `送进来：${(room.inputs || []).join("；") || "无"}  ｜  交出去：${(room.outputs || []).join("；") || "无"}`],
    ];
    rows.forEach(([k, v]) => {
      const r = el("div", "role-row");
      r.append(el("dt", "", k), el("dd", "", v));
      dl.append(r);
    });
    return dl;
  }

  /* === 4. 可达链路（默认 1 跳直接邻接，杜绝大工程传递爆炸） / 寻路 / 滤镜 / 轨迹分析 === */
  function computeReach(startId, mode = "both", depthMode = reachDepth) {
    const up = new Set(), down = new Set(), edges = [];
    if (!startId || !rooms.has(startId)) return { up, down, edges };
    const maxHops = depthMode === "full" ? 99 : 1;
    if (mode === "both" || mode === "upstream") {
      const q = [[startId, 0]], vis = new Set([startId]);
      while (q.length) {
        const [cur, hop] = q.shift();
        if (hop >= maxHops) continue;
        (inEdges.get(cur) || []).forEach((e) => {
          edges.push({ ...e, role: "upstream", direct: hop === 0 });
          if (!vis.has(e.from)) { vis.add(e.from); up.add(e.from); q.push([e.from, hop + 1]); }
        });
      }
    }
    if (mode === "both" || mode === "downstream") {
      const q = [[startId, 0]], vis = new Set([startId]);
      while (q.length) {
        const [cur, hop] = q.shift();
        if (hop >= maxHops) continue;
        (outEdges.get(cur) || []).forEach((e) => {
          edges.push({ ...e, role: "downstream", direct: hop === 0 });
          if (!vis.has(e.to)) { vis.add(e.to); down.add(e.to); q.push([e.to, hop + 1]); }
        });
      }
    }
    return { up, down, edges };
  }

  function findDirectedRoute(fromId, toId) {
    if (!rooms.has(fromId) || !rooms.has(toId)) return null;
    if (fromId === toId) return { nodes: [fromId], edges: [] };
    for (const allowData of [false, true]) {
      const q = [[fromId, []]], vis = new Set([fromId]);
      while (q.length) {
        const [cur, pathEdges] = q.shift();
        for (const e of outEdges.get(cur) || []) {
          if (!allowData && e.kind === "data") continue;
          const next = [...pathEdges, e];
          if (e.to === toId) return { nodes: [fromId, ...next.map((x) => x.to)], edges: next };
          if (!vis.has(e.to)) { vis.add(e.to); q.push([e.to, next]); }
        }
      }
    }
    return { unreachable: true, from: fromId, to: toId };
  }

  function matchesLens(room) {
    if (activeLens === "all") return true;
    if (activeLens === "composite") return room.status === "组合" || (roomNodes.get(room.id)?.children || []).length > 0;
    if (activeLens === "foundation") {
      return (outEdges.get(room.id) || []).length === 0 && (inEdges.get(room.id) || []).some((e) => e.kind === "data");
    }
    if (activeLens === "call") {
      return (outEdges.get(room.id) || []).some((e) => e.kind === "call") || (inEdges.get(room.id) || []).some((e) => e.kind === "call");
    }
    if (activeLens === "git") return !!(gitOverlay && gitOverlay.rooms && own(gitOverlay.rooms, room.id));
    return true;
  }

  function analyzeTrace() {
    if (!traceRecords.length) return null;
    const byRoom = new Map();
    let rootFailRoom = null, rootFailMsg = "";
    traceRecords.forEach((ev) => {
      if (!ev.roomId) return;
      if (!byRoom.has(ev.roomId)) byRoom.set(ev.roomId, { enters: 0, exits: 0, errors: 0 });
      const st = byRoom.get(ev.roomId);
      if (ev.state === "开始") st.enters++;
      else if (ev.state === "完成") st.exits++;
      else if (ev.state === "失败") {
        st.errors++;
        const err = ev.raw && typeof ev.raw === "object" ? ev.raw.error : null;
        if (!rootFailRoom) {
          rootFailRoom = err && typeof err === "object" && err.room_id ? String(err.room_id) : ev.roomId;
          rootFailMsg = err && typeof err === "object" && (err.message || err.code || err.type)
            ? String(err.message || err.code || err.type) : typeof err === "string" ? err : "执行出错";
        }
      }
    });
    const statusMap = new Map();
    byRoom.forEach((st, id) => {
      const kind = id === rootFailRoom ? "fail" : st.errors > 0 ? "prop" : "ok";
      statusMap.set(id, { kind, visits: Math.max(st.enters, st.exits, st.errors) });
    });
    return { statusMap, rootFailRoom, rootFailMsg };
  }

  /* === 5. 安全 Markdown 渲染 === */
  function markdownInline(parent, text, strongAllowed = true) {
    const pattern = strongAllowed ? /(`+)([\s\S]*?)\1|\*\*(.+?)\*\*|__(.+?)__/g : /(`+)([\s\S]*?)\1/g;
    let offset = 0;
    for (const match of text.matchAll(pattern)) {
      if (match.index > offset) parent.append(el("span", "", text.slice(offset, match.index)));
      if (match[1]) parent.append(el("code", "", match[2]));
      else { const s = el("strong"); markdownInline(s, match[3] ?? match[4], false); parent.append(s); }
      offset = match.index + match[0].length;
    }
    if (offset < text.length) parent.append(el("span", "", text.slice(offset)));
  }

  function renderMarkdown(text, cls = "docs-reader") {
    const article = el("article", cls);
    const lines = String(text || "").replace(/\r\n?/g, "\n").split("\n");
    const heading = (l) => l.match(/^ {0,3}(#{1,6})(?:[ \t]+|$)(.*)$/);
    const fence = (l) => l.match(/^ {0,3}(`{3,}|~{3,})(.*)$/);
    const item = (l) => l.match(/^([ \t]*)([-+*]|\d+[.)])[ \t]+(.*)$/);
    let i = 0;
    while (i < lines.length) {
      const line = lines[i];
      if (!line.trim()) { i++; continue; }
      const fenced = fence(line);
      if (fenced) {
        const body = []; i++;
        while (i < lines.length) {
          const cl = lines[i].match(/^ {0,3}(`+|~+)[ \t]*$/);
          if (cl && cl[1][0] === fenced[1][0] && cl[1].length >= fenced[1].length) { i++; break; }
          body.push(lines[i++]);
        }
        article.append(append(el("pre"), el("code", "", body.join("\n"))));
        continue;
      }
      const h = heading(line);
      if (h) { const n = el("h" + Math.min(h[1].length + 1, 6)); markdownInline(n, h[2]); article.append(n); i++; continue; }
      if (item(line)) {
        const ul = el(/^\s*\d/.test(line) ? "ol" : "ul");
        while (i < lines.length) {
          const m = item(lines[i]); if (!m) break;
          const li = el("li"); markdownInline(li, m[3]); ul.append(li); i++;
        }
        article.append(ul); continue;
      }
      const para = [line]; i++;
      while (i < lines.length && lines[i].trim() && !heading(lines[i]) && !fence(lines[i]) && !item(lines[i])) para.push(lines[i++]);
      const p = el("p"); markdownInline(p, para.join("\n")); article.append(p);
    }
    return article;
  }

  /* === 6. 停靠式右侧「语义护照抽屉」（含缩略定位图 + 职责分工 + 15行说明） === */
  function openPassport(roomId) {
    if (!roomId || !rooms.has(roomId)) { closePassport(); return; }
    focusedRoomId = roomId;
    const room = rooms.get(roomId);
    const panel = $("passport");
    const body = $("passport-body");
    body.replaceChildren();

    const head = el("div", "passport-head");
    const headLeft = el("div");
    const tags = el("div", "title-row");
    tags.append(el("span", "badge badge-accent", room.id), badge(room.status));
    if (gitOverlay && gitOverlay.rooms && own(gitOverlay.rooms, room.id)) {
      tags.append(el("span", "badge badge-git", gitOverlay.rooms[room.id].label));
    }
    headLeft.append(tags, el("h3", "passport-title", room.name), note(room.path, "path"));
    const closeBtn = el("button", "btn ghost", "✕ 关闭");
    closeBtn.type = "button";
    closeBtn.onclick = () => closePassport();
    head.append(headLeft, closeBtn);
    body.append(head);

    const actions = el("div", "passport-actions");
    actions.append(link("进入房间完整页（看源码）→", routeRoom(room.id), "btn primary"));
    const routeBtn = el("button", "btn ghost", "从此房寻路");
    routeBtn.type = "button";
    routeBtn.onclick = () => { routeMode = true; routeStart = room.id; routeEnd = null; activeRoute = null; render(); };
    actions.append(routeBtn);
    body.append(actions);

    // 1. 全览图定位雷达（解答“小房间在全景图哪个部位”）
    const locSec = el("div", "passport-section");
    locSec.append(el("h4", "", "📍 在全览图的哪个部位（点图可切换）"), buildLocationBlock(room, (id) => { openPassport(id); render(); }));
    body.append(locSec);

    // 2. 这间房干嘛的 & 为什么拆（解答“它是干嘛的”）
    const roleSec = el("div", "passport-section");
    roleSec.append(el("h4", "", "这间房干嘛的 & 边界分工"), buildRoleExplainList(room));
    body.append(roleSec);

    // 3. 链路高亮方向与跳数深度
    const reachBar = el("div", "control-strip");
    reachBar.append(el("span", "strip-label", "高亮"));
    [["both", "上下游"], ["upstream", "仅上游"], ["downstream", "仅下游"]].forEach(([key, label]) => {
      const p = el("button", "pill" + (reachDir === key ? " is-active" : ""), label);
      p.type = "button";
      p.onclick = () => { reachDir = key; openPassport(room.id); render(); };
      reachBar.append(p);
    });
    reachBar.append(el("span", "strip-sep"));
    [["direct", "直接邻接"], ["full", "完整链路"]].forEach(([key, label]) => {
      const p = el("button", "pill" + (reachDepth === key ? " is-active" : ""), label);
      p.type = "button";
      p.onclick = () => { reachDepth = key; openPassport(room.id); render(); };
      reachBar.append(p);
    });
    body.append(reachBar);

    // 4. docs/room.md 完整 15 行说明
    const docs = (room.files && room.files.docs) || [];
    const mainDoc = docs.find((f) => /room\.md$/i.test(f.name)) || docs[0];
    if (mainDoc && mainDoc.text.trim()) {
      const sec = el("div", "passport-section");
      sec.append(el("h4", "", "房间说明与雷区（docs/room.md）"), renderMarkdown(mainDoc.text, "passport-doc"));
      body.append(sec);
    }

    // 5. 上下游快捷跳板
    const ins = inEdges.get(room.id) || [];
    const outs = outEdges.get(room.id) || [];
    const nbSec = el("div", "passport-section");
    nbSec.append(el("h4", "", `上下游协作（进 ${ins.length} · 出 ${outs.length}）`));
    const list = el("div", "neighbor-list");
    ins.forEach((e) => {
      const src = rooms.get(e.from);
      const b = el("button", "neighbor-btn");
      b.type = "button";
      b.append(append(el("div", "neighbor-top"), el("span", "", `← 上游 ${e.from} ${src ? src.name : ""}`), el("span", "badge", e.kind === "data" ? "底座" : "调用")), el("span", "neighbor-what", e.what));
      b.onclick = () => { openPassport(e.from); render(); };
      list.append(b);
    });
    outs.forEach((e) => {
      const dst = rooms.get(e.to);
      const b = el("button", "neighbor-btn");
      b.type = "button";
      b.append(append(el("div", "neighbor-top"), el("span", "", `→ 下游 ${e.to} ${dst ? dst.name : ""}`), el("span", "badge", e.kind === "data" ? "底座" : "调用")), el("span", "neighbor-what", e.what));
      b.onclick = () => { openPassport(e.to); render(); };
      list.append(b);
    });
    if (!ins.length && !outs.length) list.append(note("暂无直接连线。", "small muted"));
    nbSec.append(list);
    body.append(nbSec);

    panel.hidden = false;
    syncLayoutClasses();
  }

  function closePassport() {
    focusedRoomId = null;
    if ($("passport")) $("passport").hidden = true;
    syncLayoutClasses();
    render();
  }

  /* === 7. 大画幅、零标签遮挡全景 SVG === */
  function addArrowDefs(svg) {
    const defs = svgEl("defs");
    [
      ["arrow-cyan", "#38bdf8"],
      ["arrow-emerald", "#34d399"],
      ["arrow-violet", "#a78bfa"],
      ["arrow-amber", "#fbbf24"],
      ["arrow-red", "#f87171"],
      ["arrow-slate", "#7b91ab"],
    ].forEach(([id, color]) => {
      const m = svgEl("marker", { id, viewBox: "0 0 10 10", refX: "8.5", refY: "5", markerWidth: "7", markerHeight: "7", orient: "auto-start-reverse" });
      m.append(svgEl("path", { d: "M 0 1.2 L 9 5 L 0 8.8 z", fill: color }));
      defs.append(m);
    });
    svg.append(defs);
  }

  function rectsOverlap(a, b, pad = 6) {
    return !(a.x + a.w + pad <= b.x || b.x + b.w + pad <= a.x || a.y + a.h + pad <= b.y || b.y + b.h + pad <= a.y);
  }

  function buildOverviewDiagram() {
    const traceInfo = analyzeTrace();
    const reachInfo = focusedRoomId ? computeReach(focusedRoomId, reachDir) : null;
    const routeNodeSet = activeRoute && activeRoute.nodes ? new Set(activeRoute.nodes) : null;

    const section = el("section", "diagram-card" + (diagramExpanded ? " is-expanded" : ""));
    const head = el("div", "diagram-head");
    head.append(el("h2", "", "全景结构图（单击右侧展护照与定位 · 双击进房间详情）"));

    // 画布缩放与全屏放大控制
    const zoomBar = el("div", "zoom-controls");
    const zOut = el("button", "btn ghost icon-btn", "−");
    zOut.title = "缩小全景图";
    zOut.onclick = () => { diagramZoom = Math.max(0.8, +(diagramZoom - 0.15).toFixed(2)); render(); };
    const zVal = el("button", "btn ghost icon-btn", `${Math.round(diagramZoom * 100)}%`);
    zVal.title = "重置缩放";
    zVal.onclick = () => { diagramZoom = 1.0; render(); };
    const zIn = el("button", "btn ghost icon-btn", "+");
    zIn.title = "放大全景图";
    zIn.onclick = () => { diagramZoom = Math.min(1.6, +(diagramZoom + 0.15).toFixed(2)); render(); };
    const fsBtn = el("button", "btn ghost icon-btn" + (diagramExpanded ? " is-active" : ""), diagramExpanded ? "退出全屏" : "⛶ 全屏放大");
    fsBtn.onclick = () => { diagramExpanded = !diagramExpanded; render(); };
    zoomBar.append(zOut, zVal, zIn, fsBtn);
    head.append(zoomBar);
    section.append(head);

    // 控制条 1：语义滤镜 + 寻路 + 视图密度
    const strip = el("div", "control-strip");
    const lensGroup = el("div", "strip-group");
    lensGroup.append(el("span", "strip-label", "语义滤镜"));
    const lenses = [
      ["all", "全部"],
      ["call", "主业务链"],
      ["composite", "组合总控"],
      ["foundation", "公共底座"],
    ];
    if (gitOverlay && Object.keys(gitOverlay.rooms || {}).length) {
      lenses.push(["git", `最近提交 (${Object.keys(gitOverlay.rooms).length})`]);
    }
    lenses.forEach(([key, label]) => {
      const p = el("button", "pill" + (activeLens === key ? " is-active" : "") + (key === "git" ? " is-git" : ""), label);
      p.type = "button";
      p.onclick = () => { activeLens = key; render(); };
      lensGroup.append(p);
    });
    strip.append(lensGroup, el("span", "strip-sep"));

    const routeBtn = el("button", "pill" + (routeMode ? " is-active" : ""), routeMode ? "退出寻路" : "两点寻路");
    routeBtn.type = "button";
    routeBtn.onclick = () => { routeMode = !routeMode; routeStart = null; routeEnd = null; activeRoute = null; render(); };
    strip.append(routeBtn, el("span", "strip-sep"));

    const depthGroup = el("div", "strip-group");
    depthGroup.append(el("span", "strip-label", "密度"));
    [["map", "紧凑地图"], ["read", "舒展阅读"]].forEach(([key, label]) => {
      const p = el("button", "pill" + (readingDepth === key ? " is-active" : ""), label);
      p.type = "button";
      p.onclick = () => { readingDepth = key; render(); };
      depthGroup.append(p);
    });
    strip.append(depthGroup);
    section.append(strip);

    // 控制条 2：预设轨迹
    const demos = data.demoTraces && typeof data.demoTraces === "object" ? Object.keys(data.demoTraces) : [];
    if (demos.length || traceRecords.length) {
      const tbar = el("div", "control-strip");
      tbar.append(el("span", "strip-label", "点亮轨迹"));
      demos.forEach((caseName) => {
        const rt = data.demoTraces[caseName];
        const isFail = rt && rt.status && !["completed", "passed", "ok", "succeeded"].includes(rt.status);
        const btn = el("button", "pill" + (isFail ? " is-danger" : "") + (traceMeta && traceMeta.caseKey === caseName ? " is-active" : ""), DEMO_LABELS[caseName] || caseName);
        btn.type = "button";
        btn.onclick = () => loadDemoTrace(caseName);
        tbar.append(btn);
      });
      if (traceRecords.length) {
        const clr = el("button", "pill", "关闭轨迹高亮");
        clr.type = "button";
        clr.onclick = clearTrace;
        tbar.append(clr);
      }
      section.append(tbar);
    }

    // 提示横幅
    if (routeMode) {
      const b = el("div", "banner is-route");
      if (!routeStart) b.append(el("span", "", "两点寻路：请点击【起点房间】。"));
      else if (!routeEnd) b.append(el("span", "", `起点已选【${routeStart} ${rooms.get(routeStart)?.name || ""}】，请继续点击【终点房间】。`));
      else if (activeRoute?.unreachable) b.append(el("span", "", `${routeStart} → ${routeEnd} 无有向依赖路径。`));
      else if (activeRoute) b.append(el("span", "", `真实调用路径（${activeRoute.edges.length} 跳）：${activeRoute.nodes.map((id) => `${id} ${rooms.get(id)?.name || ""}`).join(" → ")}`));
      const rst = el("button", "pill", "重选");
      rst.onclick = () => { routeStart = null; routeEnd = null; activeRoute = null; render(); };
      b.append(rst);
      section.append(b);
    }
    if (activeLens === "git" && gitOverlay) {
      section.append(append(el("div", "banner is-git"), el("span", "", `Git 最近提交 [${gitOverlay.commit}] ${gitOverlay.subject}（影响 ${Object.keys(gitOverlay.rooms || {}).length} 间房）`)));
    }
    if (traceInfo) {
      const isFail = !!traceInfo.rootFailRoom;
      const tb = el("div", "banner " + (isFail ? "is-fail" : "is-ok"));
      const lbl = traceMeta ? traceMeta.label : "运行轨迹";
      if (isFail) {
        const fr = rooms.get(traceInfo.rootFailRoom);
        tb.append(el("span", "", `轨迹【${lbl}】卡在「${traceInfo.rootFailRoom} ${fr ? fr.name : ""}」—— ${traceInfo.rootFailMsg}`));
        const goBtn = el("button", "btn ghost", "查看出错房护照");
        goBtn.onclick = () => { openPassport(traceInfo.rootFailRoom); render(); };
        tb.append(goBtn);
      } else {
        tb.append(el("span", "", `轨迹【${lbl}】全部通过（共 ${traceRecords.length} 个房间事件）。`));
      }
      section.append(tb);
    }

    // 更宽敞的大画幅几何：重型模块（如 18 房的 R0）自动升级为双子列平衡排版，大幅压低整图高度！
    const isMap = readingDepth === "map";
    const colCount = Math.max(1, data.tree.length);
    const padOuter = 24;
    const HEADER_H = isMap ? 50 : 92;
    const LEAF_H = isMap ? 56 : 104;
    const CHILD_GAP = isMap ? 14 : 22;
    const PAD_IN = 16;
    const SUB_GAP = 16;
    const colGap = colCount <= 2 ? 128 : 112;
    const baseColW = colCount === 1 ? 760 : colCount === 2 ? 460 : 356;

    function measure(node, depth = 0) {
      const kids = orderedChildren(node);
      if (!kids.length) return { node, h: LEAF_H, w: baseColW, kids: [], twoCol: null };
      const mk = kids.map((k) => measure(k, depth + 1));
      if (depth === 0 && countSubtreeRooms(node) >= 9 && mk.length >= 3) {
        const split = splitIntoTwoSubCols(mk, CHILD_GAP);
        const subW = Math.round(baseColW * 0.94);
        return { node, h: HEADER_H + split.height + PAD_IN, w: subW * 2 + PAD_IN * 2 + SUB_GAP, subW, kids: mk, twoCol: split };
      }
      const innerH = mk.reduce((s, k) => s + k.h, 0) + Math.max(0, mk.length - 1) * CHILD_GAP;
      return { node, h: HEADER_H + innerH + PAD_IN, w: baseColW, kids: mk, twoCol: null };
    }

    const cols = data.tree.map((n) => measure(n, 0));
    const colX = [];
    const colWidths = [];
    let runX = padOuter;
    cols.forEach((c) => {
      colX.push(runX);
      colWidths.push(c.w);
      runX += c.w + colGap;
    });
    const totalW = runX - colGap + padOuter;

    // 预检是否存在需要走顶部高速通道的跨列连线（仅焦点/寻路或小项目画跨列线，大项目静息态保持极净清爽）
    const isDenseRepo = data.rooms.length > 14;
    const colOfRoom = new Map();
    const markCol = (m, ci) => { if (m.node.room_id) colOfRoom.set(m.node.room_id, ci); m.kids.forEach((k) => markCol(k, ci)); };
    cols.forEach((c, ci) => markCol(c, ci));
    let hasSkipColEdge = false;
    if (activeRoute?.edges?.length) {
      hasSkipColEdge = activeRoute.edges.some((e) => Math.abs((colOfRoom.get(e.from) ?? 0) - (colOfRoom.get(e.to) ?? 0)) > 1);
    } else if (reachInfo?.edges?.length) {
      hasSkipColEdge = reachInfo.edges.some((e) => Math.abs((colOfRoom.get(e.from) ?? 0) - (colOfRoom.get(e.to) ?? 0)) > 1);
    } else if (!isDenseRepo) {
      data.rooms.forEach((r) => {
        (outEdges.get(r.id) || []).forEach((e) => {
          const cf = colOfRoom.get(e.from), ct = colOfRoom.get(e.to);
          if (cf !== undefined && ct !== undefined && Math.abs(cf - ct) > 1) hasSkipColEdge = true;
        });
      });
    }

    const topLaneH = hasSkipColEdge ? 52 : 8;
    const maxColH = Math.max(...cols.map((c) => c.h), 260);
    const topOffset = topLaneH + 10;
    const totalH = topOffset + maxColH + 22;

    const svg = svgEl("svg", { class: "arch-svg", viewBox: `0 0 ${totalW} ${totalH}`, role: "img", "aria-label": "项目全景结构图" });
    if (diagramZoom !== 1.0) {
      svg.style.width = `${Math.round(diagramZoom * 100)}%`;
    }
    addArrowDefs(svg);

    const pals = THEMES[currentTheme] || THEMES.dark;
    const boxRects = new Map();
    const allBoxList = [];

    function resolveRoomVisual(room, base) {
      let fill = base.fill, stroke = base.stroke, sw = base.sw, opacity = 1, badgeText = null, badgeFill = null, badgeColor = "#fff";
      if (!matchesLens(room)) opacity = 0.22;

      if (activeLens === "git" && gitOverlay?.rooms && own(gitOverlay.rooms, room.id)) {
        const g = gitOverlay.rooms[room.id];
        stroke = "#fbbf24"; sw = 2.4; badgeText = g.label; badgeFill = "#fbbf24"; badgeColor = "#1a1200";
      }
      if (reachInfo && !routeNodeSet) {
        if (room.id === focusedRoomId) {
          stroke = "#38bdf8"; sw = 3; opacity = 1; badgeText = "当前焦点"; badgeFill = "#38bdf8"; badgeColor = "#04131f";
        } else if (reachInfo.up.has(room.id)) {
          stroke = "#a78bfa"; sw = 2.2; opacity = 1; badgeText = "上游调用"; badgeFill = "#a78bfa"; badgeColor = "#120826";
        } else if (reachInfo.down.has(room.id)) {
          stroke = "#34d399"; sw = 2.2; opacity = 1; badgeText = "下游依赖"; badgeFill = "#34d399"; badgeColor = "#042016";
        } else opacity = 0.22;
      }
      if (routeNodeSet) {
        const idx = activeRoute.nodes.indexOf(room.id);
        if (idx !== -1) {
          stroke = "#38bdf8"; sw = 3; opacity = 1;
          badgeText = idx === 0 ? "起点 ①" : idx === activeRoute.nodes.length - 1 ? `终点 ${idx + 1}` : `第 ${idx + 1} 跳`;
          badgeFill = "#38bdf8"; badgeColor = "#04131f";
        } else opacity = 0.18;
      } else if (routeMode && routeStart === room.id) {
        stroke = "#38bdf8"; sw = 3; opacity = 1; badgeText = "起点"; badgeFill = "#38bdf8"; badgeColor = "#04131f";
      }
      if (traceInfo) {
        const st = traceInfo.statusMap.get(room.id);
        if (!st) {
          opacity = 0.25; badgeText = "未经过";
          badgeFill = currentTheme === "dark" ? "#1e293b" : "#e2e8f0";
          badgeColor = currentTheme === "dark" ? "#94a3b8" : "#64748b";
        } else if (st.kind === "fail") {
          stroke = "#f87171"; sw = 3; opacity = 1; badgeText = "✕ 卡在这里"; badgeFill = "#dc2626"; badgeColor = "#fff";
        } else if (st.kind === "prop") {
          stroke = "#fbbf24"; sw = 2.4; opacity = 1; badgeText = "↑ 传回错误"; badgeFill = "#d97706"; badgeColor = "#fff";
        } else {
          stroke = "#34d399"; sw = 2.2; opacity = 1; badgeText = st.visits > 1 ? `✓ ×${st.visits}` : "✓ 通过"; badgeFill = "#059669"; badgeColor = "#fff";
        }
      }
      return { fill, stroke, sw, opacity, badgeText, badgeFill, badgeColor };
    }

    const boxLayer = svgEl("g");
    const edgeLayer = svgEl("g");
    const labelLayer = svgEl("g");
    svg.append(boxLayer, edgeLayer, labelLayer);

    // 卡片三行独立排版：Row1(ID徽章 + 右上角状态徽章) / Row2(标题) / Row3(2行折行摘要) —— 彻底杜绝标题与标签打架！
    function drawBox(parentEl, mNode, x, y, w, colIdx, depth, stepNo = null) {
      const node = mNode.node;
      const room = node.room_id ? rooms.get(node.room_id) : null;
      const pal = pals[colIdx % pals.length];
      const isLeaf = mNode.kids.length === 0;
      const base = {
        fill: depth === 0 ? pal.bg : isLeaf ? pal.leafFill : (currentTheme === "dark" ? "#142033" : "#ffffff"),
        stroke: depth === 0 ? pal.stroke : isLeaf ? pal.accent : pal.innerStroke,
        sw: depth === 0 || isLeaf ? 1.7 : 1.4,
      };
      const vis = room ? resolveRoomVisual(room, base) : { ...base, opacity: 1, badgeText: null };

      const g = svgEl("g", room ? { class: "svg-room", tabindex: "0", role: "button", "aria-label": `${room.id} ${room.name}` } : {});
      if (vis.opacity < 1) g.setAttribute("opacity", String(vis.opacity));

      if (room) {
        const onClick = (ev) => {
          ev.stopPropagation();
          if (routeMode) {
            if (!routeStart || routeEnd) { routeStart = room.id; routeEnd = null; activeRoute = null; }
            else { routeEnd = room.id; activeRoute = findDirectedRoute(routeStart, routeEnd); }
            render();
            return;
          }
          openPassport(room.id);
          render();
        };
        g.addEventListener("click", onClick);
        g.addEventListener("dblclick", (ev) => { ev.stopPropagation(); window.location.hash = routeRoom(room.id); });
        g.addEventListener("keydown", (ev) => { if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); onClick(ev); } });
      }

      g.append(svgEl("rect", {
        x, y, width: w, height: mNode.h, rx: depth === 0 ? 14 : 10,
        fill: vis.fill, stroke: vis.stroke, "stroke-width": vis.sw,
      }));

      if (!room) {
        // 顶层纯模块容器标题
        g.append(svgEl("text", { x: x + 16, y: y + (isMap ? 30 : 34), fill: pal.accent, "font-size": 15, "font-weight": "800" }, node.name));
        if (!isMap) {
          g.append(svgEl("text", { x: x + 16, y: y + 56, fill: pal.sub, "font-size": 11.5 }, `目录：${node.path}/`));
        }
      } else if (isMap) {
        // 紧凑地图模式：ID + 标题左侧，徽章右侧，精确算宽不撞车
        const badgeW = vis.badgeText ? Math.max(54, visualWidthPx(vis.badgeText, 10) + 16) : 0;
        const availUnits = Math.max(8, Math.floor((w - 28 - badgeW - 8) / 7.5));
        const label = wrapVisualLines(`${room.id}  ${room.name}`, availUnits, 1)[0] || room.name;
        g.append(svgEl("text", { x: x + 14, y: y + 34, fill: pal.text, "font-size": 13.5, "font-weight": "700" }, label));
        if (vis.badgeText) {
          const bx = x + w - 10 - badgeW;
          g.append(svgEl("rect", { x: bx, y: y + 18, width: badgeW, height: 21, rx: 10.5, fill: vis.badgeFill }));
          g.append(svgEl("text", { x: bx + badgeW / 2, y: y + 32, "text-anchor": "middle", fill: vis.badgeColor, "font-size": 10, "font-weight": "700" }, vis.badgeText));
        }
      } else {
        // 舒展阅读模式：独立元数据顶行 + 独立标题行 + 2 行摘要（零撞车！）
        const idTag = stepNo ? `${room.id} · 第${stepNo}步` : room.id;
        const idW = Math.max(36, visualWidthPx(idTag, 10.5) + 14);
        g.append(svgEl("rect", {
          x: x + 14, y: y + 11, width: idW, height: 20, rx: 6,
          fill: currentTheme === "dark" ? "rgba(255,255,255,0.08)" : "rgba(15,23,42,0.07)",
        }));
        g.append(svgEl("text", {
          x: x + 14 + idW / 2, y: y + 25, "text-anchor": "middle",
          fill: pal.accent, "font-size": 10.5, "font-weight": "800",
        }, idTag));

        if (vis.badgeText) {
          const bw = Math.max(56, visualWidthPx(vis.badgeText, 10.5) + 16);
          const bx = x + w - 12 - bw;
          g.append(svgEl("rect", { x: bx, y: y + 11, width: bw, height: 20, rx: 10, fill: vis.badgeFill }));
          g.append(svgEl("text", { x: bx + bw / 2, y: y + 25, "text-anchor": "middle", fill: vis.badgeColor, "font-size": 10.2, "font-weight": "700" }, vis.badgeText));
        }

        // Row 2: 完整标题行（独享整行宽度）
        g.append(svgEl("text", { x: x + 14, y: y + 53, fill: pal.text, "font-size": 15, "font-weight": "800" }, room.name));

        // Row 3: 2 行摘要（严格折行在 w - 28 内）
        const sumUnits = Math.max(18, Math.floor((w - 28) / 6.2));
        const sumLines = wrapVisualLines(room.summary, sumUnits, 2);
        sumLines.forEach((line, li) => {
          g.append(svgEl("text", { x: x + 14, y: y + 73 + li * 17, fill: pal.sub, "font-size": 11.6 }, line));
        });
      }

      if (room) {
        const rect = { x, y, w, h: mNode.h, colIdx, isLeaf };
        boxRects.set(room.id, rect);
        if (isLeaf) allBoxList.push(rect);
      }

      if (mNode.twoCol) {
        const subW = mNode.subW || Math.floor((w - PAD_IN * 2 - SUB_GAP) / 2);
        let ly = y + HEADER_H;
        mNode.twoCol.left.forEach((kid) => {
          drawBox(g, kid, x + PAD_IN, ly, subW, colIdx, depth + 1, null);
          ly += kid.h + CHILD_GAP;
        });
        let ry = y + HEADER_H;
        mNode.twoCol.right.forEach((kid) => {
          drawBox(g, kid, x + PAD_IN + subW + SUB_GAP, ry, subW, colIdx, depth + 1, null);
          ry += kid.h + CHILD_GAP;
        });
      } else {
        let curY = y + HEADER_H;
        // 仅对子级复合房间（或小工程顶层组合房）标序与画向下工序箭头；大工程顶层总模块（B0/C0/R0）内部是并行子系统，不画假顺序箭头
        const isSequentialPipeline = room && (depth >= 1 || !isDenseRepo);
        mNode.kids.forEach((kid, idx) => {
          const kidStep = isSequentialPipeline && mNode.kids.length > 1 ? idx + 1 : null;
          drawBox(g, kid, x + PAD_IN, curY, w - PAD_IN * 2, colIdx, depth + 1, kidStep);
          if (isSequentialPipeline && idx < mNode.kids.length - 1) {
            const mx = x + w / 2;
            g.append(svgEl("path", {
              d: `M ${mx} ${curY + kid.h + 2} L ${mx} ${curY + kid.h + CHILD_GAP - 5}`,
              stroke: pal.accent, "stroke-width": 1.8, fill: "none", "marker-end": pal.arrow,
              class: liveMotion ? "edge-live" : "",
            }));
          }
          curY += kid.h + CHILD_GAP;
        });
      }
      parentEl.append(g);
    }

    cols.forEach((col, idx) => {
      drawBox(boxLayer, col, colX[idx], topOffset, colWidths[idx], idx, 0);
    });

    // 判断是否为父子包含关系（父容器已把子房包在里面，不画多余外绕线挡标签）
    function isParentChild(a, b) {
      const ra = rooms.get(a), rb = rooms.get(b);
      return (rb && rb.parent_room_id === a) || (ra && ra.parent_room_id === b);
    }

    let edgesToDraw = [];
    if (activeRoute?.edges?.length) {
      edgesToDraw = activeRoute.edges
        .filter((e) => !isParentChild(e.from, e.to))
        .map((e, i) => ({ ...e, color: "#38bdf8", marker: "url(#arrow-cyan)", animated: true, label: `${i + 1}. ${wrapVisualLines(e.what, 16, 1)[0]}` }));
    } else if (reachInfo?.edges?.length) {
      const seen = new Set();
      reachInfo.edges.forEach((e) => {
        if (isParentChild(e.from, e.to)) return;
        const key = `${e.from}->${e.to}`;
        if (seen.has(key)) return;
        seen.add(key);
        const isUp = e.role === "upstream";
        edgesToDraw.push({
          ...e,
          color: isUp ? "#a78bfa" : "#34d399",
          marker: isUp ? "url(#arrow-violet)" : "url(#arrow-emerald)",
          animated: true,
          label: e.direct ? `${e.from}→${e.to}` : "",
        });
      });
    } else {
      const seen = new Set();
      data.rooms.forEach((r) => {
        (outEdges.get(r.id) || []).forEach((e) => {
          if (isParentChild(e.from, e.to)) return;
          const rf = boxRects.get(e.from), rt = boxRects.get(e.to);
          if (!rf || !rt) return;
          // 超过 14 间房的大工程：静息态只画相邻列的主业务 call 连线，彻底杜绝蜘蛛网；点任意房间即亮全部上下游！
          if (isDenseRepo && (e.kind === "data" || Math.abs(rf.colIdx - rt.colIdx) !== 1)) return;
          if (activeLens === "call" && e.kind === "data") return;
          const key = `${e.from}->${e.to}`;
          if (seen.has(key)) return;
          seen.add(key);
          edgesToDraw.push({
            ...e,
            color: e.kind === "data" ? "#64748b" : "#38bdf8",
            marker: e.kind === "data" ? "url(#arrow-slate)" : "url(#arrow-cyan)",
            dashed: e.kind === "data",
            animated: liveMotion && e.kind !== "data",
            label: "",
          });
        });
      });
    }

    // 走廊避让路由 + 严格防重叠标签放置器
    const placedLabels = [];
    function placeLabelUnobstructed(cx, cy, text, color) {
      if (!text) return;
      const pw = Math.max(54, visualWidthPx(text, 10.5) + 16);
      const ph = 21;
      const offsets = [0, -26, 26, -52, 52, -78, 78, -104, 104];
      let chosen = null;
      for (const dy of offsets) {
        const cand = { x: Math.max(8, Math.min(totalW - pw - 8, cx - pw / 2)), y: Math.max(6, Math.min(totalH - ph - 6, cy - ph / 2 + dy)), w: pw, h: ph };
        const hitsBox = allBoxList.some((b) => rectsOverlap(cand, b, 5));
        const hitsLabel = placedLabels.some((l) => rectsOverlap(cand, l, 4));
        if (!hitsBox && !hitsLabel) { chosen = cand; break; }
      }
      if (!chosen) {
        // 兜底放到顶部高速通道
        for (let tx = padOuter; tx < totalW - pw; tx += pw + 10) {
          const cand = { x: tx, y: 12, w: pw, h: ph };
          if (!placedLabels.some((l) => rectsOverlap(cand, l, 4))) { chosen = cand; break; }
        }
      }
      if (!chosen) return;
      placedLabels.push(chosen);
      labelLayer.append(svgEl("rect", {
        x: chosen.x, y: chosen.y, width: chosen.w, height: chosen.h, rx: 10.5,
        fill: currentTheme === "dark" ? "#0e1726" : "#ffffff", stroke: color, "stroke-width": 1.2,
      }));
      labelLayer.append(svgEl("text", {
        x: chosen.x + chosen.w / 2, y: chosen.y + 14, "text-anchor": "middle",
        fill: color, "font-size": 10.2, "font-weight": "700",
      }, text));
    }

    let topBusLane = 0;
    edgesToDraw.forEach((e, idx) => {
      const rf = boxRects.get(e.from), rt = boxRects.get(e.to);
      if (!rf || !rt) return;
      const colDiff = Math.abs(rf.colIdx - rt.colIdx);
      let d, lx, ly;

      if (colDiff === 0) {
        // 同列兄弟或双子列跨侧连线
        const sameSubCol = Math.abs(rf.x - rt.x) < 60;
        if (sameSubCol) {
          const goDown = rf.y < rt.y;
          const sx = rf.x + rf.w / 2;
          const sy = goDown ? rf.y + rf.h : rf.y;
          const tx = rt.x + rt.w / 2;
          const ty = goDown ? rt.y - 4 : rt.y + rt.h + 4;
          d = `M ${sx} ${sy} L ${tx} ${ty}`;
          lx = rf.x + rf.w + 26;
          ly = (sy + ty) / 2;
        } else {
          const goRight = rf.x < rt.x;
          const sx = goRight ? rf.x + rf.w : rf.x;
          const tx = goRight ? rt.x : rt.x + rt.w;
          const sy = rf.y + Math.min(44, rf.h / 2);
          const ty = rt.y + Math.min(44, rt.h / 2);
          const midX = (sx + tx) / 2;
          d = `M ${sx} ${sy} C ${midX} ${sy}, ${midX} ${ty}, ${tx + (goRight ? -4 : 4)} ${ty}`;
          lx = midX;
          ly = (sy + ty) / 2;
        }
      } else if (colDiff === 1) {
        // 相邻两列：走动态宽度专属空白走廊，标签落在走廊正中（绝不压房间！）
        const goRight = rf.colIdx < rt.colIdx;
        const leftColIdx = Math.min(rf.colIdx, rt.colIdx);
        const corridorX = colX[leftColIdx] + colWidths[leftColIdx] + colGap / 2;
        const sx = goRight ? rf.x + rf.w : rf.x;
        const tx = goRight ? rt.x : rt.x + rt.w;
        const sy = rf.y + Math.min(48, rf.h / 2) + ((idx % 3) - 1) * 10;
        const ty = rt.y + Math.min(48, rt.h / 2) + ((idx % 3) - 1) * 10;
        d = `M ${sx} ${sy} C ${corridorX} ${sy}, ${corridorX} ${ty}, ${tx + (goRight ? -4 : 4)} ${ty}`;
        lx = corridorX;
        ly = (sy + ty) / 2;
      } else {
        // 跨列（如 Col 0 ↔ Col 2）：走顶部专属高速通道，完全绕开中间列！
        const laneY = 18 + (topBusLane++ % 2) * 18;
        const sx = rf.x + rf.w / 2;
        const tx = rt.x + rt.w / 2;
        d = `M ${sx} ${rf.y} L ${sx} ${laneY} L ${tx} ${laneY} L ${tx} ${rt.y - 4}`;
        lx = (sx + tx) / 2;
        ly = laneY;
      }

      const gEdge = svgEl("g");
      gEdge.append(svgEl("title", {}, `${e.from} → ${e.to}：${e.what || ""}${e.when ? "（" + e.when + "）" : ""}`));
      const attrs = {
        d, stroke: e.color, "stroke-width": e.animated ? 2.2 : 1.5,
        fill: "none", "marker-end": e.marker, opacity: e.dashed ? 0.58 : 0.92,
      };
      if (e.dashed) attrs["stroke-dasharray"] = "5 4";
      if (e.animated) attrs.class = "edge-live";
      gEdge.append(svgEl("path", attrs));
      edgeLayer.append(gEdge);

      if (e.label) placeLabelUnobstructed(lx, ly, e.label, e.color);
    });

    const wrap = el("div", "diagram-wrap");
    wrap.append(svg);
    section.append(wrap);
    return section;
  }

  /* === 8. 小房间详情页专属：本地上下游业务流图 === */
  function buildLocalFlowSvg(room) {
    const ins = inEdges.get(room.id) || [];
    const outs = outEdges.get(room.id) || [];
    const pals = THEMES[currentTheme] || THEMES.dark;
    const node = roomNodes.get(room.id);
    const pal = pals[(node ? rootIndexByPath.get(node.path) || 0 : 0) % pals.length];

    const leftW = 210, centerW = 280, rightW = 210, gap = 74, pad = 20;
    const rowH = 54, rowGap = 12;
    const rowsN = Math.max(1, ins.length, outs.length);
    const totalW = pad * 2 + leftW + gap + centerW + gap + rightW;
    const totalH = Math.max(150, rowsN * rowH + Math.max(0, rowsN - 1) * rowGap + 56);

    const svg = svgEl("svg", { class: "local-flow-svg", viewBox: `0 0 ${totalW} ${totalH}` });
    addArrowDefs(svg);
    const leftX = pad, centerX = pad + leftW + gap, rightX = centerX + centerW + gap;
    const centerH = 92, centerY = Math.round((totalH - centerH) / 2) + 10;
    const centerMidY = centerY + centerH / 2;

    svg.append(
      svgEl("text", { x: leftX + leftW / 2, y: 18, "text-anchor": "middle", fill: pal.sub, "font-size": 12, "font-weight": "700" }, `上游谁来叫它（${ins.length}）`),
      svgEl("text", { x: centerX + centerW / 2, y: 18, "text-anchor": "middle", fill: pal.accent, "font-size": 12, "font-weight": "800" }, "当前房间"),
      svgEl("text", { x: rightX + rightW / 2, y: 18, "text-anchor": "middle", fill: pal.sub, "font-size": 12, "font-weight": "700" }, `下游继续交给谁（${outs.length}）`)
    );

    // 中心当前房间
    svg.append(svgEl("rect", { x: centerX, y: centerY, width: centerW, height: centerH, rx: 12, fill: pal.leafFill, stroke: pal.accent, "stroke-width": 2.4 }));
    svg.append(svgEl("text", { x: centerX + 14, y: centerY + 28, fill: pal.text, "font-size": 15, "font-weight": "800" }, `${room.id}  ${room.name}`));
    wrapVisualLines(room.summary, 32, 2).forEach((ln, li) => {
      svg.append(svgEl("text", { x: centerX + 14, y: centerY + 50 + li * 17, fill: pal.sub, "font-size": 11.5 }, ln));
    });

    // 左侧上游
    const lBlockH = Math.max(1, ins.length) * rowH + Math.max(0, ins.length - 1) * rowGap;
    const lStartY = Math.round((totalH - lBlockH) / 2) + 10;
    if (!ins.length) {
      svg.append(svgEl("rect", { x: leftX, y: lStartY, width: leftW, height: rowH, rx: 9, fill: "none", stroke: pal.innerStroke, "stroke-dasharray": "4 3" }));
      svg.append(svgEl("text", { x: leftX + leftW / 2, y: lStartY + 32, "text-anchor": "middle", fill: pal.sub, "font-size": 12.5 }, "外部入口 / 顶层触发"));
      svg.append(svgEl("path", { d: `M ${leftX + leftW} ${lStartY + rowH / 2} L ${centerX - 5} ${centerMidY}`, stroke: pal.accent, "stroke-width": 1.8, fill: "none", "marker-end": pal.arrow }));
    } else {
      ins.forEach((e, i) => {
        const y = lStartY + i * (rowH + rowGap);
        const src = rooms.get(e.from);
        const g = svgEl("g", { class: "svg-room" });
        g.onclick = () => { window.location.hash = routeRoom(e.from); };
        g.append(svgEl("rect", { x: leftX, y, width: leftW, height: rowH, rx: 9, fill: currentTheme === "dark" ? "#1b1a36" : "#f3f0ff", stroke: "#a78bfa", "stroke-width": 1.5 }));
        g.append(svgEl("text", { x: leftX + 12, y: y + 22, fill: pal.text, "font-size": 12.8, "font-weight": "700" }, `${e.from}  ${src ? src.name : ""}`));
        g.append(svgEl("text", { x: leftX + 12, y: y + 40, fill: pal.sub, "font-size": 10.8 }, wrapVisualLines(e.what || e.when, 26, 1)[0] || ""));
        svg.append(g);
        const ym = y + rowH / 2;
        svg.append(svgEl("path", { d: `M ${leftX + leftW} ${ym} C ${leftX + leftW + 34} ${ym}, ${centerX - 34} ${centerMidY}, ${centerX - 5} ${centerMidY}`, stroke: "#a78bfa", "stroke-width": 1.8, fill: "none", "marker-end": "url(#arrow-violet)" }));
      });
    }

    // 右侧下游
    const rBlockH = Math.max(1, outs.length) * rowH + Math.max(0, outs.length - 1) * rowGap;
    const rStartY = Math.round((totalH - rBlockH) / 2) + 10;
    if (!outs.length) {
      svg.append(svgEl("rect", { x: rightX, y: rStartY, width: rightW, height: rowH, rx: 9, fill: "none", stroke: pal.innerStroke, "stroke-dasharray": "4 3" }));
      svg.append(svgEl("text", { x: rightX + rightW / 2, y: rStartY + 32, "text-anchor": "middle", fill: pal.sub, "font-size": 12.5 }, "直接返回结果给调用方"));
      svg.append(svgEl("path", { d: `M ${centerX + centerW} ${centerMidY} L ${rightX - 5} ${rStartY + rowH / 2}`, stroke: "#7b91ab", "stroke-width": 1.6, fill: "none", "marker-end": "url(#arrow-slate)" }));
    } else {
      outs.forEach((e, i) => {
        const y = rStartY + i * (rowH + rowGap);
        const dst = rooms.get(e.to);
        const g = svgEl("g", { class: "svg-room" });
        g.onclick = () => { window.location.hash = routeRoom(e.to); };
        g.append(svgEl("rect", { x: rightX, y, width: rightW, height: rowH, rx: 9, fill: currentTheme === "dark" ? "#102c27" : "#ecfdf5", stroke: "#34d399", "stroke-width": 1.5 }));
        g.append(svgEl("text", { x: rightX + 12, y: y + 22, fill: pal.text, "font-size": 12.8, "font-weight": "700" }, `${e.to}  ${dst ? dst.name : ""}`));
        g.append(svgEl("text", { x: rightX + 12, y: y + 40, fill: pal.sub, "font-size": 10.8 }, wrapVisualLines(e.what || e.when, 26, 1)[0] || ""));
        svg.append(g);
        const ym = y + rowH / 2;
        svg.append(svgEl("path", { d: `M ${centerX + centerW} ${centerMidY} C ${centerX + centerW + 34} ${centerMidY}, ${rightX - 34} ${ym}, ${rightX - 5} ${ym}`, stroke: "#34d399", "stroke-width": 1.8, fill: "none", "marker-end": "url(#arrow-emerald)" }));
      });
    }

    const card = el("section", "local-flow-card");
    card.append(el("h2", "", "这个房间怎么和左右协作（点击邻接房间直接跳转）"), svg);
    return card;
  }

  /* === 9. 左侧房间树与快照 === */
  function renderTree(selectedPath = null) {
    const traceInfo = analyzeTrace();
    const container = $("tree");
    container.replaceChildren();
    function branch(list) {
      const ul = el("ul", "tree-list");
      list.forEach((node) => {
        const li = el("li");
        const row = el("div", "tree-row");
        const kids = node.children || [];
        if (kids.length) {
          const t = el("button", "tree-toggle", expanded.has(node.path) ? "▾" : "▸");
          t.type = "button";
          t.onclick = () => { expanded.has(node.path) ? expanded.delete(node.path) : expanded.add(node.path); renderTree(selectedPath); };
          row.append(t);
        } else row.append(el("span", "tree-spacer"));
        const room = rooms.get(node.room_id);
        const a = link("", room ? routeRoom(room.id) : routeDirectory(node.path), "tree-link");
        if (traceInfo && room && traceInfo.statusMap.has(room.id)) {
          const k = traceInfo.statusMap.get(room.id).kind;
          a.append(el("span", "tree-dot " + (k === "fail" ? "tree-dot-fail" : k === "prop" ? "tree-dot-prop" : "tree-dot-ok")));
        }
        if (room) a.append(el("span", "tree-id", room.id));
        a.append(el("span", "", room ? room.name : node.name));
        if (selectedPath === node.path || (room && focusedRoomId === room.id)) a.setAttribute("aria-current", "page");
        row.append(a);
        li.append(row);
        if (kids.length && expanded.has(node.path)) li.append(branch(kids));
        ul.append(li);
      });
      return ul;
    }
    container.append(branch(data.tree));
  }

  function renderSnapshot() {
    const box = $("snapshot");
    box.replaceChildren();
    const c = data.stats || {};
    box.append(note(`共 ${data.tree.length} 大模块 / ${data.rooms.length} 间房 / ${c.files || 0} 个文件`, "small muted"));
    if (gitOverlay?.commit) box.append(note(`Git: ${gitOverlay.commit}`, "small muted"));
    if (data.generated_at) box.append(note(`快照：${data.generated_at}`, "small muted"));
  }

  /* === 10. 首页视图与房间详情视图 === */
  function showHome() {
    const content = $("content");
    content.replaceChildren();
    content.append(el("p", "eyebrow", config.eyebrow || data.tree.map((n) => n.name).join(" → ")));
    content.append(el("h1", "", config.title || data.project_name || "项目结构全景"));
    content.append(note(config.intro || "", "summary"));

    // 全景图放最显眼核心位置（旅程条放下方或紧凑一行，避免把大图挤到折叠线以下）
    content.append(buildOverviewDiagram());

    const journey = Array.isArray(config.journey) ? config.journey.filter((j) => j && rooms.has(j.room_id)) : [];
    if (journey.length) {
      const stripCard = el("section", "card");
      stripCard.append(el("h2", "", "一次运行怎么走完（按顺序点着看定位与护照）"));
      const strip = el("div", "journey-strip");
      journey.forEach((item) => {
        const btn = el("button", "journey-step");
        btn.type = "button"; btn.style.textAlign = "left"; btn.style.cursor = "pointer";
        btn.append(el("span", "journey-num", item.step || ""), el("span", "journey-title", item.title || rooms.get(item.room_id).name), el("span", "journey-desc", item.desc || ""));
        btn.onclick = () => { openPassport(item.room_id); render(); };
        strip.append(btn);
      });
      stripCard.append(strip);
      content.append(stripCard);
    }

    const rootNotes = data.rootNotes || [];
    if (rootNotes.length) {
      const sec = el("section", "card");
      sec.append(el("h2", "", "为什么分成这些房间（ARCHITECTURE.md）"));
      rootNotes.forEach((f) => {
        const d = el("details");
        d.append(el("summary", "", `展开阅读 ${f.name}`), renderMarkdown(f.text));
        sec.append(d);
      });
      content.append(sec);
    }
  }

  function readableFiles(files, kind) {
    const codeExts = /\.(py|js|mjs|ts|tsx|jsx|go|rs|java|c|cpp|h|html|css)$/i;
    const prio = (f) => {
      const n = f.name.split("/").pop();
      const pref = (kind === "docs" && /^(room\.md|房间说明\.md)$/.test(n))
        || (kind === "code" && /^(impl|实际)\./.test(n))
        || (kind === "connections" && /^(entry|入口)\./.test(n));
      return [!f.text.trim(), !pref, !(kind === "docs" ? n.endsWith(".md") : codeExts.test(n))].map(Number);
    };
    return [...files].sort((a, b) => {
      const la = prio(a), lb = prio(b);
      for (let i = 0; i < la.length; i++) if (la[i] !== lb[i]) return la[i] - lb[i];
      return a.name.localeCompare(b.name);
    });
  }

  function filesView(room, kind) {
    const files = readableFiles((room.files && room.files[kind]) || [], kind);
    const box = el("section");
    if (!files.length) return append(box, note("暂无文件。", "muted"));
    const tools = el("div", "file-tools");
    const sel = el("select", "file-picker");
    files.forEach((f, i) => { const opt = el("option", "", f.name); opt.value = String(i); sel.append(opt); });
    const openRaw = link("打开原文件", "#", "btn ghost");
    openRaw.target = "_blank";
    tools.append(sel, openRaw);
    const pathEl = note("", "path");
    const holder = el("div");
    function update() {
      const f = files[Number(sel.value) || 0];
      pathEl.textContent = f.path;
      const href = safeFileLink(f.path);
      if (href) openRaw.href = href;
      holder.replaceChildren(kind === "docs" ? renderMarkdown(f.text) : append(el("pre"), el("code", "", f.text)));
    }
    sel.onchange = update;
    box.append(tools, pathEl, holder);
    update();
    return box;
  }

  function showRoom(room, tab) {
    const content = $("content");
    const node = roomNodes.get(room.id);
    content.replaceChildren();

    const bc = el("nav", "breadcrumb");
    bc.append(link("← 返回全景图", "#home"));
    ancestors(node).forEach((a) => {
      const r = rooms.get(a.room_id);
      bc.append(el("span", "", "/"), r ? link(`${r.id} ${r.name}`, routeRoom(r.id)) : el("span", "", a.name));
    });
    content.append(bc);

    const head = el("div", "title-row");
    head.append(el("span", "badge badge-accent", room.id), el("h1", "", room.name), badge(room.status));
    if (gitOverlay?.rooms && own(gitOverlay.rooms, room.id)) {
      head.append(el("span", "badge badge-git", gitOverlay.rooms[room.id].label));
    }
    const locateOverviewBtn = link("在全览图中定位并高亮链路 ↗", "#" + new URLSearchParams({ focus: room.id, reach: "both" }).toString(), "btn ghost");
    head.append(locateOverviewBtn);
    content.append(head, note(room.summary, "summary"), note(room.path, "path"));

    // 核心升级：小房间详情页顶部双栏 Hero —— 左「你在全览图的哪个部位」+ 右「它是干嘛的 & 为什么拆」
    const hero = el("section", "room-hero");
    const leftCard = el("div", "room-hero-card");
    leftCard.append(el("h2", "", "📍 你在全览图的哪个部位"), buildLocationBlock(room, (id) => { window.location.hash = routeRoom(id); }));

    const rightCard = el("div", "room-hero-card");
    rightCard.append(el("h2", "", "🧭 这间房干嘛的 & 分工边界"), buildRoleExplainList(room));
    hero.append(leftCard, rightCard);
    content.append(hero);

    // 上下游业务接力图
    content.append(buildLocalFlowSvg(room));

    // 三格内容 Tabs（说明 / 连接 / 代码）
    const tabs = el("div", "tabs");
    Object.entries(TABS).forEach(([k, label]) => {
      const b = el("button", "tab", label);
      b.type = "button";
      b.setAttribute("aria-selected", String(k === tab));
      b.onclick = () => { window.location.hash = routeRoom(room.id, k); };
      tabs.append(b);
    });
    const panel = el("section", "tab-panel");
    if (tab === "connections") {
      const flow = el("div", "conn-flow");
      const cIn = el("div", "conn-col");
      const ins = inEdges.get(room.id) || [];
      cIn.append(el("h3", "", `谁会调用这里（${ins.length}）`));
      ins.forEach((e) => {
        const card = el("div", "edge");
        card.append(append(el("div", "edge-top"), link(`${e.from} ${rooms.get(e.from)?.name || ""}`, routeRoom(e.from)), el("span", "badge", e.kind === "data" ? "底座" : "调用")), el("p", "edge-what", e.what));
        cIn.append(card);
      });
      const cOut = el("div", "conn-col");
      const outs = outEdges.get(room.id) || [];
      cOut.append(el("h3", "", `它会调用谁（${outs.length}）`));
      outs.forEach((e) => {
        const card = el("div", "edge");
        card.append(append(el("div", "edge-top"), link(`${e.to} ${rooms.get(e.to)?.name || ""}`, routeRoom(e.to)), el("span", "badge", e.kind === "data" ? "底座" : "调用")), el("p", "edge-what", e.what));
        cOut.append(card);
      });
      flow.append(cIn, el("div", "io-arrow", "➜"), cOut);
      panel.append(flow, filesView(room, "connections"));
    } else {
      panel.append(filesView(room, tab));
    }
    content.append(tabs, panel);
  }

  /* === 11. 路由与主渲染 === */
  function render() {
    const params = new URLSearchParams(window.location.hash.slice(1));
    const roomId = params.get("room");
    const focusParam = params.get("focus");
    if (focusParam && rooms.has(focusParam) && !roomId && focusedRoomId !== focusParam) {
      if (["both", "upstream", "downstream"].includes(params.get("reach"))) reachDir = params.get("reach");
      openPassport(focusParam);
    }
    selectedRoomId = roomId;
    let selectedPath = null;
    if (roomId && rooms.has(roomId)) {
      const room = rooms.get(roomId);
      const node = roomNodes.get(roomId);
      selectedPath = node?.path;
      expandAncestors(node);
      if ($("passport")) $("passport").hidden = true;
      syncLayoutClasses();
      showRoom(room, own(TABS, params.get("tab")) ? params.get("tab") : "docs");
      document.title = `${room.id} ${room.name} · ${config.title || "全景"}`;
    } else {
      syncLayoutClasses();
      showHome();
      document.title = config.title || "项目结构全景";
    }
    renderTree(selectedPath);
  }

  /* === 12. 轨迹与搜索交互 === */
  function toggleTrace(open) {
    $("trace-panel").hidden = !open;
    $("trace-toggle").setAttribute("aria-expanded", String(open));
  }
  function showTrace(trace, fileName, caseKey = null) {
    traceRecords = trace.events;
    traceMeta = { label: DEMO_LABELS[caseKey] || fileName, caseKey };
    const c = $("trace-content");
    c.replaceChildren(note(`来源：${fileName}`, "path"));
    traceRecords.slice(0, TRACE_PAGE_SIZE).forEach((ev, idx) => {
      const d = el("details", "trace-event");
      d.append(el("summary", "", `${idx + 1}. ${ev.roomId} ${ev.roomName || rooms.get(ev.roomId)?.name || ""} · ${ev.state}`), append(el("pre"), el("code", "", JSON.stringify(ev.raw, null, 2))));
      c.append(d);
    });
    render();
  }
  function loadDemoTrace(caseName) {
    const rawTrace = data.demoTraces && data.demoTraces[caseName];
    if (!rawTrace) return;
    showTrace(window.RoomTraceParser.normalize(rawTrace), `traces/${caseName}/trace.json`, caseName);
  }
  function clearTrace() {
    traceRecords = []; traceMeta = null; $("trace-content").replaceChildren(); render();
  }

  const searchInput = $("room-search");
  const searchDrop = $("search-results");
  function updateSearch() {
    const q = (searchInput.value || "").trim().toLowerCase();
    if (!q) { searchDrop.hidden = true; return; }
    const hits = data.rooms.filter((r) => `${r.id} ${r.name} ${r.path} ${r.summary}`.toLowerCase().includes(q)).slice(0, 8);
    searchDrop.replaceChildren();
    if (!hits.length) searchDrop.append(note("没有匹配的房间", "small muted"));
    else hits.forEach((r, idx) => {
      const b = el("button", "search-item" + (idx === 0 ? " is-selected" : ""));
      b.type = "button";
      b.append(append(el("div", "search-item-head"), el("span", "", `${r.id}  ${r.name}`), el("span", "small muted", r.path)), el("span", "search-item-sub", r.summary));
      b.onclick = () => { searchInput.value = ""; searchDrop.hidden = true; if (selectedRoomId) window.location.hash = "#home"; openPassport(r.id); render(); };
      searchDrop.append(b);
    });
    searchDrop.hidden = false;
  }
  searchInput.addEventListener("input", updateSearch);
  searchInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { const first = searchDrop.querySelector(".search-item"); if (first) first.click(); }
    else if (e.key === "Escape") { searchInput.value = ""; searchDrop.hidden = true; searchInput.blur(); }
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "/" && document.activeElement !== searchInput) { e.preventDefault(); searchInput.focus(); }
    else if (e.key === "Escape") {
      if (!searchDrop.hidden) { searchDrop.hidden = true; return; }
      if (diagramExpanded) { diagramExpanded = false; render(); return; }
      if (focusedRoomId) closePassport();
      if (routeMode) { routeMode = false; routeStart = null; routeEnd = null; activeRoute = null; render(); }
    }
  });

  $("sidebar-toggle").onclick = () => { sidebarCollapsed = !sidebarCollapsed; syncLayoutClasses(); };
  $("theme-toggle").onclick = () => { applyTheme(currentTheme === "dark" ? "light" : "dark"); render(); };
  $("motion-toggle").onclick = () => { applyMotion(!liveMotion); render(); };
  $("trace-toggle").onclick = () => toggleTrace($("trace-panel").hidden);
  $("trace-close").onclick = () => toggleTrace(false);
  $("collapse-all").onclick = () => { expanded.clear(); renderTree(null); };
  $("trace-file").addEventListener("change", async (e) => {
    const file = e.target.files[0]; if (!file) return;
    const v = ++traceVersion;
    try {
      const parsed = JSON.parse((await file.text()).replace(/^\uFEFF/, ""));
      if (v !== traceVersion) return;
      showTrace(window.RoomTraceParser.normalize(parsed), file.name, null);
    } catch (err) { $("trace-feedback").textContent = `读取失败：${err.message}`; }
  });

  window.addEventListener("hashchange", render);
  renderSnapshot();
  render();
})();
