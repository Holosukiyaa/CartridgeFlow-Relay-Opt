// Smart Anti-Repeat Director Router
// Matches each news story's content signature to the best motion module while enforcing:
//   - No template repeats within a sliding window of 3 consecutive shots
//   - Balanced visual variety across the entire episode

const FEATURE_PREFERENCES = {
  statement: ['dossier_highlight', 'split_debate', 'metric_brief'],
  investigation: ['event_timeline', 'dossier_highlight', 'metric_brief'],
  debate: ['comment_feed', 'split_debate', 'versus_bench'],
  benchmark: ['versus_bench', 'bars_ranking', 'spec_cards'],
  architecture: ['arch_flow', 'spec_cards', 'spotlight_zoom'],
  ui_showcase: ['spotlight_zoom', 'spec_cards', 'metric_brief'],
  ranking: ['bars_ranking', 'metric_brief'],
  release: ['spec_cards', 'metric_brief', 'spotlight_zoom'],
  general: ['metric_brief', 'dossier_highlight', 'event_timeline', 'spec_cards'],
};

export function classifyStory(story) {
  const text = `${story.headline || ''} ${story.summary || ''} ${story.tag || ''}`.toLowerCase();
  if (story.rows && story.rows.length >= 3) return 'ranking';
  if (story.nodes && story.nodes.length === 3) return 'architecture';
  if (story.specs && story.specs.length >= 3) return 'release';
  if (story.focus_rect) return 'ui_showcase';
  if (story.comments && story.comments.length >= 2) return 'debate';
  if (story.steps && story.steps.length >= 2) return 'investigation';
  if (story.left && story.right) return story.left.meter_pct !== undefined ? 'benchmark' : 'debate';
  if (/声明|预警|政策|标准|report|statement|joint/.test(text)) return 'statement';
  if (/调查|fbi|监管|诉讼|介入/.test(text)) return 'investigation';
  if (/争议|吐槽|激辩|评论|token|debate/.test(text)) return 'debate';
  if (/实测|跑分|量化|tok\/s|benchmark/.test(text)) return 'benchmark';
  if (/架构|显存|内存|ssd|协同|调度/.test(text)) return 'architecture';
  return 'general';
}

export function routeEpisodeShots(stories) {
  const recent = [];
  const usage = new Map();
  return stories.map((st) => {
    if (st.kind) {
      recent.push(st.kind);
      usage.set(st.kind, (usage.get(st.kind) || 0) + 1);
      return st.kind;
    }
    const kindClass = classifyStory(st);
    const prefs = FEATURE_PREFERENCES[kindClass] || FEATURE_PREFERENCES.general;
    const window3 = recent.slice(-3);
    let chosen = prefs.find(id => !window3.includes(id) && (usage.get(id) || 0) < 2);
    if (!chosen) chosen = prefs.find(id => !window3.includes(id));
    if (!chosen) chosen = prefs[0];
    recent.push(chosen);
    usage.set(chosen, (usage.get(chosen) || 0) + 1);
    return chosen;
  });
}
