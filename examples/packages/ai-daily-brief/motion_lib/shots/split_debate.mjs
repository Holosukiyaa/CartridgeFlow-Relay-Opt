import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge } from '../core.mjs';

export default {
  id: 'split_debate',
  name: '深度观点双栏辩论',
  category: '社区观点',
  bestFor: '技术路线分歧、研究长文引发的双方激辩：清晰展示问题核心 + 左右两派论点、原话与共识落点',
  durationHintSec: 10,
  demoData: {
    index_label: '08 / 10 · Agent 研究',
    source_tag: 'Anthropic Research × HN · 635 分',
    tag: '技术路线激辩',
    question: 'Agent 记忆系统总翻车：该「少写花哨规则」还是「管好时效边界」？',
    left: {
      stance: '原文作者派 · 极简保留',
      speaker: '@gradienthiker (文章作者) · @vintermann',
      tone: 'brand',
      quote: '“记忆系统里大量复杂设计其实源于过度焦虑。更本质的原则是：在万不得已之前，不要过早压缩或丢弃原始信息。”',
      conclusion: '核心主张：保持上下文简洁，把理解交给持续变强的底座模型。',
    },
    right: {
      stance: '工程实战派 · 边界治理',
      speaker: '@peterbell_nyc (Hacker News 一线评论)',
      tone: 'signal',
      quote: '“朴素记忆系统很糟糕。人类说话极少标明时效和适用范围，结果 Agent 把陈年旧话当铁律过度泛化，甚至开始抠字眼犟嘴。”',
      conclusion: '核心主张：痛点不是存不下，而是缺少有效期与作用域标记。',
    },
    captions: [
      { zh: 'Anthropic《Agent 记忆的苦涩教训》登 HN 635 分，激辩焦点落在 {时效与边界}', sub: '作者主张少堆砌脆弱规则、尽量保留原始信息；工程派强调必须管理记忆有效期' },
    ],
  },
  render(ctx, shot, t, { T }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // Top editorial debate question banner
    const kQ = easeOut(seg(localT, 0, 0.30));
    ctx.save();
    ctx.globalAlpha = kQ;
    const bw = drawBadge(ctx, T, SAFE.left, 134, shot.tag || '深度激辩', { bg: T.brandSoft, fg: T.brand, leftRule: true });
    txt(ctx, shot.question || '', SAFE.left + bw + 20, 162, `900 34px ${FONTS.sans}`, T.ink);
    ctx.fillStyle = T.border;
    ctx.fillRect(SAFE.left, 188, SAFE.width, 1.5);
    ctx.restore();

    // Balanced side-by-side calm newsroom columns
    const gap = 36;
    const cw = Math.floor((SAFE.width - gap) / 2);
    const cy = 212, ch = 640;
    const cols = [
      { data: shot.left || {}, x: SAFE.left, delay: 0.12 },
      { data: shot.right || {}, x: SAFE.left + cw + gap, delay: 0.30 },
    ];

    cols.forEach(({ data, x, delay }) => {
      const k = easeOut(seg(localT, delay, delay + 0.36));
      const isSig = data.tone === 'signal';
      const col = isSig ? T.signal : T.brand;
      const soft = isSig ? T.signalSoft : T.brandSoft;

      ctx.save();
      ctx.globalAlpha = k;
      drawCard(ctx, T, x, cy + (1 - k) * 14, cw, ch, { topBar: col, topBarH: 5 });

      drawBadge(ctx, T, x + 36, cy + 36, data.stance || '', { bg: soft, fg: col, size: 22, h: 38, padX: 16 });
      txt(ctx, data.speaker || '', x + 36, cy + 114, `700 22px ${FONTS.num}`, T.muted);
      ctx.fillStyle = T.border;
      ctx.fillRect(x + 36, cy + 136, cw - 72, 1.5);

      // Subtle decorative open quote mark
      txt(ctx, '“', x + 28, cy + 236, `900 96px ${FONTS.num}`, soft);
      const qFont = `600 32px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, data.quote || '', qFont, cw - 72, 6), x + 36, cy + 216, qFont, T.ink, 50);

      if (data.conclusion) {
        const py = cy + ch - 116;
        ctx.fillStyle = soft;
        ctx.fillRect(x + 36, py, cw - 72, 82);
        ctx.fillStyle = col;
        ctx.fillRect(x + 36, py, 5, 82);
        const cFont = `700 23px ${FONTS.sans}`;
        drawLines(ctx, wrapText(ctx, data.conclusion, cFont, cw - 108, 2), x + 56, py + 34, cFont, col, 32);
      }
      ctx.restore();
    });
  },
};
