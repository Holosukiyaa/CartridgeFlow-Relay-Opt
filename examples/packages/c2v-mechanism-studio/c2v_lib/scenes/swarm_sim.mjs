// Scene 03 · swarm_sim: Deterministic precomputed 100-round multi-agent arena + live racing HUD bars.

import { clamp, drawGlassCard, easeOutCubic, fontSpec, lerp, mulberry32, resolveTone, roundRectPath } from '../core.mjs';

const SIM_CACHE = new Map();

function getPrecomputedSim(actId, prm) {
  const key = `${actId}:${prm.sim_seed || 2026}:${prm.agent_count || 48}:${prm.rounds || 100}`;
  if (SIM_CACHE.has(key)) return SIM_CACHE.get(key);

  const rng = mulberry32(Number(prm.sim_seed || 20261217));
  const count = clamp(Number(prm.agent_count || 48), 24, 72);
  const rounds = clamp(Number(prm.rounds || 100), 20, 200);
  const strats = Array.isArray(prm.strategies) && prm.strategies.length >= 2
    ? prm.strategies
    : [
        { id: 'tft', name: '以牙还牙', en: 'TIT-FOR-TAT', color: 'gold', ratio: 0.38, final_score: 292 },
        { id: 'all_c', name: '永远合作', en: 'ALWAYS COOP', color: 'cyan', ratio: 0.30, final_score: 168 },
        { id: 'all_d', name: '永远背叛', en: 'ALWAYS DEFECT', color: 'crimson', ratio: 0.32, final_score: 144 },
      ];

  const agents = [];
  for (let i = 0; i < count; i++) {
    const r = i / count;
    let acc = 0;
    let sIdx = strats.length - 1;
    for (let j = 0; j < strats.length; j++) {
      acc += Number(strats[j].ratio || 1 / strats.length);
      if (r <= acc) {
        sIdx = j;
        break;
      }
    }
    agents.push({
      id: i,
      sIdx,
      colorKey: strats[sIdx].color || 'gold',
      bx: 0.1 + rng() * 0.8,
      by: 0.12 + rng() * 0.76,
      ax: 0.04 + rng() * 0.07,
      ay: 0.04 + rng() * 0.07,
      fx: 0.55 + rng() * 0.9,
      fy: 0.55 + rng() * 0.9,
      phx: rng() * Math.PI * 2,
      phy: rng() * Math.PI * 2,
      rad: 8.5 + rng() * 3.5,
    });
  }

  // Deterministic interaction arc events across normalized time [0.05..0.95]
  const events = [];
  for (let e = 0; e < 72; e++) {
    const a = Math.floor(rng() * count);
    let b = Math.floor(rng() * count);
    if (b === a) b = (b + 1) % count;
    const isDefect = agents[a].colorKey === 'crimson' || agents[b].colorKey === 'crimson';
    events.push({
      tStart: 0.04 + (e / 72) * 0.88,
      dur: 0.055,
      a,
      b,
      kind: isDefect ? 'defect' : 'coop',
    });
  }

  const out = { count, rounds, strats, agents, events };
  SIM_CACHE.set(key, out);
  return out;
}

function agentPos(ag, localT, box) {
  const nx = clamp(ag.bx + Math.sin(localT * ag.fx + ag.phx) * ag.ax, 0.06, 0.94);
  const ny = clamp(ag.by + Math.cos(localT * ag.fy + ag.phy) * ag.ay, 0.08, 0.92);
  return { x: box.x + nx * box.w, y: box.y + ny * box.h };
}

