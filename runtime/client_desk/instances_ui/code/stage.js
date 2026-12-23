/* R5b 长期实例守护台 · 产物舞台与首页卡片墙渲染 */
(function (global) {
  'use strict';

  function attachStage(base) {
    if (!base || base.renderRoundArtifactStage) return base;
    const {
      element,
      formatTime,
      formatDurationMs,
      fmtBytes,
      isLikelyPath,
      basenameOf,
      makeCopyButton,
      formatTriggerShort,
      formatRemainingCountdown,
      extractRoundHeadline,
      extractRoundSubMeta,
      parseSrtPreview,
      renderSimpleMarkdown
    } = base._helpers || base;

    /**
     * 渲染实例房间的「左侧轮次列表」+「日志」+「策略边界」。
     */
    function renderPolicyAndMemory(els, detail, opts = {}) {
      const { policyGrid, memCount, memBox, logBox, logCount } = els;
      const {
        STATES = {},
        memFilter = 'all',
        memQuery = '',
        logFilter = 'all',
        showAllLogs = false,
        selectedRoundId = null,
        onSelectRound = null
      } = opts;

      if (policyGrid) {
        policyGrid.replaceChildren();
        const div = detail.policy?.division_summary;
        if (div) {
          const c1 = element('div', '', 'policy-cell');
          c1.append(element('strong', '默认配置层'), element('div', `漏跑阈值 ${div.default_config.missed_ask_threshold} 轮 · 自动重试 ${div.default_config.max_auto_retries} 次`));
          const c2 = element('div', '', 'policy-cell');
          c2.append(element('strong', '本机授权层'), element('div', div.resource_authority.execution_authorized ? '已授权执行' : '只读模式'));
          const c3 = element('div', '', 'policy-cell');
          c3.append(element('strong', '开放字段层'), element('div', (div.business_requirement.open_inputs || []).join('、') || '无'));
          policyGrid.append(c1, c2, c3);
        }
      }

      const rawRounds = detail.memory?.rounds || [];
      const allRounds = rawRounds.map((r, idx) => ({ ...r, _seq: idx + 1 })).reverse();
      if (memCount) memCount.textContent = String(allRounds.length);

      if (memBox) {
        memBox.replaceChildren();
        const q = (memQuery || '').trim().toLowerCase();
        const filtered = allRounds.filter((r) => {
          if (memFilter === 'succeeded' && r.status !== 'succeeded') return false;
          if (memFilter === 'failed' && r.status === 'succeeded') return false;
          if (q) {
            const blob = `${r.round_id || ''} ${JSON.stringify(r.outputs_summary || '')} ${r.error_code || ''} ${r.note || ''}`.toLowerCase();
            if (!blob.includes(q)) return false;
          }
          return true;
        });

        if (!filtered.length) {
          memBox.append(element('div', allRounds.length ? '无匹配轮次' : '暂无产出记录', 'rm-empty'));
        } else {
          for (const r of filtered) {
            const isSel = r.round_id === selectedRoundId;
            const btn = element('button', '', `rr-item${isSel ? ' is-selected' : ''}`);
            btn.type = 'button';
            btn.dataset.roundId = r.round_id;

            const top = element('div', '', 'rr-item-top');
            const numWrap = element('span', '', 'rr-item-num');
            const dotCls = r.status === 'succeeded' ? 'green' : r.status === 'failed' ? 'rose' : 'amber';
            numWrap.append(element('span', '', `dot ${dotCls}`), document.createTextNode(`#${r._seq}`));
            const durTxt = formatDurationMs(r.duration_ms);
            top.append(numWrap, element('span', durTxt || (STATES[r.status] || r.status), 'rr-item-dur'));

            const headline = (r.outputs_summary && r.outputs_summary.length)
              ? extractRoundHeadline(r.outputs_summary, r.round_id)
              : (r.error_code === 'run.timeout' ? '执行超时' : (STATES[r.status] || r.status));
            const sub = `${formatTime(r.timestamp_epoch)}${r.status !== 'succeeded' ? ` · ${STATES[r.status] || r.status}` : ''}`;

            btn.append(top, element('div', headline, 'rr-item-title'), element('div', sub, 'rr-item-sub'));
            btn.addEventListener('click', () => onSelectRound?.(r));
            memBox.append(btn);
          }
        }
      }

      const allLogs = [...(detail.logs || [])].reverse();
      if (logCount) logCount.textContent = String(allLogs.length);
      if (logBox) {
        logBox.replaceChildren();
        const filteredLogs = allLogs.filter((l) => {
          const k = String(l.kind || '').toLowerCase();
          const m = String(l.message || '').toLowerCase();
          if (logFilter === 'error') return /fail|err|warn|denied|miss|unknown|watchdog|异常|失败|预警/.test(`${k} ${m}`);
          if (logFilter === 'round') return /round|wake|trigger|run|轮/.test(`${k} ${m}`);
          return true;
        });
        const shownLogs = showAllLogs ? filteredLogs : filteredLogs.slice(0, 30);
        if (!shownLogs.length) {
          logBox.append(element('div', '暂无日志', 'rm-empty'));
        } else {
          for (const l of shownLogs) {
            const isErr = /fail|err|denied|unknown|失败|异常/i.test(`${l.kind} ${l.message}`);
            const row = element('div', '', `log-row${isErr ? ' is-err' : ''}`);
            row.append(
              element('span', formatTime(l.timestamp_epoch), 'log-time'),
              element('span', l.kind, 'log-kind'),
              element('span', l.message)
            );
            logBox.append(row);
          }
          if (!showAllLogs && filteredLogs.length > 30) {
            logBox.append(element('div', `仅展示最近 30 条（共 ${filteredLogs.length} 条）`, 'rm-empty'));
          }
        }
      }
    }

    /**
     * 核心舞台：按内容类型直接呈献视频播放器 / 封面与分镜图集 / 音频 / 可读字幕与文稿 / 关键指标，绝不冷冰冰扔绝对路径。
     */
    function renderRoundArtifactStage(stage, round, resolvedItems, opts = {}) {
      if (!stage) return;
      stage.replaceChildren();

      const {
        STATES = {},
        card = null,
        loadingMedia = false,
        onWakeNow = null,
        onRevealToken = null,
        onOpenLightbox = null,
        onAskSteward = null,
        onToast = null,
        extraActions = []
      } = opts;

      if (!round) {
        const empty = element('div', '', 'stage-empty');
        const ico = element('div', '', 'stage-empty-ico');
        if (global.CFIcons?.el) ico.append(global.CFIcons.el('film', { size: 22 }));
        empty.append(ico, element('strong', '还没有产出作品'), element('p', '点击右上角「跑一轮」立即生产，成品视频、画面与文稿会直接呈现在这里。'));
        if (onWakeNow) {
          const b = element('button', '', 'btn primary sm');
          b.type = 'button';
          if (global.CFIcons?.el) b.append(global.CFIcons.el('play', { size: 12 }));
          b.append(element('span', '立刻跑第一轮'));
          b.addEventListener('click', onWakeNow);
          empty.append(b);
        }
        stage.append(empty);
        return;
      }

      const rawOutputs = Array.isArray(round.outputs_summary) ? round.outputs_summary : [];
      const items = Array.isArray(resolvedItems) && resolvedItems.length
        ? resolvedItems
        : rawOutputs.map((o) => ({ label: o.label, raw_value: o.value, kind: 'scalar' }));

      const videos = items.filter((i) => i.kind === 'video' && i.url);
      const images = items.filter((i) => i.kind === 'image' && i.url);
      const audios = items.filter((i) => i.kind === 'audio' && i.url);
      const docs = items.filter((i) => ['subtitle', 'markdown', 'text', 'json'].includes(i.kind));
      const scalars = items.filter((i) => i.kind === 'scalar');

      // 1. 顶部：主标题 + 关键参数指标 + 一键动作
      const head = element('div', '', 'as-header');
      const titleCol = element('div', '', 'as-title-col');
      const titleRow = element('div', '', 'as-title-row');

      const titleItem = scalars.find((s) => /标题|剧集|名称|主题|title|headline|episode/i.test(String(s.label || '')));
      const mainTitle = titleItem
        ? String(titleItem.raw_value ?? '')
        : (rawOutputs.length ? extractRoundHeadline(rawOutputs, round.round_id) : (round.error_code === 'run.timeout' ? '本轮执行超时' : (STATES[round.status] || round.status)));

      const stCls = round.status === 'succeeded' ? 'green' : round.status === 'failed' ? 'rose' : 'amber';
      titleRow.append(
        element('h2', mainTitle),
        element('span', STATES[round.status] || round.status, `mini-badge ${stCls}`)
      );
      const durTxt = formatDurationMs(round.duration_ms);
      if (durTxt) titleRow.append(element('span', durTxt, 'mini-badge muted'));
      if (round.timestamp_epoch) titleRow.append(element('span', formatTime(round.timestamp_epoch), 'mini-badge muted'));
      titleCol.append(titleRow);

      // 将精炼标量信息收成一行清晰紧凑规格行（绝不零散断行）
      const metaScalars = scalars.filter((s) => s !== titleItem && !isLikelyPath(s.raw_value) && String(s.raw_value ?? '').trim().length > 0 && String(s.raw_value ?? '').trim().length <= 64);
      if (metaScalars.length) {
        const specs = element('div', '', 'as-specs-line');
        metaScalars.forEach((s, i) => {
          if (i > 0) specs.append(element('span', '·', 'as-spec-sep'));
          let v = String(s.raw_value);
          if (/时长|duration/i.test(s.label || '') && !Number.isNaN(Number(v))) v = `${Number(v).toFixed(1)}s`;
          const item = element('span');
          item.append(element('span', `${s.label} `, 'as-spec-k'), document.createTextNode(v));
          specs.append(item);
        });
        titleCol.append(specs);
      }

      const actCol = element('div', '', 'as-actions');
      const primaryFile = videos[0] || images[0] || audios[0] || docs.find((d) => d.token);
      if (primaryFile?.token && onRevealToken) {
        const revBtn = element('button', '', 'btn soft sm');
        revBtn.type = 'button';
        if (global.CFIcons?.el) revBtn.append(global.CFIcons.el('folder-open', { size: 13 }));
        revBtn.append(element('span', '打开所在目录'));
        revBtn.addEventListener('click', () => onRevealToken(primaryFile.token));
        actCol.append(revBtn);
      }
      if (round.status !== 'succeeded' && onAskSteward) {
        const diagBtn = element('button', '', 'btn primary sm');
        diagBtn.type = 'button';
        if (global.CFIcons?.el) diagBtn.append(global.CFIcons.el('sparkles', { size: 13 }));
        diagBtn.append(element('span', '让管家诊断'));
        diagBtn.addEventListener('click', () => onAskSteward(`请帮我分析轮次 ${round.round_id}（状态：${round.status}${round.error_code ? `，错误码：${round.error_code}` : ''}）为什么没有成功，以及怎么处理？`));
        actCol.append(diagBtn);
      }
      if (Array.isArray(extraActions) && extraActions.length) actCol.append(...extraActions);
      head.append(titleCol, actCol);
      stage.append(head);

      // 2. 失败 / 未知诊断面板
      if (round.status !== 'succeeded') {
        const errBox = element('div', '', 'as-error-panel');
        const eh = element('div', '', 'as-error-head');
        const errTitle = element('strong');
        if (global.CFIcons?.el) errTitle.append(global.CFIcons.el('alert-circle', { size: 15 }));
        const codeDesc = round.error_code === 'run.timeout'
          ? '本轮超过超时上限被中止（run.timeout）'
          : (round.error_code ? `执行中止（${round.error_code}）` : (round.status === 'unknown' ? '本轮状态未知（大概率因超时或外部中断）' : '本轮执行失败'));
        errTitle.append(document.createTextNode(codeDesc));
        eh.append(errTitle);
        errBox.append(eh);
        if (round.error_message || round.note) {
          errBox.append(element('div', round.error_message || round.note, 'as-error-msg'));
        }
        if (Array.isArray(round.steps) && round.steps.length) {
          const row = element('div', '', 'stepper');
          const stLbl = { succeeded: '✓', failed: '✕', unknown: '?', running: '…', not_started: '○' };
          for (const s of round.steps) {
            const p = element('span', `${stLbl[s.status] || '·'} ${s.id}`, 'step-pill');
            p.dataset.stepState = s.status || 'not_started';
            row.append(p);
          }
          errBox.append(row);
        }
        stage.append(errBox);
      }

      // 3. 核心内容展示区（视频 + 图集 + 音频 + 字幕/文稿；若无视频但有主图 + 文稿，自动双栏并排呈献）
      const hasRichMedia = videos.length > 0 || images.length > 0 || audios.length > 0 || docs.length > 0;
      if (loadingMedia && !hasRichMedia && rawOutputs.some((o) => isLikelyPath(o.value))) {
        stage.append(element('div', '正在加载本轮产出素材…', 'rm-empty'));
      } else if (hasRichMedia) {
        const isHeroImageMode = !videos.length && images.length === 1 && (docs.length > 0 || audios.length > 0);
        const isPortrait = scalars.some((s) => /9:16|1080x1920|竖屏/i.test(String(s.raw_value ?? '')));
        const hasSide = isHeroImageMode ? (audios.length > 0 || docs.length > 0) : (images.length > 0 || audios.length > 0 || docs.length > 0);
        const showcaseCls = isHeroImageMode
          ? 'media-showcase is-hero-card'
          : (!videos.length || !hasSide
            ? 'media-showcase is-single-col'
            : (isPortrait ? 'media-showcase' : 'media-showcase is-landscape'));
        const showcase = element('div', '', showcaseCls);

        // 无视频但有单张主视觉卡 + 文稿时：左栏全高展示高清视觉卡（点击灯箱），右栏顶底齐平直读文稿！
        if (isHeroImageMode) {
          const hero = images[0];
          const cardEl = element('div', '', 'hero-img-card');
          const frame = element('div', '', 'hero-img-frame');
          const im = document.createElement('img');
          im.src = hero.url;
          im.alt = hero.label || hero.name || '产物视觉卡';
          frame.append(im, element('span', '点击查看大图', 'img-zoom-hint'));
          frame.addEventListener('click', () => onOpenLightbox?.({ title: String(hero.label || hero.name || '视觉卡').replace(/路径$/, ''), url: hero.url, download_url: hero.download_url, name: hero.name, token: hero.token }));
          const foot = element('div', '', 'hero-img-foot');
          const cleanLbl = String(hero.label || hero.name || '视觉卡片').replace(/路径$/, '');
          foot.append(element('strong', cleanLbl));
          const acts = element('div', '', 'actions-row');
          if (hero.token && onRevealToken) {
            const rb = element('button', '目录', 'copy-btn');
            rb.type = 'button';
            rb.addEventListener('click', () => onRevealToken(hero.token));
            acts.append(rb);
          }
          if (hero.download_url) {
            const dl = element('a', '下载', 'copy-btn');
            dl.href = hero.download_url;
            dl.download = hero.name || 'card.png';
            acts.append(dl);
          }
          foot.append(acts);
          cardEl.append(frame, foot);
          showcase.append(cardEl);
        }

        // 主视频播放器（直接作为左列，顶底严格对齐右栏）
        if (videos.length) {
          const coverMatch = images.find((i) => /cover|封面/i.test(`${i.label || ''} ${i.name || ''}`)) || images[0];
          const vHost = videos.length === 1 ? showcase : element('div', '', 'media-side-stack');
          for (const v of videos) {
            const cardEl = element('div', '', 'cinema-card');
            const videoEl = document.createElement('video');
            videoEl.className = 'cinema-video';
            videoEl.controls = true;
            videoEl.preload = 'metadata';
            videoEl.playsInline = true;
            if (coverMatch?.url) videoEl.poster = coverMatch.url;
            videoEl.src = v.url;
            videoEl.addEventListener('loadedmetadata', () => {
              if (videoEl.videoWidth > videoEl.videoHeight && hasSide) {
                showcase.classList.add('is-landscape');
              }
            });

            const foot = element('div', '', 'cinema-foot');
            const fLeft = element('div', '', 'cinema-foot-left');
            if (global.CFIcons?.el) fLeft.append(global.CFIcons.el('film', { size: 13 }));
            fLeft.append(
              element('strong', v.label && !/路径$/.test(v.label) ? v.label : (v.name || '成品视频')),
              v.size_bytes ? element('span', fmtBytes(v.size_bytes)) : element('span', '')
            );
            const fActs = element('div', '', 'cinema-foot-acts');
            if (v.token && onRevealToken) {
              const openBtn = element('button', '', 'cinema-btn');
              openBtn.type = 'button';
              if (global.CFIcons?.el) openBtn.append(global.CFIcons.el('folder-open', { size: 11 }));
              openBtn.append(element('span', '目录'));
              openBtn.addEventListener('click', () => onRevealToken(v.token));
              fActs.append(openBtn);
            }
            if (v.download_url) {
              const dl = element('a', '', 'cinema-btn');
              dl.href = v.download_url;
              dl.download = v.name || 'video.mp4';
              if (global.CFIcons?.el) dl.append(global.CFIcons.el('download', { size: 11 }));
              dl.append(element('span', '下载'));
              fActs.append(dl);
            }
            foot.append(fLeft, fActs);
            cardEl.append(videoEl, foot);
            vHost.append(cardEl);
          }
          if (vHost !== showcase) showcase.append(vHost);
        }

        // 侧翼/主区视觉资产栈（图集顶缘与视频严格齐平、等宽填满零留白 + 字幕底缘与视频严格齐平）
        if (hasSide) {
          const sideCol = element('div', '', 'media-side-stack');

          if (images.length && !isHeroImageMode) {
            const cols = Math.min(images.length, 4);
            const gal = element('div', '', `image-gallery cols-${cols}`);
            for (const img of images) {
              const tile = element('div', '', 'img-tile');
              const frame = element('div', '', 'img-tile-frame');
              const imgEl = document.createElement('img');
              imgEl.src = img.url;
              imgEl.alt = img.label || img.name || '产物画面';
              imgEl.loading = 'lazy';
              frame.append(imgEl, element('span', '查看大图', 'img-zoom-hint'));
              const foot = element('div', '', 'img-tile-foot');
              const cleanLbl = String(img.label || img.name || '图片').replace(/路径$/, '');
              foot.append(
                element('strong', cleanLbl),
                img.size_bytes ? element('span', fmtBytes(img.size_bytes), 'muted') : element('span', '')
              );
              tile.append(frame, foot);
              tile.addEventListener('click', () => onOpenLightbox?.({ title: cleanLbl, url: img.url, download_url: img.download_url, name: img.name, token: img.token }));
              gal.append(tile);
            }
            sideCol.append(gal);
          }

          if (audios.length) {
            for (const a of audios) {
              const ac = element('div', '', 'audio-card');
              const ah = element('div', '', 'audio-card-head');
              const left = element('strong', String(a.label || a.name || '音频').replace(/路径$/, ''));
              const acts = element('div', '', 'actions-row');
              if (a.token && onRevealToken) {
                const rb = element('button', '目录', 'copy-btn');
                rb.type = 'button';
                rb.addEventListener('click', () => onRevealToken(a.token));
                acts.append(rb);
              }
              ah.append(left, acts);
              const au = document.createElement('audio');
              au.controls = true;
              au.preload = 'metadata';
              au.src = a.url;
              ac.append(ah, au);
              sideCol.append(ac);
            }
          }

          if (docs.length) {
            for (const d of docs) {
              const dc = element('div', '', 'doc-preview-card');
              const dh = element('div', '', 'doc-preview-head');
              const titleEl = element('strong');
              if (global.CFIcons?.el) titleEl.append(global.CFIcons.el('file-text', { size: 12 }));
              titleEl.append(document.createTextNode(String(d.label || d.name || '文稿').replace(/路径$/, '')));
              const dActs = element('div', '', 'actions-row');
              if (d.text_preview) dActs.append(makeCopyButton(d.text_preview, '复制', onToast));
              if (d.token && onRevealToken) {
                const rb = element('button', '目录', 'copy-btn');
                rb.type = 'button';
                rb.addEventListener('click', () => onRevealToken(d.token));
                dActs.append(rb);
              }
              dh.append(titleEl, dActs);
              const db = element('div', '', 'doc-preview-body');
              if (d.kind === 'subtitle' && d.text_preview) {
                const cues = parseSrtPreview(d.text_preview);
                if (cues.length) {
                  const list = element('div', '', 'srt-lines');
                  for (const c of cues) {
                    const row = element('div', '', 'srt-row');
                    row.append(element('span', c.ts, 'srt-ts'), element('span', c.text));
                    list.append(row);
                  }
                  db.append(list);
                } else {
                  db.append(element('pre', d.text_preview, 'rm-raw-pre'));
                }
              } else if (d.kind === 'markdown' && d.text_preview) {
                renderSimpleMarkdown(db, d.text_preview);
              } else if (d.text_preview) {
                db.append(element('pre', d.text_preview, 'rm-raw-pre'));
              } else {
                db.append(element('span', d.name || basenameOf(String(d.raw_value || '')), 'muted small-note'));
              }
              dc.append(dh, db);
              sideCol.append(dc);
            }
          }

          showcase.append(sideCol);
        }

        stage.append(showcase);
      } else if (scalars.length) {
        // 无音视频媒体时（如情报采集、文本总结卡带）：优雅展示结构化标量产出卡片
        const grid = element('div', '', 'scalar-grid');
        for (const s of scalars) {
          if (s === titleItem) continue;
          const c = element('div', '', 'scalar-card');
          c.append(element('span', s.label || '输出'), element('strong', String(s.raw_value ?? '')));
          grid.append(c);
        }
        if (grid.childNodes.length) stage.append(grid);
      }

      // 4. 折叠技术细节（步骤轨迹 + 本轮所用参数 + 存证路径；成功时默认收起，绝不喧宾夺主）
      const hasSteps = Array.isArray(round.steps) && round.steps.length > 0;
      const inpEntries = Object.entries(round.inputs_used || {});
      if (hasSteps || inpEntries.length || round.record_path) {
        const fold = element('details', '', 'fold-panel');
        if (round.status !== 'succeeded') fold.open = true;
        const okSteps = (round.steps || []).filter((s) => s.status === 'succeeded').length;
        const sumTitle = hasSteps
          ? `步骤轨迹（${okSteps}/${round.steps.length}）与本轮参数`
          : '本轮所用参数与存证';
        fold.append(element('summary', sumTitle));
        const body = element('div', '', 'fold-body');

        if (hasSteps) {
          const stRow = element('div', '', 'stepper');
          const stLbl = { succeeded: '✓', failed: '✕', unknown: '?', running: '…', not_started: '○' };
          for (const s of round.steps) {
            const p = element('span', `${stLbl[s.status] || '·'} ${s.id}`, 'step-pill');
            p.dataset.stepState = s.status || 'not_started';
            stRow.append(p);
          }
          body.append(stRow);
        }

        if (inpEntries.length) {
          const chips = element('div', '', 'kv-chips');
          const inpLabelMap = Object.fromEntries((card?.inputs || []).map((i) => [i.key, i.label || i.key]));
          for (const [k, v] of inpEntries) {
            if (v === '' || v === null || v === undefined) continue;
            const chip = element('span', '', 'kv-chip');
            const humanVal = card?.input_meta?.[k]?.choice_labels?.[String(v)] || String(v);
            chip.append(element('b', `${inpLabelMap[k] || k}：`), document.createTextNode(humanVal));
            chips.append(chip);
          }
          body.append(chips);
        }

        if (round.record_path) {
          const recLine = element('div', '', 'mem-record-path');
          recLine.append(element('span', `存证：${round.record_path}`), makeCopyButton(round.record_path, '复制路径', onToast));
          body.append(recLine);
        }

        fold.append(body);
        stage.append(fold);
      }
    }

    /** 首页产线房间卡片墙（视觉优先：若已有封面与产出标题，直接亮出来！） */
    function renderDashboardRooms(box, countBadge, { instances = [], cards = [], INST_STATES = {}, filter = 'all', thumbMap = {}, supplyByCard = {}, nowEpoch = 0, onEnterRoom, onQuickWake, onCreateNew }) {
      if (!box) return;
      box.replaceChildren();
      if (countBadge) countBadge.textContent = String(instances.length);

      const cardMap = Object.fromEntries((cards || []).map((c) => [c.id, c]));
      const instNameMap = Object.fromEntries((instances || []).map((i) => [i.id, i.name || i.id]));
      const curEpoch = nowEpoch || Math.floor(Date.now() / 1000);
      const filtered = instances.filter((inst) => {
        if (filter === 'active') return inst.status === 'active';
        if (filter === 'paused') return inst.status === 'paused';
        if (filter === 'attention') {
          return inst.status === 'needs_attention' || inst.has_active_briefing || inst.missed_pending_count > 0 || inst.pending_proposal_count > 0;
        }
        return true;
      });

      if (!filtered.length) {
        const empty = element('div', '', 'dash-empty-box');
        const copy = element('div');
        if (!instances.length) {
          copy.append(
            element('strong', '还没有产线房间'),
            element('p', '点下方任意卡带即可创建，支持手动试跑或 24h 自动定时生产。')
          );
          empty.append(copy);
          if (typeof onCreateNew === 'function') {
            const b = element('button', '', 'btn primary sm');
            b.type = 'button';
            if (global.CFIcons?.el) b.append(global.CFIcons.el('plus', { size: 13 }));
            b.append(element('span', '新建第一个房间'));
            b.addEventListener('click', onCreateNew);
            empty.append(b);
          }
        } else {
          copy.append(element('strong', '当前筛选下没有匹配的房间'), element('p', '切换「全部」查看所有产线。'));
          empty.append(copy);
        }
        box.append(empty);
        return;
      }

      for (const inst of filtered) {
        const cObj = cardMap[inst.card_id];
        const hasAlert = inst.status === 'needs_attention' || inst.has_active_briefing || inst.missed_pending_count > 0;
        const card = element('article', '', `dash-room-card${hasAlert ? ' has-alert' : ''}${inst.status === 'paused' ? ' is-paused' : ''}`);
        card.dataset.instId = inst.id;

        const body = element('div', '', 'drc-body');
        const thumbUrl = thumbMap[inst.id];
        if (thumbUrl) {
          const th = element('div', '', 'drc-thumb');
          const img = document.createElement('img');
          img.src = thumbUrl;
          img.alt = inst.name;
          img.loading = 'lazy';
          th.append(img);
          body.append(th);
        }

        const info = element('div', '', 'drc-info');
        const top = element('div', '', 'drc-top');
        const nameRow = element('div', '', 'drc-name-row');
        nameRow.append(element('span', '', `drc-dot is-${inst.status || 'active'}`), element('strong', inst.name));
        const topBadges = element('div', '', 'drc-top-badges');
        const ttlTxt = inst.status === 'active' ? formatRemainingCountdown(inst.watchdog?.auto_pause_at_epoch, curEpoch) : '';
        if (ttlTxt) topBadges.append(element('span', `⏱ ${ttlTxt}`, 'mini-badge accent'));
        if (inst.watchdog?.max_rounds_remaining > 0) {
          topBadges.append(element('span', `定量剩 ${inst.watchdog.max_rounds_remaining} 轮`, 'mini-badge accent'));
        }
        topBadges.append(element('span', formatTriggerShort(inst.trigger), 'mini-badge muted'));
        top.append(nameRow, topBadges);
        info.append(top, element('div', cObj?.title || inst.card_id, 'drc-card-name'));

        const sup = supplyByCard?.[inst.card_id];
        const wakeDs = inst.watchdog?.on_complete_wake_instance_id;
        if (sup || wakeDs) {
          const supRow = element('div', '', 'drc-supply-row');
          if (sup && (sup.main_rows > 0 || sup.unbroadcast_count > 0)) {
            const freshPart = `24h新料 ${sup.fresh_24h_unbroadcast || 0} 条`;
            const unbPart = `待播 ${sup.unbroadcast_count || 0} 条`;
            const pinPart = sup.pinned_count > 0 ? ` · 必讲 ${sup.pinned_count}` : '';
            const epPart = sup.episodes_ready > 0 ? `（够出 ${sup.episodes_ready} 期）` : '';
            supRow.append(element('span', `${freshPart} · ${unbPart}${pinPart}${epPart}`, `drc-supply-pill${(sup.fresh_24h_unbroadcast || 0) >= 6 ? ' is-rich' : ''}`));
          }
          if (wakeDs && instNameMap[wakeDs]) {
            supRow.append(element('span', `⇢ 联动「${instNameMap[wakeDs]}」`, 'drc-link-pill'));
          }
          if (supRow.childNodes.length) info.append(supRow);
        }

        const lastOuts = Array.isArray(inst.last_outputs) ? inst.last_outputs : [];
        if (lastOuts.length) {
          const headline = extractRoundHeadline(lastOuts, '');
          const subMeta = extractRoundSubMeta(lastOuts);
          if (headline) info.append(element('div', headline, 'drc-latest-out'));
          if (subMeta) info.append(element('div', subMeta, 'drc-latest-meta'));
        } else if (inst.total_rounds === 0) {
          info.append(element('div', '尚未运行', 'drc-latest-meta'));
        }

        if (inst.has_active_briefing && inst.briefing_summary) {
          info.append(element('div', inst.briefing_summary, 'drc-alert-line'));
        } else if (inst.pending_proposal_count > 0) {
          info.append(element('div', `管家有 ${inst.pending_proposal_count} 条待确认提案`, 'drc-alert-line'));
        }

        body.append(info);
        card.append(body);

        const foot = element('div', '', 'drc-foot');
        const timeStr = inst.trigger?.kind !== 'manual' && inst.trigger?.next_due_epoch
          ? `下次 ${formatTime(inst.trigger.next_due_epoch)}`
          : (inst.trigger?.last_run_at_epoch ? `最近 ${formatTime(inst.trigger.last_run_at_epoch)}` : `共 ${inst.total_rounds || 0} 轮`);
        const metaParts = [`${inst.total_rounds || 0} 轮`, timeStr];
        if (typeof inst.recent_success_rate_pct === 'number' && (inst.total_rounds || 0) > 0) {
          metaParts.splice(1, 0, `成功率 ${inst.recent_success_rate_pct}%`);
        }
        foot.append(element('span', metaParts.join(' · '), 'drc-foot-meta'));

        const acts = element('div', '', 'drc-acts');
        if (typeof onQuickWake === 'function') {
          const runBtn = element('button', '', 'btn ghost xs');
          runBtn.type = 'button';
          runBtn.title = '立刻跑一轮';
          if (global.CFIcons?.el) runBtn.append(global.CFIcons.el('play', { size: 11 }));
          runBtn.append(element('span', '跑一轮'));
          runBtn.addEventListener('click', (ev) => { ev.stopPropagation(); onQuickWake(inst); });
          acts.append(runBtn);
        }
        const enterBtn = element('button', '', 'btn soft xs');
        enterBtn.type = 'button';
        enterBtn.append(element('span', '进入'));
        if (global.CFIcons?.el) enterBtn.append(global.CFIcons.el('arrow-right', { size: 11 }));
        enterBtn.addEventListener('click', (ev) => { ev.stopPropagation(); onEnterRoom?.(inst.id); });
        acts.append(enterBtn);
        foot.append(acts);
        card.append(foot);

        card.addEventListener('click', () => onEnterRoom?.(inst.id));
        box.append(card);
      }

      // 少量房间时补一个对称的轻「新建产线房间」槽位，消除孤单半行留白
      if (filter === 'all' && filtered.length > 0 && filtered.length < 4 && typeof onCreateNew === 'function') {
        const addSlot = element('button', '', 'dash-add-room-slot');
        addSlot.type = 'button';
        if (global.CFIcons?.el) addSlot.append(global.CFIcons.el('plus', { size: 18 }));
        addSlot.append(element('span', '新建产线房间'), element('small', '支持手动试跑 / 每小时采料 / 每日定点出片'));
        addSlot.addEventListener('click', onCreateNew);
        box.append(addSlot);
      }
    }

    /** 首页「最新出炉成品」视觉直达墙：直接展示各房间刚做出的封面、分镜与标题，一点即播 */
    function renderDashboardDeliverables(box, sectionEl, countBadge, { instances = [], cards = [], mediaMap = {}, onPlayDeliverable }) {
      if (!box || !sectionEl) return;
      box.replaceChildren();
      const cardMap = Object.fromEntries((cards || []).map((c) => [c.id, c]));
      const rows = (instances || [])
        .filter((inst) => inst.last_succeeded_round && Array.isArray(inst.last_succeeded_round.outputs_summary) && inst.last_succeeded_round.outputs_summary.length)
        .sort((a, b) => (b.last_succeeded_round.timestamp_epoch || 0) - (a.last_succeeded_round.timestamp_epoch || 0));

      if (countBadge) countBadge.textContent = String(rows.length);
      sectionEl.classList.toggle('hidden', rows.length === 0);
      if (!rows.length) return;

      for (const inst of rows) {
        const r = inst.last_succeeded_round;
        const outs = r.outputs_summary || [];
        const media = mediaMap[inst.id] || {};
        const imgs = [media.cover, ...(media.extras || [])].filter(Boolean).slice(0, 2);
        const hasVisual = imgs.length > 0;

        const card = element('article', '', `deliv-card${hasVisual ? '' : ' no-media'}`);
        if (hasVisual) {
          const vis = element('div', '', `deliv-visual${imgs.length > 1 ? ' has-pair' : ''}`);
          for (const u of imgs) {
            const im = document.createElement('img');
            im.src = u;
            im.alt = inst.name;
            im.loading = 'lazy';
            vis.append(im);
          }
          if (media.hasVideo) {
            const playTag = element('span', '', 'deliv-play-badge');
            if (global.CFIcons?.el) playTag.append(global.CFIcons.el('play', { size: 10 }));
            const durVal = outs.find((o) => /时长|duration/i.test(String(o.label || '')))?.value;
            playTag.append(element('span', durVal && !Number.isNaN(Number(durVal)) ? `${Number(durVal).toFixed(0)}s 成片` : '成片'));
            vis.append(playTag);
          }
          card.append(vis);
        }

        const body = element('div', '', 'deliv-body');
        const top = element('div', '', 'deliv-top');
        const roomRow = element('div', '', 'deliv-room-row');
        roomRow.append(
          element('span', `${inst.name} · ${cardMap[inst.card_id]?.title?.split('·')[0]?.trim() || inst.card_id}`),
          element('span', formatTime(r.timestamp_epoch))
        );
        const headline = extractRoundHeadline(outs, r.round_id);
        const subMeta = extractRoundSubMeta(outs);
        top.append(roomRow, element('h3', headline, 'deliv-title'));
        if (subMeta) top.append(element('div', subMeta, 'deliv-specs'));

        const foot = element('div', '', 'deliv-foot');
        const durTxt = formatDurationMs(r.duration_ms);
        foot.append(element('span', durTxt ? `制作耗时 ${durTxt}` : '已完成', 'muted small-note'));
        const goBtn = element('button', '', 'btn primary xs');
        goBtn.type = 'button';
        if (global.CFIcons?.el) goBtn.append(global.CFIcons.el(media.hasVideo ? 'play' : 'arrow-right', { size: 11 }));
        goBtn.append(element('span', media.hasVideo ? '播放成片' : '查看成品'));
        goBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          onPlayDeliverable?.(inst.id, r.round_id);
        });
        foot.append(goBtn);

        body.append(top, foot);
        card.append(body);
        card.addEventListener('click', () => onPlayDeliverable?.(inst.id, r.round_id));
        box.append(card);
      }
    }

    function renderCardTemplateGrid(box, countBadge, { cards = [], onPickCard }) {
      if (!box) return;
      box.replaceChildren();
      if (countBadge) countBadge.textContent = String(cards.length);
      if (!cards.length) {
        box.append(element('div', '尚未装载卡带', 'small-note muted'));
        return;
      }
      for (const c of cards) {
        const btn = element('button', '', 'dash-tpl-card');
        btn.type = 'button';
        const top = element('div', '', 'dtc-top');
        top.append(element('strong', c.title || c.id));
        const presetsCnt = Array.isArray(c.presets) ? c.presets.length : 0;
        top.append(element('span', presetsCnt ? `${presetsCnt} 预设` : `${(c.inputs || []).length} 参数`, 'mini-badge muted'));
        btn.append(top);
        if (c.summary) btn.append(element('p', c.summary, 'dtc-desc'));
        const foot = element('div', '', 'dtc-foot');
        const vaultsCnt = Array.isArray(c.attached_vaults) ? c.attached_vaults.length : 0;
        foot.append(element('span', vaultsCnt ? `${vaultsCnt} 个素材仓` : `${(c.inputs || []).length} 项参数`));
        const cta = element('span', '', 'dtc-cta');
        cta.append(element('span', '建房间'));
        if (global.CFIcons?.el) cta.append(global.CFIcons.el('arrow-right', { size: 11 }));
        foot.append(cta);
        btn.append(foot);
        btn.addEventListener('click', () => onPickCard?.(c));
        box.append(btn);
      }
    }

    Object.assign(base, {
      renderPolicyAndMemory,
      renderRoundArtifactStage,
      renderDashboardRooms,
      renderDashboardDeliverables,
      renderCardTemplateGrid
    });
    return base;
  }

  if (typeof module !== 'undefined' && module.exports) module.exports = attachStage;
  if (global.CFRuntimeInstancesImpl) attachStage(global.CFRuntimeInstancesImpl);
})(typeof window !== 'undefined' ? window : globalThis);
