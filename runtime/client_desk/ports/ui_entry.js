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
    return Promise.reject({ code: 'operation.denied', message: '请通过桌面端 cf-runtime 或无头服务打开客户运行台。' });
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
    const s = {
      // 核心顶层路由：'dashboard'（引导+仪表盘） | 'room'（专属实例房间） | 'artifacts'（无头产物归档）
      currentScreen: 'dashboard',
      cards: [],
      instancesCache: [],
      selectedInstanceId: null,
      currentInstDetail: null,
      dashFilter: 'all',

      // 左侧 AI 管家柱状态：首页与房间保持一致，默认展开（与设计台完全一致的空间感，随时可收起/拉宽/全屏）
      fleetDockOpen: true,
      roomDockOpen: true,
      fullscreenDock: null, // null | 'fleet' | 'room'

      // 房间内分页与过滤
      roomSubTab: 'overview', // overview | materials | config | logs | ext
      selectedRoundId: null,
      roundMediaCache: new Map(),
      dashThumbCache: {},
      dashMediaCache: {},
      lightboxToken: null,
      instMemFilter: 'all',
      instMemQuery: '',
      instLogFilter: 'all',
      instShowAllLogs: false,
      deleteConfirmPending: false,
      deleteConfirmTimer: null,

      // 房间内嵌原料与素材仓状态（完全属于当前实例房间）
      roomVaultSummaries: [],
      roomMatState: null,

      // 表单草稿状态
      instCreateFields: [],
      instCreatePresetId: null,
      instHotFields: [],
      instHotPresetId: null,

      // 弹窗原料浏览器状态（参数旁一键预览）
      activeMaterialState: null,

      // 管家引擎配置状态
      stewardEngineMeta: { config: null, provider_presets: [], agent_drivers: [] },
      seDraftMode: 'api_direct',
      seDraftDriverId: 'antigravity',

      // 跨实例共享数据仓余粮缓存、零命令行环境体检与燃料版本槽状态
      supplyChainCache: { by_card: {}, shared_stores: [] },
      lastNowEpoch: 0,
      envHealthState: null,
      opsTab: 'fuel',
      opsUsage: null,
      opsReleases: [],

      // 无头模式扩展状态
      headlessEnabled: false,
      mountedExtensions: [],
      cardFlows: {},
      activeVaultSpec: null,
      activeExtSpec: null,
      extRecordCount: 0,
      mediaCache: null,
      selectedArtifactId: null,
      artifactCardFilter: '',
      extFilter: { q: '', flag: '', used: '', evidence: '', origin_type: '', source: '', sort: 'heat' },
      extAllExpanded: false,

      // 实时执行计时状态
      activeInstId: null,
      activeInstSteps: [],
      activeRunStartedAt: 0,
      activeRunStepText: '',
      activeRunTimer: null
    };

    const f = {};

    const showToast = (msg) => {
      const t = $('toast');
      if (!t) return;
      t.textContent = msg;
      t.classList.add('show');
      clearTimeout(showToast._t);
      showToast._t = setTimeout(() => t.classList.remove('show'), 2800);
    };

    function getCardById(cardId) {
      return s.cards.find((c) => c.id === cardId) || null;
    }

    function getCardExtension(cardId) {
      if (!cardId || !Array.isArray(s.mountedExtensions)) return null;
      return s.mountedExtensions.find((ext) => Array.isArray(ext.card_ids) && ext.card_ids.includes(cardId)) || null;
    }

    function getCardFlow(cardId) {
      if (!cardId || !s.cardFlows || typeof s.cardFlows !== 'object') return null;
      return s.cardFlows[cardId] || null;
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
      return s.activeRunStartedAt ? Math.max(0, Math.floor((Date.now() - s.activeRunStartedAt) / 1000)) : 0;
    }

    function stopLiveTicker() {
      clearInterval(s.activeRunTimer);
      s.activeRunTimer = null;
      s.activeInstId = null;
    }

    function startLiveTicker(instId, label) {
      stopLiveTicker();
      s.activeInstId = instId;
      s.activeRunStartedAt = Date.now();
      s.activeRunStepText = '正在拉起卡带工具…';
      const tick = () => {
        const sec = elapsedSecs();
        const stepPart = s.activeRunStepText ? ` · ${s.activeRunStepText}` : '';
        const jumpBtns = [];
        if (s.currentScreen !== 'room' || s.selectedInstanceId !== instId) {
          const jb = el('button', '进入该房间查看', 'btn soft sm');
          jb.type = 'button';
          jb.addEventListener('click', () => void openInstanceRoom(instId, 'overview'));
          jumpBtns.push(jb);
        }
        setLiveBanner('running', `${label}执行中（已耗时 ${sec}s）${stepPart}`, jumpBtns);
        if (s.selectedInstanceId === instId) {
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
      s.activeRunTimer = setInterval(tick, 1000);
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
      const fFs = s.fullscreenDock === 'fleet' && s.currentScreen === 'dashboard';
      const rFs = s.fullscreenDock === 'room' && s.currentScreen === 'room';
      if (fDock) {
        fDock.classList.toggle('is-collapsed', !s.fleetDockOpen && !fFs);
        fDock.classList.toggle('is-fullscreen', fFs);
      }
      if (rDock) {
        rDock.classList.toggle('is-collapsed', !s.roomDockOpen && !rFs);
        rDock.classList.toggle('is-fullscreen', rFs);
      }

      $('dash-fleet-toggle')?.classList.toggle('hidden', s.fleetDockOpen || fFs);
      $('room-steward-toggle')?.classList.toggle('hidden', s.roomDockOpen || rFs);

      document.querySelectorAll('.sd-expand-btn').forEach((btn) => {
        const tgt = btn.dataset.dockTarget;
        const isFs = s.fullscreenDock === tgt;
        if (global.CFIcons?.setBtn) {
          global.CFIcons.setBtn(btn, isFs ? 'minimize' : 'maximize', '', { size: 13 });
        }
        btn.title = isFs ? '退出全屏' : '全屏展开';
      });
    }

    function syncScreenVisibility() {
      const isDash = s.currentScreen === 'dashboard';
      const isRoom = s.currentScreen === 'room';
      const isArt = s.currentScreen === 'artifacts';

      $('view-dashboard')?.classList.toggle('hidden', !isDash);
      $('view-room')?.classList.toggle('hidden', !isRoom);
      $('view-artifacts')?.classList.toggle('hidden', !isArt);

      if (s.fullscreenDock && ((s.fullscreenDock === 'fleet' && !isDash) || (s.fullscreenDock === 'room' && !isRoom))) {
        s.fullscreenDock = null;
      }
      syncDockClasses();
    }

    function openLightbox({ title, url, download_url, name, token }) {
      const mask = $('media-lightbox');
      const img = $('lb-img');
      if (!mask || !img || !url) return;
      s.lightboxToken = IS_WEB_HEADLESS ? null : (token || null);
      if ($('lb-title')) $('lb-title').textContent = title || name || '图片预览';
      img.src = url;
      img.alt = title || name || '';
      $('lb-reveal-btn')?.classList.toggle('hidden', IS_WEB_HEADLESS || !s.lightboxToken);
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
      s.lightboxToken = null;
    }

    async function revealMediaToken(token) {
      if (IS_WEB_HEADLESS || !token) return;
      try {
        const res = await request({ op: 'runtime_reveal_media', token });
        if (!res?.ok) showToast(res?.error || '无法打开文件目录');
      } catch (err) {
        showToast(errorText(err));
      }
    }

    const MAX_ROUND_MEDIA_CACHE = 100;
    const FORBIDDEN_MEDIA_NAMES = new Set([
      'card.json', 'bindings.json', 'author.json', 'runtime.json', 'api_config.json',
      'secrets.json', 'local.env', '.env', 'manifest.json', 'slots.json', 'presets.json'
    ]);

    function cacheRoundMedia(roundId, items) {
      if (!roundId) return;
      if (s.roundMediaCache.has(roundId)) s.roundMediaCache.delete(roundId);
      s.roundMediaCache.set(roundId, items);
      while (s.roundMediaCache.size > MAX_ROUND_MEDIA_CACHE) {
        const oldestKey = s.roundMediaCache.keys().next().value;
        s.roundMediaCache.delete(oldestKey);
      }
    }

    function classifyHeadlessMediaKind(rawPath) {
      if (typeof rawPath !== 'string') return null;
      const trimmed = rawPath.trim();
      if (!trimmed || !singlePort.isFilePathValue(trimmed)) return null;
      const name = basenameOf(trimmed).toLowerCase();
      if (!name || FORBIDDEN_MEDIA_NAMES.has(name) || name.endsWith('.env') || name.startsWith('.env.')) return null;
      const dot = name.lastIndexOf('.');
      const ext = dot >= 0 ? name.slice(dot + 1) : '';
      if (['mp4', 'webm', 'mov'].includes(ext)) return 'video';
      if (['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg'].includes(ext)) return 'image';
      if (['mp3', 'wav', 'm4a', 'ogg'].includes(ext)) return 'audio';
      if (['srt', 'vtt'].includes(ext)) return 'subtitle';
      if (['md', 'markdown'].includes(ext)) return 'markdown';
      if (ext === 'json') return 'json';
      if (ext === 'txt') return 'text';
      return null;
    }

    async function resolveMediaOutputs(outputs, { includeTextPreview = false } = {}) {
      const arr = Array.isArray(outputs) ? outputs : [];
      if (!arr.length) return [];
      if (!IS_WEB_HEADLESS) {
        const res = await request({ op: 'runtime_resolve_media', outputs: arr });
        return Array.isArray(res?.items) ? res.items : [];
      }
      const items = arr.map((entry) => {
        const label = entry?.label || '输出';
        const rawVal = entry?.value;
        const kind = classifyHeadlessMediaKind(rawVal);
        if (!kind) return { label, raw_value: rawVal, kind: 'scalar' };
        const trimmed = String(rawVal).trim();
        const qPath = encodeURIComponent(trimmed);
        return {
          label,
          raw_value: rawVal,
          kind,
          token: null,
          name: basenameOf(trimmed) || 'artifact',
          url: `/api/media/by-path?path=${qPath}${authQuery('&')}`,
          download_url: `/api/media/by-path?path=${qPath}&download=1${authQuery('&')}`,
          display_path: trimmed,
          text_preview: null
        };
      });
      if (includeTextPreview) {
        const docItems = items.filter((it) => ['subtitle', 'markdown', 'text', 'json'].includes(it.kind) && it.url);
        await Promise.all(docItems.map(async (it) => {
          try {
            const resp = await global.fetch(it.url, { headers: webHeaders() });
            if (!resp.ok) return;
            const text = await resp.text();
            if (text.length <= 64 * 1024) it.text_preview = text;
          } catch {}
        }));
      }
      return items;
    }

    function latestRoundSig(inst) {
      if (!inst) return '';
      if (inst.last_succeeded_round?.round_id) return String(inst.last_succeeded_round.round_id);
      const outs = Array.isArray(inst.last_outputs) ? inst.last_outputs : [];
      return `${inst.total_rounds || 0}:${outs.map((o) => String(o?.value || '')).join('|')}`;
    }

    function invalidateDashMedia(instId) {
      if (!instId) return;
      delete s.dashMediaCache[instId];
      delete s.dashThumbCache[instId];
    }

    async function hydrateDashboardThumbs(instances) {
      const list = Array.isArray(instances) ? instances : [];
      const liveIds = new Set(list.map((i) => i?.id).filter(Boolean));
      for (const id of Object.keys(s.dashMediaCache)) {
        if (!liveIds.has(id)) invalidateDashMedia(id);
      }
      let changed = false;
      const jobs = list.map(async (inst) => {
        if (!inst?.id) return;
        const sig = latestRoundSig(inst);
        if (s.dashMediaCache[inst.id] && s.dashMediaCache[inst.id].roundSig === sig) return;
        invalidateDashMedia(inst.id);
        const outs = Array.isArray(inst.last_succeeded_round?.outputs_summary) && inst.last_succeeded_round.outputs_summary.length
          ? inst.last_succeeded_round.outputs_summary
          : (Array.isArray(inst.last_outputs) ? inst.last_outputs : []);
        const mediaOuts = outs.filter((o) => typeof o?.value === 'string' && /\.(mp4|mov|webm|png|jpe?g|webp|gif)$/i.test(o.value.trim()));
        if (!mediaOuts.length) {
          s.dashMediaCache[inst.id] = { roundSig: sig, cover: '', extras: [], hasVideo: false };
          return;
        }
        try {
          const items = await resolveMediaOutputs(mediaOuts, { includeTextPreview: false });
          const imgs = items.filter((i) => i.kind === 'image' && i.url);
          const hasVideo = items.some((i) => i.kind === 'video' && i.url);
          const cover = imgs.find((i) => /cover|封面/i.test(`${i.label || ''} ${i.name || ''}`)) || imgs[0] || null;
          const extras = imgs.filter((i) => i !== cover).map((i) => i.url);
          s.dashMediaCache[inst.id] = { roundSig: sig, cover: cover?.url || '', extras, hasVideo };
          if (cover?.url) s.dashThumbCache[inst.id] = cover.url;
          changed = true;
        } catch {}
      });
      await Promise.all(jobs);
      if (changed && s.currentScreen === 'dashboard') {
        instancesPort.renderDashboardRooms($('dash-room-grid'), $('inst-count-badge'), {
          instances: s.instancesCache,
          cards: s.cards,
          INST_STATES,
          filter: s.dashFilter,
          thumbMap: s.dashThumbCache,
          supplyByCard: s.supplyChainCache?.by_card || {},
          nowEpoch: s.lastNowEpoch,
          onEnterRoom: (id) => void openInstanceRoom(id, 'overview'),
          onQuickWake: (inst) => void f.runInstanceWake(inst.id, inst.name),
          onCreateNew: () => f.openCreateInstModal(s.cards[0]?.id || null)
        });
        instancesPort.renderDashboardDeliverables($('dash-recent-grid'), $('dash-recent-section'), $('recent-count-badge'), {
          instances: s.instancesCache,
          cards: s.cards,
          mediaMap: s.dashMediaCache,
          onPlayDeliverable: (instId, roundId) => void openInstanceRoom(instId, 'overview', roundId)
        });
      }
    }

    async function openDashboard() {
      s.currentScreen = 'dashboard';
      s.fullscreenDock = null;
      syncScreenVisibility();
      await f.refreshDashboard();
      if (IS_WEB_HEADLESS && typeof history !== 'undefined') {
        try { history.replaceState(null, '', `${location.pathname}${location.search}#dashboard`); } catch {}
      }
    }

    async function openInstanceRoom(instanceId, tab = 'overview', preferredRoundId = null) {
      if (!instanceId) return openDashboard();
      if (preferredRoundId) s.selectedRoundId = preferredRoundId;
      else if (s.selectedInstanceId !== instanceId) s.selectedRoundId = null;
      s.selectedInstanceId = instanceId;
      s.currentScreen = 'room';
      s.fullscreenDock = null;
      s.deleteConfirmPending = false;
      syncScreenVisibility();
      f.setRoomTab(tab);
      await f.loadInstanceRoom(instanceId);
      if (IS_WEB_HEADLESS && typeof history !== 'undefined') {
        try { history.replaceState(null, '', `${location.pathname}${location.search}#room/${encodeURIComponent(instanceId)}`); } catch {}
      }
    }

    async function openArtifactsScreen() {
      if (!s.headlessEnabled) return;
      s.currentScreen = 'artifacts';
      s.fullscreenDock = null;
      syncScreenVisibility();
      await f.refreshArtifactsVault();
    }

    Object.assign(f, {
      showToast,
      getCardById,
      getCardExtension,
      getCardFlow,
      hideLiveBanner,
      setLiveBanner,
      elapsedSecs,
      stopLiveTicker,
      startLiveTicker,
      extractSummaryText,
      syncDockClasses,
      syncScreenVisibility,
      openLightbox,
      closeLightbox,
      revealMediaToken,
      cacheRoundMedia,
      resolveMediaOutputs,
      invalidateDashMedia,
      hydrateDashboardThumbs,
      openDashboard,
      openInstanceRoom,
      openArtifactsScreen
    });

    const ctx = {
      s,
      f,
      global,
      $,
      el,
      singlePort,
      instancesPort,
      STATES,
      STEP_STATES,
      INST_STATES,
      ORIGIN_LABELS,
      ERRORS,
      PREVIEW,
      THEME_KEY,
      WEB_TOKEN_KEY,
      IS_WEB_HEADLESS,
      getWebToken,
      webHeaders,
      authQuery,
      apiJson,
      request,
      errorText,
      fmtBytes,
      fmtDuration,
      basenameOf,
      escHtml,
      renderMaterialMarkdownHtml,
      renderMaterialJsonCards
    };

    const attachMaterials = global.CFRuntimeUiParts?.attachMaterials
      || (typeof require === 'function' ? require('./ui_materials.js') : null);
    const attachModals = global.CFRuntimeUiParts?.attachModals
      || (typeof require === 'function' ? require('./ui_modals.js') : null);
    const attachViews = global.CFRuntimeUiParts?.attachViews
      || (typeof require === 'function' ? require('./ui_views.js') : null);
    const attachEvents = global.CFRuntimeUiParts?.attachEvents
      || (typeof require === 'function' ? require('./ui_events.js') : null);

    attachMaterials(ctx);
    attachModals(ctx);
    attachViews(ctx);
    attachEvents(ctx);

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
        s.cards = catalog.cards || [];
        void f.refreshStewardEngine();
        void f.refreshEnvHealth(false);

        if ($('inst-card-select')) {
          $('inst-card-select').replaceChildren(...s.cards.map((c) => {
            const opt = el('option', c.title); opt.value = c.id; return opt;
          }));
        }

        if (health?.mode === 'headless') {
          s.headlessEnabled = true;
          s.mountedExtensions = Array.isArray(health.mounted_extensions) ? health.mounted_extensions : [];
          s.cardFlows = (health.card_flows && typeof health.card_flows === 'object') ? health.card_flows : {};
          $('dash-artifacts-btn')?.classList.remove('hidden');
          $('btn-json-index')?.classList.remove('hidden');
          $('headless-settings-box')?.classList.remove('hidden');
          if ($('headless-smtp-status')) {
            $('headless-smtp-status').textContent = health.smtp_enabled ? '邮件通知：✓ 已启用' : '邮件通知：未配置（请在 local.env 填 CF_SMTP_USER/PASS）';
          }
          void f.refreshArtifactsVault();
        }

        const hash = (location.hash || '').replace(/^#/, '');
        if (hash.startsWith('room/')) {
          const targetId = decodeURIComponent(hash.slice(5));
          await openInstanceRoom(targetId, 'overview');
        } else if (hash === 'artifacts' && s.headlessEnabled) {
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