export function renderSwarmSim(ctx, rect, act, localT, actDur, theme, isVert) {
  const p = clamp(localT / Math.max(0.1, actDur));
  const prm = act.params || {};
  const sim = getPrecomputedSim(act.id, prm);
  const { x, y, w, h } = rect;

  // Split arena & HUD cleanly for 16:9 or 9:16
  const gap = 24;
  const arena = isVert
    ? { x, y, w, h: h * 0.56 }
    : { x, y, w: w * 0.60, h };
  const hud = isVert
    ? { x, y: y + h * 0.56 + gap, w, h: h * 0.44 - gap }
    : { x: x + w * 0.60 + gap, y, w: w * 0.40 - gap, h };

  // 1. Arena panel + subtle internal coordinate grid
  drawGlassCard(ctx, arena.x, arena.y, arena.w, arena.h, 22, theme.panelBg, theme.panelBorder, 2);
  ctx.save();
  ctx.strokeStyle = theme.gridLine;
  ctx.lineWidth = 1;
  const cols = 6;
  const rows = 5;
  for (let i = 1; i < cols; i++) {
    const gx = arena.x + (arena.w / cols) * i;
    ctx.beginPath();
    ctx.moveTo(gx, arena.y + 54);
    ctx.lineTo(gx, arena.y + arena.h - 14);
    ctx.stroke();
  }
  for (let j = 1; j < rows; j++) {
    const gy = arena.y + 54 + ((arena.h - 68) / rows) * j;
    ctx.beginPath();
    ctx.moveTo(arena.x + 14, gy);
    ctx.lineTo(arena.x + arena.w - 14, gy);
    ctx.stroke();
  }
  ctx.restore();

  // Top round ticker inside arena
  const curRound = Math.max(1, Math.min(sim.rounds, Math.round(lerp(1, sim.rounds, easeOutCubic(p)))));
  ctx.save();
  ctx.fillStyle = theme.gold;
  ctx.font = fontSpec(800, isVert ? 24 : 21, 'mono');
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  ctx.fillText(`SIMULATION · ROUND ${String(curRound).padStart(3, '0')} / ${sim.rounds}`, arena.x + 24, arena.y + 30);

  ctx.fillStyle = theme.muted;
  ctx.font = fontSpec(600, isVert ? 20 : 18, 'mono');
  ctx.textAlign = 'right';
  ctx.fillText(`AGENTS: ${sim.count} · SEED #${prm.sim_seed || 2026}`, arena.x + arena.w - 24, arena.y + 30);
  ctx.restore();

  const innerBox = { x: arena.x + 18, y: arena.y + 56, w: arena.w - 36, h: arena.h - 72 };
  const positions = sim.agents.map((ag) => agentPos(ag, localT, innerBox));

  // Draw active interaction arcs (green for mutual coop, crimson spark for betrayal)
  ctx.save();
  for (const ev of sim.events) {
    if (p < ev.tStart || p > ev.tStart + ev.dur) continue;
    const ep = (p - ev.tStart) / ev.dur;
    const alpha = Math.sin(ep * Math.PI);
    const pa = positions[ev.a];
    const pb = positions[ev.b];
    const col = ev.kind === 'defect' ? theme.crimson : theme.emerald;
    ctx.strokeStyle = col;
    ctx.globalAlpha = alpha * 0.85;
    ctx.lineWidth = ev.kind === 'defect' ? 3 : 2.2;
    const mx = (pa.x + pb.x) / 2;
    const my = (pa.y + pb.y) / 2 - 22;
    ctx.beginPath();
    ctx.moveTo(pa.x, pa.y);
    ctx.quadraticCurveTo(mx, my, pb.x, pb.y);
    ctx.stroke();

    // Pulse dot traveling along arc
    const tx = (1 - ep) * (1 - ep) * pa.x + 2 * (1 - ep) * ep * mx + ep * ep * pb.x;
    const ty = (1 - ep) * (1 - ep) * pa.y + 2 * (1 - ep) * ep * my + ep * ep * pb.y;
    ctx.fillStyle = col;
    ctx.beginPath();
    ctx.arc(tx, ty, 4.5, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();

  // Draw glowing agent particles
  const ent = easeOutCubic(clamp(localT / 0.7));
  for (let i = 0; i < sim.agents.length; i++) {
    const ag = sim.agents[i];
    const pos = positions[i];
    const col = resolveTone(theme, ag.colorKey);
    ctx.save();
    ctx.globalAlpha = ent;
    ctx.fillStyle = col;
    ctx.shadowColor = col;
    ctx.shadowBlur = ag.colorKey === 'gold' ? 14 : 9;
    ctx.beginPath();
    ctx.arc(pos.x, pos.y, ag.rad * (isVert ? 0.95 : 1.05), 0, Math.PI * 2);
    ctx.fill();
    ctx.shadowBlur = 0;
    ctx.fillStyle = '#FFFFFF';
    ctx.globalAlpha = ent * 0.7;
    ctx.beginPath();
    ctx.arc(pos.x - 2.2, pos.y - 2.2, ag.rad * 0.28, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }

  // 2. Right / Bottom Live Racing Score HUD
  drawGlassCard(ctx, hud.x, hud.y, hud.w, hud.h, 22, theme.panelBgStrong, theme.panelBorder, 2);

  ctx.save();
  ctx.fillStyle = theme.ink;
  ctx.font = fontSpec(800, isVert ? 28 : 25);
  ctx.textAlign = 'left';
  ctx.textBaseline = 'top';
  ctx.fillText(String(prm.hud_title || '100 轮随机配对实时总分榜'), hud.x + 26, hud.y + 24);
  ctx.restore();

  const maxFinal = Math.max(100, ...sim.strats.map((s) => Number(s.final_score || 100))) * 1.12;
  const barAreaX = hud.x + 26;
  const barAreaW = hud.w - 52;
  const barTop = hud.y + (isVert ? 80 : 88);
  const barRowH = (hud.h - (isVert ? 128 : 152)) / Math.max(1, sim.strats.length);

  // Threshold vertical dashed red line
  const threshVal = Number(prm.threshold_val || 200);
  const threshX = barAreaX + clamp(threshVal / maxFinal, 0.25, 0.88) * barAreaW;
  ctx.save();
  ctx.strokeStyle = theme.crimson;
  ctx.globalAlpha = 0.72;
  ctx.lineWidth = 2;
  ctx.setLineDash([8, 6]);
  ctx.beginPath();
  ctx.moveTo(threshX, barTop - 8);
  ctx.lineTo(threshX, hud.y + hud.h - 46);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.fillStyle = theme.crimson;
  ctx.font = fontSpec(700, isVert ? 18 : 16);
  ctx.textAlign = 'center';
  ctx.fillText(String(prm.threshold_label || `及格线 ${threshVal}`), threshX, hud.y + hud.h - 32);
  ctx.restore();

  // Compute dynamic non-linear progress per strategy (crimson spikes early then stalls, gold climbs steadily!)
  sim.strats.forEach((st, idx) => {
    const ry = barTop + idx * barRowH;
    const col = resolveTone(theme, st.color);
    const fin = Number(st.final_score || 150);
    let scoreNow = fin * easeOutCubic(p);
    if (st.color === 'crimson') {
      // Early exploitative spike then flatlines as naive targets vanish
      const earlySpike = Math.sin(clamp(p / 0.45) * Math.PI) * 55;
      scoreNow = fin * easeOutCubic(clamp(p * 1.15)) + earlySpike;
    } else if (st.color === 'gold') {
      // Compounding late-stage overtake
      scoreNow = fin * Math.pow(clamp(p), 0.85);
    }
    const barW = Math.max(12, clamp(scoreNow / maxFinal, 0, 1) * barAreaW);

    ctx.save();
    // Legend dot + name
    ctx.fillStyle = col;
    ctx.beginPath();
    ctx.arc(barAreaX + 10, ry + 14, 8, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = theme.ink;
    ctx.font = fontSpec(800, isVert ? 25 : 23);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(st.name || ''), barAreaX + 28, ry + 15);

    ctx.fillStyle = col;
    ctx.font = fontSpec(900, isVert ? 32 : 30, 'display');
    ctx.textAlign = 'right';
    ctx.fillText(`${Math.round(scoreNow)} 分`, barAreaX + barAreaW, ry + 15);

    // Track background
    const trY = ry + (isVert ? 38 : 42);
    const trH = isVert ? 32 : 34;
    roundRectPath(ctx, barAreaX, trY, barAreaW, trH, 10);
    ctx.fillStyle = theme.isDark ? 'rgba(255,255,255,0.06)' : 'rgba(15,23,42,0.08)';
    ctx.fill();

    // Animated fill bar
    roundRectPath(ctx, barAreaX, trY, barW, trH, 10);
    ctx.fillStyle = col;
    ctx.shadowColor = col;
    ctx.shadowBlur = st.color === 'gold' && p > 0.6 ? 16 : 6;
    ctx.fill();
    ctx.shadowBlur = 0;

    // English subtitle inside/below bar
    ctx.fillStyle = theme.muted;
    ctx.font = fontSpec(600, isVert ? 16 : 15, 'mono');
    ctx.textAlign = 'left';
    ctx.fillText(String(st.en || ''), barAreaX + 2, trY + trH + 16);
    ctx.restore();
  });
}
