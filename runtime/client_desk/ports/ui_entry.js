/* R5 客户运行台 · 通用前端总装连接入口
 * 职责：唯一持有客户端运行台 IPC / HTTP 桥与事件流监听，装配 R5a（单次运行）与 R5b（长期实例），
 * 顶栏仅保留通用的「单次运行 / 长期实例 / 产物库」三分区；业务型数据面板仅由卡带通过 mounted_extensions 按需挂载。 */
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
  const RUN_META_KEY = 'cf.runtime.run_params.v1';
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
    active: '守护中',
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
    'run.conflict': '运行单号已被不同内容占用',
    'run.busy': '当前已有另一轮任务正在执行',
    'instance.busy': '当前实例已有在途轮次正在执行，请等待本轮结束',
    'run.capacity': '单次运行保险库永久槽位已满（32 条）',
    'run.storage': '存证落盘失败，请检查磁盘空间或文件占用后重试',
    'run.inputs': '运行输入不符合卡带契约要求',
    'run.arguments': '工具参数校验未通过',
    'run.timeout': '步骤执行超过授权超时上限',
    'run.tool': '外部工具返回业务失败',
    'run.cleanup': '子进程清理未在有界时间内完全确认',
    'run.unavailable': '运行暂不可用',
    'run.denied': '工具未在本机授权绑定中放行',
    'record.integrity': '记录完整性复验未通过',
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

  function loadRunMetaStore() {
    try {
      const raw = localStorage.getItem(RUN_META_KEY);
      const obj = raw ? JSON.parse(raw) : {};
      return obj && typeof obj === 'object' ? obj : {};
    } catch { return {}; }
  }

  function saveRunMetaStore(store) {
    try {
      const entries = Object.entries(store);
      if (entries.length > 48) {
        entries.sort((a, b) => (b[1]?.ts || 0) - (a[1]?.ts || 0));
        store = Object.fromEntries(entries.slice(0, 48));
      }
      localStorage.setItem(RUN_META_KEY, JSON.stringify(store));
    } catch {}
  }

  function mountRuntimeDesk() {
    const runs = new Map();
    const stewardReplies = new Map();
    let runMetaStore = loadRunMetaStore();
    let cards = [], fields = [], current = null, timer = null, revision = 0;
    let loaded = false, locked = false, reading = false;
    let singleSubTab = 'config';

    let instancesCache = [], selectedInstanceId = null, currentInstDetail = null;
    let instSubTab = 'overview';
    let instMemFilter = 'all', instMemQuery = '', instLogFilter = 'all', instShowAllLogs = false;
    let instCreateFields = [], instHotFields = [];
    let fleetMode = false;
    let fleetOverviewCache = null;
    let stewardEngineMeta = { config: null, provider_presets: [], agent_drivers: [] };
    let seDraftMode = 'api_direct';
    let seDraftDriverId = 'antigravity';

    let headlessEnabled = false;
    let mountedExtensions = [];
    let cardFlows = {};
    let activeVaultSpec = null;
    let activeExtSpec = null;
    let extRecordCount = 0;
    let mediaCache = null, selectedArtifactId = null, artifactCardFilter = '';
    let extFilter = { q: '', flag: '', used: '', evidence: '', origin_type: '', source: '', sort: 'heat' };
    let extAllExpanded = false;
    let activities = [];

    let activeRunKind = null, activeRunStartedAt = 0, activeRunStepText = '', activeRunTimer = null;
    let activeInstSteps = [], activeInstId = null;

    const nowShort = () => new Date().toLocaleTimeString('zh-CN', { hour12: false });
    const showToast = (msg) => {
      const t = $('toast');
      if (!t) return;
      t.textContent = msg;
      t.classList.add('show');
      clearTimeout(showToast._t);
      showToast._t = setTimeout(() => t.classList.remove('show'), 2800);
    };

    function getCardExtension(cardId) {
      if (!cardId || !Array.isArray(mountedExtensions)) return null;
      return mountedExtensions.find((ext) => Array.isArray(ext.card_ids) && ext.card_ids.includes(cardId)) || null;
    }

    function getAnyDatastoreExtension() {
      return (mountedExtensions || []).find((ext) => ext.kind === 'faceted_records') || null;
    }

    function makeJumpBtn(label, targetMode, cls = 'btn primary sm') {
      const b = el('button', label, cls);
      b.type = 'button';
      b.addEventListener('click', () => setMode(targetMode));
      return b;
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

    function startLiveTicker(kind, label) {
      stopLiveTicker();
      activeRunKind = kind;
      activeRunStartedAt = Date.now();
      activeRunStepText = '正在拉起卡带工具…';
      const tick = () => {
        const sec = elapsedSecs();
        const stepPart = activeRunStepText ? ` · ${activeRunStepText}` : '';
        setLiveBanner(
          'running',
          `${label}执行中（已耗时 ${sec}s）${stepPart}`,
          [makeJumpBtn(kind === 'instance' ? '看实例进度' : '看结果页', kind === 'instance' ? 'instances' : 'single', 'btn soft sm')]
        );
        if (kind === 'single') {
          if ($('start-run')) $('start-run').textContent = `⏳ 执行中 (${sec}s)…`;
          if ($('run-status')?.dataset.state === 'running' || locked) {
            $('run-status').textContent = `执行中 · ${sec}s`;
            $('run-status').dataset.state = 'running';
          }
        } else if (kind === 'instance') {
          if ($('inst-wake-btn')) $('inst-wake-btn').textContent = `⏳ 跑轮中 (${sec}s)…`;
          const box = $('inst-live-box');
          if (box) {
            box.classList.remove('hidden');
            box.dataset.live = 'running';
            $('inst-live-spinner')?.classList.remove('hidden');
            $('inst-live-title').textContent = `本轮执行中（已耗时 ${sec}s）${stepPart}`;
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

    function getCardFlow(cardId) {
      if (!cardId || !cardFlows || typeof cardFlows !== 'object') return null;
      return cardFlows[cardId] || null;
    }

    function openVaultWorkbench(vault) {
      if (!vault || !vault.workbench_url) return;
      activeVaultSpec = vault;
      const modal = $('vault-workbench-modal');
      const iframe = $('vault-workbench-iframe');
      if (!modal || !iframe) return;
      const fullUrl = `${vault.workbench_url}${authQuery('?')}`;
      if ($('vault-modal-title')) $('vault-modal-title').textContent = vault.title || vault.id;
      if ($('vault-modal-step-badge')) {
        $('vault-modal-step-badge').textContent = vault.attached_to_step
          ? `挂载于步骤 ${vault.attached_to_step}`
          : '卡带外挂仓';
      }
      if ($('vault-modal-popout')) $('vault-modal-popout').href = fullUrl;
      iframe.src = fullUrl;
      modal.classList.remove('hidden');
    }

    function closeVaultWorkbench() {
      const modal = $('vault-workbench-modal');
      const iframe = $('vault-workbench-iframe');
      if (modal) modal.classList.add('hidden');
      if (iframe) iframe.src = 'about:blank';
      activeVaultSpec = null;
      if (headlessEnabled) void refreshCardFlows();
    }

    function handleOpenVault(vault) {
      if (!vault) return;
      if (vault.kind === 'datastore') {
        setSingleTab('ext');
        return;
      }
      if (vault.kind === 'workbench' && vault.workbench_url) {
        openVaultWorkbench(vault);
      }
    }

    function renderCurrentCardFlow() {
      const box = $('card-flow-map');
      if (!box || !singlePort.renderFlowTopology) return;
      const cardId = $('card-select')?.value || '';
      singlePort.renderFlowTopology(box, {
        flow: getCardFlow(cardId),
        onOpenVault: handleOpenVault
      });
    }

    async function refreshCardFlows() {
      if (!headlessEnabled) return;
      try {
        const res = await apiJson('/api/flows');
        if (res && res.card_flows && typeof res.card_flows === 'object') {
          cardFlows = res.card_flows;
          renderCurrentCardFlow();
        }
      } catch {}
    }

    function updateExtTabLabels() {
      const sExt = getCardExtension($('card-select')?.value);
      const sBtn = $('single-tab-ext');
      if (sBtn) {
        sBtn.classList.toggle('hidden', !sExt);
        if (sExt) sBtn.textContent = `${sExt.label || '卡带数据面板'}${extRecordCount ? ` (${extRecordCount})` : ''}`;
      }
      if (!sExt && singleSubTab === 'ext') setSingleTab('config');

      const iCardId = currentInstDetail?.instance?.card_id;
      const iExt = getCardExtension(iCardId);
      const iBtn = $('inst-tab-ext');
      if (iBtn) {
        iBtn.classList.toggle('hidden', !iExt);
        if (iExt) iBtn.textContent = `${iExt.label || '卡带数据面板'}${extRecordCount ? ` (${extRecordCount})` : ''}`;
      }
      if (!iExt && instSubTab === 'ext') setInstTab('overview');
    }

    async function refreshTopBadges() {
      if (!headlessEnabled) return;
      try {
        const media = await apiJson('/api/media').catch(() => null);
        if (media) {
          mediaCache = media;
          const cnt = Number(media.artifact_count ?? media.episode_count ?? media.count ?? 0);
          if ($('tab-artifacts')) $('tab-artifacts').textContent = `产物库 (${cnt})`;
        }
        const dsExt = getAnyDatastoreExtension();
        if (dsExt && dsExt.query_endpoint) {
          const ds = await apiJson(`${dsExt.query_endpoint}?limit=1`).catch(() => null);
          if (ds) extRecordCount = Number(ds.clusters_total || ds.total || 0);
        }
        updateExtTabLabels();
        refreshLastRunGuide();
      } catch {}
    }

    function pushActivity(title, text, kind = '') {
      activities.unshift({ time: nowShort(), title, text, kind });
      if (activities.length > 30) activities.pop();
      singlePort.renderActivityFeed($('rail-activity-pane'), activities);
    }

    function stopFallbackTimer() {
      revision++;
      clearTimeout(timer);
      timer = null;
      reading = false;
    }

    function mountExtWidgetInto(hostId, ownerTitle, extSpec) {
      const host = $(hostId);
      const widget = $('ext-datastore-widget');
      if (!host || !widget || !extSpec) return;
      activeExtSpec = extSpec;
      if (widget.parentElement !== host) host.replaceChildren(widget);
      if ($('ext-datastore-title')) {
        $('ext-datastore-title').textContent = `${ownerTitle} · ${extSpec.label || '卡带数据面板'}`;
      }
      void refreshDatastoreExtension();
    }

    function setSingleTab(tab) {
      const valid = ['config', 'result', 'ext'];
      const ext = getCardExtension($('card-select')?.value);
      singleSubTab = valid.includes(tab) && (tab !== 'ext' || !!ext) ? tab : 'config';
      $('single-pane-config')?.classList.toggle('hidden', singleSubTab !== 'config');
      $('single-pane-result')?.classList.toggle('hidden', singleSubTab !== 'result');
      $('single-pane-ext')?.classList.toggle('hidden', singleSubTab !== 'ext');
      for (const b of document.querySelectorAll('#single-subtabs button[data-stab]')) {
        const on = b.dataset.stab === singleSubTab;
        b.classList.toggle('is-active', on);
        b.setAttribute('aria-selected', String(on));
      }
      if (singleSubTab === 'ext' && ext) {
        const card = cards.find((c) => c.id === $('card-select')?.value);
        mountExtWidgetInto('single-ext-host', card?.title || card?.id || '当前卡带', ext);
      }
    }

    function setInstTab(tab) {
      const valid = ['overview', 'config', 'steward', 'logs', 'ext'];
      const inst = currentInstDetail?.instance;
      const ext = getCardExtension(inst?.card_id);
      instSubTab = valid.includes(tab) && (tab !== 'ext' || !!ext) ? tab : 'overview';
      for (const t of valid) {
        $(`inst-pane-${t}`)?.classList.toggle('hidden', instSubTab !== t);
      }
      for (const b of document.querySelectorAll('#inst-subtabs button[data-itab]')) {
        const on = b.dataset.itab === instSubTab;
        b.classList.toggle('is-active', on);
        b.setAttribute('aria-selected', String(on));
      }
      if (instSubTab === 'ext' && ext) {
        mountExtWidgetInto('inst-ext-host', inst?.name || inst?.card_id || '当前实例', ext);
      }
    }

    function openMountedDatastoreForCard(cardId, searchKeyword = '') {
      const ext = getCardExtension(cardId) || getAnyDatastoreExtension();
      if (!ext) return;
      const targetCard = (ext.card_ids || []).includes(cardId) ? cardId : (ext.card_ids || [])[0];
      if (searchKeyword !== null && searchKeyword !== undefined) {
        extFilter = { q: searchKeyword, flag: '', used: '', evidence: '', origin_type: '', source: '', sort: 'heat' };
        if ($('news-search-input')) $('news-search-input').value = searchKeyword;
      }
      setMode('single');
      if (targetCard && $('card-select') && $('card-select').value !== targetCard && cards.some((c) => c.id === targetCard)) {
        $('card-select').value = targetCard;
        chooseCard();
      }
      setSingleTab('ext');
    }

    function controls() {
      const anyRunning = [...runs.values()].some((r) => r.status === 'running');
      $('card-select').disabled = !loaded || locked;
      $('run-select').disabled = !loaded || locked;
      $('start-run').disabled = !loaded || locked || !!current || anyRunning;
      $('new-run').disabled = !loaded || locked || !current || anyRunning;
      $('read-run').disabled = !current || locked || reading;
      $('cancel-run').disabled = !current || locked || (!!current.status && current.status !== 'running');
    }

    function applyCardInputs(cardId, inputValues, toastMsg = '') {
      if (cardId && cards.some((c) => c.id === cardId) && $('card-select').value !== cardId) {
        $('card-select').value = cardId;
      }
      stopFallbackTimer();
      current = null;
      const card = cards.find((c) => c.id === $('card-select').value);
      if (!card) return;
      $('card-title').textContent = card.title;
      $('form-card-heading').textContent = `${card.title} · 参数配置`;
      $('open-opts-badge').textContent = card.inputs.length ? `${card.inputs.length} 项开放` : '一键直出';
      fields = singlePort.buildInputControls(card, $('run-inputs'), 'run-input', inputValues || {}, () => {
        if (current && current.status && current.status !== 'running' && !locked) {
          switchToNewRun('参数已调整，点「开始本次试跑」即可运行新的一单。', false);
        }
      }, true);
      updateExtTabLabels();
      renderCurrentCardFlow();
      setSingleTab('config');
      clearResult('已载入参数配方，可微调后点击「开始本次试跑」。');
      controls();
      refreshShelves();
      refreshLastRunGuide();
      if (toastMsg) showToast(toastMsg);
    }

    function findLastRunGuideRecord(cardId) {
      const cardRuns = [...runs.values()].filter((r) => r.card_id === cardId);
      const lastRun = cardRuns[cardRuns.length - 1];
      if (lastRun) {
        const meta = runMetaStore[lastRun.request_id];
        return {
          kind: 'run',
          request_id: lastRun.request_id,
          label: lastRun.request_id,
          status: lastRun.status || meta?.status || 'succeeded',
          inputs: meta?.inputs || null,
          summary: meta?.summary || '点右侧「直达上次结果」查看本次完整交付物。'
        };
      }
      const artifacts = mediaCache?.artifacts || mediaCache?.episodes || [];
      const art = artifacts.find((e) => e.card_id === cardId);
      if (art) {
        return {
          kind: 'artifact',
          artifact_id: art.episode_id,
          label: `最近产物 · ${art.episode_title || art.episode_id}`,
          status: 'succeeded',
          inputs: art.inputs_used || {},
          summary: `${art.video_spec || '已归档产物'}${art.duration_sec ? ` · ${fmtDuration(art.duration_sec)}` : ''}${(art.sources_used || []).length ? ` · 关联 ${art.sources_used.length} 条上游素材` : ''}`
        };
      }
      return null;
    }

    function refreshLastRunGuide() {
      const card = cards.find((c) => c.id === $('card-select')?.value);
      const rec = card ? findLastRunGuideRecord(card.id) : null;
      singlePort.renderLastRunGuide($('last-run-guide'), {
        card,
        lastRecord: rec,
        STATES,
        onApplyParams(inputsObj) {
          applyCardInputs(card.id, inputsObj, '已套用上次参数，可修改后直接重跑');
        },
        onViewResult(r) {
          if (r.kind === 'artifact') {
            selectedArtifactId = r.artifact_id;
            setMode('artifacts');
          } else if (r.request_id) {
            $('run-select').value = r.request_id;
            $('run-select').dispatchEvent(new Event('change'));
          }
        }
      });
    }

    function refreshShelves() {
      singlePort.renderCartShelf($('cart-shelf'), $('card-count-badge'), {
        cards,
        activeCardId: $('card-select').value,
        disabled: $('card-select').disabled,
        onSelectCard(id) { $('card-select').value = id; chooseCard(); }
      });
      const cardId = $('card-select').value;
      const option = el('option', '新建一次运行');
      option.value = '';
      $('run-select').replaceChildren(option);
      const filtered = [];
      for (const run of runs.values()) {
        if (run.card_id !== cardId) continue;
        filtered.push(run);
        const item = el('option', `${run.request_id} · ${STATES[run.status] || run.status || '提交中'}`);
        item.value = run.request_id;
        $('run-select').append(item);
      }
      $('run-select').value = current?.request_id || '';
      singlePort.renderRunShelf($('rec-shelf'), $('rec-count-badge'), {
        runsList: [...filtered].reverse(),
        activeRequestId: current?.request_id || null,
        disabled: $('run-select').disabled,
        STATES,
        summariesMap: runMetaStore,
        onSelectRun(reqId) {
          $('run-select').value = reqId;
          $('run-select').dispatchEvent(new Event('change'));
        }
      });
    }

    function clearResult(note) {
      $('run-status').textContent = '待运行';
      $('run-status').removeAttribute('data-state');
      if ($('result-headline')) $('result-headline').textContent = current ? `${current.card_id} · 试跑回执` : '尚未选中试跑记录';
      $('run-output').replaceChildren();
      $('step-strip').replaceChildren();
      $('run-error').textContent = '';
      $('status-note').textContent = note;
      $('request-id').textContent = current ? current.request_id : '';
      $('integrity-badge').textContent = '等待产出';
      $('integrity-badge').className = 'mini-badge muted';
      $('output-section').classList.remove('done-focus');
      $('single-param-result-map')?.classList.add('hidden');
      $('btn-rerun-with-params')?.classList.add('hidden');
      $('single-rich-deliverables')?.replaceChildren();
      const callout = $('single-result-banner');
      if (callout) {
        callout.classList.add('hidden');
        callout.replaceChildren();
      }
    }

    function switchToNewRun(note = '确认参数后点击「开始本次试跑」，执行后将自动展示结果页。', switchTab = true) {
      stopFallbackTimer();
      current = null;
      if (switchTab) setSingleTab('config');
      refreshShelves();
      refreshLastRunGuide();
      clearResult(note);
      controls();
    }

    /**
     * 通用结果页直出渲染：自动识别视频 / 封面图 / 文档路径与 KPI 字段，直接内嵌展示。
     */
    function renderRichSingleDeliverables(run) {
      const box = $('single-rich-deliverables');
      if (!box) return;
      box.replaceChildren();
      const outputs = run.outputs || [];
      if (!outputs.length) return;

      const mediaFiles = new Map((mediaCache?.items || []).map((it) => [basenameOf(it.rel_path), it.rel_path]));
      let videoRel = null, coverRel = null, docRel = null;
      const kpis = [];

      for (const o of outputs) {
        const valStr = String(o.value ?? '');
        const base = basenameOf(valStr);
        const matchedRel = mediaFiles.get(base) || (headlessEnabled && /\.(mp4|webm|png|jpe?g|md|txt|json)$/i.test(base) ? base : null);
        if (matchedRel && /\.(mp4|webm)$/i.test(base) && !videoRel) videoRel = matchedRel;
        else if (matchedRel && /\.(png|jpe?g|webp)$/i.test(base) && !coverRel) coverRel = matchedRel;
        else if (matchedRel && /\.(md|txt)$/i.test(base) && !docRel) docRel = matchedRel;
        else if (!singlePort.isFilePathValue(valStr)) kpis.push(o);
      }

      if (headlessEnabled && (videoRel || coverRel)) {
        const grid = el('div', '', coverRel && videoRel ? 'deliverable-media-grid' : 'inline-video-wrap');
        if (videoRel) {
          const enc = videoRel.split('/').map(encodeURIComponent).join('/');
          const vUrl = `/api/media/file/${enc}${authQuery('?')}`;
          const dlUrl = `/api/media/file/${enc}?download=1${authQuery('&')}`;
          const vWrap = el('div', '', 'inline-video-wrap');
          const v = document.createElement('video');
          v.controls = true;
          v.preload = 'metadata';
          v.src = vUrl;
          const vActs = el('div', '', 'actions-row');
          const dl = el('a', '⬇ 下载主产物', 'btn primary sm');
          dl.href = dlUrl;
          dl.download = basenameOf(videoRel);
          vActs.append(dl, makeJumpBtn('在产物库查看完整血缘与重跑', 'artifacts', 'btn soft sm'));
          vWrap.append(v, vActs);
          grid.append(vWrap);
        }
        if (coverRel) {
          const enc = coverRel.split('/').map(encodeURIComponent).join('/');
          const cUrl = `/api/media/file/${enc}${authQuery('?')}`;
          const cCard = el('div', '', 'inline-cover-card');
          const img = document.createElement('img');
          img.src = cUrl;
          img.alt = '产物预览图';
          const dl = el('a', '⬇ 下载图片', 'btn soft sm');
          dl.href = `/api/media/file/${enc}?download=1${authQuery('&')}`;
          dl.download = basenameOf(coverRel);
          cCard.append(img, el('div', basenameOf(coverRel), 'muted small-note'), dl);
          grid.append(cCard);
        }
        box.append(grid);
      }

      if (kpis.length) {
        const strip = el('div', '', 'kpi-strip');
        for (const k of kpis) {
          const tile = el('div', '', 'kpi-tile');
          tile.append(el('span', k.label || '结果'), el('strong', String(k.value ?? '')));
          strip.append(tile);
        }
        box.append(strip);
      }

      if (headlessEnabled && docRel) {
        const fold = el('details', '', 'fold-panel');
        const s = el('summary');
        s.append(el('span', `展开附带文档（${basenameOf(docRel)}）`));
        fold.append(s);
        const body = el('div', '', 'fold-body');
        const pre = el('pre', '展开后自动加载文档内容…', 'script-preview-box');
        body.append(pre);
        fold.append(body);
        let loadedDoc = false;
        fold.addEventListener('toggle', async () => {
          if (!fold.open || loadedDoc) return;
          loadedDoc = true;
          try {
            const enc = docRel.split('/').map(encodeURIComponent).join('/');
            const resp = await global.fetch(`/api/media/file/${enc}${authQuery('?')}`, { headers: webHeaders() });
            pre.textContent = await resp.text();
          } catch { pre.textContent = '无法读取文档内容。'; }
        });
        box.append(fold);
      }
    }

    function show(run) {
      const outputs = run.outputs;
      if (run.card_id !== current.card_id || run.request_id !== current.request_id || !Object.hasOwn(STATES, run.status)) {
        throw { code: 'operation.failed' };
      }
      if (!Array.isArray(outputs) || outputs.some((item) => item.value !== null && !['string', 'number', 'boolean'].includes(typeof item.value))) {
        throw { code: 'record.integrity' };
      }
      if (run.status === 'succeeded' && run.error) throw { code: 'record.integrity' };
      current.status = run.status;
      current.steps = run.steps || [];

      const card = cards.find((c) => c.id === run.card_id);
      const sumTxt = extractSummaryText(outputs);
      const prevMeta = runMetaStore[run.request_id] || {};
      runMetaStore[run.request_id] = Object.assign({}, prevMeta, {
        card_id: run.card_id,
        status: run.status,
        summary: sumTxt || prevMeta.summary || '',
        ts: prevMeta.ts || Date.now()
      });
      saveRunMetaStore(runMetaStore);

      clearResult(STATES[run.status]);
      $('run-status').textContent = STATES[run.status];
      $('run-status').dataset.state = run.status;
      if ($('result-headline')) $('result-headline').textContent = `${card?.title || run.card_id} · 试跑结果`;
      if (run.integrity) {
        $('status-note').textContent = `${STATES[run.status]} · 本地存证校验：${run.integrity}`;
        $('integrity-badge').textContent = run.integrity === 'verified' ? '✓ 存证已核验' : run.integrity;
        $('integrity-badge').className = `mini-badge ${run.integrity === 'verified' ? 'green' : 'amber'}`;
      }

      const inputsUsed = runMetaStore[run.request_id]?.inputs || null;
      singlePort.renderParamResultMap($('single-param-result-map'), { card, inputsUsed });
      if (inputsUsed && $('btn-rerun-with-params')) {
        $('btn-rerun-with-params').classList.remove('hidden');
        $('btn-rerun-with-params').onclick = () => applyCardInputs(run.card_id, inputsUsed, '已带入本次参数，修改后点「开始本次试跑」即可重跑');
      }

      if (run.status === 'succeeded') {
        $('output-section').classList.add('done-focus');
        const callout = $('single-result-banner');
        if (callout) {
          callout.classList.remove('hidden');
          const left = el('div');
          left.append(el('strong', '✓ 本次试跑已完成并落盘核验'), el('div', sumTxt || '交付结果已直接展示在下方。', 'small-note'));
          const row = el('div', '', 'actions-row');
          const cardExt = getCardExtension(run.card_id);
          if (cardExt) {
            const extBtn = el('button', `打开${cardExt.label || '卡带数据面板'}`, 'btn primary sm');
            extBtn.type = 'button';
            extBtn.addEventListener('click', () => setSingleTab('ext'));
            row.append(extBtn);
          } else if (headlessEnabled && outputs.some((o) => singlePort.isFilePathValue(o.value))) {
            row.append(makeJumpBtn('在产物库查看血缘', 'artifacts', 'btn primary sm'));
          }
          callout.replaceChildren(left, row);
        }
        renderRichSingleDeliverables(run);
      }

      singlePort.renderSteps($('step-strip'), run.steps, STEP_STATES);
      if (run.error) $('run-error').textContent = errorText(run.error);
      singlePort.renderOutputs($('run-output'), outputs, showToast);

      if (run.status !== 'running' && activeRunKind === 'single') {
        const sec = elapsedSecs();
        stopLiveTicker();
        activeRunKind = null;
        $('start-run').textContent = '▶ 开始本次试跑';
        if (run.status === 'succeeded') {
          setLiveBanner('done', `✓ 单次试跑完成（耗时 ${sec}s）${sumTxt ? ' · ' + sumTxt : ''}`, [makeJumpBtn('看结果页', 'single', 'btn primary sm')]);
          showToast('试跑完成！结果已直接展示在结果页');
          void refreshTopBadges();
        } else {
          setLiveBanner('error', `✕ 单次试跑结束（${STATES[run.status] || run.status} · ${sec}s）`);
        }
      }

      refreshShelves();
      refreshLastRunGuide();
      controls();
    }

    async function readRun() {
      if (!current || reading) return;
      clearTimeout(timer);
      const selected = current, version = revision;
      reading = true;
      controls();
      try {
        const run = await request({ op: 'read', card_id: selected.card_id, request_id: selected.request_id });
        if (version !== revision || current !== selected) return;
        show(run);
        if (run.status === 'running') timer = setTimeout(readRun, 2000);
      } catch (error) {
        if (version !== revision || current !== selected) return;
        clearResult('读取未确认，请点击「刷新状态」重试。');
        $('run-error').textContent = errorText(error);
      } finally {
        if (version === revision && current === selected) {
          reading = false;
          controls();
        }
      }
    }

    function chooseCard() {
      stopFallbackTimer();
      current = null;
      const card = cards.find((item) => item.id === $('card-select').value);
      if (!card) return;
      try { sessionStorage.setItem('relay.card', card.id); } catch {}
      $('card-title').textContent = card.title;
      $('form-card-heading').textContent = `${card.title} · 参数配置`;
      $('open-opts-badge').textContent = card.inputs.length ? `${card.inputs.length} 项开放` : '一键直出';
      fields = singlePort.buildInputControls(card, $('run-inputs'), 'run-input', {}, () => {
        if (current && current.status && current.status !== 'running' && !locked) {
          switchToNewRun('参数已调整，点「开始本次试跑」即可运行新的一单。', false);
        }
      }, true);
      updateExtTabLabels();
      renderCurrentCardFlow();
      setSingleTab('config');
      clearResult('在运行页填好参数并点击「开始本次试跑」，或点左侧历史记录直接看结果。');
      controls();
      refreshShelves();
      refreshLastRunGuide();
    }

    // ==================== 长期实例（强归属 + 4 通用子页签 + 卡带按需扩展槽） ====================
    function renderCurrentInstanceTables() {
      if (!currentInstDetail) return;
      const cardId = currentInstDetail.instance?.card_id || '';
      const cardExt = getCardExtension(cardId);
      instancesPort.renderPolicyAndMemory({
        policyGrid: $('inst-policy-grid'),
        memCount: $('inst-mem-count'),
        memBox: $('inst-memory-list'),
        logBox: $('inst-log-list'),
        logCount: $('inst-log-count')
      }, currentInstDetail, {
        STATES,
        onToast: showToast,
        memFilter: instMemFilter,
        memQuery: instMemQuery,
        logFilter: instLogFilter,
        showAllLogs: instShowAllLogs,
        onBuildRoundActions(round) {
          if (round.status !== 'succeeded') return [];
          const btns = [];
          if (cardExt) {
            const b = el('button', `打开本实例${cardExt.label || '数据面板'}`, 'btn soft sm');
            b.type = 'button';
            b.addEventListener('click', () => setInstTab('ext'));
            btns.push(b);
          } else if (headlessEnabled && (round.outputs_summary || []).some((o) => singlePort.isFilePathValue(o.value))) {
            btns.push(makeJumpBtn('在产物库查看与重跑', 'artifacts', 'btn soft sm'));
          }
          return btns;
        }
      });
    }

    function enginePillLabel(cfg) {
      if (!cfg) return '本地契约引擎';
      if (cfg.mode === 'agent_driver') return `🧪 沙箱 Agent · ${cfg.agent_driver_id || 'antigravity'}`;
      if (cfg.has_api_key || cfg.has_env_llm || (cfg.base_url || '').startsWith('http://127.0.0.1') || (cfg.base_url || '').startsWith('http://localhost')) {
        return `⚡ ${cfg.provider || 'api'} · ${cfg.model || '直连'}`;
      }
      return '⚡ 轻量直连（未填密钥 · 本地契约）';
    }

    function syncEngineBadges() {
      const cfg = stewardEngineMeta.config;
      const lbl = enginePillLabel(cfg);
      if ($('steward-engine-pill')) $('steward-engine-pill').textContent = lbl;
      if ($('fleet-engine-pill')) $('fleet-engine-pill').textContent = lbl;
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
          const opt = el('option');
          opt.value = m;
          return opt;
        }));
      }
      if (overwriteUrlAndModel) {
        if ($('se-protocol')) $('se-protocol').value = preset.protocol || 'openai_chat';
        if ($('se-base-url')) $('se-base-url').value = preset.base_url || '';
        if ($('se-model') && preset.models?.length) $('se-model').value = preset.models[0];
      }
    }

    async function openStewardEngineModal() {
      await refreshStewardEngine();
      const cfg = stewardEngineMeta.config || {};
      seDraftMode = cfg.mode || 'api_direct';
      seDraftDriverId = cfg.agent_driver_id || 'antigravity';

      const sel = $('se-provider');
      if (sel) {
        sel.replaceChildren(...(stewardEngineMeta.provider_presets || []).map((p) => {
          const opt = el('option', `${p.name} — ${p.sub}`);
          opt.value = p.id;
          return opt;
        }));
        sel.value = cfg.provider || 'deepseek';
      }
      populateProviderPresetFields(cfg.provider || 'deepseek', false);
      if ($('se-protocol')) $('se-protocol').value = cfg.protocol || 'openai_chat';
      if ($('se-base-url')) $('se-base-url').value = cfg.base_url || '';
      if ($('se-model')) $('se-model').value = cfg.model || '';
      if ($('se-api-key')) {
        $('se-api-key').value = '';
        $('se-api-key').placeholder = cfg.has_api_key
          ? `已保存密钥（${cfg.api_key_masked}），留空保持不变`
          : (cfg.has_env_llm ? '已检测到环境变量 CF_LLM_API_KEY，留空沿用' : '输入 API Key（留空则零付费离线运行）');
      }
      if ($('se-search-key')) {
        $('se-search-key').value = '';
        $('se-search-key').placeholder = cfg.has_search_api_key
          ? `已保存搜索密钥（${cfg.search_api_key_masked}），留空保持不变`
          : (cfg.has_env_search ? '已检测到 CF_SEARCH_API_KEY，留空沿用' : '可选 · 仅用于 DeepSeek 只读联网检索');
      }
      if ($('se-custom-cmd')) $('se-custom-cmd').value = cfg.custom_driver_command || '';
      if ($('se-custom-args')) $('se-custom-args').value = Array.isArray(cfg.custom_driver_args) ? cfg.custom_driver_args.join(' ') : '';
      if ($('se-custom-proto')) $('se-custom-proto').value = cfg.custom_driver_protocol || 'cli_text';
      if ($('se-confirm-policy')) $('se-confirm-policy').value = cfg.confirm_policy || 'confirm_high_risk';
      if ($('se-timeout')) $('se-timeout').value = String(cfg.timeout_secs || 45);
      if ($('se-test-status')) $('se-test-status').textContent = '';

      const renderDrivers = () => {
        instancesPort.renderEngineDriverList($('se-driver-list'), stewardEngineMeta.agent_drivers || [], seDraftDriverId, (id) => {
          seDraftDriverId = id;
          renderDrivers();
          applySeModeUI();
        });
      };
      renderDrivers();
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
      const patch = collectSePatch();
      try {
        const res = await request({ op: 'steward_engine_save', config: patch });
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

    async function handleProposalDecision(scope, instanceId, proposal, decision) {
      try {
        const payload = {
          op: 'steward_confirm_proposal',
          scope,
          proposal_id: proposal.proposal_id,
          decision
        };
        if (scope === 'instance') payload.instance_id = instanceId;
        const res = await request(payload);
        if (res?.boundary_denied) {
          showToast(`二次复验已拦截：${res.denied_code || 'steward.boundary_denied'}`);
        } else if (decision === 'confirm') {
          showToast(`已确认执行：${proposal.title}`);
        } else {
          showToast(`已取消提案：${proposal.title}`);
        }
        await refreshInstances();
        if (fleetMode) await refreshFleetOverview();
      } catch (err) {
        const targetErr = scope === 'fleet' ? $('fleet-error') : $('inst-action-error');
        if (targetErr) targetErr.textContent = errorText(err);
      }
    }

    async function refreshFleetOverview() {
      try {
        const ov = await request({ op: 'fleet_overview' });
        fleetOverviewCache = ov;
        const alertCount = (ov?.summary?.attention || 0) + (ov?.summary?.pending_proposals || 0);
        const pill = $('inst-fleet-alert-pill');
        if (pill) {
          pill.textContent = String(alertCount);
          pill.classList.toggle('hidden', alertCount === 0);
        }
        if (fleetMode) {
          $('inst-empty')?.classList.add('hidden');
          $('inst-detail-wrap')?.classList.add('hidden');
          $('fleet-workspace')?.classList.remove('hidden');
          instancesPort.renderFleetWorkspace({
            summaryGrid: $('fleet-summary-grid'),
            instChips: $('fleet-inst-chips'),
            chipsBox: $('fleet-chips')
          }, ov, {
            onSelectInstance(id) {
              fleetMode = false;
              selectedInstanceId = id;
              void refreshInstances();
            },
            onQuickPrompt(prompt) {
              void askFleet(prompt);
            }
          });
          instancesPort.renderProposalCards($('fleet-proposals-box'), ov?.fleet_state?.pending_proposals || [], {
            onDecision: (prop, dec) => void handleProposalDecision('fleet', null, prop, dec)
          });
          instancesPort.renderStewardChatStream(
            $('fleet-chat-stream'),
            ov?.fleet_state?.messages || [],
            '点击上方快捷指令或输入自然语言，向总控调度 AI 询问全局健康、创建新实例或路由控制任意实例。'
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
        await refreshInstances();
        await refreshFleetOverview();
      } catch (err) {
        if ($('fleet-error')) $('fleet-error').textContent = errorText(err);
      } finally {
        if ($('fleet-send')) $('fleet-send').disabled = false;
      }
    }

    async function refreshInstances() {
      try {
        const res = await request({ op: 'instance_list' });
        instancesCache = res.instances || [];
        if ($('tab-instances')) {
          $('tab-instances').textContent = `长期实例 (${instancesCache.length})`;
        }
        const totalAlerts = instancesCache.filter((i) => i.status === 'needs_attention' || i.has_active_briefing || i.pending_proposal_count > 0).length;
        const fleetPill = $('inst-fleet-alert-pill');
        if (fleetPill) {
          fleetPill.textContent = String(totalAlerts);
          fleetPill.classList.toggle('hidden', totalAlerts === 0);
        }
        $('inst-fleet-nav-btn')?.classList.toggle('is-selected', fleetMode);

        if (!fleetMode) {
          if (!selectedInstanceId && instancesCache.length) selectedInstanceId = instancesCache[0].id;
          else if (selectedInstanceId && !instancesCache.some((i) => i.id === selectedInstanceId)) {
            selectedInstanceId = instancesCache[0]?.id || null;
          }
        }
        instancesPort.renderInstanceList($('inst-list'), $('inst-count-badge'), {
          instances: instancesCache,
          selectedInstanceId: fleetMode ? null : selectedInstanceId,
          INST_STATES,
          onSelect(id) {
            fleetMode = false;
            selectedInstanceId = id;
            void refreshInstances();
          }
        });
        if (fleetMode) {
          await refreshFleetOverview();
        } else if (selectedInstanceId) {
          $('fleet-workspace')?.classList.add('hidden');
          await loadInstanceDetail(selectedInstanceId);
        } else {
          currentInstDetail = null;
          $('fleet-workspace')?.classList.add('hidden');
          $('inst-empty').classList.remove('hidden');
          $('inst-detail-wrap').classList.add('hidden');
        }
      } catch (err) {
        $('inst-create-error').textContent = errorText(err);
      }
    }

    async function loadInstanceDetail(instanceId) {
      try {
        const detail = await request({ op: 'instance_detail', instance_id: instanceId });
        currentInstDetail = detail;
        const inst = detail.instance;
        const card = cards.find((c) => c.id === inst.card_id);
        $('inst-empty').classList.add('hidden');
        $('fleet-workspace')?.classList.add('hidden');
        $('inst-detail-wrap').classList.remove('hidden');
        $('inst-action-error').textContent = '';

        $('inst-title').textContent = inst.name;
        if ($('inst-card-pill')) $('inst-card-pill').textContent = `卡带：${card?.title || inst.card_id}`;
        if ($('inst-rounds-heading')) $('inst-rounds-heading').textContent = `「${inst.name}」历史产出记录`;
        if ($('inst-hot-heading')) $('inst-hot-heading').textContent = `修改「${inst.name}」下一轮参数`;
        if ($('inst-steward-heading')) $('inst-steward-heading').textContent = `「${inst.name}」专属管家（R4d）`;
        if ($('inst-logs-heading')) $('inst-logs-heading').textContent = `「${inst.name}」运行日志`;

        instancesPort.renderStewardChips($('steward-chips'), card, inst);
        const stState = detail.steward_state || { messages: [], pending_proposals: [], latest_briefing: null };
        instancesPort.renderBriefingBanner($('steward-briefing-banner'), stState.latest_briefing || detail.latest_briefing, {
          onQuickPrompt: (prompt) => void askSteward(prompt),
          onAck: async () => {
            try {
              await request({ op: 'steward_ack_briefing', instance_id: instanceId });
              await refreshInstances();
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
          `「${inst.name}」的专属管家已就绪（记忆严格隔离）。可直接发自然语言巡检、热更新、调整定时或诊断故障。`
        );
        instancesPort.renderStewardReply({
          box: $('steward-reply'), sdkBadge: $('steward-sdk-badge'),
          actionBadge: $('steward-action-badge'), answerEl: $('steward-answer'), diagBox: $('steward-diagnosis')
        }, stewardReplies.get(instanceId) || null);

        const badge = $('inst-status-badge');
        badge.textContent = INST_STATES[inst.status] || inst.status;
        badge.dataset.instState = inst.status;
        $('inst-notice').textContent = inst.notice || '';

        $('inst-trigger-meta').textContent = inst.trigger.kind === 'interval'
          ? `定时：每 ${inst.trigger.interval_secs} 秒 · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
          : '触发：手动 / 接口唤醒';
        if ($('inst-edit-trigger')) {
          $('inst-edit-trigger').value = inst.trigger.kind || 'manual';
          if ($('inst-edit-interval')) {
            $('inst-edit-interval').value = String(inst.trigger.interval_secs || 3600);
            $('inst-edit-interval').disabled = inst.trigger.kind !== 'interval';
          }
        }
        $('inst-toggle-btn').textContent = inst.status === 'paused' ? '▶ 恢复守护' : '⏸ 暂停守护';

        const showAttn = inst.status === 'needs_attention';
        $('inst-attention').classList.toggle('hidden', !showAttn);
        if (showAttn) $('inst-attention-text').textContent = inst.notice || '实例需要您的确认后再继续。';

        $('inst-hot-badge').classList.toggle('hidden', !inst.has_pending_hot_update);
        if (card) {
          instHotFields = singlePort.buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', inst.pending_inputs || inst.active_inputs || {}, null, false);
        }

        updateExtTabLabels();
        if (instSubTab === 'ext') {
          const ext = getCardExtension(inst.card_id);
          if (ext) mountExtWidgetInto('inst-ext-host', inst.name, ext);
        }
        renderCurrentInstanceTables();
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      }
    }

    async function askSteward(message) {
      const text = (message || '').trim();
      if (!selectedInstanceId || !text) return;
      $('steward-send').disabled = true;
      $('inst-action-error').textContent = '';
      try {
        const confirm_policy = $('steward-confirm-policy')?.value || undefined;
        const res = await request({ op: 'steward_ask', instance_id: selectedInstanceId, message: text, confirm_policy });
        stewardReplies.set(selectedInstanceId, res.reply);
        instancesPort.renderStewardReply({
          box: $('steward-reply'), sdkBadge: $('steward-sdk-badge'),
          actionBadge: $('steward-action-badge'), answerEl: $('steward-answer'), diagBox: $('steward-diagnosis')
        }, res.reply);
        await refreshInstances();
      } catch (err) {
        $('inst-action-error').textContent = errorText(err);
      } finally {
        $('steward-send').disabled = false;
      }
    }

    // ==================== 卡带按需挂载扩展：分面分类树 + 排序 + 可折叠证据卡 ====================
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
          btn.addEventListener('click', () => {
            n.onClick();
            void refreshDatastoreExtension();
          });
          list.append(btn);
        }
        d.append(list);
        return d;
      };

      const bf = facets.by_flag || {};
      box.append(makeGroup('状态与使用标记', true, [
        { label: '全部记录', count: bf.all, active: !extFilter.flag && !extFilter.used, onClick: () => { extFilter.flag = ''; extFilter.used = ''; } },
        { label: '⭐ 已置顶/精选', count: bf.pinned, active: extFilter.flag === 'pinned', onClick: () => { extFilter.flag = 'pinned'; extFilter.used = ''; } },
        { label: '待消费记录', count: bf.unused, active: extFilter.used === 'unused', onClick: () => { extFilter.flag = ''; extFilter.used = 'unused'; } },
        { label: '已引用归档', count: bf.used, active: extFilter.used === 'used', onClick: () => { extFilter.flag = ''; extFilter.used = 'used'; } },
        { label: '✕ 已忽略', count: bf.ignored, active: extFilter.flag === 'ignored', onClick: () => { extFilter.flag = 'ignored'; extFilter.used = ''; } }
      ]));

      const be = facets.by_evidence || {};
      box.append(makeGroup('证据完整度', true, [
        { label: '全部完整度', count: bf.all, active: !extFilter.evidence, onClick: () => { extFilter.evidence = ''; } },
        { label: '完整证据包', count: be.full, active: extFilter.evidence === 'full', onClick: () => { extFilter.evidence = 'full'; } },
        { label: '含引证原话', count: be.with_quotes, active: extFilter.evidence === 'with_quotes', onClick: () => { extFilter.evidence = 'with_quotes'; } },
        { label: '含截图/附件', count: be.with_assets, active: extFilter.evidence === 'with_assets', onClick: () => { extFilter.evidence = 'with_assets'; } }
      ]));

      const originNodes = [
        { label: '全部出处类型', count: bf.all, active: !extFilter.origin_type, onClick: () => { extFilter.origin_type = ''; } },
        ...(facets.by_origin || []).map((o) => ({
          label: ORIGIN_LABELS[o.key] || o.key,
          count: o.count,
          active: extFilter.origin_type === o.key,
          onClick: () => { extFilter.origin_type = o.key; }
        }))
      ];
      box.append(makeGroup('出处类型', true, originNodes));

      const srcNodes = [
        { label: '全部采集信源', count: bf.all, active: !extFilter.source, onClick: () => { extFilter.source = ''; } },
        ...(facets.by_source || []).map((s) => ({
          label: s.key,
          count: s.count,
          active: extFilter.source === s.key,
          onClick: () => { extFilter.source = s.key; }
        }))
      ];
      box.append(makeGroup('采集信源', !!extFilter.source, srcNodes));
    }

    function renderActiveExtChips() {
      const strip = $('news-active-filters');
      if (!strip) return;
      strip.replaceChildren();
      const chips = [];
      if (extFilter.flag) chips.push({ label: `标记：${extFilter.flag}`, clear: () => { extFilter.flag = ''; } });
      if (extFilter.used) chips.push({ label: extFilter.used === 'unused' ? '待消费' : '已归档', clear: () => { extFilter.used = ''; } });
      if (extFilter.evidence) chips.push({ label: `证据：${extFilter.evidence}`, clear: () => { extFilter.evidence = ''; } });
      if (extFilter.origin_type) chips.push({ label: `出处：${ORIGIN_LABELS[extFilter.origin_type] || extFilter.origin_type}`, clear: () => { extFilter.origin_type = ''; } });
      if (extFilter.source) chips.push({ label: `信源：${extFilter.source}`, clear: () => { extFilter.source = ''; } });
      if (extFilter.q) chips.push({ label: `关键词：${extFilter.q}`, clear: () => { extFilter.q = ''; if ($('news-search-input')) $('news-search-input').value = ''; } });

      if (!chips.length) {
        strip.classList.add('hidden');
        return;
      }
      strip.classList.remove('hidden');
      for (const c of chips) {
        const chip = el('span', '', 'filter-chip');
        const x = el('button', '×');
        x.type = 'button';
        x.addEventListener('click', () => { c.clear(); void refreshDatastoreExtension(); });
        chip.append(document.createTextNode(c.label), x);
        strip.append(chip);
      }
      const clr = el('button', '清除全部筛选', 'link-btn');
      clr.type = 'button';
      clr.addEventListener('click', () => resetExtFilters());
      strip.append(clr);
    }

    function resetExtFilters() {
      extFilter = { q: '', flag: '', used: '', evidence: '', origin_type: '', source: '', sort: extFilter.sort || 'heat' };
      if ($('news-search-input')) $('news-search-input').value = '';
      void refreshDatastoreExtension();
    }

    async function refreshDatastoreExtension() {
      const spec = activeExtSpec || getAnyDatastoreExtension();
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
        if (extFilter.origin_type) params.set('origin_type', extFilter.origin_type);
        if (extFilter.evidence) params.set('evidence', extFilter.evidence);
        if (extFilter.used) params.set('used', extFilter.used);
        params.set('sort', extFilter.sort);
        params.set('limit', '80');

        const data = await apiJson(`${spec.query_endpoint}?${params.toString()}`);
        extRecordCount = Number(data.clusters_total || data.total || 0);
        updateExtTabLabels();
        statsEl.textContent = `命中 ${(data.items || []).length} 条 · 总记录簇 ${extRecordCount} · 引证原话 ${data.quotes_total || 0} 条 · 截图/附件 ${data.assets_total || 0} 份 · ⭐ 置顶 ${data.pinned_count || 0}`;
        renderDatastoreTree(data.facets);
        renderActiveExtChips();

        listEl.replaceChildren();
        const items = data.items || [];
        if (!items.length) {
          listEl.append(el('div', '当前筛选条件下暂无匹配记录，可点击左侧「重置」查看全部。', 'card muted small-note'));
          return;
        }
        const tokQs = authQuery('?');
        const assetPrefix = spec.asset_prefix || '/api/evidence/file/';
        for (const it of items) {
          const card = el('article', '', `news-item${it.editorial_flag === 'pinned' ? ' is-pinned' : it.editorial_flag === 'ignored' ? ' is-ignored' : ''}`);
          const head = el('div', '', 'news-item-head');
          const titleWrap = el('div', '', 'news-title-wrap');
          const titleEl = el('a', it.zh_title || it.title || '(无标题)', 'news-title-link');
          const targetUrl = it.primary_source_url || it.url;
          if (typeof targetUrl === 'string' && /^https?:\/\//i.test(targetUrl)) {
            titleEl.href = targetUrl;
            titleEl.target = '_blank';
            titleEl.rel = 'noopener noreferrer';
          }
          titleWrap.append(titleEl);
          if (it.zh_title && it.title && it.zh_title !== it.title) {
            titleWrap.append(el('div', it.title, 'news-orig-title'));
          }

          const acts = el('div', '', 'actions-row');
          if (spec.flag_endpoint) {
            const makeFlagBtn = (label, nextFlag, cls) => {
              const b = el('button', label, cls);
              b.type = 'button';
              b.addEventListener('click', async () => {
                try {
                  await apiJson(spec.flag_endpoint, { method: 'POST', body: { id: it.id, flag: nextFlag } });
                  showToast(`已更新标记：${label}`);
                  void refreshDatastoreExtension();
                } catch { showToast('更新标记失败'); }
              });
              return b;
            };
            acts.append(
              makeFlagBtn(it.editorial_flag === 'pinned' ? '取消置顶' : '⭐ 置顶精选', it.editorial_flag === 'pinned' ? 'normal' : 'pinned', 'btn soft sm'),
              makeFlagBtn(it.editorial_flag === 'ignored' ? '恢复' : '忽略', it.editorial_flag === 'ignored' ? 'normal' : 'ignored', 'btn sm')
            );
          }
          head.append(titleWrap, acts);

          const quotes = Array.isArray(it.quotes) ? it.quotes : [];
          const assets = Array.isArray(it.assets) ? it.assets : [];

          const meta = el('div', '', 'news-meta');
          meta.append(el('span', ORIGIN_LABELS[it.primary_source_type] || '出处', 'mini-badge accent'));
          if (Number(it.mention_count || 1) > 1) meta.append(el('span', `${it.mention_count} 源印证`, 'mini-badge green'));
          if (quotes.length) meta.append(el('span', `原话 ${quotes.length}`, 'mini-badge muted'));
          if (assets.length) meta.append(el('span', `附件 ${assets.length}`, 'mini-badge muted'));
          const ts = it.fetched_at ? new Date(it.fetched_at * 1000).toLocaleString('zh-CN', { hour12: false, month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' }) : '—';
          const bits = [it.source || '—', `权重 ${Math.round(Number(it.heat_score || it.score || 0))}`, ts];
          if (it.used_in_video) bits.push(`已归档:${it.used_in_video}`);
          meta.append(el('span', bits.join(' · ')));
          if (typeof it.primary_source_url === 'string' && /^https?:\/\//i.test(it.primary_source_url)) {
            const srcLink = el('a', '↗ 一手出处', 'origin-link');
            srcLink.href = it.primary_source_url;
            srcLink.target = '_blank';
            srcLink.rel = 'noopener noreferrer';
            meta.append(srcLink);
          }
          card.append(head, meta);

          const bodyText = it.key_takeaway || it.summary;
          if (bodyText) card.append(el('p', bodyText, 'news-summary'));

          if (quotes.length || assets.length) {
            const fold = el('details', '', 'fold-panel news-fold');
            if (extAllExpanded) fold.open = true;
            const parts = [];
            if (quotes.length) parts.push(`${quotes.length} 条原话`);
            if (assets.length) parts.push(`${assets.length} 份截图/附件`);
            const sum = el('summary');
            sum.append(el('span', `展开详情证据（${parts.join(' · ')}）`));
            fold.append(sum);
            const fBody = el('div', '', 'fold-body');

            if (quotes.length) {
              const qBox = el('div', '', 'evidence-quotes-box');
              qBox.append(el('div', '引证原话', 'evidence-sub-title'));
              for (const q of quotes) {
                const qRow = el('div', '', 'quote-card');
                const qHead = el('div', '', 'quote-head');
                qHead.append(el('strong', q.speaker || '来源方'), el('span', q.role_or_channel || '', 'muted'));
                if (typeof q.permalink === 'string' && /^https?:\/\//i.test(q.permalink)) {
                  const ql = el('a', '出处 ↗', 'origin-link');
                  ql.href = q.permalink;
                  ql.target = '_blank';
                  ql.rel = 'noopener noreferrer';
                  qHead.append(ql);
                }
                qRow.append(qHead);
                if (q.zh_translation) qRow.append(el('div', `“${q.zh_translation}”`, 'quote-zh'));
                qRow.append(el('div', `“${q.quote_text || ''}”`, 'quote-orig'));
                qBox.append(qRow);
              }
              fBody.append(qBox);
            }

            if (assets.length) {
              const aBox = el('div', '', 'evidence-assets-strip');
              for (const a of assets) {
                if (!a.local_rel_path) continue;
                const enc = a.local_rel_path.split('/').map(encodeURIComponent).join('/');
                const imgUrl = `${assetPrefix}${enc}${tokQs}`;
                const fig = el('a', '', 'evidence-thumb');
                fig.href = imgUrl;
                fig.target = '_blank';
                fig.rel = 'noopener noreferrer';
                const img = document.createElement('img');
                img.src = imgUrl;
                img.loading = 'lazy';
                img.alt = a.caption || a.asset_type || '附件预览';
                const tag = a.asset_type === 'screenshot' ? '实拍截图' : a.asset_type === 'figure' ? '原文图表' : '头图';
                fig.append(img, el('span', `${tag} · ${a.width || 0}×${a.height || 0}`, 'evidence-thumb-cap'));
                aBox.append(fig);
              }
              fBody.append(aBox);
            }
            fold.append(fBody);
            card.append(fold);
          }

          listEl.append(card);
        }
      } catch (err) {
        statsEl.textContent = `加载卡带数据失败：${err?.error || err?.code || '未知错误'}`;
      }
    }

    // ==================== 通用产物库（全卡带交付成品 + 参数血缘 + 上游溯源 + 一键微调重跑） ====================
    function renderArtifactDetail(art) {
      const stage = $('media-episode-detail');
      if (!stage) return;
      stage.replaceChildren();
      if (!art) {
        stage.append(el('div', '当前还没有带血缘记录的交付产物，可在左侧展开原始文件目录查看散装文件。', 'card muted small-note'));
        return;
      }

      const files = art.files || {};
      const mediaUrl = (rel, dl = false) => {
        if (!rel) return '';
        const enc = rel.split('/').map(encodeURIComponent).join('/');
        return dl ? `/api/media/file/${enc}?download=1${authQuery('&')}` : `/api/media/file/${enc}${authQuery('?')}`;
      };
      const ownerCard = cards.find((c) => c.id === art.card_id);

      const playCard = el('section', '', 'card');
      const head = el('div', '', 'ep-studio-head');
      const titleBox = el('div');
      titleBox.append(el('h2', art.episode_title || art.title || art.episode_id));
      const metaBadges = el('div', '', 'news-meta');
      metaBadges.append(el('span', `卡带：${ownerCard?.title || art.card_id || '未知'}`, 'mini-badge accent'));
      if (art.created_at) metaBadges.append(el('span', `生成于 ${art.created_at}`, 'mini-badge muted'));
      if (art.duration_sec) metaBadges.append(el('span', `时长 ${fmtDuration(art.duration_sec)}`, 'mini-badge muted'));
      if (art.video_size_bytes) metaBadges.append(el('span', fmtBytes(art.video_size_bytes), 'mini-badge muted'));
      if (art.video_spec) metaBadges.append(el('span', art.video_spec, 'mini-badge green'));
      titleBox.append(metaBadges);

      const ctaRow = el('div', '', 'actions-row');
      if (art.inputs_used && Object.keys(art.inputs_used).length) {
        const rerunBtn = el('button', '↻ 带入这组参数微调重跑', 'btn primary');
        rerunBtn.type = 'button';
        rerunBtn.addEventListener('click', () => {
          setMode('single');
          applyCardInputs(art.card_id, art.inputs_used, `已带入「${art.episode_title || art.episode_id}」的生成参数，微调后点开始试跑即可重跑`);
        });
        ctaRow.append(rerunBtn);
      }
      if (files.video) {
        const dl = el('a', '⬇ 视频', 'btn soft sm');
        dl.href = mediaUrl(files.video, true);
        dl.download = basenameOf(files.video);
        ctaRow.append(dl);
      }
      if (files.cover) {
        const dl = el('a', '⬇ 封面', 'btn soft sm');
        dl.href = mediaUrl(files.cover, true);
        dl.download = basenameOf(files.cover);
        ctaRow.append(dl);
      }
      if (files.script) {
        const dl = el('a', '⬇ 文档', 'btn soft sm');
        dl.href = mediaUrl(files.script, true);
        dl.download = basenameOf(files.script);
        ctaRow.append(dl);
      }
      head.append(titleBox, ctaRow);
      playCard.append(head);

      let videoEl = null;
      if (files.video) {
        videoEl = document.createElement('video');
        videoEl.className = 'episode-video';
        videoEl.controls = true;
        videoEl.preload = 'metadata';
        if (files.cover) videoEl.poster = mediaUrl(files.cover);
        videoEl.src = mediaUrl(files.video);
        playCard.append(videoEl);
      } else if (files.cover) {
        const img = document.createElement('img');
        img.src = mediaUrl(files.cover);
        img.alt = art.episode_title || '产物预览';
        img.style.maxWidth = '100%';
        img.style.borderRadius = '8px';
        playCard.append(img);
      }

      const chapters = Array.isArray(art.chapters) ? art.chapters : [];
      if (chapters.length && videoEl) {
        const chWrap = el('div', '', 'chapter-strip');
        const chBtns = chapters.map((ch) => {
          const b = el('button', '', 'chapter-btn');
          b.type = 'button';
          b.append(el('span', fmtDuration(ch.start_sec), 'chapter-ts'), el('span', ch.label || ch.title || '章节'));
          b.addEventListener('click', () => {
            videoEl.currentTime = Number(ch.start_sec || 0);
            void videoEl.play().catch(() => {});
          });
          chWrap.append(b);
          return { ch, btn: b };
        });
        videoEl.addEventListener('timeupdate', () => {
          const t = videoEl.currentTime;
          let activeIdx = 0;
          for (let i = 0; i < chBtns.length; i++) {
            if (t >= Number(chBtns[i].ch.start_sec || 0) - 0.15) activeIdx = i;
          }
          chBtns.forEach((x, idx) => x.btn.classList.toggle('active', idx === activeIdx));
        });
        playCard.append(chWrap);
      }
      stage.append(playCard);

      // 通用两栏血缘：左「生产配方（参数与运行环境）」 + 右「上游溯源（所用输入素材）」
      const provGrid = el('div', '', 'provenance-grid');

      const recipeCard = el('section', '', 'card');
      const rHead = el('div', '', 'card-head');
      const rTitle = el('div');
      rTitle.append(el('h3', '生产配方 · 本次所用参数', 'section-title'), el('p', `所属卡带：${art.card_id || '—'} · 生成于 ${art.created_at || '—'}`));
      rHead.append(rTitle, singlePort.makeCopyButton(JSON.stringify(art.inputs_used || {}, null, 2), '复制参数 JSON', showToast));
      recipeCard.append(rHead);

      const kvList = el('div', '', 'recipe-kv-list');
      const inputsObj = art.inputs_used || {};
      const labelMap = Object.fromEntries((ownerCard?.inputs || []).map((i) => [i.key, i.label || i.key]));
      for (const [k, v] of Object.entries(inputsObj)) {
        const kv = el('div', '', 'recipe-kv');
        kv.append(el('span', labelMap[k] || k), el('strong', String(v === '' ? '（默认）' : v)));
        kvList.append(kv);
      }
      if (art.voice_engine) {
        const kv = el('div', '', 'recipe-kv');
        kv.append(el('span', '音频引擎'), el('strong', art.voice_engine));
        kvList.append(kv);
      }
      recipeCard.append(kvList);
      provGrid.append(recipeCard);

      const srcCard = el('section', '', 'card');
      const sources = Array.isArray(art.sources_used) ? art.sources_used : [];
      const sHead = el('div', '', 'card-head');
      const sTitle = el('div');
      sTitle.append(el('h3', `上游溯源 · 所用素材清单（${sources.length} 条）`, 'section-title'), el('p', '记录本次生成实际引用的上游输入条目与附件。'));
      sHead.append(sTitle);
      srcCard.append(sHead);

      const dsExt = getAnyDatastoreExtension();
      const sList = el('div', '', 'source-lineage-list');
      if (!sources.length) {
        sList.append(el('div', '本产物未记录上游素材清单。', 'muted small-note'));
      } else {
        for (const s of sources) {
          const item = el('div', '', 'source-lineage-item');
          const top = el('div', '', 'sli-top');
          top.append(el('strong', s.headline || s.cluster_id || '输入条目'));
          if (dsExt) {
            const locateBtn = el('button', '在卡带数据面板定位', 'btn soft sm');
            locateBtn.type = 'button';
            locateBtn.addEventListener('click', () => {
              const kw = (s.headline || '').replace(/[《》：:，,。!！?？]/g, ' ').trim().split(/\s+/)[0].slice(0, 12);
              openMountedDatastoreForCard((dsExt.card_ids || [])[0], kw);
            });
            top.append(locateBtn);
          }
          const meta = el('div', '', 'sli-meta');
          if (s.source_name) meta.append(el('span', s.source_name, 'mini-badge accent'));
          const imgs = Array.isArray(s.evidence_images) ? s.evidence_images : [];
          if (imgs.length) meta.append(el('span', `引用 ${imgs.length} 份附件：${imgs.join(', ')}`));
          if (typeof s.source_url === 'string' && /^https?:\/\//i.test(s.source_url)) {
            const a = el('a', '↗ 原始链接', 'origin-link');
            a.href = s.source_url;
            a.target = '_blank';
            a.rel = 'noopener noreferrer';
            meta.append(a);
          }
          item.append(top, meta);
          sList.append(item);
        }
      }
      srcCard.append(sList);
      provGrid.append(srcCard);
      stage.append(provGrid);

      const vSnap = art.vault_snapshot;
      if (vSnap && Array.isArray(vSnap.items) && vSnap.items.length) {
        const snapCard = el('section', '', 'card vault-snapshot-card');
        const snapHead = el('div', '', 'card-head');
        const headLeft = el('div');
        headLeft.append(
          el('h3', `外挂仓只读血缘快照 · ${vSnap.vault_id || 'vault'}`, 'section-title'),
          el('p', `生产导出时冻结的只读版本指纹（${vSnap.items.length} 项），回放或复现时可精确追溯。`, 'muted small-note')
        );
        snapHead.append(headLeft);
        const cardFlow = getCardFlow(art.card_id);
        const matchedVault = (cardFlow?.attached_vaults || []).find((v) => v.id === vSnap.vault_id && v.kind === 'workbench');
        if (matchedVault) {
          const openBtn = el('button', `打开 ${matchedVault.title || matchedVault.id} ↗`, 'btn soft sm');
          openBtn.type = 'button';
          openBtn.addEventListener('click', () => openVaultWorkbench(matchedVault));
          snapHead.append(openBtn);
        }
        snapCard.append(snapHead);
        const grid = el('div', '', 'vault-snap-grid');
        for (const it of vSnap.items) {
          const chip = el('div', '', 'vault-snap-chip');
          chip.append(el('span', `${it.id || ''}${it.sha8 ? ` #${it.sha8}` : ''}`, 'vault-snap-id'));
          const st = it.status || 'pending';
          const stTxt = st === 'approved' ? '已验收' : st === 'needs_tweak' ? '待调优' : '未标记';
          const stCls = st === 'approved' ? 'green' : st === 'needs_tweak' ? 'amber' : 'muted';
          chip.append(el('span', stTxt, `mini-badge ${stCls}`));
          grid.append(chip);
        }
        snapCard.append(grid);
        stage.append(snapCard);
      }

      if (files.script || chapters.length) {
        const fold = el('details', '', 'fold-panel');
        const sum = el('summary');
        sum.append(el('span', '展开附带文稿与章节时间轴'));
        fold.append(sum);
        const fBody = el('div', '', 'fold-body');
        if (chapters.length) {
          const tsText = chapters.map((c) => `${fmtDuration(c.start_sec)} ${c.label || c.title || ''}`).join('\n');
          const row = el('div', '', 'actions-row');
          row.append(singlePort.makeCopyButton(tsText, '复制章节时间轴', showToast));
          fBody.append(row);
        }
        if (files.script) {
          const pre = el('pre', '展开后自动加载文档内容…', 'script-preview-box');
          fBody.append(pre);
          let loaded = false;
          fold.addEventListener('toggle', async () => {
            if (!fold.open || loaded) return;
            loaded = true;
            try {
              const resp = await global.fetch(mediaUrl(files.script), { headers: webHeaders() });
              pre.textContent = await resp.text();
            } catch { pre.textContent = '无法加载文档内容。'; }
          });
        }
        fold.append(fBody);
        stage.append(fold);
      }
    }

    function renderRawFilePreview(it) {
      const stage = $('media-episode-detail');
      if (!stage || !it) return;
      stage.replaceChildren();
      const enc = it.rel_path.split('/').map(encodeURIComponent).join('/');
      const url = `/api/media/file/${enc}${authQuery('?')}`;
      const dlUrl = `/api/media/file/${enc}?download=1${authQuery('&')}`;
      const card = el('section', '', 'card');
      const head = el('div', '', 'ep-studio-head');
      head.append(el('h2', it.rel_path));
      const dl = el('a', '⬇ 下载原文件', 'btn primary sm');
      dl.href = dlUrl;
      dl.download = it.name;
      head.append(dl);
      card.append(head);
      if (it.kind === 'video') {
        const v = document.createElement('video');
        v.className = 'episode-video';
        v.controls = true;
        v.src = url;
        card.append(v);
      } else if (it.kind === 'image') {
        const img = document.createElement('img');
        img.src = url;
        img.alt = it.name;
        img.style.maxWidth = '100%';
        img.style.borderRadius = '8px';
        card.append(img);
      } else {
        const pre = el('pre', '正在读取…', 'script-preview-box');
        card.append(pre);
        global.fetch(url, { headers: webHeaders() }).then((r) => r.text()).then((t) => { pre.textContent = t; }).catch(() => { pre.textContent = '无法读取内容'; });
      }
      stage.append(card);
    }

    function renderArtifactsListFromCache() {
      const epListEl = $('media-episode-list');
      const rawListEl = $('media-raw-files-list');
      if (!mediaCache || !epListEl) return;
      const allArtifacts = mediaCache.artifacts || mediaCache.episodes || [];
      const items = mediaCache.items || [];

      const filtered = artifactCardFilter
        ? allArtifacts.filter((a) => a.card_id === artifactCardFilter)
        : allArtifacts;

      epListEl.replaceChildren();
      if (filtered.length) {
        if (!selectedArtifactId || !filtered.some((e) => e.episode_id === selectedArtifactId)) {
          selectedArtifactId = filtered[0].episode_id;
        }
        for (const art of filtered) {
          const btn = el('button', '', `episode-card${art.episode_id === selectedArtifactId ? ' active' : ''}`);
          btn.type = 'button';
          if (art.files?.cover) {
            const enc = art.files.cover.split('/').map(encodeURIComponent).join('/');
            const img = document.createElement('img');
            img.className = 'ep-thumb';
            img.loading = 'lazy';
            img.src = `/api/media/file/${enc}${authQuery('?')}`;
            img.alt = art.episode_title || art.episode_id;
            btn.append(img);
          }
          btn.append(el('div', art.episode_title || art.episode_id, 'ep-card-title'));
          const meta = el('div', '', 'ep-card-meta');
          if (art.card_id) meta.append(el('span', art.card_id, 'mini-badge accent'));
          if (art.duration_sec) meta.append(el('span', fmtDuration(art.duration_sec), 'mini-badge muted'));
          meta.append(el('span', art.created_at || ''));
          btn.append(meta);
          btn.addEventListener('click', () => {
            selectedArtifactId = art.episode_id;
            for (const c of epListEl.querySelectorAll('.episode-card')) c.classList.remove('active');
            btn.classList.add('active');
            renderArtifactDetail(art);
          });
          epListEl.append(btn);
        }
        const activeArt = filtered.find((e) => e.episode_id === selectedArtifactId) || filtered[0];
        renderArtifactDetail(activeArt);
      } else {
        epListEl.append(el('div', '当前筛选下暂无带血缘记录的产物，可在下方原始目录查看散装文件。', 'sb-hint'));
        if (items.length) {
          $('media-raw-files-fold').open = true;
          renderRawFilePreview(items[0]);
        } else {
          renderArtifactDetail(null);
        }
      }

      rawListEl.replaceChildren();
      for (const it of items) {
        const row = el('div', '', 'raw-file-row');
        row.append(el('span', it.rel_path, 'raw-file-name'), el('span', fmtBytes(it.size_bytes), 'muted'));
        const pv = el('button', '查看', 'link-btn');
        pv.type = 'button';
        pv.addEventListener('click', () => renderRawFilePreview(it));
        row.append(pv);
        rawListEl.append(row);
      }
    }

    async function refreshArtifactsVault() {
      if (!headlessEnabled) return;
      const statsEl = $('media-stats-bar');
      try {
        const data = await apiJson('/api/media');
        mediaCache = data;
        const artifacts = data.artifacts || data.episodes || [];
        const items = data.items || [];
        const diskTxt = data.disk?.available_bytes ? ` · 磁盘剩 ${fmtBytes(data.disk.available_bytes)}` : '';
        statsEl.textContent = `${artifacts.length} 份血缘产物 · ${items.length} 个交付文件（${fmtBytes(data.total_bytes)}）${diskTxt}`;
        if ($('tab-artifacts')) $('tab-artifacts').textContent = `产物库 (${artifacts.length || items.length})`;
        if ($('media-raw-count')) $('media-raw-count').textContent = String(items.length);

        const sel = $('artifact-card-filter');
        if (sel) {
          const prev = sel.value;
          const cardIds = [...new Set(artifacts.map((a) => a.card_id).filter(Boolean))];
          const first = el('option', '全部卡带产物');
          first.value = '';
          sel.replaceChildren(first);
          for (const cid of cardIds) {
            const cObj = cards.find((c) => c.id === cid);
            const o = el('option', cObj ? `${cObj.title} (${cid})` : cid);
            o.value = cid;
            sel.append(o);
          }
          sel.value = cardIds.includes(prev) ? prev : '';
          artifactCardFilter = sel.value;
        }
        renderArtifactsListFromCache();
      } catch (err) {
        statsEl.textContent = `加载产物库失败：${err?.error || err?.code || '未知错误'}`;
      }
    }

    // ==================== AI / Agent JSON 索引弹窗 ====================
    async function loadJsonIndexModal() {
      const pre = $('json-index-pre');
      if (!pre) return;
      pre.textContent = '正在拉取 /api/index…';
      if ($('json-index-raw-link')) $('json-index-raw-link').href = `/api/index${authQuery('?')}`;
      try {
        const idx = await apiJson('/api/index');
        pre.textContent = JSON.stringify(idx, null, 2);
      } catch (err) {
        pre.textContent = JSON.stringify({ ok: false, error: err?.error || err?.code || 'failed' }, null, 2);
      }
    }

    // ==================== 顶层三分区路由 ====================
    function setMode(mode) {
      if (mode === 'news') {
        const ext = getAnyDatastoreExtension();
        if (ext) openMountedDatastoreForCard((ext.card_ids || [])[0], '');
        return;
      }
      const norm = mode === 'media' ? 'artifacts' : mode;
      const modes = ['single', 'instances', 'artifacts'];
      const active = modes.includes(norm) ? norm : 'single';
      $('view-single').classList.toggle('hidden', active !== 'single');
      $('view-instances').classList.toggle('hidden', active !== 'instances');
      $('view-artifacts')?.classList.toggle('hidden', active !== 'artifacts');
      for (const m of modes) {
        const tab = $(`tab-${m}`);
        if (!tab) continue;
        const on = active === m;
        tab.classList.toggle('is-active', on);
        tab.setAttribute('aria-selected', String(on));
      }
      if (active === 'instances') void refreshInstances();
      if (active === 'artifacts') void refreshArtifactsVault();
      if (IS_WEB_HEADLESS && typeof history !== 'undefined' && location.hash !== `#${active}`) {
        try { history.replaceState(null, '', `${location.pathname}${location.search}#${active}`); } catch {}
      }
    }

    if (IS_WEB_HEADLESS && typeof global.addEventListener === 'function') {
      global.addEventListener('hashchange', () => {
        const h = (location.hash || '').replace(/^#/, '');
        if (['single', 'instances', 'artifacts', 'media', 'news'].includes(h)) setMode(h);
      });
    }

    $('tab-single').addEventListener('click', () => setMode('single'));
    $('tab-instances').addEventListener('click', () => setMode('instances'));
    $('tab-artifacts')?.addEventListener('click', () => setMode('artifacts'));
    $('live-banner-close')?.addEventListener('click', hideLiveBanner);

    $('single-subtabs')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-stab]');
      if (btn) setSingleTab(btn.dataset.stab);
    });
    $('inst-subtabs')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-itab]');
      if (btn) setInstTab(btn.dataset.itab);
    });

    $('inst-mem-filter-pills')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-mfilter]');
      if (!btn) return;
      instMemFilter = btn.dataset.mfilter;
      for (const b of $('inst-mem-filter-pills').querySelectorAll('button')) b.classList.toggle('active', b === btn);
      renderCurrentInstanceTables();
    });
    $('inst-mem-search')?.addEventListener('input', (ev) => {
      instMemQuery = ev.target.value || '';
      renderCurrentInstanceTables();
    });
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

    const openCreateInstModal = () => {
      $('inst-create-error').textContent = '';
      $('inst-create-modal')?.classList.remove('hidden');
      $('inst-name')?.focus();
    };
    const closeCreateInstModal = () => $('inst-create-modal')?.classList.add('hidden');
    $('inst-open-create-btn')?.addEventListener('click', openCreateInstModal);
    $('inst-empty-create-btn')?.addEventListener('click', openCreateInstModal);
    $('inst-create-close')?.addEventListener('click', closeCreateInstModal);
    $('inst-create-cancel')?.addEventListener('click', closeCreateInstModal);
    $('inst-create-modal')?.addEventListener('click', (ev) => { if (ev.target === $('inst-create-modal')) closeCreateInstModal(); });

    $('btn-json-index')?.addEventListener('click', () => {
      $('json-index-modal')?.classList.remove('hidden');
      void loadJsonIndexModal();
    });
    $('json-index-close')?.addEventListener('click', () => $('json-index-modal')?.classList.add('hidden'));
    $('json-index-modal')?.addEventListener('click', (ev) => { if (ev.target === $('json-index-modal')) $('json-index-modal').classList.add('hidden'); });
    $('json-index-refresh')?.addEventListener('click', () => void loadJsonIndexModal());
    $('json-index-copy')?.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText($('json-index-pre')?.textContent || '');
        showToast('已复制 AI JSON 索引');
      } catch { showToast('复制失败'); }
    });

    $('vault-modal-close')?.addEventListener('click', closeVaultWorkbench);
    $('vault-modal-reload')?.addEventListener('click', () => {
      if (activeVaultSpec) openVaultWorkbench(activeVaultSpec);
    });
    $('vault-workbench-modal')?.addEventListener('click', (ev) => {
      if (ev.target === $('vault-workbench-modal')) closeVaultWorkbench();
    });
    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape' && $('vault-workbench-modal') && !$('vault-workbench-modal').classList.contains('hidden')) {
        closeVaultWorkbench();
      }
    });

    $('news-filter-form')?.addEventListener('submit', (ev) => { ev.preventDefault(); void refreshDatastoreExtension(); });
    $('news-sort-select')?.addEventListener('change', () => void refreshDatastoreExtension());
    $('news-refresh-btn')?.addEventListener('click', () => void refreshDatastoreExtension());
    $('news-reset-tree-btn')?.addEventListener('click', resetExtFilters);
    $('news-toggle-all-btn')?.addEventListener('click', () => {
      extAllExpanded = !extAllExpanded;
      $('news-toggle-all-btn').textContent = extAllExpanded ? '折叠全部详情' : '展开全部详情';
      for (const d of document.querySelectorAll('#news-list details.news-fold')) d.open = extAllExpanded;
    });
    $('media-refresh-btn')?.addEventListener('click', () => void refreshArtifactsVault());
    $('artifact-card-filter')?.addEventListener('change', () => {
      artifactCardFilter = $('artifact-card-filter').value || '';
      renderArtifactsListFromCache();
    });

    $('btn-notify-test')?.addEventListener('click', async () => {
      const btn = $('btn-notify-test');
      btn.disabled = true;
      try {
        const res = await apiJson('/api/notify/test', { method: 'POST', body: {} });
        showToast(`测试邮件已发送至 ${res.to || '目标邮箱'}`);
      } catch (err) {
        showToast(err?.error || '邮件发送失败');
      } finally {
        btn.disabled = false;
      }
    });

    $('card-select').addEventListener('change', chooseCard);
    $('run-select').addEventListener('change', () => {
      stopFallbackTimer();
      current = runs.get($('run-select').value) || null;
      if (current) {
        setSingleTab('result');
        clearResult('正在读取本地存证记录…');
        controls();
        refreshShelves();
        void readRun();
      } else {
        setSingleTab('config');
        clearResult('准备新建一次试跑。');
        controls();
        refreshShelves();
      }
    });
    $('new-run').addEventListener('click', () => { if (!$('new-run').disabled) switchToNewRun(); });
    $('read-run').addEventListener('click', readRun);

    $('run-form').addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if ($('start-run').disabled || !$('run-form').reportValidity()) return;
      stopFallbackTimer();
      locked = true;
      controls();
      try {
        const bytes = crypto.getRandomValues(new Uint8Array(12));
        const request_id = 'run-' + Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
        const inputs = Object.fromEntries(fields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
        runMetaStore[request_id] = { card_id: $('card-select').value, inputs, status: 'running', summary: '执行中…', ts: Date.now() };
        saveRunMetaStore(runMetaStore);

        current = { card_id: $('card-select').value, request_id, status: '' };
        runs.set(request_id, current);
        setSingleTab('result');
        refreshShelves();
        clearResult('已提交运行单，正在实时执行…');
        singlePort.renderParamResultMap($('single-param-result-map'), { card: cards.find((c) => c.id === current.card_id), inputsUsed: inputs });
        pushActivity('发起新试跑', `单号 ${request_id} · 卡带 ${current.card_id}`, 'amber');
        startLiveTicker('single', '单次试跑');
        const run = await request({ op: 'start', card_id: current.card_id, request_id, inputs });
        show(run);
        if (run.status === 'succeeded') pushActivity('试跑完成并存证', `单号 ${request_id} 核验通过`, 'green');
        if (run.status === 'running') timer = setTimeout(readRun, 2000);
      } catch (error) {
        stopLiveTicker();
        activeRunKind = null;
        $('start-run').textContent = '▶ 开始本次试跑';
        setLiveBanner('error', `✕ 启动失败：${errorText(error)}`);
        clearResult('启动未成功，保留本次单号可供核查。');
        $('run-error').textContent = errorText(error);
        pushActivity('启动拦截或失败', errorText(error), 'rose');
      } finally {
        locked = false;
        if (activeRunKind !== 'single') $('start-run').textContent = '▶ 开始本次试跑';
        controls();
      }
    });

    $('cancel-run').addEventListener('click', async () => {
      if ($('cancel-run').disabled) return;
      stopFallbackTimer();
      locked = true;
      controls();
      try {
        const result = await request({ op: 'cancel', card_id: current.card_id, request_id: current.request_id });
        if (result.status) show(result);
        else if (result.accepted !== true) throw { code: 'operation.failed' };
        $('status-note').textContent = '已发出取消信号，正在等待子进程有界收尾…';
        pushActivity('取消信号已发出', `单号 ${current.request_id}`, 'amber');
        timer = setTimeout(readRun, 300);
      } catch (error) {
        clearResult('取消状态待确认，请刷新查看实际状态。');
        $('run-error').textContent = errorText(error);
      } finally {
        locked = false;
        controls();
      }
    });

    const applyTheme = (t) => {
      document.documentElement.dataset.theme = t;
      try { localStorage.setItem(THEME_KEY, t); } catch {}
      for (const btn of $('theme-picker').querySelectorAll('.theme-card')) {
        btn.classList.toggle('active', btn.dataset.themeVal === t);
      }
    };
    $('btn-settings').addEventListener('click', () => $('modal-mask').classList.remove('hidden'));
    $('modal-close').addEventListener('click', () => $('modal-mask').classList.add('hidden'));
    $('modal-done').addEventListener('click', () => $('modal-mask').classList.add('hidden'));
    $('modal-mask').addEventListener('click', (ev) => { if (ev.target === $('modal-mask')) $('modal-mask').classList.add('hidden'); });
    $('theme-picker').addEventListener('click', (ev) => {
      const card = ev.target.closest('.theme-card[data-theme-val]');
      if (card) applyTheme(card.dataset.themeVal);
    });
    try { const t = localStorage.getItem(THEME_KEY); if (t) applyTheme(t); } catch {}

    $('inst-trigger').addEventListener('change', () => { $('inst-interval').disabled = $('inst-trigger').value !== 'interval'; });
    $('inst-card-select').addEventListener('change', () => {
      const card = cards.find((c) => c.id === $('inst-card-select').value);
      if (card) instCreateFields = singlePort.buildInputControls(card, $('inst-create-inputs'), 'inst-create-input');
    });
    $('inst-create-form').addEventListener('submit', async (ev) => {
      ev.preventDefault();
      $('inst-create-error').textContent = '';
      const inputs = Object.fromEntries(instCreateFields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
      const trigger_kind = $('inst-trigger').value;
      try {
        const res = await request({
          op: 'instance_create',
          card_id: $('inst-card-select').value,
          name: $('inst-name').value.trim(),
          trigger_kind,
          interval_secs: trigger_kind === 'interval' ? Number($('inst-interval').value) : null,
          inputs,
          missed_ask_threshold: Number($('inst-missed-threshold').value) || 3
        });
        $('inst-name').value = '';
        selectedInstanceId = res.instance.id;
        closeCreateInstModal();
        showToast(`已创建长期实例「${res.instance.name}」`);
        await refreshInstances();
      } catch (err) { $('inst-create-error').textContent = errorText(err); }
    });
    $('inst-hot-form').addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!selectedInstanceId) return;
      const inputs = Object.fromEntries(instHotFields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
      try {
        await request({ op: 'instance_update_inputs', instance_id: selectedInstanceId, inputs });
        await refreshInstances();
        showToast('热更新参数已保存，下一轮生效');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-wake-btn').addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      const wakeBtn = $('inst-wake-btn');
      wakeBtn.disabled = true;
      $('inst-action-error').textContent = '';
      activeInstId = selectedInstanceId;
      activeInstSteps = [];
      singlePort.renderSteps($('inst-step-strip'), [], STEP_STATES);
      $('inst-live-summary').textContent = '正在执行本轮任务，步骤进度会在此实时推进…';
      $('inst-live-actions').replaceChildren();
      const instName = currentInstDetail?.instance?.name || '长期实例';
      startLiveTicker('instance', `「${instName}」`);
      try {
        const res = await request({ op: 'instance_wake', instance_id: selectedInstanceId, reason: 'manual_wake' });
        const sec = elapsedSecs();
        stopLiveTicker();
        activeRunKind = null;
        const round = res?.round || {};
        const ok = round.status === 'succeeded';
        const sumTxt = extractSummaryText(round.outputs || []);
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
          const btns = [];
          if (ok) {
            const cExt = getCardExtension(currentInstDetail?.instance?.card_id);
            if (cExt) {
              const b = el('button', `打开本实例${cExt.label || '数据面板'}`, 'btn primary sm');
              b.type = 'button';
              b.addEventListener('click', () => setInstTab('ext'));
              btns.push(b);
            } else if (headlessEnabled) {
              btns.push(makeJumpBtn('查看产物库', 'artifacts', 'btn primary sm'));
            }
          }
          $('inst-live-actions').replaceChildren(...btns);
        }
        if (ok) {
          setLiveBanner('done', `✓ 「${instName}」本轮完成（${sec}s）${sumTxt ? ' · ' + sumTxt : ''}`);
          showToast(`「${instName}」本轮完成`);
          void refreshTopBadges();
        } else {
          setLiveBanner('error', `✕ 「${instName}」本轮未成功（${STATES[round.status] || round.status}）`);
        }
        await refreshInstances();
      } catch (err) {
        stopLiveTicker();
        activeRunKind = null;
        const msg = errorText(err);
        $('inst-action-error').textContent = msg;
        const box = $('inst-live-box');
        if (box) {
          box.classList.remove('hidden');
          box.dataset.live = 'error';
          $('inst-live-spinner')?.classList.add('hidden');
          $('inst-live-title').textContent = `✕ 唤醒失败：${msg}`;
        }
        setLiveBanner('error', `✕ 长期实例执行失败：${msg}`);
      } finally {
        wakeBtn.disabled = false;
        wakeBtn.textContent = '▶ 立刻跑一轮';
      }
    });
    $('inst-toggle-btn').addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      const inst = instancesCache.find((i) => i.id === selectedInstanceId);
      try { await request({ op: 'instance_toggle', instance_id: selectedInstanceId, action: inst?.status === 'paused' ? 'resume' : 'pause' }); await refreshInstances(); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-catchup-btn').addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      try { await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'catch_up_once' }); await refreshInstances(); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-skip-btn').addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      try { await request({ op: 'instance_resolve_missed', instance_id: selectedInstanceId, decision: 'skip_to_next' }); await refreshInstances(); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-refresh-btn').addEventListener('click', () => void refreshInstances());
    $('steward-form').addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const msg = $('steward-input').value.trim();
      if (!msg) return;
      $('steward-input').value = '';
      await askSteward(msg);
    });
    $('steward-chips').addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-prompt]');
      if (btn) void askSteward(btn.dataset.prompt);
    });
    $('inst-fleet-nav-btn')?.addEventListener('click', () => {
      fleetMode = true;
      void refreshInstances();
    });
    $('inst-empty-fleet-btn')?.addEventListener('click', () => {
      fleetMode = true;
      void refreshInstances();
    });
    $('fleet-refresh-btn')?.addEventListener('click', () => void refreshFleetOverview());
    $('fleet-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const msg = $('fleet-input').value.trim();
      if (!msg) return;
      $('fleet-input').value = '';
      await askFleet(msg);
    });
    $('steward-open-engine-btn')?.addEventListener('click', () => void openStewardEngineModal());
    $('fleet-open-engine-btn')?.addEventListener('click', () => void openStewardEngineModal());
    $('steward-confirm-policy')?.addEventListener('change', (ev) => void updateConfirmPolicyQuick(ev.target.value));
    $('fleet-confirm-policy')?.addEventListener('change', (ev) => void updateConfirmPolicyQuick(ev.target.value));
    $('inst-edit-trigger')?.addEventListener('change', (ev) => {
      if ($('inst-edit-interval')) $('inst-edit-interval').disabled = ev.target.value !== 'interval';
    });
    $('inst-trigger-form')?.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      if (!selectedInstanceId) return;
      const trigger_kind = $('inst-edit-trigger').value;
      const interval_secs = trigger_kind === 'interval' ? Number($('inst-edit-interval').value || 3600) : null;
      try {
        await request({ op: 'instance_update_trigger', instance_id: selectedInstanceId, trigger_kind, interval_secs });
        await refreshInstances();
        showToast('触发计划已更新');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('se-close')?.addEventListener('click', () => $('steward-engine-modal')?.classList.add('hidden'));
    $('se-cancel-btn')?.addEventListener('click', () => $('steward-engine-modal')?.classList.add('hidden'));
    $('steward-engine-modal')?.addEventListener('click', (ev) => {
      if (ev.target === $('steward-engine-modal')) $('steward-engine-modal').classList.add('hidden');
    });
    $('se-mode-picker')?.addEventListener('click', (ev) => {
      const btn = ev.target.closest('[data-se-mode]');
      if (!btn) return;
      seDraftMode = btn.dataset.seMode;
      applySeModeUI();
    });
    $('se-provider')?.addEventListener('change', (ev) => populateProviderPresetFields(ev.target.value, true));
    $('se-save-btn')?.addEventListener('click', () => void saveStewardEngine(true));
    $('se-test-btn')?.addEventListener('click', () => void testStewardEngine());

    function handlePushEvent(ev) {
      if (!ev) return;
      if (ev.kind === 'instance_running') {
        activeInstId = ev.request_id;
        activeInstSteps = [];
        if (activeRunKind !== 'instance') startLiveTicker('instance', '定时长期实例');
        return;
      }
      if (ev.kind === 'instance_step' && ev.step_id) {
        activeRunStepText = `${ev.step_id}（${STEP_STATES[ev.status] || ev.status}）`;
        if (!activeInstId || ev.request_id === activeInstId || ev.request_id === selectedInstanceId) {
          const found = activeInstSteps.find((s) => s.id === ev.step_id);
          if (found) found.status = ev.status;
          else activeInstSteps.push({ id: ev.step_id, status: ev.status });
          singlePort.renderSteps($('inst-step-strip'), activeInstSteps, STEP_STATES);
        }
        return;
      }
      if (ev.kind === 'instance_updated') {
        void refreshTopBadges();
        if (!$('view-instances').classList.contains('hidden')) void refreshInstances();
        return;
      }
      if (!current || ev.request_id !== current.request_id) return;
      if (ev.kind === 'step' && ev.step_id) {
        activeRunStepText = `${ev.step_id}（${STEP_STATES[ev.status] || ev.status}）`;
        const steps = Array.isArray(current.steps) ? [...current.steps] : [];
        const found = steps.find((s) => s.id === ev.step_id);
        if (found) found.status = ev.status;
        else steps.push({ id: ev.step_id, status: ev.status });
        current.steps = steps;
        singlePort.renderSteps($('step-strip'), steps, STEP_STATES);
        pushActivity(`步骤 · ${ev.step_id}`, `状态：${STEP_STATES[ev.status] || ev.status}`, ev.status === 'succeeded' ? 'green' : '');
      } else if (ev.kind === 'settled') {
        void readRun();
      }
    }

    if (global.__TAURI__?.event?.listen) {
      global.__TAURI__.event.listen('relay:event', (event) => handlePushEvent(event.payload));
    } else if (IS_WEB_HEADLESS && typeof global.EventSource === 'function') {
      const es = new global.EventSource(`/api/events${authQuery('?')}`);
      es.addEventListener('relay:event', (msg) => {
        try { handlePushEvent(JSON.parse(msg.data)); } catch {}
      });
      global.addEventListener('pagehide', () => es.close());
    }

    global.addEventListener('pagehide', stopFallbackTimer);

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
          $('role-navigation').append(back);
        }
        cards = catalog.cards || [];
        void refreshStewardEngine();
        for (const run of catalog.runs || []) runs.set(run.request_id, run);
        const makeOpts = () => cards.map((card) => {
          const opt = el('option', card.title);
          opt.value = card.id;
          return opt;
        });
        $('card-select').replaceChildren(...makeOpts());
        $('inst-card-select').replaceChildren(...makeOpts());
        let stored;
        try { stored = sessionStorage.getItem('relay.card'); } catch {}
        const urlParams = new URLSearchParams(location.search);
        const requested = urlParams.get('card') || stored;
        if (cards.some((c) => c.id === requested)) $('card-select').value = requested;

        if (health?.mode === 'headless') {
          headlessEnabled = true;
          mountedExtensions = Array.isArray(health.mounted_extensions) ? health.mounted_extensions : [];
          cardFlows = (health.card_flows && typeof health.card_flows === 'object') ? health.card_flows : {};
          $('tab-artifacts')?.classList.remove('hidden');
          $('btn-json-index')?.classList.remove('hidden');
          $('headless-settings-box')?.classList.remove('hidden');
          const smtpEl = $('headless-smtp-status');
          if (smtpEl) smtpEl.textContent = health.smtp_enabled ? '邮件通知：✓ 已启用' : '邮件通知：未配置（请在 local.env 填 CF_SMTP_USER/PASS）';
        }

        loaded = cards.length > 0;
        if (loaded) {
          pushActivity('运行台就绪', `已加载 ${cards.length} 张授权卡带，历史存证 ${(catalog.runs || []).length} 条。`, 'green');
          chooseCard();
          instCreateFields = singlePort.buildInputControls(cards[0], $('inst-create-inputs'), 'inst-create-input');
        } else {
          $('card-title').textContent = '暂无可用卡带';
          singlePort.renderActivityFeed($('rail-activity-pane'), activities);
        }

        if (headlessEnabled) {
          void refreshTopBadges();
          void request({ op: 'instance_list' }).then((r) => {
            if ($('tab-instances') && Array.isArray(r?.instances)) {
              $('tab-instances').textContent = `长期实例 (${r.instances.length})`;
            }
          }).catch(() => {});
          const initTab = urlParams.get('tab') || (location.hash || '').replace(/^#/, '');
          const initSub = urlParams.get('sub') || '';
          const initVault = urlParams.get('vault') || '';
          if (['artifacts', 'media', 'instances', 'single', 'news'].includes(initTab)) {
            setMode(initTab);
            if (initTab === 'single' && ['config', 'result', 'ext'].includes(initSub)) setSingleTab(initSub);
          }
          if (initVault) {
            const flow = getCardFlow($('card-select')?.value || '');
            const foundV = (flow?.attached_vaults || []).find((v) => v.id === initVault);
            if (foundV) handleOpenVault(foundV);
          }
        }
      } catch (error) {
        $('card-title').textContent = '无法加载运行台配置';
        $('run-error').textContent = errorText(error);
        pushActivity('加载失败', errorText(error), 'rose');
        controls();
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
