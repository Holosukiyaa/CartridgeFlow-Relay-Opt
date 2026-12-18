// Master deterministic frame(t) compositor + high-CTR cover renderer.

import { clamp, drawGlassCard, drawPill, easeOutCubic, fmtTimecode, fontSpec, lerp, roundRectPath, wrapText } from './core.mjs';
import { getTheme } from './themes.mjs';
import { renderHookDuel } from './scenes/hook_duel.mjs';
import { renderPayoffMatrix } from './scenes/payoff_matrix.mjs';
import { renderSwarmSim } from './scenes/swarm_sim.mjs';
import { renderEvolutionCurve } from './scenes/evolution_curve.mjs';
import { renderMechanismFlow } from './scenes/mechanism_flow.mjs';
import { renderRuleTakeaway } from './scenes/rule_takeaway.mjs';

const SCENE_MAP = {
  hook_duel: renderHookDuel,
  payoff_matrix: renderPayoffMatrix,
  swarm_sim: renderSwarmSim,
  evolution_curve: renderEvolutionCurve,
  mechanism_flow: renderMechanismFlow,
  rule_takeaway: renderRuleTakeaway,
};

function drawBackdrop(ctx, W, H, t, theme) {
  // Deep vertical gradient
  const grad = ctx.createLinearGradient(0, 0, 0, H);
  grad.addColorStop(0, theme.bgTop);
  grad.addColorStop(1, theme.bgBot);
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, W, H);

  // Subtle top ambient bloom
  const bloom = ctx.createRadialGradient(W * 0.5, H * 0.08, 40, W * 0.5, H * 0.12, Math.max(W, H) * 0.65);
  bloom.addColorStop(0, theme.isDark ? 'rgba(245, 197, 66, 0.08)' : 'rgba(217, 119, 6, 0.06)');
  bloom.addColorStop(1, 'rgba(0,0,0,0)');
  ctx.fillStyle = bloom;
  ctx.fillRect(0, 0, W, H);

  // Subtle drifting coordinate blueprint grid
  const step = 64;
  const ox = (t * 6) % step;
  const oy = (t * 4) % step;
  ctx.save();
  ctx.strokeStyle = theme.gridLine;
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (let gx = -step + ox; gx <= W + step; gx += step) {
    ctx.moveTo(gx, 0);
    ctx.lineTo(gx, H);
  }
  for (let gy = -step + oy; gy <= H + step; gy += step) {
    ctx.moveTo(0, gy);
    ctx.lineTo(W, gy);
  }
  ctx.stroke();

  // Fine grid intersection dots
  ctx.fillStyle = theme.gridDot;
  for (let gx = ox; gx <= W; gx += step * 2) {
    for (let gy = oy; gy <= H; gy += step * 2) {
      ctx.fillRect(gx - 1.5, gy - 1.5, 3, 3);
    }
  }
  ctx.restore();
}

