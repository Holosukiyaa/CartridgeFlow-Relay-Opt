import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge } from '../core.mjs';

export default {
  id: 'versus_bench',
  name: '实测性能与风险双轨对照',
  category: '数据图表',
  bestFor: '客观平衡报道新工具：左栏摆出实测高吞吐数据标尺，右栏对照工程界精度/局限提醒',
  durationHintSec: 10,
  demoData: {
    index_label: '05 / 10 · 端侧实测',
    source_tag: 'github.com/Niko1221/Strata × HN',
    header_badge: 'Strata 单日 +2,847 星 · 实测吞吐与量化精度对照',
    left: {
      tag: '实测亮点 · BENCHMARK',
      tone: 'brand',
      metric: '124 tok/s',
      metric_sub: 'RTX 4090 + 128GB DDR5 + 7950X3D 社区实测',
      meter_pct: 0.86,
      meter_label: '端侧吞吐表现',
      speaker: '@snehesht · Hacker News 实测反馈',
      quote: '“一键安装抹平了繁杂驱动与编译环境，跨 Intel、AMD、NVIDIA 与 Apple 芯片开箱即用，实测运行意外顺滑。”',
      takeaway: '优势：消费级主机零编译门槛，吞吐可观',
    },
    right: {
      tag: '工程提醒 · QUALITY CHECK',
      tone: 'signal',
      metric: '< 4-bit',
      metric_sub: '极低比特量化精度退化风险提示',
      meter_pct: 0.42,
      meter_label: '严肃生产保守度',
      speaker: '@a11r · Hacker News 一线工程师',
      quote: '“对低于 4-bit 的极低量化保持谨慎，复杂推理任务质量可能显著下滑；严肃生产仍倾向标准 4-bit 基准。”',
      takeaway: '建议：日常尝鲜很省心，精准任务须自测基准',
    },
    captions: [
      { zh: 'Strata 社区实测跑出 {124 tok/s}，但工程派提醒防范低于 4-bit 量化掉点', sub: '单日暴涨 2,847 星登顶开源榜，全硬件一键安装降低端侧部署门槛' },
    ],
  },
  render(ctx, shot, t, { T }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // Centered top topic strip
    const kTop = easeOut(seg(localT, 0, 0.28));
    ctx.save();
    ctx.globalAlpha = kTop;
    drawCard(ctx, T, SAFE.left, 134, SAFE.width, 58, { shadow: false, fill: T.surfaceAlt });
    txt(ctx, shot.header_badge || '实测与风险客观对照', SAFE.left + SAFE.width / 2, 171, `800 24px ${FONTS.sans}`, T.ink, 'center');
    ctx.restore();

    const gap = 32;
    const cw = Math.floor((SAFE.width - gap) / 2);
    const sides = [
      { data: shot.left || {}, x: SAFE.left, delay: 0.10 },
      { data: shot.right || {}, x: SAFE.left + cw + gap, delay: 0.26 },
    ];

    sides.forEach(({ data, x, delay }) => {
      const k = easeOut(seg(localT, delay, delay + 0.36));
      const isSig = data.tone === 'signal';
      const col = isSig ? T.signal : T.brand;
      const soft = isSig ? T.signalSoft : T.brandSoft;
      const y = 216 + (1 - k) * 16;
      const h = 640;

      ctx.save();
      ctx.globalAlpha = k;
      drawCard(ctx, T, x, y, cw, h, { topBar: col, topBarH: 5 });

      drawBadge(ctx, T, x + 36, y + 34, data.tag || '', { bg: soft, fg: col, leftRule: true });
      txt(ctx, data.metric || '', x + 36, y + 162, `800 84px ${FONTS.num}`, col);
      txt(ctx, data.metric_sub || '', x + 36, y + 206, `600 21px ${FONTS.sans}`, T.muted);

      // Calm horizontal benchmark bar
      const km = easeOut(seg(localT, delay + 0.18, delay + 0.72));
      const barY = y + 236, barW = cw - 72;
      ctx.fillStyle = T.surfaceAlt;
      ctx.fillRect(x + 36, barY, barW, 14);
      ctx.fillStyle = col;
      ctx.fillRect(x + 36, barY, barW * (data.meter_pct ?? 0.7) * km, 14);
      if (data.meter_label) {
        txt(ctx, data.meter_label, x + 36 + barW, barY - 8, `600 17px ${FONTS.sans}`, T.muted, 'right');
      }

      ctx.fillStyle = T.border;
      ctx.fillRect(x + 36, y + 280, barW, 1.5);
      txt(ctx, data.speaker || '', x + 36, y + 322, `700 22px ${FONTS.num}`, T.ink);

      const qFont = `500 28px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, data.quote || '', qFont, barW, 5), x + 36, y + 372, qFont, T.inkSub, 44);

      if (data.takeaway) {
        ctx.fillStyle = soft;
        ctx.fillRect(x + 36, y + h - 88, barW, 56);
        ctx.fillStyle = col;
        ctx.fillRect(x + 36, y + h - 88, 5, 56);
        txt(ctx, data.takeaway, x + 56, y + h - 52, `700 23px ${FONTS.sans}`, col);
      }
      ctx.restore();
    });
  },
};
