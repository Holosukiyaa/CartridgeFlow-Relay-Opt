// Scene 06 · rule_takeaway: 3-pillar glowing cognitive takeaway lock cards + memorable thesis banner.

import { clamp, drawGlassCard, drawPill, drawWrappedText, easeOutBack, easeOutCubic, fontSpec, resolveTone, roundRectPath } from '../core.mjs';

export function renderRuleTakeaway(ctx, rect, act, localT, actDur, theme, isVert) {
  const p = clamp(localT / Math.max(0.1, actDur));
  const prm = act.params || {};
  const { x, y, w, h } = rect;
  const cx = x + w / 2;

  const defaultPillars = [
    { num: '01', name: '善良 · NICE', desc: '绝不先背叛，第一轮主动释放合作信号，锁定长期复利联盟', color: 'gold' },
    { num: '02', name: '可报复 · RETALIATORY', desc: '一旦被占便宜立刻同等反击，绝不给骗子无成本收割的错觉', color: 'crimson' },
    { num: '03', name: '宽容 · FORGIVING', desc: '只要对手恢复合作就立刻停止报复，避免陷入无止境双输死循环', color: 'cyan' },
  ];
  const pillars = Array.isArray(prm.pillars) && prm.pillars.length >= 3 ? prm.pillars.slice(0, 3) : defaultPillars;

  // Top thesis hero card
  const heroH = isVert ? 132 : 96;
  const heroEnt = easeOutCubic(clamp(localT / 0.7));
  ctx.save();
  ctx.globalAlpha = heroEnt;
  drawGlassCard(ctx, x, y + 6, w, heroH, 20, theme.goldSoft, theme.gold, 2.2, theme.goldGlow, 18);
  ctx.fillStyle = theme.ink;
  ctx.font = fontSpec(900, isVert ? 36 : 34);
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(String(prm.thesis || '带锋芒的善良，才是重复博弈的数学最优解'), cx, y + 6 + heroH / 2 + 1);
  ctx.restore();

  // Three pillar cards snapping into grid anchors sequentially
  const cardsY = y + heroH + (isVert ? 34 : 30);
  const footH = isVert ? 80 : 66;
  const availH = h - heroH - footH - (isVert ? 74 : 62);
  const gap = isVert ? 24 : 28;

  pillars.forEach((pl, idx) => {
    const startP = 0.14 + idx * 0.18;
    const ent = easeOutBack(clamp((p - startP) / 0.16));
    if (ent <= 0.01) return;
    const col = resolveTone(theme, pl.color);
    const cw = isVert ? w : (w - gap * 2) / 3;
    const ch = isVert ? (availH - gap * 2) / 3 : availH;
    const px = isVert ? x : x + idx * (cw + gap);
    const py = isVert ? cardsY + idx * (ch + gap) : cardsY;

    ctx.save();
    ctx.translate(px + cw / 2, py + ch / 2);
    const sc = 0.88 + 0.12 * clamp(ent, 0, 1.06);
    ctx.scale(sc, sc);
    ctx.globalAlpha = clamp(ent);

    drawGlassCard(ctx, -cw / 2, -ch / 2, cw, ch, 22, theme.panelBg, col, 2.4, col, 14);

    // Top accent bar inside card
    roundRectPath(ctx, -cw / 2 + 20, -ch / 2 + 14, cw - 40, 6, 3);
    ctx.fillStyle = col;
    ctx.fill();

    // Big number badge
    ctx.fillStyle = col;
    ctx.font = fontSpec(900, isVert ? 48 : 60, 'display');
    ctx.textAlign = 'left';
    ctx.textBaseline = 'top';
    ctx.fillText(String(pl.num || `0${idx + 1}`).padStart(2, '0'), -cw / 2 + 32, -ch / 2 + (isVert ? 34 : 46));

    // Pillar title
    ctx.fillStyle = theme.ink;
    ctx.font = fontSpec(900, isVert ? 34 : 34);
    ctx.fillText(
      String(pl.name || ''),
      -cw / 2 + (isVert ? 114 : 32),
      -ch / 2 + (isVert ? 40 : 128)
    );

    // Subtle divider under title
    roundRectPath(ctx, -cw / 2 + (isVert ? 114 : 32), -ch / 2 + (isVert ? 86 : 180), 64, 4, 2);
    ctx.fillStyle = col;
    ctx.globalAlpha = clamp(ent) * 0.65;
    ctx.fill();
    ctx.globalAlpha = clamp(ent);

    // Description (larger, generous breathing)
    ctx.fillStyle = theme.inkSub;
    ctx.font = fontSpec(600, isVert ? 27 : 27);
    drawWrappedText(
      ctx,
      String(pl.desc || ''),
      -cw / 2 + (isVert ? 114 : 32),
      -ch / 2 + (isVert ? 102 : 204),
      cw - (isVert ? 144 : 64),
      isVert ? 40 : 44,
      4,
      'left'
    );
    ctx.restore();
  });

  // Bottom collectible footer pill
  const ctaEnt = easeOutCubic(clamp((p - 0.68) / 0.18));
  if (ctaEnt > 0.02) {
    const cta = String(prm.footer_cta || '收藏本条博弈推演 · 看懂底层规则');
    ctx.save();
    ctx.globalAlpha = ctaEnt;
    ctx.font = fontSpec(700, isVert ? 24 : 22);
    const pw = ctx.measureText(cta).width + 44;
    drawPill(ctx, cx - pw / 2, y + h - footH + 6, cta, fontSpec(700, isVert ? 24 : 22), theme.panelBgStrong, theme.gold, 22, 12, 999, theme.gold);
    ctx.restore();
  }
}
