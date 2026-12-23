/* R5 客户运行台 · 只读原料与素材仓模块（通用原料渲染引擎 / 房间内嵌仓 / 弹窗预览 / 工作台 iframe） */
(function (global) {
  'use strict';

  function attachMaterials(ctx) {
    const {
      s,
      f,
      global: g,
      $,
      el,
      singlePort,
      authQuery,
      request,
      errorText,
      fmtBytes,
      renderMaterialMarkdownHtml,
      renderMaterialJsonCards
    } = ctx;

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
        if (st.workbenchUrl && s.headlessEnabled) {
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
      const filtered = q ? files.filter((file) => `${file.title} ${file.rel_path} ${file.note || ''}`.toLowerCase().includes(q)) : files;
      if (!filtered.length) {
        fList.append(el('div', '暂无可读文件', 'rm-empty'));
      } else {
        filtered.forEach((file) => {
          const isAct = file.rel_path === st.activeRelPath;
          const btn = el('button', '', `rm-file-item${isAct ? ' active' : ''}`);
          btn.type = 'button';
          btn.append(el('strong', file.title || file.name), el('span', file.rel_path));
          btn.addEventListener('click', () => handlers.onSelectFile(file.rel_path));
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
      if (af?.content) vhR.append(singlePort.makeCopyButton(af.content, '复制', f.showToast));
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
      const vaults = s.roomVaultSummaries.length ? s.roomVaultSummaries : (card?.attached_vaults || []);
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

      const activeId = s.roomMatState?.pillId || pills[0].id;
      for (const p of pills) {
        const isAct = p.id === activeId;
        const btn = el('button', '', `room-vault-pill${isAct ? ' active' : ''}`);
        btn.type = 'button';
        const iconName = p.kind === 'datastore' ? 'database' : (p.kind === 'media_vault' ? 'layers' : 'book-open');
        if (g.CFIcons?.el) btn.append(g.CFIcons.el(iconName, { size: 13 }));
        btn.append(el('span', p.title));
        if (typeof p.item_count === 'number' && (p.item_count > 0 || p.kind !== 'workbench')) {
          btn.append(el('span', String(p.item_count), 'utab-cnt'));
        }
        btn.addEventListener('click', () => void openRoomMaterialPill(card, p));
        box.append(btn);
      }

      if (!s.roomMatState || s.roomMatState.cardId !== card.id || !pills.some((p) => p.id === s.roomMatState.pillId)) {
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
          f.showToast(res?.error || '挑片标记更新失败');
          return;
        }
        if (s.roomMatState && s.roomMatState.vaultId === vaultId) {
          s.roomMatState.datastore = res.datastore;
          renderRoomMaterialStage(card);
        }
        void f.refreshSupplyChain().then(() => {
          if (s.currentInstDetail?.instance) f.renderRoomTelemetryStrip(s.currentInstDetail.instance, s.currentInstDetail.memory);
        });
        const msgMap = {
          pinned: '📌 已标记为下期必讲置顶（排片时优先第 1 顺位入选）',
          ignored: '🚫 已从待播候选池剔除',
          normal: '↺ 已恢复为普通待播候选'
        };
        f.showToast(msgMap[nextFlag] || '挑片标记已更新');
      } catch (err) {
        f.showToast(errorText(err));
      }
    }

    function renderRoomMaterialStage(card) {
      const stage = $('room-materials-stage');
      if (!stage || !s.roomMatState) return;
      const fileInp = (card?.inputs || []).find((inp) => singlePort.isPreviewableInput?.(card, inp, inp.default));
      renderMaterialExplorerInto(stage, s.roomMatState, {
        rerender: () => renderRoomMaterialStage(card),
        onSelectFile: (relPath) => void selectRoomMaterialFile(card, relPath),
        onCurateItem: s.roomMatState.vaultId
          ? (itemId, nextFlag) => void curateRoomVaultItem(card, s.roomMatState.vaultId, itemId, nextFlag)
          : null,
        pickLabel: fileInp ? `✓ 选用此文件填入「${fileInp.label.slice(0, 10)}」` : null,
        onPickFile: fileInp ? (af) => {
          const targetPair = s.instHotFields.find(([inp]) => inp.key === fileInp.key);
          if (targetPair && targetPair[1]) {
            targetPair[1].value = af.name;
            targetPair[1].dispatchEvent(new Event('input'));
          }
          f.setRoomTab('config');
          f.showToast(`已将「${af.name}」填入下轮参数，点「保存热更新」即可生效`);
        } : null
      });
    }

    async function selectRoomMaterialFile(card, relPath) {
      if (!s.roomMatState) return;
      s.roomMatState.activeRelPath = relPath;
      s.roomMatState.fileLoading = true;
      renderRoomMaterialStage(card);
      try {
        const res = await request({
          op: 'runtime_vault_read',
          card_id: card.id,
          vault_id: s.roomMatState.vaultId || null,
          rel_path: relPath
        });
        if (!s.roomMatState || s.roomMatState.activeRelPath !== relPath) return;
        s.roomMatState.fileLoading = false;
        if (res?.ok) s.roomMatState.activeFile = res;
        else s.roomMatState.error = res?.error || '读取文件失败';
        renderRoomMaterialStage(card);
      } catch (err) {
        if (s.roomMatState) {
          s.roomMatState.fileLoading = false;
          s.roomMatState.error = errorText(err);
          renderRoomMaterialStage(card);
        }
      }
    }

    async function openRoomMaterialPill(card, pill) {
      if (!card || !pill) return;
      const flow = f.getCardFlow(card.id);
      const wbMatch = (flow?.attached_vaults || []).find((v) => v.id === pill.id && v.workbench_url);
      s.roomMatState = {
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
          const curVal = String(s.currentInstDetail?.instance?.active_inputs?.[pill.inputKey] || '').trim();
          const res = await request({ op: 'runtime_input_preview', card_id: card.id, input_key: pill.inputKey, value: curVal });
          s.roomMatState.loading = false;
          if (!res?.ok) {
            s.roomMatState.error = res?.error || '读取原料清单失败';
          } else {
            s.roomMatState.mode = 'docs_vault';
            s.roomMatState.files = res.available_files || [];
            s.roomMatState.datastoreHint = res.datastore_hint || null;
            if (res.matched_file?.rel_path) {
              s.roomMatState.activeFile = res.matched_file;
              s.roomMatState.activeRelPath = res.matched_file.rel_path;
            } else if (s.roomMatState.files.length) {
              void selectRoomMaterialFile(card, s.roomMatState.files[0].rel_path);
              return;
            }
          }
          renderRoomMaterialStage(card);
          return;
        }

        const res = await request({ op: 'runtime_vault_list', card_id: card.id, vault_id: pill.id });
        s.roomMatState.loading = false;
        if (!res?.ok) {
          s.roomMatState.error = res?.error || '读取仓库失败';
          renderRoomMaterialStage(card);
          return;
        }
        s.roomMatState.mode = res.kind || pill.kind || 'docs_vault';
        if (res.kind === 'datastore') {
          s.roomMatState.datastore = res.datastore;
        } else if (res.kind === 'media_vault') {
          s.roomMatState.items = res.items || [];
        } else {
          s.roomMatState.files = res.files || [];
          s.roomMatState.activeFile = res.active_file || null;
          s.roomMatState.activeRelPath = res.active_file?.rel_path || null;
        }
        renderRoomMaterialStage(card);
      } catch (err) {
        s.roomMatState.loading = false;
        s.roomMatState.error = errorText(err);
        renderRoomMaterialStage(card);
      }
    }

    async function refreshCurrentRoomVaults(card) {
      if (!card) { s.roomVaultSummaries = []; return; }
      try {
        const res = await request({ op: 'runtime_vault_list', card_id: card.id });
        s.roomVaultSummaries = (res?.ok && Array.isArray(res.vaults)) ? res.vaults : (card.attached_vaults || []);
      } catch {
        s.roomVaultSummaries = card.attached_vaults || [];
      }
      renderRoomVaultPills(card);
    }

    // ==================== 弹窗 6：参数旁一键快速预览/选用文件 ====================
    function closeMaterialModal() {
      $('runtime-material-modal')?.classList.add('hidden');
      s.activeMaterialState = null;
    }

    function renderMaterialModal() {
      const st = s.activeMaterialState;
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
          f.showToast(`已填入参数：${af.name}`);
          closeMaterialModal();
        } : null
      });
    }

    async function selectModalMaterialFile(relPath) {
      if (!s.activeMaterialState) return;
      s.activeMaterialState.activeRelPath = relPath;
      s.activeMaterialState.fileLoading = true;
      renderMaterialModal();
      try {
        const res = await request({
          op: 'runtime_vault_read',
          card_id: s.activeMaterialState.cardId,
          vault_id: s.activeMaterialState.vaultId || null,
          rel_path: relPath
        });
        if (!s.activeMaterialState || s.activeMaterialState.activeRelPath !== relPath) return;
        s.activeMaterialState.fileLoading = false;
        if (res?.ok) s.activeMaterialState.activeFile = res;
        else s.activeMaterialState.error = res?.error || '读取文件失败';
        renderMaterialModal();
      } catch (err) {
        if (s.activeMaterialState) {
          s.activeMaterialState.fileLoading = false;
          s.activeMaterialState.error = errorText(err);
          renderMaterialModal();
        }
      }
    }

    async function handlePreviewInputField({ card, input, control }) {
      if (!card || !input) return;
      const curVal = String(control?.value ?? '').trim();
      const isSelect = control && control.tagName === 'SELECT';
      s.activeMaterialState = {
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
        s.activeMaterialState.loading = false;
        if (!res?.ok) {
          s.activeMaterialState.error = res?.error || '无法读取该参数关联文件';
          renderMaterialModal();
          return;
        }
        s.activeMaterialState.files = res.available_files || [];
        s.activeMaterialState.datastoreHint = res.datastore_hint || null;
        if (res.matched_file?.rel_path) {
          s.activeMaterialState.activeFile = res.matched_file;
          s.activeMaterialState.activeRelPath = res.matched_file.rel_path;
        } else if (s.activeMaterialState.files.length && curVal.toLowerCase() !== 'auto') {
          void selectModalMaterialFile(s.activeMaterialState.files[0].rel_path);
          return;
        }
        renderMaterialModal();
      } catch (err) {
        s.activeMaterialState.loading = false;
        s.activeMaterialState.error = errorText(err);
        renderMaterialModal();
      }
    }

    function openVaultWorkbench(vault) {
      if (!vault || !vault.workbench_url) return;
      s.activeVaultSpec = vault;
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
      s.activeVaultSpec = null;
    }

    Object.assign(f, {
      renderMaterialExplorerInto,
      renderRoomVaultPills,
      curateRoomVaultItem,
      renderRoomMaterialStage,
      selectRoomMaterialFile,
      openRoomMaterialPill,
      refreshCurrentRoomVaults,
      closeMaterialModal,
      renderMaterialModal,
      selectModalMaterialFile,
      handlePreviewInputField,
      openVaultWorkbench,
      closeVaultWorkbench
    });
  }

  if (typeof module !== 'undefined' && module.exports) module.exports = attachMaterials;
  global.CFRuntimeUiParts = global.CFRuntimeUiParts || {};
  global.CFRuntimeUiParts.attachMaterials = attachMaterials;
})(typeof window !== 'undefined' ? window : globalThis);
