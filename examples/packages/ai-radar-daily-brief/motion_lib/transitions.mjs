// Editorial News Transitions Library (subtle, journalistic, zero gimmicks)
import { W, H, easeInOut, easeOut, clamp } from './core.mjs';

export const TRANSITIONS = {
  cut(ctx, prevDraw, nextDraw, p) {
    nextDraw(ctx);
  },
  wipe_left(ctx, prevDraw, nextDraw, p, T) {
    const k = easeInOut(p);
    const x = Math.round(W * (1 - k));
    prevDraw(ctx);
    ctx.save();
    ctx.beginPath();
    ctx.rect(x, 0, W - x, H);
    ctx.clip();
    nextDraw(ctx);
    ctx.restore();
    // Clean 3px editorial rule along wipe edge
    ctx.fillStyle = T.brand;
    ctx.fillRect(x - 2, 0, 4, H);
  },
  fade(ctx, prevDraw, nextDraw, p) {
    const k = easeOut(p);
    prevDraw(ctx);
    ctx.save();
    ctx.globalAlpha = clamp(k);
    const sc = 0.978 + 0.022 * k;
    ctx.translate(W * (1 - sc) * 0.5, H * (1 - sc) * 0.5);
    ctx.scale(sc, sc);
    nextDraw(ctx);
    ctx.restore();
  },
  slide_up(ctx, prevDraw, nextDraw, p, T) {
    const k = easeInOut(p);
    const y = Math.round(H * (1 - k));
    prevDraw(ctx);
    ctx.save();
    ctx.beginPath();
    ctx.rect(0, y, W, H - y);
    ctx.clip();
    ctx.translate(0, Math.round((1 - k) * 40));
    nextDraw(ctx);
    ctx.restore();
    ctx.fillStyle = T.borderStrong;
    ctx.fillRect(0, y, W, 2);
  },
};

export const TRANSITION_NAMES = Object.keys(TRANSITIONS);
