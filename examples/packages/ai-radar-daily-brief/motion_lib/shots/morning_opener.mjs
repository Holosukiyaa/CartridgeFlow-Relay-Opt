import { W, H, SAFE, FONTS, seg, easeOut, txt, tw, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage } from '../core.mjs';

export default {
  id: 'morning_opener',
  name: '晨报头版开场',
  category: '开场过场',
  bestFor: '每日新闻开篇定调：报纸头版式通栏报头 + 今日重点导读 + 实拍图集预览',
  durationHintSec: 6,
  hideMasthead: true,
  hideCaption: false,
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
  render(ctx, shot, t, { T, spec, getImg }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;
    const hasTopRuler = !spec?.hide_subtitles;
    const yOff = hasTopRuler ? 22 : 0;

    // Broadsheet double top masthead line (only on static cover where Top Chapter Ruler is hidden)
    if (!hasTopRuler) {
      const kRule = easeOut(seg(localT, 0, 0.45));
      ctx.fillStyle = T.borderStrong;
      ctx.fillRect(SAFE.left, 56, SAFE.width * kRule, 4);
      ctx.fillStyle = T.border;
      ctx.fillRect(SAFE.left, 64, SAFE.width * kRule, 1.5);
    }

    // Date & issue metadata strip
    const kMeta = easeOut(seg(localT, 0.08, 0.36));
    ctx.save();
    ctx.globalAlpha = kMeta;
    txt(ctx, shot.brand_en || 'MORNING TECH BRIEFING', SAFE.left, 102 + yOff, `700 20px ${FONTS.num}`, T.brand);
    txt(ctx, shot.issue_label || '2026-12-16 · 每日科技重点速览', SAFE.right, 102 + yOff, `600 20px ${FONTS.sans}`, T.muted, 'right');
    ctx.fillStyle = T.border;
    ctx.fillRect(SAFE.left, 118 + yOff, SAFE.width, 1.5);
    ctx.restore();

    // Left column (x=88..970): Broadsheet masthead title + 3 calm editorial lead cards (leaves y>=886 clear for live subtitles!)
    const kTitle = easeOut(seg(localT, 0.12, 0.48));
    ctx.save();
    ctx.globalAlpha = kTitle;
    ctx.translate(0, (1 - kTitle) * 14);
    txt(ctx, shot.brand_title || 'AI 晨报', SAFE.left, 218 + yOff, `900 94px ${FONTS.sans}`, T.ink);
    ctx.fillStyle = T.brand;
    ctx.fillRect(SAFE.left, 236 + yOff, 96, 6);
    const leadLines = wrapText(ctx, shot.lead_summary || '', `500 25px ${FONTS.sans}`, 840, 2);
    drawLines(ctx, leadLines, SAFE.left, 290 + yOff, `500 25px ${FONTS.sans}`, T.inkSub, 37);
    ctx.restore();

    const hls = shot.highlights || [];
    const cardBaseY = hasTopRuler ? 396 : 388;
    const cardStepY = hasTopRuler ? 158 : 164;
    const cardH = hasTopRuler ? 140 : 146;
    hls.slice(0, 3).forEach((item, i) => {
      const kh = easeOut(seg(localT, 0.35 + i * 0.16, 0.70 + i * 0.16));
      const y = cardBaseY + i * cardStepY;
      ctx.save();
      ctx.globalAlpha = kh;
      ctx.translate(0, (1 - kh) * 16);
      drawCard(ctx, T, SAFE.left, y, 860, cardH, { leftBar: i === 0 ? T.signal : T.brand });
      const tag = typeof item === 'string' ? `重点 0${i + 1}` : (item.tag || `0${i + 1}`);
      const title = typeof item === 'string' ? item : (item.title || '');
      drawBadge(ctx, T, SAFE.left + 26, y + 18, tag, {
        bg: i === 0 ? T.signalSoft : T.brandSoft,
        fg: i === 0 ? T.signal : T.brand,
        size: 18,
        h: 28,
      });
      txt(ctx, `0${i + 1}`, SAFE.left + 830, y + 42, `800 24px ${FONTS.num}`, T.border, 'right');
      const lines = wrapText(ctx, title, `700 26px ${FONTS.sans}`, 790, 2);
      drawLines(ctx, lines, SAFE.left + 26, y + 80, `700 26px ${FONTS.sans}`, T.ink, 35);
      ctx.restore();
    });

    // Right column (x=996..1832): Clean 2x2 framed editorial photo grid
    const previews = shot.preview_keys || shot.preview_images || [];
    const loadedImgs = previews.map(k => getImg(k)).filter(Boolean);
    const gx = 996, gy = hasTopRuler ? 156 : 144, gw = 836, gh = hasTopRuler ? 700 : 726, gap = 18;
    const stats = shot.opener_stats || {};

    if (loadedImgs.length >= 2) {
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
        const dy = (1 - kp) * 12;
        drawCard(ctx, T, cx, cy + dy, cw, ch, { shadowBlur: 18 });
        const im = loadedImgs[i];
        if (im) {
          drawFittedImage(ctx, T, im, cx + 10, cy + 10 + dy, cw - 20, ch - 20, { cover: true, shadow: false });
        } else {
          // Graceful editorial metadata tile instead of empty white box
          ctx.fillStyle = T.surfaceAlt;
          ctx.fillRect(cx + 12, cy + 12 + dy, cw - 24, ch - 24);
          drawBadge(ctx, T, cx + 28, cy + 32 + dy, `信号 0${i + 1}`, { bg: T.brandSoft, fg: T.brand, size: 17, h: 28 });
          const tags = stats.tags || [];
          txt(ctx, tags[i] || '科技焦点', cx + 28, cy + 110 + dy, `800 30px ${FONTS.sans}`, T.ink);
          const srcs = stats.sources || [];
          const sLines = wrapText(ctx, srcs[i] || 'MORNING BRIEFING', `500 20px ${FONTS.sans}`, cw - 56, 3);
          drawLines(ctx, sLines, cx + 28, cy + 162 + dy, `500 20px ${FONTS.sans}`, T.muted, 30);
        }
        ctx.restore();
      });
    } else {
      // Zero/single evidence photo fallback: Editorial Hero Visual + Edition Intelligence Dashboard (ZERO blank boxes!)
      const heroImg = loadedImgs[0] || getImg(shot.hero_image_key);
      const kpHero = easeOut(seg(localT, 0.20, 0.58));
      const heroH = 514;
      ctx.save();
      ctx.globalAlpha = kpHero;
      const hdy = (1 - kpHero) * 14;
      drawCard(ctx, T, gx, gy + hdy, gw, heroH, { topBar: T.brand, topBarH: 5, shadowBlur: 20 });
      if (heroImg) {
        drawFittedImage(ctx, T, heroImg, gx + 14, gy + 18 + hdy, gw - 28, heroH - 32, { cover: true, shadow: false });
      } else {
        // Pure typographic editorial masthead emblem if no image at all
        ctx.fillStyle = T.surfaceAlt;
        ctx.fillRect(gx + 16, gy + 20 + hdy, gw - 32, heroH - 36);
        txt(ctx, 'MORNING EDITION', gx + 48, gy + 110 + hdy, `800 24px ${FONTS.num}`, T.brand);
        txt(ctx, String(stats.story_count || hls.length || 6).padStart(2, '0'), gx + 48, gy + 310 + hdy, `900 180px ${FONTS.num}`, T.ink);
        txt(ctx, 'VERIFIED BRIEFINGS', gx + 48, gy + 368 + hdy, `700 26px ${FONTS.num}`, T.muted);
      }
      if (shot.is_fallback_sample || stats.is_fallback_sample) {
        drawBadge(ctx, T, gx + gw - 168, gy + 28 + hdy, 'DEMO 样本', { bg: T.highlight, fg: T.highlightInk, size: 17, h: 30 });
      }
      ctx.restore();

      // Bottom KPI + Source Digest Strip (y=gy+heroH+20 .. gy+gh)
      const kpStat = easeOut(seg(localT, 0.36, 0.72));
      const sy = gy + heroH + 20;
      const sh = gh - heroH - 20;
      ctx.save();
      ctx.globalAlpha = kpStat;
      const sdy = (1 - kpStat) * 12;
      drawCard(ctx, T, gx, sy + sdy, gw, sh, { shadowBlur: 16 });
      const kpis = [
        { num: String(stats.story_count || hls.length || 6).padStart(2, '0'), lbl: '今日动态', col: T.brand },
        { num: String(stats.source_count || 6).padStart(2, '0'), lbl: '覆盖媒体', col: T.ink },
        { num: String(stats.module_count || 9).padStart(2, '0'), lbl: '视觉章节', col: T.signal },
      ];
      const kw = (gw - 48) / 3;
      kpis.forEach((kp, ki) => {
        const kx = gx + 24 + ki * kw;
        if (ki > 0) {
          ctx.fillStyle = T.border;
          ctx.fillRect(kx - 10, sy + 26 + sdy, 1.5, 96);
        }
        txt(ctx, kp.num, kx + 10, sy + 88 + sdy, `900 54px ${FONTS.num}`, kp.col);
        txt(ctx, kp.lbl, kx + 10, sy + 120 + sdy, `600 19px ${FONTS.sans}`, T.muted);
      });
      ctx.fillStyle = T.border;
      ctx.fillRect(gx + 24, sy + 144 + sdy, gw - 48, 1.5);
      // Tag pills row
      const tags = (stats.tags && stats.tags.length ? stats.tags : hls.map(x => x.tag).filter(Boolean)).slice(0, 4);
      let tx = gx + 24;
      tags.forEach((tg, ti) => {
        const wB = drawBadge(ctx, T, tx, sy + 164 + sdy, `# ${tg}`, {
          bg: ti === 0 ? T.signalSoft : T.brandSoft,
          fg: ti === 0 ? T.signal : T.brand,
          size: 17,
          h: 30,
        });
        tx += wB + 12;
      });
      const srcLine = (stats.sources || []).slice(0, 3).join('  ·  ') || '官方博客 · GitHub · Hacker News';
      txt(ctx, `信源覆盖：${srcLine}`, gx + 24, sy + 236 + sdy, `500 19px ${FONTS.sans}`, T.inkSub);
      ctx.restore();
    }

    // Subtle editorial bottom footnote (shown on static cover or when no active subtitle band occupies y>=894)
    if (spec?.hide_subtitles || !(shot.captions && shot.captions.length)) {
      ctx.fillStyle = T.border;
      ctx.fillRect(SAFE.left, 1004, SAFE.width, 1.5);
      txt(ctx, '每日 AI 科技动态速览 · 清晰解读前沿变化', SAFE.left, 1040, `500 19px ${FONTS.sans}`, T.muted);
      txt(ctx, 'MORNING TECH BRIEFING', SAFE.right, 1040, `700 17px ${FONTS.num}`, T.muted, 'right');
    }
  },
};
