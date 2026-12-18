import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage, getAuditCropTop } from '../core.mjs';

export default {
  id: 'spotlight_zoom',
  name: '高清界面 + 局部放大镜标注',
  category: '实拍界面',
  bestFor: '高清软件后台、仪表盘或财报截图：整图保持静止零抖动，同时框选并 2× 局部放大关键指标区',
  durationHintSec: 10,
  demoData: {
    index_label: '07 / 10 · 苹果生态实拍',
    source_tag: 'github.com/jundot/omlx · ★24,911 (+305)',
    tag: '原生面板实拍',
    headline: 'oMLX 逼近 2.5 万星：Mac 菜单栏原生推理服务与 SSD 分级缓存',
    image_path: 'cl-f0f10635d5b4/fig4_b704c664ef.png',
    // Normalized [fx, fy, fw, fh] pointing straight at "CACHE EFFICIENCY 85.1%"
    focus_rect: [0.71, 0.30, 0.22, 0.10],
    callout_title: '85.1% 缓存命中',
    callout_sub: 'SSD 分级 KV 缓存 · 901.4 tok/s 提示处理',
    side_notes: [
      { label: '常驻形态', text: 'macOS 顶部菜单栏直接启停，兼容 OpenAI / Claude 本地接口。' },
      { label: '核心特性', text: '连续批处理 + 分级 KV 卸载到 SSD，长上下文复用速度大幅提升。' },
      { label: '当前版本', text: 'v0.8.5 稳定版已发布，同步提供 v0.8.6rc1 预览版。' },
    ],
    captions: [
      { zh: '面向苹果芯片的 oMLX 逼近 2.5 万星，面板实测 SSD 缓存命中率达 {85.1%}', sub: '常驻 Mac 菜单栏托管连续批处理服务，直接暴露本地 OpenAI / Claude 接口' },
    ],
  },
  render(ctx, shot, t, { T, getImg }) {
    drawPaperCanvas(ctx, T, { desk: true });
    const localT = t - shot.a;

    // Compact title row
    const bw = drawBadge(ctx, T, SAFE.left, 132, shot.tag || '界面实拍', { bg: T.brandSoft, fg: T.brand, leftRule: true });
    txt(ctx, shot.headline || '', SAFE.left + bw + 18, 160, `900 32px ${FONTS.sans}`, T.ink);

    // Main static crystal-clear screenshot (ZERO jitter!) on left-center (x=88..1260, y=188..856)
    const im = getImg(shot.image_key || shot.image_path);
    const box = im ? drawFittedImage(ctx, T, im, SAFE.left, 188, 1172, 668) : null;

    // Right column (x=1292..1832): Live 2x Optical Magnifier Crop + 3 concise bullet cards
    const rx = 1292, rw = SAFE.right - rx;
    const fRect = shot.focus_rect || [0.55, 0.28, 0.20, 0.16];

    if (box && im) {
      const kf = easeOut(seg(localT, 0.45, 0.88));
      const cropTop = getAuditCropTop(im);
      const cleanH = im.naturalHeight - cropTop;
      const sx = im.naturalWidth * fRect[0];
      const sy = cropTop + cleanH * fRect[1];
      const sw = im.naturalWidth * fRect[2];
      const sh = cleanH * fRect[3];

      const fx = box.x + box.w * fRect[0];
      const fy = box.y + box.h * fRect[1];
      const fw = box.w * fRect[2];
      const fh = box.h * fRect[3];

      // Focus callout rectangle on source image + clean leader line to magnifier box
      if (kf > 0) {
        ctx.save();
        ctx.globalAlpha = kf;
        ctx.strokeStyle = T.signal;
        ctx.lineWidth = 3.5;
        ctx.strokeRect(fx, fy, fw, fh);

        // Straight elbow leader line from focus box to magnifier card
        ctx.beginPath();
        ctx.moveTo(fx + fw, fy + fh / 2);
        ctx.lineTo(rx - 18, fy + fh / 2);
        ctx.lineTo(rx, 290);
        ctx.stroke();

        // Magnified 1:1 cropped lens card on right top (y=188..444)
        drawCard(ctx, T, rx, 188, rw, 260, { topBar: T.signal, topBarH: 5 });
        txt(ctx, '局部细节特写 · DETAIL VIEW', rx + 20, 224, `800 16px ${FONTS.num}`, T.signal);
        // Draw aspect-preserved crisp magnified sub-region (ZERO squashing/distortion!)
        const lx = rx + 20, ly = 238, lw = rw - 40, lh = 134;
        ctx.save();
        ctx.beginPath();
        ctx.rect(lx, ly, lw, lh);
        ctx.clip();
        ctx.fillStyle = T.isLight ? '#181C24' : '#111419';
        ctx.fillRect(lx, ly, lw, lh);
        const fit = Math.min(lw / sw, lh / sh);
        const dw = sw * fit, dh = sh * fit;
        ctx.drawImage(im, sx, sy, sw, sh, lx + (lw - dw) / 2, ly + (lh - dh) / 2, dw, dh);
        ctx.restore();
        ctx.strokeStyle = T.border;
        ctx.lineWidth = 1;
        ctx.strokeRect(lx, ly, lw, lh);

        txt(ctx, shot.callout_title || '', rx + 20, 408, `900 28px ${FONTS.sans}`, T.signal);
        txt(ctx, shot.callout_sub || '', rx + 20, 434, `500 18px ${FONTS.sans}`, T.muted);
        ctx.restore();
      }
    }

    // 3 calm factual detail cards stacked below the magnifier (y=468..856)
    (shot.side_notes || []).slice(0, 3).forEach((sn, i) => {
      const ks = easeOut(seg(localT, 0.20 + i * 0.16, 0.54 + i * 0.16));
      const y = 472 + i * 132 + (1 - ks) * 12;
      ctx.save();
      ctx.globalAlpha = ks;
      drawCard(ctx, T, rx, y, rw, 116, { leftBar: T.brand });
      txt(ctx, sn.label || '', rx + 22, y + 34, `800 19px ${FONTS.sans}`, T.brand);
      const nFont = `500 21px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, sn.text || '', nFont, rw - 44, 2), rx + 22, y + 68, nFont, T.ink, 30);
      ctx.restore();
    });
  },
};
