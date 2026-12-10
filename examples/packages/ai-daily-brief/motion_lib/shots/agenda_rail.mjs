import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge, drawFittedImage } from '../core.mjs';

export default {
  id: 'agenda_rail',
  name: '三栏今日议程',
  category: '开场过场',
  bestFor: '快速交代本期新闻的三大板块脉络，随口播节奏依次高亮对应栏目',
  durationHintSec: 8,
  demoData: {
    index_label: '议程 · 三大板块',
    source_tag: '本期 10 条精选一手信源',
    panels: [
      {
        title: '巨头安全与监管',
        image_path: 'cl-99df1e62e5bd/fig1_f86c7e5132.png',
        items: [
          'OpenAI × Anthropic 联合发布后量子加密预警',
          '美商务部长被曝干预英伟达调查，副手直报 FBI',
          'Claude Code /feedback 报故障消耗用户额度',
        ],
      },
      {
        title: '消费级本地算力',
        image_path: 'cl-cd6d3c1d4581/fig6_ba777d1b06.png',
        items: [
          'Unsloth 推原生桌面端，支持 Qwen4 35B-A3B',
          'Strata 单日 +2,847 星，消费级设备一键部署',
          'Magnitude 跨显存、内存与 SSD 异构推理',
          'oMLX 逼近 2.5 万星，Mac 菜单栏 SSD 缓存',
        ],
      },
      {
        title: 'Agent 工程基建',
        image_path: 'cl-a3cbaf1ef192/fig5_c2e626d0f3.png',
        items: [
          'Anthropic《Agent 记忆的苦涩教训》引热议',
          'Chrome 官方 DevTools MCP 破 6.1 万星',
          'Infisical 破 3.2 万星，集中管控 Agent 密钥',
        ],
      },
    ],
    captions: [
      { zh: '本期十条情报按 {三条主线} 依次播报', sub: '01 巨头安全与监管  ·  02 消费级本地算力  ·  03 Agent 工程基建' },
    ],
  },
  render(ctx, shot, t, { T, getImg }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;
    const span = Math.max(1, shot.b - shot.a);
    const panels = shot.panels || [];
    const gap = 28;
    const pw = Math.floor((SAFE.width - gap * 2) / 3);
    const py = 136, ph = 720;

    panels.slice(0, 3).forEach((p, i) => {
      const k = easeOut(seg(localT, i * 0.14, 0.42 + i * 0.14));
      const x = SAFE.left + i * (pw + gap);
      const y = py + (1 - k) * 20;
      const segStart = (i / 3) * span * 0.85;
      const segEnd = ((i + 1) / 3) * span * 0.95;
      const active = localT >= segStart && localT < segEnd;

      ctx.save();
      ctx.globalAlpha = k;
      drawCard(ctx, T, x, y, pw, ph, {
        topBar: active ? T.brand : T.border,
        topBarH: active ? 6 : 3,
        border: active ? T.brand : T.border,
        borderW: active ? 2.5 : 1.5,
      });

      // Clean editorial top preview band
      const im = getImg(p.image_key || p.image_path);
      if (im) {
        drawFittedImage(ctx, T, im, x + 16, y + 20, pw - 32, 206, {
          cover: true,
          shadow: false,
          filter: active ? 'none' : 'saturate(0.45) opacity(0.72)',
        });
      }

      // Section number + Title
      drawBadge(ctx, T, x + 22, y + 246, `板块 0${i + 1}`, {
        bg: active ? T.brand : T.surfaceAlt,
        fg: active ? T.inkInv : T.muted,
        size: 18,
        h: 30,
      });
      txt(ctx, p.title || '', x + 22, y + 322, `900 34px ${FONTS.sans}`, T.ink);
      ctx.fillStyle = T.border;
      ctx.fillRect(x + 22, y + 342, pw - 44, 1.5);

      // Story items
      let iy = y + 384;
      (p.items || []).slice(0, 4).forEach((item) => {
        ctx.fillStyle = active ? T.brand : T.muted;
        ctx.fillRect(x + 22, iy - 16, 6, 18);
        const f = `500 24px ${FONTS.sans}`;
        const lines = wrapText(ctx, item, f, pw - 68, 2);
        iy = drawLines(ctx, lines, x + 40, iy, f, active ? T.ink : T.inkSub, 34) + 18;
      });
      ctx.restore();
    });
  },
};
