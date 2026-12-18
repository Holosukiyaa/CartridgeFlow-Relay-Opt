/* R5 客户运行台 · 两层房间化前端总装入口（引导仪表盘 → 专属实例房间）
 * 职责：唯一持有运行台 IPC / HTTP 桥与 SSE 实时事件流，装配：
 * 1) 开始页「引导与仪表盘」（总览健康、快速按卡带新建房间、进入任意实例房间、可呼出全局总控 AI）
 * 2) 「专属实例房间」（本实例实况与产出 / 房间内嵌原料与素材仓 / 预设排程与看门狗复盘 Loop / 日志 + 本房专属 AI 管家）
 * 3) 无头模式产物归档页与 AI 索引，零业务写死代码，严格守住 R5 安全只读边界。 */
(function (global) {
  'use strict';

  const singlePort = typeof require === 'function'
    ? require('../single_run_ui/ports/entry.js')
    : global.CFRuntimeSingle;
  const instancesPort = typeof require === 'function'
    ? require('../instances_ui/ports/entry.js')
    : global.CFRuntimeInstances;

  const $ = (id) => document.getElementById(id);
  const PREVIEW = typeof location !== 'undefined' && new URLSearchParams(location.search).get('preview') === '1';
  const THEME_KEY = 'cf.runtime.theme.v1';
  const WEB_TOKEN_KEY = 'cf.runtime.web_token.v1';
  const IS_WEB_HEADLESS = !global.__TAURI__?.core?.invoke && typeof global.fetch === 'function' && typeof location !== 'undefined' && /^https?:/.test(location.protocol);

  const STATES = {
    running: '执行中',
    succeeded: '已完成',
    failed: '执行失败',
    cancelled: '已取消',
    rejected: '被准入拦截',
    unknown: '状态未知（已停止）'
  };
  const STEP_STATES = {
    not_started: '待执行',
    running: '执行中',
    succeeded: '已完成',
    failed: '失败',
    unknown: '未知'
  };
  const INST_STATES = {
    active: '值班中',
    paused: '已暂停',
    needs_attention: '待确认'
  };
  const ORIGIN_LABELS = {
    official_blog: '官方一手',
    github_repo: 'GitHub 开源',
    arxiv_paper: 'arXiv 论文',
    hf_paper: 'HF 论文',
    community_post: '社区原帖',
    article: '深度报道'
  };
  const ERRORS = {
    'operation.denied': '当前角色无权执行该操作',
    'input.invalid': '表单输入不符合卡带或策略要求',
    'card.changed': '卡带文件与已批准摘要不一致',
    'run.card_changed': '卡带文件与已批准摘要不一致',
    'run.busy': '当前已有另一轮任务正在执行',
    'instance.busy': '当前实例已有在途轮次正在执行，请等待本轮结束',
    'run.inputs': '运行输入不符合卡带契约要求',
    'run.timeout': '步骤执行超过授权超时上限',
    'run.tool': '外部工具返回业务失败',
    'run.unavailable': '运行暂不可用',
    'run.denied': '工具未在本机授权绑定中放行',
    'steward.boundary_denied': '已被宿主硬权限闸门拦截（越出实例管家边界）',
    'steward.unknown_guard': '上一轮结果未知，管家禁止自动重放'
  };

  function el(tag, text = '', cls = '') {
    const n = document.createElement(tag);
    if (text) n.textContent = text;
    if (cls) n.className = cls;
    return n;
  }

  function getWebToken() {
    try {
      const fromUrl = new URLSearchParams(location.search).get('token');
      if (fromUrl) {
        sessionStorage.setItem(WEB_TOKEN_KEY, fromUrl);
        return fromUrl;
      }
      return sessionStorage.getItem(WEB_TOKEN_KEY) || '';
    } catch { return ''; }
  }

  function webHeaders(extra = {}) {
    const h = Object.assign({}, extra);
    const tok = getWebToken();
    if (tok) h['Authorization'] = `Bearer ${tok}`;
    return h;
  }

  function authQuery(prefix = '?') {
    const tok = getWebToken();
    return tok ? `${prefix}token=${encodeURIComponent(tok)}` : '';
  }

  async function apiJson(path, options = {}) {
    const resp = await global.fetch(path, {
      method: options.method || 'GET',
      headers: webHeaders(options.body ? { 'Content-Type': 'application/json' } : {}),
      body: options.body ? JSON.stringify(options.body) : undefined
    });
    const data = await resp.json().catch(() => ({ code: 'operation.failed' }));
    if (!resp.ok) throw data;
    return data;
  }

  function request(payload) {
    if (typeof global.__CF_RUNTIME_TRANSPORT__ === 'function') {
      return global.__CF_RUNTIME_TRANSPORT__(payload);
    }
    if (global.__TAURI__?.core?.invoke) {
      return global.__TAURI__.core.invoke('desktop_request', { request: payload });
    }
    if (IS_WEB_HEADLESS) {
      return apiJson('/api/desktop_request', { method: 'POST', body: payload });
    }
    return Promise.reject({ code: 'operation.denied', message: '请通过桌面端 relay-runtime 或无头服务打开客户运行台。' });
  }

  function errorText(error) {
    const code = /^[a-z][a-z0-9_.-]{0,79}$/.test(error?.code || '') ? error.code : 'operation.failed';
    return `${code} · ${ERRORS[code] || '操作未确认，请刷新核查'}`;
  }

  function fmtBytes(n) {
    const num = Number(n || 0);
    if (num >= 1024 ** 3) return `${(num / 1024 ** 3).toFixed(2)} GB`;
    if (num >= 1024 ** 2) return `${(num / 1024 ** 2).toFixed(1)} MB`;
    if (num >= 1024) return `${(num / 1024).toFixed(1)} KB`;
    return `${num} B`;
  }

  function fmtDuration(sec) {
    const s = Math.max(0, Math.round(Number(sec || 0)));
    const m = Math.floor(s / 60);
    const rem = s % 60;
    return `${String(m).padStart(2, '0')}:${String(rem).padStart(2, '0')}`;
  }

  function basenameOf(val) {
    if (typeof val !== 'string') return '';
    return val.replace(/\\/g, '/').split('/').pop() || '';
  }

  function escHtml(s) {
    return String(s || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function renderMaterialMarkdownHtml(md) {
    let src = String(md || '').replace(/\r\n/g, '\n');
    let out = '';
    const inline = (line) => escHtml(line)
      .replace(/`([^`]+)`/g, '<code>$1</code>')
      .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
      .replace(/\*([^*]+)\*/g, '<em>$1</em>');
    const fm = src.match(/^---\n([\s\S]*?)\n---\n?/);
    if (fm) {
      src = src.slice(fm[0].length);
      const fmLines = fm[1].split('\n');
      const pairs = [];
      for (let k = 0; k < fmLines.length; k++) {
        const m = fmLines[k].match(/^([A-Za-z0-9_-]+):\s*(.*)$/);
        if (!m) continue;
        let val = m[2].trim();
        if (val === '>-' || val === '>' || val === '|-' || val === '|') {
          const cont = [];
          while (k + 1 < fmLines.length && /^\s+/.test(fmLines[k + 1])) cont.push(fmLines[++k].trim());
          val = cont.join(' ');
        }
        val = val.replace(/^["']|["']$/g, '');
        if (val) pairs.push(`<span class="rm-fm-item"><strong>${escHtml(m[1])}：</strong>${escHtml(val)}</span>`);
      }
      if (pairs.length) out += `<div class="rm-frontmatter">${pairs.join('')}</div>`;
    }
    const lines = src.split('\n');
    let i = 0;
    const isSep = (l) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$/.test(l);
    const splitRow = (l) => l.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map((c) => c.trim());
    while (i < lines.length) {
      const line = lines[i];
      if (!line.trim()) { i++; continue; }
      if (/^\s*```/.test(line)) {
        const cl = []; i++;
        while (i < lines.length && !/^\s*```/.test(lines[i])) { cl.push(lines[i]); i++; }
        i++;
        out += `<pre><code>${escHtml(cl.join('\n'))}</code></pre>`;
        continue;
      }
      if (/^\s*(?:-{3,}|\*{3,})\s*$/.test(line)) { out += '<hr>'; i++; continue; }
      const hm = line.match(/^(#{1,4})\s+(.*)$/);
      if (hm) { out += `<h${hm[1].length}>${inline(hm[2].trim())}</h${hm[1].length}>`; i++; continue; }
      if (line.includes('|') && i + 1 < lines.length && isSep(lines[i + 1])) {
        const headers = splitRow(line); i += 2;
        const rows = [];
        while (i < lines.length && lines[i].includes('|') && lines[i].trim()) { rows.push(splitRow(lines[i])); i++; }
        out += '<div class="rm-table-wrap"><table><thead><tr>'
          + headers.map((h) => `<th>${inline(h)}</th>`).join('')
          + '</tr></thead><tbody>'
          + rows.map((r) => '<tr>' + headers.map((_, ci) => `<td>${inline(r[ci] || '')}</td>`).join('') + '</tr>').join('')
          + '</tbody></table></div>';
        continue;
      }
      if (/^\s*>\s?/.test(line)) {
        const q = [];
        while (i < lines.length && /^\s*>\s?/.test(lines[i])) { q.push(lines[i].replace(/^\s*>\s?/, '')); i++; }
        out += `<blockquote><p>${q.map(inline).join('<br>')}</p></blockquote>`;
        continue;
      }
      if (/^\s*[-*•]\s+/.test(line)) {
        const its = [];
        while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i])) { its.push(lines[i].replace(/^\s*[-*•]\s+/, '')); i++; }
        out += `<ul>${its.map((it) => `<li>${inline(it)}</li>`).join('')}</ul>`;
        continue;
      }
      const om = line.match(/^\s*(\d+)\.\s+/);
      if (om) {
        const start = Number(om[1]) || 1;
        const its = [];
        while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) { its.push(lines[i].replace(/^\s*\d+\.\s+/, '')); i++; }
        out += `<ol start="${start}">${its.map((it) => `<li>${inline(it)}</li>`).join('')}</ol>`;
        continue;
      }
      out += `<p>${inline(line)}</p>`;
      i++;
    }
    return out;
  }

  function renderMaterialJsonCards(parent, content) {
    try {
      const parsed = JSON.parse(content || '{}');
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        parent.append(el('pre', JSON.stringify(parsed, null, 2), 'rm-raw-pre'));
        return;
      }
      const grid = el('div', '', 'rm-json-grid');
      Object.entries(parsed).forEach(([k, v]) => {
        const isWide = Array.isArray(v) || (v && typeof v === 'object');
        const card = el('div', '', `rm-json-card${isWide ? ' is-wide' : ''}`);
        card.append(el('div', k, 'rm-jc-key'));
        if (Array.isArray(v)) {
          const box = el('div', '', 'rm-jc-list');
          v.forEach((item) => {
            if (item && typeof item === 'object' && !Array.isArray(item)) {
              const row = el('div', '', 'rm-jc-kv-row');
              Object.entries(item).forEach(([ok, ov]) => {
                const p = el('span', '', 'rm-jc-kv-pair');
                p.append(el('em', `${ok}:`), el('strong', typeof ov === 'object' && ov !== null ? JSON.stringify(ov) : String(ov ?? '')));
                row.append(p);
              });
              box.append(row);
            } else {
              box.append(el('div', String(item ?? ''), 'rm-jc-kv-row'));
            }
          });
          card.append(box);
        } else if (v && typeof v === 'object') {
          const box = el('div', '', 'rm-jc-list');
          Object.entries(v).forEach(([ok, ov]) => {
            const row = el('div', '', 'rm-jc-kv-row');
            const p = el('span', '', 'rm-jc-kv-pair');
            p.append(el('em', `${ok}:`), el('strong', typeof ov === 'object' && ov !== null ? JSON.stringify(ov) : String(ov ?? '')));
            row.append(p);
            box.append(row);
          });
          card.append(box);
        } else {
          card.append(el('div', String(v ?? ''), 'rm-jc-val'));
        }
        grid.append(card);
      });
      parent.append(grid);
    } catch {
      parent.append(el('pre', content || '', 'rm-raw-pre'));
    }
  }

  function mountRuntimeDesk() {
    // 核心顶层路由：'dashboard'（引导+仪表盘） | 'room'（专属实例房间） | 'artifacts'（无头产物归档）
    let currentScreen = 'dashboard';
    let cards = [];
    let instancesCache = [];
    let selectedInstanceId = null;
    let currentInstDetail = null;
    let dashFilter = 'all';

    // 左侧 AI 管家柱状态：首页与房间保持一致，默认展开（与设计台完全一致的空间感，随时可收起/拉宽/全屏）
    let fleetDockOpen = true;
    let roomDockOpen = true;
    let fullscreenDock = null; // null | 'fleet' | 'room'

    // 房间内分页与过滤
    let roomSubTab = 'overview'; // overview | materials | config | logs | ext
    let selectedRoundId = null;
    const roundMediaCache = new Map();
    const dashThumbCache = {};
    const dashMediaCache = {};
    let lightboxToken = null;
    let instMemFilter = 'all';
    let instMemQuery = '';
    let instLogFilter = 'all';
    let instShowAllLogs = false;
    let deleteConfirmPending = false;
    let deleteConfirmTimer = null;

    // 房间内嵌原料与素材仓状态（完全属于当前实例房间）
    let roomVaultSummaries = [];
    let roomMatState = null;

    // 表单草稿状态
    let instCreateFields = [];
    let instCreatePresetId = null;
    let instHotFields = [];
    let instHotPresetId = null;

    // 弹窗原料浏览器状态（参数旁一键预览）
    let activeMaterialState = null;

    // 管家引擎配置状态
    let stewardEngineMeta = { config: null, provider_presets: [], agent_drivers: [] };
    let seDraftMode = 'api_direct';
    let seDraftDriverId = 'antigravity';

    // 跨实例共享数据仓余粮缓存与零命令行环境体检状态
    let supplyChainCache = { by_card: {}, shared_stores: [] };
    let lastNowEpoch = 0;
    let envHealthState = null;

    // 无头模式扩展状态
    let headlessEnabled = false;
    let mountedExtensions = [];
    let cardFlows = {};
    let activeVaultSpec = null;
    let activeExtSpec = null;
    let extRecordCount = 0;
    let mediaCache = null;
    let selectedArtifactId = null;
    let artifactCardFilter = '';
    let extFilter = { q: '', flag: '', used: '', evidence: '', origin_type: '', source: '', sort: 'heat' };
    let extAllExpanded = false;

    // 实时执行计时状态
    let activeInstId = null;
    let activeInstSteps = [];
    let activeRunStartedAt = 0;
    let activeRunStepText = '';
    let activeRunTimer = null;

    const showToast = (msg) => {
      const t = $('toast');
      if (!t) return;
      t.textContent = msg;
      t.classList.add('show');
      clearTimeout(showToast._t);
      showToast._t = setTimeout(() => t.classList.remove('show'), 2800);
    };

    function getCardById(cardId) {
      return cards.find((c) => c.id === cardId) || null;
    }

    function getCardExtension(cardId) {
      if (!cardId || !Array.isArray(mountedExtensions)) return null;
      return mountedExtensions.find((ext) => Array.isArray(ext.card_ids) && ext.card_ids.includes(cardId)) || null;
    }

    function getCardFlow(cardId) {
      if (!cardId || !cardFlows || typeof cardFlows !== 'object') return null;
      return cardFlows[cardId] || null;
    }

    function hideLiveBanner() {
      $('live-banner')?.classList.add('hidden');
    }

    function setLiveBanner(kind, text, actionButtons = []) {
      const bar = $('live-banner');
      if (!bar) return;
      bar.classList.remove('hidden');
      bar.dataset.banner = kind;
      $('live-spinner')?.classList.toggle('hidden', kind !== 'running');
      if ($('live-banner-text')) $('live-banner-text').textContent = text;
      if ($('live-banner-actions')) $('live-banner-actions').replaceChildren(...actionButtons);
    }

    function elapsedSecs() {
      return activeRunStartedAt ? Math.max(0, Math.floor((Date.now() - activeRunStartedAt) / 1000)) : 0;
    }

    function stopLiveTicker() {
      clearInterval(activeRunTimer);
      activeRunTimer = null;
    }

    function startLiveTicker(instId, label) {
      stopLiveTicker();
      activeInstId = instId;
      activeRunStartedAt = Date.now();
      activeRunStepText = '正在拉起卡带工具…';
      const tick = () => {
        const sec = elapsedSecs();
        const stepPart = activeRunStepText ? ` · ${activeRunStepText}` : '';
        const jumpBtns = [];
        if (currentScreen !== 'room' || selectedInstanceId !== instId) {
          const jb = el('button', '进入该房间查看', 'btn soft sm');
          jb.type = 'button';
          jb.addEventListener('click', () => void openInstanceRoom(instId, 'overview'));
          jumpBtns.push(jb);
        }
        setLiveBanner('running', `${label}执行中（已耗时 ${sec}s）${stepPart}`, jumpBtns);
        if (selectedInstanceId === instId) {
          if ($('inst-wake-btn')) $('inst-wake-btn').textContent = `执行中 (${sec}s)…`;
          const box = $('inst-live-box');
          if (box) {
            box.classList.remove('hidden');
            box.dataset.live = 'running';
            $('inst-live-spinner')?.classList.remove('hidden');
            if ($('inst-live-title')) $('inst-live-title').textContent = `本轮执行中（已耗时 ${sec}s）${stepPart}`;
          }
        }
      };
      tick();
      activeRunTimer = setInterval(tick, 1000);
    }

    function extractSummaryText(outputs) {
      if (!Array.isArray(outputs) || !outputs.length) return '';
      const preferred = outputs.find((o) => /摘要|summary|标题|headline/i.test(o.label || ''));
      if (preferred) return `${preferred.label}：${preferred.value}`;
      return outputs
        .filter((o) => !singlePort.isFilePathValue(o.value))
        .slice(0, 3)
        .map((o) => `${o.label} ${o.value}`)
        .join(' · ') || outputs.slice(0, 2).map((o) => `${o.label}：${basenameOf(String(o.value)) || o.value}`).join(' · ');
    }

    // ==================== 侧边 AI 管家柱与顶层双屏切换 ====================
    function syncDockClasses() {
      const fDock = $('fleet-dock');
      const rDock = $('room-steward-dock');
      const fFs = fullscreenDock === 'fleet' && currentScreen === 'dashboard';
      const rFs = fullscreenDock === 'room' && currentScreen === 'room';
      if (fDock) {
        fDock.classList.toggle('is-collapsed', !fleetDockOpen && !fFs);
        fDock.classList.toggle('is-fullscreen', fFs);
      }
      if (rDock) {
        rDock.classList.toggle('is-collapsed', !roomDockOpen && !rFs);
        rDock.classList.toggle('is-fullscreen', rFs);
      }

      $('dash-fleet-toggle')?.classList.toggle('hidden', fleetDockOpen || fFs);
      $('room-steward-toggle')?.classList.toggle('hidden', roomDockOpen || rFs);

      document.querySelectorAll('.sd-expand-btn').forEach((btn) => {
        const tgt = btn.dataset.dockTarget;
        const isFs = fullscreenDock === tgt;
        if (global.CFIcons?.setBtn) {
          global.CFIcons.setBtn(btn, isFs ? 'minimize' : 'maximize', '', { size: 13 });
        }
        btn.title = isFs ? '退出全屏' : '全屏展开';
      });
    }

    function syncScreenVisibility() {
      const isDash = currentScreen === 'dashboard';
      const isRoom = currentScreen === 'room';
      const isArt = currentScreen === 'artifacts';

      $('view-dashboard')?.classList.toggle('hidden', !isDash);
      $('view-room')?.classList.toggle('hidden', !isRoom);
      $('view-artifacts')?.classList.toggle('hidden', !isArt);

      if (fullscreenDock && ((fullscreenDock === 'fleet' && !isDash) || (fullscreenDock === 'room' && !isRoom))) {
        fullscreenDock = null;
      }
      syncDockClasses();
    }

    function openLightbox({ title, url, download_url, name, token }) {
      const mask = $('media-lightbox');
      const img = $('lb-img');
      if (!mask || !img || !url) return;
      lightboxToken = token || null;
      if ($('lb-title')) $('lb-title').textContent = title || name || '图片预览';
      img.src = url;
      img.alt = title || name || '';
      $('lb-reveal-btn')?.classList.toggle('hidden', !lightboxToken);
      const dl = $('lb-dl-btn');
      if (dl) {
        dl.classList.toggle('hidden', !download_url);
        if (download_url) { dl.href = download_url; dl.download = name || 'image.png'; }
      }
      mask.classList.remove('hidden');
    }

    function closeLightbox() {
      $('media-lightbox')?.classList.add('hidden');
      if ($('lb-img')) $('lb-img').src = '';
      lightboxToken = null;
    }

    async function revealMediaToken(token) {
      if (!token) return;
      try {
        const res = await request({ op: 'runtime_reveal_media', token });
        if (!res?.ok) showToast(res?.error || '无法打开文件目录');
      } catch (err) {
        showToast(errorText(err));
      }
    }

    async function hydrateDashboardThumbs(instances) {
      let changed = false;
      const jobs = (instances || []).map(async (inst) => {
        if (!inst?.id || dashMediaCache[inst.id]) return;
        const outs = Array.isArray(inst.last_succeeded_round?.outputs_summary) && inst.last_succeeded_round.outputs_summary.length
          ? inst.last_succeeded_round.outputs_summary
          : (Array.isArray(inst.last_outputs) ? inst.last_outputs : []);
        const mediaOuts = outs.filter((o) => typeof o?.value === 'string' && /\.(mp4|mov|webm|png|jpe?g|webp|gif)$/i.test(o.value.trim()));
        if (!mediaOuts.length) return;
        try {
          const res = await request({ op: 'runtime_resolve_media', outputs: mediaOuts });
          const items = Array.isArray(res?.items) ? res.items : [];
          const imgs = items.filter((i) => i.kind === 'image' && i.url);
          const hasVideo = items.some((i) => i.kind === 'video' && i.url);
          const cover = imgs.find((i) => /cover|封面/i.test(`${i.label || ''} ${i.name || ''}`)) || imgs[0] || null;
          const extras = imgs.filter((i) => i !== cover).map((i) => i.url);
          dashMediaCache[inst.id] = { cover: cover?.url || '', extras, hasVideo };
          if (cover?.url) dashThumbCache[inst.id] = cover.url;
          changed = true;
        } catch {}
      });
      await Promise.all(jobs);
      if (changed && currentScreen === 'dashboard') {
        instancesPort.renderDashboardRooms($('dash-room-grid'), $('inst-count-badge'), {
          instances: instancesCache,
          cards,
          INST_STATES,
          filter: dashFilter,
          thumbMap: dashThumbCache,
          supplyByCard: supplyChainCache?.by_card || {},
          nowEpoch: lastNowEpoch,
          onEnterRoom: (id) => void openInstanceRoom(id, 'overview'),
          onQuickWake: (inst) => void runInstanceWake(inst.id, inst.name),
          onCreateNew: () => openCreateInstModal(cards[0]?.id || null)
        });
        instancesPort.renderDashboardDeliverables($('dash-recent-grid'), $('dash-recent-section'), $('recent-count-badge'), {
          instances: instancesCache,
          cards,
          mediaMap: dashMediaCache,
          onPlayDeliverable: (instId, roundId) => void openInstanceRoom(instId, 'overview', roundId)
        });
      }
    }

    async function openDashboard() {
      currentScreen = 'dashboard';
      fullscreenDock = null;
      syncScreenVisibility();
      await refreshDashboard();
      if (IS_WEB_HEADLESS && typeof history !== 'undefined') {
        try { history.replaceState(null, '', `${location.pathname}${location.search}#dashboard`); } catch {}
      }
    }

    async function openInstanceRoom(instanceId, tab = 'overview', preferredRoundId = null) {
      if (!instanceId) return openDashboard();
      if (preferredRoundId) selectedRoundId = preferredRoundId;
      else if (selectedInstanceId !== instanceId) selectedRoundId = null;
      selectedInstanceId = instanceId;
      currentScreen = 'room';
      fullscreenDock = null;
      deleteConfirmPending = false;
      syncScreenVisibility();
      setRoomTab(tab);
      await loadInstanceRoom(instanceId);
      if (IS_WEB_HEADLESS && typeof history !== 'undefined') {
        try { history.replaceState(null, '', `${location.pathname}${location.search}#room/${encodeURIComponent(instanceId)}`); } catch {}
      }
    }

    async function openArtifactsScreen() {
      if (!headlessEnabled) return;
      currentScreen = 'artifacts';
      fullscreenDock = null;
      syncScreenVisibility();
      await refreshArtifactsVault();
    }

    // ==================== 通用只读原料渲染引擎（满屏单滚动条，零冗余盒子） ====================
    function renderMaterialExplorerInto(container, st, handlers) {
      if (!container || !st) return;
      container.replaceChildren();

      if (st.loading) {
        container.append(el('div', '正在加载仓库内容…', 'rm-empty'));
        return;
      }
      if (st.error) {
        container.append(el('div', st.error, 'rm-empty error-banner'));
        return;
      }

      // 1. SQLite 结构化数据原料库（支持鲜活库存统计与一键置顶必讲 / 剔除挑片）
      if (st.mode === 'datastore') {
        const probe = st.datastore || {};
        const wrap = el('div', '', 'rm-ds-wrap');
        const metaStrip = el('div', '', 'rm-ds-meta-strip');
        metaStrip.append(
          el('span', '总库存 '), el('strong', `${probe.main_rows ?? probe.total_rows ?? 0} 条`)
        );
        if (typeof probe.fresh_24h_unbroadcast === 'number') {
          metaStrip.append(
            el('span', '', 'rib-sep'),
            el('span', '24h鲜活待播 '), el('strong', `${probe.fresh_24h_unbroadcast} 条`, 'txt-ok'),
            el('span', '', 'rib-sep'),
            el('span', '待播合计 '), el('strong', `${probe.unbroadcast_count ?? 0} 条`)
          );
        }
        if ((probe.pinned_count || 0) > 0) {
          metaStrip.append(el('span', '', 'rib-sep'), el('span', `📌 必讲置顶 ${probe.pinned_count}`, 'mini-badge accent'));
        }
        if ((probe.aired_count || 0) > 0) {
          metaStrip.append(el('span', '', 'rib-sep'), el('span', `已播 ${probe.aired_count} 条`, 'muted'));
        }
        metaStrip.append(el('span', '', 'rib-sep'), el('span', fmtBytes(probe.size_bytes || 0), 'muted'));
        wrap.append(metaStrip);

        const allItems = Array.isArray(probe.recent_items) ? probe.recent_items : [];
        if (probe.is_curatable || allItems.length > 5) {
          const curBar = el('div', '', 'rm-ds-curate-bar');
          const curFilter = st.dsFilter || 'all';
          const seg = el('div', '', 'seg-mini compact');
          const fDefs = [
            ['all', `全部 (${allItems.length})`],
            ['fresh', '24h鲜活待播'],
            ['unbroadcast', '全部待播'],
            ['pinned', `📌 必讲 (${probe.pinned_count || 0})`],
            ['aired', '已播'],
            ['ignored', '已剔除']
          ];
          fDefs.forEach(([fk, flbl]) => {
            const fb = el('button', flbl, curFilter === fk ? 'active' : '');
            fb.type = 'button';
            fb.addEventListener('click', () => { st.dsFilter = fk; handlers.rerender?.(); });
            seg.append(fb);
          });
          const sInp = document.createElement('input');
          sInp.type = 'search';
          sInp.className = 'rr-search rm-ds-search';
          sInp.placeholder = '搜索标题、信源或要点…';
          sInp.value = st.dsQuery || '';
          sInp.addEventListener('input', () => {
            st.dsQuery = sInp.value;
            handlers.rerender?.();
            const cur = container.querySelector('.rm-ds-search');
            if (cur) { cur.focus(); cur.setSelectionRange(cur.value.length, cur.value.length); }
          });
          curBar.append(seg, sInp);
          wrap.append(curBar);
        }

        const q = String(st.dsQuery || '').trim().toLowerCase();
        const flt = st.dsFilter || 'all';
        const items = allItems.filter((it) => {
          const flag = it.editorial_flag || 'normal';
          const aired = Boolean(it.used_in_video);
          if (flt === 'fresh' && (aired || flag === 'ignored' || !it.is_fresh_24h)) return false;
          if (flt === 'unbroadcast' && (aired || flag === 'ignored')) return false;
          if (flt === 'pinned' && flag !== 'pinned') return false;
          if (flt === 'aired' && !aired) return false;
          if (flt === 'ignored' && flag !== 'ignored') return false;
          if (q && !`${it.title || ''} ${it.source || ''} ${it.summary || ''}`.toLowerCase().includes(q)) return false;
          return true;
        });

        if (!items.length) {
          wrap.append(el('div', allItems.length ? '当前筛选下没有匹配的素材条目。' : '数据仓目前为空，可运行采集实例持续入库。', 'rm-empty'));
        } else {
          const list = el('div', '', 'rm-ds-list');
          items.forEach((it) => {
            const flag = it.editorial_flag || 'normal';
            const aired = Boolean(it.used_in_video);
            let rowCls = 'rm-ds-item';
            if (flag === 'pinned') rowCls += ' is-pinned';
            if (flag === 'ignored') rowCls += ' is-ignored';
            if (aired) rowCls += ' is-aired';
            const row = el('div', '', rowCls);

            const top = el('div', '', 'rm-ds-item-top');
            const titleWrap = el('div', '', 'rm-ds-title-wrap');
            if (flag === 'pinned') titleWrap.append(el('span', '📌 必讲', 'mini-badge accent'));
            else if (flag === 'ignored') titleWrap.append(el('span', '已剔除', 'mini-badge muted'));
            else if (aired) titleWrap.append(el('span', `已播 · ${it.used_in_video}`, 'mini-badge muted'));
            else if (it.is_fresh_24h) titleWrap.append(el('span', '24h新料', 'mini-badge green'));

            if (it.url && /^https?:\/\//i.test(it.url)) {
              const a = el('a', it.title || '未命名条目', 'rm-ds-title-link');
              a.href = it.url;
              a.target = '_blank';
              a.rel = 'noopener noreferrer';
              titleWrap.append(a);
            } else {
              titleWrap.append(el('strong', it.title || '未命名条目'));
            }
            top.append(titleWrap);

            const rightCol = el('div', '', 'rm-ds-item-right');
            const meta = el('div', '', 'rm-ds-item-meta');
            if (it.source) meta.append(el('span', it.source, 'mini-badge accent'));
            if (it.value_score > 0) meta.append(el('span', `${it.value_score}分`, 'mini-badge muted'));
            if (it.has_screenshot) meta.append(el('span', '实拍图', 'mini-badge green'));
            if (typeof it.age_hours === 'number') meta.append(el('span', `${it.age_hours}h前`));
            else if (it.time) meta.append(el('span', it.time));
            rightCol.append(meta);

            if (probe.is_curatable && it.id && typeof handlers?.onCurateItem === 'function' && !aired) {
              const acts = el('div', '', 'rm-ds-curate-acts');
              const pinBtn = el('button', flag === 'pinned' ? '取消置顶' : '📌 置顶必讲', `btn xs ${flag === 'pinned' ? 'primary' : 'soft'}`);
              pinBtn.type = 'button';
              pinBtn.addEventListener('click', () => handlers.onCurateItem(it.id, flag === 'pinned' ? 'normal' : 'pinned'));

              const ignBtn = el('button', flag === 'ignored' ? '↺ 恢复' : '🚫 剔除', 'btn ghost xs');
              ignBtn.type = 'button';
              ignBtn.addEventListener('click', () => handlers.onCurateItem(it.id, flag === 'ignored' ? 'normal' : 'ignored'));

              acts.append(pinBtn, ignBtn);
              rightCol.append(acts);
            }
            top.append(rightCol);
            row.append(top);
            if (it.summary) row.append(el('p', it.summary));
            list.append(row);
          });
          wrap.append(list);
        }
        container.append(wrap);
        return;
      }

      // 2. 共享素材仓
      if (st.mode === 'media_vault') {
        const items = Array.isArray(st.items) ? st.items : [];
        const wrap = el('div', '', 'rm-ds-wrap');
        if (!items.length) {
          wrap.append(el('div', '共享素材仓暂无已归档素材。', 'rm-empty'));
        } else {
          const grid = el('div', '', 'rm-json-grid');
          items.forEach((it) => {
            const c = el('div', '', 'rm-json-card');
            c.append(
              el('div', it.category || 'asset', 'rm-jc-key'),
              el('div', it.name || it.id || '未命名素材', 'rm-jc-val'),
              el('div', it.prompt || it.note || it.rel_path || '', 'muted small-note')
            );
            grid.append(c);
          });
          wrap.append(grid);
        }
        container.append(wrap);
        return;
      }

      // 3. 可视化工作台提示
      if (st.mode === 'workbench' && (!Array.isArray(st.files) || !st.files.length)) {
        const wrap = el('div', '', 'rm-ds-wrap');
        const box = el('div', '', 'stage-empty');
        box.append(el('strong', st.title || '可视化工作台'), el('p', st.subtitle || '交互式可视化工作台'));
        if (st.workbenchUrl && headlessEnabled) {
          const openBtn = el('button', '打开工作台 ↗', 'btn primary sm');
          openBtn.type = 'button';
          openBtn.addEventListener('click', () => openVaultWorkbench({ id: st.vaultId, title: st.title, workbench_url: st.workbenchUrl }));
          box.append(openBtn);
        }
        wrap.append(box);
        container.append(wrap);
        return;
      }

      // 4. 双栏文档 / JSON 原料直读（左清单 + 右大屏渲染，严格单滚轮）
      const files = Array.isArray(st.files) ? st.files : [];
      const split = el('div', '', 'rm-split');

      const listCol = el('aside', '', 'rm-list-col');
      const sInp = document.createElement('input');
      sInp.type = 'search';
      sInp.className = 'rm-search';
      sInp.placeholder = `筛选文件 (${files.length})…`;
      sInp.value = st.q || '';
      sInp.addEventListener('input', () => {
        st.q = sInp.value;
        handlers.rerender();
        const cur = container.querySelector('.rm-search');
        if (cur) { cur.focus(); cur.setSelectionRange(cur.value.length, cur.value.length); }
      });
      listCol.append(sInp);

      const fList = el('div', '', 'rm-file-list');
      const q = String(st.q || '').trim().toLowerCase();
      const filtered = q ? files.filter((f) => `${f.title} ${f.rel_path} ${f.note || ''}`.toLowerCase().includes(q)) : files;
      if (!filtered.length) {
        fList.append(el('div', '暂无可读文件', 'rm-empty'));
      } else {
        filtered.forEach((f) => {
          const isAct = f.rel_path === st.activeRelPath;
          const btn = el('button', '', `rm-file-item${isAct ? ' active' : ''}`);
          btn.type = 'button';
          btn.append(el('strong', f.title || f.name), el('span', f.rel_path));
          btn.addEventListener('click', () => handlers.onSelectFile(f.rel_path));
          fList.append(btn);
        });
      }
      listCol.append(fList);

      const viewCol = el('section', '', 'rm-view-col');
      const af = st.activeFile || null;
      const vHead = el('div', '', 'rm-view-head');
      const vhL = el('div');
      vhL.append(el('strong', af?.title || af?.name || '点选左侧文件预览'), af?.rel_path ? el('span', af.rel_path, 'muted small-note') : el('span', ''));
      const vhR = el('div', '', 'actions-row');
      if (handlers.onPickFile && af) {
        const useBtn = el('button', handlers.pickLabel || '选用此文件', 'btn primary xs');
        useBtn.type = 'button';
        useBtn.addEventListener('click', () => handlers.onPickFile(af));
        vhR.append(useBtn);
      }
      const seg = el('div', '', 'seg-mini compact');
      const bPrev = el('button', '预览', st.viewMode !== 'raw' ? 'active' : '');
      bPrev.type = 'button';
      bPrev.addEventListener('click', () => { st.viewMode = 'preview'; handlers.rerender(); });
      const bRaw = el('button', '原文', st.viewMode === 'raw' ? 'active' : '');
      bRaw.type = 'button';
      bRaw.addEventListener('click', () => { st.viewMode = 'raw'; handlers.rerender(); });
      seg.append(bPrev, bRaw);
      vhR.append(seg);
      if (af?.content) vhR.append(singlePort.makeCopyButton(af.content, '复制', showToast));
      vHead.append(vhL, vhR);
      viewCol.append(vHead);

      const vBody = el('div', '', 'rm-view-body');
      if (st.fileLoading) {
        vBody.append(el('div', '正在加载…', 'rm-empty'));
      } else if (!af) {
        if (st.datastoreHint?.probe?.recent_items?.length) {
          const list = el('div', '', 'rm-ds-list');
          st.datastoreHint.probe.recent_items.slice(0, 12).forEach((it) => {
            const row = el('div', '', 'rm-ds-item');
            const top = el('div', '', 'rm-ds-item-top');
            top.append(el('strong', it.title || '未命名'), el('span', it.source || '', 'mini-badge accent'));
            row.append(top);
            if (it.summary) row.append(el('p', it.summary));
            list.append(row);
          });
          vBody.append(list);
        } else {
          vBody.append(el('div', '点击左侧文件阅读内容', 'rm-empty'));
        }
      } else if (st.viewMode === 'raw' || af.kind === 'text') {
        vBody.append(el('pre', af.content || '', 'rm-raw-pre'));
      } else if (af.kind === 'json') {
        renderMaterialJsonCards(vBody, af.content || '');
      } else {
        const art = el('article', '', 'rm-md');
        art.innerHTML = renderMaterialMarkdownHtml(af.content || '');
        vBody.append(art);
      }
      viewCol.append(vBody);

      split.append(listCol, viewCol);
      container.append(split);
    }

    // ==================== 房间内嵌素材仓切换 ====================
    function renderRoomVaultPills(card) {
      const box = $('room-vault-pills');
      if (!box) return;
      box.replaceChildren();
      const vaults = roomVaultSummaries.length ? roomVaultSummaries : (card?.attached_vaults || []);
      const pills = vaults.map((v) => ({
        id: v.id,
        kind: v.kind || 'docs_vault',
        title: v.title || v.id,
        subtitle: v.subtitle || '',
        item_count: v.item_count,
        isRawFiles: false
      }));
      const fileInp = (card?.inputs || []).find((inp) => singlePort.isPreviewableInput?.(card, inp, inp.default));
      if (fileInp) {
        pills.push({
          id: '__card_materials__',
          kind: 'docs_vault',
          title: '剧本 / JSON 原料',
          subtitle: fileInp.label || fileInp.key,
          inputKey: fileInp.key,
          isRawFiles: true
        });
      }

      if ($('room-vault-count')) $('room-vault-count').textContent = String(pills.length);

      if (!pills.length) {
        box.append(el('span', '本卡带无外挂素材仓', 'muted small-note'));
        if ($('room-materials-stage')) {
          $('room-materials-stage').replaceChildren(el('div', '本卡带无外挂素材仓，直接在「设置」页调整参数运行即可。', 'rm-empty'));
        }
        return;
      }

      const activeId = roomMatState?.pillId || pills[0].id;
      for (const p of pills) {
        const isAct = p.id === activeId;
        const btn = el('button', '', `room-vault-pill${isAct ? ' active' : ''}`);
        btn.type = 'button';
        const iconName = p.kind === 'datastore' ? 'database' : (p.kind === 'media_vault' ? 'layers' : 'book-open');
        if (global.CFIcons?.el) btn.append(global.CFIcons.el(iconName, { size: 13 }));
        btn.append(el('span', p.title));
        if (typeof p.item_count === 'number' && (p.item_count > 0 || p.kind !== 'workbench')) {
          btn.append(el('span', String(p.item_count), 'utab-cnt'));
        }
        btn.addEventListener('click', () => void openRoomMaterialPill(card, p));
        box.append(btn);
      }

      if (!roomMatState || roomMatState.cardId !== card.id || !pills.some((p) => p.id === roomMatState.pillId)) {
        void openRoomMaterialPill(card, pills[0]);
      } else {
        renderRoomMaterialStage(card);
      }
    }

    async function curateRoomVaultItem(card, vaultId, itemId, nextFlag) {
      if (!card || !vaultId || !itemId) return;
      try {
        const res = await request({
          op: 'runtime_vault_curate',
          card_id: card.id,
          vault_id: vaultId,
          item_id: Number(itemId),
          editorial_flag: nextFlag
        });
        if (!res?.ok) {
          showToast(res?.error || '挑片标记更新失败');
          return;
        }
        if (roomMatState && roomMatState.vaultId === vaultId) {
          roomMatState.datastore = res.datastore;
          renderRoomMaterialStage(card);
        }
        void refreshSupplyChain().then(() => {
          if (currentInstDetail?.instance) renderRoomTelemetryStrip(currentInstDetail.instance, currentInstDetail.memory);
        });
        const msgMap = {
          pinned: '📌 已标记为下期必讲置顶（排片时优先第 1 顺位入选）',
          ignored: '🚫 已从待播候选池剔除',
          normal: '↺ 已恢复为普通待播候选'
        };
        showToast(msgMap[nextFlag] || '挑片标记已更新');
      } catch (err) {
        showToast(errorText(err));
      }
    }

    function renderRoomMaterialStage(card) {
      const stage = $('room-materials-stage');
      if (!stage || !roomMatState) return;
      const fileInp = (card?.inputs || []).find((inp) => singlePort.isPreviewableInput?.(card, inp, inp.default));
      renderMaterialExplorerInto(stage, roomMatState, {
        rerender: () => renderRoomMaterialStage(card),
        onSelectFile: (relPath) => void selectRoomMaterialFile(card, relPath),
        onCurateItem: roomMatState.vaultId
          ? (itemId, nextFlag) => void curateRoomVaultItem(card, roomMatState.vaultId, itemId, nextFlag)
          : null,
        pickLabel: fileInp ? `✓ 选用此文件填入「${fileInp.label.slice(0, 10)}」` : null,
        onPickFile: fileInp ? (af) => {
          const targetPair = instHotFields.find(([inp]) => inp.key === fileInp.key);
          if (targetPair && targetPair[1]) {
            targetPair[1].value = af.name;
            targetPair[1].dispatchEvent(new Event('input'));
          }
          setRoomTab('config');
          showToast(`已将「${af.name}」填入下轮参数，点「保存热更新」即可生效`);
        } : null
      });
    }

    async function selectRoomMaterialFile(card, relPath) {
      if (!roomMatState) return;
      roomMatState.activeRelPath = relPath;
      roomMatState.fileLoading = true;
      renderRoomMaterialStage(card);
      try {
        const res = await request({
          op: 'runtime_vault_read',
          card_id: card.id,
          vault_id: roomMatState.vaultId || null,
          rel_path: relPath
        });
        if (!roomMatState || roomMatState.activeRelPath !== relPath) return;
        roomMatState.fileLoading = false;
        if (res?.ok) roomMatState.activeFile = res;
        else roomMatState.error = res?.error || '读取文件失败';
        renderRoomMaterialStage(card);
      } catch (err) {
        if (roomMatState) {
          roomMatState.fileLoading = false;
          roomMatState.error = errorText(err);
          renderRoomMaterialStage(card);
        }
      }
    }

    async function openRoomMaterialPill(card, pill) {
      if (!card || !pill) return;
      const flow = getCardFlow(card.id);
      const wbMatch = (flow?.attached_vaults || []).find((v) => v.id === pill.id && v.workbench_url);
      roomMatState = {
        cardId: card.id,
        pillId: pill.id,
        vaultId: pill.isRawFiles ? null : pill.id,
        title: pill.title,
        subtitle: pill.subtitle || '',
        mode: pill.kind || 'docs_vault',
        workbenchUrl: wbMatch?.workbench_url || null,
        loading: true,
        viewMode: 'preview',
        q: ''
      };
      const pillsBox = $('room-vault-pills');
      if (pillsBox) {
        [...pillsBox.querySelectorAll('.room-vault-pill')].forEach((b) => {
          b.classList.toggle('active', b.textContent.includes(pill.title));
        });
      }
      renderRoomMaterialStage(card);

      try {
        if (pill.isRawFiles) {
          const curVal = String(currentInstDetail?.instance?.active_inputs?.[pill.inputKey] || '').trim();
          const res = await request({ op: 'runtime_input_preview', card_id: card.id, input_key: pill.inputKey, value: curVal });
          roomMatState.loading = false;
          if (!res?.ok) {
            roomMatState.error = res?.error || '读取原料清单失败';
          } else {
            roomMatState.mode = 'docs_vault';
            roomMatState.files = res.available_files || [];
            roomMatState.datastoreHint = res.datastore_hint || null;
            if (res.matched_file?.rel_path) {
              roomMatState.activeFile = res.matched_file;
              roomMatState.activeRelPath = res.matched_file.rel_path;
            } else if (roomMatState.files.length) {
              void selectRoomMaterialFile(card, roomMatState.files[0].rel_path);
              return;
            }
          }
          renderRoomMaterialStage(card);
          return;
        }

        const res = await request({ op: 'runtime_vault_list', card_id: card.id, vault_id: pill.id });
        roomMatState.loading = false;
        if (!res?.ok) {
          roomMatState.error = res?.error || '读取仓库失败';
          renderRoomMaterialStage(card);
          return;
        }
        roomMatState.mode = res.kind || pill.kind || 'docs_vault';
        if (res.kind === 'datastore') {
          roomMatState.datastore = res.datastore;
        } else if (res.kind === 'media_vault') {
          roomMatState.items = res.items || [];
        } else {
          roomMatState.files = res.files || [];
          roomMatState.activeFile = res.active_file || null;
          roomMatState.activeRelPath = res.active_file?.rel_path || null;
        }
        renderRoomMaterialStage(card);
      } catch (err) {
        roomMatState.loading = false;
        roomMatState.error = errorText(err);
        renderRoomMaterialStage(card);
      }
    }

    async function refreshCurrentRoomVaults(card) {
      if (!card) { roomVaultSummaries = []; return; }
      try {
        const res = await request({ op: 'runtime_vault_list', card_id: card.id });
        roomVaultSummaries = (res?.ok && Array.isArray(res.vaults)) ? res.vaults : (card.attached_vaults || []);
      } catch {
        roomVaultSummaries = card.attached_vaults || [];
      }
      renderRoomVaultPills(card);
    }

    // ==================== 弹窗 6：参数旁一键快速预览/选用文件 ====================
    function closeMaterialModal() {
      $('runtime-material-modal')?.classList.add('hidden');
      activeMaterialState = null;
    }

    function renderMaterialModal() {
      const st = activeMaterialState;
      const body = $('rm-modal-body');
      if (!st || !body) return;
      if ($('rm-kind-pill')) $('rm-kind-pill').textContent = st.kindBadge || '只读原料预览';
      if ($('rm-modal-title')) $('rm-modal-title').textContent = st.title || '原料文件预览';
      if ($('rm-modal-sub')) $('rm-modal-sub').textContent = st.subtitle || '';
      renderMaterialExplorerInto(body, st, {
        rerender: renderMaterialModal,
        onSelectFile: (relPath) => void selectModalMaterialFile(relPath),
        pickLabel: '✓ 选用此文件填入参数',
        onPickFile: st.targetControl ? (af) => {
          st.targetControl.value = af.name;
          st.targetControl.dispatchEvent(new Event('input'));
          st.targetControl.dispatchEvent(new Event('change'));
          showToast(`已填入参数：${af.name}`);
          closeMaterialModal();
        } : null
      });
    }

    async function selectModalMaterialFile(relPath) {
      if (!activeMaterialState) return;
      activeMaterialState.activeRelPath = relPath;
      activeMaterialState.fileLoading = true;
      renderMaterialModal();
      try {
        const res = await request({
          op: 'runtime_vault_read',
          card_id: activeMaterialState.cardId,
          vault_id: activeMaterialState.vaultId || null,
          rel_path: relPath
        });
        if (!activeMaterialState || activeMaterialState.activeRelPath !== relPath) return;
        activeMaterialState.fileLoading = false;
        if (res?.ok) activeMaterialState.activeFile = res;
        else activeMaterialState.error = res?.error || '读取文件失败';
        renderMaterialModal();
      } catch (err) {
        if (activeMaterialState) {
          activeMaterialState.fileLoading = false;
          activeMaterialState.error = errorText(err);
          renderMaterialModal();
        }
      }
    }

    async function handlePreviewInputField({ card, input, control }) {
      if (!card || !input) return;
      const curVal = String(control?.value ?? '').trim();
      const isSelect = control && control.tagName === 'SELECT';
      activeMaterialState = {
        cardId: card.id,
        vaultId: null,
        title: `${input.label || input.key} · 原料文件预览`,
        subtitle: curVal ? `当前值：${curVal}` : '浏览并挑选卡带内公开素材文件',
        kindBadge: '参数原料预览',
        mode: 'docs_vault',
        loading: true,
        viewMode: 'preview',
        targetControl: isSelect ? null : control,
        q: ''
      };
      $('runtime-material-modal')?.classList.remove('hidden');
      renderMaterialModal();
      try {
        const res = await request({ op: 'runtime_input_preview', card_id: card.id, input_key: input.key, value: curVal });
        activeMaterialState.loading = false;
        if (!res?.ok) {
          activeMaterialState.error = res?.error || '无法读取该参数关联文件';
          renderMaterialModal();
          return;
        }
        activeMaterialState.files = res.available_files || [];
        activeMaterialState.datastoreHint = res.datastore_hint || null;
        if (res.matched_file?.rel_path) {
          activeMaterialState.activeFile = res.matched_file;
          activeMaterialState.activeRelPath = res.matched_file.rel_path;
        } else if (activeMaterialState.files.length && curVal.toLowerCase() !== 'auto') {
          void selectModalMaterialFile(activeMaterialState.files[0].rel_path);
          return;
        }
        renderMaterialModal();
      } catch (err) {
        activeMaterialState.loading = false;
        activeMaterialState.error = errorText(err);
        renderMaterialModal();
      }
    }

    function openVaultWorkbench(vault) {
      if (!vault || !vault.workbench_url) return;
      activeVaultSpec = vault;
      const modal = $('vault-workbench-modal');
      const iframe = $('vault-workbench-iframe');
      if (!modal || !iframe) return;
      const fullUrl = `${vault.workbench_url}${authQuery('?')}`;
      if ($('vault-modal-title')) $('vault-modal-title').textContent = vault.title || vault.id;
      if ($('vault-modal-step-badge')) $('vault-modal-step-badge').textContent = '卡带松管工作台';
      if ($('vault-modal-popout')) $('vault-modal-popout').href = fullUrl;
      iframe.src = fullUrl;
      modal.classList.remove('hidden');
    }

    function closeVaultWorkbench() {
      $('vault-workbench-modal')?.classList.add('hidden');
      if ($('vault-workbench-iframe')) $('vault-workbench-iframe').src = 'about:blank';
      activeVaultSpec = null;
    }

    // ==================== 管家引擎设置 ====================
    function enginePillLabel(cfg) {
      if (!cfg) return '本地契约引擎';
      if (cfg.mode === 'agent_driver') return `沙箱 Agent · ${cfg.agent_driver_id || 'antigravity'}`;
      if (cfg.has_api_key || cfg.has_env_llm || (cfg.base_url || '').startsWith('http://127.0.0.1') || (cfg.base_url || '').startsWith('http://localhost')) {
        return `${cfg.provider || 'api'} · ${cfg.model || '直连'}`;
      }
      return '轻量直连（本地契约兜底）';
    }

    function syncEngineBadges() {
      const cfg = stewardEngineMeta.config;
      const lbl = enginePillLabel(cfg);
      const isLive = !!(cfg && (cfg.mode === 'agent_driver' || cfg.has_api_key || cfg.has_env_llm || (cfg.base_url || '').startsWith('http://127.0.0.1') || (cfg.base_url || '').startsWith('http://localhost')));
      if ($('steward-engine-pill')) $('steward-engine-pill').textContent = lbl;
      if ($('fleet-engine-pill')) $('fleet-engine-pill').textContent = lbl;
      if ($('steward-engine-dot')) $('steward-engine-dot').className = `dot ${isLive ? 'green' : 'amber'}`;
      if ($('fleet-engine-dot')) $('fleet-engine-dot').className = `dot ${isLive ? 'green' : 'amber'}`;
      const cp = cfg?.confirm_policy || 'confirm_high_risk';
      if ($('steward-confirm-policy')) $('steward-confirm-policy').value = cp;
      if ($('fleet-confirm-policy')) $('fleet-confirm-policy').value = cp;
    }

    async function refreshStewardEngine() {
      try {
        const res = await request({ op: 'steward_engine_get' });
        stewardEngineMeta = res || stewardEngineMeta;
        syncEngineBadges();
      } catch {}
    }

    function applySeModeUI() {
      const isAgent = seDraftMode === 'agent_driver';
      $('se-api-panel')?.classList.toggle('hidden', isAgent);
      $('se-agent-panel')?.classList.toggle('hidden', !isAgent);
      document.querySelectorAll('#se-mode-picker [data-se-mode]').forEach((b) => {
        b.classList.toggle('active', b.dataset.seMode === seDraftMode);
      });
      $('se-custom-driver-box')?.classList.toggle('hidden', !isAgent || seDraftDriverId !== 'custom');
    }

    function populateProviderPresetFields(providerId, overwriteUrlAndModel = false) {
      const preset = (stewardEngineMeta.provider_presets || []).find((p) => p.id === providerId);
      if (!preset) return;
      const list = $('se-model-list');
      if (list) {
        list.replaceChildren(...(preset.models || []).map((m) => {
          const opt = el('option'); opt.value = m; return opt;
        }));
      }
      if (overwriteUrlAndModel) {
        if ($('se-protocol') && preset.protocol) $('se-protocol').value = preset.protocol;
        if ($('se-base-url') && preset.base_url !== undefined) $('se-base-url').value = preset.base_url;
        const defModel = preset.default_model || preset.models?.[0];
        if ($('se-model') && defModel !== undefined) $('se-model').value = defModel;
      }
    }

    async function openStewardEngineModal() {
      await refreshStewardEngine();
      const cfg = stewardEngineMeta.config || {};
      seDraftMode = cfg.mode || 'api_direct';
      seDraftDriverId = cfg.agent_driver_id || 'antigravity';
      const pSel = $('se-provider');
      if (pSel) {
        pSel.replaceChildren(...(stewardEngineMeta.provider_presets || []).map((p) => {
          const o = el('option', p.name || p.label || p.id); o.value = p.id; return o;
        }));
        pSel.value = cfg.provider || 'deepseek';
      }
      populateProviderPresetFields(cfg.provider || 'deepseek', false);
      if ($('se-protocol')) $('se-protocol').value = cfg.protocol || 'openai_chat';
      if ($('se-base-url')) $('se-base-url').value = cfg.base_url || '';
      if ($('se-model')) $('se-model').value = cfg.model || '';
      if ($('se-api-key')) {
        $('se-api-key').value = '';
        $('se-api-key').placeholder = cfg.has_api_key ? `已配置（${cfg.api_key_masked || '****'}），留空保持不变` : 'sk-... 或填 env:DEEPSEEK_API_KEY / env:GEMINI_API_KEY';
      }
      if ($('se-search-key')) {
        $('se-search-key').value = '';
        $('se-search-key').placeholder = cfg.has_search_api_key ? '已保存搜索密钥，留空保持不变' : '可选 · 仅用于只读联网检索';
      }
      if ($('se-custom-cmd')) $('se-custom-cmd').value = cfg.custom_driver_command || '';
      if ($('se-custom-args')) $('se-custom-args').value = (cfg.custom_driver_args || []).join(' ');
      if ($('se-custom-proto')) $('se-custom-proto').value = cfg.custom_driver_protocol || 'cli_text';
      if ($('se-confirm-policy')) $('se-confirm-policy').value = cfg.confirm_policy || 'confirm_high_risk';
      if ($('se-timeout')) $('se-timeout').value = String(cfg.timeout_secs || 45);
      if ($('se-test-status')) $('se-test-status').textContent = '';

      const rerenderDrivers = () => {
        instancesPort.renderEngineDriverList($('se-driver-list'), stewardEngineMeta.agent_drivers || [], seDraftDriverId, (id) => {
          seDraftDriverId = id;
          rerenderDrivers();
          applySeModeUI();
        });
      };
      rerenderDrivers();
      applySeModeUI();
      $('steward-engine-modal')?.classList.remove('hidden');
    }

    function collectSePatch() {
      const rawArgs = ($('se-custom-args')?.value || '').trim();
      return {
        mode: seDraftMode,
        provider: $('se-provider')?.value || 'deepseek',
        protocol: $('se-protocol')?.value || 'openai_chat',
        base_url: ($('se-base-url')?.value || '').trim(),
        model: ($('se-model')?.value || '').trim(),
        api_key: ($('se-api-key')?.value || '').trim(),
        search_api_key: ($('se-search-key')?.value || '').trim(),
        agent_driver_id: seDraftDriverId,
        custom_driver_command: ($('se-custom-cmd')?.value || '').trim(),
        custom_driver_args: rawArgs ? rawArgs.split(/\s+/).filter(Boolean) : [],
        custom_driver_protocol: $('se-custom-proto')?.value || 'cli_text',
        confirm_policy: $('se-confirm-policy')?.value || 'confirm_high_risk',
        timeout_secs: Math.max(5, Math.min(120, Number($('se-timeout')?.value || 45)))
      };
    }

    async function saveStewardEngine(closeAfter = true) {
      try {
        const res = await request({ op: 'steward_engine_save', config: collectSePatch() });
        if (res?.config) stewardEngineMeta.config = res.config;
        syncEngineBadges();
        showToast('管家引擎设置已保存');
        if (closeAfter) $('steward-engine-modal')?.classList.add('hidden');
      } catch (err) {
        if ($('se-test-status')) $('se-test-status').textContent = `保存失败：${errorText(err)}`;
      }
    }

    async function testStewardEngine() {
      const st = $('se-test-status');
      if (st) st.textContent = '正在保存并测试当前引擎连通性…';
      await saveStewardEngine(false);
      try {
        const res = await request({ op: 'steward_engine_test' });
        if (st) st.textContent = `${res.ok ? '✓' : '✕'} ${res.message || ''}`;
      } catch (err) {
        if (st) st.textContent = `✕ 测试失败：${errorText(err)}`;
      }
    }

    async function updateConfirmPolicyQuick(val) {
      try {
        const res = await request({ op: 'steward_engine_save', config: { confirm_policy: val } });
        if (res?.config) stewardEngineMeta.config = res.config;
        syncEngineBadges();
        showToast(val === 'confirm_all' ? '已切换：所有变更一律先出确认卡片' : '已切换：高风险操作先出确认卡片');
      } catch (err) {
        showToast(errorText(err));
      }
    }

    // ==================== 跨实例供应链余粮 & 零命令行环境体检面板 ====================
    async function refreshSupplyChain() {
      try {
        const res = await request({ op: 'runtime_supply_chain' });
        if (res?.ok) supplyChainCache = res;
      } catch {}
    }

    function syncEnvHealthTopbarButtons(st) {
      if (!st) return;
      const keys = Array.isArray(st.keys) ? st.keys : [];
      const anyKey = keys.some((k) => k.configured);
      const allKeys = keys.length > 0 && keys.every((k) => k.configured);
      const dotCls = !anyKey ? 'rose' : (allKeys && st.missing_count === 0 ? 'green' : (st.all_core_ready ? 'green' : 'amber'));
      const labelTxt = !anyKey ? '待配密钥' : (allKeys ? '环境就绪' : '环境与密钥');
      document.querySelectorAll('[data-env-dot]').forEach((d) => { d.className = `dot ${dotCls}`; });
      document.querySelectorAll('[data-env-label]').forEach((l) => { l.textContent = labelTxt; });
    }

    function renderEnvHealthModalBody(st) {
      const keysBox = $('eh-keys-box');
      const toolsGrid = $('eh-tools-grid');
      const pill = $('env-health-summary-pill');
      if (!st || !keysBox || !toolsGrid) return;

      const keys = Array.isArray(st.keys) ? st.keys : [];
      const tools = Array.isArray(st.tools) ? st.tools : [];
      const readyKeys = keys.filter((k) => k.configured).length;
      const readyTools = tools.filter((t) => t.ready).length;
      if (pill) {
        pill.textContent = `密钥 ${readyKeys}/${keys.length} · 组件 ${readyTools}/${tools.length}`;
        pill.className = `mini-badge ${readyKeys === keys.length && readyTools === tools.length ? 'green' : 'accent'}`;
      }

      keysBox.replaceChildren();
      for (const k of keys) {
        const card = el('div', '', `eh-key-card${k.configured ? ' is-ready' : ' is-missing'}`);
        const head = el('div', '', 'eh-key-head');
        const left = el('div', '', 'eh-key-title');
        left.append(
          el('strong', k.label || k.id),
          el('span', k.configured ? `✓ 已配置 (${k.masked})` : '未配置', `mini-badge ${k.configured ? 'green' : 'amber'}`),
          k.configured ? el('span', k.source || '', 'muted small-note') : el('span', '')
        );
        head.append(left);
        if (k.configured) {
          const clr = el('button', '清空', 'link-act');
          clr.type = 'button';
          clr.addEventListener('click', async () => {
            try {
              const res = await request({ op: 'runtime_env_save_keys', keys: { [`clear_${k.id}`]: true } });
              if (res?.ok) {
                envHealthState = res;
                syncEnvHealthTopbarButtons(res);
                renderEnvHealthModalBody(res);
                void refreshStewardEngine();
                showToast(`已清空 ${k.label}`);
              }
            } catch (err) { showToast(errorText(err)); }
          });
          head.append(clr);
        }
        const usage = el('div', k.usage || '', 'muted small-note');
        const inp = document.createElement('input');
        inp.type = 'password';
        inp.className = 'ctrl eh-key-input';
        inp.dataset.envKeyId = k.id;
        inp.autocomplete = 'off';
        inp.placeholder = k.configured
          ? `当前已就绪（${k.masked}），粘贴新密钥可覆盖更新，留空保持不变`
          : `在此直接粘贴 ${k.id}，保存后免重启立即生效`;
        card.append(head, usage, inp);
        keysBox.append(card);
      }

      toolsGrid.replaceChildren();
      for (const t of tools) {
        const cell = el('div', '', `eh-tool-card${t.ready ? ' is-ready' : ' is-missing'}`);
        const top = el('div', '', 'eh-tool-top');
        top.append(
          el('strong', t.label || t.id),
          el('span', t.ready ? '✓ 就绪' : '未检出', `mini-badge ${t.ready ? 'green' : 'amber'}`)
        );
        cell.append(top, el('div', t.detail || '', 'muted small-note'));
        toolsGrid.append(cell);
      }
    }

    async function refreshEnvHealth(renderModal = false) {
      try {
        const res = await request({ op: 'runtime_env_health' });
        if (res?.ok) {
          envHealthState = res;
          syncEnvHealthTopbarButtons(res);
          if (renderModal) renderEnvHealthModalBody(res);
        }
      } catch (err) {
        if (renderModal && $('eh-status-note')) $('eh-status-note').textContent = errorText(err);
      }
    }

    async function openEnvHealthModal() {
      if ($('eh-status-note')) $('eh-status-note').textContent = '';
      $('env-health-modal')?.classList.remove('hidden');
      if (envHealthState) renderEnvHealthModalBody(envHealthState);
      await refreshEnvHealth(true);
    }

    async function saveEnvHealthKeys() {
      const patch = {};
      let hasNew = false;
      document.querySelectorAll('#eh-keys-box input[data-env-key-id]').forEach((inp) => {
        const val = (inp.value || '').trim();
        if (val) {
          patch[inp.dataset.envKeyId] = val;
          hasNew = true;
        }
      });
      if (!hasNew) {
        $('env-health-modal')?.classList.add('hidden');
        return;
      }
      const btn = $('eh-save-btn');
      if (btn) btn.disabled = true;
      try {
        const res = await request({ op: 'runtime_env_save_keys', keys: patch });
        if (!res?.ok) {
          if ($('eh-status-note')) $('eh-status-note').textContent = res?.error || '密钥保存失败';
          return;
        }
        envHealthState = res;
        syncEnvHealthTopbarButtons(res);
        renderEnvHealthModalBody(res);
        await refreshStewardEngine();
        showToast('密钥已写入本机环境并立即生效');
        $('env-health-modal')?.classList.add('hidden');
      } catch (err) {
        if ($('eh-status-note')) $('eh-status-note').textContent = errorText(err);
      } finally {
        if (btn) btn.disabled = false;
      }
    }

    function populateWakeTargetSelect(sel, excludeInstanceId = null, selectedId = '') {
      if (!sel) return;
      const blankLbl = sel.id === 'inst-wake-target' ? '不自动唤醒' : '不自动唤醒其他房间';
      const opts = [el('option', blankLbl)];
      opts[0].value = '';
      for (const inst of instancesCache) {
        if (excludeInstanceId && inst.id === excludeInstanceId) continue;
        const cTitle = getCardById(inst.card_id)?.title?.split('·')[0]?.trim() || inst.card_id;
        const o = el('option', `${inst.name}（${cTitle}）`);
        o.value = inst.id;
        opts.push(o);
      }
      sel.replaceChildren(...opts);
      sel.value = opts.some((o) => o.value === (selectedId || '')) ? (selectedId || '') : '';
    }

    // ==================== 页面 1：工作台首页刷新 ====================
    async function refreshDashboard() {
      try {
        const [listRes, ov] = await Promise.all([
          request({ op: 'instance_list' }),
          request({ op: 'fleet_overview' }).catch(() => null),
          refreshSupplyChain()
        ]);
        instancesCache = listRes.instances || [];
        lastNowEpoch = listRes.now_epoch || Math.floor(Date.now() / 1000);

        const totalAlerts = (ov?.summary?.attention || 0) + (ov?.summary?.pending_proposals || 0);
        const pill = $('inst-fleet-alert-pill');
        if (pill) {
          pill.textContent = String(totalAlerts);
          pill.classList.toggle('hidden', totalAlerts === 0);
        }

        instancesPort.renderFleetWorkspace({
          summaryGrid: $('fleet-summary-grid'),
          chipsBox: $('fleet-chips')
        }, ov, {
          onQuickPrompt: (prompt) => { fleetDockOpen = true; syncDockClasses(); void askFleet(prompt); }
        });

        instancesPort.renderDashboardRooms($('dash-room-grid'), $('inst-count-badge'), {
          instances: instancesCache,
          cards,
          INST_STATES,
          filter: dashFilter,
          thumbMap: dashThumbCache,
          supplyByCard: supplyChainCache?.by_card || {},
          nowEpoch: lastNowEpoch,
          onEnterRoom: (id) => void openInstanceRoom(id, 'overview'),
          onQuickWake: (inst) => void runInstanceWake(inst.id, inst.name),
          onCreateNew: () => openCreateInstModal(cards[0]?.id || null)
        });

        instancesPort.renderDashboardDeliverables($('dash-recent-grid'), $('dash-recent-section'), $('recent-count-badge'), {
          instances: instancesCache,
          cards,
          mediaMap: dashMediaCache,
          onPlayDeliverable: (instId, roundId) => void openInstanceRoom(instId, 'overview', roundId)
        });

        void hydrateDashboardThumbs(instancesCache);

        instancesPort.renderCardTemplateGrid($('dash-card-templates'), $('card-count-badge'), {
          cards,
          onPickCard: (c) => openCreateInstModal(c.id)
        });

        if (ov) {
          instancesPort.renderProposalCards($('fleet-proposals-box'), ov?.fleet_state?.pending_proposals || [], {
            onDecision: (prop, dec) => void handleProposalDecision('fleet', null, prop, dec)
          });
          instancesPort.renderStewardChatStream(
            $('fleet-chat-stream'),
            ov?.fleet_state?.messages || [],
            '直接向总控 AI 询问全局健康状态、异常汇总，或一句话代建新产线房间。'
          );
        }
      } catch (err) {
        if ($('fleet-error')) $('fleet-error').textContent = errorText(err);
      }
    }

    async function askFleet(message) {
      const text = (message || '').trim();
      if (!text) return;
      if ($('fleet-send')) $('fleet-send').disabled = true;
      if ($('fleet-error')) $('fleet-error').textContent = '';
      try {
        const confirm_policy = $('fleet-confirm-policy')?.value || undefined;
        await request({ op: 'fleet_ask', message: text, confirm_policy });
        await refreshDashboard();
      } catch (err) {
        if ($('fleet-error')) $('fleet-error').textContent = errorText(err);
      } finally {
        if ($('fleet-send')) $('fleet-send').disabled = false;
      }
    }

    // ==================== 页面 2：专属实例房间 ====================
    function setRoomTab(tab) {
      const valid = ['overview', 'materials', 'config', 'logs', 'ext'];
      const inst = currentInstDetail?.instance;
      const ext = getCardExtension(inst?.card_id);
      roomSubTab = valid.includes(tab) && (tab !== 'ext' || !!ext) ? tab : 'overview';
      for (const t of valid) {
        $(`inst-pane-${t}`)?.classList.toggle('hidden', roomSubTab !== t);
      }
      for (const b of document.querySelectorAll('#inst-subtabs button[data-itab]')) {
        const on = b.dataset.itab === roomSubTab;
        b.classList.toggle('is-active', on);
        b.setAttribute('aria-selected', String(on));
      }
      if (roomSubTab === 'materials' && inst) {
        const card = getCardById(inst.card_id);
        if (card) void refreshCurrentRoomVaults(card);
      }
      if (roomSubTab === 'ext' && ext) {
        mountExtWidgetInto('inst-ext-host', inst?.name || inst?.card_id || '当前实例', ext);
      }
    }

    function populateRoomSwitcher(activeId) {
      const sel = $('room-switcher');
      if (!sel) return;
      sel.replaceChildren(...instancesCache.map((i) => {
        const o = el('option', `${i.name}（${instancesPort.formatTriggerShort(i.trigger)}）`);
        o.value = i.id;
        return o;
      }));
      if (activeId && instancesCache.some((i) => i.id === activeId)) sel.value = activeId;
      sel.classList.toggle('hidden', instancesCache.length <= 1);
    }

    function renderRoomTelemetryStrip(inst, memory) {
      const strip = $('room-kpi-strip');
      if (strip) {
        strip.replaceChildren();
        const rounds = memory?.rounds || [];
        const succ = rounds.filter((r) => r.status === 'succeeded').length;
        const rate = rounds.length ? `${Math.round((succ * 100) / rounds.length)}%` : '—';
        const durs = rounds.map((r) => r.duration_ms).filter((x) => typeof x === 'number' && x > 0);
        const avgMs = durs.length ? durs.reduce((a, b) => a + b, 0) / durs.length : 0;
        const avgDur = avgMs ? instancesPort.formatDurationMs(avgMs) : '—';
        const trigStr = inst.trigger?.kind === 'daily_at'
          ? `每天 ${inst.trigger.daily_time || '08:00'}`
          : instancesPort.formatTriggerShort(inst.trigger);
        const nextPart = inst.trigger?.kind !== 'manual' && inst.trigger?.next_due_epoch
          ? ` · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
          : '';
        const wdOn = inst.watchdog?.enabled !== false;

        const addItem = (label, val, cls = '') => {
          if (strip.childNodes.length) strip.append(el('span', '', 'rib-sep'));
          const span = el('span', '', `rib-item${cls ? ` ${cls}` : ''}`);
          if (label) span.append(document.createTextNode(`${label} `));
          span.append(el('strong', String(val)));
          strip.append(span);
        };
        addItem('', `${trigStr}${nextPart}`);
        const ttlRem = inst.status === 'active'
          ? instancesPort.formatRemainingCountdown?.(inst.watchdog?.auto_pause_at_epoch, lastNowEpoch || Math.floor(Date.now() / 1000))
          : '';
        if (ttlRem) addItem('限时', `${ttlRem}自动停`, 'is-ok');
        if (inst.watchdog?.max_rounds_remaining > 0) addItem('定量', `剩 ${inst.watchdog.max_rounds_remaining} 轮`);
        addItem('轮次', inst.total_rounds || 0);
        if (rounds.length) addItem('成功率', rate, succ === rounds.length ? 'is-ok' : '');
        if (avgMs) addItem('均耗', avgDur);
        const sup = supplyChainCache?.by_card?.[inst.card_id];
        if (sup && (sup.main_rows > 0 || sup.unbroadcast_count > 0)) {
          addItem('共享余粮', `24h新料 ${sup.fresh_24h_unbroadcast || 0} 条 · 够出 ${sup.episodes_ready || 0} 期`, (sup.fresh_24h_unbroadcast || 0) >= 6 ? 'is-ok' : '');
        }
        const dsTarget = inst.watchdog?.on_complete_wake_instance_id;
        if (dsTarget) {
          const dsObj = instancesCache.find((x) => x.id === dsTarget);
          if (dsObj) addItem('联动下游', dsObj.name, 'is-ok');
        }
        addItem('看门狗', wdOn ? `开 (每${inst.watchdog?.reflect_every_n_rounds ?? 5}轮复盘)` : '关', wdOn ? 'is-ok' : '');
      }

      const reflBox = $('room-reflection-fact');
      const lastRefl = memory?.facts?.last_reflection_summary;
      if (reflBox) {
        if (lastRefl) {
          reflBox.classList.remove('hidden');
          reflBox.textContent = lastRefl;
          reflBox.title = `${lastRefl}${memory?.facts?.last_reflection_recommendation ? `\n${memory.facts.last_reflection_recommendation}` : ''}`;
        } else {
          reflBox.classList.add('hidden');
          reflBox.textContent = '';
        }
      }
    }

    async function renderSelectedRoundStage(round) {
      const stage = $('room-round-stage');
      if (!stage) return;
      const inst = currentInstDetail?.instance;
      const card = getCardById(inst?.card_id);
      const buildExtraActions = () => {
        const btns = [];
        if (!round) return btns;
        const cExt = getCardExtension(inst?.card_id);
        if (cExt && round.status === 'succeeded') {
          const b = el('button', `在${cExt.label || '数据面板'}查看`, 'btn soft sm');
          b.type = 'button';
          b.addEventListener('click', () => setRoomTab('ext'));
          btns.push(b);
        }
        return btns;
      };
      const commonOpts = {
        STATES,
        card,
        onWakeNow: () => { if (selectedInstanceId) void runInstanceWake(selectedInstanceId, inst?.name || '实例'); },
        onRevealToken: (tok) => void revealMediaToken(tok),
        onOpenLightbox: (info) => openLightbox(info),
        onAskSteward: (prompt) => {
          roomDockOpen = true;
          syncDockClasses();
          void askSteward(prompt);
        },
        onToast: showToast,
        extraActions: buildExtraActions()
      };

      if (!round) {
        instancesPort.renderRoundArtifactStage(stage, null, [], commonOpts);
        return;
      }

      const cached = roundMediaCache.get(round.round_id);
      if (cached) {
        instancesPort.renderRoundArtifactStage(stage, round, cached, commonOpts);
        return;
      }

      const outputs = Array.isArray(round.outputs_summary) ? round.outputs_summary : [];
      const hasPaths = outputs.some((o) => singlePort.isFilePathValue(o.value));
      instancesPort.renderRoundArtifactStage(stage, round, null, { ...commonOpts, loadingMedia: hasPaths });

      if (!hasPaths) return;
      const targetRoundId = round.round_id;
      try {
        const res = await request({ op: 'runtime_resolve_media', outputs });
        const items = Array.isArray(res?.items) ? res.items : [];
        roundMediaCache.set(targetRoundId, items);
        if (selectedRoundId === targetRoundId && currentInstDetail?.instance?.id === inst?.id) {
          instancesPort.renderRoundArtifactStage(stage, round, items, commonOpts);
        }
      } catch {}
    }

    function renderCurrentInstanceTables() {
      if (!currentInstDetail) return;
      const rounds = currentInstDetail.memory?.rounds || [];
      const latestFirst = [...rounds].reverse();
      if (!selectedRoundId || !rounds.some((r) => r.round_id === selectedRoundId)) {
        selectedRoundId = latestFirst[0]?.round_id || null;
      }
      $('rounds-rail')?.classList.toggle('hidden', rounds.length === 0);

      instancesPort.renderPolicyAndMemory({
        policyGrid: $('inst-policy-grid'),
        memCount: $('inst-mem-count'),
        memBox: $('inst-memory-list'),
        logBox: $('inst-log-list'),
        logCount: $('inst-log-count')
      }, currentInstDetail, {
        STATES,
        memFilter: instMemFilter,
        memQuery: instMemQuery,
        logFilter: instLogFilter,
        showAllLogs: instShowAllLogs,
        selectedRoundId,
        onSelectRound(r) {
          selectedRoundId = r.round_id;
          renderCurrentInstanceTables();
        }
      });

      const activeRound = rounds.find((r) => r.round_id === selectedRoundId) || latestFirst[0] || null;
      void renderSelectedRoundStage(activeRound);
    }

    async function loadInstanceRoom(instanceId) {
      try {
        const [listRes, detail] = await Promise.all([
          request({ op: 'instance_list' }),
          request({ op: 'instance_detail', instance_id: instanceId }),
          refreshSupplyChain()
        ]);
        instancesCache = listRes.instances || [];
        lastNowEpoch = listRes.now_epoch || Math.floor(Date.now() / 1000);
        currentInstDetail = detail;
        const inst = detail.instance;
        const card = getCardById(inst.card_id);
        $('inst-action-error').textContent = '';

        // 顶栏房间面包屑与状态
        if ($('room-top-title')) $('room-top-title').textContent = inst.name;
        const topSt = $('room-top-status');
        if (topSt) {
          topSt.textContent = INST_STATES[inst.status] || inst.status;
          topSt.dataset.instState = inst.status;
        }
        if ($('room-top-trigger')) $('room-top-trigger').textContent = instancesPort.formatTriggerShort(inst.trigger);
        populateRoomSwitcher(inst.id);

        // 房间标题、卡带标签与开关按钮
        if ($('inst-card-pill')) $('inst-card-pill').textContent = card?.title || inst.card_id;
        if ($('inst-hot-heading')) $('inst-hot-heading').textContent = '场景预设与下轮参数';
        if ($('inst-steward-heading')) $('inst-steward-heading').textContent = inst.name;
        if ($('inst-steward-sub')) $('inst-steward-sub').textContent = '专属管家 · 排障与调参';

        if ($('inst-toggle-btn') && global.CFIcons?.setBtn) {
          global.CFIcons.setBtn($('inst-toggle-btn'), inst.status === 'paused' ? 'play' : 'pause', inst.status === 'paused' ? '恢复' : '暂停', { size: 13 });
        }

        // 触发排程与跨实例联动表单
        const ttlCountdown = inst.status === 'active'
          ? instancesPort.formatRemainingCountdown?.(inst.watchdog?.auto_pause_at_epoch, lastNowEpoch)
          : '';
        if ($('inst-trigger-meta')) {
          const baseMeta = inst.trigger.kind === 'daily_at'
            ? `每天 ${inst.trigger.daily_time || '08:00'} · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
            : inst.trigger.kind === 'interval'
              ? `${instancesPort.formatTriggerShort(inst.trigger)} · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
              : '手动触发房间';
          const extraMeta = [];
          if (ttlCountdown) extraMeta.push(`限时${ttlCountdown}（至 ${instancesPort.formatTime(inst.watchdog.auto_pause_at_epoch)}）`);
          if (inst.watchdog?.max_rounds_remaining > 0) extraMeta.push(`定量剩 ${inst.watchdog.max_rounds_remaining} 轮`);
          $('inst-trigger-meta').textContent = [baseMeta, ...extraMeta].join(' · ');
        }
        if ($('inst-edit-trigger')) {
          $('inst-edit-trigger').value = inst.trigger.kind || 'manual';
          $('inst-edit-interval-wrap')?.classList.toggle('hidden', inst.trigger.kind !== 'interval');
          $('inst-edit-daily-wrap')?.classList.toggle('hidden', inst.trigger.kind !== 'daily_at');
          if ($('inst-edit-interval')) {
            $('inst-edit-interval').value = String(inst.trigger.interval_secs || 3600);
            $('inst-edit-interval').disabled = inst.trigger.kind !== 'interval';
          }
          if ($('inst-edit-daily-time')) $('inst-edit-daily-time').value = inst.trigger.daily_time || '08:00';
        }
        if ($('inst-edit-run-hours')) {
          const stopEp = Number(inst.watchdog?.auto_pause_at_epoch || 0);
          const remHrs = stopEp > lastNowEpoch ? Math.max(0.5, Math.round(((stopEp - lastNowEpoch) / 3600) * 10) / 10) : 0;
          $('inst-edit-run-hours').value = String(remHrs);
        }
        if ($('inst-edit-max-rounds')) {
          $('inst-edit-max-rounds').value = String(inst.watchdog?.max_rounds_remaining || 0);
        }
        populateWakeTargetSelect($('inst-edit-wake-target'), inst.id, inst.watchdog?.on_complete_wake_instance_id || '');
        if ($('inst-edit-wake-fresh')) {
          $('inst-edit-wake-fresh').value = String(inst.watchdog?.auto_wake_on_fresh_count || 0);
        }

        // 看门狗与复盘 Loop 表单
        const wd = inst.watchdog || { enabled: true, empty_output_streak_threshold: 2, reflect_every_n_rounds: 5 };
        if ($('inst-wd-enabled')) $('inst-wd-enabled').value = String(wd.enabled !== false);
        if ($('inst-wd-empty-streak')) $('inst-wd-empty-streak').value = String(wd.empty_output_streak_threshold ?? 2);
        if ($('inst-wd-reflect-every')) $('inst-wd-reflect-every').value = String(wd.reflect_every_n_rounds ?? 5);

        // 漏跑提醒
        const showAttn = inst.status === 'needs_attention' && inst.missed_pending_count > 0;
        $('inst-attention')?.classList.toggle('hidden', !showAttn);
        if (showAttn && $('inst-attention-text')) $('inst-attention-text').textContent = inst.notice || '离线漏跑达到确认阈值，请选择补跑一轮或跳过。';

        // 热更新参数与场景预设
        $('inst-hot-badge')?.classList.toggle('hidden', !inst.has_pending_hot_update);
        if (card) {
          instHotPresetId = null;
          const onPickHotPreset = (p) => {
            instHotPresetId = p.id;
            instHotFields = singlePort.buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', { ...(inst.active_inputs || {}), ...(p.inputs || {}) }, null, false, { onPreviewInput: handlePreviewInputField });
            singlePort.renderPresetBar($('inst-hot-presets'), { card, activePresetId: instHotPresetId, onPickPreset: onPickHotPreset });
            showToast(`已载入预设「${p.name}」，点「保存热更新」下轮生效`);
          };
          singlePort.renderPresetBar($('inst-hot-presets'), { card, activePresetId: instHotPresetId, onPickPreset: onPickHotPreset });
          instHotFields = singlePort.buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', inst.pending_inputs || inst.active_inputs || {}, null, false, { onPreviewInput: handlePreviewInputField });
        }

        // 本房间专属管家对话、置顶简报与提案卡片
        instancesPort.renderStewardChips($('steward-chips'), card, inst);
        const stState = detail.steward_state || { messages: [], pending_proposals: [], latest_briefing: null };
        instancesPort.renderBriefingBanner($('steward-briefing-banner'), stState.latest_briefing || detail.latest_briefing, {
          onQuickPrompt: (prompt) => void askSteward(prompt),
          onAck: async () => {
            try {
              await request({ op: 'steward_ack_briefing', instance_id: instanceId });
              await loadInstanceRoom(instanceId);
              showToast('已归档本次值班诊断简报');
            } catch (err) { $('inst-action-error').textContent = errorText(err); }
          }
        });
        instancesPort.renderProposalCards($('steward-proposals-box'), stState.pending_proposals || [], {
          onDecision: (prop, dec) => void handleProposalDecision('instance', instanceId, prop, dec)
        });
        instancesPort.renderStewardChatStream(
          $('steward-chat-stream'),
          stState.messages || [],
          `「${inst.name}」的专属值班管家已就位（仅守本房间，物理隔绝源码与其他实例）。可直接发自然语言巡检、切预设热更新、改排程或让管家复盘优化。`
        );

        // 房间内嵌原料与素材仓计数（若当前正在原料页则立即刷新内容）
        if (card) {
          void refreshCurrentRoomVaults(card);
        }

        // 扩展数据面板按钮
        const iExt = getCardExtension(inst.card_id);
        const iBtn = $('inst-tab-ext');
        if (iBtn) {
          iBtn.classList.toggle('hidden', !iExt);
          if (iExt) iBtn.textContent = `${iExt.label || '卡带数据面板'}${extRecordCount ? ` (${extRecordCount})` : ''}`;
        }
        if (!iExt && roomSubTab === 'ext') setRoomTab('overview');
        if (roomSubTab === 'ext' && iExt) mountExtWidgetInto('inst-ext-host', inst.name, iExt);

        renderRoomTelemetryStrip(inst, detail.memory);
        renderCurrentInstanceTables();
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      }
    }

    async function runInstanceWake(instId, instName) {
      if (!instId) return;
      const wakeBtn = $('inst-wake-btn');
      if (wakeBtn && selectedInstanceId === instId) wakeBtn.disabled = true;
      if ($('inst-action-error')) $('inst-action-error').textContent = '';
      activeInstSteps = [];
      if (selectedInstanceId === instId) {
        singlePort.renderSteps($('inst-step-strip'), [], STEP_STATES);
        if ($('inst-live-summary')) $('inst-live-summary').textContent = '正在执行本轮任务，步骤进度会实时推进…';
        $('inst-live-actions')?.replaceChildren();
      }
      startLiveTicker(instId, `「${instName || '实例'}」`);
      try {
        const res = await request({ op: 'instance_wake', instance_id: instId, reason: 'manual_wake' });
        const sec = elapsedSecs();
        stopLiveTicker();
        const round = res?.round || {};
        const ok = round.status === 'succeeded';
        const sumTxt = extractSummaryText(round.outputs || []);
        if (selectedInstanceId === instId) {
          const box = $('inst-live-box');
          if (box) {
            box.classList.remove('hidden');
            box.dataset.live = ok ? 'done' : 'error';
            $('inst-live-spinner')?.classList.add('hidden');
            $('inst-live-title').textContent = ok
              ? `✓ 本轮完成（${sec}s · 存证 ${round.integrity || 'verified'}）`
              : `✕ 本轮结束（${STATES[round.status] || round.status} · ${sec}s）`;
            if (Array.isArray(round.steps)) singlePort.renderSteps($('inst-step-strip'), round.steps, STEP_STATES);
            $('inst-live-summary').textContent = sumTxt || '本轮结果已写入下方历史产出列表。';
          }
        }
        if (res?.watchdog_alert) {
          setLiveBanner('error', `⚠ 「${instName}」触发看门狗预警，请查看房间右侧管家简报`);
        } else if (ok) {
          setLiveBanner('done', `✓ 「${instName}」本轮完成（${sec}s）${sumTxt ? ' · ' + sumTxt : ''}`);
          showToast(`「${instName}」本轮完成`);
        } else {
          setLiveBanner('error', `✕ 「${instName}」本轮未成功（${STATES[round.status] || round.status}）`);
        }
        if (currentScreen === 'room' && selectedInstanceId === instId) await loadInstanceRoom(instId);
        else await refreshDashboard();
      } catch (err) {
        stopLiveTicker();
        const msg = errorText(err);
        if ($('inst-action-error')) $('inst-action-error').textContent = msg;
        setLiveBanner('error', `✕ 执行失败：${msg}`);
      } finally {
        if (wakeBtn) {
          wakeBtn.disabled = false;
          if (global.CFIcons?.setBtn) global.CFIcons.setBtn(wakeBtn, 'play', '跑一轮', { size: 12 });
          else wakeBtn.textContent = '跑一轮';
        }
      }
    }

    async function askSteward(message) {
      const text = (message || '').trim();
      if (!selectedInstanceId || !text) return;
      $('steward-send').disabled = true;
      $('inst-action-error').textContent = '';
      try {
        const confirm_policy = $('steward-confirm-policy')?.value || undefined;
        await request({ op: 'steward_ask', instance_id: selectedInstanceId, message: text, confirm_policy });
        await loadInstanceRoom(selectedInstanceId);
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      } finally {
        $('steward-send').disabled = false;
      }
    }

    async function handleProposalDecision(scope, instanceId, proposal, decision) {
      try {
        const payload = { op: 'steward_confirm_proposal', scope, proposal_id: proposal.proposal_id, decision };
        if (scope === 'instance') payload.instance_id = instanceId;
        const res = await request(payload);
        if (res?.boundary_denied) showToast(`二次复验已拦截：${res.denied_code || 'steward.boundary_denied'}`);
        else if (decision === 'confirm') showToast(`已确认执行：${proposal.title}`);
        else showToast(`已取消提案：${proposal.title}`);
        if (currentScreen === 'room' && selectedInstanceId) await loadInstanceRoom(selectedInstanceId);
        else await refreshDashboard();
      } catch (err) {
        const targetErr = scope === 'fleet' ? $('fleet-error') : $('inst-action-error');
        if (targetErr) targetErr.textContent = errorText(err);
      }
    }

    async function triggerManualReflection() {
      if (!selectedInstanceId) return;
      const b1 = $('room-reflect-now-btn');
      const b2 = $('inst-wd-reflect-btn');
      if (b1) b1.disabled = true;
      if (b2) b2.disabled = true;
      try {
        const res = await request({ op: 'instance_run_reflection', instance_id: selectedInstanceId });
        if (res?.ok) {
          showToast(res.proposal ? '复盘完成，管家已生成一条优化提案卡片' : '已完成本实例周期复盘并沉淀到独立记忆');
          roomDockOpen = true;
          syncDockClasses();
          await loadInstanceRoom(selectedInstanceId);
        }
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      } finally {
        if (b1) b1.disabled = false;
        if (b2) b2.disabled = false;
      }
    }

    // ==================== 新建实例房间弹窗 ====================
    function syncCreateTriggerUI() {
      const kind = $('inst-trigger')?.value || 'manual';
      $('inst-interval-wrap')?.classList.toggle('hidden', kind !== 'interval');
      $('inst-daily-wrap')?.classList.toggle('hidden', kind !== 'daily_at');
      if ($('inst-interval')) $('inst-interval').disabled = kind !== 'interval';
    }

    function renderCreateCardInputs(card, initialVals = null) {
      if (!card) return;
      const preset = (card.presets || []).find((p) => p.id === instCreatePresetId);
      const vals = initialVals || preset?.inputs || {};
      instCreateFields = singlePort.buildInputControls(card, $('inst-create-inputs'), 'inst-create-input', vals, null, false, { onPreviewInput: handlePreviewInputField });
      singlePort.renderPresetBar($('inst-create-presets'), {
        card,
        activePresetId: instCreatePresetId,
        onPickPreset(p) {
          instCreatePresetId = p.id;
          if ($('inst-name') && !$('inst-name').value.trim()) {
            const cleanName = p.stop_after
              ? `${card.title.split('·')[0].trim()} · 完整生产房`
              : `${card.title.split('·')[0].trim()} · ${p.name}`;
            $('inst-name').value = cleanName;
          }
          if (p.stop_after) {
            showToast('提示：运行台会执行完整卡带流程（该预设的“止步验稿”仅在设计台单步试跑生效）');
          }
          renderCreateCardInputs(card, p.inputs || {});
        }
      });
    }

    function openCreateInstModal(preselectCardId = null) {
      $('inst-create-error').textContent = '';
      if (preselectCardId && cards.some((c) => c.id === preselectCardId) && $('inst-card-select')) {
        $('inst-card-select').value = preselectCardId;
      }
      const card = getCardById($('inst-card-select')?.value) || cards[0];
      if (card) {
        instCreatePresetId = card.default_preset_id || null;
        renderCreateCardInputs(card);
      }
      if ($('inst-run-hours')) $('inst-run-hours').value = '0';
      if ($('inst-max-rounds')) $('inst-max-rounds').value = '0';
      populateWakeTargetSelect($('inst-wake-target'), null, '');
      syncCreateTriggerUI();
      $('inst-create-modal')?.classList.remove('hidden');
      $('inst-name')?.focus();
    }

    const closeCreateInstModal = () => $('inst-create-modal')?.classList.add('hidden');

    // ==================== 无头模式扩展数据面板与产物归档库 ====================
    function mountExtWidgetInto(hostId, ownerTitle, extSpec) {
      const host = $(hostId);
      const widget = $('ext-datastore-widget');
      if (!host || !widget || !extSpec) return;
      activeExtSpec = extSpec;
      if (widget.parentElement !== host) host.replaceChildren(widget);
      if ($('ext-datastore-title')) $('ext-datastore-title').textContent = `${ownerTitle} · ${extSpec.label || '卡带数据面板'}`;
      void refreshDatastoreExtension();
    }

    function renderDatastoreTree(facets) {
      const box = $('news-tree');
      if (!box || !facets) return;
      box.replaceChildren();
      const makeGroup = (title, openDefault, nodes) => {
        const d = el('details', '', 'tree-group');
        if (openDefault) d.open = true;
        d.append(el('summary', title));
        const list = el('div', '', 'tree-nodes');
        for (const n of nodes) {
          const btn = el('button', '', `tree-node${n.active ? ' active' : ''}`);
          btn.type = 'button';
          btn.append(el('span', n.label), el('span', String(n.count ?? 0), 'tree-node-cnt'));
          btn.addEventListener('click', () => { n.onClick(); void refreshDatastoreExtension(); });
          list.append(btn);
        }
        d.append(list);
        return d;
      };
      const bf = facets.by_flag || {};
      box.append(makeGroup('状态与使用标记', true, [
        { label: '全部记录', count: bf.all, active: !extFilter.flag && !extFilter.used, onClick: () => { extFilter.flag = ''; extFilter.used = ''; } },
        { label: '已置顶精选', count: bf.pinned, active: extFilter.flag === 'pinned', onClick: () => { extFilter.flag = 'pinned'; extFilter.used = ''; } },
        { label: '待消费记录', count: bf.unused, active: extFilter.used === 'unused', onClick: () => { extFilter.flag = ''; extFilter.used = 'unused'; } },
        { label: '已引用归档', count: bf.used, active: extFilter.used === 'used', onClick: () => { extFilter.flag = ''; extFilter.used = 'used'; } },
        { label: '已忽略', count: bf.ignored, active: extFilter.flag === 'ignored', onClick: () => { extFilter.flag = 'ignored'; extFilter.used = ''; } }
      ]));
      const srcNodes = [
        { label: '全部采集信源', count: bf.all, active: !extFilter.source, onClick: () => { extFilter.source = ''; } },
        ...(facets.by_source || []).map((s) => ({
          label: s.key, count: s.count, active: extFilter.source === s.key, onClick: () => { extFilter.source = s.key; }
        }))
      ];
      box.append(makeGroup('采集信源', true, srcNodes));
    }

    async function refreshDatastoreExtension() {
      const spec = activeExtSpec;
      if (!headlessEnabled || !spec) return;
      const listEl = $('news-list');
      const statsEl = $('news-stats-bar');
      try {
        extFilter.q = ($('news-search-input')?.value || '').trim();
        extFilter.sort = $('news-sort-select')?.value || 'heat';
        const params = new URLSearchParams();
        if (extFilter.q) params.set('q', extFilter.q);
        if (extFilter.source) params.set('source', extFilter.source);
        if (extFilter.flag) params.set('flag', extFilter.flag);
        if (extFilter.used) params.set('used', extFilter.used);
        params.set('sort', extFilter.sort);
        params.set('limit', '80');
        const data = await apiJson(`${spec.query_endpoint}?${params.toString()}`);
        extRecordCount = Number(data.clusters_total || data.total || 0);
        statsEl.textContent = `命中 ${(data.items || []).length} 条 · 总记录 ${extRecordCount} · 置顶 ${data.pinned_count || 0}`;
        renderDatastoreTree(data.facets);
        listEl.replaceChildren();
        const items = data.items || [];
        if (!items.length) { listEl.append(el('div', '当前筛选条件下暂无匹配记录。', 'card muted small-note')); return; }
        for (const it of items) {
          const card = el('article', '', `news-item${it.editorial_flag === 'pinned' ? ' is-pinned' : it.editorial_flag === 'ignored' ? ' is-ignored' : ''}`);
          const head = el('div', '', 'news-item-head');
          const tw = el('div', '', 'news-title-wrap');
          const a = el('a', it.zh_title || it.title || '(无标题)', 'news-title-link');
          const u = it.primary_source_url || it.url;
          if (typeof u === 'string' && /^https?:\/\//i.test(u)) { a.href = u; a.target = '_blank'; a.rel = 'noopener noreferrer'; }
          tw.append(a);
          const acts = el('div', '', 'actions-row');
          if (spec.flag_endpoint) {
            const mk = (lbl, flg, cls) => {
              const b = el('button', lbl, cls); b.type = 'button';
              b.addEventListener('click', async () => {
                try { await apiJson(spec.flag_endpoint, { method: 'POST', body: { id: it.id, flag: flg } }); void refreshDatastoreExtension(); } catch {}
              });
              return b;
            };
            acts.append(
              mk(it.editorial_flag === 'pinned' ? '取消置顶' : '置顶精选', it.editorial_flag === 'pinned' ? 'normal' : 'pinned', 'btn soft sm'),
              mk(it.editorial_flag === 'ignored' ? '恢复' : '忽略', it.editorial_flag === 'ignored' ? 'normal' : 'ignored', 'btn sm')
            );
          }
          head.append(tw, acts);
          const meta = el('div', '', 'news-meta');
          meta.append(el('span', ORIGIN_LABELS[it.primary_source_type] || it.source || '来源', 'mini-badge accent'));
          card.append(head, meta);
          if (it.key_takeaway || it.summary) card.append(el('p', it.key_takeaway || it.summary, 'news-summary'));
          listEl.append(card);
        }
      } catch (err) {
        if (statsEl) statsEl.textContent = `加载数据失败：${err?.error || err?.code || '未知错误'}`;
      }
    }

    function renderArtifactDetail(art) {
      const stage = $('media-episode-detail');
      if (!stage) return;
      stage.replaceChildren();
      if (!art) {
        stage.append(el('div', '当前还没有带血缘记录的交付产物，可在左侧展开原始文件目录查看。', 'card muted small-note'));
        return;
      }
      const files = art.files || {};
      const mediaUrl = (rel, dl = false) => {
        if (!rel) return '';
        const enc = rel.split('/').map(encodeURIComponent).join('/');
        return dl ? `/api/media/file/${enc}?download=1${authQuery('&')}` : `/api/media/file/${enc}${authQuery('?')}`;
      };
      const playCard = el('section', '', 'card');
      const head = el('div', '', 'ep-studio-head');
      const tb = el('div');
      tb.append(el('h2', art.episode_title || art.title || art.episode_id));
      const meta = el('div', '', 'news-meta');
      meta.append(el('span', art.card_id || '未知卡带', 'mini-badge accent'));
      if (art.created_at) meta.append(el('span', art.created_at, 'mini-badge muted'));
      if (art.duration_sec) meta.append(el('span', fmtDuration(art.duration_sec), 'mini-badge muted'));
      tb.append(meta);
      const cta = el('div', '', 'actions-row');
      if (files.video) {
        const dl = el('a', '下载视频', 'btn soft sm'); dl.href = mediaUrl(files.video, true); dl.download = basenameOf(files.video); cta.append(dl);
      }
      head.append(tb, cta);
      playCard.append(head);
      if (files.video) {
        const v = document.createElement('video');
        v.className = 'episode-video'; v.controls = true; v.preload = 'metadata';
        if (files.cover) v.poster = mediaUrl(files.cover);
        v.src = mediaUrl(files.video);
        playCard.append(v);
      } else if (files.cover) {
        const img = document.createElement('img'); img.src = mediaUrl(files.cover); img.style.maxWidth = '100%'; img.style.borderRadius = '8px';
        playCard.append(img);
      }
      stage.append(playCard);
    }

    function renderArtifactsListFromCache() {
      const epListEl = $('media-episode-list');
      const rawListEl = $('media-raw-files-list');
      if (!mediaCache || !epListEl) return;
      const all = mediaCache.artifacts || mediaCache.episodes || [];
      const items = mediaCache.items || [];
      const filtered = artifactCardFilter ? all.filter((a) => a.card_id === artifactCardFilter) : all;
      epListEl.replaceChildren();
      if (filtered.length) {
        if (!selectedArtifactId || !filtered.some((e) => e.episode_id === selectedArtifactId)) selectedArtifactId = filtered[0].episode_id;
        for (const art of filtered) {
          const btn = el('button', '', `episode-card${art.episode_id === selectedArtifactId ? ' active' : ''}`);
          btn.type = 'button';
          btn.append(el('div', art.episode_title || art.episode_id, 'ep-card-title'));
          btn.addEventListener('click', () => { selectedArtifactId = art.episode_id; renderArtifactsListFromCache(); });
          epListEl.append(btn);
        }
        renderArtifactDetail(filtered.find((e) => e.episode_id === selectedArtifactId) || filtered[0]);
      } else {
        epListEl.append(el('div', '暂无带血缘记录的产物。', 'sb-hint'));
        renderArtifactDetail(null);
      }
      rawListEl?.replaceChildren(...items.map((it) => {
        const row = el('div', '', 'raw-file-row');
        row.append(el('span', it.rel_path, 'raw-file-name'), el('span', fmtBytes(it.size_bytes), 'muted'));
        return row;
      }));
    }

    async function refreshArtifactsVault() {
      if (!headlessEnabled) return;
      try {
        const data = await apiJson('/api/media');
        mediaCache = data;
        const artifacts = data.artifacts || data.episodes || [];
        const items = data.items || [];
        if ($('media-stats-bar')) $('media-stats-bar').textContent = `${artifacts.length} 份血缘产物 · ${items.length} 个文件（${fmtBytes(data.total_bytes)}）`;
        if ($('media-raw-count')) $('media-raw-count').textContent = String(items.length);
        const span = $('dash-artifacts-btn')?.querySelector('span:last-child');
        if (span) span.textContent = `产物归档 (${artifacts.length || items.length})`;
        renderArtifactsListFromCache();
      } catch {}
    }

    async function loadJsonIndexModal() {
      const pre = $('json-index-pre');
      if (!pre) return;
      pre.textContent = '正在拉取 /api/index…';
      if ($('json-index-raw-link')) $('json-index-raw-link').href = `/api/index${authQuery('?')}`;
      try {
        pre.textContent = JSON.stringify(await apiJson('/api/index'), null, 2);
      } catch (err) {
        pre.textContent = JSON.stringify({ ok: false, error: err?.error || err?.code || 'failed' }, null, 2);
      }
    }

    // ==================== 事件绑定 ====================
    $('dash-create-btn')?.addEventListener('click', () => openCreateInstModal());
    $('dash-hero-create-btn')?.addEventListener('click', () => openCreateInstModal());
    $('dash-artifacts-btn')?.addEventListener('click', () => void openArtifactsScreen());
    $('artifacts-back-btn')?.addEventListener('click', () => void openDashboard());
    $('room-back-btn')?.addEventListener('click', () => void openDashboard());
    $('fleet-refresh-btn')?.addEventListener('click', () => void refreshDashboard());
    $('inst-refresh-btn')?.addEventListener('click', () => { if (selectedInstanceId) void loadInstanceRoom(selectedInstanceId); });
    $('room-mat-refresh-btn')?.addEventListener('click', () => {
      const c = getCardById(currentInstDetail?.instance?.card_id);
      if (c) { roomMatState = null; void refreshCurrentRoomVaults(c); }
    });
    $('live-banner-close')?.addEventListener('click', hideLiveBanner);

    $('room-switcher')?.addEventListener('change', (ev) => {
      const id = ev.target.value;
      if (id && id !== selectedInstanceId) void openInstanceRoom(id, roomSubTab);
    });

    $('dash-filter-pills')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-dfilter]');
      if (!btn) return;
      dashFilter = btn.dataset.dfilter;
      for (const b of $('dash-filter-pills').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      instancesPort.renderDashboardRooms($('dash-room-grid'), $('inst-count-badge'), {
        instances: instancesCache, cards, INST_STATES, filter: dashFilter, thumbMap: dashThumbCache,
        supplyByCard: supplyChainCache?.by_card || {}, nowEpoch: lastNowEpoch,
        onEnterRoom: (id) => void openInstanceRoom(id, 'overview'),
        onQuickWake: (inst) => void runInstanceWake(inst.id, inst.name),
        onCreateNew: () => openCreateInstModal(cards[0]?.id || null)
      });
    });

    $('dash-fleet-toggle')?.addEventListener('click', () => {
      fleetDockOpen = !fleetDockOpen;
      if (!fleetDockOpen && fullscreenDock === 'fleet') fullscreenDock = null;
      syncDockClasses();
    });
    $('room-steward-toggle')?.addEventListener('click', () => {
      roomDockOpen = !roomDockOpen;
      if (!roomDockOpen && fullscreenDock === 'room') fullscreenDock = null;
      syncDockClasses();
    });
    document.querySelectorAll('.sd-expand-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        const tgt = btn.dataset.dockTarget;
        fullscreenDock = fullscreenDock === tgt ? null : tgt;
        if (fullscreenDock === 'fleet') fleetDockOpen = true;
        if (fullscreenDock === 'room') roomDockOpen = true;
        syncDockClasses();
      });
    });
    document.querySelectorAll('.sd-collapse-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        const tgt = btn.dataset.dockTarget;
        if (fullscreenDock === tgt) fullscreenDock = null;
        if (tgt === 'fleet') fleetDockOpen = false;
        if (tgt === 'room') roomDockOpen = false;
        syncDockClasses();
      });
    });

    $('inst-subtabs')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-itab]');
      if (btn) setRoomTab(btn.dataset.itab);
    });
    $('inst-mem-filter-pills')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-mfilter]');
      if (!btn) return;
      instMemFilter = btn.dataset.mfilter;
      for (const b of $('inst-mem-filter-pills').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      renderCurrentInstanceTables();
    });
    $('inst-mem-search')?.addEventListener('input', (ev) => { instMemQuery = ev.target.value || ''; renderCurrentInstanceTables(); });
    $('inst-log-filter-pills')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-lfilter]');
      if (!btn) return;
      instLogFilter = btn.dataset.lfilter;
      for (const b of $('inst-log-filter-pills').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      renderCurrentInstanceTables();
    });
    $('inst-log-more-btn')?.addEventListener('click', () => {
      instShowAllLogs = !instShowAllLogs;
      $('inst-log-more-btn').textContent = instShowAllLogs ? '仅看最近 25 条' : '显示全部';
      renderCurrentInstanceTables();
    });

    $('inst-wake-btn')?.addEventListener('click', () => {
      if (selectedInstanceId) void runInstanceWake(selectedInstanceId, currentInstDetail?.instance?.name || '实例');
    });
    $('inst-toggle-btn')?.addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      const inst = currentInstDetail?.instance;
      try {
        await request({ op: 'instance_toggle', instance_id: selectedInstanceId, action: inst?.status === 'paused' ? 'resume' : 'pause' });
        await loadInstanceRoom(selectedInstanceId);
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-catchup-btn')?.addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      try { await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'catch_up_once' }); await loadInstanceRoom(selectedInstanceId); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-skip-btn')?.addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      try { await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'skip_to_next' }); await loadInstanceRoom(selectedInstanceId); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('room-reflect-now-btn')?.addEventListener('click', () => void triggerManualReflection());
    $('inst-wd-reflect-btn')?.addEventListener('click', () => void triggerManualReflection());

    $('inst-hot-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!selectedInstanceId) return;
      const inputs = Object.fromEntries(instHotFields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
      try {
        await request({ op: 'instance_update_inputs', instance_id: selectedInstanceId, inputs });
        await loadInstanceRoom(selectedInstanceId);
        showToast('热更新参数已保存，下一轮生效');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });

    $('inst-edit-trigger')?.addEventListener('change', (ev) => {
      const k = ev.target.value;
      $('inst-edit-interval-wrap')?.classList.toggle('hidden', k !== 'interval');
      $('inst-edit-daily-wrap')?.classList.toggle('hidden', k !== 'daily_at');
      if ($('inst-edit-interval')) $('inst-edit-interval').disabled = k !== 'interval';
    });
    $('inst-trigger-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!selectedInstanceId) return;
      const trigger_kind = $('inst-edit-trigger').value;
      const runHrs = Math.max(0, Number($('inst-edit-run-hours')?.value || 0));
      const maxRounds = Math.max(0, Math.round(Number($('inst-edit-max-rounds')?.value || 0)));
      const wakeTarget = $('inst-edit-wake-target')?.value ?? '';
      const wakeFresh = Math.max(0, Math.round(Number($('inst-edit-wake-fresh')?.value || 0)));
      try {
        await request({
          op: 'instance_update_trigger',
          instance_id: selectedInstanceId,
          trigger_kind,
          interval_secs: trigger_kind === 'interval' ? Number($('inst-edit-interval').value || 3600) : null,
          daily_time: trigger_kind === 'daily_at' ? ($('inst-edit-daily-time')?.value || '08:00') : null,
          tz_offset_mins: -new Date().getTimezoneOffset(),
          run_for_secs: Math.round(runHrs * 3600),
          max_rounds: maxRounds,
          on_complete_wake_instance_id: wakeTarget,
          auto_wake_on_fresh_count: wakeFresh
        });
        await loadInstanceRoom(selectedInstanceId);
        showToast('运行排程与跨房联动设置已更新');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });

    $('inst-watchdog-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!selectedInstanceId) return;
      try {
        await request({
          op: 'instance_update_watchdog',
          instance_id: selectedInstanceId,
          enabled: $('inst-wd-enabled')?.value === 'true',
          empty_output_streak_threshold: Number($('inst-wd-empty-streak')?.value || 2),
          reflect_every_n_rounds: Number($('inst-wd-reflect-every')?.value || 5)
        });
        await loadInstanceRoom(selectedInstanceId);
        showToast('看门狗与周期复盘 Loop 配置已保存');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });

    $('inst-delete-btn')?.addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      const btn = $('inst-delete-btn');
      if (!deleteConfirmPending) {
        deleteConfirmPending = true;
        if (global.CFIcons?.setBtn) global.CFIcons.setBtn(btn, 'trash', '再次点击确认删除', { size: 13 });
        else btn.textContent = '再次点击确认删除';
        clearTimeout(deleteConfirmTimer);
        deleteConfirmTimer = setTimeout(() => {
          deleteConfirmPending = false;
          if (global.CFIcons?.setBtn) global.CFIcons.setBtn(btn, 'trash', '删除此实例房间', { size: 13 });
        }, 4000);
        return;
      }
      clearTimeout(deleteConfirmTimer);
      deleteConfirmPending = false;
      try {
        await request({ op: 'instance_delete', instance_id: selectedInstanceId });
        selectedInstanceId = null;
        currentInstDetail = null;
        showToast('已删除该实例房间');
        await openDashboard();
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      } finally {
        if (global.CFIcons?.setBtn) global.CFIcons.setBtn(btn, 'trash', '删除此实例房间', { size: 13 });
      }
    });

    $('inst-trigger')?.addEventListener('change', syncCreateTriggerUI);
    $('inst-card-select')?.addEventListener('change', () => {
      const card = getCardById($('inst-card-select').value);
      instCreatePresetId = card?.default_preset_id || null;
      renderCreateCardInputs(card);
    });
    $('inst-create-close')?.addEventListener('click', closeCreateInstModal);
    $('inst-create-cancel')?.addEventListener('click', closeCreateInstModal);
    $('inst-create-modal')?.addEventListener('click', (ev) => { if (ev.target === $('inst-create-modal')) closeCreateInstModal(); });
    $('inst-create-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      $('inst-create-error').textContent = '';
      const inputs = Object.fromEntries(instCreateFields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
      const trigger_kind = $('inst-trigger').value;
      const runHrs = Math.max(0, Number($('inst-run-hours')?.value || 0));
      const maxRounds = Math.max(0, Math.round(Number($('inst-max-rounds')?.value || 0)));
      const wakeTarget = ($('inst-wake-target')?.value || '').trim();
      try {
        const res = await request({
          op: 'instance_create',
          card_id: $('inst-card-select').value,
          name: $('inst-name').value.trim(),
          trigger_kind,
          interval_secs: trigger_kind === 'interval' ? Number($('inst-interval').value) : null,
          daily_time: trigger_kind === 'daily_at' ? ($('inst-daily-time')?.value || '08:00') : null,
          tz_offset_mins: -new Date().getTimezoneOffset(),
          inputs,
          missed_ask_threshold: Number($('inst-missed-threshold').value) || 3,
          run_for_secs: runHrs > 0 ? Math.round(runHrs * 3600) : null,
          max_rounds: maxRounds > 0 ? maxRounds : null,
          on_complete_wake_instance_id: wakeTarget || null
        });
        $('inst-name').value = '';
        closeCreateInstModal();
        showToast(`已创建并进入实例房间「${res.instance.name}」`);
        await openInstanceRoom(res.instance.id, 'overview');
      } catch (err) { $('inst-create-error').textContent = errorText(err); }
    });

    // 管家聊天提交 & Enter 快捷发送
    $('fleet-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const msg = $('fleet-input').value.trim();
      if (!msg) return;
      $('fleet-input').value = '';
      await askFleet(msg);
    });
    $('steward-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const msg = $('steward-input').value.trim();
      if (!msg) return;
      $('steward-input').value = '';
      await askSteward(msg);
    });
    $('steward-chips')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-prompt]');
      if (btn) void askSteward(btn.dataset.prompt);
    });
    for (const [taId, formId] of [['fleet-input', 'fleet-form'], ['steward-input', 'steward-form']]) {
      $(taId)?.addEventListener('keydown', (ev) => {
        if (ev.key === 'Enter' && !ev.shiftKey && !ev.isComposing) {
          ev.preventDefault();
          $(formId)?.requestSubmit();
        }
      });
    }

    $('steward-open-engine-btn')?.addEventListener('click', () => void openStewardEngineModal());
    $('fleet-open-engine-btn')?.addEventListener('click', () => void openStewardEngineModal());
    $('dash-env-btn')?.addEventListener('click', () => void openEnvHealthModal());
    $('room-env-btn')?.addEventListener('click', () => void openEnvHealthModal());
    $('eh-close')?.addEventListener('click', () => $('env-health-modal')?.classList.add('hidden'));
    $('eh-cancel-btn')?.addEventListener('click', () => $('env-health-modal')?.classList.add('hidden'));
    $('eh-recheck-btn')?.addEventListener('click', () => void refreshEnvHealth(true));
    $('eh-save-btn')?.addEventListener('click', () => void saveEnvHealthKeys());
    $('env-health-modal')?.addEventListener('click', (ev) => { if (ev.target === $('env-health-modal')) $('env-health-modal').classList.add('hidden'); });
    $('steward-confirm-policy')?.addEventListener('change', (ev) => void updateConfirmPolicyQuick(ev.target.value));
    $('fleet-confirm-policy')?.addEventListener('change', (ev) => void updateConfirmPolicyQuick(ev.target.value));
    $('se-close')?.addEventListener('click', () => $('steward-engine-modal')?.classList.add('hidden'));
    $('se-cancel-btn')?.addEventListener('click', () => $('steward-engine-modal')?.classList.add('hidden'));
    $('steward-engine-modal')?.addEventListener('click', (ev) => { if (ev.target === $('steward-engine-modal')) $('steward-engine-modal').classList.add('hidden'); });
    $('se-mode-picker')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('[data-se-mode]');
      if (!btn) return;
      seDraftMode = btn.dataset.seMode;
      applySeModeUI();
    });
    $('se-provider')?.addEventListener('change', (ev) => populateProviderPresetFields(ev.target.value, true));
    $('se-save-btn')?.addEventListener('click', () => void saveStewardEngine(true));
    $('se-test-btn')?.addEventListener('click', () => void testStewardEngine());

    // 弹窗关闭与外观切换
    const applyTheme = (t) => {
      document.documentElement.dataset.theme = t;
      try { localStorage.setItem(THEME_KEY, t); } catch {}
      for (const btn of $('theme-picker')?.querySelectorAll('.theme-card') || []) {
        btn.classList.toggle('active', btn.dataset.themeVal === t);
      }
    };
    $('btn-settings')?.addEventListener('click', () => $('modal-mask')?.classList.remove('hidden'));
    $('room-settings-btn')?.addEventListener('click', () => $('modal-mask')?.classList.remove('hidden'));
    $('lb-close-btn')?.addEventListener('click', closeLightbox);
    $('lb-reveal-btn')?.addEventListener('click', () => void revealMediaToken(lightboxToken));
    $('media-lightbox')?.addEventListener('click', (ev) => {
      if (ev.target === $('media-lightbox') || ev.target === $('media-lightbox')?.querySelector('.lightbox-stage')) closeLightbox();
    });

    // 左侧管家柱拖拽调宽（与设计台完全一致）
    document.querySelectorAll('.rail-resizer').forEach((handle) => {
      handle.addEventListener('mousedown', (ev) => {
        ev.preventDefault();
        document.body.classList.add('is-resizing-left');
        const onMove = (e) => {
          const w = Math.max(280, Math.min(600, Math.round(e.clientX)));
          document.documentElement.style.setProperty('--left-w', `${w}px`);
        };
        const onUp = () => {
          document.body.classList.remove('is-resizing-left');
          window.removeEventListener('mousemove', onMove);
          window.removeEventListener('mouseup', onUp);
        };
        window.addEventListener('mousemove', onMove);
        window.addEventListener('mouseup', onUp);
      });
    });
    $('modal-close')?.addEventListener('click', () => $('modal-mask')?.classList.add('hidden'));
    $('modal-done')?.addEventListener('click', () => $('modal-mask')?.classList.add('hidden'));
    $('modal-mask')?.addEventListener('click', (ev) => { if (ev.target === $('modal-mask')) $('modal-mask').classList.add('hidden'); });
    $('theme-picker')?.addEventListener('click', (ev) => {
      const card = ev.target.closest('.theme-card[data-theme-val]');
      if (card) applyTheme(card.dataset.themeVal);
    });
    try { const t = localStorage.getItem(THEME_KEY); if (t) applyTheme(t); } catch {}

    $('btn-json-index')?.addEventListener('click', () => { $('json-index-modal')?.classList.remove('hidden'); void loadJsonIndexModal(); });
    $('json-index-close')?.addEventListener('click', () => $('json-index-modal')?.classList.add('hidden'));
    $('json-index-modal')?.addEventListener('click', (ev) => { if (ev.target === $('json-index-modal')) $('json-index-modal').classList.add('hidden'); });
    $('json-index-refresh')?.addEventListener('click', () => void loadJsonIndexModal());
    $('json-index-copy')?.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText($('json-index-pre')?.textContent || ''); showToast('已复制 AI JSON 索引'); } catch {}
    });

    $('vault-modal-close')?.addEventListener('click', closeVaultWorkbench);
    $('vault-modal-reload')?.addEventListener('click', () => { if (activeVaultSpec) openVaultWorkbench(activeVaultSpec); });
    $('vault-workbench-modal')?.addEventListener('click', (ev) => { if (ev.target === $('vault-workbench-modal')) closeVaultWorkbench(); });

    $('rm-modal-close')?.addEventListener('click', closeMaterialModal);
    $('runtime-material-modal')?.addEventListener('click', (ev) => { if (ev.target === $('runtime-material-modal')) closeMaterialModal(); });

    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') {
        if ($('media-lightbox') && !$('media-lightbox').classList.contains('hidden')) closeLightbox();
        else if ($('env-health-modal') && !$('env-health-modal').classList.contains('hidden')) $('env-health-modal').classList.add('hidden');
        else if ($('runtime-material-modal') && !$('runtime-material-modal').classList.contains('hidden')) closeMaterialModal();
        else if ($('vault-workbench-modal') && !$('vault-workbench-modal').classList.contains('hidden')) closeVaultWorkbench();
        else if (fullscreenDock) { fullscreenDock = null; syncDockClasses(); }
      }
    });

    $('news-filter-form')?.addEventListener('submit', (ev) => { ev.preventDefault(); void refreshDatastoreExtension(); });
    $('news-sort-select')?.addEventListener('change', () => void refreshDatastoreExtension());
    $('news-refresh-btn')?.addEventListener('click', () => void refreshDatastoreExtension());
    $('news-reset-tree-btn')?.addEventListener('click', () => {
      extFilter = { q: '', flag: '', used: '', evidence: '', origin_type: '', source: '', sort: 'heat' };
      if ($('news-search-input')) $('news-search-input').value = '';
      void refreshDatastoreExtension();
    });
    $('media-refresh-btn')?.addEventListener('click', () => void refreshArtifactsVault());
    $('artifact-card-filter')?.addEventListener('change', () => { artifactCardFilter = $('artifact-card-filter').value || ''; renderArtifactsListFromCache(); });
    $('btn-notify-test')?.addEventListener('click', async () => {
      const btn = $('btn-notify-test'); btn.disabled = true;
      try { const res = await apiJson('/api/notify/test', { method: 'POST', body: {} }); showToast(`测试邮件已发送至 ${res.to || '目标邮箱'}`); }
      catch (err) { showToast(err?.error || '邮件发送失败'); }
      finally { btn.disabled = false; }
    });

    // ==================== 实时事件推送监听 ====================
    function handlePushEvent(ev) {
      if (!ev) return;
      if (ev.kind === 'instance_running') {
        activeInstSteps = [];
        if (activeInstId !== ev.request_id) {
          const instObj = instancesCache.find((i) => i.id === ev.request_id);
          startLiveTicker(ev.request_id, `「${instObj?.name || '定时实例'}」`);
        }
        return;
      }
      if (ev.kind === 'instance_step' && ev.step_id) {
        activeRunStepText = `${ev.step_id}（${STEP_STATES[ev.status] || ev.status}）`;
        if (ev.request_id === selectedInstanceId) {
          const found = activeInstSteps.find((s) => s.id === ev.step_id);
          if (found) found.status = ev.status;
          else activeInstSteps.push({ id: ev.step_id, status: ev.status });
          singlePort.renderSteps($('inst-step-strip'), activeInstSteps, STEP_STATES);
        }
        return;
      }
      if (ev.kind === 'instance_updated') {
        if (currentScreen === 'room' && selectedInstanceId) void loadInstanceRoom(selectedInstanceId);
        else if (currentScreen === 'dashboard') void refreshDashboard();
        if (headlessEnabled) void refreshArtifactsVault();
      }
    }

    if (global.__TAURI__?.event?.listen) {
      global.__TAURI__.event.listen('relay:event', (event) => handlePushEvent(event.payload));
    } else if (IS_WEB_HEADLESS && typeof global.EventSource === 'function') {
      const es = new global.EventSource(`/api/events${authQuery('?')}`);
      es.addEventListener('relay:event', (msg) => { try { handlePushEvent(JSON.parse(msg.data)); } catch {} });
      global.addEventListener('pagehide', () => es.close());
    }

    // ==================== 启动初始化 ====================
    (async () => {
      try {
        const [catalog, health] = await Promise.all([
          request({ op: 'catalog' }),
          IS_WEB_HEADLESS ? apiJson('/api/health').catch(() => null) : Promise.resolve(null)
        ]);
        if (!['author', 'runtime'].includes(catalog.role)) throw { code: 'operation.denied' };
        if (catalog.role === 'author') {
          const back = el('a', '← 返回设计台', 'button');
          back.href = `author.html${PREVIEW ? '?preview=1' : ''}`;
          back.dataset.testid = 'back-author';
          $('role-navigation')?.append(back);
        }
        cards = catalog.cards || [];
        void refreshStewardEngine();
        void refreshEnvHealth(false);

        if ($('inst-card-select')) {
          $('inst-card-select').replaceChildren(...cards.map((c) => {
            const opt = el('option', c.title); opt.value = c.id; return opt;
          }));
        }

        if (health?.mode === 'headless') {
          headlessEnabled = true;
          mountedExtensions = Array.isArray(health.mounted_extensions) ? health.mounted_extensions : [];
          cardFlows = (health.card_flows && typeof health.card_flows === 'object') ? health.card_flows : {};
          $('dash-artifacts-btn')?.classList.remove('hidden');
          $('btn-json-index')?.classList.remove('hidden');
          $('headless-settings-box')?.classList.remove('hidden');
          if ($('headless-smtp-status')) {
            $('headless-smtp-status').textContent = health.smtp_enabled ? '邮件通知：✓ 已启用' : '邮件通知：未配置（请在 local.env 填 CF_SMTP_USER/PASS）';
          }
          void refreshArtifactsVault();
        }

        const hash = (location.hash || '').replace(/^#/, '');
        if (hash.startsWith('room/')) {
          const targetId = decodeURIComponent(hash.slice(5));
          await openInstanceRoom(targetId, 'overview');
        } else if (hash === 'artifacts' && headlessEnabled) {
          await openArtifactsScreen();
        } else {
          await openDashboard();
        }
      } catch (err) {
        if ($('dash-load-error')) $('dash-load-error').textContent = `无法加载运行台配置：${errorText(err)}`;
      }
    })();
  }

  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mountRuntimeDesk, { once: true });
    else mountRuntimeDesk();
  }

  const port = { mountRuntimeDesk };
  if (typeof module !== 'undefined' && module.exports) module.exports = port;
  global.CFRuntimeShell = port;
})(typeof window !== 'undefined' ? window : globalThis);
