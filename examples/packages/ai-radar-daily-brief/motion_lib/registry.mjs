// Motion Library Registry — Single Source of Truth for all independent shot modules.
// Adding a new motion module = add one file in ./shots/<id>.mjs + register here.
// Automatically appears in BOTH the interactive Motion Lab Studio AND the MP4 renderer!

import morning_opener from './shots/morning_opener.mjs';
import agenda_rail from './shots/agenda_rail.mjs';
import dossier_highlight from './shots/dossier_highlight.mjs';
import event_timeline from './shots/event_timeline.mjs';
import comment_feed from './shots/comment_feed.mjs';
import bars_ranking from './shots/bars_ranking.mjs';
import spec_cards from './shots/spec_cards.mjs';
import versus_bench from './shots/versus_bench.mjs';
import arch_flow from './shots/arch_flow.mjs';
import spotlight_zoom from './shots/spotlight_zoom.mjs';
import split_debate from './shots/split_debate.mjs';
import metric_brief from './shots/metric_brief.mjs';
import takeaway_closing from './shots/takeaway_closing.mjs';

export const SHOT_LIST = [
  morning_opener,
  agenda_rail,
  dossier_highlight,
  event_timeline,
  comment_feed,
  bars_ranking,
  spec_cards,
  versus_bench,
  arch_flow,
  spotlight_zoom,
  split_debate,
  metric_brief,
  takeaway_closing,
];

export const SHOTS_BY_ID = Object.fromEntries(SHOT_LIST.map(m => [m.id, m]));

export function getShotModule(id) {
  return SHOTS_BY_ID[id] || metric_brief;
}

export function listCategories() {
  const seen = new Set();
  const out = [];
  for (const m of SHOT_LIST) {
    if (!seen.has(m.category)) {
      seen.add(m.category);
      out.push(m.category);
    }
  }
  return out;
}
