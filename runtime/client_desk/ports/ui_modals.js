/* R5 客户运行台 · 弹窗、环境体检、建房配置与无头扩展模块 */
(function (global) {
  'use strict';

  function attachModals(ctx) {
    const {
      s,
      f,
      $,
      el,
      singlePort,
      instancesPort,
      ORIGIN_LABELS,
      authQuery,
      apiJson,
      request,
      errorText,
      fmtBytes,
      fmtDuration,
      basenameOf
    } = ctx;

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
      const cfg = s.stewardEngineMeta.config;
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
        s.stewardEngineMeta = res || s.stewardEngineMeta;
        syncEngineBadges();
      } catch {}
    }

    function applySeModeUI() {
      const isAgent = s.seDraftMode === 'agent_driver';
      $('se-api-panel')?.classList.toggle('hidden', isAgent);
      $('se-agent-panel')?.classList.toggle('hidden', !isAgent);
      document.querySelectorAll('#se-mode-picker [data-se-mode]').forEach((b) => {
        b.classList.toggle('active', b.dataset.seMode === s.seDraftMode);
      });
      $('se-custom-driver-box')?.classList.toggle('hidden', !isAgent || s.seDraftDriverId !== 'custom');
    }

    function populateProviderPresetFields(providerId, overwriteUrlAndModel = false) {
      const preset = (s.stewardEngineMeta.provider_presets || []).find((p) => p.id === providerId);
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
      const cfg = s.stewardEngineMeta.config || {};
      s.seDraftMode = cfg.mode || 'api_direct';
      s.seDraftDriverId = cfg.agent_driver_id || 'antigravity';
      const pSel = $('se-provider');
      if (pSel) {
        pSel.replaceChildren(...(s.stewardEngineMeta.provider_presets || []).map((p) => {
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
        instancesPort.renderEngineDriverList($('se-driver-list'), s.stewardEngineMeta.agent_drivers || [], s.seDraftDriverId, (id) => {
          s.seDraftDriverId = id;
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
        mode: s.seDraftMode,
        provider: $('se-provider')?.value || 'deepseek',
        protocol: $('se-protocol')?.value || 'openai_chat',
        base_url: ($('se-base-url')?.value || '').trim(),
        model: ($('se-model')?.value || '').trim(),
        api_key: ($('se-api-key')?.value || '').trim(),
        search_api_key: ($('se-search-key')?.value || '').trim(),
        agent_driver_id: s.seDraftDriverId,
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
        if (res?.config) s.stewardEngineMeta.config = res.config;
        syncEngineBadges();
        f.showToast('管家引擎设置已保存');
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
        if (res?.config) s.stewardEngineMeta.config = res.config;
        syncEngineBadges();
        f.showToast(val === 'confirm_all' ? '已切换：所有变更一律先出确认卡片' : '已切换：高风险操作先出确认卡片');
      } catch (err) {
        f.showToast(errorText(err));
      }
    }

    // ==================== 跨实例供应链余粮 & 零命令行环境体检面板 ====================
    async function refreshSupplyChain() {
      try {
        const res = await request({ op: 'runtime_supply_chain' });
        if (res?.ok) s.supplyChainCache = res;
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
                s.envHealthState = res;
                syncEnvHealthTopbarButtons(res);
                renderEnvHealthModalBody(res);
                void refreshStewardEngine();
                f.showToast(`已清空 ${k.label}`);
              }
            } catch (err) { f.showToast(errorText(err)); }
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
          s.envHealthState = res;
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
      if (s.envHealthState) renderEnvHealthModalBody(s.envHealthState);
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
        s.envHealthState = res;
        syncEnvHealthTopbarButtons(res);
        renderEnvHealthModalBody(res);
        await refreshStewardEngine();
        f.showToast('密钥已写入本机环境并立即生效');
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
      for (const inst of s.instancesCache) {
        if (excludeInstanceId && inst.id === excludeInstanceId) continue;
        const cTitle = f.getCardById(inst.card_id)?.title?.split('·')[0]?.trim() || inst.card_id;
        const o = el('option', `${inst.name}（${cTitle}）`);
        o.value = inst.id;
        opts.push(o);
      }
      sel.replaceChildren(...opts);
      sel.value = opts.some((o) => o.value === (selectedId || '')) ? (selectedId || '') : '';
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
      const preset = (card.presets || []).find((p) => p.id === s.instCreatePresetId);
      const vals = initialVals || preset?.inputs || {};
      s.instCreateFields = singlePort.buildInputControls(card, $('inst-create-inputs'), 'inst-create-input', vals, null, false, { onPreviewInput: f.handlePreviewInputField });
      singlePort.renderPresetBar($('inst-create-presets'), {
        card,
        activePresetId: s.instCreatePresetId,
        onPickPreset(p) {
          s.instCreatePresetId = p.id;
          if ($('inst-name') && !$('inst-name').value.trim()) {
            const cleanName = p.stop_after
              ? `${card.title.split('·')[0].trim()} · 完整生产房`
              : `${card.title.split('·')[0].trim()} · ${p.name}`;
            $('inst-name').value = cleanName;
          }
          if (p.stop_after) {
            f.showToast('提示：运行台会执行完整卡带流程（该预设的“止步验稿”仅在设计台单步试跑生效）');
          }
          renderCreateCardInputs(card, p.inputs || {});
        }
      });
    }

    function openCreateInstModal(preselectCardId = null) {
      $('inst-create-error').textContent = '';
      if (preselectCardId && s.cards.some((c) => c.id === preselectCardId) && $('inst-card-select')) {
        $('inst-card-select').value = preselectCardId;
      }
      const card = f.getCardById($('inst-card-select')?.value) || s.cards[0];
      if (card) {
        s.instCreatePresetId = card.default_preset_id || null;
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
      s.activeExtSpec = extSpec;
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
        { label: '全部记录', count: bf.all, active: !s.extFilter.flag && !s.extFilter.used, onClick: () => { s.extFilter.flag = ''; s.extFilter.used = ''; } },
        { label: '已置顶精选', count: bf.pinned, active: s.extFilter.flag === 'pinned', onClick: () => { s.extFilter.flag = 'pinned'; s.extFilter.used = ''; } },
        { label: '待消费记录', count: bf.unused, active: s.extFilter.used === 'unused', onClick: () => { s.extFilter.flag = ''; s.extFilter.used = 'unused'; } },
        { label: '已引用归档', count: bf.used, active: s.extFilter.used === 'used', onClick: () => { s.extFilter.flag = ''; s.extFilter.used = 'used'; } },
        { label: '已忽略', count: bf.ignored, active: s.extFilter.flag === 'ignored', onClick: () => { s.extFilter.flag = 'ignored'; s.extFilter.used = ''; } }
      ]));
      const srcNodes = [
        { label: '全部采集信源', count: bf.all, active: !s.extFilter.source, onClick: () => { s.extFilter.source = ''; } },
        ...(facets.by_source || []).map((src) => ({
          label: src.key, count: src.count, active: s.extFilter.source === src.key, onClick: () => { s.extFilter.source = src.key; }
        }))
      ];
      box.append(makeGroup('采集信源', true, srcNodes));
    }

    async function refreshDatastoreExtension() {
      const spec = s.activeExtSpec;
      if (!s.headlessEnabled || !spec) return;
      const listEl = $('news-list');
      const statsEl = $('news-stats-bar');
      try {
        s.extFilter.q = ($('news-search-input')?.value || '').trim();
        s.extFilter.sort = $('news-sort-select')?.value || 'heat';
        const params = new URLSearchParams();
        if (s.extFilter.q) params.set('q', s.extFilter.q);
        if (s.extFilter.source) params.set('source', s.extFilter.source);
        if (s.extFilter.flag) params.set('flag', s.extFilter.flag);
        if (s.extFilter.used) params.set('used', s.extFilter.used);
        params.set('sort', s.extFilter.sort);
        params.set('limit', '80');
        const data = await apiJson(`${spec.query_endpoint}?${params.toString()}`);
        s.extRecordCount = Number(data.clusters_total || data.total || 0);
        statsEl.textContent = `命中 ${(data.items || []).length} 条 · 总记录 ${s.extRecordCount} · 置顶 ${data.pinned_count || 0}`;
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
      if (!s.mediaCache || !epListEl) return;
      const all = s.mediaCache.artifacts || s.mediaCache.episodes || [];
      const items = s.mediaCache.items || [];
      const filtered = s.artifactCardFilter ? all.filter((a) => a.card_id === s.artifactCardFilter) : all;
      epListEl.replaceChildren();
      if (filtered.length) {
        if (!s.selectedArtifactId || !filtered.some((e) => e.episode_id === s.selectedArtifactId)) s.selectedArtifactId = filtered[0].episode_id;
        for (const art of filtered) {
          const btn = el('button', '', `episode-card${art.episode_id === s.selectedArtifactId ? ' active' : ''}`);
          btn.type = 'button';
          btn.append(el('div', art.episode_title || art.episode_id, 'ep-card-title'));
          btn.addEventListener('click', () => { s.selectedArtifactId = art.episode_id; renderArtifactsListFromCache(); });
          epListEl.append(btn);
        }
        renderArtifactDetail(filtered.find((e) => e.episode_id === s.selectedArtifactId) || filtered[0]);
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
      if (!s.headlessEnabled) return;
      try {
        const data = await apiJson('/api/media');
        s.mediaCache = data;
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

    // ==================== 燃料与版本槽弹窗（用量 / 预算护栏 / 热重载 / 回滚） ====================
    function fmtTokens(n) {
      const v = Number(n || 0);
      if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(2)}M`;
      if (v >= 1_000) return `${(v / 1_000).toFixed(1)}k`;
      return String(Math.round(v));
    }

    function fmtUsd(n) {
      const v = Number(n || 0);
      if (!Number.isFinite(v) || v <= 0) return '$0.00';
      return v < 0.01 ? `$${v.toFixed(4)}` : `$${v.toFixed(2)}`;
    }

    function setOpsTab(tab) {
      s.opsTab = tab === 'releases' ? 'releases' : 'fuel';
      $('ops-pane-fuel')?.classList.toggle('hidden', s.opsTab !== 'fuel');
      $('ops-pane-releases')?.classList.toggle('hidden', s.opsTab !== 'releases');
      $('ops-save-budget-btn')?.classList.toggle('hidden', s.opsTab !== 'fuel');
      for (const b of document.querySelectorAll('#ops-tabs button[data-ops-tab]')) {
        b.classList.toggle('active', b.dataset.opsTab === s.opsTab);
      }
    }

    function renderOpsFuelModal() {
      const u = s.opsUsage || {};
      const rels = Array.isArray(s.opsReleases) ? s.opsReleases : [];
      const fb = u.fleet_budget || {};
      const pct = Math.max(0, Number(u.fleet_pct_used || 0));
      const lvl = u.fleet_alert_level || 'ok';
      const hasLimit = Number(fb.daily_token_limit || 0) > 0 || Number(fb.daily_cost_limit_usd || 0) > 0;

      if ($('ops-rel-count')) $('ops-rel-count').textContent = String(rels.length);
      const pill = $('ops-summary-pill');
      if (pill) {
        const pendingCnt = rels.filter((r) => !!r.pending_release).length;
        const lvlTxt = lvl === 'critical' ? '触发红线' : (lvl === 'warn' ? '接近黄线' : '预算正常');
        pill.textContent = `${lvlTxt} · ${rels.length} 卡带${pendingCnt ? ` · ${pendingCnt} 待激活` : ''}`;
        pill.className = `mini-badge ${lvl === 'critical' ? 'rose' : (lvl === 'warn' || pendingCnt ? 'amber' : 'green')}`;
      }

      const grid = $('ops-usage-grid');
      if (grid) {
        const windows = [
          ['今日消耗', u.today?.total_tokens ?? u.today_tokens ?? 0, u.today?.est_cost_usd ?? u.today_cost_usd ?? 0, u.today?.rounds ?? 0],
          ['近 24 小时', u.last_24h?.total_tokens ?? u.tokens_24h ?? 0, u.last_24h?.est_cost_usd ?? u.cost_24h_usd ?? 0, u.last_24h?.rounds ?? 0],
          ['近 7 天', u.last_7d?.total_tokens ?? u.tokens_7d ?? 0, u.last_7d?.est_cost_usd ?? u.cost_7d_usd ?? 0, u.last_7d?.rounds ?? 0]
        ];
        grid.replaceChildren(...windows.map(([label, toks, usd, rds]) => {
          const c = el('div', '', 'ops-kpi-card');
          c.append(
            el('span', label),
            el('strong', `${fmtTokens(toks)} tok`),
            el('small', `${fmtUsd(usd)} · ${Number(rds || 0)} 轮`)
          );
          return c;
        }));
      }

      const fill = $('ops-budget-bar-fill');
      if (fill) {
        fill.style.width = `${Math.min(100, hasLimit ? pct : 0).toFixed(1)}%`;
        fill.className = `ops-bar-fill${lvl === 'critical' ? ' is-critical' : (lvl === 'warn' ? ' is-warn' : '')}`;
      }
      if ($('ops-budget-bar-text')) {
        $('ops-budget-bar-text').textContent = hasLimit
          ? `已用 ${pct.toFixed(1)}%（黄线 ${fb.warn_pct ?? 80}%）`
          : '未设上限（仅计量不拦截）';
      }

      if ($('ops-token-limit')) $('ops-token-limit').value = String(fb.daily_token_limit || 0);
      if ($('ops-cost-limit')) $('ops-cost-limit').value = String(fb.daily_cost_limit_usd || 0);
      if ($('ops-warn-pct')) $('ops-warn-pct').value = String(fb.warn_pct ?? 80);
      if ($('ops-pause-on-limit')) $('ops-pause-on-limit').checked = fb.pause_all_on_limit !== false;

      const list = $('ops-releases-list');
      if (list) {
        list.replaceChildren();
        if (!rels.length) {
          list.append(el('div', '当前工作区暂无可展示的卡带版本槽记录。', 'rm-empty'));
        } else {
          const statusMap = {
            healthy: ['稳定', 'green'],
            canary: ['金丝雀验证中', 'amber'],
            rolled_back: ['已回滚', 'rose'],
            legacy: ['未归档', 'muted']
          };
          for (const rel of rels) {
            const card = el('div', '', 'ops-rel-card');
            const info = el('div', '', 'ops-rel-info');
            const top = el('div', '', 'ops-rel-top');
            const [stTxt, stCls] = statusMap[rel.canary_status] || [rel.canary_status || 'legacy', 'muted'];
            top.append(
              el('strong', rel.title || rel.card_id || '卡带'),
              el('span', stTxt, `mini-badge ${stCls}`)
            );
            if (rel.pending_release?.target_rev) {
              top.append(el('span', `待激活 ${rel.pending_release.target_rev}`, 'mini-badge accent'));
            }
            const revLine = `ID: ${rel.card_id || '—'} · 当前: ${rel.current_rev || '未归档'} · 上一版: ${rel.previous_rev || '无'}`;
            info.append(top, el('div', revLine, 'ops-rel-meta'));
            if (rel.rollback_reason) {
              info.append(el('div', `回滚说明：${rel.rollback_reason}`, 'muted small-note'));
            }
            card.append(info);
            if (rel.previous_rev && rel.card_id) {
              const rbBtn = el('button', '回滚上一版', 'btn soft xs');
              rbBtn.type = 'button';
              rbBtn.title = `回滚至 ${rel.previous_rev}`;
              rbBtn.addEventListener('click', () => void rollbackCardRelease(rel.card_id, rel.previous_rev, rbBtn));
              card.append(rbBtn);
            }
            list.append(card);
          }
        }
      }
    }

    async function refreshOpsFuelModal(showStatus = false) {
      if (showStatus && $('ops-status-note')) $('ops-status-note').textContent = '正在刷新燃料与版本槽数据…';
      try {
        const [uRes, rRes] = await Promise.all([
          request({ op: 'usage_overview' }),
          request({ op: 'card_releases_list' })
        ]);
        s.opsUsage = uRes?.usage || uRes || {};
        s.opsReleases = Array.isArray(rRes?.releases) ? rRes.releases : [];
        renderOpsFuelModal();
        if (showStatus && $('ops-status-note')) $('ops-status-note').textContent = '';
      } catch (err) {
        if ($('ops-status-note')) $('ops-status-note').textContent = `加载失败：${errorText(err)}`;
      }
    }

    async function openOpsFuelModal(tab = 'fuel') {
      if ($('ops-status-note')) $('ops-status-note').textContent = '';
      setOpsTab(tab);
      $('ops-fuel-modal')?.classList.remove('hidden');
      renderOpsFuelModal();
      await refreshOpsFuelModal(true);
    }

    async function saveFleetBudget() {
      const btn = $('ops-save-budget-btn');
      if (btn) btn.disabled = true;
      if ($('ops-status-note')) $('ops-status-note').textContent = '';
      try {
        const daily_token_limit = Math.max(0, Math.round(Number($('ops-token-limit')?.value || 0)));
        const daily_cost_limit_usd = Math.max(0, Number($('ops-cost-limit')?.value || 0));
        const warn_pct = Math.min(95, Math.max(10, Math.round(Number($('ops-warn-pct')?.value || 80))));
        const pause_on_limit = Boolean($('ops-pause-on-limit')?.checked);
        const res = await request({
          op: 'budget_update',
          scope: 'fleet',
          daily_token_limit,
          daily_cost_limit_usd,
          warn_pct,
          pause_on_limit
        });
        if (res?.usage) s.opsUsage = res.usage;
        renderOpsFuelModal();
        f.showToast('全局预算护栏已保存');
        if ($('ops-status-note')) $('ops-status-note').textContent = '✓ 全局预算护栏已生效';
      } catch (err) {
        if ($('ops-status-note')) $('ops-status-note').textContent = `保存失败：${errorText(err)}`;
      } finally {
        if (btn) btn.disabled = false;
      }
    }

    async function triggerCardHotReload() {
      const btn = $('ops-hot-reload-btn');
      if (btn) btn.disabled = true;
      if ($('ops-status-note')) $('ops-status-note').textContent = '正在检查并热重载版本槽…';
      try {
        const res = await request({ op: 'card_hot_reload' });
        if (res?.ok === false) {
          if ($('ops-status-note')) $('ops-status-note').textContent = res.error || '热重载失败';
          return;
        }
        const act = Array.isArray(res?.activated) ? res.activated.length : 0;
        const def = Array.isArray(res?.deferred) ? res.deferred.length : 0;
        const msg = act
          ? `已无感激活 ${act} 个新版本${def ? `（${def} 个忙碌排队）` : ''}`
          : (def ? `${def} 个卡带正在执行，新版本将在本轮后自动激活` : `已刷新全部 ${res?.reloaded_cards ?? 0} 张卡带，无待激活新版本`);
        f.showToast(msg);
        if ($('ops-status-note')) $('ops-status-note').textContent = `✓ ${msg}`;
        await refreshOpsFuelModal(false);
        if (s.currentScreen === 'room' && s.selectedInstanceId) void f.loadInstanceRoom(s.selectedInstanceId);
        else if (s.currentScreen === 'dashboard') void f.refreshDashboard();
      } catch (err) {
        if ($('ops-status-note')) $('ops-status-note').textContent = `热重载失败：${errorText(err)}`;
      } finally {
        if (btn) btn.disabled = false;
      }
    }

    async function rollbackCardRelease(cardId, targetRev, btnEl) {
      if (!cardId) return;
      if (btnEl) btnEl.disabled = true;
      if ($('ops-status-note')) $('ops-status-note').textContent = `正在回滚 ${cardId} 至 ${targetRev}…`;
      try {
        const res = await request({
          op: 'card_rollback_release',
          card_id: cardId,
          target_rev: targetRev || null,
          reason: '运行台手动回滚'
        });
        if (res?.ok === false) {
          if ($('ops-status-note')) $('ops-status-note').textContent = res.error || '回滚失败';
          return;
        }
        const msg = `已将 ${cardId} 回滚至 ${res?.current_rev || targetRev}`;
        f.showToast(msg);
        if ($('ops-status-note')) $('ops-status-note').textContent = `✓ ${msg}`;
        await refreshOpsFuelModal(false);
        if (s.currentScreen === 'room' && s.selectedInstanceId) void f.loadInstanceRoom(s.selectedInstanceId);
        else if (s.currentScreen === 'dashboard') void f.refreshDashboard();
      } catch (err) {
        if ($('ops-status-note')) $('ops-status-note').textContent = `回滚失败：${errorText(err)}`;
      } finally {
        if (btnEl) btnEl.disabled = false;
      }
    }

    Object.assign(f, {
      enginePillLabel,
      syncEngineBadges,
      refreshStewardEngine,
      applySeModeUI,
      populateProviderPresetFields,
      openStewardEngineModal,
      collectSePatch,
      saveStewardEngine,
      testStewardEngine,
      updateConfirmPolicyQuick,
      refreshSupplyChain,
      syncEnvHealthTopbarButtons,
      renderEnvHealthModalBody,
      refreshEnvHealth,
      openEnvHealthModal,
      saveEnvHealthKeys,
      populateWakeTargetSelect,
      syncCreateTriggerUI,
      renderCreateCardInputs,
      openCreateInstModal,
      closeCreateInstModal,
      mountExtWidgetInto,
      renderDatastoreTree,
      refreshDatastoreExtension,
      renderArtifactDetail,
      renderArtifactsListFromCache,
      refreshArtifactsVault,
      loadJsonIndexModal,
      setOpsTab,
      renderOpsFuelModal,
      refreshOpsFuelModal,
      openOpsFuelModal,
      saveFleetBudget,
      triggerCardHotReload,
      rollbackCardRelease
    });
  }

  if (typeof module !== 'undefined' && module.exports) module.exports = attachModals;
  global.CFRuntimeUiParts = global.CFRuntimeUiParts || {};
  global.CFRuntimeUiParts.attachModals = attachModals;
})(typeof window !== 'undefined' ? window : globalThis);
