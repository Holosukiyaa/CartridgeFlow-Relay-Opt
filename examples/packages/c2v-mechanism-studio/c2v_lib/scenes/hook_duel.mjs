// Scene 01 · hook_duel: High-contrast two-agent confrontation stage across an illuminated game partition.

import { clamp, drawGlassCard, drawPill, easeOutBack, easeOutCubic, fontSpec, lerp, roundRectPath } from '../core.mjs';

function drawAgentSilhouette(ctx, cx, cy, scale, accent, glow, breath, activeBtn) {
  ctx.save();
  ctx.translate(cx, cy + breath * 5);

  // Soft radial aura behind agent
  const aura = ctx.createRadialGradient(0, -10 * scale, 8, 0, -10 * scale, 135 * scale);
  aura.addColorStop(0, glow);
  aura.addColorStop(1, 'rgba(0,0,0,0)');
  ctx.fillStyle = aura;
  ctx.beginPath();
  ctx.arc(0, -10 * scale, 135 * scale, 0, Math.PI * 2);
  ctx.fill();

  // Concentric technical ring
  ctx.strokeStyle = accent;
  ctx.globalAlpha = 0.28;
  ctx.lineWidth = 2;
  ctx.setLineDash([8, 8]);
  ctx.beginPath();
  ctx.arc(0, -16 * scale, 92 * scale, 0, Math.PI * 2);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.globalAlpha = 1;

  // Geometric stylized shoulders + head (flat vector C2V character)
  ctx.fillStyle = accent;
  ctx.shadowColor = glow;
  ctx.shadowBlur = 18;
  ctx.beginPath();
  ctx.arc(0, -46 * scale, 30 * scale, 0, Math.PI * 2);
  ctx.fill();

  ctx.beginPath();
  ctx.moveTo(-54 * scale, 56 * scale);
  ctx.quadraticCurveTo(-50 * scale, -4 * scale, 0, -4 * scale);
  ctx.quadraticCurveTo(50 * scale, -4 * scale, 54 * scale, 56 * scale);
  ctx.closePath();
  ctx.fill();

  // Inner subtle eye visor / emblem
  ctx.shadowBlur = 0;
  ctx.fillStyle = '#0B0F17';
  roundRectPath(ctx, -16 * scale, -52 * scale, 32 * scale, 10 * scale, 5 * scale);
  ctx.fill();
  ctx.fillStyle = activeBtn === 'defect' ? '#FB7185' : '#F8FAFC';
  ctx.beginPath();
  ctx.arc(-6 * scale, -47 * scale, 2.8 * scale, 0, Math.PI * 2);
  ctx.arc(6 * scale, -47 * scale, 2.8 * scale, 0, Math.PI * 2);
  ctx.fill();

  ctx.restore();
}

