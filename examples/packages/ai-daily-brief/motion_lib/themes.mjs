// Original Editorial News Visual Themes (100% custom brand palette & newsroom grammar)
// Default: light-first serious journalism (inspired by print broadsheet / morning briefing, NOT flashy promo trailers).

export const THEMES = {
  'editorial-morning': {
    id: 'editorial-morning',
    label: '晨报暖白 · Morning Broadsheet',
    isLight: true,
    bg: '#F6F5F0',            // Warm broadsheet paper (easy on eyes, zero glare)
    surface: '#FFFFFF',       // Crisp elevated white news card
    surfaceAlt: '#ECEAE2',    // Subtle secondary paper band
    desk: '#E9E6DC',          // Desk backdrop behind evidence screenshots
    ink: '#151B26',           // Deep editorial navy-ink (serious, high legibility)
    inkSub: '#3A4352',        // Secondary body ink
    muted: '#697382',         // Calm slate caption / metadata
    inkInv: '#FFFFFF',
    brand: '#1D4ED8',         // Authoritative Editorial Cobalt Blue
    brandSoft: '#E8EFFD',     // Pale cobalt wash for subtle tags/highlights
    signal: '#C23B2B',        // Restrained Editorial Crimson (alerts / investigations / risk)
    signalSoft: '#FCEBE8',    // Pale crimson wash
    highlight: '#FDE68A',     // Real paper highlighter tint (soft amber wash, never neon)
    highlightInk: '#151B26',
    border: '#DCD9CE',        // Crisp 1px print hairline
    borderStrong: '#151B26',  // Masthead top rule
    grid: 'rgba(21,27,38,0.036)',
    cross: 'rgba(21,27,38,0.13)',
    shadow: 'rgba(18,24,36,0.08)',
    barIdle: '#C4C9D2',
    captionBg: 'rgba(255,255,255,0.95)',
  },
  'studio-slate': {
    id: 'studio-slate',
    label: '雾蓝演播 · Cool Newsroom',
    isLight: true,
    bg: '#F1F4F8',            // Crisp cool studio light grey-blue
    surface: '#FFFFFF',
    surfaceAlt: '#E4EAF2',
    desk: '#E2E8F0',
    ink: '#0F172A',
    inkSub: '#334155',
    muted: '#64748B',
    inkInv: '#FFFFFF',
    brand: '#0F766E',         // Calm Deep Editorial Teal
    brandSoft: '#E2F3F1',
    signal: '#B91C1C',        // Newsroom Alert Red
    signalSoft: '#FEE2E2',
    highlight: '#CCFBF1',     // Soft teal highlighter tint
    highlightInk: '#0F172A',
    border: '#CBD5E1',
    borderStrong: '#0F172A',
    grid: 'rgba(15,23,42,0.04)',
    cross: 'rgba(15,23,42,0.14)',
    shadow: 'rgba(15,23,42,0.09)',
    barIdle: '#B8C4D4',
    captionBg: 'rgba(255,255,255,0.96)',
  },
  'night-desk': {
    id: 'night-desk',
    label: '晚报深炭 · Evening Desk',
    isLight: false,
    bg: '#14171D',
    surface: '#1C2029',
    surfaceAlt: '#232834',
    desk: '#111419',
    ink: '#F1F3F6',
    inkSub: '#CFD5DF',
    muted: '#8B95A5',
    inkInv: '#111419',
    brand: '#5B9BFF',
    brandSoft: '#1E2E4A',
    signal: '#EF6458',
    signalSoft: '#3A1F21',
    highlight: '#3B4B6B',
    highlightInk: '#F7FAFF',
    border: '#2D3442',
    borderStrong: '#5B9BFF',
    grid: 'rgba(255,255,255,0.035)',
    cross: 'rgba(255,255,255,0.12)',
    shadow: 'rgba(0,0,0,0.45)',
    barIdle: '#3E4656',
    captionBg: 'rgba(20,23,29,0.94)',
  },
};

export const DEFAULT_THEME_ID = 'editorial-morning';

export function getTheme(id) {
  return THEMES[id] || THEMES[DEFAULT_THEME_ID];
}
