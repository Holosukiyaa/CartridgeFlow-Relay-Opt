// Unified Frame Compositor — used identically by BOTH:
//   1. Interactive 60 FPS Motion Lab Studio (studio.html)
//   2. Headless Chrome 24 FPS MP4 renderer (render_c2v.mjs)

import {
  W, H, SAFE, FONTS, clamp, lerp, seg, easeOut, easeInOut,
  txt, wrapText, drawLines, drawCard, drawBadge, getAuditCropTop,
  drawMasthead, drawNewsCaption, drawBottomProgress,
} from './core.mjs';
import { getTheme } from './themes.mjs';
import { getShotModule } from './registry.mjs';
import { TRANSITIONS } from './transitions.mjs';
import { drawMascotAnchor } from './mascot.mjs';

const TRANS_DUR = 0.36;
const WRAPPER_KINDS = new Set(['morning_opener', 'agenda_rail', 'takeaway_closing']);

function getZoomProgress(shot, t) {
  if (!shot || WRAPPER_KINDS.has(shot.kind)) return 0;
  const dur = (shot.b || 0) - (shot.a || 0);
  if (dur < 7.0) return 0;
  const win = Array.isArray(shot.evidence_zoom_window) && shot.evidence_zoom_window.length === 2
    ? shot.evidence_zoom_window
    : [2.8, Math.min(dur - 1.5, 7.8)];
  const localT = t - shot.a;
  const [z0, z1] = win;
  if (localT < z0 || localT >= z1) return 0;
  const ramp = 0.45;
  const kIn = easeInOut(seg(localT, z0, z0 + ramp));
  const kOut = 1 - easeInOut(seg(localT, z1 - ramp, z1));
  return Math.min(kIn, kOut);
}

// Clean, Natural Aspect-Preserved Material Zoom (zero HUD clutter, zero cropping, zero scanlines!)
function drawCleanMaterialZoom(ctx, T, spec, shot, t, getImg) {
  const kz = getZoomProgress(shot, t);
  if (kz <= 0.005) return;

  const win = Array.isArray(shot.evidence_zoom_window) && shot.evidence_zoom_window.length === 2
    ? shot.evidence_zoom_window
    : [2.8, 7.8];
  const holdP = clamp((t - shot.a - win[0]) / Math.max(0.5, win[1] - win[0]), 0, 1);
  // Gentle 1.00 -> 1.025 subtle breathing while enlarged
  const gentleBreath = 1.0 + 0.024 * Math.sin(holdP * Math.PI);

  const hasMascot = spec?.mascot_enabled !== false;
  // Center cleanly in the stage above subtitles and to the left of the mascot booth
  const stageLeft = SAFE.left;
  const stageRight = hasMascot ? 1532 : SAFE.right;
  const stageTop = 108;
  const stageBottom = 876;
  const maxW = stageRight - stageLeft;
  const maxH = stageBottom - stageTop;
  const centerX = stageLeft + maxW / 2;
  const centerY = stageTop + maxH / 2;

  // Soft dark backdrop dim so the enlarged material stands out cleanly
  ctx.save();
  ctx.fillStyle = T.isLight
    ? `rgba(15, 20, 30, ${0.62 * kz})`
    : `rgba(7, 9, 14, ${0.78 * kz})`;
  ctx.fillRect(0, 98, W, H - 98);

  const im = getImg(shot.image_key || shot.image_path);
  const scaleAnim = lerp(0.68, 1.0, kz) * gentleBreath;

  if (im && im.naturalWidth > 0) {
    // Crop off top internal pipeline audit strip on evidence_origin_*.png so viewers see pure clean webpages
    const cropTop = getAuditCropTop(im);
    const srcW = im.naturalWidth;
    const srcH = im.naturalHeight - cropTop;
    const fit = Math.min(maxW / srcW, maxH / srcH);
    const dw = srcW * fit * scaleAnim;
    const dh = srcH * fit * scaleAnim;
    const dx = centerX - dw / 2;
    const dy = centerY - dh / 2;

    ctx.globalAlpha = clamp(kz * 1.12, 0, 1);
    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.62)';
    ctx.shadowBlur = 42 * kz;
    ctx.shadowOffsetY = 14 * kz;
    ctx.fillStyle = T.isLight ? '#FFFFFF' : '#181D27';
    ctx.fillRect(dx, dy, dw, dh);
    ctx.restore();

    ctx.drawImage(im, 0, cropTop, srcW, srcH, dx, dy, dw, dh);

    ctx.strokeStyle = T.isLight ? 'rgba(255,255,255,0.85)' : 'rgba(148, 163, 184, 0.42)';
    ctx.lineWidth = 2;
    ctx.strokeRect(dx, dy, dw, dh);
  } else {
    // Clean enlarged document card for text-only disclosures (no webpage screenshot)
    const cardW = Math.min(maxW - 40, 1320) * scaleAnim;
    const cardH = Math.min(maxH - 36, 680) * scaleAnim;
    const dx = centerX - cardW / 2;
    const dy = centerY - cardH / 2;

    ctx.globalAlpha = clamp(kz * 1.12, 0, 1);
    ctx.save();
    ctx.translate(centerX, centerY);
    ctx.scale(scaleAnim, scaleAnim);
    const bw0 = Math.min(maxW - 40, 1320);
    const bh0 = Math.min(maxH - 36, 680);
    const bx0 = -bw0 / 2;
    const by0 = -bh0 / 2;

    drawCard(ctx, T, bx0, by0, bw0, bh0, {
      fill: T.isLight ? '#FFFFFF' : '#1A202C',
      topBar: T.brand,
      topBarH: 5,
      shadowBlur: 40,
    });

    const padX = bx0 + 52;
    const innerW = bw0 - 104;
    txt(
      ctx,
      `SOURCE  ·  ${(shot.source_tag || 'REPORT').toUpperCase()}`,
      padX,
      by0 + 54,
      `800 18px ${FONTS.num}`,
      T.brand,
    );
    ctx.fillStyle = T.border;
    ctx.fillRect(padX, by0 + 72, innerW, 1.5);

    const rawTitle = shot.zoom_raw_title || shot.doc_title || shot.headline || '';
    const tFont = `900 35px ${FONTS.sans}`;
    let curY = drawLines(ctx, wrapText(ctx, rawTitle, tFont, innerW, 2), padX, by0 + 122, tFont, T.ink, 46) + 18;

    drawBadge(ctx, T, padX, curY, `原文摘录  ·  ${shot.zoom_speaker || '公开披露'}`, {
      bg: T.brandSoft,
      fg: T.brand,
      size: 19,
      h: 34,
      padX: 16,
    });
    curY += 62;

    const qEn = shot.zoom_quote_en || (shot.doc_paragraphs && shot.doc_paragraphs[0]) || '';
    const enFont = `600 27px ${FONTS.sans}`;
    curY = drawLines(ctx, wrapText(ctx, `“${qEn}”`, enFont, innerW, 4), padX, curY, enFont, T.ink, 42) + 20;

    const qZh = shot.zoom_quote_zh || '';
    if (qZh) {
      ctx.fillStyle = T.isLight ? '#EEF2FF' : '#232B3B';
      ctx.fillRect(padX, curY - 12, innerW, 120);
      ctx.fillStyle = T.brand;
      ctx.fillRect(padX, curY - 12, 5, 120);
      const zhFont = `600 25px ${FONTS.sans}`;
      drawLines(ctx, wrapText(ctx, `“${qZh}”`, zhFont, innerW - 44, 2), padX + 22, curY + 30, zhFont, T.inkSub, 38);
    }
    ctx.restore();
    void dx;
    void dy;
  }

  ctx.restore();
}

