// Unified Frame Compositor — used identically by BOTH:
//   1. Interactive 60 FPS Motion Lab Studio (studio.html)
//   2. Headless Chrome 24 FPS MP4 renderer (render_c2v.mjs)

import { W, H, drawMasthead, drawNewsCaption, drawBottomProgress } from './core.mjs';
import { getTheme } from './themes.mjs';
import { getShotModule } from './registry.mjs';
import { TRANSITIONS } from './transitions.mjs';

const TRANS_DUR = 0.24;

function drawShotFull(ctx, T, spec, shot, t, getImg) {
  const mod = getShotModule(shot.kind);
  mod.render(ctx, shot, t, { T, spec, getImg });
  if (!mod.hideMasthead && !shot.hide_masthead) {
    drawMasthead(ctx, T, spec, shot, t);
  }
  if (!mod.hideCaption && !shot.hide_caption) {
    const cap = (shot.captions || []).find(c => t >= c.a && t < c.b);
    if (cap) drawNewsCaption(ctx, T, cap, t);
  }
}

export function renderEpisodeFrame(ctx, spec, t, imgMap) {
  const T = getTheme(spec.theme);
  const shots = spec.shots || [];
  if (!shots.length) return;
  const getImg = key => (key ? imgMap.get(key) || null : null);

  let idx = shots.findIndex(s => t >= s.a && t < s.b);
  if (idx < 0) idx = shots.length - 1;
  const shot = shots[idx];
  const prev = idx > 0 ? shots[idx - 1] : null;
  const transName = shot.transition || 'cut';
  const transFn = TRANSITIONS[transName];

  if (prev && transFn && transName !== 'cut' && t < shot.a + TRANS_DUR) {
    const p = Math.max(0, Math.min(1, (t - shot.a) / TRANS_DUR));
    transFn(
      ctx,
      c => drawShotFull(c, T, spec, prev, prev.b - 0.01, getImg),
      c => drawShotFull(c, T, spec, shot, t, getImg),
      p,
      T,
    );
  } else {
    drawShotFull(ctx, T, spec, shot, t, getImg);
  }

  drawBottomProgress(ctx, T, t, spec.duration_sec || shots[shots.length - 1].b || 1);
}

export function renderSingleModuleFrame(ctx, mod, demoShot, t, themeId, imgMap) {
  const dur = Math.max(2, Number(demoShot.duration_sec || mod.durationHintSec || 8));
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
    date_label: '2026-12-08',
    duration_sec: dur,
    shots: [shot],
  };
  renderEpisodeFrame(ctx, spec, t, imgMap);
}

export function renderEpisodeCover(ctx, spec, imgMap) {
  const first = (spec.shots || [])[0];
  if (!first) return;
  const sampleT = first.a + Math.min(2.4, (first.b - first.a) * 0.65);
  renderEpisodeFrame(ctx, spec, sampleT, imgMap);
}

export { W, H };
