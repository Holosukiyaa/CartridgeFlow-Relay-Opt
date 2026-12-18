import { SAFE, FONTS, seg, easeOut, fmtNum, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage, drawTabularNum } from '../core.mjs';

export default {
  id: 'metric_brief',
  name: '指标快讯卡',
  category: '开源规格',
  bestFor: '标准快讯播报（版本迭代、星标破纪录、安全平台动态）：左栏稳重数字+要点，右栏清晰项目图',
  durationHintSec: 9,
  demoData: {
    index_label: '09 / 10 · 官方工具',
    source_tag: 'github.com/ChromeDevTools/chrome-devtools-mcp',
    tag: '谷歌官方维护',
    tone: 'brand',
    metric_prefix: '★',
    metric_value: 61591,
    metric_unit: '',
    metric_delta: '迭代至 v1.15.0 · 今日 +432',
    headline: 'Chrome 官方 DevTools MCP 突破 6.1 万星，更新至 v1.15.0',
    bullets: [
      '由谷歌 Chrome 官方维护，让编码 Agent 直接操控并审查真实运行中的浏览器。',
      '原生对接 Claude、Cursor、Copilot 等开发助手，直读控制台、网络请求与 DOM。',
    ],
    image_path: 'cl-afb21e316e44/fig2_4141590708.png',
    image_caption: 'ChromeDevTools/chrome-devtools-mcp 官方仓库',
    captions: [
      { zh: '谷歌官方 Chrome DevTools MCP 破 {6.1 万星}，迭代至 v1.15.0', sub: '编码 Agent 直接接入真实浏览器控制台与网络面板，补齐前端自动调试闭环' },
    ],
  },
  render(ctx, shot, t, { T, getImg }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;
    const isSig = shot.tone === 'signal';
    const col = isSig ? T.signal : T.brand;
    const soft = isSig ? T.signalSoft : T.brandSoft;

    // Left clean news card (x=88..912, y=138..854)
    const kL = easeOut(seg(localT, 0, 0.34));
    ctx.save();
    ctx.globalAlpha = kL;
    drawCard(ctx, T, SAFE.left, 138, 824, 716, { topBar: col, topBarH: 5 });

    const lx = SAFE.left + 40;
    const bw = drawBadge(ctx, T, lx, 174, shot.tag || '前沿快讯', { bg: soft, fg: col, leftRule: true });
    if (shot.metric_delta) {
      txt(ctx, shot.metric_delta, lx + bw + 18, 200, `700 20px ${FONTS.num}`, T.muted);
    }

    // Calm rolling tabular counter
    const kr = easeOut(seg(localT, 0.08, 0.72));
    const valStr = (shot.metric_prefix || '') + fmtNum(Number(shot.metric_value || 0) * kr);
    const nw = drawTabularNum(ctx, valStr, lx, 326, 98, col);
    if (shot.metric_unit) {
      txt(ctx, shot.metric_unit, lx + nw + 12, 318, `800 34px ${FONTS.sans}`, T.ink);
    }

    ctx.fillStyle = T.border;
    ctx.fillRect(lx, 356, 744, 1.5);

    const hFont = `900 36px ${FONTS.sans}`;
    const hLines = wrapText(ctx, shot.headline || '', hFont, 744, 2);
    let y = drawLines(ctx, hLines, lx, 416, hFont, T.ink, 48) + 28;

    const bFont = `500 26px ${FONTS.sans}`;
    (shot.bullets || []).slice(0, 3).forEach((b, i) => {
      const kb = easeOut(seg(localT, 0.24 + i * 0.18, 0.56 + i * 0.18));
      ctx.save();
      ctx.globalAlpha = kb;
      ctx.fillStyle = col;
      ctx.fillRect(lx, y - 18, 7, 22);
      y = drawLines(ctx, wrapText(ctx, b, bFont, 716, 3), lx + 22, y, bFont, T.inkSub, 38) + 24;
      ctx.restore();
    });
    ctx.restore();

    // Right Crisp Visual Plate (x=944..1832, y=138..854)
    const kR = easeOut(seg(localT, 0.08, 0.40));
    ctx.save();
    ctx.globalAlpha = kR;
    const im = getImg(shot.image_key || shot.image_path);
    if (im) {
      drawFittedImage(ctx, T, im, 944, 138, SAFE.right - 944, 676);
    }
    if (shot.image_caption) {
      txt(ctx, shot.image_caption, 944 + (SAFE.right - 944) / 2, 846, `500 19px ${FONTS.sans}`, T.muted, 'center');
    }
    ctx.restore();
  },
};
