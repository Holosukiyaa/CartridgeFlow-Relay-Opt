/* C3b5 AI 协同与全局拾取器 · 纯内部实现（无 IPC、无跨房引用、零业务写死提示词）
 * 职责：渲染默认现代 Agent 风格流式对话（折叠思考、实时工具卡、权限审批卡、结果血缘与回滚）、
 * 引擎/权限/会话断点续接栏、特调 CLI 终端启动面板、多模态参考附件槽与全局靶心拾取器。 */
(function (global) {
  'use strict';

  function el(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined && text !== null && text !== '') node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }

  const IMAGE_EXT_RE = /\.(png|jpe?g|webp|gif|svg)(?:[?#].*)?$/i;
  const VIDEO_EXT_RE = /\.(mp4|webm)(?:[?#].*)?$/i;
  const AUDIO_EXT_RE = /\.(mp3|wav|m4a)(?:[?#].*)?$/i;

  function isLocalHref(href) {
    const s = String(href || '').trim();
    if (!s) return false;
    if (/^file:\/\//i.test(s)) return true;
    if (/^[a-zA-Z]:[\\/]/.test(s)) return true;
    if (/^\/(Users|home|tmp|var|opt|mnt)\//i.test(s)) return true;
    if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(s) && (IMAGE_EXT_RE.test(s) || VIDEO_EXT_RE.test(s) || AUDIO_EXT_RE.test(s))) {
      return true;
    }
    return false;
  }

  function mediaKindOf(href) {
    const s = String(href || '').trim();
    if (IMAGE_EXT_RE.test(s)) return 'image';
    if (VIDEO_EXT_RE.test(s)) return 'video';
    if (AUDIO_EXT_RE.test(s)) return 'audio';
    return 'file';
  }

  function basenameOf(raw) {
    const clean = String(raw || '').split('#')[0].split('?')[0].replace(/\\/g, '/');
    const seg = clean.split('/').filter(Boolean).pop() || clean;
    try { return decodeURIComponent(seg); } catch { return seg; }
  }

  function fmtMediaSize(bytes) {
    const n = Number(bytes) || 0;
    if (n <= 0) return '';
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
    return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  }

  function extractLocalMediaRefs(rawText) {
    const text = String(rawText || '');
    const seen = new Set();
    const out = [];
    const pushRef = (rawPath, label) => {
      const p = String(rawPath || '').trim();
      if (!p || !isLocalHref(p)) return;
      const kind = mediaKindOf(p);
      if (kind !== 'image' && kind !== 'video' && kind !== 'audio') return;
      const normKey = p.split('#')[0].split('?')[0];
      if (seen.has(normKey)) return;
      seen.add(normKey);
      out.push({ rawPath: p, label: (label || '').trim() || basenameOf(p), kind });
    };

    // 1. ![alt](path) and [label](file:///... or local path)
    const mdRe = /(!)?\[([^\]]*)\]\(([^)\s]+)\)/g;
    let m;
    while ((m = mdRe.exec(text)) !== null) {
      pushRef(m[3], m[2]);
    }
    // 2. Backtick local media paths like `C:\...\cover.png` or `file:///...png`
    const codeRe = /`([^`\n]+)`/g;
    while ((m = codeRe.exec(text)) !== null) {
      const cand = m[1].trim();
      if (isLocalHref(cand) && mediaKindOf(cand) !== 'file') {
        pushRef(cand, basenameOf(cand));
      }
    }
    // 3. Bare file:///...png URLs outside markdown brackets
    const bareFileRe = /\bfile:\/\/\/[^\s)\]`"']+\.(?:png|jpe?g|webp|gif|svg|mp4|webm|mp3|wav|m4a)/gi;
    while ((m = bareFileRe.exec(text)) !== null) {
      pushRef(m[0], basenameOf(m[0]));
    }
    return out;
  }

  let activeLightboxCleanup = null;

  function openChatMediaLightbox(items, startIdx, cb) {
    if (!Array.isArray(items) || !items.length) return;
    if (activeLightboxCleanup) {
      activeLightboxCleanup();
      activeLightboxCleanup = null;
    }
    let idx = Math.max(0, Math.min(startIdx || 0, items.length - 1));
    const overlay = el('div', '', 'chat-lightbox-backdrop');
    overlay.setAttribute('role', 'dialog');
    overlay.setAttribute('aria-modal', 'true');

    const close = () => {
      document.removeEventListener('keydown', onKey);
      overlay.remove();
      activeLightboxCleanup = null;
    };
    const onKey = (ev) => {
      if (ev.key === 'Escape') { ev.preventDefault(); close(); }
      else if (ev.key === 'ArrowLeft' && items.length > 1) { ev.preventDefault(); idx = (idx - 1 + items.length) % items.length; draw(); }
      else if (ev.key === 'ArrowRight' && items.length > 1) { ev.preventDefault(); idx = (idx + 1) % items.length; draw(); }
    };
    document.addEventListener('keydown', onKey);
    activeLightboxCleanup = close;

    overlay.addEventListener('click', (ev) => {
      if (ev.target === overlay) close();
    });

    const box = el('div', '', 'chat-lightbox-box');
    const head = el('div', '', 'clb-head');
    const titleWrap = el('div', '', 'clb-title-wrap');
    const titleEl = el('strong', '', 'clb-title');
    const metaEl = el('span', '', 'clb-meta');
    titleWrap.append(titleEl, metaEl);

    const acts = el('div', '', 'clb-acts');
    const openOsBtn = el('button', '↗ 系统打开', 'btn xs soft');
    openOsBtn.type = 'button';
    const revealBtn = el('button', '📂 打开文件夹', 'btn xs soft');
    revealBtn.type = 'button';
    const copyBtn = el('button', '复制路径', 'btn xs soft');
    copyBtn.type = 'button';
    const closeBtn = el('button', '×', 'close-x');
    closeBtn.type = 'button';
    closeBtn.addEventListener('click', close);
    acts.append(openOsBtn, revealBtn, copyBtn, closeBtn);
    head.append(titleWrap, acts);

    const stage = el('div', '', 'clb-stage');
    const prevBtn = el('button', '‹', 'clb-nav is-prev');
    prevBtn.type = 'button';
    prevBtn.title = '上一张 (←)';
    prevBtn.addEventListener('click', () => { idx = (idx - 1 + items.length) % items.length; draw(); });
    const nextBtn = el('button', '›', 'clb-nav is-next');
    nextBtn.type = 'button';
    nextBtn.title = '下一张 (→)';
    nextBtn.addEventListener('click', () => { idx = (idx + 1) % items.length; draw(); });

    const imgWrap = el('div', '', 'clb-img-wrap');
    stage.append(prevBtn, imgWrap, nextBtn);

    const strip = el('div', '', 'clb-thumb-strip');
    box.append(head, stage, strip);
    overlay.append(box);
    document.body.append(overlay);

    const draw = () => {
      const cur = items[idx];
      titleEl.textContent = cur.label || cur.name || basenameOf(cur.path || cur.rawPath);
      const sizeTxt = fmtMediaSize(cur.size_bytes);
      metaEl.textContent = `${items.length > 1 ? `${idx + 1} / ${items.length}` : ''}${sizeTxt ? ` · ${sizeTxt}` : ''}`.replace(/^ · /, '');

      openOsBtn.onclick = () => cb?.onOpenLocalFile?.(cur.path || cur.rawPath, false);
      revealBtn.onclick = () => cb?.onOpenLocalFile?.(cur.path || cur.rawPath, true);
      copyBtn.onclick = () => {
        const p = cur.path || cur.rawPath || '';
        if (navigator.clipboard?.writeText && p) {
          navigator.clipboard.writeText(p).then(() => {
            copyBtn.textContent = '✓ 已复制';
            setTimeout(() => { copyBtn.textContent = '复制路径'; }, 1200);
          }).catch(() => {});
        }
      };

      prevBtn.classList.toggle('hidden', items.length <= 1);
      nextBtn.classList.toggle('hidden', items.length <= 1);

      imgWrap.replaceChildren();
      if (cur.url) {
        const img = document.createElement('img');
        img.className = 'clb-img';
        img.src = cur.url;
        img.alt = titleEl.textContent;
        img.addEventListener('load', () => {
          if (img.naturalWidth && img.naturalHeight) {
            const dim = `${img.naturalWidth} × ${img.naturalHeight}`;
            const parts = [items.length > 1 ? `${idx + 1} / ${items.length}` : '', dim, sizeTxt].filter(Boolean);
            metaEl.textContent = parts.join(' · ');
          }
        });
        imgWrap.append(img);
      } else {
        imgWrap.append(el('div', '图片尚未加载或路径不可用，可点击右上角「打开文件夹」查看。', 'clb-fallback'));
      }

      strip.classList.toggle('hidden', items.length <= 1);
      strip.replaceChildren();
      if (items.length > 1) {
        items.forEach((it, i) => {
          const tb = el('button', '', `clb-thumb${i === idx ? ' active' : ''}`);
          tb.type = 'button';
          tb.title = it.label || it.name || '';
          if (it.url) {
            const ti = document.createElement('img');
            ti.src = it.url;
            ti.alt = tb.title;
            tb.append(ti);
          } else {
            tb.append(el('span', String(i + 1)));
          }
          tb.addEventListener('click', () => { idx = i; draw(); });
          strip.append(tb);
        });
      }
    };

    draw();
  }

  /**
   * 零外部依赖、纯 DOM 构建的安全 Markdown 渲染器（绝不使用 innerHTML，防止 XSS）：
   * 支持标题、加粗/斜体/删除线、行内代码、围栏代码块（带复制按钮）、有序/无序列表、引用、表格、分隔线、
   * 网络安全链接、Markdown 图片 `![alt](path)` 以及 `file:///` 本机文件可点击超链接与灯箱预览。
   */
  function appendInlineMarkdown(parent, raw, mdCtx) {
    const text = String(raw || '');
    const tokenRe = /(`[^`\n]+`|!\[([^\]]*)\]\(([^)\s]+)\)|\[([^\]]+)\]\(([^)\s]+)\)|\*\*([^*\n]+)\*\*|__([^_\n]+)__|~~([^~\n]+)~~|\*([^*\n]+)\*)/g;
    let last = 0;
    let m;
    while ((m = tokenRe.exec(text)) !== null) {
      if (m.index > last) {
        parent.append(document.createTextNode(text.slice(last, m.index)));
      }
      const full = m[0];
      if (full.startsWith('`')) {
        const inner = full.slice(1, -1);
        if (mdCtx && isLocalHref(inner) && mediaKindOf(inner) === 'image') {
          const btn = el('button', `🖼 ${basenameOf(inner)}`, 'md-file-link is-image');
          btn.type = 'button';
          btn.title = inner;
          btn.addEventListener('click', () => mdCtx.onOpenLink(inner, basenameOf(inner)));
          parent.append(btn);
        } else {
          parent.append(el('code', inner, 'md-inline-code'));
        }
      } else if (m[2] !== undefined && m[3] !== undefined) {
        // ![alt](href)
        const alt = m[2] || basenameOf(m[3]);
        const href = m[3];
        const isHttp = /^https?:\/\//i.test(href);
        const resolved = mdCtx?.resolve?.(href) || null;
        const imgSrc = isHttp ? href : resolved?.url;
        const fig = el('span', '', 'md-inline-img-wrap');
        if (imgSrc) {
          const img = document.createElement('img');
          img.className = 'md-inline-img';
          img.src = imgSrc;
          img.alt = alt;
          img.loading = 'lazy';
          img.addEventListener('click', () => mdCtx?.onOpenLink?.(href, alt));
          fig.append(img);
        } else {
          const btn = el('button', `🖼 ${alt}`, 'md-file-link is-image');
          btn.type = 'button';
          btn.title = href;
          btn.addEventListener('click', () => mdCtx?.onOpenLink?.(href, alt));
          fig.append(btn);
        }
        parent.append(fig);
      } else if (m[4] !== undefined && m[5] !== undefined) {
        // [label](href)
        const label = m[4];
        const href = m[5];
        if (/^https?:\/\//i.test(href)) {
          const a = el('a', label, 'md-link');
          a.href = href;
          a.target = '_blank';
          a.rel = 'noopener noreferrer';
          parent.append(a);
        } else if (isLocalHref(href)) {
          const kind = mediaKindOf(href);
          const icon = kind === 'image' ? '🖼 ' : (kind === 'video' ? '🎬 ' : (kind === 'audio' ? '🔊 ' : '📄 '));
          const btn = el('button', `${icon}${label}`, `md-file-link is-${kind}`);
          btn.type = 'button';
          btn.title = kind === 'image' ? `点击预览图片：${href}` : `点击打开本地文件：${href}`;
          btn.addEventListener('click', () => mdCtx?.onOpenLink?.(href, label));
          parent.append(btn);
        } else {
          parent.append(document.createTextNode(label));
        }
      } else if (m[6] !== undefined || m[7] !== undefined) {
        const strong = document.createElement('strong');
        appendInlineMarkdown(strong, m[6] ?? m[7], mdCtx);
        parent.append(strong);
      } else if (m[8] !== undefined) {
        const del = document.createElement('del');
        appendInlineMarkdown(del, m[8], mdCtx);
        parent.append(del);
      } else if (m[9] !== undefined) {
        const em = document.createElement('em');
        appendInlineMarkdown(em, m[9], mdCtx);
        parent.append(em);
      } else {
        parent.append(document.createTextNode(full));
      }
      last = m.index + full.length;
    }
    if (last < text.length) {
      parent.append(document.createTextNode(text.slice(last)));
    }
  }

  function renderMarkdownInto(container, rawText, mdCtx) {
    const src = String(rawText || '').replace(/\r\n/g, '\n');
    const lines = src.split('\n');
    let i = 0;

    const isBlockStart = (ln) => {
      const t = ln.trim();
      if (!t) return true;
      if (/^```/.test(t)) return true;
      if (/^#{1,4}\s+/.test(t)) return true;
      if (/^([-*_])\1{2,}\s*$/.test(t)) return true;
      if (/^>\s?/.test(t)) return true;
      if (/^[-*+•]\s+/.test(t)) return true;
      if (/^\d+\.\s+/.test(t)) return true;
      return false;
    };

    const parseTableRow = (ln) => ln.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map((c) => c.trim());

    while (i < lines.length) {
      const line = lines[i];
      const trimmed = line.trim();

      if (!trimmed) {
        i += 1;
        continue;
      }

      // 1. 围栏代码块 ```lang ... ```
      const fenceMatch = trimmed.match(/^```([a-zA-Z0-9_+-]*)/);
      if (fenceMatch) {
        const lang = fenceMatch[1] || '';
        i += 1;
        const codeLines = [];
        while (i < lines.length && !lines[i].trim().startsWith('```')) {
          codeLines.push(lines[i]);
          i += 1;
        }
        if (i < lines.length && lines[i].trim().startsWith('```')) i += 1;
        const codeStr = codeLines.join('\n');
        const box = el('div', '', 'md-code-block');
        const head = el('div', '', 'md-code-head');
        head.append(el('span', lang || 'code', 'md-code-lang'));
        const cpBtn = el('button', '复制', 'md-code-copy');
        cpBtn.type = 'button';
        cpBtn.addEventListener('click', () => {
          if (navigator.clipboard?.writeText) {
            navigator.clipboard.writeText(codeStr).then(() => {
              cpBtn.textContent = '已复制';
              setTimeout(() => { cpBtn.textContent = '复制'; }, 1200);
            }).catch(() => {});
          }
        });
        head.append(cpBtn);
        const pre = el('pre', '', 'md-code-pre');
        pre.append(el('code', codeStr));
        box.append(head, pre);
        container.append(box);
        continue;
      }

      // 2. 标题 # ~ ####
      const hMatch = trimmed.match(/^(#{1,4})\s+(.+)$/);
      if (hMatch) {
        const lvl = Math.min(4, hMatch[1].length);
        const h = el(`h${lvl + 2}`, '', `md-h md-h${lvl}`);
        appendInlineMarkdown(h, hMatch[2].trim(), mdCtx);
        container.append(h);
        i += 1;
        continue;
      }

      // 3. 分隔线 --- / ***
      if (/^([-*_])\1{2,}\s*$/.test(trimmed)) {
        container.append(el('hr', '', 'md-hr'));
        i += 1;
        continue;
      }

      // 4. Markdown 表格（含分隔行 | --- |）
      if (trimmed.includes('|') && i + 1 < lines.length && /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])) {
        const headers = parseTableRow(lines[i]);
        i += 2;
        const rows = [];
        while (i < lines.length && lines[i].trim().includes('|') && !lines[i].trim().startsWith('```')) {
          rows.push(parseTableRow(lines[i]));
          i += 1;
        }
        const wrap = el('div', '', 'md-table-wrap');
        const tbl = el('table', '', 'md-table');
        const thead = document.createElement('thead');
        const hr = document.createElement('tr');
        headers.forEach((cell) => {
          const th = document.createElement('th');
          appendInlineMarkdown(th, cell, mdCtx);
          hr.append(th);
        });
        thead.append(hr);
        tbl.append(thead);
        const tbody = document.createElement('tbody');
        rows.forEach((r) => {
          const tr = document.createElement('tr');
          headers.forEach((_, ci) => {
            const td = document.createElement('td');
            appendInlineMarkdown(td, r[ci] ?? '', mdCtx);
            tr.append(td);
          });
          tbody.append(tr);
        });
        tbl.append(tbody);
        wrap.append(tbl);
        container.append(wrap);
        continue;
      }

      // 5. 引用块 >
      if (/^>\s?/.test(trimmed)) {
        const bq = el('blockquote', '', 'md-quote');
        const qLines = [];
        while (i < lines.length && /^>\s?/.test(lines[i].trim())) {
          qLines.push(lines[i].trim().replace(/^>\s?/, ''));
          i += 1;
        }
        qLines.forEach((ql, idx) => {
          if (idx > 0) bq.append(document.createElement('br'));
          appendInlineMarkdown(bq, ql, mdCtx);
        });
        container.append(bq);
        continue;
      }

      // 6. 无序列表 - / * / •
      if (/^[-*+•]\s+/.test(trimmed)) {
        const ul = el('ul', '', 'md-list');
        while (i < lines.length && /^\s*[-*+•]\s+/.test(lines[i])) {
          const li = document.createElement('li');
          appendInlineMarkdown(li, lines[i].trim().replace(/^[-*+•]\s+/, ''), mdCtx);
          ul.append(li);
          i += 1;
        }
        container.append(ul);
        continue;
      }

      // 7. 有序列表 1. 2.
      if (/^\d+\.\s+/.test(trimmed)) {
        const ol = el('ol', '', 'md-list is-ordered');
        while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
          const li = document.createElement('li');
          appendInlineMarkdown(li, lines[i].trim().replace(/^\d+\.\s+/, ''), mdCtx);
          ol.append(li);
          i += 1;
        }
        container.append(ol);
        continue;
      }

      // 8. 普通段落（合并连续非空普通行）
      const p = el('p', '', 'md-p');
      let pCount = 0;
      while (i < lines.length && !isBlockStart(lines[i])) {
        if (lines[i].trim().includes('|') && i + 1 < lines.length && /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])) {
          break;
        }
        if (pCount > 0) p.append(document.createElement('br'));
        appendInlineMarkdown(p, lines[i], mdCtx);
        pCount += 1;
        i += 1;
      }
      container.append(p);
    }
  }

  function formatEpoch(epoch) {
    if (!epoch) return '';
    try {
      return new Date(epoch * 1000).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', hour12: false });
    } catch {
      return '';
    }
  }

  function statusMeta(status) {
    switch (status) {
      case 'ready': return { label: '已就绪', dot: 'green' };
      case 'running': return { label: '思考与执行中…', dot: 'indigo' };
      case 'starting': return { label: '自动续接中…', dot: 'amber' };
      case 'disconnected': return { label: '自动续接中…', dot: 'amber' };
      case 'error': return { label: '异常 · 可重试', dot: 'red' };
      case 'stopped': return { label: '待续接', dot: '' };
      default: return { label: '已就绪', dot: 'green' };
    }
  }

  function renderDriverSelect(selectEl, drivers, activeDriverId) {
    if (!selectEl) return;
    selectEl.replaceChildren();
    (drivers || []).forEach((item) => {
      const m = item.manifest || item;
      const avail = item.available !== false;
      const opt = document.createElement('option');
      opt.value = m.id;
      const badge = m.id === 'antigravity' ? '⭐ ' : (m.kind === 'builtin' ? '⚡ ' : '');
      const state = avail ? (m.kind === 'acp' ? 'ACP' : m.kind === 'stream_json' ? '流式' : m.kind === 'builtin' ? '默认' : 'CLI') : '未安装';
      opt.textContent = `${badge}${m.name} (${state})`;
      if (!avail) opt.disabled = false; // 允许选中查看安装提示或切换
      selectEl.append(opt);
    });
    if (activeDriverId) selectEl.value = activeDriverId;
  }

  function shortDriverBadge(driverId) {
    const id = String(driverId || '').toLowerCase();
    if (id.includes('antigravity') || id === 'agy') return 'agy';
    if (id.includes('claude')) return 'claude';
    if (id.includes('codex')) return 'codex';
    if (id.includes('gemini')) return 'gemini';
    return '内置';
  }

  function extractLastUserSnippet(messages) {
    const arr = Array.isArray(messages) ? messages : [];
    for (let i = arr.length - 1; i >= 0; i -= 1) {
      const m = arr[i];
      if (!m || m.role !== 'user') continue;
      let txt = String(m.text || '').trim();
      if (!txt) continue;
      if (txt.startsWith('[🎯') && txt.includes('\n')) {
        txt = txt.slice(txt.indexOf('\n') + 1).trim() || txt;
      }
      const single = txt.replace(/\s+/g, ' ').trim();
      if (single) return single.length > 96 ? `${single.slice(0, 95)}…` : single;
    }
    return '';
  }

  function cleanBranchDisplayName(b) {
    if (!b) return '主线底稿';
    if (b.isMain) return '主线底稿（初始状态）';
    const raw = String(b.name || '').trim();
    if (!raw || /^cf_[a-z0-9_]+/i.test(raw)) {
      const t = String(b.commits?.[0]?.title || '').replace(/^cf_[a-z0-9_]+\s*[:：]?\s*/i, '').trim();
      return t ? t.slice(0, 26) : '流程变动';
    }
    return raw;
  }

  function cleanBranchDetailLine(b) {
    const latest = b?.commits?.[0] || null;
    const parts = [];
    const mainDesc = String(
      b?.changeDetail
      || latest?.detail
      || (b?.isMain
        ? (Array.isArray(latest?.changes) && latest.changes.length ? latest.changes.join(' · ') : '加载卡带时的初始底稿状态')
        : (latest?.title || (Array.isArray(latest?.changes) ? latest.changes.join(' · ') : '')))
      || ''
    )
      .replace(/^cf_[a-z0-9_]+\s*[:：]?\s*/i, '')
      .trim();
    if (mainDesc && mainDesc !== cleanBranchDisplayName(b)) {
      parts.push(mainDesc);
    }
    if (latest?.time) parts.push(latest.time);
    return parts.join(' · ') || (b?.isMain ? '初始状态 · 点击可回到改动前' : '流程快照 · 点击同步切回画布与上下文');
  }

  function makeTrashSvg() {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('viewBox', '0 0 16 16');
    svg.setAttribute('width', '13');
    svg.setAttribute('height', '13');
    svg.setAttribute('fill', 'none');
    svg.setAttribute('stroke', 'currentColor');
    svg.setAttribute('stroke-width', '1.5');
    svg.setAttribute('stroke-linecap', 'round');
    svg.setAttribute('stroke-linejoin', 'round');
    const paths = [
      'M2.5 4.2h11',
      'M6 4.2V2.8a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v1.4',
      'M4 4.2l.7 9a1.2 1.2 0 0 0 1.2 1.1h4.2a1.2 1.2 0 0 0 1.2-1.1l.7-9',
      'M6.6 7.2v4.4',
      'M9.4 7.2v4.4'
    ];
    paths.forEach((d) => {
      const p = document.createElementNS(ns, 'path');
      p.setAttribute('d', d);
      svg.append(p);
    });
    return svg;
  }

  function buildConvTreeNodes(scroll, {
    session,
    sessionsList,
    branchStore,
    checkpointsList,
    activeCheckpointId,
    activeCheckpointByConv,
    chatMessages,
    pendingDeleteSessionId
  }, cb, opts = {}) {
    const branches = Array.isArray(branchStore?.branches) ? branchStore.branches : [];
    const activeBranch = branches.find((b) => b.id === branchStore?.activeBranchId) || branches[0] || null;
    const allCps = (Array.isArray(checkpointsList) ? checkpointsList : []).filter(Boolean);
    const hasBackendCheckpoints = allCps.length > 0;
    const allSessions = (Array.isArray(sessionsList) ? sessionsList : []).filter((s) => s && s.session_id);
    const sessionById = new Map(allSessions.map((s) => [s.session_id, s]));

    const topConvs = allSessions.filter((s) => {
      if (s.session_kind === 'branch_checkpoint' && s.root_conversation_id && sessionById.has(s.root_conversation_id)) {
        return false;
      }
      return true;
    });
    const activeConvId = session
      ? (session.root_conversation_id && sessionById.has(session.root_conversation_id)
        ? session.root_conversation_id
        : session.session_id)
      : (topConvs[0]?.session_id || '__virtual__');

    const maxConvs = Number(opts.maxConvs) || 8;
    const compactInactive = Boolean(opts.compactInactive);
    const filterQ = String(opts.filterQuery || '').trim().toLowerCase();

    const orderedConvs = topConvs.length
      ? topConvs.slice().sort((a, b) => {
          const aAct = a.session_id === activeConvId ? 1 : 0;
          const bAct = b.session_id === activeConvId ? 1 : 0;
          if (aAct !== bAct) return bAct - aAct;
          return Number(b.updated_at_epoch || 0) - Number(a.updated_at_epoch || 0);
        }).slice(0, maxConvs)
      : [{
          session_id: '__virtual__',
          isVirtual: true,
          driver_id: session?.driver_id || 'antigravity',
          message_count: Array.isArray(chatMessages) ? chatMessages.length : 0,
          last_user_message: extractLastUserSnippet(chatMessages),
          updated_at_epoch: 0
        }];

    const liveLastUser = extractLastUserSnippet(chatMessages);
    let renderedOtherDivider = false;
    let renderedCount = 0;

    orderedConvs.forEach((conv) => {
      const isCurConv = conv.session_id === activeConvId;
      const convCps = hasBackendCheckpoints
        ? allCps
            .filter((c) => c && c.conversation_id === conv.session_id)
            .slice()
            .sort((a, b) => Number(b.seq || 0) - Number(a.seq || 0))
        : [];
      const childBranches = !convCps.length
        ? branches.filter((b) => {
            if (b.conversationRootId) return b.conversationRootId === conv.session_id;
            if (b.sessionId) {
              if (b.sessionId === conv.session_id) return true;
              const linked = sessionById.get(b.sessionId);
              if (linked?.root_conversation_id === conv.session_id) return true;
            }
            return isCurConv;
          })
        : [];

      const childCheckpoints = allSessions.filter((s) => s.root_conversation_id === conv.session_id);
      const convLastMsg = (isCurConv && (liveLastUser || session?.last_user_message))
        || convCps[0]?.user_prompt
        || conv.last_user_message
        || childCheckpoints.find((c) => c.last_user_message)?.last_user_message
        || '';
      const convHeadline = convLastMsg
        ? `「${convLastMsg}」`
        : (conv.isVirtual ? '当前对话（发送第一句话开始协同）' : '空白对话（尚未发送用户消息）');

      if (filterQ) {
        const hay = [
          convHeadline,
          conv.driver_id || '',
          ...convCps.map((c) => `${c.title || ''} ${c.user_prompt || ''} ${c.assistant_snippet || ''} ${c.detail || ''}`),
          ...childBranches.map((b) => `${cleanBranchDisplayName(b)} ${cleanBranchDetailLine(b)}`)
        ].join(' ').toLowerCase();
        if (!hay.includes(filterQ)) return;
      }

      renderedCount += 1;
      if (!isCurConv && !renderedOtherDivider && orderedConvs.length > 1) {
        renderedOtherDivider = true;
        const otherCount = orderedConvs.filter((c) => c.session_id !== activeConvId).length;
        scroll.append(el('div', `其他历史对话（${otherCount} · 点击切换）`, 'abb-other-divider'));
      }

      const isConfirmingDel = !conv.isVirtual && pendingDeleteSessionId === conv.session_id;
      const convCard = el('div', '', `abb-conv-card${isCurConv ? ' is-active' : ' is-inactive'}${isConfirmingDel ? ' is-del-confirm' : ''}${compactInactive && !isCurConv ? ' is-compact-conv' : ''}`);

      const headWrap = el('div', '', 'abb-conv-head');
      const headMain = el('button', '', 'abb-conv-head-main');
      headMain.type = 'button';
      headMain.setAttribute('role', 'menuitem');
      headMain.title = convLastMsg || convHeadline;

      const titleWrap = el('div', '', 'abb-conv-title-wrap');
      titleWrap.append(
        el('span', isCurConv ? '●' : '○', `abb-conv-dot${isCurConv ? ' is-on' : ''}`),
        el('strong', convHeadline, 'abb-conv-quote')
      );

      const metaRow = el('div', '', 'abb-conv-meta');
      metaRow.append(el('span', shortDriverBadge(conv.driver_id), 'abb-drv-tag'));
      const msgNum = isCurConv && Array.isArray(chatMessages) && chatMessages.length
        ? chatMessages.length
        : (conv.message_count || convCps[0]?.message_count || 0);
      const nodeTotal = convCps.length || childBranches.length;
      const metaBits = [
        `${msgNum} 条消息`,
        conv.updated_at_epoch ? formatEpoch(conv.updated_at_epoch) : '',
        nodeTotal > 1 ? `${nodeTotal} 个节点` : ''
      ].filter(Boolean);
      metaRow.append(el('span', metaBits.join(' · '), 'abb-conv-meta-txt'));

      headMain.append(titleWrap, metaRow);
      headMain.addEventListener('click', () => {
        if (!conv.isVirtual) cb.onQuickSwitchSession?.(conv.session_id);
      });

      const headActs = el('div', '', 'abb-conv-acts');
      if (isCurConv) {
        headActs.append(el('span', '● 当前', 'abb-pill is-conv-active'));
      } else {
        const swPill = el('button', '切换', 'abb-pill is-go');
        swPill.type = 'button';
        swPill.addEventListener('click', () => {
          if (!conv.isVirtual) cb.onQuickSwitchSession?.(conv.session_id);
        });
        headActs.append(swPill);
      }

      if (!conv.isVirtual) {
        const delBtn = el('button', '', 'abb-del-btn');
        delBtn.type = 'button';
        delBtn.title = '删除此对话及其全部检查点记录';
        delBtn.setAttribute('aria-label', '删除此对话');
        delBtn.append(makeTrashSvg());
        delBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onRequestDeleteSession?.(conv.session_id);
        });
        headActs.append(delBtn);
      }

      headWrap.append(headMain, headActs);
      convCard.append(headWrap);

      if (isConfirmingDel) {
        const bar = el('div', '', 'abb-del-confirm-bar');
        bar.append(el('span', '确认永久删除此对话及全部状态快照？', 'abb-del-msg'));
        const cActs = el('div', '', 'abb-del-acts');
        const okBtn = el('button', '确认删除', 'abb-del-ok');
        okBtn.type = 'button';
        okBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onConfirmDeleteSession?.(conv.session_id);
        });
        const noBtn = el('button', '取消', 'abb-del-cancel');
        noBtn.type = 'button';
        noBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          cb.onCancelDeleteSession?.();
        });
        cActs.append(okBtn, noBtn);
        bar.append(cActs);
        convCard.append(bar);
      }

      const showTree = !compactInactive || isCurConv || Boolean(filterQ);
      if (showTree) {
        const tree = el('div', '', 'abb-branch-tree');
        if (convCps.length) {
          const highestSeq = Number(convCps[0]?.seq || 0);
          const curConvActiveCpId = (isCurConv ? activeCheckpointId : null)
            || activeCheckpointByConv?.[conv.session_id]
            || convCps[0]?.checkpoint_id;

          tree.append(el(
            'div',
            `时间点回溯（${convCps.length} 个 · 最新置顶 · 点击 100% 还原）`,
            'abb-tree-kicker'
          ));
          convCps.forEach((cp) => {
            const seq = Number(cp.seq || 0);
            const isCurCp = isCurConv && cp.checkpoint_id === curConvActiveCpId;
            const isLatest = convCps.length > 1 && seq === highestSeq;
            const leaf = el('button', '', `abb-br-leaf${isCurCp ? ' active' : ''}${cp.is_baseline ? ' is-main' : ''}`);
            leaf.type = 'button';
            leaf.dataset.checkpointId = cp.checkpoint_id;
            leaf.dataset.seq = String(seq);
            leaf.setAttribute('role', 'menuitem');

            const lTop = el('div', '', 'abb-br-top');
            const titleCluster = el('span', '', 'abb-br-title-cluster');
            titleCluster.append(
              el('span', `#${seq}`, `abb-br-num${isCurCp ? ' is-cur' : (isLatest ? ' is-latest' : '')}`),
              el('span', cp.is_baseline ? '初始底稿（对话起点）' : (cp.title || `节点 #${seq}`), 'abb-br-title')
            );
            if (isLatest) titleCluster.append(el('span', '最新', 'abb-latest-tag'));
            lTop.append(
              titleCluster,
              isCurCp
                ? el('span', '✓ 当前', 'abb-pill is-branch-active')
                : el('span', '还原 →', 'abb-pill is-go')
            );
            leaf.append(lTop);

            const replyLine = !cp.is_baseline && (cp.assistant_snippet || cp.detail)
              ? `Agent 回复：${cp.assistant_snippet || cp.detail}`
              : (cp.is_baseline ? '会话起点 · 尚未发生对话与代码改动' : '');
            if (replyLine) leaf.append(el('div', replyLine, 'abb-br-reply'));

            const metaBitsCp = [
              `${cp.message_count || 0} 条消息`,
              cp.has_workspace_snapshot ? '源码快照' : '',
              cp.native_session_id ? '原生记忆' : '',
              cp.created_at_epoch ? formatEpoch(cp.created_at_epoch) : ''
            ].filter(Boolean);
            leaf.append(el('div', metaBitsCp.join(' · '), 'abb-br-detail'));

            leaf.addEventListener('click', () => cb.onQuickSwitchCheckpoint?.(cp.checkpoint_id));
            tree.append(leaf);
          });
        } else if (childBranches.length) {
          const orderedBranches = childBranches
            .map((b, i) => ({
              branch: b,
              seq: typeof b.seq === 'number' && Number.isFinite(b.seq) ? b.seq : (b.isMain ? 0 : i + 1)
            }))
            .sort((a, b) => b.seq - a.seq);
          const highestSeq = orderedBranches[0]?.seq ?? 0;
          tree.append(el('div', `对话分支（${orderedBranches.length} 个 · 最新置顶）`, 'abb-tree-kicker'));
          orderedBranches.forEach(({ branch: b, seq }) => {
            const isCurBr = isCurConv && b.id === activeBranch?.id;
            const isLatest = orderedBranches.length > 1 && seq === highestSeq;
            const leaf = el('button', '', `abb-br-leaf${isCurBr ? ' active' : ''}${b.isMain ? ' is-main' : ''}`);
            leaf.type = 'button';
            leaf.setAttribute('role', 'menuitem');
            const lTop = el('div', '', 'abb-br-top');
            const titleCluster = el('span', '', 'abb-br-title-cluster');
            titleCluster.append(
              el('span', `#${seq}`, `abb-br-num${isCurBr ? ' is-cur' : (isLatest ? ' is-latest' : '')}`),
              el('span', cleanBranchDisplayName(b), 'abb-br-title')
            );
            if (isLatest) titleCluster.append(el('span', '最新', 'abb-latest-tag'));
            lTop.append(
              titleCluster,
              isCurBr
                ? el('span', '✓ 当前', 'abb-pill is-branch-active')
                : el('span', '还原 →', 'abb-pill is-go')
            );
            leaf.append(lTop, el('div', cleanBranchDetailLine(b), 'abb-br-detail'));
            leaf.addEventListener('click', () => cb.onQuickSwitchBranch?.(b.id));
            tree.append(leaf);
          });
        } else {
          const hintLeaf = el('button', '', 'abb-br-leaf is-quiet');
          hintLeaf.type = 'button';
          hintLeaf.append(el('div', '发送消息或修改流程后自动生成完整状态时间点', 'abb-br-detail'));
          hintLeaf.addEventListener('click', () => {
            if (!conv.isVirtual) cb.onQuickSwitchSession?.(conv.session_id);
          });
          tree.append(hintLeaf);
        }
        convCard.append(tree);
      }
      scroll.append(convCard);
    });

    if (filterQ && renderedCount === 0) {
      scroll.append(el('div', `未找到匹配「${opts.filterQuery}」的对话或时间点`, 'fsr-empty'));
    }
    return topConvs.length;
  }

  function renderFullscreenHistoryRail(railEl, state, cb) {
    if (!railEl) return;
    const prevInput = railEl.querySelector('.fsr-search-input');
    const keepFocus = typeof document !== 'undefined' && prevInput && document.activeElement === prevInput;
    const selStart = keepFocus ? prevInput.selectionStart : null;
    const selEnd = keepFocus ? prevInput.selectionEnd : null;
    const filterQ = railEl.dataset.filterQuery || '';

    let head = railEl.querySelector('.fsr-head');
    let scroll = railEl.querySelector('.fsr-scroll');
    let foot = railEl.querySelector('.fsr-foot');

    if (!head || !scroll || !foot) {
      railEl.replaceChildren();
      head = el('div', '', 'fsr-head');

      const titleRow = el('div', '', 'fsr-title-row');
      titleRow.append(
        el('strong', '对话与分支历史', 'fsr-title'),
        el('span', '0 对话', 'fsr-count')
      );

      const actRow = el('div', '', 'fsr-act-row');
      const newBtn = el('button', '', 'btn sm primary fsr-new-btn');
      newBtn.type = 'button';
      if (global.CFIcons?.el) newBtn.append(global.CFIcons.el('plus', { size: 13 }));
      newBtn.append(el('span', '新建对话'));
      newBtn.addEventListener('click', () => cb.onNewSession?.());

      const snapBtn = el('button', '', 'btn sm soft fsr-snap-btn');
      snapBtn.type = 'button';
      snapBtn.title = '保存当前对话、Agent 记忆与源码的完整快照';
      if (global.CFIcons?.el) snapBtn.append(global.CFIcons.el('git-branch', { size: 13 }));
      snapBtn.append(el('span', '存快照'));
      snapBtn.addEventListener('click', () => cb.onQuickForkBranch?.());

      actRow.append(newBtn, snapBtn);

      const searchInp = document.createElement('input');
      searchInp.type = 'search';
      searchInp.className = 'fsr-search-input';
      searchInp.placeholder = '搜索历史对话或节点摘要…';
      searchInp.value = filterQ;
      searchInp.addEventListener('input', () => {
        railEl.dataset.filterQuery = searchInp.value;
        const sc = railEl.querySelector('.fsr-scroll');
        if (sc) {
          sc.replaceChildren();
          buildConvTreeNodes(sc, railEl._lastState || state, railEl._lastCb || cb, {
            maxConvs: 24,
            compactInactive: true,
            filterQuery: searchInp.value
          });
        }
      });

      head.append(titleRow, actRow, searchInp);

      scroll = el('div', '', 'fsr-scroll');
      foot = el('div', '', 'fsr-foot');
      const histBtn = el('button', '', 'btn xs soft fsr-hist-btn');
      histBtn.type = 'button';
      if (global.CFIcons?.el) histBtn.append(global.CFIcons.el('clock', { size: 12 }));
      histBtn.append(el('span', '完整版本历史 / 合并主线'));
      histBtn.addEventListener('click', () => cb.onOpenBranchesModal?.());
      foot.append(histBtn);

      railEl.append(head, scroll, foot);
    }

    railEl._lastState = state;
    railEl._lastCb = cb;
    scroll.replaceChildren();
    const convTotal = buildConvTreeNodes(scroll, state, cb, {
      maxConvs: 24,
      compactInactive: true,
      filterQuery: railEl.dataset.filterQuery || ''
    });

    const countEl = head.querySelector('.fsr-count');
    if (countEl) {
      const cpLen = Array.isArray(state.checkpointsList) ? state.checkpointsList.length : 0;
      countEl.textContent = cpLen > 0 ? `${Math.max(1, convTotal)} 对话 · ${cpLen} 节点` : `${Math.max(1, convTotal)} 对话`;
    }

    if (state.pendingDeleteSessionId) {
      const confirmBar = scroll.querySelector('.abb-del-confirm-bar');
      if (confirmBar && typeof confirmBar.scrollIntoView === 'function') {
        confirmBar.scrollIntoView({ block: 'nearest' });
      }
    }
    if (keepFocus) {
      const curInp = railEl.querySelector('.fsr-search-input');
      if (curInp) {
        curInp.focus();
        try { if (selStart != null && selEnd != null) curInp.setSelectionRange(selStart, selEnd); } catch {}
      }
    }
  }

  function renderSessionBar(barEl, disconnectEl, {
    session,
    sessionsList,
    branchStore,
    checkpointsList,
    activeCheckpointId,
    activeCheckpointByConv,
    chatMessages,
    pendingTurn,
    restoringState,
    sessionsCount,
    menuOpen,
    pendingDeleteSessionId
  }, cb) {
    const liveStateEl = typeof document !== 'undefined' ? document.getElementById('agent-live-state') : null;
    const isRestoring = Boolean(restoringState);
    const st = isRestoring
      ? { label: restoringState.statusLabel || '还原节点中…', dot: 'amber is-pulsing' }
      : statusMeta(pendingTurn ? 'running' : (session?.status || 'idle'));
    if (liveStateEl) {
      liveStateEl.replaceChildren(
        el('i', '', `dot ${st.dot}`),
        el('span', st.label, 'session-status-txt')
      );
    }

    if (barEl) {
      barEl.replaceChildren();
      const branches = Array.isArray(branchStore?.branches) ? branchStore.branches : [];
      const activeBranch = branches.find((b) => b.id === branchStore?.activeBranchId) || branches[0] || null;
      const allCps = (Array.isArray(checkpointsList) ? checkpointsList : []).filter(Boolean);
      const hasBackendCheckpoints = allCps.length > 0;
      const allSessions = (Array.isArray(sessionsList) ? sessionsList : []).filter((s) => s && s.session_id);
      const sessionById = new Map(allSessions.map((s) => [s.session_id, s]));

      // 顶层对话：将同一对话下的旧分支检查点会话归拢回父对话，避免拆成平行重复对话
      const topConvs = allSessions.filter((s) => {
        if (s.session_kind === 'branch_checkpoint' && s.root_conversation_id && sessionById.has(s.root_conversation_id)) {
          return false;
        }
        return true;
      });
      const convCount = topConvs.length || sessionsCount || 0;
      const activeConvId = session
        ? (session.root_conversation_id && sessionById.has(session.root_conversation_id)
          ? session.root_conversation_id
          : session.session_id)
        : (topConvs[0]?.session_id || '__virtual__');

      const curConvCps = hasBackendCheckpoints
        ? allCps
            .filter((c) => c && c.conversation_id === activeConvId)
            .slice()
            .sort((a, b) => Number(b.seq || 0) - Number(a.seq || 0))
        : [];
      const activeCpIdForConv = activeCheckpointId || activeCheckpointByConv?.[activeConvId] || null;
      const activeCp = curConvCps.find((c) => c.checkpoint_id === activeCpIdForConv) || curConvCps[0] || null;

      const brSeq = activeCp
        ? Number(activeCp.seq || 0)
        : (typeof activeBranch?.seq === 'number' ? activeBranch.seq : (activeBranch?.isMain ? 0 : Math.max(1, branches.indexOf(activeBranch))));
      const brDisplay = activeCp
        ? (activeCp.is_baseline ? '初始底稿' : (activeCp.title || `节点 #${brSeq}`))
        : (activeBranch ? (activeBranch.isMain ? '初始底稿' : cleanBranchDisplayName(activeBranch)) : '初始底稿');
      const isMain = activeCp ? Boolean(activeCp.is_baseline) : (activeBranch ? Boolean(activeBranch.isMain) : true);
      const totalCpsInConv = curConvCps.length || branches.length;

      const trigger = el('button', '', `abb-trigger${menuOpen ? ' is-open' : ''}${!isMain ? ' is-fork' : ''}${isRestoring ? ' is-restoring' : ''}`);
      trigger.id = 'branch-session-trigger';
      trigger.type = 'button';
      trigger.disabled = isRestoring;
      trigger.setAttribute('aria-haspopup', 'menu');
      trigger.setAttribute('aria-expanded', String(Boolean(menuOpen)));
      trigger.title = isRestoring
        ? '正在 100% 还原目标时间点（对话、Agent 记忆与卡带源码）…'
        : '查看对话及其包含的完整时间点检查点（最新在顶部）；点击任意节点 100% 还原全部对话、Agent 回复、记忆与卡带源码';

      const tLeft = el('span', '', 'abb-t-left');
      if (isRestoring) {
        const sp = el('span', '', 'abb-mini-spinner');
        sp.setAttribute('aria-hidden', 'true');
        tLeft.append(
          sp,
          el('strong', restoringState.triggerLabel || '正在还原节点…', 'abb-name')
        );
      } else {
        tLeft.append(
          el('span', `#${brSeq}`, 'abb-trigger-num'),
          el('strong', brDisplay, 'abb-name')
        );
      }

      const tRight = el('span', '', 'abb-t-right');
      const countBits = [];
      if (convCount > 0) countBits.push(`${convCount} 对话`);
      if (totalCpsInConv > 1) countBits.push(`${totalCpsInConv} 节点`);
      tRight.append(
        el('span', isRestoring ? '还原中…' : (countBits.join(' · ') || '时间点回溯'), 'abb-count'),
        el('span', menuOpen ? '▴' : '▾', 'abb-caret')
      );
      trigger.append(tLeft, tRight);
      trigger.addEventListener('click', (ev) => {
        ev.stopPropagation();
        if (!isRestoring) cb.onToggleBranchMenu?.();
      });

      const forkBtn = el('button', '⑂ 存快照', 'abb-fork-btn');
      forkBtn.id = 'branch-quick-fork';
      forkBtn.type = 'button';
      forkBtn.title = '立即保存当前完整状态快照（对话全文 + Agent 原生记忆 + 卡带源码，随时可 100% 还原）';
      forkBtn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        cb.onQuickForkBranch?.();
      });

      barEl.append(trigger, forkBtn);

      if (menuOpen) {
        const pop = el('div', '', 'abb-popover');
        pop.id = 'branch-session-popover';
        pop.setAttribute('role', 'menu');
        pop.addEventListener('click', (ev) => ev.stopPropagation());

        const guide = el('div', '', 'abb-guide');
        guide.append(
          el('strong', '对话与完整状态回溯'),
          el('span', '每轮对话与流程变动均自动存档（含全部 Agent 回复、工具记录、原生记忆与卡带源码），点击即 100% 还原')
        );
        pop.append(guide);

        const scroll = el('div', '', 'abb-pop-scroll');
        buildConvTreeNodes(scroll, {
          session,
          sessionsList,
          branchStore,
          checkpointsList,
          activeCheckpointId,
          activeCheckpointByConv,
          chatMessages,
          pendingDeleteSessionId
        }, cb, { maxConvs: 8, compactInactive: false });
        pop.append(scroll);

        const foot = el('div', '', 'abb-pop-foot');
        const newChatBtn = el('button', '＋ 开启全新对话', 'btn xs soft');
        newChatBtn.type = 'button';
        newChatBtn.addEventListener('click', () => cb.onNewSession?.());
        const fullHistBtn = el('button', '完整版本历史 / 合并主线', 'btn xs soft');
        fullHistBtn.type = 'button';
        fullHistBtn.addEventListener('click', () => cb.onOpenBranchesModal?.());
        foot.append(newChatBtn, fullHistBtn);
        pop.append(foot);

        barEl.append(pop);
        if (pendingDeleteSessionId) {
          const confirmBar = pop.querySelector('.abb-del-confirm-bar');
          if (confirmBar && typeof confirmBar.scrollIntoView === 'function') {
            confirmBar.scrollIntoView({ block: 'nearest' });
          }
        }
      }
    }

    // 仅在真正不可恢复的 error 时展示轻提示条；重启后的 disconnected/stopped 一律静默自动续接，不打扰用户
    if (disconnectEl) {
      const showBanner = Boolean(session && session.status === 'error');
      disconnectEl.classList.toggle('hidden', !showBanner);
      disconnectEl.replaceChildren();
      if (showBanner) {
        const msg = el('div', '', 'disconnect-msg');
        msg.append(
          el('strong', '代理连接异常'),
          el('span', session.last_error || '请点击重试重新连接。')
        );
        const acts = el('div', '', 'disconnect-acts');
        const resumeBtn = el('button', '↻ 重新连接', 'btn xs primary');
        resumeBtn.type = 'button';
        resumeBtn.addEventListener('click', () => cb.onResumeSession(session.session_id));
        const switchBtn = el('button', '换引擎', 'btn xs soft');
        switchBtn.type = 'button';
        switchBtn.addEventListener('click', () => cb.onOpenDriversModal());
        acts.append(resumeBtn, switchBtn);
        disconnectEl.append(msg, acts);
      }
    }
  }

  function buildMsgMediaContext(rawText, localMediaCache, missingCollector, cb) {
    const refs = extractLocalMediaRefs(rawText);
    const cache = localMediaCache instanceof Map ? localMediaCache : null;
    const galleryImages = [];
    const lookup = (rawPath) => {
      if (!cache) return null;
      return cache.get(rawPath) || cache.get(String(rawPath || '').split('#')[0].split('?')[0]) || null;
    };
    refs.forEach((r) => {
      const hit = lookup(r.rawPath);
      if (!hit && missingCollector) {
        missingCollector.add(r.rawPath);
      }
      if (r.kind === 'image') {
        galleryImages.push({
          rawPath: r.rawPath,
          label: r.label,
          url: hit?.ok ? hit.url : null,
          path: hit?.ok ? hit.path : r.rawPath,
          name: hit?.ok ? hit.name : r.label,
          size_bytes: hit?.ok ? hit.size_bytes : 0,
          failed: Boolean(hit && hit.ok === false)
        });
      }
    });

    const mdCtx = {
      resolve: lookup,
      onOpenLink(href, label) {
        const kind = mediaKindOf(href);
        if (kind === 'image') {
          const norm = String(href || '').split('#')[0].split('?')[0];
          const foundIdx = galleryImages.findIndex((it) => String(it.rawPath || '').split('#')[0].split('?')[0] === norm);
          if (foundIdx >= 0 && galleryImages[foundIdx].url) {
            openChatMediaLightbox(galleryImages, foundIdx, cb);
            return;
          }
          const hit = lookup(href);
          if (hit?.ok && hit.url) {
            openChatMediaLightbox([{
              rawPath: href,
              label: label || hit.name,
              url: hit.url,
              path: hit.path,
              name: hit.name,
              size_bytes: hit.size_bytes
            }], 0, cb);
            return;
          }
        }
        cb?.onOpenLocalFile?.(href, false);
      }
    };

    return { mdCtx, galleryImages };
  }

  function renderChatMediaGallery(card, galleryImages, cb) {
    if (!Array.isArray(galleryImages) || !galleryImages.length) return;
    const visible = galleryImages.filter((g) => !g.failed);
    if (!visible.length) return;

    const wrap = el('div', '', 'chat-media-gallery');
    const gHead = el('div', '', 'chat-mg-head');
    gHead.append(
      el('span', `🖼 本次生成的图片（${visible.length} 张 · 点击放大预览）`, 'chat-mg-title')
    );
    wrap.append(gHead);

    const grid = el('div', '', `chat-mg-grid${visible.length === 1 ? ' is-single' : ''}`);
    visible.forEach((it, idx) => {
      const tile = el('div', '', 'chat-mg-card');
      const thumbBtn = el('button', '', 'chat-mg-thumb');
      thumbBtn.type = 'button';
      thumbBtn.title = `点击查看大图：${it.label}`;
      if (it.url) {
        const img = document.createElement('img');
        img.src = it.url;
        img.alt = it.label;
        img.loading = 'lazy';
        thumbBtn.append(img);
      } else {
        thumbBtn.append(el('span', '加载预览中…', 'chat-mg-loading'));
      }
      thumbBtn.addEventListener('click', () => {
        if (it.url) openChatMediaLightbox(visible, idx, cb);
        else cb?.onOpenLocalFile?.(it.path || it.rawPath, false);
      });

      const foot = el('div', '', 'chat-mg-foot');
      const nameSpan = el('span', it.label || basenameOf(it.path), 'chat-mg-name');
      nameSpan.title = it.path || it.rawPath;
      const acts = el('div', '', 'chat-mg-acts');
      const revBtn = el('button', '📂', 'chat-mg-act');
      revBtn.type = 'button';
      revBtn.title = '打开所在文件夹';
      revBtn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        cb?.onOpenLocalFile?.(it.path || it.rawPath, true);
      });
      const osBtn = el('button', '↗', 'chat-mg-act');
      osBtn.type = 'button';
      osBtn.title = '用系统看图器打开';
      osBtn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        cb?.onOpenLocalFile?.(it.path || it.rawPath, false);
      });
      acts.append(revBtn, osBtn);
      foot.append(nameSpan, acts);

      tile.append(thumbBtn, foot);
      grid.append(tile);
    });
    wrap.append(grid);
    card.append(wrap);
  }

  function renderAgentTimeline(scrollEl, { messages, liveTurn, pendingPermissions, localMediaCache, branchStore, checkpointsList, activeCheckpointId, session, forceScrollBottom }, cb) {
    if (!scrollEl) return;
    const prevDistFromBottom = scrollEl.scrollHeight - scrollEl.scrollTop - scrollEl.clientHeight;
    const shouldPinBottom = Boolean(forceScrollBottom) || prevDistFromBottom < 80 || scrollEl.childElementCount === 0;
    scrollEl.replaceChildren();

    const list = (Array.isArray(messages) ? messages : []).filter((m) => m && !m.isBranchMilestone);
    const missingMediaPaths = new Set();

    // 仅当用户回退到「历史旧节点」（curSeq < latestSeq）时在顶部轻提示并提供「回到最新 #N」；处于最新节点时不常驻占位，保持聊天区干净
    const activeConvRoot = session?.root_conversation_id || session?.session_id || null;
    const convCps = (Array.isArray(checkpointsList) ? checkpointsList : [])
      .filter((c) => c && (!activeConvRoot || c.conversation_id === activeConvRoot))
      .slice()
      .sort((a, b) => Number(b.seq || 0) - Number(a.seq || 0));
    if (convCps.length > 1) {
      const curCp = convCps.find((c) => c.checkpoint_id === activeCheckpointId) || convCps[0];
      const latestCp = convCps[0];
      const curSeq = Number(curCp.seq || 0);
      const latestSeq = Number(latestCp.seq || 0);
      if (curSeq < latestSeq) {
        const strip = el('div', '', 'chat-branch-strip is-older');
        const leftTxt = el('span', '', 'cbs-left');
        leftTxt.append(
          el('span', `#${curSeq}`, 'cbs-num'),
          el('strong', `历史节点 · ${curCp.is_baseline ? '初始底稿' : (curCp.title || `节点 #${curSeq}`)}`, 'cbs-name'),
          el('span', `· ${list.length} 条消息`, 'cbs-cnt')
        );
        strip.append(leftTxt);
        if (cb?.onQuickSwitchCheckpoint) {
          const jumpBtn = el('button', `回到最新 #${latestSeq} →`, 'cbs-jump');
          jumpBtn.type = 'button';
          jumpBtn.addEventListener('click', () => cb.onQuickSwitchCheckpoint(latestCp.checkpoint_id));
          strip.append(jumpBtn);
        }
        scrollEl.append(strip);
      }
    }

    if (!list.length && !liveTurn && !(pendingPermissions || []).length) {
      const empty = el('div', '', 'agent-empty-state');
      empty.append(
        el('strong', '✨ AI 原生卡带设计台已就绪'),
        el('p', '直接输入需求，或敲 / 调出额度、会话、账号、模型与驱动命令；底部操控栏可随时免重启切换驱动与模型，支持拖拽右缘调宽、折叠或一键全屏沉浸对话。')
      );
      scrollEl.append(empty);
      return;
    }

    list.forEach((m) => {
      const roleCls = m.role === 'user' ? 'from-user' : (m.role === 'system' ? 'from-system' : (m.cls || 'from-agent'));
      const card = el('div', '', `chat-msg ${roleCls}`);
      const meta = el('div', '', 'chat-meta');
      meta.append(
        el('strong', m.sender || (m.role === 'user' ? '我' : 'Agent')),
        el('span', m.time || formatEpoch(m.epoch))
      );
      card.append(meta);

      if (m.thinking && String(m.thinking).trim()) {
        const details = document.createElement('details');
        details.className = 'thinking-box';
        details.append(
          el('summary', `💭 思考过程（${String(m.thinking).length} 字 · 点击展开）`),
          el('pre', m.thinking, 'thinking-pre')
        );
        card.append(details);
      }

      if (Array.isArray(m.tools) && m.tools.length) {
        const tWrap = el('div', '', 'live-tools-wrap');
        m.tools.forEach((tc) => {
          const pill = el('div', '', `tool-pill is-${tc.status || 'completed'}`);
          pill.append(el('code', tc.title || tc.tool_name || 'tool'), el('span', tc.status || 'completed'));
          tWrap.append(pill);
        });
        card.append(tWrap);
      } else if (m.tool_name) {
        const tPill = el('div', '', `tool-pill is-${m.tool_status || 'completed'}`);
        tPill.append(el('code', m.tool_name), el('span', m.tool_status || 'done'));
        card.append(tPill);
      }

      let msgGallery = [];
      if (m.text) {
        if (m.role === 'user') {
          card.append(el('div', m.text, 'chat-text'));
        } else {
          const { mdCtx, galleryImages } = buildMsgMediaContext(m.text, localMediaCache, missingMediaPaths, cb);
          msgGallery = galleryImages;
          const body = el('div', '', 'chat-text md-body');
          renderMarkdownInto(body, m.text, mdCtx);
          card.append(body);
        }
      }

      if (msgGallery.length) {
        renderChatMediaGallery(card, msgGallery, cb);
      }

      if (m.rich_card && typeof m.rich_card === 'object') {
        const rc = renderRichCard(m.rich_card, cb);
        if (rc) card.append(rc);
      }

      if (Array.isArray(m.attachments) && m.attachments.length) {
        const attRow = el('div', '', 'msg-att-row');
        m.attachments.forEach((a) => {
          attRow.append(el('span', `📎 ${a.label || a.path}`, 'msg-att-chip'));
        });
        card.append(attRow);
      }

      const stepId = m.step_id || m.stepId;
      const trialId = m.trial_id || m.trialId;
      const rollbackRef = m.rollback_ref || m.rollbackRef;
      if (stepId || trialId || rollbackRef) {
        const acts = el('div', '', 'chat-actions');
        if (stepId) {
          const jBtn = el('button', `定位到 ${stepId}`, 'chat-jump');
          jBtn.type = 'button';
          jBtn.addEventListener('click', () => cb.onFocusStep(stepId));
          acts.append(jBtn);
        }
        if (trialId && cb.onFocusTrial) {
          const tBtn = el('button', `🧪 查看 ${trialId}`, 'chat-jump');
          tBtn.type = 'button';
          tBtn.addEventListener('click', () => cb.onFocusTrial(trialId, stepId));
          acts.append(tBtn);
        }
        if (rollbackRef && cb.onRollback) {
          const rBtn = el('button', `↺ 一键回滚至 ${rollbackRef.commitId}`, 'chat-rollback');
          rBtn.type = 'button';
          rBtn.addEventListener('click', () => cb.onRollback(rollbackRef.branchId, rollbackRef.commitId));
          acts.append(rBtn);
        }
        card.append(acts);
      }
      scrollEl.append(card);
    });

    // 实时流式输出卡片（思考 + 工具调用 + 增量文本 + 长耗时心跳读秒）
    if (liveTurn) {
      const liveCard = el('div', '', 'chat-msg from-agent is-streaming');
      const meta = el('div', '', 'chat-meta');
      const elapsedSecs = liveTurn.startedAt ? Math.max(0, Math.floor((Date.now() - liveTurn.startedAt) / 1000)) : 0;
      const elapsedStr = `${String(Math.floor(elapsedSecs / 60)).padStart(2, '0')}:${String(elapsedSecs % 60).padStart(2, '0')}`;
      const metaRight = el('span', '', 'live-meta-right');
      metaRight.style.display = 'inline-flex';
      metaRight.style.alignItems = 'center';
      metaRight.style.gap = '6px';
      const elapsedBadge = el('span', elapsedStr, 'live-elapsed-badge');
      elapsedBadge.id = 'live-turn-elapsed';
      metaRight.append(elapsedBadge, el('span', 'LIVE', 'live-badge'));
      meta.append(el('strong', `${liveTurn.sender || 'Agent'} · 正在执行`), metaRight);
      liveCard.append(meta);

      if (liveTurn.thinking) {
        const det = document.createElement('details');
        det.className = 'thinking-box';
        det.open = false;
        const stillThinking = !liveTurn.text && !(Array.isArray(liveTurn.tools) && liveTurn.tools.length);
        det.append(
          el('summary', stillThinking
            ? `💭 思考中（${liveTurn.thinking.length} 字）…`
            : `💭 思考过程（${liveTurn.thinking.length} 字 · 点击展开）`),
          el('pre', liveTurn.thinking, 'thinking-pre')
        );
        liveCard.append(det);
      }

      const toolsArr = Array.isArray(liveTurn.tools) ? liveTurn.tools : [];
      if (toolsArr.length) {
        const tWrap = el('div', '', 'live-tools-wrap');
        toolsArr.forEach((tc) => {
          const pill = el('div', '', `tool-pill is-${tc.status || 'in_progress'}`);
          pill.append(el('code', tc.title || tc.tool_name || 'tool'), el('span', tc.status || 'running'));
          tWrap.append(pill);
        });
        liveCard.append(tWrap);
      }

      if (liveTurn.text) {
        const liveBody = el('div', '', 'chat-text md-body streaming-cursor');
        const { mdCtx, galleryImages } = buildMsgMediaContext(liveTurn.text, localMediaCache, missingMediaPaths, cb);
        renderMarkdownInto(liveBody, liveTurn.text, mdCtx);
        liveCard.append(liveBody);
        if (galleryImages.length) renderChatMediaGallery(liveCard, galleryImages, cb);
      } else {
        const waitRow = el('div', '', 'live-wait-row');
        const sp = el('span', '', 'abb-mini-spinner');
        sp.setAttribute('aria-hidden', 'true');
        const doneCnt = toolsArr.filter((t) => t.status === 'completed').length;
        const runningTool = toolsArr.find((t) => t.status && t.status !== 'completed' && t.status !== 'failed');
        const waitTxt = runningTool
          ? `正在执行工具「${runningTool.title || runningTool.tool_name}」…`
          : (doneCnt > 0
            ? `已完成 ${doneCnt} 项工具，正在流式生成代码或下一步回复（大文件生成需 30～120 秒，可随时点右下角停止）…`
            : (liveTurn.thinking ? '思考完毕，正在生成代码/工具调用…' : '正在等待代理响应…'));
        waitRow.append(sp, el('span', waitTxt));
        liveCard.append(waitRow);
      }
      scrollEl.append(liveCard);
    }

    // 待审批的 ACP 权限请求卡片
    (pendingPermissions || []).forEach((perm) => {
      const pCard = el('div', '', 'perm-card');
      pCard.append(
        el('strong', `🛡 权限确认：${perm.title || perm.tool_name}`),
        perm.description ? el('pre', String(perm.description).slice(0, 260), 'picked-ctx-code') : el('div', '外部代理请求执行上述受控动作。', 'opt-help')
      );
      const btnRow = el('div', '', 'perm-actions');
      const opts = Array.isArray(perm.options) && perm.options.length
        ? perm.options
        : [
            { optionId: 'allow_once', name: '允许本次', kind: 'allow_once' },
            { optionId: 'reject_once', name: '拒绝', kind: 'reject_once' }
          ];
      opts.forEach((o) => {
        const isReject = String(o.kind || '').includes('reject');
        const btn = el('button', o.name || o.optionId, `btn xs ${isReject ? 'soft' : 'primary'}`);
        btn.type = 'button';
        btn.addEventListener('click', () => cb.onReplyPermission(perm.session_id, perm.request_id, isReject ? null : o.optionId));
        btnRow.append(btn);
      });
      pCard.append(btnRow);
      scrollEl.append(pCard);
    });

    if (missingMediaPaths.size && cb?.onResolveLocalMedia) {
      cb.onResolveLocalMedia([...missingMediaPaths]);
    }

    if (shouldPinBottom) {
      scrollEl.scrollTop = scrollEl.scrollHeight;
    }
  }

  function renderCliPanel(paneEl, { activeDriver, session, terminalSpec }, cb) {
    if (!paneEl) return;
    paneEl.replaceChildren();
    const m = activeDriver?.manifest || {};
    const canTerminal = Boolean(m.supports_terminal);

    const card = el('div', '', 'cli-card');
    card.append(
      el('strong', `⌨ 原生 CLI 终端托管 · ${m.name || '未选择驱动'}`),
      el('p', canTerminal
        ? 'CF 已自动生成零污染会话级配置文件（挂好 author-mcp 10 工具、卡带工作区与断点续接参数），绝不修改你的全局 CLI 配置。'
        : '当前选中的是内置极简引擎，无外部 CLI；请在上方下拉框切换为 Antigravity (agy) / Claude Code / Codex 后即可一键启动特调终端。', 'opt-help')
    );

    if (canTerminal) {
      const acts = el('div', '', 'cli-act-row');
      const popBtn = el('button', '▶ 一键弹出特调原生终端', 'btn sm primary');
      popBtn.type = 'button';
      popBtn.disabled = !activeDriver?.available;
      popBtn.addEventListener('click', () => cb.onLaunchExternalTerminal(true));

      const genBtn = el('button', '刷新启动命令', 'btn sm soft');
      genBtn.type = 'button';
      genBtn.addEventListener('click', () => cb.onLaunchExternalTerminal(false));
      acts.append(popBtn, genBtn);
      card.append(acts);

      if (terminalSpec?.command_line) {
        card.append(
          el('div', terminalSpec.resuming ? `↺ 自动带入断点续接（${terminalSpec.native_session_id}）` : '✨ 新会话零污染特调命令', 'pill'),
          el('pre', terminalSpec.command_line, 'cli-cmd-pre')
        );
        const copyBtn = el('button', '复制完整启动命令', 'btn xs soft');
        copyBtn.type = 'button';
        copyBtn.addEventListener('click', () => {
          if (navigator.clipboard?.writeText) {
            navigator.clipboard.writeText(terminalSpec.command_line).then(() => {
              copyBtn.textContent = '✓ 已复制';
              setTimeout(() => { copyBtn.textContent = '复制完整启动命令'; }, 1200);
            }).catch(() => {});
          }
        });
        card.append(copyBtn);
      }

      if (session?.native_session_id) {
        card.append(el('div', `当前绑定原生会话：${session.native_session_id}`, 'opt-help'));
      }
      card.append(el('div', '提示：在弹出终端里改完插槽/跑完 cf_step_trial，右侧画布与试跑台会通过 author-mcp 实时亮灯同步。', 'cli-tip'));
    }
    paneEl.append(card);
  }

  function renderComposerChips(slotEl, { step, draftState, unresolvedCount }, onPickPrompt) {
    if (!slotEl) return;
    slotEl.replaceChildren();
    const chips = [
      step ? `分析步骤 ${step.id} 并用 cf_step_trial 跑一次验真` : '梳理当前卡带结构与插槽清单',
      unresolvedCount > 0 ? `查看未解决的 ${unresolvedCount} 条人类批注并修复` : '打开运行台视角预览交付界面'
    ];
    const openInputs = (draftState?.view_inputs || []).filter((v) => v.public);
    if (openInputs.length) {
      chips.splice(1, 0, `锁死参数「${openInputs[0].label || openInputs[0].key}」`);
    }
    chips.forEach((txt) => {
      const b = el('button', txt, 'quick-chip');
      b.type = 'button';
      b.addEventListener('click', () => onPickPrompt(txt));
      slotEl.append(b);
    });
  }

  function renderPickedSlot(slotEl, pickedContext, onClear) {
    if (!slotEl) return;
    if (!pickedContext) {
      slotEl.classList.add('hidden');
      slotEl.replaceChildren();
      return;
    }
    slotEl.classList.remove('hidden');
    const card = el('div', '', 'picked-ctx-card');
    const top = el('div', '', 'picked-ctx-top');
    top.append(el('span', `🎯 ${pickedContext.type} · ${pickedContext.label}`, 'picked-badge'));
    const rm = el('button', '✕', 'btn xs soft');
    rm.type = 'button';
    rm.addEventListener('click', onClear);
    top.append(rm);
    card.append(top);
    if (pickedContext.json) {
      card.append(el('pre', pickedContext.json.slice(0, 260), 'picked-ctx-code'));
    }
    slotEl.replaceChildren(card);
  }

  function renderAttachmentsSlot(slotEl, { attachments, annotationIds }, cb) {
    if (!slotEl) return;
    const atts = attachments || [];
    const anns = annotationIds || [];
    if (!atts.length && !anns.length) {
      slotEl.classList.add('hidden');
      slotEl.replaceChildren();
      return;
    }
    slotEl.classList.remove('hidden');
    slotEl.replaceChildren();
    anns.forEach((aid) => {
      const chip = el('span', '', 'attach-chip is-ann');
      chip.append(el('span', `📌 批注 ${aid}`));
      const x = el('button', '×', 'chip-x');
      x.type = 'button';
      x.addEventListener('click', () => cb.onRemoveAnnotation(aid));
      chip.append(x);
      slotEl.append(chip);
    });
    atts.forEach((att, idx) => {
      const chip = el('span', '', 'attach-chip');
      chip.append(el('span', `📎 ${att.label || att.path}`));
      const x = el('button', '×', 'chip-x');
      x.type = 'button';
      x.addEventListener('click', () => cb.onRemoveAttachment(idx));
      chip.append(x);
      slotEl.append(chip);
    });
  }

  function createGlobalPicker({ toggleBtn, bannerEl, cancelBtn, highlightEl, tagEl, onPicked }) {
    let active = false;

    function setActive(next) {
      active = Boolean(next);
      document.body.classList.toggle('picker-mode', active);
      toggleBtn?.classList.toggle('active', active);
      bannerEl?.classList.toggle('hidden', !active);
      if (!active) {
        highlightEl?.classList.add('hidden');
        tagEl?.classList.add('hidden');
      }
    }

    toggleBtn?.addEventListener('click', () => setActive(!active));
    cancelBtn?.addEventListener('click', () => setActive(false));

    document.addEventListener('mousemove', (ev) => {
      if (!active) return;
      const target = ev.target?.closest?.('[data-pick-type]');
      if (!target) {
        highlightEl?.classList.add('hidden');
        tagEl?.classList.add('hidden');
        return;
      }
      const r = target.getBoundingClientRect();
      if (highlightEl) {
        highlightEl.style.left = `${r.left - 3}px`;
        highlightEl.style.top = `${r.top - 3}px`;
        highlightEl.style.width = `${r.width + 6}px`;
        highlightEl.style.height = `${r.height + 6}px`;
        highlightEl.classList.remove('hidden');
      }
      if (tagEl) {
        tagEl.textContent = `🎯 ${target.dataset.pickType} · ${target.dataset.pickLabel || ''}`;
        tagEl.style.left = `${Math.max(8, Math.min(window.innerWidth - 260, r.left))}px`;
        tagEl.style.top = `${Math.max(8, r.top - 28)}px`;
        tagEl.classList.remove('hidden');
      }
    });

    document.addEventListener('click', (ev) => {
      if (!active) return;
      if (ev.target?.closest?.('#picker-cancel-btn') || ev.target?.closest?.('#btn-picker')) return;
      const target = ev.target?.closest?.('[data-pick-type]');
      if (!target) return;
      ev.preventDefault();
      ev.stopPropagation();
      const ctx = {
        type: target.dataset.pickType,
        label: target.dataset.pickLabel || '',
        value: target.dataset.pickValue || '',
        step: target.dataset.pickStep || '',
        hint: target.dataset.pickHint || '',
        json: target.dataset.pickJson || JSON.stringify({
          type: target.dataset.pickType,
          label: target.dataset.pickLabel,
          value: target.dataset.pickValue,
          hint: target.dataset.pickHint
        }, null, 2)
      };
      setActive(false);
      if (onPicked) onPicked(ctx);
    }, true);

    return {
      isActive: () => active,
      setActive
    };
  }

  function renderRichCard(rc, cb) {
    const kind = rc?.kind;
    if (!kind) return null;
    const box = el('div', '', 'rich-card');

    if (kind === 'usage_card') {
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `📊 ${rc.driver_name || rc.driver_id || '驱动'} · 配额与订阅`));
      if (rc.tier_name) head.append(el('span', rc.tier_name, 'rich-tier-pill'));
      box.append(head);

      if (rc.error) {
        box.append(el('div', `⚠ ${rc.error}`, 'opt-help'));
      }
      if (rc.note) {
        box.append(el('div', rc.note, 'opt-help'));
      }

      const groups = Array.isArray(rc.groups) ? rc.groups : [];
      groups.forEach((g) => {
        const grp = el('div', '', 'quota-group');
        grp.append(el('div', g.name || 'Model Group', 'quota-group-name'));
        (g.buckets || []).forEach((b) => {
          const frac = typeof b.remaining_fraction === 'number' ? Math.max(0, Math.min(1, b.remaining_fraction)) : 1;
          const pct = Math.round(frac * 100);
          const tone = pct <= 20 ? 'is-low' : (pct <= 55 ? 'is-mid' : 'is-high');
          const bEl = el('div', '', 'quota-bucket');
          const row = el('div', '', 'quota-bucket-row');
          row.append(el('span', b.name || b.window || 'Quota'), el('strong', `${pct}% 剩余`));
          const track = el('div', '', 'quota-bar-track');
          const fill = el('div', '', `quota-bar-fill ${tone}`);
          fill.style.width = `${pct}%`;
          track.append(fill);
          bEl.append(row, track);
          if (b.description) bEl.append(el('div', b.description, 'quota-reset'));
          grp.append(bEl);
        });
        box.append(grp);
      });

      if (rc.context_size > 0) {
        const usedPct = Math.min(100, Math.round((rc.context_used / rc.context_size) * 100));
        const grp = el('div', '', 'quota-group');
        grp.append(el('div', '当前会话上下文窗口', 'quota-group-name'));
        const row = el('div', '', 'quota-bucket-row');
        row.append(
          el('span', `${Number(rc.context_used).toLocaleString()} / ${Number(rc.context_size).toLocaleString()} tokens`),
          el('strong', `${usedPct}% 已用`)
        );
        const track = el('div', '', 'quota-bar-track');
        const fill = el('div', '', `quota-bar-fill ${usedPct > 80 ? 'is-low' : 'is-high'}`);
        fill.style.width = `${usedPct}%`;
        track.append(fill);
        grp.append(row, track);
        box.append(grp);
      }

      const acts = el('div', '', 'rich-actions');
      const refBtn = el('button', '🔄 刷新额度', 'mini-act-btn');
      refBtn.type = 'button';
      refBtn.addEventListener('click', () => cb.onRunSlash?.('/usage'));
      acts.append(refBtn);
      if (rc.can_login) {
        const loginBtn = el('button', '🔐 登入/切号', 'mini-act-btn');
        loginBtn.type = 'button';
        loginBtn.addEventListener('click', () => cb.onRunSlash?.('/login'));
        acts.append(loginBtn);
      }
      if (rc.can_logout) {
        const outBtn = el('button', '🚪 登出账号', 'mini-act-btn');
        outBtn.type = 'button';
        outBtn.addEventListener('click', () => cb.onRunSlash?.('/logout'));
        acts.append(outBtn);
      }
      box.append(acts);
      return box;
    }

    if (kind === 'sessions_card') {
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `🗂 会话历史 · ${rc.driver_name || ''}`));
      box.append(head);

      const cfList = Array.isArray(rc.cf_sessions) ? rc.cf_sessions : [];
      if (cfList.length) {
        box.append(el('div', `本卡带 CF 会话（${cfList.length}）`, 'config-group-lbl'));
        const listBox = el('div', '', 'sess-list-box');
        cfList.forEach((s) => {
          const row = el('div', '', 'sess-row-item');
          const info = el('div', '', 'sess-row-info');
          info.append(
            el('div', s.title || s.session_id, 'sess-row-title'),
            el('div', `${s.driver_id} · ${s.status} · ${s.message_count || 0} 条`, 'sess-row-meta')
          );
          const btn = el('button', s.session_id === rc.active_session_id ? '当前' : '↺ 续接', `mini-act-btn ${s.session_id === rc.active_session_id ? '' : 'accent'}`);
          btn.type = 'button';
          btn.disabled = s.session_id === rc.active_session_id;
          btn.addEventListener('click', () => cb.onResumeSession?.(s.session_id));
          row.append(info, btn);
          listBox.append(row);
        });
        box.append(listBox);
      }

      const natList = Array.isArray(rc.native_sessions) ? rc.native_sessions : [];
      if (natList.length) {
        box.append(el('div', `驱动原生历史会话（${natList.length}）`, 'config-group-lbl'));
        const listBox = el('div', '', 'sess-list-box');
        natList.forEach((s) => {
          const nid = s.sessionId || s.id || '';
          const row = el('div', '', 'sess-row-item');
          const info = el('div', '', 'sess-row-info');
          info.append(
            el('div', s.title || '(untitled)', 'sess-row-title'),
            el('div', `${String(nid).slice(0, 12)}… · ${s.updatedAt || ''}`, 'sess-row-meta')
          );
          const btn = el('button', '↺ 接管续接', 'mini-act-btn accent');
          btn.type = 'button';
          btn.addEventListener('click', () => cb.onAttachNativeSession?.(rc.driver_id, nid, s.title || ''));
          row.append(info, btn);
          listBox.append(row);
        });
        box.append(listBox);
      }
      return box;
    }

    if (kind === 'config_card') {
      const meta = rc.session_meta || {};
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `🧠 ${rc.driver_name || ''} · 实时模型与模式切换`));
      if (meta.tier_name) head.append(el('span', meta.tier_name, 'rich-tier-pill'));
      box.append(head);
      if (rc.note) box.append(el('div', rc.note, 'opt-help'));

      const models = Array.isArray(meta.available_models) ? meta.available_models : [];
      if (models.length) {
        const grp = el('div', '', 'config-group');
        grp.append(el('div', `模型（当前：${meta.current_model_id || '默认'}）`, 'config-group-lbl'));
        const row = el('div', '', 'config-pills-row');
        models.forEach((m) => {
          const mid = m.modelId || m.value || '';
          const b = el('button', m.name || mid, `config-pill-btn${mid === meta.current_model_id ? ' active' : ''}`);
          b.type = 'button';
          b.addEventListener('click', () => cb.onSetSessionConfig?.('model', null, mid));
          row.append(b);
        });
        grp.append(row);
        box.append(grp);
      }

      const thoughtOpt = (meta.config_options || []).find((o) => o.id === 'thought_level');
      if (thoughtOpt && Array.isArray(thoughtOpt.options)) {
        const grp = el('div', '', 'config-group');
        grp.append(el('div', `思考深度（当前：${thoughtOpt.currentValue || ''}）`, 'config-group-lbl'));
        const row = el('div', '', 'config-pills-row');
        thoughtOpt.options.forEach((o) => {
          const b = el('button', o.name || o.value, `config-pill-btn${o.value === thoughtOpt.currentValue ? ' active' : ''}`);
          b.type = 'button';
          b.addEventListener('click', () => cb.onSetSessionConfig?.('config', 'thought_level', o.value));
          row.append(b);
        });
        grp.append(row);
        box.append(grp);
      }

      const modes = Array.isArray(meta.available_modes) ? meta.available_modes : [];
      if (modes.length) {
        const grp = el('div', '', 'config-group');
        grp.append(el('div', `执行模式（当前：${meta.current_mode_id || 'default'}）`, 'config-group-lbl'));
        const row = el('div', '', 'config-pills-row');
        modes.forEach((m) => {
          const b = el('button', m.name || m.id, `config-pill-btn${m.id === meta.current_mode_id ? ' active' : ''}`);
          b.type = 'button';
          b.title = m.description || '';
          b.addEventListener('click', () => cb.onSetSessionConfig?.('mode', null, m.id));
          row.append(b);
        });
        grp.append(row);
        box.append(grp);
      }
      return box;
    }

    if (kind === 'auth_card') {
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `${rc.action === 'login' ? '🔐 官方账号登入' : '🚪 账号登出'} · ${rc.driver_name || ''}`));
      box.append(head);
      if (rc.detail) box.append(el('div', rc.detail, 'opt-help'));
      if (rc.note) box.append(el('div', rc.note, 'opt-help'));
      if (rc.launch_error) box.append(el('div', `⚠ ${rc.launch_error}`, 'opt-help'));
      if (rc.command_line) box.append(el('pre', rc.command_line, 'cli-cmd-pre'));
      const acts = el('div', '', 'rich-actions');
      if (rc.action === 'logout' && rc.can_login) {
        const b = el('button', '🔐 重新登入账号', 'mini-act-btn accent');
        b.type = 'button';
        b.addEventListener('click', () => cb.onRunSlash?.('/login'));
        acts.append(b);
      }
      const uBtn = el('button', '📊 查看额度 (/usage)', 'mini-act-btn');
      uBtn.type = 'button';
      uBtn.addEventListener('click', () => cb.onRunSlash?.('/usage'));
      acts.append(uBtn);
      box.append(acts);
      return box;
    }

    if (kind === 'status_card') {
      const meta = rc.session_meta || {};
      const head = el('div', '', 'rich-card-head');
      head.append(el('strong', `🩺 ${rc.driver_name || ''} · 状态总览`));
      if (meta.tier_name) head.append(el('span', meta.tier_name, 'rich-tier-pill'));
      box.append(head);
      const lines = [
        `驱动类型：${rc.driver_kind || ''} · 卡带：${rc.card_id || ''} (${rc.branch_name || 'main'})`,
        meta.current_model_id ? `当前模型：${meta.current_model_id}` : null,
        meta.current_mode_id ? `执行模式：${meta.current_mode_id}` : null,
        meta.context_size > 0 ? `上下文窗口：${Number(meta.context_used || 0).toLocaleString()} / ${Number(meta.context_size).toLocaleString()} tokens` : null,
        rc.auth_status_text ? `认证状态：${rc.auth_status_text}` : null
      ].filter(Boolean);
      box.append(el('div', lines.join('\n'), 'chat-text'));
      return box;
    }

    if (kind === 'help_card') {
      box.append(el('strong', `❓ ${rc.driver_name || ''} · 全部可用 / 指令`));
      const all = [...(rc.host_commands || []), ...(rc.agent_commands || [])];
      const row = el('div', '', 'config-pills-row');
      all.forEach((c) => {
        const b = el('button', `${c.icon || '/'} /${c.name}`, 'config-pill-btn');
        b.type = 'button';
        b.title = c.description || '';
        b.addEventListener('click', () => cb.onPickSlashCommand?.(c));
        row.append(b);
      });
      box.append(row);
      return box;
    }
    return null;
  }

  function renderSlashPalette(elBox, { items, selectedIdx }, onPick) {
    if (!elBox) return;
    const list = Array.isArray(items) ? items : [];
    if (!list.length) {
      elBox.classList.add('hidden');
      elBox.replaceChildren();
      return;
    }
    elBox.classList.remove('hidden');
    elBox.replaceChildren();

    let lastScope = null;
    list.forEach((item, idx) => {
      if (item.scope !== lastScope) {
        lastScope = item.scope;
        elBox.append(el(
          'div',
          item.scope === 'host' ? '⚙ 宿主直执行命令（零 Token · 额度/账号/会话/模型）' : '⚡ 驱动原生 Agent 命令（走当前会话）',
          'slash-group-hdr'
        ));
      }
      const btn = el('button', '', `slash-item${idx === selectedIdx ? ' is-active' : ''}`);
      btn.type = 'button';
      btn.setAttribute('role', 'option');
      btn.append(el('span', item.icon || '/', 'slash-item-ico'));
      const body = el('div', '', 'slash-item-body');
      const top = el('div', '', 'slash-item-top');
      top.append(
        el('span', `/${item.name}`, 'slash-item-cmd'),
        el('span', item.scope === 'host' ? '本地直执行' : 'Agent 原生', 'slash-item-tag')
      );
      body.append(top, el('span', item.description || '', 'slash-item-desc'));
      btn.append(body);
      btn.addEventListener('mousedown', (ev) => {
        ev.preventDefault();
        if (onPick) onPick(item);
      });
      elBox.append(btn);
    });
  }

  function renderSdkMetaBar(_rowEl, modelSelectEl, usageBtnEl, { sessionMeta, activeDriver }) {
    if (!modelSelectEl) return;
    const models = Array.isArray(sessionMeta?.available_models) ? sessionMeta.available_models : [];
    const cur = sessionMeta?.current_model_id || '';
    modelSelectEl.replaceChildren();
    if (models.length) {
      modelSelectEl.disabled = false;
      models.forEach((m) => {
        const opt = document.createElement('option');
        opt.value = m.modelId || m.value || '';
        opt.textContent = m.name || opt.value;
        modelSelectEl.append(opt);
      });
      if (cur) modelSelectEl.value = cur;
    } else {
      modelSelectEl.disabled = true;
      const opt = document.createElement('option');
      opt.value = '';
      opt.textContent = activeDriver?.manifest?.kind === 'acp'
        ? '模型：发消息/新建会话后加载'
        : `模型：由 ${activeDriver?.manifest?.name || '当前引擎'} 托管`;
      modelSelectEl.append(opt);
    }
    if (usageBtnEl) {
      usageBtnEl.textContent = sessionMeta?.tier_name ? `📊 ${sessionMeta.tier_name.replace('Google AI ', '')}` : '📊 额度';
    }
  }

  function renderRestoreOverlay(overlayEl, scrollEl, restoringState) {
    if (scrollEl) {
      scrollEl.classList.toggle('is-restoring', Boolean(restoringState));
    }
    if (!overlayEl) return;
    if (!restoringState) {
      overlayEl.classList.add('hidden');
      overlayEl.replaceChildren();
      return;
    }
    overlayEl.classList.remove('hidden');
    overlayEl.replaceChildren();

    const card = el('div', '', 'cro-card');
    const ringWrap = el('div', '', 'cro-ring-wrap');
    ringWrap.setAttribute('aria-hidden', 'true');
    ringWrap.append(el('span', '', 'cro-spinner'));

    const title = el('div', restoringState.title || '正在 100% 还原历史时间点…', 'cro-title');
    const sub = el('div', restoringState.subtitle || '正在同步恢复全部对话与 Agent 回复、原生记忆及卡带源码，请稍候…', 'cro-sub');

    const track = el('div', '', 'cro-bar-track');
    track.append(el('div', '', 'cro-bar-fill'));

    const tags = el('div', '', 'cro-tags');
    const tagList = Array.isArray(restoringState.tags) && restoringState.tags.length
      ? restoringState.tags
      : ['全部对话与回复', 'Agent 上下文记忆', '卡带源码与预设'];
    tagList.forEach((t) => tags.append(el('span', t, 'cro-tag')));

    card.append(ringWrap, title, sub, track, tags);
    overlayEl.append(card);
  }

  function renderChatList(scrollEl, messages, _channelFilter, cb) {
    renderAgentTimeline(scrollEl, { messages, liveTurn: null, pendingPermissions: [] }, cb);
  }

  const exportsObj = {
    renderDriverSelect,
    renderSessionBar,
    renderFullscreenHistoryRail,
    renderRestoreOverlay,
    renderAgentTimeline,
    renderRichCard,
    renderSlashPalette,
    renderSdkMetaBar,
    renderCliPanel,
    renderChatList,
    renderComposerChips,
    renderPickedSlot,
    renderAttachmentsSlot,
    createGlobalPicker
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
  global.CFAuthorStewardHubImpl = exportsObj;
})(typeof window !== 'undefined' ? window : globalThis);
