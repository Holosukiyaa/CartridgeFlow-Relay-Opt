// Deterministic math, easing, PRNG, typography, and layout helpers for C2V frame(t) engine.

export const clamp = (v, a = 0, b = 1) => (v < a ? a : v > b ? b : v);
export const lerp = (a, b, t) => a + (b - a) * t;
export const invLerp = (a, b, v) => (b === a ? 0 : clamp((v - a) / (b - a), 0, 1));

export const easeOutCubic = (x) => {
  const t = clamp(x);
  return 1 - Math.pow(1 - t, 3);
};

export const easeInOutCubic = (x) => {
  const t = clamp(x);
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
};

export const easeOutBack = (x) => {
  const t = clamp(x);
  const c1 = 1.65;
  const c3 = c1 + 1;
  return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
};

export function mulberry32(seed) {
  let a = (seed >>> 0) || 1337;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function roundRectPath(ctx, x, y, w, h, r) {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.arcTo(x + w, y, x + w, y + h, rr);
  ctx.arcTo(x + w, y + h, x, y + h, rr);
  ctx.arcTo(x, y + h, x, y, rr);
  ctx.arcTo(x, y, x + w, y, rr);
  ctx.closePath();
}

export function drawGlassCard(ctx, x, y, w, h, r, fill, stroke, strokeW = 1.5, glowColor = null, glowBlur = 0) {
  ctx.save();
  if (glowColor && glowBlur > 0) {
    ctx.shadowColor = glowColor;
    ctx.shadowBlur = glowBlur;
  }
  roundRectPath(ctx, x, y, w, h, r);
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.shadowBlur = 0;
  if (stroke && strokeW > 0) {
    ctx.strokeStyle = stroke;
    ctx.lineWidth = strokeW;
    ctx.stroke();
  }
  ctx.restore();
}

export function fontSpec(weight, size, family = 'sans') {
  const fam =
    family === 'mono'
      ? "'CFMono', 'Consolas', monospace"
      : family === 'display'
        ? "'CFBahn', 'CFNotoSC', 'Microsoft YaHei', sans-serif"
        : "'CFNotoSC', 'Microsoft YaHei', sans-serif";
  return `${weight} ${Math.round(size)}px ${fam}`;
}

export function wrapText(ctx, text, maxWidth, maxLines = 4) {
  const raw = String(text || '').replace(/\r/g, '').replace(/\n/g, ' ').trim();
  if (!raw) return [];
  const lines = [];
  let cur = '';
  let consumed = 0;
  for (let i = 0; i < raw.length; i++) {
    const ch = raw[i];
    if (!cur && '。，、；：！？）》」】.,;:!?'.includes(ch) && lines.length > 0) {
      lines[lines.length - 1] += ch;
      consumed = i + 1;
      continue;
    }
    const test = cur + ch;
    if (ctx.measureText(test).width <= maxWidth || !cur) {
      cur = test;
      consumed = i + 1;
    } else {
      lines.push(cur.trim());
      if (lines.length >= maxLines) {
        cur = '';
        break;
      }
      cur = ch;
      consumed = i + 1;
    }
  }
  if (cur.trim() && lines.length < maxLines) {
    lines.push(cur.trim());
  }
  if (lines.length > 0 && consumed < raw.length) {
    let last = lines[lines.length - 1];
    while (last.length > 1 && ctx.measureText(last + '…').width > maxWidth) {
      last = last.slice(0, -1);
    }
    lines[lines.length - 1] = last.trimEnd() + '…';
  }
  return lines;
}

export function drawWrappedText(ctx, text, x, y, maxWidth, lineHeight, maxLines = 4, align = 'left') {
  const lines = wrapText(ctx, text, maxWidth, maxLines);
  ctx.save();
  ctx.textAlign = align;
  ctx.textBaseline = 'top';
  for (let i = 0; i < lines.length; i++) {
    ctx.fillText(lines[i], x, y + i * lineHeight);
  }
  ctx.restore();
  return lines.length * lineHeight;
}

export function drawPill(ctx, x, y, text, font, bg, fg, padX = 16, padY = 8, radius = 999, stroke = null) {
  ctx.save();
  ctx.font = font;
  const tw = ctx.measureText(text).width;
  const match = font.match(/(\d+)px/);
  const fs = match ? Number(match[1]) : 20;
  const w = tw + padX * 2;
  const h = fs + padY * 2;
  roundRectPath(ctx, x, y, w, h, radius);
  ctx.fillStyle = bg;
  ctx.fill();
  if (stroke) {
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1.5;
    ctx.stroke();
  }
  ctx.fillStyle = fg;
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  ctx.fillText(text, x + padX, y + h / 2 + 1);
  ctx.restore();
  return { w, h };
}

export function drawArrow(ctx, x1, y1, x2, y2, color, width = 3, progress = 1, headSize = 14) {
  const p = clamp(progress);
  if (p <= 0.01) return;
  const ex = lerp(x1, x2, p);
  const ey = lerp(y1, y2, p);
  const ang = Math.atan2(y2 - y1, x2 - x1);
  ctx.save();
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = 'round';
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(ex, ey);
  ctx.stroke();
  if (p > 0.25) {
    ctx.beginPath();
    ctx.moveTo(ex, ey);
    ctx.lineTo(ex - headSize * Math.cos(ang - 0.45), ey - headSize * Math.sin(ang - 0.45));
    ctx.lineTo(ex - headSize * Math.cos(ang + 0.45), ey - headSize * Math.sin(ang + 0.45));
    ctx.closePath();
    ctx.fill();
  }
  ctx.restore();
}

export function fmtTimecode(sec) {
  const s = Math.max(0, Math.floor(sec));
  const mm = String(Math.floor(s / 60)).padStart(2, '0');
  const ss = String(s % 60).padStart(2, '0');
  return `${mm}:${ss}`;
}

export function resolveTone(theme, tone) {
  const k = String(tone || 'gold').toLowerCase();
  if (k === 'crimson' || k === 'danger' || k === 'red') return theme.crimson;
  if (k === 'cyan' || k === 'teal' || k === 'blue') return theme.cyan;
  if (k === 'muted' || k === 'gray') return theme.muted;
  return theme.gold;
}
