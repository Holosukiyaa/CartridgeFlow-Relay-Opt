// Core Editorial Canvas2D Primitives (1920x1080)
// Shared by BOTH live 60fps browser Motion Lab AND headless Chrome 24fps MP4 renderer.

export const W = 1920;
export const H = 1080;

// Safe vertical layout zones for serious news broadcast:
//   Header masthead : y = 0 .. 112
//   Main stage      : y = 126 .. 864
//   Subtitle band   : y = 880 .. 1072
export const SAFE = {
  left: 88,
  right: 1832,
  width: 1744,
  top: 132,
  bottom: 856,
  subTop: 882,
};

export const FONTS = {
  sans: "'CFNotoSC', 'Noto Sans SC', 'Microsoft YaHei', sans-serif",
  num: "'CFBahn', 'Bahnschrift', 'Segoe UI', Arial, sans-serif",
  mono: "'CFMono', 'Consolas', monospace",
};

// Calm, authoritative Swiss easing (NO flashy bounce / promo slams!)
export const clamp = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
export const lerp = (a, b, t) => a + (b - a) * t;
export const seg = (t, a, b) => (b <= a ? (t >= a ? 1 : 0) : clamp((t - a) / (b - a)));
export const easeOut = t => 1 - Math.pow(1 - clamp(t), 3);
export const easeOutQuart = t => 1 - Math.pow(1 - clamp(t), 4);
export const easeInOut = t => {
  t = clamp(t);
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
};

export function fmtNum(n, decimals = 0) {
  if (decimals > 0) return Number(n).toFixed(decimals);
  return Math.round(n).toLocaleString('en-US');
}

export function txt(ctx, s, x, y, font, color, align = 'left', base = 'alphabetic') {
  ctx.font = font;
  ctx.fillStyle = color;
  ctx.textAlign = align;
  ctx.textBaseline = base;
  ctx.fillText(String(s ?? ''), x, y);
}

export function tw(ctx, s, font) {
  ctx.font = font;
  return ctx.measureText(String(s ?? '')).width;
}