export function renderHookDuel(ctx, rect, act, localT, actDur, theme, isVert) {
  const p = clamp(localT / Math.max(0.1, actDur));
  const prm = act.params || {};
  const { x, y, w, h } = rect;
  const cx = x + w / 2;

  const ent = easeOutCubic(clamp(localT / 0.85));
  const breath = Math.sin(localT * 2.6);

  // Top badge (e.g. RAND CORP · 1950)
  const yearBadge = String(prm.year_badge || 'GAME THEORY · 1950');
  ctx.save();
  ctx.font = fontSpec(700, isVert ? 24 : 22, 'mono');
  const bw = ctx.measureText(yearBadge).width + 36;
  drawPill(ctx, cx - bw / 2, y + 6, yearBadge, fontSpec(700, isVert ? 24 : 22, 'mono'), theme.goldSoft, theme.gold, 18, 9, 999, theme.gold);
  ctx.restore();

  // Arena container
  const arenaY = y + (isVert ? 86 : 68);
  const arenaH = h - (isVert ? 200 : 148);
  drawGlassCard(ctx, x, arenaY, w, arenaH, 24, theme.panelBg, theme.panelBorder, 2);

  // Center laser barrier dividing the two players
  const barTop = arenaY + 26;
  const barBot = arenaY + arenaH - 26;
  const barProgress = easeOutCubic(clamp((localT - 0.25) / 0.7));
  ctx.save();
  ctx.strokeStyle = theme.crimson;
  ctx.shadowColor = theme.crimsonGlow;
  ctx.shadowBlur = 16;
  ctx.lineWidth = 4;
  ctx.setLineDash([14, 10]);
  ctx.beginPath();
  ctx.moveTo(cx, barTop);
  ctx.lineTo(cx, lerp(barTop, barBot, barProgress));
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.restore();

  // Pulsing lock / question badge at center of barrier
  const midY = arenaY + arenaH * 0.44;
  const pulse = 1 + 0.06 * Math.sin(localT * 4.5);
  ctx.save();
  ctx.translate(cx, midY);
  ctx.scale(pulse * ent, pulse * ent);
  drawGlassCard(ctx, -44, -44, 88, 88, 22, theme.panelBgStrong, theme.crimson, 2.5, theme.crimsonGlow, 16);
  ctx.fillStyle = theme.crimson;
  ctx.font = fontSpec(900, 40, 'display');
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('VS', 0, 2);
  ctx.restore();

  // Left & right player centers
  const lx = x + w * 0.25;
  const rx = x + w * 0.75;
  const agentY = arenaY + arenaH * (isVert ? 0.34 : 0.42);
  const sc = isVert ? 1.05 : 1.15;

  // At second half of act, both buttons highlight DEFECT to foreshadow paradox
  const defectPhase = clamp((p - 0.52) / 0.18);
  const activeMode = defectPhase > 0.4 ? 'defect' : 'coop';

  ctx.save();
  ctx.globalAlpha = ent;
  drawAgentSilhouette(ctx, lerp(lx - 40, lx, ent), agentY, sc, theme.gold, theme.goldGlow, breath, activeMode);
  drawAgentSilhouette(ctx, lerp(rx + 40, rx, ent), agentY, sc, theme.cyan, theme.cyanGlow, -breath, activeMode);
  ctx.restore();

  // Name & role tags
  const drawPlayerMeta = (px, name, role, accent) => {
    ctx.save();
    ctx.textAlign = 'center';
    ctx.textBaseline = 'top';
    ctx.fillStyle = theme.ink;
    ctx.font = fontSpec(800, isVert ? 34 : 30);
    ctx.fillText(name, px, agentY + 72 * sc);
    ctx.fillStyle = accent;
    ctx.font = fontSpec(600, isVert ? 22 : 20);
    ctx.fillText(role, px, agentY + 112 * sc);
    ctx.restore();
  };
  drawPlayerMeta(lx, String(prm.left_name || '玩家 A'), String(prm.left_role || '理性博弈者'), theme.gold);
  drawPlayerMeta(rx, String(prm.right_name || '玩家 B'), String(prm.right_role || '理性博弈者'), theme.cyan);

  // Two interactive console buttons below each player
  const btnW = isVert ? Math.min(200, w * 0.2) : 178;
  const btnH = isVert ? 62 : 56;
  const btnY = arenaY + arenaH - btnH - (isVert ? 34 : 26);
  const btnGap = 16;
  const btnReveal = easeOutBack(clamp((localT - 0.7) / 0.65));

  const drawButtons = (px) => {
    ctx.save();
    ctx.globalAlpha = clamp(btnReveal);
    const b1x = px - btnW - btnGap / 2;
    const b2x = px + btnGap / 2;
    const coopActive = defectPhase < 0.4;
    const defActive = defectPhase >= 0.4;

    drawGlassCard(
      ctx,
      b1x,
      btnY,
      btnW,
      btnH,
      14,
      coopActive ? theme.goldSoft : theme.panelBgStrong,
      coopActive ? theme.gold : theme.panelBorder,
      coopActive ? 2.5 : 1.5,
      coopActive ? theme.goldGlow : null,
      coopActive ? 14 : 0
    );
    ctx.fillStyle = coopActive ? theme.gold : theme.muted;
    ctx.font = fontSpec(800, isVert ? 24 : 22);
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(prm.btn_coop || '合作'), b1x + btnW / 2, btnY + btnH / 2 + 1);

    drawGlassCard(
      ctx,
      b2x,
      btnY,
      btnW,
      btnH,
      14,
      defActive ? theme.crimsonSoft : theme.panelBgStrong,
      defActive ? theme.crimson : theme.panelBorder,
      defActive ? 2.8 : 1.5,
      defActive ? theme.crimsonGlow : null,
      defActive ? 18 : 0
    );
    ctx.fillStyle = defActive ? theme.crimson : theme.muted;
    ctx.fillText(String(prm.btn_defect || '背叛'), b2x + btnW / 2, btnY + btnH / 2 + 1);
    ctx.restore();
  };
  drawButtons(lx);
  drawButtons(rx);

  // Bottom prediction readout strip
  const footY = arenaY + arenaH + (isVert ? 24 : 16);
  const footH = isVert ? 86 : 62;
  const footEnt = easeOutCubic(clamp((p - 0.35) / 0.25));
  ctx.save();
  ctx.globalAlpha = footEnt;
  drawGlassCard(ctx, x + w * 0.14, footY, w * 0.72, footH, 16, theme.panelBgStrong, defectPhase > 0.4 ? theme.crimson : theme.gold, 2);
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.font = fontSpec(700, isVert ? 26 : 24);
  ctx.fillStyle = theme.inkSub;
  const statStr = `${prm.stat_label || '单局理性预测'}：`;
  const valStr = String(prm.stat_value || '双方同时背叛');
  const fullW = ctx.measureText(statStr + valStr).width;
  const sx = cx - fullW / 2;
  ctx.textAlign = 'left';
  ctx.fillText(statStr, sx, footY + footH / 2 + 1);
  ctx.fillStyle = defectPhase > 0.4 ? theme.crimson : theme.gold;
  ctx.font = fontSpec(900, isVert ? 28 : 26);
  ctx.fillText(valStr, sx + ctx.measureText(statStr).width, footY + footH / 2 + 1);
  ctx.restore();
}
