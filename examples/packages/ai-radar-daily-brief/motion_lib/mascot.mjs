// Authentic Hand-Drawn Chubby Orange Cat ("胖橘主播") Multi-Pose Lip-Sync Anchor
// Uses the user's original hand-drawn crayon orange cat sprites (calm, wave, angry, point, starry)
// with invisible mouth-fur patching + authentic #2B1A0E crayon-stroke lip-sync visemes,
// natural blinking, chubby belly squash-and-stretch bounce, and story-aware pose switching!

import { FONTS, clamp, lerp, seg, easeOut, txt } from './core.mjs';

export const CAT_RIG = {
  calm:      { key: '__cat_calm',      w: 382, h: 420, nx: 178.0, ny: 132.5, fur: '#F59D44', eyeY: 122, eyeLX: 113, eyeRX: 242, canBlink: true },
  wave:      { key: '__cat_wave',      w: 382, h: 420, nx: 165.0, ny: 120.5, fur: '#F59D44', eyeY: 111, eyeLX: 103, eyeRX: 228, canBlink: true },
  wave_left: { key: '__cat_wave_left', w: 382, h: 420, nx: 216.0, ny: 120.5, fur: '#F59D44', eyeY: 111, eyeLX: 154, eyeRX: 279, canBlink: true },
  angry:     { key: '__cat_angry',     w: 409, h: 420, nx: 207.0, ny: 135.5, fur: '#F59D44', canBlink: false },
};

export function sampleVoiceSignal(spec, shot, t) {
  const env = spec?.voice_env;
  const br = spec?.voice_bright;
  const fps = Number(spec?.voice_fps || 50);
  if (Array.isArray(env) && env.length > 4) {
    const pos = clamp(t * fps, 0, env.length - 1.001);
    const i0 = Math.floor(pos);
    const frac = pos - i0;
    const a0 = (env[i0] || 0) / 100;
    const a1 = (env[Math.min(env.length - 1, i0 + 1)] || 0) / 100;
    const amp = lerp(a0, a1, frac);

    let bright = 0.48;
    if (Array.isArray(br) && br.length > i0) {
      const b0 = (br[i0] || 48) / 100;
      const b1 = (br[Math.min(br.length - 1, i0 + 1)] || 48) / 100;
      bright = lerp(b0, b1, frac);
    }
    return { amp: clamp(amp, 0, 1), bright: clamp(bright, 0, 1) };
  }

  const inSpeech = shot && t >= (shot.a || 0) + 0.12 && t < (shot.b || 8) - 0.35;
  if (!inSpeech) return { amp: 0, bright: 0.45 };
  const phraseGate = Math.sin(t * 2.3) > -0.68 ? 1 : 0;
  const syll = Math.max(0, Math.sin(t * 15.5) * 0.55 + Math.sin(t * 23.1) * 0.45);
  return {
    amp: phraseGate * clamp(0.18 + syll * 0.78, 0, 0.95),
    bright: clamp(0.48 + 0.36 * Math.sin(t * 11.3), 0.12, 0.92),
  };
}

function roundRectPath(ctx, x, y, w, h, r) {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.arcTo(x + w, y, x + w, y + h, rr);
  ctx.arcTo(x + w, y + h, x, y + h, rr);
  ctx.arcTo(x, y + h, x, y, rr);
  ctx.arcTo(x, y, x + w, y, rr);
  ctx.closePath();
}

function pickCatPoseId(shot, t, amp, opts) {
  if (opts.forcePose && CAT_RIG[opts.forcePose]) return opts.forcePose;
  const kind = shot?.kind || '';
  if (kind === 'morning_opener' || kind === 'takeaway_closing') {
    return 'wave';
  }
  if (opts.isZooming) {
    return 'wave_left';
  }
  const blob = `${shot?.headline || ''} ${shot?.question || ''} ${shot?.tag || ''}`;
  const isConflict = /零日|漏洞|无回应|暂停|停供|勒令|攻破|回击|封禁|警告/.test(blob);
  const isBreakthrough = /达成|授权|6000万|八成|免费|首发|开源|突破/.test(blob);
  const localT = Math.max(0, t - (shot?.a || 0));
  const dur = Math.max(8, (shot?.b || 16) - (shot?.a || 0));

  // Switch expressively during the second half of the story (100% pure front-facing poses only!)
  if (isConflict && localT > dur * 0.56) {
    return 'angry';
  }
  if (isBreakthrough && localT > dur * 0.58) {
    return 'wave';
  }
  return 'calm';
}

