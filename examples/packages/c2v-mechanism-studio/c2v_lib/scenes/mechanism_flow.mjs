// Scene 05 · mechanism_flow: 4-stage cascading mechanism / spiral / capital-flow topology with animated flow pulses.

import { clamp, drawArrow, drawGlassCard, drawPill, easeOutBack, easeOutCubic, fontSpec, lerp, resolveTone } from '../core.mjs';

export function renderMechanismFlow(ctx, rect, act, localT, actDur, theme, isVert) {
  const p = clamp(localT / Math.max(0.1, actDur));
  const prm = act.params || {};
  const { x, y, w, h } = rect;

  const nodes = Array.isArray(prm.nodes) && prm.nodes.length >= 3
    ? prm.nodes.slice(0, 4)
    : [
        { title: '信息不对称', metric: '买家只出均价', tone: 'gold' },
        { title: '优质资产退出', metric: '好货陆续离场', tone: 'cyan' },
        { title: '市场均值崩塌', metric: '劣币驱逐良币', tone: 'crimson' },
        { title: '可验证信号逆转', metric: '信任重新建立', tone: 'gold' },
      ];

  const n = nodes.length;
  const gap = isVert ? 34 : 38;
  const cardW = isVert ? w - 40 : (w - gap * (n - 1)) / n;
  const cardH = isVert ? (h - 140 - gap * (n - 1)) / n : Math.min(340, h * 0.56);
  const startY = isVert ? y + 18 : y + (h - cardH - 96) / 2;

  nodes.forEach((nd, idx) => {
    const ent = easeOutBack(clamp((p - idx * 0.17) / 0.18));
    if (ent <= 0.01) return;
    const col = resolveTone(theme, nd.tone);
    const nx = isVert ? x + 20 : x + idx * (cardW + gap);
    const ny = isVert ? startY + idx * (cardH + gap) : startY;

    ctx.save();
    ctx.globalAlpha = clamp(ent);
    drawGlassCard(ctx, nx, ny, cardW, cardH, 20, theme.panelBg, col, 2.4, col, 12);

    ctx.fillStyle = col;
    ctx.font = fontSpec(900, isVert ? 26 : 30, 'mono');
    ctx.textAlign = 'left';
    ctx.textBaseline = 'top';
    ctx.fillText(`0${idx + 1}`, nx + 24, ny + 22);

    ctx.fillStyle = theme.ink;
    ctx.font = fontSpec(800, isVert ? 30 : 28);
    ctx.fillText(String(nd.title || ''), nx + (isVert ? 80 : 24), ny + (isVert ? 20 : 72));

    ctx.fillStyle = col;
    ctx.font = fontSpec(700, isVert ? 24 : 24);
    ctx.fillText(String(nd.metric || ''), nx + (isVert ? 80 : 24), ny + (isVert ? 68 : 132));
    ctx.restore();

    if (idx < n - 1) {
      const ap = easeOutCubic(clamp((p - (idx * 0.17 + 0.1)) / 0.14));
      if (isVert) {
        drawArrow(ctx, nx + cardW / 2, ny + cardH + 4, nx + cardW / 2, ny + cardH + gap - 4, col, 4, ap, 14);
      } else {
        drawArrow(ctx, nx + cardW + 4, ny + cardH / 2, nx + cardW + gap - 4, ny + cardH / 2, col, 4, ap, 14);
      }
    }
  });

  const footEnt = easeOutCubic(clamp((p - 0.7) / 0.18));
  if (footEnt > 0.02) {
    const txt = String(prm.reversal_badge || prm.warning_banner || '机制闭环推演完成');
    ctx.save();
    ctx.globalAlpha = footEnt;
    ctx.font = fontSpec(800, isVert ? 24 : 23);
    const pw = ctx.measureText(txt).width + 40;
    drawPill(ctx, x + (w - pw) / 2, y + h - 76, txt, fontSpec(800, isVert ? 24 : 23), theme.goldSoft, theme.gold, 20, 12, 999, theme.gold);
    ctx.restore();
  }
}
