// Scene 02 · payoff_matrix: Animated 2x2 Game-Theory Payoff Matrix with dominant-strategy sweep arrows.

import { clamp, drawArrow, drawGlassCard, easeOutBack, easeOutCubic, fontSpec, resolveTone } from '../core.mjs';

export function renderPayoffMatrix(ctx, rect, act, localT, actDur, theme, isVert) {
  const p = clamp(localT / Math.max(0.1, actDur));
  const prm = act.params || {};
  const { x, y, w, h } = rect;

  const optA = String(prm.opt_a || '合作');
  const optB = String(prm.opt_b || '背叛');
  const rowHdr = String(prm.row_header || '你的选择');
  const colHdr = String(prm.col_header || '对手的选择');
  const defaultCells = [
    { label: '双赢稳态', a: '+3', b: '+3', tone: 'gold', note: '总收益最高' },
    { label: '老实被坑', a: '0', b: '+5', tone: 'muted', note: '背叛者独吞' },
    { label: '偷袭暴利', a: '+5', b: '0', tone: 'danger', note: '单方背叛多赚' },
    { label: '纳什双输', a: '+1', b: '+1', tone: 'crimson', note: '互防双输稳态' },
  ];
  const cells = Array.isArray(prm.cells) && prm.cells.length >= 4 ? prm.cells : defaultCells;

  // Layout geometry
  const padL = isVert ? 130 : 210;
  const padT = isVert ? 115 : 88;
  const footH = isVert ? 105 : 74;
  const gridW = Math.min(w - padL - (isVert ? 20 : 120), isVert ? 860 : 1260);
  const gridH = Math.min(h - padT - footH - 28, isVert ? 820 : 480);
  const gx = x + (w - gridW - padL) / 2 + padL;
  const gy = y + padT;
  const gap = isVert ? 22 : 24;
  const cw = (gridW - gap) / 2;
  const ch = (gridH - gap) / 2;

  // Column headers (top)
  const hdrEnt = easeOutCubic(clamp(localT / 0.6));
  ctx.save();
  ctx.globalAlpha = hdrEnt;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = theme.muted;
  ctx.font = fontSpec(700, isVert ? 24 : 20, 'mono');
  ctx.fillText(colHdr, gx + gridW / 2, gy - (isVert ? 82 : 66));

  [optA, optB].forEach((lbl, idx) => {
    const cx = gx + idx * (cw + gap) + cw / 2;
    const tone = idx === 0 ? theme.cyan : theme.crimson;
    drawGlassCard(ctx, cx - 100, gy - 48, 200, 38, 12, theme.panelBgStrong, tone, 1.8);
    ctx.fillStyle = tone;
    ctx.font = fontSpec(800, isVert ? 24 : 22);
    ctx.fillText(`对手：${lbl}`, cx, gy - 28);
  });

  // Row headers (left)
  ctx.fillStyle = theme.muted;
  ctx.font = fontSpec(700, isVert ? 22 : 20, 'mono');
  ctx.fillText(rowHdr, gx - padL * 0.56, gy - 28);

  [optA, optB].forEach((lbl, idx) => {
    const ry = gy + idx * (ch + gap) + ch / 2;
    const tone = idx === 0 ? theme.gold : theme.crimson;
    const rw = isVert ? 112 : 168;
    drawGlassCard(ctx, gx - rw - 20, ry - 26, rw, 52, 14, theme.panelBgStrong, tone, 1.8);
    ctx.fillStyle = tone;
    ctx.font = fontSpec(800, isVert ? 24 : 22);
    ctx.fillText(isVert ? lbl : `你：${lbl}`, gx - rw / 2 - 20, ry + 1);
  });
  ctx.restore();

  // Four matrix cells illuminating sequentially: [0,0] -> [1,0] (steal) -> [0,1] -> [1,1] (Nash)
  const revealOrder = [0.06, 0.42, 0.24, 0.64];
  const activeStep = p < 0.24 ? 0 : p < 0.44 ? 2 : p < 0.64 ? 1 : 3;

  cells.slice(0, 4).forEach((cell, idx) => {
    const row = Math.floor(idx / 2);
    const col = idx % 2;
    const cx = gx + col * (cw + gap);
    const cy = gy + row * (ch + gap);
    const cEnt = easeOutBack(clamp((p - revealOrder[idx]) / 0.14));
    if (cEnt <= 0.01) return;

    const colTone = resolveTone(theme, cell.tone);
    const isFocused = idx === activeStep || (idx === 3 && p >= 0.72);
    const bgFill =
      cell.tone === 'crimson' || cell.tone === 'danger'
        ? theme.crimsonSoft
        : cell.tone === 'gold'
          ? theme.goldSoft
          : theme.panelBg;

    ctx.save();
    ctx.translate(cx + cw / 2, cy + ch / 2);
    const sc = 0.88 + 0.12 * cEnt + (isFocused ? 0.025 : 0);
    ctx.scale(sc, sc);
    ctx.globalAlpha = clamp(cEnt);

    drawGlassCard(
      ctx,
      -cw / 2,
      -ch / 2,
      cw,
      ch,
      20,
      isFocused ? bgFill : theme.panelBg,
      isFocused ? colTone : theme.panelBorder,
      isFocused ? 3.2 : 1.5,
      isFocused ? colTone : null,
      isFocused ? 20 : 0
    );

    // Cell top label
    ctx.fillStyle = colTone;
    ctx.font = fontSpec(800, isVert ? 28 : 24);
    ctx.textAlign = 'center';
    ctx.textBaseline = 'top';
    ctx.fillText(String(cell.label || ''), 0, -ch / 2 + (isVert ? 24 : 18));

    // Big paired payoff numbers/labels (auto-fit font size for short numbers OR Chinese phrases)
    const sa = String(cell.a ?? '+3').trim();
    const sb = String(cell.b ?? '+3').trim();
    const maxLen = Math.max(sa.length, sb.length);
    const numFs = maxLen >= 4 ? (isVert ? 38 : 36) : maxLen >= 3 ? (isVert ? 50 : 46) : (isVert ? 66 : 62);
    const numY = -8;
    ctx.font = fontSpec(900, numFs, maxLen >= 3 ? 'sans' : 'display');
    ctx.textBaseline = 'middle';
    ctx.fillStyle = colTone;
    ctx.textAlign = 'right';
    ctx.fillText(sa, -16, numY);
    ctx.fillStyle = theme.muted;
    ctx.font = fontSpec(700, Math.round(numFs * 0.65), 'display');
    ctx.textAlign = 'center';
    ctx.fillText('/', 0, numY - 1);
    ctx.fillStyle = theme.inkSub;
    ctx.font = fontSpec(900, numFs, maxLen >= 3 ? 'sans' : 'display');
    ctx.textAlign = 'left';
    ctx.fillText(sb, 16, numY);

    // Sub-labels only when numeric shorthand (skip redundant repeat if already phrased)
    if (maxLen <= 3) {
      ctx.font = fontSpec(600, isVert ? 19 : 17);
      ctx.fillStyle = theme.muted;
      ctx.textAlign = 'center';
      ctx.fillText(`你 ${sa}   vs   对手 ${sb}`, 0, numY + (isVert ? 46 : 42));
    }

    // Bottom note
    ctx.fillStyle = theme.ink;
    ctx.font = fontSpec(600, isVert ? 22 : 20);
    ctx.fillText(String(cell.note || ''), 0, ch / 2 - (isVert ? 34 : 26));
    ctx.restore();
  });

  // Dominant strategy sweep arrows: Col 0 down (+3 -> +5) & Col 1 down (0 -> +1)
  const arr1P = easeOutCubic(clamp((p - 0.30) / 0.16));
  const arr2P = easeOutCubic(clamp((p - 0.56) / 0.16));
  if (arr1P > 0.01) {
    const ax = gx + cw * 0.86;
    drawArrow(ctx, ax, gy + ch * 0.72, ax, gy + ch + gap + ch * 0.28, theme.crimson, 5, arr1P, 18);
  }
  if (arr2P > 0.01) {
    const ax = gx + cw + gap + cw * 0.86;
    drawArrow(ctx, ax, gy + ch * 0.72, ax, gy + ch + gap + ch * 0.28, theme.crimson, 5, arr2P, 18);
  }

  // Conclusion banner
  const concP = easeOutCubic(clamp((p - 0.72) / 0.16));
  const concY = gy + gridH + 22;
  ctx.save();
  ctx.globalAlpha = concP;
  drawGlassCard(ctx, gx, concY, gridW, footH - 8, 16, theme.crimsonSoft, theme.crimson, 2.2);
  ctx.fillStyle = theme.ink;
  ctx.font = fontSpec(800, isVert ? 26 : 24);
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(String(prm.conclusion || '严格占优策略：单局博弈里背叛收益严格高于合作'), gx + gridW / 2, concY + (footH - 8) / 2 + 1);
  ctx.restore();
}