function drawStageBackdrop(ctx, T, spec, shot, t, getImg) {
  const mod = getShotModule(shot.kind);
  mod.render(ctx, shot, t, { T, spec, getImg });
  drawCleanMaterialZoom(ctx, T, spec, shot, t, getImg);
}

export function renderEpisodeFrame(ctx, spec, t, imgMap) {
  if (typeof globalThis !== 'undefined') {
    globalThis.__CF_FRAME_T = t;
  }
  const T = getTheme(spec.theme);
  const shots = spec.shots || [];
  if (!shots.length) return;
  const getImg = key => (key ? imgMap.get(key) || null : null);

  let idx = shots.findIndex(s => t >= s.a && t < s.b);
  if (idx < 0) idx = shots.length - 1;
  const shot = shots[idx];
  const prev = idx > 0 ? shots[idx - 1] : null;
  const transName = shot.transition || 'fade';
  const transFn = TRANSITIONS[transName];

  // 1. Background News Wall Layer
  if (prev && transFn && transName !== 'cut' && t < shot.a + TRANS_DUR) {
    const p = Math.max(0, Math.min(1, (t - shot.a) / TRANS_DUR));
    transFn(
      ctx,
      c => drawStageBackdrop(c, T, spec, prev, prev.b - 0.01, getImg),
      c => drawStageBackdrop(c, T, spec, shot, t, getImg),
      p,
      T,
    );
  } else {
    drawStageBackdrop(ctx, T, spec, shot, t, getImg);
  }

  // 2. Foreground Studio Broadcast Layer: Top Real-Time Chapter Ruler + Speech-Bubble Subtitles + 胖橘猫 Anchor
  const mod = getShotModule(shot.kind);
  if (!spec.hide_subtitles && !shot.hide_masthead) {
    drawMasthead(ctx, T, spec, shot, t);
  }

  const hasMascot = spec?.mascot_enabled !== false;
  const zoomingNow = getZoomProgress(shot, t) > 0.35;

  if (!mod.hideCaption && !shot.hide_caption && !spec.hide_subtitles) {
    const cap = (shot.captions || []).find(c => t >= c.a && t < c.b);
    if (cap) drawNewsCaption(ctx, T, cap, t, { hasMascot });
  }

  if (hasMascot) {
    drawMascotAnchor(ctx, T, spec, shot, t, getImg, {
      isZooming: zoomingNow,
      staticPose: Boolean(spec.static_cover_pose),
    });
  }

  if (spec.hide_subtitles) {
    drawBottomProgress(ctx, T, t, spec.duration_sec || shots[shots.length - 1].b || 1);
  }
}

export function renderSingleModuleFrame(ctx, mod, demoShot, t, themeId, imgMap) {
  const dur = Math.max(2, Number(demoShot.duration_sec || mod.durationHintSec || 9));
  const shot = {
    ...demoShot,
    kind: mod.id,
    a: 0,
    b: dur,
    captions: (demoShot.captions || []).map((c, i, arr) => ({
      ...c,
      a: (i / arr.length) * dur,
      b: ((i + 1) / arr.length) * dur,
    })),
  };
  const spec = {
    theme: themeId,
    brand_name: 'AI 晨报',
    brand_en: 'MORNING TECH BRIEF',
    date_label: '2026-12-16',
    duration_sec: dur,
    mascot_enabled: true,
    shots: [shot],
  };
  renderEpisodeFrame(ctx, spec, t, imgMap);
}

export function renderEpisodeCover(ctx, spec, imgMap) {
  const first = (spec.shots || [])[0];
  if (!first) return;
  const sampleT = first.a + Math.min(2.4, (first.b - first.a) * 0.65);
  renderEpisodeFrame(
    ctx,
    { ...spec, hide_subtitles: true, mascot_enabled: false },
    sampleT,
    imgMap,
  );
}

export { W, H };
