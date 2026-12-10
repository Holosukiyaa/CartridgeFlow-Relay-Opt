import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge } from '../core.mjs';

export default {
  id: 'arch_flow',
  name: '三层技术架构流',
  category: '开源规格',
  bestFor: '解释工程原理、调度架构或数据链路（如 GPU → 内存 → SSD 异构推理）：三节点依次点亮+动态数据流线',
  durationHintSec: 9,
  demoData: {
    index_label: '06 / 10 · 异构推理',
    source_tag: 'github.com/magnitudedev/magnitude · ★10,981',
    tag: '单日 +1,026 星 · 架构原理',
    headline: 'Magnitude：把超大模型权重自动拆摊到 GPU、内存与 SSD 协同推理',
    nodes: [
      { code: 'TIER 01', title: 'GPU 显存', role: '热层权重高速计算', detail: '优先承接高频激活层，最大化实时生成吞吐。' },
      { code: 'TIER 02', title: '系统内存 RAM', role: '中频层动态承接', detail: '显存不足时平滑接管溢出权重，不再直接 OOM 报错。' },
      { code: 'TIER 03', title: '固态硬盘 SSD', role: '冷层按需流式读取', detail: '普通 Mac / PC 也能借 NVMe 带宽硬跑超大参数模型。' },
    ],
    footer_notes: [
      '硬件兼容：原生支持 Apple Silicon、NVIDIA、AMD、Intel，甚至纯 CPU 也可兜底运行。',
      '定位意义：打破“必须买高价大显存卡”的硬门槛，让个人电脑跑动开源超大模型。',
    ],
    captions: [
      { zh: 'Magnitude 单日涨超千星：显存不够时由 {内存与 SSD 协同接管}', sub: '自动分层调度超大模型权重，普通消费级电脑也能稳定运行' },
    ],
  },
  render(ctx, shot, t, { T }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // Top title area
    const kH = easeOut(seg(localT, 0, 0.30));
    ctx.save();
    ctx.globalAlpha = kH;
    drawBadge(ctx, T, SAFE.left, 138, shot.tag || '架构原理', { bg: T.brandSoft, fg: T.brand, leftRule: true });
    txt(ctx, shot.headline || '', SAFE.left, 224, `900 40px ${FONTS.sans}`, T.ink);
    ctx.restore();

    // 3 Connected Architecture Tier Nodes (y=266..618)
    const nodes = (shot.nodes || []).slice(0, 3);
    const nw = 500, nh = 336, gap = 122;
    const ny = 272;
    const xs = [SAFE.left, SAFE.left + nw + gap, SAFE.left + (nw + gap) * 2];

    // Connecting pipelines between nodes with steady flowing data pulses
    for (let i = 0; i < 2; i++) {
      const x1 = xs[i] + nw, x2 = xs[i + 1], midY = ny + nh / 2;
      const kl = easeOut(seg(localT, 0.35 + i * 0.25, 0.72 + i * 0.25));
      ctx.strokeStyle = T.border;
      ctx.lineWidth = 4;
      ctx.beginPath(); ctx.moveTo(x1, midY); ctx.lineTo(x2, midY); ctx.stroke();

      ctx.strokeStyle = T.brand;
      ctx.lineWidth = 4;
      ctx.beginPath(); ctx.moveTo(x1, midY); ctx.lineTo(x1 + (x2 - x1) * kl, midY); ctx.stroke();

      // Arrowhead + calm moving pulse dot along the link
      if (kl > 0.95) {
        ctx.fillStyle = T.brand;
        ctx.beginPath();
        ctx.moveTo(x2 - 2, midY);
        ctx.lineTo(x2 - 16, midY - 9);
        ctx.lineTo(x2 - 16, midY + 9);
        ctx.closePath();
        ctx.fill();

        const phase = ((localT * 0.65 + i * 0.35) % 1);
        const px = x1 + 14 + (x2 - x1 - 30) * phase;
        ctx.beginPath(); ctx.arc(px, midY, 6, 0, Math.PI * 2); ctx.fill();
      }
    }

    nodes.forEach((nd, i) => {
      const kn = easeOut(seg(localT, 0.12 + i * 0.22, 0.48 + i * 0.22));
      const x = xs[i], y = ny + (1 - kn) * 18;
      ctx.save();
      ctx.globalAlpha = kn;
      drawCard(ctx, T, x, y, nw, nh, { topBar: i === 0 ? T.brand : i === 1 ? T.ink : T.signal, topBarH: 5 });
      drawBadge(ctx, T, x + 28, y + 30, nd.code || `TIER 0${i + 1}`, {
        bg: i === 2 ? T.signalSoft : T.brandSoft,
        fg: i === 2 ? T.signal : T.brand,
        size: 17,
        h: 30,
      });
      txt(ctx, nd.title || '', x + 28, y + 124, `900 42px ${FONTS.sans}`, T.ink);
      txt(ctx, nd.role || '', x + 28, y + 168, `700 22px ${FONTS.sans}`, i === 2 ? T.signal : T.brand);
      ctx.fillStyle = T.border;
      ctx.fillRect(x + 28, y + 190, nw - 56, 1.5);
      const dFont = `500 24px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, nd.detail || '', dFont, nw - 56, 3), x + 28, y + 234, dFont, T.inkSub, 36);
      ctx.restore();
    });

    // Bottom 2-column takeaway strip (y=646..848)
    const notes = (shot.footer_notes || []).slice(0, 2);
    const fnW = Math.floor((SAFE.width - 28) / 2);
    notes.forEach((nt, i) => {
      const kf = easeOut(seg(localT, 0.65 + i * 0.16, 0.98 + i * 0.16));
      const x = SAFE.left + i * (fnW + 28);
      ctx.save();
      ctx.globalAlpha = kf;
      drawCard(ctx, T, x, 650, fnW, 196, { leftBar: T.brand, fill: T.surface });
      txt(ctx, i === 0 ? '跨平台支持' : '工程价值', x + 28, 694, `800 21px ${FONTS.sans}`, T.brand);
      const nFont = `500 25px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, nt, nFont, fnW - 56, 3), x + 28, 740, nFont, T.ink, 36);
      ctx.restore();
    });
  },
};