// Draws authentic hand-drawn crayon-style cat mouth in 420px sprite coordinate space!
export function drawCrayonCatMouthInSpriteSpace(ctx, nx, ny, poseId, amp, bright) {
  const ink = '#2A190E'; // Exact sampled dark-espresso crayon outline from original sprite!
  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.strokeStyle = ink;

  // Short vertical philtrum stem descending from nose tip (nx, ny + 3 .. ny + 10)
  ctx.lineWidth = 4.6;
  ctx.beginPath();
  ctx.moveTo(nx, ny + 2.5);
  ctx.lineTo(nx, ny + 9.5);
  ctx.stroke();

  if (amp < 0.055) {
    // Closed / Rest mouth matching the original artist's exact strokes!
    ctx.lineWidth = 4.6;
    if (poseId === 'angry') {
      // Cute determined inverted 'ㅅ' cat mouth
      ctx.beginPath();
      ctx.moveTo(nx - 10.5, ny + 20.5);
      ctx.quadraticCurveTo(nx - 4, ny + 12.5, nx, ny + 9.5);
      ctx.quadraticCurveTo(nx + 4, ny + 12.5, nx + 10.5, ny + 20.5);
      ctx.stroke();
    } else {
      // Classic adorable ':3' / 'ω' chubby orange cat smile!
      ctx.beginPath();
      ctx.moveTo(nx - 13.5, ny + 14.5);
      ctx.quadraticCurveTo(nx - 7.0, ny + 21.5, nx, ny + 12.0);
      ctx.quadraticCurveTo(nx + 7.0, ny + 21.5, nx + 13.5, ny + 14.5);
      ctx.stroke();
    }
    ctx.restore();
    return;
  }

  // Speaking visemes in 420px sprite space (matches 09bf473f Bottom-Left '△' and 9e1abca2 Top 'o'!)
  const openK = clamp((amp - 0.05) / 0.86, 0.05, 1.0);
  const spreadK = clamp((bright - 0.18) / 0.72, 0.0, 1.0);

  const my0 = ny + 9.5;
  const halfW = lerp(7.5, 15.5, spreadK) * lerp(0.78, 1.05, openK);
  const openH = clamp(lerp(6.5, 22.5, Math.pow(openK, 0.85)) * lerp(1.08, 0.90, spreadK), 6.0, 23.0);

  const traceCatMouth = () => {
    ctx.beginPath();
    if (spreadK < 0.32 && openK < 0.58) {
      // Cute little hand-drawn 'o' oval (like 9e1abca2.jpg Top!)
      ctx.ellipse(nx, my0 + openH * 0.52, halfW * 0.78, openH * 0.50, 0, 0, Math.PI * 2);
    } else {
      // Iconic hand-drawn rounded cat-bell triangle '△ / D' mouth (like 09bf473f.jpg Bottom-Left!)
      ctx.moveTo(nx, my0 - 0.5);
      ctx.bezierCurveTo(
        nx + halfW * 0.65, my0 + openH * 0.18,
        nx + halfW * 1.06, my0 + openH * 0.78,
        nx + halfW * 0.72, my0 + openH * 0.96,
      );
      ctx.quadraticCurveTo(nx, my0 + openH * 1.08, nx - halfW * 0.72, my0 + openH * 0.96);
      ctx.bezierCurveTo(
        nx - halfW * 1.06, my0 + openH * 0.78,
        nx - halfW * 0.65, my0 + openH * 0.18,
        nx, my0 - 0.5,
      );
    }
    ctx.closePath();
  };

  // Warm hand-drawn brick-rose inner mouth + cute salmon cat tongue tip
  ctx.fillStyle = '#9E3E39';
  traceCatMouth();
  ctx.fill();

  ctx.save();
  traceCatMouth();
  ctx.clip();
  if (openH > 8.5) {
    ctx.fillStyle = '#F28B82';
    ctx.beginPath();
    ctx.ellipse(nx, my0 + openH * 0.95, halfW * 0.76, openH * 0.46, 0, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();

  ctx.lineWidth = 4.4;
  ctx.strokeStyle = ink;
  traceCatMouth();
  ctx.stroke();

  ctx.restore();
}

function drawNaturalCatBlinkInSpriteSpace(ctx, rig, t) {
  if (!rig.canBlink) return;
  const c1 = t % 3.8;
  const c2 = t % 12.4;
  const blinking = (c1 > 3.65 && c1 < 3.79) || (c2 > 11.95 && c2 < 12.09);
  if (!blinking) return;

  ctx.save();
  // Cover round dark dot eyes with warm fur patch and draw cute curved '─ ─' crayon blink lines!
  [rig.eyeLX, rig.eyeRX].forEach((ex) => {
    ctx.fillStyle = rig.fur;
    ctx.beginPath();
    ctx.arc(ex, rig.eyeY, 15, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = '#2A190E';
    ctx.lineWidth = 5.0;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(ex - 11, rig.eyeY + 1);
    ctx.quadraticCurveTo(ex, rig.eyeY + 6, ex + 11, rig.eyeY + 1);
    ctx.stroke();
  });
  ctx.restore();
}

export function drawMascotAnchor(ctx, T, spec, shot, t, getImg, opts = {}) {
  if (spec?.mascot_enabled === false) return;

  const { amp, bright } = opts.overrideVoice
    ? opts.overrideVoice
    : (opts.staticPose ? { amp: 0.0, bright: 0.5 } : sampleVoiceSignal(spec, shot, t));

  const poseId = pickCatPoseId(shot, t, amp, opts);
  const rig = CAT_RIG[poseId] || CAT_RIG.calm;
  const catImg = typeof getImg === 'function' ? getImg(rig.key) : null;

  const deskX = 1554;
  const deskY = 1012;
  const deskW = 278;
  const deskH = 44;
  const anchorFootX = deskX + deskW * 0.52; // 1698
  const anchorFootY = deskY + 7;            // Cat paws sit right on top of the warm cushion bar!

  const kEnter = opts.staticPose ? 1 : easeOut(seg(t, 0, 0.45));
  const warmAccent = '#F59E0B';

  ctx.save();
  ctx.globalAlpha = kEnter;

  // Soft warm studio glow behind 胖橘 so its dark crayon outline pops cleanly off the dark background
  const aura = ctx.createRadialGradient(anchorFootX, anchorFootY - 115, 18, anchorFootX, anchorFootY - 115, 155);
  aura.addColorStop(0, poseId === 'angry' ? 'rgba(239, 100, 88, 0.24)' : 'rgba(245, 158, 11, 0.22)');
  aura.addColorStop(0.7, 'rgba(20, 24, 34, 0.18)');
  aura.addColorStop(1, 'rgba(20, 24, 34, 0)');
  ctx.fillStyle = aura;
  ctx.beginPath();
  ctx.arc(anchorFootX, anchorFootY - 115, 155, 0, Math.PI * 2);
  ctx.fill();

  // Draw 胖橘 sprite with adorable squash-and-stretch chubby belly bounce anchored at its white paws!
  if (catImg && catImg.naturalWidth > 0) {
    const baseScale = 0.53; // ~223px tall crisp supersampled hand-drawn cat!
    const breath = opts.staticPose ? 0 : Math.sin(t * 2.6) * 0.012;
    const stretchY = baseScale * (1.0 + breath + amp * 0.038);
    const squashX = baseScale * (1.0 - breath * 0.6 - amp * 0.018);
    const swayRot = opts.staticPose
      ? 0
      : ((poseId === 'wave' || poseId === 'wave_left') ? Math.sin(t * 4.2) * 0.028 : Math.sin(t * 2.1) * 0.015 + amp * 0.018 * Math.sin(t * 7.8));

    ctx.save();
    ctx.translate(anchorFootX, anchorFootY + (1 - kEnter) * 24);
    ctx.rotate(swayRot);
    ctx.scale(squashX, stretchY);
    // Anchor bottom-center of sprite at (0, 0)
    const ox = -rig.w * 0.5;
    const oy = -rig.h;

    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.45)';
    ctx.shadowBlur = 22;
    ctx.shadowOffsetY = 8;
    ctx.drawImage(catImg, ox, oy, rig.w, rig.h);
    ctx.restore();

    if (!opts.staticPose && !opts.overrideVoice) {
      drawNaturalCatBlinkInSpriteSpace(ctx, rig, t);
    }
    drawCrayonCatMouthInSpriteSpace(ctx, ox + rig.nx, oy + rig.ny, poseId, amp, bright);
    ctx.restore();
  }

  // Cozy Studio Anchor Cushion Bar + Mini Condenser Mic + Warm Orange Live Equalizer
  ctx.save();
  ctx.shadowColor = 'rgba(0,0,0,0.48)';
  ctx.shadowBlur = 18;
  ctx.shadowOffsetY = 5;
  ctx.fillStyle = T.isLight ? '#FFFFFF' : '#181E2B';
  roundRectPath(ctx, deskX, deskY, deskW, deskH, 12);
  ctx.fill();
  ctx.restore();

  ctx.save();
  ctx.strokeStyle = T.isLight ? T.borderStrong : '#38455E';
  ctx.lineWidth = 1.6;
  roundRectPath(ctx, deskX, deskY, deskW, deskH, 12);
  ctx.stroke();

  // Warm orange-amber top trim matching 胖橘's fur & golden bell!
  ctx.fillStyle = poseId === 'angry' ? T.signal : warmAccent;
  ctx.fillRect(deskX + 12, deskY, deskW - 24, 3.2);

  // Miniature broadcast mic on left corner of desk
  const micX = deskX + 24;
  const micY = deskY - 18;
  ctx.strokeStyle = '#64748B';
  ctx.lineWidth = 2.6;
  ctx.beginPath();
  ctx.moveTo(micX - 3, deskY + 2);
  ctx.quadraticCurveTo(micX - 7, micY + 9, micX + 4, micY + 2);
  ctx.stroke();
  ctx.fillStyle = '#2B364B';
  ctx.strokeStyle = '#94A3B8';
  ctx.lineWidth = 1.4;
  roundRectPath(ctx, micX - 1, micY - 11, 11, 17, 5);
  ctx.fill();
  ctx.stroke();

  txt(
    ctx,
    '胖橘播报',
    deskX + 18,
    deskY + 29,
    `800 16.5px ${FONTS.sans}`,
    amp > 0.06 ? warmAccent : T.muted,
  );

  // 12-Bar Warm Orange & Cobalt Vocal Equalizer
  const barsN = 12;
  const eqX0 = deskX + 136;
  const eqBaseY = deskY + 34;
  for (let bi = 0; bi < barsN; bi++) {
    const phase = Math.sin(t * (11 + bi * 1.7) + bi * 0.9) * 0.5 + 0.5;
    const freqBias = bi < 5 ? (1.1 - bright * 0.4) : (0.65 + bright * 0.75);
    const bh = opts.staticPose
      ? (4 + (bi % 3) * 3)
      : clamp(3.2 + amp * 22 * freqBias * (0.45 + 0.55 * phase), 3.2, 23);
    ctx.fillStyle = bi % 2 === 0 ? warmAccent : T.brand;
    ctx.globalAlpha = amp > 0.05 || opts.staticPose ? 0.92 : 0.35;
    roundRectPath(ctx, eqX0 + bi * 10.5, eqBaseY - bh, 6.2, bh, 2.5);
    ctx.fill();
  }
  ctx.restore();

  ctx.restore();
}