function drawTopChrome(ctx, W, H, spec, actIdx, act, t, theme, isVert) {
  const padX = isVert ? 48 : 72;
  const topY = isVert ? 54 : 34;
  const totalDur = Math.max(1, Number(spec.duration_sec || 60));
  const acts = spec.acts || [];

  // Segmented chapter progress bar across the very top
  const barW = W - padX * 2;
  const segGap = 10;
  const segW = (barW - segGap * Math.max(0, acts.length - 1)) / Math.max(1, acts.length);
  const barY = isVert ? 32 : 18;
  acts.forEach((a, i) => {
    const sx = padX + i * (segW + segGap);
    roundRectPath(ctx, sx, barY, segW, 6, 3);
    ctx.fillStyle = theme.isDark ? 'rgba(255,255,255,0.12)' : 'rgba(15,23,42,0.12)';
    ctx.fill();
    let fillFrac = 0;
    if (i < actIdx) fillFrac = 1;
    else if (i === actIdx) fillFrac = clamp((t - a.start_sec) / Math.max(0.1, a.end_sec - a.start_sec));
    if (fillFrac > 0) {
      roundRectPath(ctx, sx, barY, Math.max(6, segW * fillFrac), 6, 3);
      ctx.fillStyle = theme.gold;
      ctx.fill();
    }
  });

  // Left: chapter kicker + big act title
  const kickerY = topY + 8;
  const kPill = drawPill(
    ctx,
    padX,
    kickerY,
    String(act.kicker || `0${actIdx + 1}`),
    fontSpec(800, isVert ? 22 : 19, 'mono'),
    theme.goldSoft,
    theme.gold,
    14,
    6,
    8,
    theme.gold
  );

  // Right: episode tag & timecode
  const tcTxt = `${fmtTimecode(t)} / ${fmtTimecode(totalDur)}`;
  ctx.save();
  ctx.fillStyle = theme.muted;
  ctx.font = fontSpec(700, isVert ? 22 : 19, 'mono');
  ctx.textAlign = 'right';
  ctx.textBaseline = 'middle';
  ctx.fillText(`${spec.episode_tag || 'C2V STUDIO'}  ·  ${tcTxt}`, W - padX, kickerY + kPill.h / 2);
  ctx.restore();

  // Main act headline (auto-scale gently on vertical 9:16 to guarantee zero right-edge clipping)
  const titleY = kickerY + kPill.h + (isVert ? 18 : 12);
  const titleEnt = easeOutCubic(clamp((t - act.start_sec) / 0.45));
  const titleStr = String(act.title || spec.episode_title || '');
  const titleFs = isVert ? (titleStr.length > 16 ? 38 : 44) : 44;
  ctx.save();
  ctx.globalAlpha = titleEnt;
  ctx.fillStyle = theme.ink;
  ctx.font = fontSpec(900, titleFs);
  ctx.textAlign = 'left';
  ctx.textBaseline = 'top';
  ctx.fillText(titleStr, padX, titleY + lerp(10, 0, titleEnt));
  ctx.restore();

  return titleY + (isVert ? 74 : 66);
}

function drawSubtitleBar(ctx, W, H, spec, t, theme, isVert) {
  const cues = spec.subtitle_cues || [];
  let activeText = '';
  let cueAlpha = 0;
  for (const c of cues) {
    if (t >= c.start_sec && t <= c.end_sec) {
      activeText = String(c.text || '').trim();
      const fadeIn = clamp((t - c.start_sec) / 0.14);
      const fadeOut = clamp((c.end_sec - t) / 0.14);
      cueAlpha = Math.min(fadeIn, fadeOut);
      break;
    }
  }
  if (!activeText || cueAlpha <= 0.01) return;

  ctx.save();
  ctx.globalAlpha = cueAlpha;
  const fs = isVert ? 38 : 34;
  ctx.font = fontSpec(700, fs);
  const maxW = W - (isVert ? 110 : 280);
  const lines = wrapText(ctx, activeText, maxW, 2);
  const lineH = fs + 12;
  const maxLineW = Math.max(...lines.map((l) => ctx.measureText(l).width));
  const boxW = Math.min(W - 60, maxLineW + 64);
  const boxH = lines.length * lineH + 26;
  const bx = (W - boxW) / 2;
  const by = H - boxH - (isVert ? 74 : 34);

  drawGlassCard(ctx, bx, by, boxW, boxH, 16, theme.subBg, theme.subBorder, 2);

  ctx.fillStyle = '#FFFFFF';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'top';
  for (let i = 0; i < lines.length; i++) {
    ctx.fillText(lines[i], W / 2, by + 15 + i * lineH);
  }
  ctx.restore();
}

export function renderFrame(ctx, W, H, spec, t) {
  const theme = getTheme(spec.theme);
  const isVert = H > W;
  drawBackdrop(ctx, W, H, t, theme);

  const acts = spec.acts || [];
  if (acts.length === 0) return;

  let actIdx = acts.length - 1;
  for (let i = 0; i < acts.length; i++) {
    if (t >= acts[i].start_sec && t < acts[i].end_sec) {
      actIdx = i;
      break;
    }
  }
  const act = acts[actIdx];
  const localT = Math.max(0, t - act.start_sec);
  const actDur = Math.max(0.5, act.end_sec - act.start_sec);

  const stageTop = drawTopChrome(ctx, W, H, spec, actIdx, act, t, theme, isVert);
  const padX = isVert ? 48 : 72;
  const subReserve = isVert ? 205 : 138;
  const stageRect = {
    x: padX,
    y: stageTop + 8,
    w: W - padX * 2,
    h: H - stageTop - subReserve - 16,
  };

  // Smooth fade-in / fade-out envelope per act
  const fadeIn = easeOutCubic(clamp(localT / 0.30));
  const fadeOut = actIdx < acts.length - 1 ? easeOutCubic(clamp((actDur - localT) / 0.25)) : 1;
  const sceneAlpha = Math.min(fadeIn, fadeOut);

  const fn = SCENE_MAP[act.scene] || renderHookDuel;
  ctx.save();
  ctx.globalAlpha = sceneAlpha;
  ctx.translate(0, lerp(14, 0, fadeIn));
  fn(ctx, stageRect, act, localT, actDur, theme, isVert);
  ctx.restore();

  drawSubtitleBar(ctx, W, H, spec, t, theme, isVert);
}

