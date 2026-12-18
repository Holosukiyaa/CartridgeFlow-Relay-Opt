import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage } from '../core.mjs';

export default {
  id: 'comment_feed',
  name: '社区一线热评流',
  category: '社区观点',
  bestFor: '产品争议或社区热议：左栏展示原帖截图与核心事实，右栏 3 条真实社区评论卡片依次浮现',
  durationHintSec: 10,
  demoData: {
    index_label: '03 / 10 · 开发者讨论',
    source_tag: 'X 实测 × Hacker News · 453 分',
    tag: '产品体验争议',
    headline: 'Claude Code 执行 /feedback 写故障报告，消耗用户自身 Token',
    fact_summary: '开发者实测发现调用 /feedback 整理上下文并提交 Bug 报告时，会直接计入用户个人 Token 额度。',
    image_path: 'cl-2f0509393880/fig1_a895e81380.png',
    comments: [
      {
        author: '@surround',
        channel: 'Hacker News',
        stance: '澄清事实',
        tone: 'brand',
        text: '“只在主动输入 /feedback 时触发，并非后台静默扣费，整理单次报告本身逻辑透明。”',
      },
      {
        author: '@crazygringo',
        channel: 'Hacker News',
        stance: '理性派',
        tone: 'brand',
        text: '“整理一份 Bug 报告消耗的 Token 非常少，实际花费几乎可以忽略，没必要过度放大。”',
      },
      {
        author: '@alex43578',
        channel: 'Hacker News',
        stance: '批评派',
        tone: 'signal',
        text: '“钱虽不多，但帮厂商捉虫还要扣自己额度，叠加近期各种限制态度，观感非常割裂。”',
      },
    ],
    captions: [
      { zh: 'Claude Code 用 /feedback 报故障竟扣 {用户自己 Token}，HN 122 条评论热议', sub: '理性派称主动触发开销极小，批评派认为“帮厂商修错还自费”体验割裂' },
    ],
  },
  render(ctx, shot, t, { T, getImg }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // Left column (x=88..838): Fact summary + terminal evidence screenshot
    const kL = easeOut(seg(localT, 0, 0.34));
    ctx.save();
    ctx.globalAlpha = kL;
    drawBadge(ctx, T, SAFE.left, 138, shot.tag || '社区热议', { bg: T.brandSoft, fg: T.brand, leftRule: true });
    const hFont = `900 38px ${FONTS.sans}`;
    const hLines = wrapText(ctx, shot.headline || '', hFont, 740, 2);
    let y = drawLines(ctx, hLines, SAFE.left, 224, hFont, T.ink, 50) + 18;
    const fFont = `500 24px ${FONTS.sans}`;
    y = drawLines(ctx, wrapText(ctx, shot.fact_summary || '', fFont, 740, 3), SAFE.left, y, fFont, T.inkSub, 36) + 22;

    const im = getImg(shot.image_key || shot.image_path);
    if (im) {
      drawFittedImage(ctx, T, im, SAFE.left, y, 740, Math.max(240, 846 - y));
    }
    ctx.restore();

    // Right column (x=874..1832): 3 staggered perspective cards
    const rx = 874, rw = SAFE.right - rx;
    txt(ctx, '关键表态与背景 · KEY PERSPECTIVES', rx, 162, `800 18px ${FONTS.num}`, T.muted);
    ctx.fillStyle = T.border;
    ctx.fillRect(rx, 178, rw, 1.5);

    (shot.comments || []).slice(0, 3).forEach((cm, i) => {
      const kc = easeOut(seg(localT, 0.22 + i * 0.28, 0.60 + i * 0.28));
      const cy = 200 + i * 222 + (1 - kc) * 20;
      const isSig = cm.tone === 'signal';
      const accent = isSig ? T.signal : T.brand;
      const soft = isSig ? T.signalSoft : T.brandSoft;

      ctx.save();
      ctx.globalAlpha = kc;
      drawCard(ctx, T, rx, cy, rw, 198, { leftBar: accent });
      // Author + channel + stance pill
      txt(ctx, cm.author || '', rx + 28, cy + 44, `800 24px ${FONTS.num}`, T.ink);
      const aw = ctx.measureText(cm.author || '').width;
      txt(ctx, `·  ${cm.channel || ''}`, rx + 42 + aw, cy + 44, `500 19px ${FONTS.sans}`, T.muted);
      if (cm.stance) {
        ctx.font = `700 17px ${FONTS.sans}`;
        const pillW = ctx.measureText(cm.stance).width + 24;
        drawBadge(ctx, T, rx + rw - pillW - 24, cy + 18, cm.stance, { bg: soft, fg: accent, size: 17, h: 30, padX: 12 });
      }
      ctx.fillStyle = T.border;
      ctx.fillRect(rx + 28, cy + 62, rw - 56, 1);

      const qFont = `500 25px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, cm.text || '', qFont, rw - 56, 3), rx + 28, cy + 104, qFont, T.ink, 36);
      ctx.restore();
    });
  },
};
