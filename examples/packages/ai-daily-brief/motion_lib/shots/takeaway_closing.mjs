import { SAFE, FONTS, seg, easeOut, txt, wrapText, drawLines, drawPaperCanvas, drawCard, drawBadge } from '../core.mjs';

export default {
  id: 'takeaway_closing',
  name: '三句话速记收尾卡',
  category: '总结收尾',
  bestFor: '新闻尾声收束：用 3 条客观精炼的行业趋势总结本期全部内容，安静体面落幕',
  durationHintSec: 7,
  demoData: {
    index_label: '结语 · 今日速记',
    source_tag: 'AI 晨报 · 2026-12-08 编辑部梳理',
    tag: '本期核心脉络',
    headline: '三句话带走今天的 AI 行业信号',
    takeaways: [
      {
        num: '01',
        label: '安全与治理前置',
        text: '从后量子密码联合预警到 Infisical 密钥最小权限，安全议题正从“事后补丁”前移为底层基础设施。',
      },
      {
        num: '02',
        label: '端侧推理全面平民化',
        text: 'Unsloth 桌面端、Strata 一键运行与 Magnitude/oMLX 的 SSD 协同，正在把大模型拉进普通个人电脑。',
      },
      {
        num: '03',
        label: 'Agent 工程回归克制',
        text: '无论是 Chrome 官方 MCP 补齐调试，还是《记忆的苦涩教训》，一线工程都在用简洁可靠替代复杂堆砌。',
      },
    ],
    signoff: '以上就是本期 AI 晨报的全部内容 · 所有数据均来自公开一手信源',
    captions: [
      { zh: '以上就是本期 AI 晨报：{安全前置、算力下沉、Agent 回归克制}', sub: '完整信源链接与文稿已归档至产物库，我们下期见' },
    ],
  },
  render(ctx, shot, t, { T }) {
    drawPaperCanvas(ctx, T);
    const localT = t - shot.a;

    const kH = easeOut(seg(localT, 0, 0.30));
    ctx.save();
    ctx.globalAlpha = kH;
    drawBadge(ctx, T, SAFE.left, 140, shot.tag || '今日速记', { bg: T.brandSoft, fg: T.brand, leftRule: true });
    txt(ctx, shot.headline || '本期核心总结', SAFE.left, 230, `900 46px ${FONTS.sans}`, T.ink);
    ctx.fillStyle = T.borderStrong;
    ctx.fillRect(SAFE.left, 256, 120, 4);
    ctx.restore();

    const items = (shot.takeaways || []).slice(0, 3);
    const gap = 28;
    const cw = Math.floor((SAFE.width - gap * 2) / 3);
    const cy = 296, ch = 468;

    items.forEach((it, i) => {
      const k = easeOut(seg(localT, 0.16 + i * 0.20, 0.54 + i * 0.20));
      const x = SAFE.left + i * (cw + gap);
      const y = cy + (1 - k) * 18;
      ctx.save();
      ctx.globalAlpha = k;
      drawCard(ctx, T, x, y, cw, ch, { topBar: i === 0 ? T.signal : T.brand, topBarH: 5 });
      txt(ctx, it.num || `0${i + 1}`, x + 32, y + 76, `800 54px ${FONTS.num}`, i === 0 ? T.signal : T.brand);
      txt(ctx, it.label || '', x + 32, y + 132, `900 32px ${FONTS.sans}`, T.ink);
      ctx.fillStyle = T.border;
      ctx.fillRect(x + 32, y + 156, cw - 64, 1.5);
      const f = `500 26px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, it.text || '', f, cw - 64, 5), x + 32, y + 206, f, T.inkSub, 40);
      ctx.restore();
    });

    const kSign = easeOut(seg(localT, 0.75, 1.05));
    if (kSign > 0 && shot.signoff) {
      ctx.save();
      ctx.globalAlpha = kSign;
      txt(ctx, shot.signoff, SAFE.left + SAFE.width / 2, 826, `600 22px ${FONTS.sans}`, T.muted, 'center');
      ctx.restore();
    }
  },
};
