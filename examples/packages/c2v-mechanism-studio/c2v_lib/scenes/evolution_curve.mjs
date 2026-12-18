// Scene 04 · evolution_curve: Smooth progressive multi-generation spline chart with inflection callout.

import { clamp, drawGlassCard, drawPill, easeOutBack, easeOutCubic, fontSpec, lerp, resolveTone } from '../core.mjs';

function sampleSpline(pts, frac) {
  const n = pts.length;
  if (n === 0) return 0;
  if (n === 1) return pts[0];
  const f = clamp(frac) * (n - 1);
  const i = Math.min(n - 2, Math.floor(f));
  const u = f - i;
  const p0 = pts[Math.max(0, i - 1)];
  const p1 = pts[i];
  const p2 = pts[i + 1];
  const p3 = pts[Math.min(n - 1, i + 2)];
  const u2 = u * u;
  const u3 = u2 * u;
  return 0.5 * (
    (2 * p1) +
    (-p0 + p2) * u +
    (2 * p0 - 5 * p1 + 4 * p2 - p3) * u2 +
    (-p0 + 3 * p1 - 3 * p2 + p3) * u3
  );
}

export function renderEvolutionCurve(ctx, rect, act, localT, actDur, theme, isVert) {
  const p = clamp(localT / Math.max(0.1, actDur));
  const prm = act.params || {};
  const { x, y, w, h } = rect;

  const defaultSeries = [
    { name: '以牙还牙 (冠军)', color: 'gold', points: [30, 32, 36, 44, 54, 64, 73, 80, 85, 88] },
    { name: '永远背叛 (前期收割)', color: 'crimson', points: [35, 48, 52, 41, 30, 21, 15, 10, 8, 6] },
    { name: '永远合作 (早期被割)', color: 'cyan', points: [35, 20, 12, 15, 16, 15, 12, 10, 7, 6] },
  ];
  const series = Array.isArray(prm.series) && prm.series.length > 0 ? prm.series : defaultSeries;

  drawGlassCard(ctx, x, y, w, h, 24, theme.panelBg, theme.panelBorder, 2);

  // Legend pills top row
  let legX = x + 32;
  const legY = y + 24;
  series.forEach((sr) => {
    const col = resolveTone(theme, sr.color);
    const pill = drawPill(
      ctx,
      legX,
      legY,
      `● ${sr.name}`,
      fontSpec(700, isVert ? 20 : 19),
      theme.panelBgStrong,
      col,
      16,
      8,
      999,
      col
    );
    legX += pill.w + 14;
  });

  // Chart inner area
  const padL = isVert ? 82 : 96;
  const padR = isVert ? 48 : 110;
  const padT = isVert ? 105 : 96;
  const padB = isVert ? 92 : 84;
  const cx0 = x + padL;
  const cy0 = y + padT;
  const cw = w - padL - padR;
  const ch = h - padT - padB;

  // Horizontal percentage gridlines + Y ticks
  ctx.save();
  for (let i = 0; i <= 5; i++) {
    const val = i * 20;
    const gy = cy0 + ch - (val / 108) * ch;
    ctx.strokeStyle = theme.gridLine;
    ctx.lineWidth = i === 0 ? 2 : 1;
    ctx.beginPath();
    ctx.moveTo(cx0, gy);
    ctx.lineTo(cx0 + cw, gy);
    ctx.stroke();

    ctx.fillStyle = theme.muted;
    ctx.font = fontSpec(600, isVert ? 18 : 17, 'mono');
    ctx.textAlign = 'right';
    ctx.textBaseline = 'middle';
    ctx.fillText(`${val}%`, cx0 - 14, gy);
  }

  // X-axis ticks (G0 .. G10)
  for (let i = 0; i <= 10; i += 2) {
    const gx = cx0 + (i / 10) * cw;
    ctx.strokeStyle = theme.gridLine;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(gx, cy0);
    ctx.lineTo(gx, cy0 + ch);
    ctx.stroke();
    ctx.fillStyle = theme.muted;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'top';
    ctx.fillText(`G${i}`, gx, cy0 + ch + 14);
  }

  ctx.fillStyle = theme.inkSub;
  ctx.font = fontSpec(700, isVert ? 20 : 18);
  ctx.textAlign = 'center';
  ctx.fillText(String(prm.x_label || '演化代数 (Generation 0 → 10)'), cx0 + cw / 2, cy0 + ch + 46);
  ctx.restore();

  // Curve drawing progress [0.06 .. 0.84]
  const drawP = easeOutCubic(clamp((p - 0.05) / 0.78));
  const steps = 90;

  // Inflection vertical milestone line
  const mxFrac = clamp(Number(prm.milestone_x || 0.28), 0.15, 0.75);
  if (drawP > mxFrac) {
    const mEnt = easeOutCubic(clamp((drawP - mxFrac) / 0.14));
    const mx = cx0 + mxFrac * cw;
    ctx.save();
    ctx.globalAlpha = mEnt;
    ctx.strokeStyle = theme.crimson;
    ctx.lineWidth = 2.2;
    ctx.setLineDash([10, 7]);
    ctx.beginPath();
    ctx.moveTo(mx, cy0);
    ctx.lineTo(mx, cy0 + ch);
    ctx.stroke();
    ctx.setLineDash([]);

    const mTxt = String(prm.milestone_text || '拐点：老实人被清零，骗子开始互咬');
    drawPill(
      ctx,
      Math.min(cx0 + cw - 360, Math.max(cx0 + 10, mx - 20)),
      cy0 + 12,
      mTxt,
      fontSpec(700, isVert ? 19 : 18),
      theme.crimsonSoft,
      theme.crimson,
      14,
      8,
      10,
      theme.crimson
    );
    ctx.restore();
  }

  // Draw each curve with soft area fill + glowing tip cursor
  series.forEach((sr) => {
    const pts = Array.isArray(sr.points) && sr.points.length >= 2 ? sr.points.map(Number) : [20, 50, 80];
    const col = resolveTone(theme, sr.color);
    const maxStep = Math.max(1, Math.floor(steps * drawP));

    ctx.save();
    // Subtle area fill for gold winner curve
    if (sr.color === 'gold' && maxStep > 2) {
      ctx.beginPath();
      for (let s = 0; s <= maxStep; s++) {
        const f = s / steps;
        const px = cx0 + f * cw;
        const val = clamp(sampleSpline(pts, f), 0, 100);
        const py = cy0 + ch - (val / 108) * ch;
        if (s === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      const lastX = cx0 + (maxStep / steps) * cw;
      ctx.lineTo(lastX, cy0 + ch);
      ctx.lineTo(cx0, cy0 + ch);
      ctx.closePath();
      const grd = ctx.createLinearGradient(0, cy0, 0, cy0 + ch);
      grd.addColorStop(0, theme.goldSoft);
      grd.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = grd;
      ctx.fill();
    }

    // Crisp vector stroke
    ctx.strokeStyle = col;
    ctx.lineWidth = sr.color === 'gold' ? 5.5 : 4;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.shadowColor = col;
    ctx.shadowBlur = sr.color === 'gold' ? 18 : 8;
    ctx.beginPath();
    let tipX = cx0;
    let tipY = cy0 + ch;
    let tipVal = pts[0];
    for (let s = 0; s <= maxStep; s++) {
      const f = s / steps;
      const px = cx0 + f * cw;
      const val = clamp(sampleSpline(pts, f), 0, 100);
      const py = cy0 + ch - (val / 100) * ch;
      if (s === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
      tipX = px;
      tipY = py;
      tipVal = val;
    }
    ctx.stroke();
    ctx.shadowBlur = 0;

    // Glowing leading orb + live percentage readout
    ctx.fillStyle = col;
    ctx.beginPath();
    ctx.arc(tipX, tipY, sr.color === 'gold' ? 9 : 7, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = '#FFFFFF';
    ctx.beginPath();
    ctx.arc(tipX, tipY, 3.2, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = col;
    ctx.font = fontSpec(900, isVert ? 24 : 22, 'display');
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.fillText(`${Math.round(tipVal)}%`, tipX + 14, tipY);
    ctx.restore();
  });

  // Winner badge pop at end (place cleanly below legend row on vertical 9:16 so zero overlap)
  const winP = easeOutBack(clamp((p - 0.72) / 0.16));
  if (winP > 0.02) {
    const winTxt = String(prm.winner_badge || '演化解锁最终格局');
    ctx.save();
    const wFs = isVert ? 20 : 21;
    ctx.font = fontSpec(800, wFs);
    const pw = ctx.measureText(winTxt).width + 36;
    ctx.globalAlpha = clamp(winP);
    const wy = isVert ? cy0 + 10 : legY;
    const wx = isVert ? cx0 + cw - pw - 8 : x + w - pw - 28;
    drawPill(ctx, wx, wy, winTxt, fontSpec(800, wFs), theme.goldSoft, theme.gold, 18, 8, 999, theme.gold);
    ctx.restore();
  }
}
