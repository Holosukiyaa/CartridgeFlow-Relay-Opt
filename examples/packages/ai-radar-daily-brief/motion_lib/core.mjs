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
  const nowT = (typeof globalThis !== 'undefined' && typeof globalThis.__CF_FRAME_T === 'number')
    ? globalThis.__CF_FRAME_T
    : 0;

  ctx.fillStyle = opts.desk ? T.desk : T.bg;
  ctx.fillRect(0, 0, W, H);

  // Living dark-studio drifting ambient spotlights (gives continuous depth & atmosphere)
  if (!T.isLight) {
    const gx1 = 420 + Math.sin(nowT * 0.38) * 210;
    const gy1 = 260 + Math.cos(nowT * 0.29) * 120;
    const g1 = ctx.createRadialGradient(gx1, gy1, 40, gx1, gy1, 680);
    g1.addColorStop(0, 'rgba(66, 130, 245, 0.11)');
    g1.addColorStop(1, 'rgba(20, 23, 29, 0)');
    ctx.fillStyle = g1;
    ctx.fillRect(0, 0, W, H);

    const gx2 = 1480 + Math.cos(nowT * 0.33) * 190;
    const gy2 = 740 + Math.sin(nowT * 0.41) * 110;
    const g2 = ctx.createRadialGradient(gx2, gy2, 40, gx2, gy2, 620);
    g2.addColorStop(0, 'rgba(239, 100, 88, 0.085)');
    g2.addColorStop(1, 'rgba(20, 23, 29, 0)');
    ctx.fillStyle = g2;
    ctx.fillRect(0, 0, W, H);
  }

  if (opts.noGrid) return;

  // Slowly drifting micro-telemetry drafting grid
  ctx.strokeStyle = T.grid;
  ctx.lineWidth = 1;
  const step = 48;
  const shiftX = (nowT * 10) % step;
  const shiftY = (nowT * 5.5) % step;
  for (let x = shiftX; x < W; x += step) {
    ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, H); ctx.stroke();
  }
  for (let y = shiftY; y < H; y += step) {
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke();
  }
  if (!opts.noCross) {
    ctx.strokeStyle = T.cross;
    for (let x = 240 + shiftX; x < W; x += 240) {
      for (let y = 240 + shiftY; y < H; y += 240) {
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

export function getAuditCropTop(im) {
  if (!im || !im.naturalWidth) return 0;
  if (im.naturalWidth === 1360 && im.naturalHeight === 928) return 48;
  if (im.naturalWidth === 1400 && im.naturalHeight === 954) return 54;
  return 0;
}

export function drawFittedImage(ctx, T, im, x, y, w, h, opts = {}) {
  if (!im || !im.naturalWidth) return null;
  const nowT = (typeof globalThis !== 'undefined' && typeof globalThis.__CF_FRAME_T === 'number')
    ? globalThis.__CF_FRAME_T
    : 0;

  // Automatically crop off internal pipeline audit header strip on evidence_origin_*.png for clean audience view!
  const cropAuditTop = getAuditCropTop(im);
  const srcW = im.naturalWidth;
  const srcH = im.naturalHeight - cropAuditTop;

  const scale = opts.cover
    ? Math.max(w / srcW, h / srcH)
    : Math.min(w / srcW, h / srcH);
  const autoBreath = opts.zoom === undefined && !opts.noDrift
    ? (1.0 + 0.036 * (0.5 - 0.5 * Math.cos(nowT * 0.46)))
    : 1.0;
  const zoom = (opts.zoom ?? 1) * autoBreath;

  if (opts.cover) {
    const dw = srcW * scale * zoom;
    const dh = srcH * scale * zoom;
    const ox = x + (w - dw) / 2;
    const oy = y + (h - dh) / 2;
    ctx.save();
    ctx.beginPath(); ctx.rect(x, y, w, h); ctx.clip();
    if (opts.filter) ctx.filter = opts.filter;
    ctx.drawImage(im, 0, cropAuditTop, srcW, srcH, ox, oy, dw, dh);
    ctx.filter = 'none';
    ctx.restore();
    return { x, y, w, h, scale, ox, oy };
  }

  const rw = srcW * scale;
  const rh = srcH * scale;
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
  ctx.drawImage(im, 0, cropAuditTop, srcW, srcH, rx + (rw - dw) / 2, ry + (rh - dh) / 2, dw, dh);
  ctx.restore();

  ctx.strokeStyle = T.border;
  ctx.lineWidth = 1.5;
  ctx.strokeRect(rx, ry, rw, rh);
  return { x: rx, y: ry, w: rw, h: rh, scale, ox: rx, oy: ry };
}

function fmtClock(sec) {
  const s = Math.max(0, Math.round(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${String(m).padStart(2, '0')}:${String(r).padStart(2, '0')}`;
}

function buildRulerChapters(spec) {
  if (Array.isArray(spec?.ruler_chapters) && spec.ruler_chapters.length) {
    return spec.ruler_chapters;
  }
  const shots = spec?.shots || [];
  if (!shots.length) return [];
  const chapters = [];
  for (const s of shots) {
    const a = Number(s.a || 0);
    const b = Number(s.b || (a + 8));
    let lbl = String(s.chapter || s.headline || '').trim();
    if (s.kind === 'morning_opener' || s.kind === 'agenda_rail') {
      lbl = '开场导览';
    } else if (s.kind === 'takeaway_closing') {
      lbl = '重点回顾';
    }
    const prev = chapters[chapters.length - 1];
    if (prev && prev.label === lbl) {
      prev.b = b;
    } else {
      chapters.push({ label: lbl || `片段 ${chapters.length + 1}`, a, b });
    }
  }
  return chapters;
}

// Top 1:1 Linear-Time Chapter Ruler & Real-Time Scale Progress Bar (facilitates direct video scrubbing!)
export function drawMasthead(ctx, T, spec, shot, t) {
  const chapters = buildRulerChapters(spec);
  const totalDur = Math.max(
    1,
    Number(spec?.duration_sec) || (chapters.length ? chapters[chapters.length - 1].b : 10),
  );

  // Solid studio top header backdrop (y=0..96)
  ctx.save();
  ctx.fillStyle = T.isLight ? '#ECEAE2' : '#0F1218';
  ctx.fillRect(0, 0, W, 96);
  ctx.fillStyle = T.isLight ? T.border : '#252D3D';
  ctx.fillRect(0, 95, W, 1.5);

  const rx0 = 44;
  const rx1 = W - 44;
  const rulerW = rx1 - rx0; // 1832px — 1:1 proportional to video player scrubber width!
  const clampedT = clamp(t, 0, totalDur);
  const playheadX = rx0 + (clampedT / totalDur) * rulerW;
  const warmCol = '#F59E0B';

  // 1. Segmented Chapter Topic Blocks (y=10..58)
  const blockY = 10;
  const blockH = 48;
  chapters.forEach((ch, idx) => {
    const xA = rx0 + (ch.a / totalDur) * rulerW;
    const xB = rx0 + (ch.b / totalDur) * rulerW;
    const bw = Math.max(4, xB - xA - 3);
    const isPast = clampedT >= ch.b;
    const isActive = clampedT >= ch.a && clampedT < ch.b;

    // Base block background
    ctx.fillStyle = isActive
      ? (T.isLight ? '#FFFFFF' : '#20293A')
      : isPast
        ? (T.isLight ? '#E3E0D6' : '#181E2B')
        : (T.isLight ? '#F5F4EF' : '#151922');
    ctx.fillRect(xA, blockY, bw, blockH);

    // Live fill inside active chapter block (or subtle completed tint on past blocks)
    if (isActive) {
      const localP = clamp((clampedT - ch.a) / Math.max(0.1, ch.b - ch.a), 0, 1);
      const fillGrad = ctx.createLinearGradient(xA, 0, xA + bw, 0);
      fillGrad.addColorStop(0, 'rgba(245, 158, 11, 0.30)');
      fillGrad.addColorStop(1, 'rgba(245, 158, 11, 0.12)');
      ctx.fillStyle = fillGrad;
      ctx.fillRect(xA, blockY, bw * localP, blockH);
      ctx.fillStyle = warmCol;
      ctx.fillRect(xA, blockY + blockH - 3, bw * localP, 3);
    } else if (isPast) {
      ctx.fillStyle = 'rgba(245, 158, 11, 0.10)';
      ctx.fillRect(xA, blockY, bw, blockH);
    }

    // Block border & active top highlight bar
    ctx.strokeStyle = isActive
      ? warmCol
      : (T.isLight ? T.border : '#2A3346');
    ctx.lineWidth = isActive ? 2.0 : 1.2;
    ctx.strokeRect(xA, blockY, bw, blockH);
    if (isActive) {
      ctx.fillStyle = warmCol;
      ctx.fillRect(xA, blockY, bw, 3.5);
    }

    // Clip chapter text cleanly inside block width
    if (bw >= 56) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(xA + 6, blockY + 2, bw - 12, blockH - 4);
      ctx.clip();

      const cleanLbl = String(ch.label || '').replace(/^\d+\s+/, (m) => m);
      const showTime = bw >= 92;
      const fontSz = bw < 118 ? 15 : 17;
      const lblFont = `${isActive ? '900' : '700'} ${fontSz}px ${FONTS.sans}`;
      const lblCol = isActive
        ? (T.isLight ? '#151B26' : '#FFFFFF')
        : isPast
          ? (T.isLight ? '#475569' : '#CBD5E1')
          : (T.isLight ? '#64748B' : '#8E9BB0');

      if (showTime) {
        const fitted = wrapText(ctx, cleanLbl, lblFont, bw - 16, 1)[0] || cleanLbl;
        txt(ctx, fitted, xA + 9, blockY + 23, lblFont, lblCol);
        const timeStr = isActive && bw >= 132
          ? `▶ ${fmtClock(clampedT)}`
          : fmtClock(ch.a);
        txt(
          ctx,
          timeStr,
          xA + 9,
          blockY + 42,
          `700 12.5px ${FONTS.num}`,
          isActive ? warmCol : '#7C8AA1',
        );
      } else {
        const shortLbl = cleanLbl.replace(/^\d+\s*/, '');
        const fitted = wrapText(ctx, shortLbl, lblFont, bw - 12, 1)[0] || shortLbl;
        txt(ctx, fitted, xA + bw / 2, blockY + 30, lblFont, lblCol, 'center');
      }
      ctx.restore();
    }
    void idx;
  });

  // 2. Precision Millimeter Scale Ruler (刻度尺, y=64..90)
  const railY = 74;
  // Unplayed ruler rail
  ctx.fillStyle = T.isLight ? '#D4D0C5' : '#262F40';
  ctx.fillRect(rx0, railY - 1.5, rulerW, 3);

  // Fine time scale ticks every 5 seconds & 15 seconds across total duration
  const tickStep = totalDur > 240 ? 10 : 5;
  for (let sec = 0; sec <= totalDur + 0.1; sec += tickStep) {
    const tx = rx0 + Math.min(1, sec / totalDur) * rulerW;
    const isMajorTime = (sec % (tickStep * 3)) === 0;
    const passed = sec <= clampedT;
    ctx.fillStyle = passed
      ? (isMajorTime ? warmCol : 'rgba(245, 158, 11, 0.65)')
      : (isMajorTime ? (T.isLight ? '#64748B' : '#64748B') : (T.isLight ? '#ABA69A' : '#364156'));
    const th = isMajorTime ? 10 : 5;
    ctx.fillRect(Math.round(tx) - 0.5, railY - th / 2, isMajorTime ? 1.6 : 1.0, th);
  }

  // Chapter boundary major divider ticks on the scale ruler
  chapters.forEach((ch) => {
    const tx = rx0 + (ch.a / totalDur) * rulerW;
    const passed = ch.a <= clampedT;
    ctx.fillStyle = passed ? warmCol : (T.isLight ? '#475569' : '#94A3B8');
    ctx.fillRect(Math.round(tx) - 1, railY - 8, 2.2, 16);
  });

  // Lit played ruler bar from start to playheadX
  const progGrad = ctx.createLinearGradient(rx0, 0, Math.max(rx0 + 10, playheadX), 0);
  progGrad.addColorStop(0, T.brand);
  progGrad.addColorStop(1, warmCol);
  ctx.fillStyle = progGrad;
  ctx.fillRect(rx0, railY - 2, Math.max(2, playheadX - rx0), 4);

  // Glowing Playhead Pointer Needle on the Scale Ruler (never slices across chapter title text!)
  ctx.save();
  ctx.shadowColor = warmCol;
  ctx.shadowBlur = 10;
  ctx.fillStyle = '#FFFFFF';
  ctx.fillRect(playheadX - 1.3, blockY + blockH + 2, 2.6, railY - (blockY + blockH) + 5);
  ctx.fillStyle = warmCol;
  ctx.beginPath();
  ctx.moveTo(playheadX - 6.5, railY + 12);
  ctx.lineTo(playheadX + 6.5, railY + 12);
  ctx.lineTo(playheadX, railY + 3);
  ctx.closePath();
  ctx.fill();
  ctx.restore();

  ctx.restore();
}

// Synchronized Sentence-by-Sentence Broadcast Speech-Bubble Subtitle Strip (points directly to Mascot Anchor!)
export function drawNewsCaption(ctx, T, cap, t, opts = {}) {
  if (!cap || t < cap.a || t >= cap.b) return;
  const k = easeOut(seg(t, cap.a, cap.a + 0.14));
  const hasMascot = opts.hasMascot !== false;

  const bx = SAFE.left;
  const by = 894;
  const bw = hasMascot ? 1440 : SAFE.width;
  const bh = 146;
  const fillCol = T.isLight ? 'rgba(255,255,255,0.97)' : 'rgba(15,18,25,0.96)';
  const borderCol = T.isLight ? T.border : '#384763';

  ctx.save();
  ctx.shadowColor = 'rgba(0,0,0,0.45)';
  ctx.shadowBlur = 24;
  ctx.shadowOffsetY = 6;
  ctx.fillStyle = fillCol;
  ctx.fillRect(bx, by, bw, bh);
  if (hasMascot) {
    // Speech-bubble pointer triangle on right edge pointing toward 胖橘's mouth!
    ctx.beginPath();
    ctx.moveTo(bx + bw, by + 20);
    ctx.lineTo(bx + bw + 18, by + 35);
    ctx.lineTo(bx + bw, by + 52);
    ctx.closePath();
    ctx.fill();
  }
  ctx.restore();

  ctx.save();
  ctx.strokeStyle = borderCol;
  ctx.lineWidth = 1.6;
  ctx.strokeRect(bx, by, bw, bh);
  if (hasMascot) {
    // Erase vertical border seam behind pointer and stroke pointer edges cleanly
    ctx.fillStyle = fillCol;
    ctx.fillRect(bx + bw - 2, by + 21, 4, 30);
    ctx.beginPath();
    ctx.moveTo(bx + bw, by + 20);
    ctx.lineTo(bx + bw + 18, by + 35);
    ctx.lineTo(bx + bw, by + 52);
    ctx.stroke();
  }

  // Crisp brand accent bar on left
  ctx.fillStyle = T.brand;
  ctx.fillRect(bx, by, 7, bh);

  // Measure & auto-fit spoken sentence (44px down to 25px) inside speech bubble width
  const raw = String(cap.zh || '').replace(/\|/g, ' ');
  const tokens = raw.split(/(\{[^}]+\})/).filter(Boolean);
  let size = 43;
  while (size > 25) {
    let total = 0;
    for (const tk of tokens) {
      const hot = tk[0] === '{';
      const s = hot ? tk.slice(1, -1) : tk;
      total += tw(ctx, s, `900 ${size}px ${FONTS.sans}`) + (hot ? 22 : 0);
    }
    if (total <= bw - 74) break;
    size -= 2;
  }

  const slideX = (1 - k) * 8;
  ctx.globalAlpha = 0.35 + 0.65 * k;
  let cx = bx + 34 + slideX;
  const zhY = cap.sub ? by + 68 : by + 88;
  for (const tk of tokens) {
    const hot = tk[0] === '{';
    const s = hot ? tk.slice(1, -1) : tk;
    const f = `900 ${size}px ${FONTS.sans}`;
    const w = tw(ctx, s, f);
    if (hot) {
      const hk = easeOut(seg(t, cap.a + 0.04, cap.a + 0.24));
      if (cx > bx + 34 + slideX) cx += 6;
      ctx.fillStyle = T.isLight ? T.highlight : '#243E6E';
      ctx.fillRect(cx - 8, zhY - size * 0.86, (w + 16) * hk, size * 1.08);
      if (!T.isLight) {
        ctx.fillStyle = T.brand;
        ctx.fillRect(cx - 8, zhY + size * 0.20, (w + 16) * hk, 3);
      }
      txt(ctx, s, cx, zhY, f, T.isLight ? T.highlightInk : '#FFFFFF');
      cx += w + 14;
    } else {
      txt(ctx, s, cx, zhY, f, T.isLight ? T.ink : '#FFFFFF');
      cx += w;
    }
  }

  if (cap.sub) {
    ctx.globalAlpha = 0.92;
    const subFont = `600 20px ${FONTS.sans}`;
    const subLine = wrapText(ctx, `▸  ${cap.sub}`, subFont, bw - 68, 1)[0] || '';
    txt(ctx, subLine, bx + 34, by + 118, subFont, T.isLight ? T.muted : '#98A4B8');
  }
  ctx.restore();
}

export function drawBottomProgress(ctx, T, t, totalDur) {
  ctx.fillStyle = T.border;
  ctx.fillRect(0, H - 5, W, 5);
  ctx.fillStyle = T.brand;
  ctx.fillRect(0, H - 5, W * clamp(t / Math.max(1, totalDur || 1)), 5);
}
