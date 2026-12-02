/* R5 客户运行台 · 前端总装连接入口
 * 职责：唯一持有客户端运行台 Tauri desktop_request IPC 桥与 relay:event 实时监听，
 * 从大门装配 R5a 单次运行舞台 与 R5b 长期实例守护台两间子房，零业务硬编码。 */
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

  const STATES = {
    running: '执行中',
    succeeded: '已完成',
    failed: '执行失败',
    cancelled: '已取消',
    rejected: '被准入拦截',
    unknown: '状态未知（已停止，不会自动重试）'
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

  function request(payload) {
    if (typeof global.__CF_RUNTIME_TRANSPORT__ === 'function') {
      return global.__CF_RUNTIME_TRANSPORT__(payload);
    }
    if (global.__TAURI__?.core?.invoke) {
      return global.__TAURI__.core.invoke('desktop_request', { request: payload });
    }
    return Promise.reject({ code: 'operation.denied', message: '请通过桌面端 relay-runtime 打开客户运行台。' });
  }

  function errorText(error) {
    const code = /^[a-z][a-z0-9_.-]{0,79}$/.test(error?.code || '') ? error.code : 'operation.failed';
    return `${code} · ${ERRORS[code] || '操作未确认，请刷新核查'}`;
  }

  function mountRuntimeDesk() {
    const runs = new Map();
    const stewardReplies = new Map();
    let cards = [], fields = [], current = null, timer = null, revision = 0;
    let loaded = false, locked = false, reading = false;
    let instancesCache = [], selectedInstanceId = null;
    let instCreateFields = [], instHotFields = [];
    let activities = [];
    let helperMsgs = [{ from: 'bot', text: '选好左侧授权卡带并填好开放选项即可运行；需要定时自动运行或热更新参数，可切换顶部「长期实例」。' }];

    const nowShort = () => new Date().toLocaleTimeString('zh-CN', { hour12: false });
    const showToast = (msg) => {
      const t = $('toast');
      if (!t) return;
      t.textContent = msg;
      t.classList.add('show');
      clearTimeout(showToast._t);
      showToast._t = setTimeout(() => t.classList.remove('show'), 2200);
    };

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

    function controls() {
      const anyRunning = [...runs.values()].some((r) => r.status === 'running');
      $('card-select').disabled = !loaded || locked;
      $('run-select').disabled = !loaded || locked;
      $('start-run').disabled = !loaded || locked || !!current || anyRunning;
      $('new-run').disabled = !loaded || locked || !current || anyRunning;
      $('read-run').disabled = !current || locked || reading;
      $('cancel-run').disabled = !current || locked || (!!current.status && current.status !== 'running');
    }

    function refreshPreview() {
      const card = cards.find((c) => c.id === $('card-select').value);
      singlePort.renderLivePreview($('live-preview-box'), { card, fields, current, STATES });
    }

    function refreshShelves() {
      singlePort.renderCartShelf($('cart-shelf'), $('card-count-badge'), {
        cards,
        activeCardId: $('card-select').value,
        disabled: $('card-select').disabled,
        onSelectCard(id) { $('card-select').value = id; chooseCard(); }
      });
      const cardId = $('card-select').value;
      const option = document.createElement('option');
      option.textContent = '新建一次运行';
      option.value = '';
      $('run-select').replaceChildren(option);
      const filtered = [];
      for (const run of runs.values()) {
        if (run.card_id !== cardId) continue;
        filtered.push(run);
        const item = document.createElement('option');
        item.textContent = `${run.request_id} · ${STATES[run.status] || run.status || '提交中'}`;
        item.value = run.request_id;
        $('run-select').append(item);
      }
      $('run-select').value = current?.request_id || '';
      singlePort.renderRunShelf($('rec-shelf'), $('rec-count-badge'), {
        runsList: [...filtered].reverse(),
        activeRequestId: current?.request_id || null,
        disabled: $('run-select').disabled,
        STATES,
        onSelectRun(reqId) {
          $('run-select').value = reqId;
          $('run-select').dispatchEvent(new Event('change'));
        }
      });
    }

    function clearResult(note) {
      $('run-status').textContent = '待运行';
      $('run-status').removeAttribute('data-state');
      $('run-output').replaceChildren();
      $('step-strip').replaceChildren();
      $('run-error').textContent = '';
      $('status-note').textContent = note;
      $('request-id').textContent = current ? `单号：${current.request_id}` : '';
      $('integrity-badge').textContent = '等待产出';
      $('integrity-badge').className = 'mini-badge muted';
      $('output-section').classList.remove('done-focus');
    }

    function switchToNewRun(note = '准备新建一次运行，确认选项后点击「开始运行」即可提交。') {
      stopFallbackTimer();
      current = null;
      refreshShelves();
      clearResult(note);
      controls();
      refreshPreview();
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
      clearResult(STATES[run.status]);
      $('run-status').textContent = STATES[run.status];
      $('run-status').dataset.state = run.status;
      if (run.integrity) {
        $('status-note').textContent += ` · 保险库校验：${run.integrity}`;
        $('integrity-badge').textContent = run.integrity === 'verified' ? '✓ 存证已核验' : run.integrity;
        $('integrity-badge').className = `mini-badge ${run.integrity === 'verified' ? 'green' : 'amber'}`;
      }
      if (run.status === 'succeeded') $('output-section').classList.add('done-focus');
      singlePort.renderSteps($('step-strip'), run.steps, STEP_STATES);
      if (run.error) $('run-error').textContent = errorText(run.error);
      singlePort.renderOutputs($('run-output'), outputs, showToast);
      refreshShelves();
      controls();
      refreshPreview();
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
      $('form-card-heading').textContent = `${card.title} · 开放选项`;
      $('open-opts-badge').textContent = card.inputs.length ? `${card.inputs.length} 项开放` : '一键直出';
      fields = singlePort.buildInputControls(card, $('run-inputs'), 'run-input', {}, () => {
        refreshPreview();
        if (current && current.status && current.status !== 'running' && !locked) {
          switchToNewRun('已调整参数，点击「开始运行」即可发起新的一单。');
        }
      }, true);
      clearResult('填好开放选项后点击「开始运行」，或从左侧历史存证中选择一单回看。');
      controls();
      refreshShelves();
      refreshPreview();
    }

    // ===== 长期实例（委托 R5b 渲染） =====
    async function refreshInstances() {
      try {
        const res = await request({ op: 'instance_list' });
        instancesCache = res.instances || [];
        if (!selectedInstanceId && instancesCache.length) selectedInstanceId = instancesCache[0].id;
        else if (selectedInstanceId && !instancesCache.some((i) => i.id === selectedInstanceId)) {
          selectedInstanceId = instancesCache[0]?.id || null;
        }
        instancesPort.renderInstanceList($('inst-list'), $('inst-count-badge'), {
          instances: instancesCache,
          selectedInstanceId,
          INST_STATES,
          onSelect(id) { selectedInstanceId = id; void refreshInstances(); }
        });
        if (selectedInstanceId) await loadInstanceDetail(selectedInstanceId);
        else {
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
        const inst = detail.instance;
        const card = cards.find((c) => c.id === inst.card_id);
        $('inst-empty').classList.add('hidden');
        $('inst-detail-wrap').classList.remove('hidden');
        $('inst-action-error').textContent = '';

        $('inst-title').textContent = inst.name;
        instancesPort.renderStewardChips($('steward-chips'), card, inst);
        instancesPort.renderStewardReply({
          box: $('steward-reply'), sdkBadge: $('steward-sdk-badge'),
          actionBadge: $('steward-action-badge'), answerEl: $('steward-answer'), diagBox: $('steward-diagnosis')
        }, stewardReplies.get(instanceId) || null);

        const badge = $('inst-status-badge');
        badge.textContent = INST_STATES[inst.status] || inst.status;
        badge.dataset.instState = inst.status;
        $('inst-notice').textContent = inst.notice || '';

        $('inst-trigger-meta').textContent = inst.trigger.kind === 'interval'
          ? `定时触发：每 ${inst.trigger.interval_secs} 秒 · 下次 ${instancesPort.formatTime(inst.trigger.next_due_epoch)}`
          : '触发方式：手动 / 外部接口唤醒';
        $('inst-toggle-btn').textContent = inst.status === 'paused' ? '恢复守护' : '暂停守护';

        const showAttn = inst.status === 'needs_attention';
        $('inst-attention').classList.toggle('hidden', !showAttn);
        if (showAttn) $('inst-attention-text').textContent = inst.notice || '实例需要您的确认后再继续。';

        $('inst-hot-badge').classList.toggle('hidden', !inst.has_pending_hot_update);
        if (card) {
          instHotFields = singlePort.buildInputControls(card, $('inst-hot-inputs'), 'inst-hot-input', inst.pending_inputs || inst.active_inputs || {});
        }

        instancesPort.renderPolicyAndMemory({
          policyGrid: $('inst-policy-grid'), memCount: $('inst-mem-count'),
          memBox: $('inst-memory-list'), logBox: $('inst-log-list')
        }, detail, { STATES, onToast: showToast });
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
        const res = await request({ op: 'steward_ask', instance_id: selectedInstanceId, message: text });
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

    // ===== 事件绑定 =====
    function setMode(mode) {
      const isSingle = mode === 'single';
      $('view-single').classList.toggle('hidden', !isSingle);
      $('view-instances').classList.toggle('hidden', isSingle);
      $('tab-single').classList.toggle('is-active', isSingle);
      $('tab-instances').classList.toggle('is-active', !isSingle);
      $('tab-single').setAttribute('aria-selected', String(isSingle));
      $('tab-instances').setAttribute('aria-selected', String(!isSingle));
      $('new-run').classList.toggle('hidden', !isSingle);
      $('read-run').classList.toggle('hidden', !isSingle);
      $('cancel-run').classList.toggle('hidden', !isSingle);
      if (!isSingle) void refreshInstances();
    }

    $('tab-single').addEventListener('click', () => setMode('single'));
    $('tab-instances').addEventListener('click', () => setMode('instances'));
    $('card-select').addEventListener('change', chooseCard);
    $('run-select').addEventListener('change', () => {
      stopFallbackTimer();
      current = runs.get($('run-select').value) || null;
      clearResult(current ? '正在读取本地存证保险库记录…' : '准备新建一次运行。');
      controls();
      refreshShelves();
      if (current) void readRun();
      else refreshPreview();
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
        current = { card_id: $('card-select').value, request_id, status: '' };
        runs.set(request_id, current);
        refreshShelves();
        clearResult('已提交运行单，等待引擎返回实时进度…');
        pushActivity('发起新运行', `单号 ${request_id} · 卡带 ${current.card_id}`, 'amber');
        const inputs = Object.fromEntries(fields.map(([inp, ctrl]) => [inp.key, ctrl.value]));
        const run = await request({ op: 'start', card_id: current.card_id, request_id, inputs });
        show(run);
        if (run.status === 'succeeded') pushActivity('运行完成并存证', `单号 ${request_id} 核验通过`, 'green');
        if (run.status === 'running') timer = setTimeout(readRun, 2000);
      } catch (error) {
        clearResult('启动未成功，保留本次单号可供核查。');
        $('run-error').textContent = errorText(error);
        pushActivity('启动拦截或失败', errorText(error), 'rose');
      } finally {
        locked = false;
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

    $('right-rail-tabs').addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-rtab]');
      if (!btn) return;
      const tab = btn.dataset.rtab;
      for (const b of $('right-rail-tabs').querySelectorAll('button')) {
        const on = b === btn;
        b.classList.toggle('active', on);
        b.setAttribute('aria-selected', String(on));
      }
      $('rail-activity-pane').classList.toggle('hidden', tab !== 'activity');
      $('rail-helper-pane').classList.toggle('hidden', tab !== 'helper');
    });

    $('helper-chips').addEventListener('click', (ev) => {
      const btn = ev.target.closest('button[data-q]');
      if (!btn) return;
      const q = btn.dataset.q;
      helperMsgs.push({ from: 'user', text: q });
      const card = cards.find((c) => c.id === $('card-select').value);
      let ans = '确认开放参数后点击「开始运行」，所有产物会自动写入本机存证库。';
      if (q.includes('哪些选项')) {
        ans = card?.inputs?.length
          ? `当前卡带「${card.title}」开放了 ${card.inputs.length} 个选项：${card.inputs.map((i) => i.label).join('、')}。`
          : '当前卡带为免配置一键直出模式。';
      } else if (q.includes('长期实例')) {
        ans = '「长期实例」支持为同一张卡带建多个独立实例，带定时唤醒、热更新、独立记忆与 R4d 实例管家。';
      }
      helperMsgs.push({ from: 'bot', text: ans });
      singlePort.renderHelperChat($('helper-chat'), helperMsgs);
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

    // 长期实例表单事件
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
        showToast('参数热更新已保存');
      } catch (err) { $('inst-action-error').textContent = errorText(err); }
    });
    $('inst-wake-btn').addEventListener('click', async () => {
      if (!selectedInstanceId) return;
      $('inst-wake-btn').disabled = true;
      try { await request({ op: 'instance_wake', instance_id: selectedInstanceId, reason: 'manual_wake' }); await refreshInstances(); }
      catch (err) { $('inst-action-error').textContent = errorText(err); }
      finally { $('inst-wake-btn').disabled = false; }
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

    if (global.__TAURI__?.event?.listen) {
      global.__TAURI__.event.listen('relay:event', (event) => {
        const ev = event.payload;
        if (!ev) return;
        if (ev.kind === 'instance_updated') {
          if (!$('view-instances').classList.contains('hidden')) void refreshInstances();
          return;
        }
        if (!current || ev.request_id !== current.request_id) return;
        if (ev.kind === 'step' && ev.step_id) {
          const steps = Array.isArray(current.steps) ? [...current.steps] : [];
          const found = steps.find((s) => s.id === ev.step_id);
          if (found) found.status = ev.status;
          else steps.push({ id: ev.step_id, status: ev.status });
          current.steps = steps;
          singlePort.renderSteps($('step-strip'), steps, STEP_STATES);
          pushActivity(`步骤推进 · ${ev.step_id}`, `状态：${STEP_STATES[ev.status] || ev.status}`, ev.status === 'succeeded' ? 'green' : '');
        } else if (ev.kind === 'settled') {
          void readRun();
        }
      });
    }

    global.addEventListener('pagehide', stopFallbackTimer);
    singlePort.renderHelperChat($('helper-chat'), helperMsgs);

    (async () => {
      try {
        const catalog = await request({ op: 'catalog' });
        if (!['author', 'runtime'].includes(catalog.role)) throw { code: 'operation.denied' };
        if (catalog.role === 'author') {
          const back = document.createElement('a');
          back.textContent = '← 返回设计台';
          back.className = 'button';
          back.href = `author.html${PREVIEW ? '?preview=1' : ''}`;
          back.dataset.testid = 'back-author';
          $('role-navigation').append(back);
        }
        cards = catalog.cards || [];
        for (const run of catalog.runs || []) runs.set(run.request_id, run);
        const makeOpts = () => cards.map((card) => {
          const opt = document.createElement('option');
          opt.textContent = card.title;
          opt.value = card.id;
          return opt;
        });
        $('card-select').replaceChildren(...makeOpts());
        $('inst-card-select').replaceChildren(...makeOpts());
        let stored;
        try { stored = sessionStorage.getItem('relay.card'); } catch {}
        const requested = new URLSearchParams(location.search).get('card') || stored;
        if (cards.some((c) => c.id === requested)) $('card-select').value = requested;
        loaded = cards.length > 0;
        if (loaded) {
          pushActivity('运行台环境就绪', `已加载 ${cards.length} 张授权卡带，历史存证 ${(catalog.runs || []).length} 条。`, 'green');
          chooseCard();
          instCreateFields = singlePort.buildInputControls(cards[0], $('inst-create-inputs'), 'inst-create-input');
        } else {
          $('card-title').textContent = '暂无可用卡带';
          singlePort.renderActivityFeed($('rail-activity-pane'), activities);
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
