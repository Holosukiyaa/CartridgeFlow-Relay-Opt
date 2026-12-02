/* C3b2 节点与边界检查器 · 纯内部实现
 * 负责：v8 双渠道右侧检查器（渠道 A 设计与规则 / 渠道 B 运行期干预口）、AI 风格配方工作室、
 * 底部单步试跑台（含渠道 C 试跑反哺规则与编辑部阅读卡）、以及独立浮层（运行台视角镜像、Figma 分支、
 * 双栏设置、宽屏试跑三栏、校验导出与真实外部 MCP 实时中心）。不直接触碰 Tauri IPC 或画布坐标状态。 */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  function esc(s) {
    return String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function rgb(arr) {
    return Array.isArray(arr) && arr.length === 3 ? `rgb(${arr[0]},${arr[1]},${arr[2]})` : '#666';
  }

  function describeRef(ref) {
    if (ref && Object.hasOwn(ref, 'input')) return ['表单输入', ref.input];
    if (ref && Object.hasOwn(ref, 'step')) return ['上游步骤', ref.step];
    if (ref && Object.hasOwn(ref, 'literal')) return ['固定常量', JSON.stringify(ref.literal)];
    return ['引用', JSON.stringify(ref)];
  }

  function copyText(text, btn, onCopied) {
    const done = () => {
      if (btn) {
        const old = btn.textContent;
        btn.textContent = '✓ 已复制';
        setTimeout(() => { btn.textContent = old; }, 1500);
      }
      if (onCopied) onCopied();
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(done).catch(() => fallbackCopy(text, done));
    } else {
      fallbackCopy(text, done);
    }
  }

  function fallbackCopy(text, onDone) {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.append(ta);
    ta.select();
    try { document.execCommand('copy'); } catch {}
    ta.remove();
    if (onDone) onDone();
  }

  function renderSlotSwatches(content, rgbKeys) {
    if (!content || !Array.isArray(rgbKeys) || !rgbKeys.length) return null;
    const row = el('div', '', 'swatch-row');
    rgbKeys.slice(0, 8).forEach((k) => {
      const c = content[k];
      if (!Array.isArray(c) || c.length !== 3) return;
      const chip = el('span', '', 'swatch-chip');
      const dot = el('i', '', 'swatch-dot');
      dot.style.background = rgb(c);
      chip.append(dot, document.createTextNode(k));
      row.append(chip);
    });
    return row.childElementCount ? row : null;
  }

  function extractSkinsFromXray(xray) {
    const slots = Array.isArray(xray?.slots) ? xray.slots : [];
    const skinSlot = slots.find((s) =>
      (Array.isArray(s.rgb_keys) && s.rgb_keys.length > 0) ||
      String(s.id || '').includes('template') ||
      String(s.id || '').includes('skin')
    );
    if (!skinSlot) return { slot: null, skins: [] };
    const skins = (skinSlot.items || []).map((item) => {
      const c = item.content || {};
      return {
        id: item.id,
        name: item.display_name || c.name || c.display_name || item.id,
        badge: c.badge_text || c.badge || item.id.slice(0, 8),
        bg_top: c.bg_top || [250, 246, 239],
        bg_bottom: c.bg_bottom || [240, 233, 221],
        card_bg: c.card_bg || [255, 253, 249],
        card_border: c.card_border || [212, 204, 222],
        accent: c.accent || [87, 82, 206],
        text_primary: c.text_primary || [36, 37, 45],
        raw: item
      };
    });
    return { slot: skinSlot, skins };
  }

  function extractFeedsFromXray(xray) {
    const slots = Array.isArray(xray?.slots) ? xray.slots : [];
    const feedSlot = slots.find((s) =>
      String(s.id || '').includes('feed') ||
      String(s.id || '').includes('rss') ||
      (s.items || []).some((it) => Array.isArray(it.content?.feeds) || Array.isArray(it.content))
    );
    if (!feedSlot) return { slot: null, item: null, feeds: [] };
    const item = (feedSlot.items || [])[0] || null;
    const rawList = Array.isArray(item?.content?.feeds)
      ? item.content.feeds
      : (Array.isArray(item?.content) ? item.content : []);
    const feeds = rawList.map((f, idx) => ({
      name: f.name || f.title || `信源 ${idx + 1}`,
      url: f.url || f.link || '',
      on: f.enabled !== false && f.on !== false,
      primary: f.primary === true || idx < 2
    }));
    return { slot: feedSlot, item, feeds };
  }

  function makePickAttrs(node, { type, label, value, step, hint, json }) {
    if (type) node.dataset.pickType = type;
    if (label) node.dataset.pickLabel = label;
    if (value !== undefined) node.dataset.pickValue = String(value);
    if (step) node.dataset.pickStep = step;
    if (hint) node.dataset.pickHint = hint;
    if (json !== undefined) node.dataset.pickJson = typeof json === 'string' ? json : JSON.stringify(json);
  }

  function createAccordion(title, countText, openDefault, onExpand) {
    const details = el('details', '', 'acc-card');
    details.open = Boolean(openDefault);
    const sum = el('summary');
    const left = el('span', '', 'acc-left');
    left.append(el('span', '▸', 'acc-caret'), el('span', title));
    if (countText) left.append(el('span', countText, 'acc-cnt'));
    sum.append(left);
    if (onExpand) {
      const expBtn = el('button', '⤢', 'expand-ico');
      expBtn.type = 'button';
      expBtn.title = `宽屏展开「${title}」`;
      expBtn.addEventListener('click', (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        onExpand();
      });
      sum.append(expBtn);
    }
    const body = el('div', '', 'acc-body');
    details.append(sum, body);
    return { details, body };
  }

  // ===== 右侧双渠道检查器（渠道 A 设计与规则 / 渠道 B 运行期干预口） =====
  function renderRightRail(container, state, cb) {
    container.replaceChildren();
    const { draftState, selectedStep, xray, stepMeta, optionsByStep, rightTab, focusOptionKey, styleSubTab } = state;
    if (!draftState || !selectedStep) {
      container.append(el('div', '点击画布上的任意步骤节点，在此调整设计规则与运行期干预口。', 'muted-empty'));
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepXray = xray?.steps?.[selectedStep.id] || null;
    const freedom = meta.freedom || stepXray?.freedom || 'locked';

    if (rightTab === 'gate') {
      renderGateChannel(container, state, cb);
      return;
    }

    // ===== 渠道 A · 设计与规则 =====
    const stepOpts = optionsByStep?.get(selectedStep.id) || [];

    // A1. 可配选项（开放给使用者 / 作者锁死）
    if (stepOpts.length) {
      const acc = createAccordion(
        '给使用者的可配选项',
        `${stepOpts.filter((o) => o.public).length}/${stepOpts.length} 开放`,
        true,
        () => cb.openModal('options-expand')
      );
      stepOpts.forEach((inp) => {
        const card = el('div', '', `opt-card${focusOptionKey === inp.key ? ' is-focus' : ''}`);
        makePickAttrs(card, {
          type: '可配选项',
          label: inp.label || inp.key,
          value: `${inp.default} (${inp.public ? '开放' : '锁死'})`,
          step: selectedStep.id,
          hint: `运行台参数 ${inp.key}，作者可决定开放填写或锁死默认值。`,
          json: inp
        });

        const top = el('div', '', 'opt-top');
        top.append(el('strong', inp.label || inp.key));
        const sw = el('button', inp.public ? '开放给使用者' : '作者锁死', `opt-switch-btn ${inp.public ? 'pub' : 'fix'}`);
        sw.type = 'button';
        sw.addEventListener('click', () => cb.onToggleInputPublic(inp.key, selectedStep.id));
        top.append(sw);
        card.append(top);

        let ctrl;
        if (Array.isArray(inp.choices) && inp.choices.length) {
          ctrl = document.createElement('select');
          ctrl.className = 'ctrl';
          inp.choices.forEach((choice) => {
            const opt = el('option', String(choice));
            opt.value = String(choice);
            ctrl.append(opt);
          });
          ctrl.value = String(inp.default ?? inp.choices[0]);
          ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
        } else {
          ctrl = document.createElement('input');
          ctrl.type = 'text';
          ctrl.className = 'ctrl';
          ctrl.value = String(inp.default ?? '');
          ctrl.placeholder = `默认值（参数键 ${inp.key}）`;
          ctrl.addEventListener('change', () => cb.onUpdateInputDefault(inp.key, ctrl.value));
        }
        card.append(ctrl);
        card.append(el('p', `参数键：${inp.key} · ${inp.public ? '使用者可在运行台自由选择或修改' : '交付后对使用者隐藏并固定此值'}`, 'opt-help'));
        acc.body.append(card);
      });
      container.append(acc.details);
    }

    // A2. 步骤专属设计工坊（AI 风格配方 / RSS 频道+挑稿规则 / 动效皮肤 / 通用 X-Ray 插槽）
    const { slot: skinSlot, skins } = extractSkinsFromXray(xray);
    const { slot: feedSlot, feeds } = extractFeedsFromXray(xray);
    const linkedSlotIds = stepXray?.slot_ids || [];
    const stepHasSkinSlot = skinSlot && (linkedSlotIds.includes(skinSlot.id) || selectedStep.id.includes('render') || selectedStep.id.includes('video'));
    const stepHasFeedSlot = (feedSlot && linkedSlotIds.includes(feedSlot.id)) || selectedStep.id.includes('fetch') || selectedStep.id.includes('rss');

    if (freedom === 'vibe') {
      renderStyleStudio(container, draftState, styleSubTab || 'tone', cb);
    }

    if (stepHasFeedSlot) {
      const activeFeeds = state.feedsOverride || feeds;
      const feedAcc = createAccordion(
        '订阅频道与主源权重',
        `${activeFeeds.filter((f) => f.on).length}/${activeFeeds.length} 启用`,
        true,
        () => cb.openModal('feeds-expand')
      );
      if (!activeFeeds.length) {
        feedAcc.body.append(el('p', '当前卡带暂无预置 RSS 清单，可在下方直接新增信源。', 'opt-help'));
      }
      activeFeeds.forEach((f, idx) => {
        const row = el('div', '', 'feed-row');
        makePickAttrs(row, {
          type: 'RSS 信源',
          label: f.name,
          value: `${f.on ? '已启用' : '已停用'} · ${f.primary ? '主源' : '辅源'}`,
          step: selectedStep.id,
          hint: f.url,
          json: f
        });
        const left = el('label', '', 'feed-left');
        const chk = document.createElement('input');
        chk.type = 'checkbox';
        chk.checked = Boolean(f.on);
        chk.addEventListener('change', () => cb.onToggleFeed(idx, chk.checked));
        const info = el('div', '', 'feed-info');
        info.append(el('strong', f.name), el('small', f.url));
        left.append(chk, info);

        const wBtn = el('button', f.primary ? '★ 主源' : '辅源', `weight-pill ${f.primary ? 'p' : 'n'}`);
        wBtn.type = 'button';
        wBtn.title = '切换主源/辅源权重（主源在挑稿与试抓中优先排前）';
        wBtn.addEventListener('click', () => cb.onToggleFeedPrimary(idx));

        row.append(left, wBtn);
        feedAcc.body.append(row);
      });

      // 行内快速加源
      const addWrap = el('div', '', 'inline-add-box');
      const nameIn = document.createElement('input');
      nameIn.className = 'ctrl';
      nameIn.placeholder = '频道名称（如 Anthropic Blog）';
      const urlIn = document.createElement('input');
      urlIn.className = 'ctrl';
      urlIn.placeholder = 'RSS / Atom 订阅链接（https://...）';
      const addBtn = el('button', '+ 添加信源并同步插槽', 'btn sm soft');
      addBtn.type = 'button';
      addBtn.addEventListener('click', () => {
        if (!nameIn.value.trim() || !urlIn.value.trim()) return;
        cb.onAddFeed(nameIn.value.trim(), urlIn.value.trim(), feedSlot);
        nameIn.value = '';
        urlIn.value = '';
      });
      addWrap.append(nameIn, urlIn, addBtn);
      feedAcc.body.append(addWrap);
      container.append(feedAcc.details);

      // 挑稿规则（渠道 A 核心：加分词 / 屏蔽词 / 兜底策略）
      const rules = draftState.fetchRules || { boostWords: [], blockWords: [], fallback: '放宽至 48h 补足条数' };
      const ruleAcc = createAccordion(
        '挑稿与过滤规则',
        `${(rules.boostWords || []).length + (rules.blockWords || []).length} 条`,
        true
      );
      makePickAttrs(ruleAcc.details, {
        type: '挑稿规则',
        label: '加分词 / 屏蔽词 / 兜底策略',
        value: `加分:${(rules.boostWords || []).join(',')} 屏蔽:${(rules.blockWords || []).join(',')}`,
        step: selectedStep.id,
        hint: '在设计台固化挑稿规则，也可从底部试跑卡片一键反哺写入。',
        json: rules
      });

      const renderKwGroup = (title, list, kind) => {
        const block = el('div', '', 'rf-block');
        const lbl = el('div', '', 'rf-label');
        lbl.append(el('strong', title), el('span', kind === 'boost' ? '命中优先靠前' : '命中直接滤除'));
        const wrap = el('div', '', 'kw-wrap');
        (list || []).forEach((w) => {
          const tag = el('span', '', `kw-tag ${kind}`);
          tag.append(document.createTextNode(w));
          const rm = el('button', '×');
          rm.type = 'button';
          rm.addEventListener('click', () => cb.onRemoveFetchWord(kind, w));
          tag.append(rm);
          wrap.append(tag);
        });
        const addRow = el('div', '', 'input-group');
        const inp = document.createElement('input');
        inp.className = 'ctrl';
        inp.placeholder = kind === 'boost' ? '添加加分词（回车确认）' : '添加屏蔽词（回车确认）';
        const btn = el('button', '添加', 'btn sm soft');
        btn.type = 'button';
        const doAdd = () => {
          const v = inp.value.trim();
          if (!v) return;
          cb.onAddFetchWord(kind, v);
          inp.value = '';
        };
        btn.addEventListener('click', doAdd);
        inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); doAdd(); } });
        addRow.append(inp, btn);
        block.append(lbl, wrap, addRow);
        return block;
      };

      ruleAcc.body.append(
        renderKwGroup('优先加分词', rules.boostWords, 'boost'),
        renderKwGroup('永久屏蔽词', rules.blockWords, 'block')
      );
      const fbBlock = el('div', '', 'rf-block');
      fbBlock.append(el('strong', '条数不足时的兜底策略', 'rf-sub-lbl'));
      const fbSel = document.createElement('select');
      fbSel.className = 'ctrl';
      ['放宽至 48h 补足条数', '允许辅源候补填满', '仅保留高质条目（宁缺毋滥）'].forEach((optTxt) => {
        const o = el('option', optTxt);
        o.value = optTxt;
        fbSel.append(o);
      });
      fbSel.value = rules.fallback || '放宽至 48h 补足条数';
      fbSel.addEventListener('change', () => cb.onChangeFetchFallback(fbSel.value));
      fbBlock.append(fbSel);
      ruleAcc.body.append(fbBlock);
      container.append(ruleAcc.details);
    }

    if (stepHasSkinSlot && skins.length) {
      const tplOpt = (draftState.view_inputs || []).find((v) => v.key === 'template' || v.key === 'skin');
      const activeSkinId = tplOpt?.default || skins[0]?.id;
      const skinAcc = createAccordion(
        '动效皮肤插槽（可视化预览）',
        `${skins.length} 套`,
        true,
        () => cb.openModal('skins-expand')
      );
      const grid = el('div', '', 'skin-grid');
      skins.forEach((sk) => {
        const isAct = sk.id === activeSkinId;
        const btn = el('button', '', `skin-card${isAct ? ' active' : ''}`);
        btn.type = 'button';
        makePickAttrs(btn, {
          type: '动效皮肤',
          label: sk.name,
          value: isAct ? '当前默认' : sk.id,
          step: selectedStep.id,
          hint: `插槽文件 ${sk.raw?.path || sk.id}`,
          json: sk.raw?.content || sk
        });
        const poster = el('div', '', 'skin-poster');
        poster.style.background = `linear-gradient(155deg, ${rgb(sk.bg_top)}, ${rgb(sk.bg_bottom)})`;
        const pill = el('span', sk.badge, 'skin-pill');
        pill.style.background = rgb(sk.accent);
        const mini = el('div', '今日 AI 科技要闻', 'skin-mini');
        mini.style.background = rgb(sk.card_bg);
        mini.style.borderColor = rgb(sk.card_border);
        mini.style.color = rgb(sk.text_primary);
        poster.append(pill, mini);

        const metaRow = el('div', '', 'skin-meta');
        metaRow.append(el('span', sk.name), el('span', isAct ? '✓ 默认' : '选用', isAct ? 'skin-act-tag' : 'muted'));
        btn.append(poster, metaRow);
        btn.addEventListener('click', () => cb.onSelectSkin(sk.id));
        grid.append(btn);
      });
      skinAcc.body.append(grid);
      container.append(skinAcc.details);
    }

    // 其他未归类的真实 X-Ray 插槽（例如自定义卡带插槽）
    const otherSlots = (xray?.slots || []).filter((s) =>
      linkedSlotIds.includes(s.id) && s !== skinSlot && s !== feedSlot
    );
    otherSlots.forEach((slot) => {
      const slotAcc = createAccordion(`有界插槽 · ${slot.title}`, `${(slot.items || []).length} 项`, true);
      slotAcc.body.append(el('p', slot.description || '', 'opt-help'));
      (slot.items || []).forEach((item) => {
        const sw = renderSlotSwatches(item.content, slot.rgb_keys);
        if (sw) slotAcc.body.append(sw);
        const pre = el('details', '', 'raw-json');
        pre.append(el('summary', `${item.display_name || item.id} (${item.path})`), el('pre', JSON.stringify(item.content, null, 2)));
        slotAcc.body.append(pre);
      });
      container.append(slotAcc.details);
    });

    // A3. 源码透视与步骤结构直编（折叠收口，既保住 100% 原生产功能又保持呼吸感）
    const structAcc = createAccordion(
      '内部透视（X-Ray）与步骤结构',
      selectedStep.tool,
      !stepOpts.length && freedom === 'locked' && !stepHasFeedSlot && !stepHasSkinSlot
    );
    if (stepXray) {
      const infoCard = el('div', '', 'xray-mini-box');
      infoCard.append(
        el('div', stepXray.summary || '', 'xray-summary'),
        el('div', `边界指引：${stepXray.vibe_guidance || '遵循卡带契约边界'}`, 'xray-guidance')
      );
      if (stepXray.source?.snippet) {
        const src = stepXray.source;
        const srcDet = el('details', '', 'raw-json');
        srcDet.append(
          el('summary', `查看源码：${src.file} · L${src.start_line}-L${src.end_line} (${src.symbol})`),
          el('pre', src.snippet)
        );
        infoCard.append(srcDet);
      }
      structAcc.body.append(infoCard);
    }

    // 步骤直编字段（重命名、切换工具、上游依赖、删除步骤）
    const steps = draftState.card.steps || [];
    const idx = steps.indexOf(selectedStep);
    const toolAliases = Object.keys(draftState.card.tools || {});

    const editGrid = el('div', '', 'recipe-fields-stack');
    const fId = el('div', '', 'field');
    fId.append(el('label', '步骤 ID（英文标识）'));
    const idIn = document.createElement('input');
    idIn.className = 'ctrl';
    idIn.value = selectedStep.id;
    idIn.addEventListener('change', () => cb.onRenameStep(selectedStep, idIn.value.trim()));
    fId.append(idIn);

    const fTool = el('div', '', 'field');
    fTool.append(el('label', '绑定工具'));
    const toolSel = document.createElement('select');
    toolSel.className = 'ctrl';
    toolAliases.forEach((alias) => {
      const t = draftState.card.tools[alias];
      const o = el('option', `${alias} (${t.role} / ${t.name})`);
      o.value = alias;
      toolSel.append(o);
    });
    toolSel.value = selectedStep.tool;
    toolSel.addEventListener('change', () => cb.onChangeTool(selectedStep, toolSel.value));
    fTool.append(toolSel);

    const fDep = el('div', '', 'field');
    fDep.append(el('label', '上游依赖步骤'));
    const depSel = document.createElement('select');
    depSel.className = 'ctrl';
    const noneOpt = el('option', '无上游步骤依赖');
    noneOpt.value = '';
    depSel.append(noneOpt);
    steps.forEach((other) => {
      if (other === selectedStep) return;
      const o = el('option', `依赖：${other.id}`);
      o.value = other.id;
      depSel.append(o);
    });
    depSel.value = Object.values(selectedStep.args || {}).find((v) => v && Object.hasOwn(v, 'step'))?.step || '';
    depSel.addEventListener('change', () => cb.onChangeDep(selectedStep, depSel.value));
    fDep.append(depSel);

    const actRow = el('div', '', 'studio-footer-sub');
    const addStepBtn = el('button', '+ 新增下游步骤', 'btn sm soft');
    addStepBtn.type = 'button';
    addStepBtn.addEventListener('click', () => cb.onAddDownstreamStep());
    const delBtn = el('button', '删除当前步骤', 'btn sm danger-soft');
    delBtn.type = 'button';
    delBtn.disabled = steps.length <= 1;
    delBtn.addEventListener('click', () => cb.onDeleteStep(idx));
    actRow.append(addStepBtn, delBtn);

    const copyBriefBtn = el('button', '📋 复制发给外部 AI 的微调指引（含源码行号）', 'btn sm soft');
    copyBriefBtn.type = 'button';
    copyBriefBtn.addEventListener('click', () => {
      const linked = (xray?.slots || []).filter((s) => linkedSlotIds.includes(s.id));
      const brief = cb.onBuildAiBrief(draftState.card, selectedStep, stepXray, linked, '');
      copyText(brief, copyBriefBtn);
    });

    editGrid.append(fId, fTool, fDep, actRow, copyBriefBtn);
    structAcc.body.append(editGrid);
    container.append(structAcc.details);
  }

  // ===== 平铺舒展的「AI 口播风格配方工作室」（v8 无套盒设计） =====
  function renderStyleStudio(container, draftState, activeSubTab, cb) {
    const presets = draftState.stylePresets || [];
    const active = presets.find((p) => p.id === draftState.scriptTone) || presets[0];
    if (!active) return;

    const studio = el('div', '', 'style-studio');
    makePickAttrs(studio, {
      type: 'AI 风格配方',
      label: active.name,
      value: `犀利 ${active.sharpness}/5 · 口语 ${active.colloquial}/5`,
      step: 'write_script',
      hint: active.tagline,
      json: active
    });

    const head = el('div', '', 'studio-header');
    head.append(el('h3', '口播风格配方 · 透明可调'));
    const headActs = el('div', '', 'studio-header-acts');
    const addBtn = el('button', '+ 新建', 'btn xs soft');
    addBtn.type = 'button';
    addBtn.addEventListener('click', () => cb.onAddStylePreset());
    const expBtn = el('button', '⤢', 'expand-ico');
    expBtn.type = 'button';
    expBtn.title = '宽屏打开风格配方工坊';
    expBtn.addEventListener('click', () => cb.openModal('style-workshop'));
    headActs.append(addBtn, expBtn);
    head.append(headActs);
    studio.append(head);

    // 2×2 风格质感卡片
    const grid = el('div', '', 'style-card-grid');
    presets.forEach((p) => {
      const isAct = p.id === active.id;
      const tile = el('button', '', `style-tile${isAct ? ' active' : ''}`);
      tile.type = 'button';
      const top = el('div', '', 'st-top');
      const name = el('span', '', 'st-name');
      name.append(el('i', '', 'st-dot'), document.createTextNode(p.name));
      top.append(name);
      if (isAct) top.append(el('span', '使用中', 'st-badge'));
      tile.append(top, el('span', p.tagline || '', 'st-desc'));
      tile.addEventListener('click', () => cb.onSelectStylePreset(p.id));
      grid.append(tile);
    });
    studio.append(grid);

    // 3 项清爽子页签
    const panel = el('div', '', 'recipe-panel');
    const tabs = el('div', '', 'recipe-tabs');
    [
      ['tone', '调性与示例'],
      ['recipe', '写法配方'],
      ['prompt', '完整指令']
    ].forEach(([k, label]) => {
      const b = el('button', label, activeSubTab === k ? 'active' : '');
      b.type = 'button';
      b.addEventListener('click', () => cb.onChangeStyleSubTab(k));
      tabs.append(b);
    });
    panel.append(tabs);

    if (activeSubTab === 'tone') {
      const quote = el('div', '', 'editorial-quote');
      quote.append(el('small', `开场示范 · ${active.name}`), el('p', active.sampleHook || ''));
      panel.append(quote);

      const meters = el('div', '', 'meter-list');
      const mkSlider = (label, field, minLbl, maxLbl) => {
        const item = el('div', '', 'meter-item');
        const top = el('div', '', 'meter-top');
        const valTag = el('span', `${active[field]}/5`, 'meter-val');
        top.append(el('span', label), valTag);
        const inp = document.createElement('input');
        inp.type = 'range';
        inp.min = '1';
        inp.max = '5';
        inp.step = '1';
        inp.value = String(active[field] || 3);
        inp.addEventListener('input', () => {
          valTag.textContent = `${inp.value}/5`;
          cb.onUpdateStyleField(active.id, field, Number(inp.value), false);
        });
        inp.addEventListener('change', () => cb.onUpdateStyleField(active.id, field, Number(inp.value), true));
        const sc = el('div', '', 'meter-scale');
        sc.append(el('span', minLbl), el('span', maxLbl));
        item.append(top, inp, sc);
        return item;
      };
      meters.append(
        mkSlider('观点犀利度', 'sharpness', '1 · 克制客观', '5 · 毒辣直给'),
        mkSlider('口语化程度', 'colloquial', '1 · 书面播报', '5 · 活人聊天')
      );
      panel.append(meters);
    } else if (activeSubTab === 'recipe') {
      const stack = el('div', '', 'recipe-fields-stack');
      const mkTa = (title, hint, field, rows) => {
        const blk = el('div', '', 'rf-block');
        const lbl = el('div', '', 'rf-label');
        lbl.append(el('strong', title), el('span', hint));
        const ta = document.createElement('textarea');
        ta.className = 'ctrl';
        ta.rows = rows;
        ta.value = active[field] || '';
        ta.addEventListener('change', () => cb.onUpdateStyleField(active.id, field, ta.value, true));
        blk.append(lbl, ta);
        return blk;
      };
      stack.append(
        mkTa('说话人设', '决定口吻与立场', 'persona', 2),
        mkTa('分镜节奏结构', '开头/事实/锐评怎么排', 'structure', 3),
        mkTa('表达红线与禁用词', 'AI 绝不能踩的雷', 'rules', 3)
      );
      panel.append(stack);
    } else {
      const blk = el('div', '', 'rf-block');
      const lbl = el('div', '', 'rf-label');
      lbl.append(el('strong', '底层 System Prompt 模板'), el('span', '直接喂给模型'));
      const ta = document.createElement('textarea');
      ta.className = 'ctrl mono';
      ta.rows = 6;
      ta.value = active.promptTemplate || '';
      ta.addEventListener('change', () => cb.onUpdateStyleField(active.id, 'promptTemplate', ta.value, true));
      blk.append(lbl, ta);
      panel.append(blk);
    }

    const foot = el('div', '', 'studio-footer');
    const runBtn = el('button', `▶ 用「${active.name}」试写一段`, 'btn primary');
    runBtn.type = 'button';
    runBtn.addEventListener('click', () => cb.onTestSelectedStep());
    foot.append(runBtn);
    panel.append(foot);

    studio.append(panel);
    container.append(studio);
  }

  // ===== 渠道 B · 运行期干预口配置面板 =====
  function renderGateChannel(container, state, cb) {
    const { draftState, selectedStep, stepMeta } = state;
    const gate = draftState.gates?.[selectedStep.id];
    if (!gate) {
      container.append(el('p', '该步骤暂未初始化运行期干预口。', 'opt-help'));
      return;
    }
    const title = stepMeta?.[selectedStep.id]?.title || selectedStep.id;

    const toggleCard = el('div', '', `gate-toggle-card${gate.enabled ? ' on' : ''}`);
    makePickAttrs(toggleCard, {
      type: '运行期干预口',
      label: `${title} · ${gate.label}`,
      value: gate.enabled ? '已开启' : '全自动直通',
      step: selectedStep.id,
      hint: '决定交付给运行台使用者后，这一步跑完是否暂停让使用者受控介入。',
      json: gate
    });
    const txt = el('div');
    txt.append(
      el('strong', gate.enabled ? `✋ 已开启：${gate.label}` : `⚡ 当前全自动直通（不打断使用者）`),
      el('p', gate.enabled
        ? `交付后，使用者跑完「${title}」会暂停并获得下方勾选的有界介入能力。`
        : `交付后，本步完成即直接流向下游；点击此处可为使用者留一个受控确认口。`)
    );
    const sw = el('button', gate.enabled ? '已开启' : '未开启', `opt-switch-btn ${gate.enabled ? 'pub' : 'fix'}`);
    sw.type = 'button';
    toggleCard.append(txt, sw);
    toggleCard.addEventListener('click', () => cb.onToggleGate(selectedStep.id));
    container.append(toggleCard);

    // 勾选允许的受控动作
    const permSec = el('div', '', 'recipe-fields-stack');
    const permHdr = el('div', '', 'gate-sec-lbl');
    permHdr.append(document.createTextNode('运行期允许使用者做的动作'), el('span', '严格有界，不破坏卡带契约'));
    permSec.append(permHdr);

    (gate.perms || []).forEach((p, idx) => {
      const row = el('label', '', 'perm-row');
      const info = el('div');
      info.append(el('strong', p.label), el('small', p.desc));
      const chk = document.createElement('input');
      chk.type = 'checkbox';
      chk.checked = Boolean(p.on);
      chk.disabled = !gate.enabled;
      chk.addEventListener('change', () => cb.onToggleGatePerm(selectedStep.id, idx, chk.checked));
      row.append(info, chk);
      permSec.append(row);
    });
    container.append(permSec);

    // 超时兜底策略
    const toBlk = el('div', '', 'field');
    toBlk.append(el('label', '使用者未操作时的兜底策略'));
    const toSel = document.createElement('select');
    toSel.className = 'ctrl';
    toSel.disabled = !gate.enabled;
    [
      '10 分钟无操作自动按规则继续',
      '一直等待使用者确认后再继续',
      '超时自动中止本次运行并留证',
      '自动流转（不停顿）'
    ].forEach((val) => {
      const o = el('option', val);
      o.value = val;
      toSel.append(o);
    });
    if (![...toSel.options].some((o) => o.value === gate.timeoutPolicy)) {
      const extra = el('option', gate.timeoutPolicy);
      extra.value = gate.timeoutPolicy;
      toSel.append(extra);
    }
    toSel.value = gate.timeoutPolicy;
    toSel.addEventListener('change', () => cb.onChangeGateTimeout(selectedStep.id, toSel.value));
    toBlk.append(toSel);
    container.append(toBlk);

    // 一键预览交付后运行台
    const mirrorBtn = el('button', '👁 预览交付后的运行台真实界面', 'btn primary');
    mirrorBtn.type = 'button';
    mirrorBtn.addEventListener('click', () => cb.openModal('runtime-mirror'));
    container.append(mirrorBtn);

    // 实时 intervention_gate 契约 JSON 预览
    const contract = {
      step_id: selectedStep.id,
      intervention_gate: {
        enabled: gate.enabled,
        label: gate.label,
        allowed_actions: (gate.perms || []).filter((p) => p.on).map((p) => p.key),
        timeout_policy: gate.timeoutPolicy
      }
    };
    const jsonDet = el('details', '', 'raw-json');
    jsonDet.open = true;
    jsonDet.append(
      el('summary', '契约声明预览（intervention_gate）'),
      el('pre', JSON.stringify(contract, null, 2))
    );
    container.append(jsonDet);
  }

  // ===== 底部单步试跑台（去拥挤、详情全宽卡片化、渠道 C 试跑反哺规则） =====
  function renderBottomDock(els, state, cb) {
    const { headLeft, historySelect, runBtn, body } = els;
    const { selectedStep, stepMeta, stepTests, activeTestIndex, testDetailIdx, testDetailView, testSourceFilter } = state;
    if (!selectedStep) {
      headLeft.replaceChildren(el('strong', '🧪 单步试跑台'));
      historySelect.classList.add('hidden');
      body.replaceChildren();
      return;
    }

    const meta = stepMeta?.[selectedStep.id] || {};
    const stepTitle = meta.title || selectedStep.id;
    const runs = stepTests?.[selectedStep.id] || [];
    const curRun = runs.length ? runs[Math.min(activeTestIndex || 0, runs.length - 1)] : null;

    headLeft.replaceChildren();
    headLeft.append(
      el('strong', `🧪 试跑台 · ${stepTitle}`),
      el('span', curRun ? `${curRun.time} · 产出 ${curRun.items.length} 条` : '尚未试跑', 'pill')
    );
    runBtn.textContent = meta.testBtn || '▶ 试跑这一步';

    if (runs.length) {
      historySelect.classList.remove('hidden');
      historySelect.replaceChildren();
      runs.forEach((r, idx) => {
        const opt = el('option', `#${runs.length - idx} · ${r.time} · ${r.summaryTag}`);
        opt.value = String(idx);
        historySelect.append(opt);
      });
      historySelect.value = String(Math.min(activeTestIndex || 0, runs.length - 1));
    } else {
      historySelect.classList.add('hidden');
    }

    body.replaceChildren();
    if (!curRun) {
      const empty = el('div', '', 'test-empty');
      const left = el('div');
      left.append(
        el('strong', `还没有「${stepTitle}」的试跑快照`),
        el('p', '点击右侧试跑按钮，立即用当前参数/规则/配方跑一遍本步；满意后再继续调或反哺写入规则。')
      );
      const goBtn = el('button', meta.testBtn || '▶ 立即试跑这一步', 'btn primary');
      goBtn.type = 'button';
      goBtn.addEventListener('click', () => cb.onTestSelectedStep());
      empty.append(left, goBtn);
      body.append(empty);
      return;
    }

    // 钻取单条详情时：隐藏 io-ribbon，整块全宽阅读卡片（v8 舒展排版）
    if (testDetailIdx !== null && curRun.items[testDetailIdx]) {
      renderInlineDetailView(body, curRun, testDetailIdx, testDetailView || 'card', selectedStep.id, cb);
      return;
    }

    // 列表模式：顶部单行连贯溯源条 + 全宽结果卡片
    const ribbon = el('div', '', 'io-ribbon');
    ribbon.append(el('span', '本轮输入', 'io-tag-lbl'));
    (curRun.inputs || []).forEach((inp) => {
      const isAct = testSourceFilter && testSourceFilter === inp.filterKey;
      const chip = el('span', inp.label, `io-chip${inp.filterKey ? ' clickable' : ''}${isAct ? ' active-filter' : ''}`);
      if (inp.filterKey) {
        chip.title = '点击按该来源筛选本轮试跑结果';
        chip.addEventListener('click', () => cb.onToggleTestSourceFilter(inp.filterKey));
      }
      ribbon.append(chip);
    });
    ribbon.append(
      el('span', '➔', 'io-arrow'),
      el('span', stepTitle, 'io-step-pill'),
      el('span', '➔', 'io-arrow'),
      el('span', `产出 ${curRun.items.length} 条`, 'io-out-count')
    );
    body.append(ribbon);

    const wrap = el('div', '', 'inline-results-wrap');
    curRun.items.forEach((item, idx) => {
      const dimmed = testSourceFilter && item.sourceKey && item.sourceKey !== testSourceFilter;
      const card = el('article', '', `result-card${item.noisy ? ' is-noisy' : ''}${dimmed ? ' dimmed' : ''}`);
      makePickAttrs(card, {
        type: '试跑结果',
        label: item.title,
        value: item.provenance,
        step: selectedStep.id,
        hint: item.snippet,
        json: item.raw || item
      });

      const top = el('div', '', 'rc-top');
      top.append(el('span', item.title, 'rc-title'), el('span', item.provenance, 'rc-prov'));
      card.append(top, el('p', item.snippet, 'rc-snippet'));

      const foot = el('div', '', 'rc-foot');
      foot.append(el('span', item.meta || ''), el('span', '点击查看完整阅读卡 / JSON →', 'rc-open-hint'));
      card.append(foot);

      // 渠道 C：试跑结果直接反哺写入永久规则（屏蔽词 / 加分词 / 发给 AI 调规则）
      if (item.feedback) {
        const fb = el('div', '', 'fb-strip');
        if (item.feedback.blockWord) {
          const b1 = el('button', `＋ 屏蔽「${item.feedback.blockWord}」`, 'fb-chip to-block');
          b1.type = 'button';
          b1.addEventListener('click', (ev) => {
            ev.stopPropagation();
            cb.onFeedbackToRule('block', item.feedback.blockWord, item);
          });
          fb.append(b1);
        }
        if (item.feedback.boostWord) {
          const b2 = el('button', `＋ 加分「${item.feedback.boostWord}」`, 'fb-chip to-boost');
          b2.type = 'button';
          b2.addEventListener('click', (ev) => {
            ev.stopPropagation();
            cb.onFeedbackToRule('boost', item.feedback.boostWord, item);
          });
          fb.append(b2);
        }
        const b3 = el('button', '🎯 发给 AI 调规则', 'fb-chip to-ai');
        b3.type = 'button';
        b3.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onSendItemToAi(item, selectedStep.id);
        });
        fb.append(b3);
        card.append(fb);
      }

      card.addEventListener('click', () => cb.onOpenTestDetail(idx));
      wrap.append(card);
    });
    body.append(wrap);
  }

  function renderInlineDetailView(container, run, idx, viewMode, stepId, cb, opts = {}) {
    const item = run.items[idx];
    const view = el('div', '', 'inline-detail-view');

    const bar = el('div', '', 'detail-toolbar');
    const left = el('div', '', 'dt-left');
    if (!opts.hideBack) {
      const backBtn = el('button', '← 返回列表', 'btn sm soft');
      backBtn.type = 'button';
      backBtn.addEventListener('click', () => cb.onCloseTestDetail());
      left.append(backBtn);
    }
    const pager = el('div', '', 'dt-nav-pager');
    const prevBtn = el('button', '‹');
    prevBtn.type = 'button';
    prevBtn.disabled = idx <= 0;
    prevBtn.addEventListener('click', () => cb.onOpenTestDetail(idx - 1));
    const nextBtn = el('button', '›');
    nextBtn.type = 'button';
    nextBtn.disabled = idx >= run.items.length - 1;
    nextBtn.addEventListener('click', () => cb.onOpenTestDetail(idx + 1));
    pager.append(prevBtn, el('span', `${idx + 1} / ${run.items.length}`), nextBtn);
    left.append(pager);

    const right = el('div', '', 'dt-right');
    const seg = el('div', '', 'seg');
    const bCard = el('button', '阅读卡片', viewMode === 'card' ? 'active' : '');
    bCard.type = 'button';
    bCard.addEventListener('click', () => cb.onSetTestDetailView('card'));
    const bJson = el('button', '原始 JSON', viewMode === 'json' ? 'active' : '');
    bJson.type = 'button';
    bJson.addEventListener('click', () => cb.onSetTestDetailView('json'));
    seg.append(bCard, bJson);
    const sendAiBtn = el('button', '🎯 发给 AI', 'btn sm soft');
    sendAiBtn.type = 'button';
    sendAiBtn.addEventListener('click', () => cb.onSendItemToAi(item, stepId));
    right.append(seg, sendAiBtn);
    bar.append(left, right);

    const scroll = el('div', '', 'detail-scroll');
    if (viewMode === 'json') {
      const shell = el('div', '', 'json-shell');
      const rawStr = JSON.stringify(item.raw || item, null, 2);
      const cpBtn = el('button', '复制 JSON', 'json-copy-float');
      cpBtn.type = 'button';
      cpBtn.addEventListener('click', () => copyText(rawStr, cpBtn));
      shell.append(cpBtn, el('pre', rawStr, 'raw-json-pre'));
      scroll.append(shell);
    } else {
      const ed = el('div', '', 'editorial-detail');
      const tRow = el('div', '', 'ed-title-row');
      tRow.append(el('h4', item.title, 'ed-title'), el('span', item.provenance, 'ed-prov-pill'));
      const mLine = el('div', '', 'ed-meta-line');
      if (item.meta) mLine.append(el('span', item.meta));
      if (item.url) {
        mLine.append(el('span', '·', 'ed-meta-dot'), el('span', item.url, 'ed-url'));
      }
      const box = el('div', item.fullText || item.snippet, 'ed-summary-box');
      ed.append(tRow, mLine, box);
      if (Array.isArray(item.tags) && item.tags.length) {
        const tWrap = el('div', '', 'ed-tags-row');
        item.tags.forEach((t) => tWrap.append(el('span', t, 'ed-tag')));
        ed.append(tWrap);
      }
      scroll.append(ed);
    }

    view.append(bar, scroll);
    container.append(view);
  }

  // ===== 独立浮层渲染总控（运行台视角 / 分支 / 设置 / 导出 / 宽屏工坊） =====
  function renderModal(boxEl, modalType, state, cb) {
    boxEl.className = 'modal-box';
    boxEl.replaceChildren();

    if (modalType === 'runtime-mirror') {
      boxEl.classList.add('wide');
      renderRuntimeMirrorModal(boxEl, state, cb);
    } else if (modalType === 'branches') {
      boxEl.classList.add('branch-modal');
      renderBranchesModal(boxEl, state, cb);
    } else if (modalType === 'settings') {
      boxEl.classList.add('settings-modal');
      renderSettingsModal(boxEl, state, cb);
    } else if (modalType === 'export') {
      renderExportModal(boxEl, state, cb);
    } else if (modalType === 'test-workbench') {
      boxEl.classList.add('wide');
      renderTestWorkbenchModal(boxEl, state, cb);
    } else if (modalType === 'style-workshop') {
      boxEl.classList.add('wide');
      renderStyleWorkshopModal(boxEl, state, cb);
    } else if (modalType === 'chat-expand') {
      boxEl.classList.add('wide');
      renderChatExpandModal(boxEl, state, cb);
    } else {
      renderQuickExpandModal(boxEl, modalType, state, cb);
    }
  }

  function buildModalHead(title, badgeText, onClose) {
    const head = el('div', '', 'modal-head');
    const h3 = el('h3', title);
    if (badgeText) h3.append(el('span', badgeText, 'pill'));
    const closeBtn = el('button', '×', 'close-x');
    closeBtn.type = 'button';
    closeBtn.addEventListener('click', onClose);
    head.append(h3, closeBtn);
    return head;
  }

  // ===== 1. 轻量「运行台视角」WYSIWYG 实时镜像（绝不搬整套运行实例，只真实映出使用者界面！） =====
  function renderRuntimeMirrorModal(boxEl, state, cb) {
    const { draftState, stepMeta } = state;
    const steps = draftState?.card?.steps || [];
    const inputs = draftState?.view_inputs || [];
    const openInputs = inputs.filter((i) => i.public);
    const lockedInputs = inputs.filter((i) => !i.public);
    const enabledGates = steps
      .map((s) => ({ step: s, gate: draftState.gates?.[s.id] }))
      .filter((x) => x.gate?.enabled);

    boxEl.append(buildModalHead(
      '👁 运行台视角 · 交付给使用者的真实界面镜像',
      `实时同步 · ${openInputs.length} 项开放 · ${enabledGates.length} 处干预口`,
      cb.closeModal
    ));

    const body = el('div', '', 'modal-body');
    const frame = el('div', '', 'mirror-frame');

    const chrome = el('div', '', 'mirror-chrome');
    const dots = el('div', '', 'mirror-dots');
    dots.append(el('i'), el('i'), el('i'), el('strong', `CartridgeFlow 运行台 · ${draftState.card.title || draftState.card.id}`, 'mirror-win-title'));
    chrome.append(dots, el('span', '使用者视角（无内部配方、无源码、仅见公开项）', 'pill'));
    frame.append(chrome);

    const mb = el('div', '', 'mirror-body');

    // 线性进度条 + 标出作者开启的干预口
    const stepper = el('div', '', 'mirror-stepper');
    steps.forEach((s, idx) => {
      const m = stepMeta?.[s.id] || {};
      const stEl = el('div', '', 'ms-step');
      stEl.append(el('span', String(idx + 1).padStart(2, '0'), 'wc-num'), document.createTextNode(m.title || s.id));
      stepper.append(stEl);
      if (idx < steps.length - 1) {
        const conn = el('div', '', 'ms-conn');
        const g = draftState.gates?.[s.id];
        if (g?.enabled) conn.append(el('span', `✋ ${g.label}`, 'ms-gate'));
        stepper.append(conn);
      }
    });
    mb.append(stepper);

    const cols = el('div', '', 'mirror-cols');

    // 左栏：使用者真正填的极简表单
    const formCard = el('div', '', 'mirror-card');
    formCard.append(el('h4', '使用者开跑前看到的选项'));
    if (!openInputs.length) {
      formCard.append(el('div', '当前所有参数都被作者锁死，使用者打开即可「一键运行」，无需填任何表单！', 'mirror-locked-bar'));
    } else {
      openInputs.forEach((inp) => {
        const f = el('div', '', 'field');
        f.append(el('label', inp.label || inp.key));
        if (Array.isArray(inp.choices) && inp.choices.length) {
          const sel = document.createElement('select');
          sel.className = 'ctrl';
          inp.choices.forEach((c) => {
            const o = el('option', String(c));
            o.value = String(c);
            sel.append(o);
          });
          sel.value = String(inp.default ?? inp.choices[0]);
          f.append(sel);
        } else {
          const input = document.createElement('input');
          input.className = 'ctrl';
          input.value = String(inp.default ?? '');
          f.append(input);
        }
        formCard.append(f);
      });
    }
    if (lockedInputs.length) {
      formCard.append(el(
        'div',
        `🔒 已由作者锁死（运行台隐藏）：${lockedInputs.map((i) => `${i.label || i.key}=${i.default}`).join(' · ')}`,
        'mirror-locked-bar'
      ));
    }
    const fakeRun = el('button', '▶ 开始运行卡带（镜像预览）', 'btn primary');
    fakeRun.type = 'button';
    fakeRun.addEventListener('click', () => cb.showToast('这是运行台视角镜像；真实运行请打开独立桌面端 relay-runtime'));
    formCard.append(fakeRun);

    // 右栏：运行期将会弹出的干预口卡片预览
    const gateCard = el('div', '', 'mirror-card');
    gateCard.append(el('h4', `运行期暂停干预口（已开启 ${enabledGates.length} 处）`));
    if (!enabledGates.length) {
      gateCard.append(el('div', '当前全流程直通：使用者点击运行后无需中途介入，直接等待最终产物与可核验回执。', 'mirror-locked-bar'));
    } else {
      enabledGates.forEach(({ step, gate }) => {
        const gBox = el('div', '', 'opt-card');
        const activePerms = (gate.perms || []).filter((p) => p.on);
        gBox.append(
          el('strong', `✋ ${stepMeta?.[step.id]?.title || step.id} 完成后暂停 · ${gate.label}`),
          el('p', activePerms.length
            ? `使用者可执行：${activePerms.map((p) => p.label).join('；')}`
            : '仅人工确认放行，不可修改内容。', 'opt-help'),
          el('div', `兜底策略：${gate.timeoutPolicy}`, 'pill')
        );
        gateCard.append(gBox);
      });
    }

    cols.append(formCard, gateCard);
    mb.append(cols);
    frame.append(mb);
    body.append(frame);
    boxEl.append(body);

    const foot = el('div', '', 'modal-foot');
    foot.append(
      el('span', '在画布点击「开放/锁死」或连线「✋ 干预口」，此视角立即同步更新。', 'opt-help'),
      (() => {
        const btn = el('button', '返回设计台继续打磨', 'btn primary');
        btn.type = 'button';
        btn.addEventListener('click', cb.closeModal);
        return btn;
      })()
    );
    boxEl.append(foot);
  }

  // ===== 2. Figma 风格版本分支与无损回滚浮层 =====
  function renderBranchesModal(boxEl, state, cb) {
    const store = state.branchStore;
    if (!store) return;
    const viewingId = state.viewingBranchId || store.activeBranchId;
    const viewingBranch = store.branches.find((b) => b.id === viewingId) || store.branches[0];

    boxEl.append(buildModalHead('🌿 版本分支与无损回滚（Figma 风格）', `${store.branches.length} 条分支`, cb.closeModal));

    const body = el('div', '', 'modal-body no-pad');
    const split = el('div', '', 'split-pane-modal');

    const left = el('div', '', 'branch-sidebar');
    const bsHead = el('div', '', 'bs-head');
    const newBrBtn = el('button', '+ 从当前新建实验分支', 'btn sm primary');
    newBrBtn.type = 'button';
    newBrBtn.addEventListener('click', () => cb.onCreateBranch());
    bsHead.append(el('strong', '分支列表'), newBrBtn);

    const bsList = el('div', '', 'bs-list');
    store.branches.forEach((b) => {
      const item = el('button', '', `br-item${b.id === viewingBranch.id ? ' viewing' : ''}${b.isMain ? '' : ' is-fork'}`);
      item.type = 'button';
      const top = el('div', '', 'br-item-top');
      top.append(
        el('span', `${b.isMain ? '🌿' : '↳'} ${b.name}`),
        b.id === store.activeBranchId ? el('span', '当前', 'pill') : el('span', `${b.commits.length} 版`, 'muted')
      );
      const meta = el('div', '', 'br-item-meta');
      meta.append(el('span', b.createdBy || ''), el('span', b.createdAt || ''));
      item.append(top, meta);
      item.addEventListener('click', () => cb.onViewBranch(b.id));
      bsList.append(item);
    });
    left.append(bsHead, bsList);

    const right = el('div', '', 'timeline-pane');
    const topBar = el('div', '', 'tl-branch-bar');
    const info = el('div');
    info.append(
      el('strong', `${viewingBranch.isMain ? '主线分支' : '实验分支'}：${viewingBranch.name}`),
      el('div', viewingBranch.parentBranch ? `分叉自 ${viewingBranch.parentBranch} (${viewingBranch.parentCommitId})` : '主交付基线', 'opt-help')
    );
    const barActs = el('div', '', 'top-right');
    const snapBtn = el('button', '📸 手动存快照', 'btn sm soft');
    snapBtn.type = 'button';
    snapBtn.addEventListener('click', () => cb.onManualSnapshot());
    barActs.append(snapBtn);
    if (!viewingBranch.isMain) {
      const mergeBtn = el('button', '⤝ 合并回 main', 'btn sm primary');
      mergeBtn.type = 'button';
      mergeBtn.addEventListener('click', () => cb.onMergeBranchToMain(viewingBranch.id));
      barActs.append(mergeBtn);
    }
    topBar.append(info, barActs);
    right.append(topBar);

    const list = el('div', '', 'tl-list');
    (viewingBranch.commits || []).forEach((c) => {
      const isCur = viewingBranch.id === store.activeBranchId && c.id === store.activeCommitId;
      const card = el('div', '', `commit-card${isCur ? ' is-current' : ''}`);
      card.append(el('span', '', 'commit-node'));
      const top = el('div', '', 'commit-top');
      const leftMeta = el('div', '', 'top-left');
      leftMeta.append(
        el('span', c.id, 'branch-ver-tag'),
        el('strong', c.title),
        el('span', c.actor, `actor-tag ${c.actorKind || ''}`)
      );
      const rightMeta = el('div', '', 'top-right');
      rightMeta.append(el('span', c.time, 'opt-help'));
      if (!isCur) {
        const rb = el('button', '↺ 恢复到此版本', 'btn xs soft');
        rb.type = 'button';
        rb.addEventListener('click', () => cb.onRollbackCommit(viewingBranch.id, c.id));
        rightMeta.append(rb);
      } else {
        rightMeta.append(el('span', '当前画布', 'pill'));
      }
      top.append(leftMeta, rightMeta);
      card.append(top);
      if (Array.isArray(c.changes) && c.changes.length) {
        const diff = el('div', '', 'commit-diff-list');
        c.changes.forEach((ch) => diff.append(el('span', ch, 'diff-chip')));
        card.append(diff);
      }
      list.append(card);
    });
    right.append(list);

    split.append(left, right);
    body.append(split);
    boxEl.append(body);
  }

  // ===== 3. 双栏设置浮层（大模型中转站 / 真实外部 MCP 联动 / 外观排版 / 版本策略） =====
  function renderSettingsModal(boxEl, state, cb) {
    const { settings, settingsTab, providerPresets, agentStatus } = state;
    const activeTab = settingsTab || 'llm';

    boxEl.append(buildModalHead('⚙ 设计台设置', '即时生效并保存在本机', cb.closeModal));

    const body = el('div', '', 'modal-body no-pad');
    const split = el('div', '', 'split-pane-modal');

    const nav = el('nav', '', 'sp-nav');
    nav.append(el('div', 'AI 与外部协同', 'sp-nav-group'));
    [
      ['llm', '🤖 大模型与中转站'],
      ['mcp', '🔌 外部 Agent MCP']
    ].forEach(([k, label]) => {
      const b = el('button', label, `sp-nav-btn${activeTab === k ? ' active' : ''}`);
      b.type = 'button';
      b.addEventListener('click', () => cb.onSetSettingsTab(k));
      nav.append(b);
    });
    nav.append(el('div', '工作区偏好', 'sp-nav-group'));
    [
      ['appearance', '🎨 外观与排版'],
      ['policy', '🌿 分支与试跑策略']
    ].forEach(([k, label]) => {
      const b = el('button', label, `sp-nav-btn${activeTab === k ? ' active' : ''}`);
      b.type = 'button';
      b.addEventListener('click', () => cb.onSetSettingsTab(k));
      nav.append(b);
    });

    const content = el('div', '', 'sp-content');

    if (activeTab === 'llm') {
      content.append(
        el('h4', '大模型接口与中转站配置', 'sp-section-title'),
        el('p', '支持 OpenAI 兼容中转站（OneAPI / NewAPI）、DeepSeek、Anthropic、本地 Ollama 或自定义网关。未填写 API Key 时左侧 DSH 管家使用本机零延迟规则引擎。', 'sp-section-desc')
      );

      const pCard = el('div', '', 'set-card');
      pCard.append(el('h4', '1. 选择服务商 / 中转协议预设'));
      const pGrid = el('div', '', 'provider-grid');
      Object.entries(providerPresets || {}).forEach(([k, p]) => {
        const b = el('button', '', `provider-card${settings.provider === k ? ' active' : ''}`);
        b.type = 'button';
        b.append(el('strong', p.name), el('span', p.sub));
        b.addEventListener('click', () => cb.onSelectProviderPreset(k));
        pGrid.append(b);
      });
      pCard.append(pGrid);
      content.append(pCard);

      const cCard = el('div', '', 'set-card');
      cCard.append(el('h4', '2. 接口地址、密钥与模型 ID'));
      const fg = el('div', '', 'field-grid');

      const fProto = el('div', '', 'field');
      fProto.append(el('label', '请求协议'));
      const protoSel = document.createElement('select');
      protoSel.className = 'ctrl';
      [['openai_chat', 'OpenAI Chat Completions (/chat/completions)'], ['anthropic', 'Anthropic Messages (/messages)']].forEach(([v, l]) => {
        const o = el('option', l);
        o.value = v;
        protoSel.append(o);
      });
      protoSel.value = settings.protocol || 'openai_chat';
      protoSel.addEventListener('change', () => cb.onUpdateSetting('protocol', protoSel.value));
      fProto.append(protoSel);

      const fModel = el('div', '', 'field');
      fModel.append(el('label', '模型 ID（可手填任意中转模型名）'));
      const modelIn = document.createElement('input');
      modelIn.className = 'ctrl';
      modelIn.value = settings.model || '';
      modelIn.addEventListener('change', () => cb.onUpdateSetting('model', modelIn.value.trim()));
      const chips = el('div', '', 'chip-row');
      (providerPresets?.[settings.provider]?.models || []).forEach((m) => {
        const mc = el('button', m, `mini-chip${settings.model === m ? ' active' : ''}`);
        mc.type = 'button';
        mc.addEventListener('click', () => cb.onUpdateSetting('model', m, true));
        chips.append(mc);
      });
      fModel.append(modelIn, chips);

      const fUrl = el('div', '', 'field full');
      fUrl.append(el('label', 'Base URL（中转站地址，含 /v1）'));
      const urlIn = document.createElement('input');
      urlIn.className = 'ctrl';
      urlIn.value = settings.baseUrl || '';
      urlIn.placeholder = '例如 https://api.your-relay.com/v1';
      urlIn.addEventListener('change', () => cb.onUpdateSetting('baseUrl', urlIn.value.trim()));
      fUrl.append(urlIn);

      const fKey = el('div', '', 'field full');
      fKey.append(el('label', 'API Key（仅保存在本机浏览器存储）'));
      const keyRow = el('div', '', 'input-group');
      const keyIn = document.createElement('input');
      keyIn.className = 'ctrl';
      keyIn.type = settings.showApiKey ? 'text' : 'password';
      keyIn.value = settings.apiKey || '';
      keyIn.placeholder = 'sk-...';
      keyIn.addEventListener('change', () => cb.onUpdateSetting('apiKey', keyIn.value.trim()));
      const eyeBtn = el('button', settings.showApiKey ? '隐藏' : '显示', 'btn sm soft');
      eyeBtn.type = 'button';
      eyeBtn.addEventListener('click', () => cb.onUpdateSetting('showApiKey', !settings.showApiKey, true));
      keyRow.append(keyIn, eyeBtn);
      fKey.append(keyRow);

      fg.append(fProto, fModel, fUrl, fKey);
      cCard.append(fg);

      const ping = el('div', '', 'ping-bar');
      ping.append(
        el('span', settings.pingState?.text || '未检测', 'opt-help'),
        (() => {
          const btn = el('button', '测试中转连通性', 'btn sm primary');
          btn.type = 'button';
          btn.addEventListener('click', () => cb.onTestLlmConnection());
          return btn;
        })()
      );
      cCard.append(ping);
      content.append(cCard);

      const advCard = el('div', '', 'set-card');
      advCard.append(el('h4', '3. 超时、温度与自定义请求头'));
      const afg = el('div', '', 'field-grid');
      const mkNum = (lbl, key, stepVal) => {
        const f = el('div', '', 'field');
        f.append(el('label', lbl));
        const inp = document.createElement('input');
        inp.type = 'number';
        inp.step = stepVal || '1';
        inp.className = 'ctrl';
        inp.value = String(settings[key] ?? '');
        inp.addEventListener('change', () => cb.onUpdateSetting(key, Number(inp.value)));
        f.append(inp);
        return f;
      };
      afg.append(
        mkNum('请求超时（秒）', 'timeoutSec', '1'),
        mkNum('采样温度（0 ~ 1.5）', 'temperature', '0.05')
      );
      const fHdr = el('div', '', 'field full');
      fHdr.append(el('label', '自定义 HTTP Headers（JSON）'));
      const hdrTa = document.createElement('textarea');
      hdrTa.className = 'ctrl mono';
      hdrTa.rows = 3;
      hdrTa.value = settings.customHeaders || '{}';
      hdrTa.addEventListener('change', () => cb.onUpdateSetting('customHeaders', hdrTa.value));
      fHdr.append(hdrTa);
      afg.append(fHdr);
      advCard.append(afg);
      content.append(advCard);
    } else if (activeTab === 'mcp') {
      content.append(
        el('h4', '外部 Agent MCP 实时桥接中心（C3c）', 'sp-section-title'),
        el('p', '粘贴下方真实 MCP 配置到 Claude Desktop / Cursor / Codex，外部 AI 的每次改槽与打包都会实时同步到左侧联动流与当前画布。', 'sp-section-desc')
      );
      const hubHost = el('div', '', 'set-card');
      renderAgentHub(hubHost, agentStatus || { connected: false, mcp_config: {}, agent: {} });
      content.append(hubHost);
    } else if (activeTab === 'appearance') {
      content.append(
        el('h4', '外观主题与排版密度', 'sp-section-title'),
        el('p', '切换主题、字体与画布网格，即时生效。', 'sp-section-desc')
      );
      const tCard = el('div', '', 'set-card');
      tCard.append(el('h4', '界面主题'));
      const tGrid = el('div', '', 'theme-cards');
      [
        ['warm', '暖纸编辑风', '#f5f5f3', '#f9f9f7'],
        ['pure', '纯白极简', '#fcfcfd', '#f7f8fa'],
        ['dark', '深邃夜间', '#1e2028', '#181920']
      ].forEach(([id, name, c1, c2]) => {
        const b = el('button', '', `theme-card${settings.theme === id ? ' active' : ''}`);
        b.type = 'button';
        const sw = el('div', '', 'theme-swatch');
        const s1 = el('div'); s1.style.background = c1;
        const s2 = el('div'); s2.style.background = c2;
        sw.append(s1, s2);
        b.append(sw, el('strong', name));
        b.addEventListener('click', () => cb.onUpdateSetting('theme', id, true));
        tGrid.append(b);
      });
      tCard.append(tGrid);

      const gridRow = el('label', '', 'switch-row');
      const gInfo = el('div');
      gInfo.append(el('strong', '画布点阵网格'), el('small', '关闭后画布呈纯色暖纸底'));
      const gChk = document.createElement('input');
      gChk.type = 'checkbox';
      gChk.checked = settings.showCanvasGrid !== false;
      gChk.addEventListener('change', () => cb.onUpdateSetting('showCanvasGrid', gChk.checked, true));
      gridRow.append(gInfo, gChk);
      tCard.append(gridRow);

      const szField = el('div', '', 'field');
      szField.append(el('label', '基础字号'));
      const szSel = document.createElement('select');
      szSel.className = 'ctrl';
      [['12px', '紧凑 12px'], ['13px', '标准 13px（推荐）'], ['14px', '舒展 14px']].forEach(([v, l]) => {
        const o = el('option', l); o.value = v; szSel.append(o);
      });
      szSel.value = settings.fontSize || '13px';
      szSel.addEventListener('change', () => cb.onUpdateSetting('fontSize', szSel.value, true));
      szField.append(szSel);
      tCard.append(szField);

      content.append(tCard);
    } else {
      content.append(
        el('h4', '分支保护与单步试跑策略', 'sp-section-title'),
        el('p', '控制 AI 改动是否自动分叉快照，确保主线底稿随时可一键回滚。', 'sp-section-desc')
      );
      const pCard = el('div', '', 'set-card');
      const sw1 = el('label', '', 'switch-row');
      const d1 = el('div');
      d1.append(el('strong', 'AI 改稿前自动留存快照'), el('small', 'DSH 管家与外部 MCP 改动前自动记录分支节点'));
      const c1 = document.createElement('input');
      c1.type = 'checkbox';
      c1.checked = settings.autoBranchOnAi !== false;
      c1.addEventListener('change', () => cb.onUpdateSetting('autoBranchOnAi', c1.checked, true));
      sw1.append(d1, c1);
      pCard.append(sw1);
      content.append(pCard);
    }

    split.append(nav, content);
    body.append(split);
    boxEl.append(body);
  }

  // ===== 4. 校验与打包导出浮层（直连真实 C1 校验 + C2a 整包导出） =====
  function renderExportModal(boxEl, state, cb) {
    const { draftState, lastValidation, lastExport } = state;
    boxEl.append(buildModalHead('📦 校验并打包导出便携卡带包（relay.package/1）', 'C1 + C2a 真实校验', cb.closeModal));

    const body = el('div', '', 'modal-body');

    const metaCard = el('div', '', 'set-card');
    metaCard.append(el('h4', '1. 交付元信息'));
    const fg = el('div', '', 'field-grid');

    const fTitle = el('div', '', 'field');
    fTitle.append(el('label', '卡带显示标题'));
    const tIn = document.createElement('input');
    tIn.id = 'modal-draft-title';
    tIn.className = 'ctrl';
    tIn.value = draftState.card.title || '';
    tIn.addEventListener('input', () => cb.onUpdateDraftMeta({ title: tIn.value }));
    fTitle.append(tIn);

    const fDir = el('div', '', 'field');
    fDir.append(el('label', '导出目录名（英文 / 数字 / 短横线）'));
    const dIn = document.createElement('input');
    dIn.id = 'modal-draft-export-name';
    dIn.className = 'ctrl';
    dIn.value = draftState.export_name || '';
    dIn.addEventListener('input', () => cb.onUpdateDraftMeta({ exportName: dIn.value }));
    fDir.append(dIn);

    const fNote = el('div', '', 'field full');
    fNote.append(el('label', '实例管家关注点（可选，写入交付包但不扩大运行权限）'));
    const nTa = document.createElement('textarea');
    nTa.id = 'modal-draft-steward-note';
    nTa.className = 'ctrl';
    nTa.rows = 2;
    nTa.value = draftState.steward_note || '';
    nTa.placeholder = '例如：提醒使用者留意 RSS 超时或份数超限';
    nTa.addEventListener('input', () => cb.onUpdateDraftMeta({ stewardNote: nTa.value }));
    fNote.append(nTa);

    fg.append(fTitle, fDir, fNote);
    metaCard.append(fg);
    body.append(metaCard);

    const openCnt = (draftState.view_inputs || []).filter((i) => i.public).length;
    const gateCnt = Object.values(draftState.gates || {}).filter((g) => g.enabled).length;
    const sumBar = el('div', `当前草稿包含 ${(draftState.card.steps || []).length} 个步骤 · ${openCnt}/${(draftState.view_inputs || []).length} 项公开给运行台 · ${gateCnt} 处运行期干预口`, 'mirror-locked-bar');
    body.append(sumBar);

    const valBox = el('div', '', 'result-card hidden');
    valBox.id = 'modal-val-box';
    const expBox = el('div', '', 'result-card hidden');
    expBox.id = 'modal-export-box';
    if (lastValidation) renderValidationResult(valBox, lastValidation);
    if (lastExport) renderExportResult(expBox, Boolean(lastExport.ok), lastExport.data || lastExport.error);
    body.append(valBox, expBox);

    boxEl.append(body);

    const foot = el('div', '', 'modal-foot');
    const resetBtn = el('button', '↺ 重置为初始底稿', 'btn sm soft');
    resetBtn.type = 'button';
    resetBtn.addEventListener('click', () => cb.onResetDraft());

    const rightActs = el('div', '', 'top-right');
    const valBtn = el('button', '1. C1 规则校验', 'btn');
    valBtn.type = 'button';
    valBtn.addEventListener('click', () => cb.onRunValidate(valBox));
    const expBtn = el('button', '2. 校验并打包导出', 'btn primary');
    expBtn.type = 'button';
    expBtn.addEventListener('click', () => cb.onRunExport(valBox, expBox));
    rightActs.append(valBtn, expBtn);

    foot.append(resetBtn, rightActs);
    boxEl.append(foot);
  }

  // ===== 5. 宽屏三栏试跑对比工作台（⤢） =====
  function renderTestWorkbenchModal(boxEl, state, cb) {
    const { selectedStep, stepMeta, stepTests, activeTestIndex, testDetailIdx, testDetailView } = state;
    const title = stepMeta?.[selectedStep?.id]?.title || selectedStep?.id || '当前步骤';
    const runs = stepTests?.[selectedStep?.id] || [];
    const curIdx = Math.min(activeTestIndex || 0, Math.max(0, runs.length - 1));
    const curRun = runs[curIdx] || null;

    boxEl.append(buildModalHead(`🧪 宽屏三栏试跑对比 · ${title}`, `${runs.length} 次历史快照`, cb.closeModal));
    const body = el('div', '', 'modal-body no-pad');

    if (!curRun) {
      const empty = el('div', '', 'test-empty');
      empty.append(el('strong', '暂无试跑快照，先跑一次即可三栏对比。'));
      body.append(empty);
      boxEl.append(body);
      return;
    }

    const wb = el('div', '', 'modal-test-workbench');

    // 左栏：历史快照
    const rail = el('div', '', 'modal-history-rail');
    rail.append(el('div', `试跑历史 (${runs.length})`, 'th-head'));
    const thList = el('div', '', 'th-list');
    runs.forEach((r, i) => {
      const item = el('button', '', `th-item${i === curIdx ? ' active' : ''}`);
      item.type = 'button';
      const top = el('div', '', 'th-item-top');
      top.append(el('span', `#${runs.length - i}`), el('span', r.time));
      item.append(top, el('div', r.summaryTag, 'th-item-sub'));
      item.addEventListener('click', () => cb.onSelectTestRunIndex(i, true));
      thList.append(item);
    });
    rail.append(thList);

    // 中栏：结果列表
    const mid = el('div', '', 'inline-results-wrap');
    const selItemIdx = testDetailIdx !== null && curRun.items[testDetailIdx] ? testDetailIdx : 0;
    curRun.items.forEach((it, idx) => {
      const card = el('article', '', `result-card${idx === selItemIdx ? ' selected' : ''}`);
      const top = el('div', '', 'rc-top');
      top.append(el('span', it.title, 'rc-title'), el('span', it.provenance, 'rc-prov'));
      card.append(top, el('p', it.snippet, 'rc-snippet'));
      card.addEventListener('click', () => cb.onOpenTestDetail(idx, true));
      mid.append(card);
    });

    // 右栏：阅读卡片 / 原始 JSON
    const right = el('div', '', 'modal-detail-col');
    renderInlineDetailView(right, curRun, selItemIdx, testDetailView || 'card', selectedStep.id, cb, { hideBack: true });

    wb.append(rail, mid, right);
    body.append(wb);
    boxEl.append(body);
  }

  // ===== 6. 宽屏风格配方工坊（⤢） =====
  function renderStyleWorkshopModal(boxEl, state, cb) {
    const { draftState } = state;
    const presets = draftState.stylePresets || [];
    const active = presets.find((p) => p.id === draftState.scriptTone) || presets[0];

    boxEl.append(buildModalHead('🎙 AI 口播风格配方宽屏工坊', `${presets.length} 套透明配方`, cb.closeModal));
    const body = el('div', '', 'modal-body no-pad');
    const grid = el('div', '', 'tone-workshop-grid');

    const left = el('div', '', 'tw-left');
    presets.forEach((p) => {
      const card = el('button', '', `tw-preset-card${p.id === active.id ? ' active' : ''}`);
      card.type = 'button';
      const top = el('strong', p.name);
      if (p.id === active.id) top.append(el('span', '当前', 'pill'));
      card.append(top, el('small', p.tagline || ''));
      card.addEventListener('click', () => cb.onSelectStylePreset(p.id, true));
      left.append(card);
    });
    const addBtn = el('button', '+ 新建一套自定义风格', 'btn sm primary');
    addBtn.type = 'button';
    addBtn.addEventListener('click', () => cb.onAddStylePreset(true));
    left.append(addBtn);

    const right = el('div', '', 'tw-right');
    if (active) {
      const mkField = (label, field, rows, mono) => {
        const blk = el('div', '', 'field');
        blk.append(el('label', label));
        const ta = document.createElement(rows === 1 ? 'input' : 'textarea');
        ta.className = `ctrl${mono ? ' mono' : ''}`;
        if (rows > 1) ta.rows = rows;
        ta.value = active[field] || '';
        ta.addEventListener('change', () => cb.onUpdateStyleField(active.id, field, ta.value, true));
        blk.append(ta);
        return blk;
      };
      right.append(
        mkField('风格一句话定位', 'tagline', 1, false),
        mkField('开场钩子示例', 'sampleHook', 2, false),
        mkField('说话人设', 'persona', 2, false),
        mkField('分镜节奏结构', 'structure', 3, false),
        mkField('表达红线与禁用词', 'rules', 3, false),
        mkField('底层 System Prompt 模板', 'promptTemplate', 4, true)
      );
    }

    grid.append(left, right);
    body.append(grid);
    boxEl.append(body);
  }

  function renderChatExpandModal(boxEl, state, cb) {
    boxEl.append(buildModalHead('💬 DSH 管家与外部 MCP 实时联动全景日志', `${(state.chatMessages || []).length} 条记录`, cb.closeModal));
    const body = el('div', '', 'modal-body');
    (state.chatMessages || []).forEach((m) => {
      const card = el('div', '', `chat-msg ${m.cls || ''}`);
      const meta = el('div', '', 'chat-meta');
      meta.append(el('strong', m.sender), el('span', m.time || ''));
      card.append(meta, el('div', m.text));
      body.append(card);
    });
    boxEl.append(body);
  }

  function renderQuickExpandModal(boxEl, modalType, state, cb) {
    const titleMap = {
      'options-expand': '可配选项全景边界表（开放 / 锁死）',
      'feeds-expand': '订阅频道与权重管理',
      'skins-expand': '动效皮肤插槽画廊'
    };
    boxEl.append(buildModalHead(titleMap[modalType] || '宽屏编辑', '', cb.closeModal));
    const body = el('div', '', 'modal-body');
    if (modalType === 'options-expand') {
      renderDraftInputs(body, state.draftState, cb.onMutateDraft);
    } else {
      renderRightRail(body, { ...state, rightTab: 'design' }, cb);
    }
    boxEl.append(body);
  }

  // ===== 向后兼容的基础渲染函数（供旧测试/内部复用） =====
  function renderDraftInputs(container, draftState, onMutate) {
    container.replaceChildren();
    if (!draftState?.view_inputs?.length) {
      container.append(el('p', '当前卡带无输入参数。', 'opt-help'));
      return;
    }
    draftState.view_inputs.forEach((inp, idx) => {
      const card = el('div', '', 'opt-card');
      const head = el('div', '', 'opt-top');
      head.append(el('strong', inp.key));
      const chkWrap = el('label', '', 'draft-check');
      const chk = document.createElement('input');
      chk.type = 'checkbox';
      chk.checked = Boolean(inp.public);
      const tag = el('span', inp.public ? '公开给运行台' : '作者锁定固定值', `opt-switch-btn ${inp.public ? 'pub' : 'fix'}`);
      chk.addEventListener('change', () => {
        draftState.view_inputs[idx].public = chk.checked;
        tag.textContent = chk.checked ? '公开给运行台' : '作者锁定固定值';
        tag.className = `opt-switch-btn ${chk.checked ? 'pub' : 'fix'}`;
        if (onMutate) onMutate();
      });
      chkWrap.append(chk, tag);
      head.append(chkWrap);

      const row = el('div', '', 'field-grid');
      const lblIn = document.createElement('input');
      lblIn.className = 'ctrl';
      lblIn.value = inp.label || '';
      lblIn.placeholder = '显示名称';
      lblIn.addEventListener('input', () => {
        draftState.view_inputs[idx].label = lblIn.value;
        if (onMutate) onMutate();
      });
      const defIn = document.createElement('input');
      defIn.className = 'ctrl';
      defIn.value = inp.default ?? '';
      defIn.placeholder = '默认值';
      defIn.addEventListener('input', () => {
        draftState.view_inputs[idx].default = defIn.value;
        if (onMutate) onMutate();
      });
      row.append(lblIn, defIn);
      card.append(head, row);
      if (Array.isArray(inp.choices) && inp.choices.length) {
        card.append(el('div', `可选枚举：${inp.choices.join(' · ')}`, 'opt-help'));
      }
      container.append(card);
    });
  }

  function renderValidationResult(box, res) {
    box.classList.remove('hidden');
    box.classList.toggle('is-ok', res.valid === true);
    box.classList.toggle('is-err', res.valid !== true);
    box.replaceChildren();
    if (res.valid === true) {
      box.append(
        el('strong', '✓ C1 规则与公开视图校验通过'),
        el('div', `拓扑顺序：${(res.plan || []).join(' → ')}`),
        el('div', `卡带指纹：${(res.digest || '').slice(0, 29)}…`, 'mono-break')
      );
    } else {
      box.append(
        el('strong', `✗ 校验拦截（${res.error?.code || 'draft.invalid'}）`),
        el('div', res.error?.message || '草稿未通过规则检查')
      );
    }
  }

  function renderExportResult(box, ok, dataOrErr) {
    box.classList.remove('hidden', 'is-ok', 'is-err');
    box.classList.add(ok ? 'is-ok' : 'is-err');
    if (ok) {
      box.replaceChildren(
        el('strong', '✓ 已导出便携目录卡带包（C2a 整包复验通过）'),
        el('div', `目录名：${dataOrErr.folder_name}`),
        el('div', `整包摘要：${dataOrErr.package_digest}`, 'mono-break'),
        el('div', `输出路径：${dataOrErr.export_dir}`, 'mono-break'),
        el('div', `包含文件（${(dataOrErr.files || []).length} 个）：${(dataOrErr.files || []).join('、')}`)
      );
    } else {
      box.replaceChildren(
        el('strong', `✗ 导出失败（${dataOrErr?.code || 'input.invalid'}）`),
        el('div', dataOrErr?.message || '请先修正草稿校验错误再导出。')
      );
    }
  }

  function renderAgentHub(container, status) {
    container.replaceChildren();
    const connected = Boolean(status?.connected);
    const agent = status?.agent || {};

    const banner = el('div', '', `agent-status-banner ${connected ? 'is-online' : 'is-idle'}`);
    banner.append(
      el('strong', connected ? `● 外部 Agent 已连接（${agent.client_name || 'MCP Agent'}）` : '○ 等待外部 AI Agent 通过 MCP 接入'),
      el('div', connected
        ? `最近调用：${agent.last_tool || '-'} · ${agent.last_summary || ''}`
        : '任意外部 Agent 接入下方 MCP 配置后，其新增皮肤、改边界与打包动作都会实时同步到左侧联动流与当前画布。')
    );
    container.append(banner);

    const mcpJson = JSON.stringify(status?.mcp_config || {}, null, 2);
    const pre = el('pre', mcpJson, 'raw-json-pre');
    const btnRow = el('div', '', 'top-right');
    const copyCfgBtn = el('button', '复制 MCP 配置 JSON', 'btn sm primary');
    copyCfgBtn.type = 'button';
    copyCfgBtn.addEventListener('click', () => copyText(mcpJson, copyCfgBtn));
    const quickPrompt = '请先调用 cf_desk_overview 摸清当前 CartridgeFlow 设计台打开的卡带、三档自由度与插槽清单，再按我的需求通过 cf_slot_read / cf_slot_upsert / cf_draft_update / cf_validate_and_export 完成修改与打包。';
    const copyPromptBtn = el('button', '复制空白 AI 上手口令', 'btn sm soft');
    copyPromptBtn.type = 'button';
    copyPromptBtn.addEventListener('click', () => copyText(quickPrompt, copyPromptBtn));
    btnRow.append(copyCfgBtn, copyPromptBtn);
    container.append(pre, btnRow);

    const actions = Array.isArray(agent.recent_actions) ? agent.recent_actions : [];
    if (actions.length) {
      const list = el('ul', '', 'agent-log-list');
      actions.slice(0, 8).forEach((act) => {
        const li = el('li', '', act.ok ? 'is-ok' : 'is-err');
        const t = act.epoch ? new Date(act.epoch * 1000).toLocaleTimeString('zh-CN', { hour12: false }) : '';
        li.append(el('span', t, 'agent-log-time'), el('code', act.tool, 'agent-log-tool'), el('span', act.summary || '', 'agent-log-msg'));
        list.append(li);
      });
      container.append(list);
    }
  }

  const exportsObj = {
    esc,
    describeRef,
    extractSkinsFromXray,
    extractFeedsFromXray,
    renderRightRail,
    renderBottomDock,
    renderModal,
    renderDraftInputs,
    renderValidationResult,
    renderExportResult,
    renderAgentHub
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorInspectorImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
