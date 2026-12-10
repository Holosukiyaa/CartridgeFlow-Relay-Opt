import { SAFE, FONTS, seg, easeOut, easeInOut, fmtNum, txt, drawPaperCanvas, drawCard, drawBadge, drawTabularNum } from '../core.mjs';

export default {
  id: 'bars_ranking',
  name: '新闻数据横向条形榜',
  category: '数据图表',
  bestFor: 'GitHub 飙升榜、融资规模或性能跑分排行：干净新闻坐标刻度 + 水平条形匀速生长 + 等宽数值',
  durationHintSec: 9,
  demoData: {
    index_label: '04-07 / 10 · 开源热榜',
    source_tag: 'GitHub Trending · 2026-12-08',
    tag: '数据速览',
    chart_title: '今日 GitHub 端侧算力与 Agent 项目单日新增 Star 排行',
    chart_sub: '统计口径：24 小时内新增星标（单位：Stars），本地推理引擎占据榜单前列',
    rows: [
      { label: 'Strata', value: 2847, note: '总计 ★55,364 · 消费级全硬件一键推理' },
      { label: 'Magnitude', value: 1026, note: '总计 ★10,981 · 跨 GPU / 内存 / SSD 协同' },
      { label: 'Infisical', value: 582, note: '总计 ★32,836 · Agent 密钥与最小权限治理' },
      { label: 'Unsloth', value: 483, note: '总计 ★81,887 · 本地桌面端 + Qwen4 适配' },
      { label: 'Chrome MCP', value: 432, note: '总计 ★61,591 · 谷歌官方浏览器调试协议' },
      { label: 'oMLX', value: 305, note: '总计 ★24,911 · Mac 菜单栏 + SSD KV 缓存' },
    ],
    captions: [
      { zh: '今日 GitHub 飙升榜被 {本地大模型推理引擎} 主导', sub: 'Strata 单日新增 2,847 星居首，Magnitude 新增 1,026 星紧随其后' },
    ],
  },
  render(ctx, shot, t, { T }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    // White chart sheet frame
    drawCard(ctx, T, SAFE.left, 134, SAFE.width, 722, { topBar: T.brand, topBarH: 4 });

    drawBadge(ctx, T, SAFE.left + 44, 166, shot.tag || '数据榜单', { bg: T.brandSoft, fg: T.brand, leftRule: true });
    txt(ctx, shot.chart_title || '数据排行', SAFE.left + 44, 248, `900 40px ${FONTS.sans}`, T.ink);
    if (shot.chart_sub) {
      txt(ctx, shot.chart_sub, SAFE.left + 44, 286, `500 21px ${FONTS.sans}`, T.muted);
    }

    const rows = (shot.rows || []).slice(0, 6);
    const maxVal = Math.max(1, ...rows.map(r => Number(r.value) || 0));
    const bx = SAFE.left + 260, maxBarW = 810, y0 = 338, rh = 80;

    // Subtle vertical gridlines & axis baseline
    ctx.strokeStyle = T.border;
    ctx.lineWidth = 1;
    [0, 0.25, 0.5, 0.75, 1.0].forEach(frac => {
      const gx = bx + maxBarW * frac;
      ctx.beginPath(); ctx.moveTo(gx, y0 - 16); ctx.lineTo(gx, y0 + rows.length * rh - 18); ctx.stroke();
      txt(ctx, fmtNum(maxVal * frac), gx, y0 + rows.length * rh + 6, `600 17px ${FONTS.num}`, T.muted, 'center');
    });

    rows.forEach((row, i) => {
      const t0 = 0.14 + (i === 0 ? 0 : 0.20 + i * 0.09);
      const k = easeInOut(seg(localT, t0, t0 + (i === 0 ? 0.58 : 0.34)));
      if (localT < t0) return;
      const y = y0 + i * rh;
      const lead = i === 0;
      const bw = Math.max(4, (Number(row.value) / maxVal) * maxBarW * k);

      txt(ctx, row.label, bx - 22, y + 32, `800 ${lead ? 28 : 24}px ${FONTS.sans}`, lead ? T.brand : T.ink, 'right');
      ctx.fillStyle = lead ? T.brand : T.barIdle;
      ctx.fillRect(bx, y + 4, bw, lead ? 42 : 34);

      if (k > 0.2) {
        const valStr = `+${fmtNum(Number(row.value) * k)}`;
        const nw = drawTabularNum(ctx, valStr, bx + bw + 16, y + (lead ? 36 : 31), lead ? 34 : 26, lead ? T.brand : T.ink);
        if (row.note) {
          txt(ctx, row.note, bx + bw + 30 + nw, y + (lead ? 33 : 29), `500 20px ${FONTS.sans}`, T.muted);
        }
      }
    });
  },
};