const NO_BREAK_START = new Set([...'。，、；：！？）》】”’…,.!?;:)]}']);
export function tokenize(str) {
  const raw = String(str ?? '').match(/[A-Za-z0-9_./:+#%-]+|\s+|./g) || [];
  const out = [];
  for (const tok of raw) {
    if (out.length && NO_BREAK_START.has(tok)) out[out.length - 1] += tok;
    else out.push(tok);
  }
  return out;
}

export function wrapText(ctx, str, font, maxW, maxLines = 0) {
  ctx.font = font;
  const lines = [];
  for (const para of String(str ?? '').split('\n')) {
    let cur = '';
    for (const tok of tokenize(para.trim())) {
      const cand = cur ? cur + tok : tok.trimStart();
      if (!cur || ctx.measureText(cand).width <= maxW) cur = cand;
      else { lines.push(cur.trimEnd()); cur = tok.trimStart(); }
    }
    if (cur) lines.push(cur.trimEnd());
  }
  if (maxLines > 0 && lines.length > maxLines) {
    const cut = lines.slice(0, maxLines);
    let last = cut[cut.length - 1];
    while (last.length > 1 && ctx.measureText(last + '…').width > maxW) last = last.slice(0, -1);
    cut[cut.length - 1] = last.trimEnd() + '…';
    return cut;
  }
  return lines;
}

export function drawLines(ctx, lines, x, y, font, color, lineH, align = 'left') {
  ctx.font = font;
  ctx.fillStyle = color;
  ctx.textAlign = align;
  ctx.textBaseline = 'alphabetic';
  let cy = y;
  for (const line of lines) {
    ctx.fillText(line, x, cy);
    cy += lineH;
  }
  return cy;
}

// Fixed-width tabular numerals for steady, jitter-free counters
export function drawTabularNum(ctx, s, x, y, size, color, align = 'left') {
  const f = `800 ${size}px ${FONTS.num}`;
  ctx.font = f;
  const cw = ctx.measureText('0').width * 1.02;
  const str = String(s);
  const wOf = ch => (/[0-9]/.test(ch) ? cw : ctx.measureText(ch).width);
  let total = 0;
  for (const ch of str) total += wOf(ch);
  let cx = align === 'right' ? x - total : align === 'center' ? x - total / 2 : x;
  ctx.fillStyle = color;
  ctx.textBaseline = 'alphabetic';
  for (const ch of str) {
    const w = wOf(ch);
    ctx.textAlign = 'center';
    ctx.fillText(ch, cx + w / 2, y);
    cx += w;
  }
  return total;
}

export function drawPaperCanvas(ctx, T, opts = {}) {
  ctx.fillStyle = opts.desk ? T.desk : T.bg;
  ctx.fillRect(0, 0, W, H);
  if (opts.noGrid) return;

  // Fine architectural drafting grid (clean print-journalism aesthetic)
  ctx.strokeStyle = T.grid;
  ctx.lineWidth = 1;
  const step = 48;
  for (let x = step; x < W; x += step) {
    ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, H); ctx.stroke();
  }
  for (let y = step; y < H; y += step) {
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke();
  }
  if (!opts.noCross) {
    ctx.strokeStyle = T.cross;
    for (let x = 240; x < W; x += 240) {
      for (let y = 240; y < H; y += 240) {
        ctx.beginPath();
        ctx.moveTo(x - 5, y); ctx.lineTo(x + 5, y);
        ctx.moveTo(x, y - 5); ctx.lineTo(x, y + 5);
        ctx.stroke();
      }
    }
  }
}

export function drawCard(ctx, T, x, y, w, h, opts = {}) {
  ctx.save();
  if (opts.shadow !== false) {
    ctx.shadowColor = T.shadow;
    ctx.shadowBlur = opts.shadowBlur ?? 22;
    ctx.shadowOffsetY = opts.shadowY ?? 8;
  }
  ctx.fillStyle = opts.fill || T.surface;
  ctx.fillRect(x, y, w, h);
  ctx.restore();

  if (opts.topBar) {
    ctx.fillStyle = opts.topBar;
    ctx.fillRect(x, y, w, opts.topBarH ?? 4);
  }
  if (opts.leftBar) {
    ctx.fillStyle = opts.leftBar;
    ctx.fillRect(x, y, opts.leftBarW ?? 5, h);
  }
  ctx.strokeStyle = opts.border || T.border;
  ctx.lineWidth = opts.borderW ?? 1.5;
  ctx.strokeRect(x, y, w, h);
}

export function drawBadge(ctx, T, x, y, text, opts = {}) {
  const size = opts.size ?? 20;
  const f = `700 ${size}px ${FONTS.sans}`;
  const padX = opts.padX ?? 14;
  const h = opts.h ?? 34;
  const w = tw(ctx, text, f) + padX * 2;
  ctx.fillStyle = opts.bg || T.brandSoft;
  ctx.fillRect(x, y, w, h);
  if (opts.leftRule) {
    ctx.fillStyle = opts.fg || T.brand;
    ctx.fillRect(x, y, 4, h);
  }
  txt(ctx, text, x + padX, y + h - Math.round((h - size) / 2) - 2, f, opts.fg || T.brand);
  return w;
}

export function drawFittedImage(ctx, T, im, x, y, w, h, opts = {}) {
  if (!im || !im.naturalWidth) return null;
  const scale = opts.cover
    ? Math.max(w / im.naturalWidth, h / im.naturalHeight)
    : Math.min(w / im.naturalWidth, h / im.naturalHeight);
  const zoom = opts.zoom ?? 1;

  if (opts.cover) {
    const dw = im.naturalWidth * scale * zoom;
    const dh = im.naturalHeight * scale * zoom;
    const ox = x + (w - dw) / 2;
    const oy = y + (h - dh) / 2;
    ctx.save();
    ctx.beginPath(); ctx.rect(x, y, w, h); ctx.clip();
    if (opts.filter) ctx.filter = opts.filter;
    ctx.drawImage(im, ox, oy, dw, dh);
    ctx.filter = 'none';
    ctx.restore();
    return { x, y, w, h, scale, ox, oy };
  }

  const rw = im.naturalWidth * scale;
  const rh = im.naturalHeight * scale;
  const rx = x + (w - rw) / 2;
  const ry = y + (h - rh) / 2;

  ctx.save();
  if (opts.shadow !== false) {
    ctx.shadowColor = T.shadow;
    ctx.shadowBlur = opts.shadowBlur ?? 28;
    ctx.shadowOffsetY = 10;
  }
  ctx.fillStyle = T.surface;
  ctx.fillRect(rx, ry, rw, rh);
  ctx.restore();

  ctx.save();
  ctx.beginPath(); ctx.rect(rx, ry, rw, rh); ctx.clip();
  ctx.fillStyle = T.isLight ? '#FFFFFF' : '#202530';
  ctx.fillRect(rx, ry, rw, rh);
  const dw = rw * zoom, dh = rh * zoom;
  ctx.drawImage(im, rx + (rw - dw) / 2, ry + (rh - dh) / 2, dw, dh);
  ctx.restore();

  ctx.strokeStyle = T.border;
  ctx.lineWidth = 1.5;
  ctx.strokeRect(rx, ry, rw, rh);
  return { x: rx, y: ry, w: rw, h: rh, scale, ox: rx, oy: ry };
}

// Serious Broadsheet News Masthead (Clean horizontal editorial header, zero promo flash)
export function drawMasthead(ctx, T, spec, shot, t) {
  const brand = spec.brand_name || 'AI 晨报';
  const en = spec.brand_en || 'MORNING TECH BRIEF';
  const date = spec.date_label || '2026-12-08';

  // Top hairline bar
  ctx.fillStyle = T.bg;
  ctx.fillRect(0, 0, W, 98);
  ctx.fillStyle = T.borderStrong;
  ctx.fillRect(SAFE.left, 24, SAFE.width, 3);
  ctx.fillStyle = T.border;
  ctx.fillRect(SAFE.left, 94, SAFE.width, 1.5);

  // Brand lockup left
  ctx.fillStyle = T.brand;
  ctx.fillRect(SAFE.left, 42, 8, 34);
  txt(ctx, brand, SAFE.left + 20, 70, `900 30px ${FONTS.sans}`, T.ink);
  const bw = tw(ctx, brand, `900 30px ${FONTS.sans}`);
  txt(ctx, `${en}  ·  ${date}`, SAFE.left + 34 + bw, 68, `700 18px ${FONTS.num}`, T.muted);

  // Source citation center-right (calm slide-in on shot entry)
  if (shot.source_tag) {
    const ks = easeOut(seg(t, shot.a + 0.08, shot.a + 0.30));
    ctx.save();
    ctx.globalAlpha = ks;
    const srcText = `信源：${shot.source_tag}`;
    const idxText = shot.index_label || '';
    const idxW = idxText ? tw(ctx, idxText, `700 20px ${FONTS.sans}`) + 32 : 0;
    txt(ctx, srcText, SAFE.right - idxW - 16 + (1 - ks) * 14, 68, `600 19px ${FONTS.sans}`, T.muted, 'right');
    ctx.restore();
  }

  // Right index badge (e.g., "04 / 10 · 开源发布")
  if (shot.index_label) {
    const f = `700 19px ${FONTS.sans}`;
    const iw = tw(ctx, shot.index_label, f) + 26;
    ctx.fillStyle = T.surfaceAlt;
    ctx.fillRect(SAFE.right - iw, 42, iw, 36);
    txt(ctx, shot.index_label, SAFE.right - 13, 67, f, T.ink, 'right');
  }
}

// Calm Broadcast Subtitle Strip (News-first clarity, gentle fade-up, NO flashy slam!)
export function drawNewsCaption(ctx, T, cap, t) {
  if (!cap || t < cap.a || t >= cap.b) return;
  const k = easeOut(seg(t, cap.a, cap.a + 0.22));

  // Crisp elevated news caption band at bottom
  const bx = SAFE.left, by = 890, bw = SAFE.width, bh = 152;
  ctx.save();
  ctx.fillStyle = T.captionBg;
  ctx.fillRect(bx, by, bw, bh);
  ctx.strokeStyle = T.border;
  ctx.lineWidth = 1.5;
  ctx.strokeRect(bx, by, bw, bh);
  // Authoritative cobalt vertical left bar
  ctx.fillStyle = T.brand;
  ctx.fillRect(bx, by, 6, bh);

  // Measure & auto-fit single-line primary news caption
  const raw = String(cap.zh || '').replace(/\|/g, ' ');
  const tokens = raw.split(/(\{[^}]+\})/).filter(Boolean);
  let size = 44;
  while (size > 28) {
    let total = 0;
    for (const tk of tokens) {
      const hot = tk[0] === '{';
      const s = hot ? tk.slice(1, -1) : tk;
      total += tw(ctx, s, `900 ${size}px ${FONTS.sans}`) + (hot ? 20 : 0);
    }
    if (total <= bw - 76) break;
    size -= 2;
  }

  ctx.globalAlpha = k;
  let cx = bx + 34;
  const zhY = cap.sub ? by + 72 : by + 92;
  for (const tk of tokens) {
    const hot = tk[0] === '{';
    const s = hot ? tk.slice(1, -1) : tk;
    const f = `900 ${size}px ${FONTS.sans}`;
    const w = tw(ctx, s, f);
    if (hot) {
      const hk = easeOut(seg(t, cap.a + 0.08, cap.a + 0.34));
      if (cx > bx + 34) cx += 6;
      // Subtle paper highlighter wash (editorial print feel, calm & clear!)
      ctx.fillStyle = T.highlight;
      ctx.fillRect(cx - 6, zhY - size * 0.86, (w + 12) * hk, size * 1.06);
      txt(ctx, s, cx, zhY, f, T.highlightInk);
      cx += w + 12;
    } else {
      txt(ctx, s, cx, zhY, f, T.ink);
      cx += w;
    }
  }

  if (cap.sub) {
    const ks = easeOut(seg(t, cap.a + 0.10, cap.a + 0.30));
    ctx.globalAlpha = ks;
    txt(ctx, cap.sub, bx + 34, by + 122 + (1 - ks) * 6, `500 24px ${FONTS.sans}`, T.muted);
  }
  ctx.restore();
}

export function drawBottomProgress(ctx, T, t, totalDur) {
  ctx.fillStyle = T.border;
  ctx.fillRect(0, H - 5, W, 5);
  ctx.fillStyle = T.brand;
  ctx.fillRect(0, H - 5, W * clamp(t / Math.max(1, totalDur || 1)), 5);
}
