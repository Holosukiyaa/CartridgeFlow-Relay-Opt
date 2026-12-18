import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage, drawTabularNum } from '../core.mjs';

export default {
  id: 'event_timeline',
  name: '事件因果时间轴',
  category: '政策调查',
  bestFor: '监管调查、突发舆情或连续进展：左图+热度数字，右侧三步纵向因果链依次连线点亮',
  durationHintSec: 9,
  demoData: {
    index_label: '02 / 10 · 算力监管',
    source_tag: 'New Republic × Hacker News',
    tag: '监管调查追踪',
    metric_num: '674',
    metric_unit: 'HN 热度分 · 368 条评论',
    headline: '美商务部长被曝干预英伟达调查，多名副手直报 FBI',
    image_path: 'cl-99df1e62e5bd/fig1_f86c7e5132.png',
    image_caption: 'New Republic 原文报道配图',
    steps: [
      { stage: '阶段 01 · 起因', title: '内部芯片流向调查展开', desc: '美国商务部针对英伟达芯片合规与流向推进专项调查。' },
      { stage: '阶段 02 · 升级', title: '部长多次介入调查流程', desc: '外媒披露部长卢特尼克频繁干预下属调查工作，引发内部严重分歧。' },
      { stage: '阶段 03 · 爆发', title: '多名副手越级直报 FBI', desc: '下属官员绕过部门常规流程直接向 FBI 汇报，消息登顶 HN 热榜。' },
    ],
    captions: [
      { zh: '美商务部长被曝频繁干预英伟达调查，多名副手绕过内部 {直报 FBI}', sub: 'New Republic 深度报道引发 Hacker News 674 分、368 条一线热议' },
    ],
  },
  render(ctx, shot, t, { T, getImg }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // Left column (x=88..796): Photo plate + headline + metric
    const kLeft = easeOut(seg(localT, 0, 0.36));
    ctx.save();
    ctx.globalAlpha = kLeft;
    drawBadge(ctx, T, SAFE.left, 138, shot.tag || '事件追踪', { bg: T.signalSoft, fg: T.signal, leftRule: true });
    const hFont = `900 38px ${FONTS.sans}`;
    const hLines = wrapText(ctx, shot.headline || '', hFont, 710, 2);
    const afterH = drawLines(ctx, hLines, SAFE.left, 224, hFont, T.ink, 50) + 18;

    const im = getImg(shot.image_key || shot.image_path);
    if (im) {
      drawFittedImage(ctx, T, im, SAFE.left, afterH, 710, 386, { cover: true });
    }
    if (shot.image_caption) {
      txt(ctx, shot.image_caption, SAFE.left, afterH + 416, `500 18px ${FONTS.sans}`, T.muted);
    }

    // Bottom metric box on left
    const my = 744;
    drawCard(ctx, T, SAFE.left, my, 710, 108, { leftBar: T.signal });
    const kr = easeOut(seg(localT, 0.12, 0.72));
    const numVal = Math.round(Number(shot.metric_num || 0) * kr);
    const nw = drawTabularNum(ctx, String(numVal), SAFE.left + 28, my + 74, 62, T.signal);
    txt(ctx, shot.metric_unit || '', SAFE.left + 44 + nw, my + 66, `600 24px ${FONTS.sans}`, T.inkSub);
    ctx.restore();

    // Right column (x=856..1832): Vertical 3-node causal timeline drawing cleanly top -> bottom
    const tx = 892, cardX = 948, cardW = SAFE.right - cardX;
    const steps = (shot.steps || []).slice(0, 3);
    const ys = [148, 390, 632];

    // Vertical connecting spine animated top -> bottom
    const kLine = easeOut(seg(localT, 0.18, 1.10));
    ctx.strokeStyle = T.border;
    ctx.lineWidth = 3;
    ctx.beginPath(); ctx.moveTo(tx, ys[0] + 34); ctx.lineTo(tx, ys[2] + 34); ctx.stroke();
    ctx.strokeStyle = T.signal;
    ctx.lineWidth = 4;
    ctx.beginPath();
    ctx.moveTo(tx, ys[0] + 34);
    ctx.lineTo(tx, ys[0] + 34 + (ys[2] - ys[0]) * kLine);
    ctx.stroke();

    steps.forEach((st, i) => {
      const ks = easeOut(seg(localT, 0.20 + i * 0.28, 0.56 + i * 0.28));
      const y = ys[i];
      ctx.save();
      ctx.globalAlpha = ks;
      // Timeline node circle
      ctx.fillStyle = i === 2 ? T.signal : T.surface;
      ctx.beginPath(); ctx.arc(tx, y + 34, 14, 0, Math.PI * 2); ctx.fill();
      ctx.strokeStyle = i === 2 ? T.signal : T.brand;
      ctx.lineWidth = 3.5;
      ctx.stroke();
      txt(ctx, String(i + 1), tx, y + 41, `800 17px ${FONTS.num}`, i === 2 ? T.inkInv : T.brand, 'center');

      // Step card
      drawCard(ctx, T, cardX + (1 - ks) * 20, y, cardW, 210, {
        topBar: i === 2 ? T.signal : T.brand,
        topBarH: 4,
      });
      txt(ctx, st.stage || '', cardX + 28 + (1 - ks) * 20, y + 42, `700 19px ${FONTS.sans}`, i === 2 ? T.signal : T.brand);
      txt(ctx, st.title || '', cardX + 28 + (1 - ks) * 20, y + 86, `900 30px ${FONTS.sans}`, T.ink);
      const dFont = `500 24px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, st.desc || '', dFont, cardW - 56, 2), cardX + 28 + (1 - ks) * 20, y + 132, dFont, T.inkSub, 35);
      ctx.restore();
    });
  },
};
