import { SAFE, FONTS, seg, easeOut, txt, tw, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge } from '../core.mjs';

export default {
  id: 'dossier_highlight',
  name: '官方声明文档荧光笔',
  category: '政策调查',
  bestFor: '联合声明、研究论文、政策原文：左栏真实档案纸+荧光笔逐行扫过原文，右栏三点客观拆解',
  durationHintSec: 10,
  demoData: {
    index_label: '01 / 10 · 安全预警',
    source_tag: 'openai.com × anthropic.com',
    doc_header: 'JOINT STATEMENT · CRYPTOGRAPHY',
    doc_date: 'Published by OpenAI & Anthropic',
    doc_title: 'Joint statement on recent advances in cryptography',
    doc_paragraphs: [
      'In recent months, while testing unreleased frontier models, researchers at OpenAI and Anthropic separately found weaknesses in some of the cryptography that protects the internet.',
      'We strongly support faster adoption of NIST’s post-quantum standards, which are unaffected by these findings.',
      'While they are not an immediate threat to the public, industry-wide migration requires months of coordinated engineering work.',
    ],
    highlight_lines: [1],
    stamp_text: '官方联合发布',
    tag: '联合安全通告',
    headline: 'OpenAI 与 Anthropic 罕见联手呼吁加速迁移后量子密码',
    points: [
      { label: '发现背景', text: '双方在测试未发布前沿模型时，各自发现部分现网加密算法存在弱点。' },
      { label: '安全边界', text: '明确确认 NIST 后量子密码标准不受影响，应尽快推进标准替代。' },
      { label: '时间窗口', text: '暂无迫在眉睫的公共威胁，但行业升级周期长达数月，须提前部署。' },
    ],
    captions: [
      { zh: 'OpenAI 与 Anthropic 罕见联合发声：呼吁尽快迁移 {NIST 后量子标准}', sub: '测试未发布模型各自发现现网加密弱点，标准后量子方案不受影响' },
    ],
  },
  render(ctx, shot, t, { T }) {
    drawPaperCanvas(ctx, T, { desk: true });
    const localT = t - shot.a;

    // Left: Crisp official document sheet on newsroom desk (x=88..946)
    const kDoc = easeOut(seg(localT, 0, 0.38));
    ctx.save();
    ctx.globalAlpha = kDoc;
    ctx.translate(0, (1 - kDoc) * 18);
    const dx = SAFE.left, dy = 138, dw = 842, dh = 716;
    drawCard(ctx, T, dx, dy, dw, dh, {
      fill: T.isLight ? '#FFFFFF' : '#1E232D',
      topBar: T.signal,
      topBarH: 5,
      shadowBlur: 30,
    });

    // Document masthead
    txt(ctx, shot.doc_header || 'OFFICIAL STATEMENT', dx + 42, dy + 54, `800 18px ${FONTS.num}`, T.signal);
    txt(ctx, shot.doc_date || '', dx + dw - 42, dy + 54, `600 17px ${FONTS.num}`, T.muted, 'right');
    ctx.fillStyle = T.border;
    ctx.fillRect(dx + 42, dy + 72, dw - 84, 1.5);

    const docTitleFont = `900 32px ${FONTS.sans}`;
    const dtLines = wrapText(ctx, shot.doc_title || '', docTitleFont, dw - 84, 2);
    let py = drawLines(ctx, dtLines, dx + 42, dy + 124, docTitleFont, T.ink, 42) + 22;

    // Document body paragraphs with calm left-to-right paper highlighter sweep!
    const hlSet = new Set(shot.highlight_lines || [1]);
    const pFont = `500 22px ${FONTS.sans}`;
    (shot.doc_paragraphs || []).slice(0, 3).forEach((para, idx) => {
      const pLines = wrapText(ctx, para, pFont, dw - 92, 4);
      const isHl = hlSet.has(idx);
      if (isHl) {
        pLines.forEach((line, li) => {
          const kh = easeOut(seg(localT, 0.45 + li * 0.20, 0.85 + li * 0.20));
          if (kh > 0) {
            const lw = tw(ctx, line, pFont);
            ctx.fillStyle = T.highlight;
            ctx.fillRect(dx + 38, py + li * 34 - 22, (lw + 10) * kh, 28);
          }
        });
      }
      py = drawLines(ctx, pLines, dx + 42, py, pFont, isHl ? T.highlightInk : T.inkSub, 34) + 26;
    });

    // Editorial verified stamp in bottom-right corner of document
    const kStamp = easeOut(seg(localT, 0.95, 1.25));
    if (kStamp > 0 && shot.stamp_text) {
      ctx.save();
      ctx.globalAlpha = kStamp;
      const sx = dx + dw - 246, sy = dy + dh - 84;
      ctx.strokeStyle = T.signal;
      ctx.lineWidth = 2.5;
      ctx.strokeRect(sx, sy, 204, 46);
      txt(ctx, shot.stamp_text, sx + 102, sy + 31, `800 21px ${FONTS.sans}`, T.signal, 'center');
      ctx.restore();
    }
    ctx.restore();

    // Right: Calm 3-point journalistic breakdown (x=974..1832)
    const rx = 974, rw = SAFE.right - rx;
    const kHead = easeOut(seg(localT, 0.10, 0.42));
    ctx.save();
    ctx.globalAlpha = kHead;
    drawBadge(ctx, T, rx, 144, shot.tag || '权威核查', { bg: T.signalSoft, fg: T.signal, leftRule: true });
    const hFont = `900 38px ${FONTS.sans}`;
    const hLines = wrapText(ctx, shot.headline || '', hFont, rw, 2);
    let ry = drawLines(ctx, hLines, rx, 232, hFont, T.ink, 50) + 28;
    ctx.restore();

    (shot.points || []).slice(0, 3).forEach((pt, i) => {
      const kp = easeOut(seg(localT, 0.28 + i * 0.18, 0.62 + i * 0.18));
      ctx.save();
      ctx.globalAlpha = kp;
      const cy = ry + i * 176 + (1 - kp) * 14;
      drawCard(ctx, T, rx, cy, rw, 152, { leftBar: i === 1 ? T.brand : T.signal });
      txt(ctx, `0${i + 1}  ${pt.label || ''}`, rx + 26, cy + 40, `800 21px ${FONTS.sans}`, i === 1 ? T.brand : T.signal);
      const bFont = `500 25px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, pt.text || '', bFont, rw - 52, 3), rx + 26, cy + 82, bFont, T.ink, 36);
      ctx.restore();
    });
  },
};
