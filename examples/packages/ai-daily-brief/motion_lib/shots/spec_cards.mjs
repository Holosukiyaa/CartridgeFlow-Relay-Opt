import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage } from '../core.mjs';

export default {
  id: 'spec_cards',
  name: '模型与版本硬核规格矩阵',
  category: '开源规格',
  bestFor: '新模型或重大软件版本发布：左栏 2×2 硬核参数规格卡依次点亮，右栏高清原生界面实拍',
  durationHintSec: 10,
  demoData: {
    index_label: '04 / 10 · 开源发布',
    source_tag: 'github.com/unslothai/unsloth · ★81,887',
    tag: '原生桌面端发布',
    headline: 'Unsloth 推出本地图形界面，第一时间适配 Qwen4 35B-A3B',
    specs: [
      { label: '模型架构', value: '35B MoE', desc: '每次推理仅激活 3B 参数' },
      { label: '上下文窗口', value: '1M Token', desc: '原生支持多模态视觉输入' },
      { label: '格式兼容', value: 'GGUF / MLX', desc: '覆盖 DeepSeek-V4.1 与 Gemma 4' },
      { label: '社区热度', value: '★81,887', desc: '今日新增 +483 Stars' },
    ],
    image_path: 'cl-365198f50bd3/fig1_f03335d4dc.png',
    image_caption: 'Unsloth 原生桌面端官方实拍（2304×1440）',
    captions: [
      { zh: '8 万星项目 Unsloth 推原生桌面端，首发适配 {Qwen4 35B-A3B}', sub: '仅激活 3B 参数支持百万上下文，本地对话与微调任务全面可视化' },
    ],
  },
  render(ctx, shot, t, { T, getImg }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // Header row across top of stage
    const kH = easeOut(seg(localT, 0, 0.30));
    ctx.save();
    ctx.globalAlpha = kH;
    const bw = drawBadge(ctx, T, SAFE.left, 134, shot.tag || '版本规格', { bg: T.brandSoft, fg: T.brand, leftRule: true });
    txt(ctx, shot.headline || '', SAFE.left + bw + 20, 162, `900 34px ${FONTS.sans}`, T.ink);
    ctx.restore();

    // Left 2x2 Spec Matrix (x=88..820, y=194..848)
    const specs = (shot.specs || []).slice(0, 4);
    const cw = 352, ch = 314, gap = 24;
    specs.forEach((sp, i) => {
      const col = i % 2, row = Math.floor(i / 2);
      const ks = easeOut(seg(localT, 0.14 + i * 0.15, 0.48 + i * 0.15));
      const x = SAFE.left + col * (cw + gap);
      const y = 196 + row * (ch + gap) + (1 - ks) * 14;
      ctx.save();
      ctx.globalAlpha = ks;
      drawCard(ctx, T, x, y, cw, ch, { topBar: i === 0 ? T.brand : T.borderStrong, topBarH: 4 });
      txt(ctx, sp.label || '', x + 26, y + 48, `700 20px ${FONTS.sans}`, T.muted);
      txt(ctx, sp.value || '', x + 26, y + 148, `800 54px ${FONTS.num}`, i === 0 ? T.brand : T.ink);
      ctx.fillStyle = T.border;
      ctx.fillRect(x + 26, y + 178, cw - 52, 1.5);
      const dFont = `500 23px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, sp.desc || '', dFont, cw - 52, 2), x + 26, y + 224, dFont, T.inkSub, 34);
      ctx.restore();
    });

    // Right Crisp UI Screenshot Plate (x=848..1832, y=196..848)
    const kImg = easeOut(seg(localT, 0.10, 0.42));
    ctx.save();
    ctx.globalAlpha = kImg;
    const im = getImg(shot.image_key || shot.image_path);
    if (im) {
      drawFittedImage(ctx, T, im, 848, 196, SAFE.right - 848, 616);
    }
    if (shot.image_caption) {
      txt(ctx, shot.image_caption, 848 + (SAFE.right - 848) / 2, 844, `500 19px ${FONTS.sans}`, T.muted, 'center');
    }
    ctx.restore();
  },
};
