import { W, H, SAFE, FONTS, seg, easeOut, txt, tw, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage } from '../core.mjs';

export default {
  id: 'morning_opener',
  name: '晨报头版开场',
  category: '开场过场',
  bestFor: '每日新闻开篇定调：报纸头版式通栏报头 + 今日重点导读 + 实拍图集预览',
  durationHintSec: 6,
  hideMasthead: true,
  hideCaption: true,
  demoData: {
    brand_title: 'AI 晨报',
    brand_en: 'MORNING TECH BRIEFING',
    issue_label: '2026 年 12 月 8 日 · 第 10 条精选速览',
    lead_summary: '今日聚焦前沿安全联合声明、消费级端侧大模型引擎潮，以及 Agent 工程基础设施新动态。',
    highlights: [
      { tag: '安全预警', title: 'OpenAI 与 Anthropic 罕见联合呼吁迁移后量子加密' },
      { tag: '本地算力', title: 'Strata 单日 +2,847 星，Unsloth / oMLX 推原生桌面端' },
      { tag: 'Agent 基建', title: 'Anthropic《Agent 记忆的苦涩教训》引 HN 635 分激辩' },
    ],
    preview_images: [
      'cl-365198f50bd3/fig1_f03335d4dc.png',
      'cl-f0f10635d5b4/fig4_b704c664ef.png',
      'cl-cd6d3c1d4581/fig6_ba777d1b06.png',
      'cl-a3cbaf1ef192/fig5_c2e626d0f3.png',
    ],
  },
  render(ctx, shot, t, { T, getImg }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // Broadsheet double top masthead line drawing smoothly left-to-right
    const kRule = easeOut(seg(localT, 0, 0.45));
    ctx.fillStyle = T.borderStrong;
    ctx.fillRect(SAFE.left, 56, SAFE.width * kRule, 4);
    ctx.fillStyle = T.border;
    ctx.fillRect(SAFE.left, 64, SAFE.width * kRule, 1.5);

    // Date & issue metadata strip
    const kMeta = easeOut(seg(localT, 0.08, 0.36));
    ctx.save();
    ctx.globalAlpha = kMeta;
    txt(ctx, shot.brand_en || 'MORNING TECH BRIEFING', SAFE.left, 102, `700 20px ${FONTS.num}`, T.brand);
    txt(ctx, shot.issue_label || '2026-12-08 · 每日精选速览', SAFE.right, 102, `600 20px ${FONTS.sans}`, T.muted, 'right');
    ctx.fillStyle = T.border;
    ctx.fillRect(SAFE.left, 118, SAFE.width, 1.5);
    ctx.restore();

    // Left column (x=88..970): Broadsheet masthead title + 3 calm editorial lead cards
    const kTitle = easeOut(seg(localT, 0.12, 0.48));
    ctx.save();
    ctx.globalAlpha = kTitle;
    ctx.translate(0, (1 - kTitle) * 14);
    txt(ctx, shot.brand_title || 'AI 晨报', SAFE.left, 232, `900 104px ${FONTS.sans}`, T.ink);
    ctx.fillStyle = T.brand;
    ctx.fillRect(SAFE.left, 254, 96, 6);
    const leadLines = wrapText(ctx, shot.lead_summary || '', `500 27px ${FONTS.sans}`, 840, 2);
    drawLines(ctx, leadLines, SAFE.left, 314, `500 27px ${FONTS.sans}`, T.inkSub, 42);
    ctx.restore();

    const hls = shot.highlights || [];
    hls.slice(0, 3).forEach((item, i) => {
      const kh = easeOut(seg(localT, 0.35 + i * 0.16, 0.70 + i * 0.16));
      const y = 418 + i * 182;
      ctx.save();
      ctx.globalAlpha = kh;
      ctx.translate(0, (1 - kh) * 16);
      drawCard(ctx, T, SAFE.left, y, 860, 156, { leftBar: i === 0 ? T.signal : T.brand });
      const tag = typeof item === 'string' ? `重点 0${i + 1}` : (item.tag || `0${i + 1}`);
      const title = typeof item === 'string' ? item : (item.title || '');
      drawBadge(ctx, T, SAFE.left + 28, y + 24, tag, {
        bg: i === 0 ? T.signalSoft : T.brandSoft,
        fg: i === 0 ? T.signal : T.brand,
        size: 18,
        h: 30,
      });
      txt(ctx, `0${i + 1}`, SAFE.left + 830, y + 48, `800 26px ${FONTS.num}`, T.border, 'right');
      const lines = wrapText(ctx, title, `700 28px ${FONTS.sans}`, 790, 2);
      drawLines(ctx, lines, SAFE.left + 28, y + 92, `700 28px ${FONTS.sans}`, T.ink, 38);
      ctx.restore();
    });

    // Right column (x=996..1832): Clean 2x2 framed editorial photo grid
    const previews = shot.preview_keys || shot.preview_images || [];
    const gx = 996, gy = 154, gw = 836, gh = 810, gap = 20;
    const cw = (gw - gap) / 2, ch = (gh - gap) / 2;
    const coords = [
      [gx, gy],
      [gx + cw + gap, gy],
      [gx, gy + ch + gap],
      [gx + cw + gap, gy + ch + gap],
    ];
    coords.forEach(([cx, cy], i) => {
      const kp = easeOut(seg(localT, 0.22 + i * 0.12, 0.58 + i * 0.12));
      if (kp <= 0) return;
      ctx.save();
      ctx.globalAlpha = kp;
      drawCard(ctx, T, cx, cy + (1 - kp) * 12, cw, ch, { shadowBlur: 18 });
      const im = getImg(previews[i]);
      if (im) {
        drawFittedImage(ctx, T, im, cx + 10, cy + 10 + (1 - kp) * 12, cw - 20, ch - 20, { cover: true, shadow: false });
      }
      ctx.restore();
    });

    // Subtle editorial bottom footnote
    ctx.fillStyle = T.border;
    ctx.fillRect(SAFE.left, 1004, SAFE.width, 1.5);
    txt(ctx, '真实信源核验 · 客观播报 · 图文清晰直出', SAFE.left, 1040, `500 19px ${FONTS.sans}`, T.muted);
    txt(ctx, 'CARTRIDGEFLOW EDITORIAL ENGINE', SAFE.right, 1040, `700 17px ${FONTS.num}`, T.muted, 'right');
  },
};