export function renderCover(ctx, W, H, spec) {
  const theme = getTheme(spec.theme);
  const isVert = H > W;
  drawBackdrop(ctx, W, H, 12.5, theme);

  // Decorative background particle network on right / lower half
  const acts = spec.acts || [];
  const swarmAct = acts.find((a) => a.scene === 'swarm_sim') || acts[0];
  if (swarmAct) {
    ctx.save();
    ctx.globalAlpha = 0.36;
    const bgRect = isVert
      ? { x: 40, y: H * 0.44, w: W - 80, h: H * 0.48 }
      : { x: W * 0.40, y: 90, w: W * 0.56, h: H - 180 };
    renderSwarmSim(ctx, bgRect, swarmAct, 6.2, 10.0, theme, isVert);
    ctx.restore();
  }

  // Dark gradient scrim behind cover headline for razor-sharp contrast
  const scrim = isVert
    ? ctx.createLinearGradient(0, 0, 0, H * 0.65)
    : ctx.createLinearGradient(0, 0, W * 0.72, 0);
  scrim.addColorStop(0, theme.isDark ? 'rgba(8,11,18,0.96)' : 'rgba(247,244,237,0.96)');
  scrim.addColorStop(0.7, theme.isDark ? 'rgba(8,11,18,0.80)' : 'rgba(247,244,237,0.82)');
  scrim.addColorStop(1, 'rgba(8,11,18,0.0)');
  ctx.fillStyle = scrim;
  ctx.fillRect(0, 0, W, H);

  const padX = isVert ? 76 : 108;
  const startY = isVert ? 220 : 185;

  // Kicker pill
  drawPill(
    ctx,
    padX,
    startY,
    String(spec.cover_kicker || 'CODE-TO-VIDEO · 博弈可视化'),
    fontSpec(800, isVert ? 28 : 26, 'mono'),
    theme.goldSoft,
    theme.gold,
    22,
    12,
    999,
    theme.gold
  );

  // Huge bold 2-line headline
  ctx.save();
  ctx.textAlign = 'left';
  ctx.textBaseline = 'top';
  ctx.fillStyle = theme.ink;
  const headFs = isVert ? 92 : 88;
  ctx.font = fontSpec(900, headFs);
  const headLines = wrapText(ctx, String(spec.cover_headline || spec.episode_title || ''), isVert ? W - padX * 2 : W * 0.54, 2);
  let cy = startY + 86;
  for (const ln of headLines) {
    ctx.shadowColor = theme.goldGlow;
    ctx.shadowBlur = 22;
    ctx.fillText(ln, padX, cy);
    ctx.shadowBlur = 0;
    cy += headFs + 18;
  }

  // Gold accent divider bar
  roundRectPath(ctx, padX, cy + 16, 148, 9, 5);
  ctx.fillStyle = theme.gold;
  ctx.fill();

  // Subline
  ctx.fillStyle = theme.inkSub;
  ctx.font = fontSpec(700, isVert ? 40 : 36);
  const subLines = wrapText(ctx, String(spec.cover_subline || ''), isVert ? W - padX * 2 : W * 0.52, 2);
  cy += 50;
  for (const sl of subLines) {
    ctx.fillText(sl, padX, cy);
    cy += 52;
  }

  // Bottom badges
  const badgeY = H - (isVert ? 160 : 128);
  drawPill(ctx, padX, badgeY, '100% 程序化确定性渲染 frame(t)', fontSpec(700, 24, 'mono'), theme.panelBgStrong, theme.cyan, 20, 11, 12, theme.cyan);
  ctx.restore();
}
