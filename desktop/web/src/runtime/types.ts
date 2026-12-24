export interface CatalogInput {
  key: string
  label: string
  default: string
  choices: string[]
  max_chars: number
}

export interface CatalogOutput {
  label: string
  pointer: string
}

export interface CatalogPreset {
  id: string
  name: string
  description?: string
  badge?: string
  is_default?: boolean
  inputs?: Record<string, string>
  stop_after?: string | null
}

export interface CatalogInputMeta {
  label?: string
  choice_labels?: Record<string, string>
  help?: string
  description?: string
}

export interface CatalogCard {
  id: string
  title: string
  summary?: string
  description?: string
  inputs: CatalogInput[]
  outputs: CatalogOutput[]
  default_preset_id?: string | null
  presets?: CatalogPreset[]
  input_meta?: Record<string, CatalogInputMeta>
  release_rev?: string | null
  canary_status?: string | null
  has_pending_release?: boolean
  attached_vaults?: { id?: string; kind?: string; title?: string; db_path?: string }[]
}

export interface TriggerSpec {
  kind: 'manual' | 'interval' | 'daily_at' | string
  interval_secs?: number | null
  daily_time?: string | null
  tz_offset_mins?: number | null
  last_run_at_epoch?: number | null
  next_due_epoch?: number | null
}

export interface WatchdogSpec {
  enabled?: boolean
  empty_output_streak_threshold?: number
  duration_spike_multiplier?: number
  reflect_every_n_rounds?: number
  auto_pause_at_epoch?: number | null
  max_rounds_remaining?: number | null
  on_complete_wake_instance_id?: string | null
  auto_wake_on_fresh_count?: number | null
  daily_token_limit?: number | null
  daily_cost_limit_usd?: number | null
  budget_warn_pct?: number
  round_token_spike_limit?: number | null
  budget_pause_on_limit?: boolean
}

export interface OutputSummaryEntry {
  label: string
  value: unknown
}

export interface InstanceView {
  id: string
  name: string
  card_id: string
  status: 'active' | 'paused' | 'needs_attention' | string
  trigger: TriggerSpec
  watchdog?: WatchdogSpec
  active_inputs: Record<string, string>
  pending_inputs?: Record<string, string> | null
  has_pending_hot_update?: boolean
  missed_pending_count?: number
  total_rounds?: number
  last_round_id?: string | null
  last_round_status?: string | null
  memory_count?: number
  has_active_briefing?: boolean
  briefing_summary?: string | null
  briefing_severity?: string | null
  pending_proposal_count?: number
  last_reflection_summary?: string | null
  recent_success_rate_pct?: number | null
  recent_avg_duration_ms?: number | null
  last_outputs?: OutputSummaryEntry[] | null
  last_succeeded_round?: MemoryRound | null
  notice?: string | null
  updated_at_epoch?: number
}

export interface MemoryRound {
  round_id?: string
  status?: string
  trigger_reason?: string
  timestamp_epoch?: number
  epoch?: number
  duration_ms?: number | null
  reason?: string | null
  note?: string | null
  error_code?: string | null
  error_message?: string | null
  outputs_summary?: OutputSummaryEntry[]
  integrity?: string | null
  record_path?: string | null
  inputs_used?: Record<string, string>
  release_rev?: string | null
  usage?: {
    total_tokens?: number
    est_cost_usd?: number
  } | null
}

export interface InstanceMemory {
  schema?: string
  instance_id?: string
  rounds?: MemoryRound[]
  facts?: Record<string, unknown>
}

export interface InstanceLog {
  timestamp_epoch?: number
  epoch?: number
  kind?: string
  level?: string
  message?: string
  text?: string
}

export interface StewardMessage {
  id?: string
  role?: string
  kind?: string
  text?: string
  message?: string
  content?: string
  timestamp_epoch?: number
  executed_action?: string
}

export interface PendingProposal {
  id?: string
  proposal_id?: string
  created_at_epoch?: number
  scope?: string
  instance_id?: string
  target_instance_id?: string | null
  target_instance_name?: string | null
  risk_level?: 'low' | 'high' | string
  title?: string
  summary?: string
  description?: string
  diff_lines?: string[]
  status?: string
  action?: string | Record<string, unknown>
}

export interface BriefingQuickAction {
  label: string
  prompt: string
  style?: string
}

export interface StewardBriefing {
  briefing_id?: string
  id?: string
  summary?: string
  severity?: string
  reason?: string
  error_code?: string
  attempts_used?: number
  trigger_event?: string
  trigger?: string
  recommended_action?: string
  fallback_boundary_note?: string
  can_auto_recover?: boolean
  timestamp_epoch?: number
  generated_at_epoch?: number
  created_at_epoch?: number
  suggested_actions?: string[]
  suggested_quick_actions?: BriefingQuickAction[]
  acknowledged?: boolean
}

export interface StewardState {
  messages?: StewardMessage[]
  history?: StewardMessage[]
  pending_proposals?: PendingProposal[]
  latest_briefing?: StewardBriefing | null
}

export interface ReleaseHistoryItem {
  rev_id?: string
  digest?: string
  released_at_epoch?: number
  created_at_epoch?: number
  note?: string
  status?: string
}

export interface AvailableReleaseRev {
  rev_id: string
  digest?: string
  created_at_epoch?: number
  note?: string
}

export interface PendingReleaseRecord {
  schema?: string
  card_id?: string
  target_rev?: string
  digest?: string
  title?: string
  requested_at_epoch?: number
  note?: string
}

export interface ReleaseInfo {
  card_id?: string
  title?: string
  active_digest?: string
  current_rev?: string | null
  previous_rev?: string | null
  canary_status?: string
  canary_failures?: number
  canary_max_failures?: number
  released_at_epoch?: number
  rollback_reason?: string | null
  pending_release?: PendingReleaseRecord | null
  history?: ReleaseHistoryItem[]
  available_revs?: AvailableReleaseRev[]
}

export interface InstanceDetail {
  instance: InstanceView
  policy?: Record<string, unknown>
  memory?: InstanceMemory | MemoryRound[]
  logs?: InstanceLog[]
  steward_state?: StewardState
  latest_briefing?: StewardBriefing | null
  usage_summary?: InstanceUsageItem | null
  release?: ReleaseInfo
  rolling_vault?: { enabled?: boolean; max_slots?: number }
}

export interface UsageWindowStats {
  input_tokens?: number
  output_tokens?: number
  total_tokens?: number
  image_count?: number
  audio_chars?: number
  est_cost_usd?: number
  rounds?: number
  calls?: number
}

export interface InstanceUsageItem {
  instance_id: string
  instance_name?: string
  card_id?: string
  today_tokens?: number
  tokens_24h?: number
  tokens_7d?: number
  last_7d_tokens?: number
  today_cost_usd?: number
  cost_24h_usd?: number
  cost_7d_usd?: number
  last_7d_cost_usd?: number
  today_rounds?: number
  rounds_24h?: number
  daily_token_limit?: number | null
  daily_cost_limit_usd?: number | null
  warn_pct?: number
  round_token_spike_limit?: number | null
  budget_pause_on_limit?: boolean
  pct_used?: number
  alert_level?: 'ok' | 'warn' | 'critical' | string
}

export interface ProviderUsageItem {
  name?: string
  provider?: string
  model?: string
  today_tokens?: number
  today_cost_usd?: number
  last_7d_tokens?: number
  last_7d_cost_usd?: number
  calls_7d?: number
  tokens?: number
  cost_usd?: number
}

export interface UsageRollup {
  as_of_epoch?: number
  today?: UsageWindowStats
  last_24h?: UsageWindowStats
  last_7d?: UsageWindowStats
  fleet_pct_used?: number
  fleet_alert_level?: 'ok' | 'warn' | 'critical' | string
  today_tokens?: number
  tokens_24h?: number
  tokens_7d?: number
  today_cost_usd?: number
  cost_24h_usd?: number
  cost_7d_usd?: number
  fleet_budget?: {
    daily_token_limit?: number | null
    daily_cost_limit_usd?: number | null
    warn_pct?: number
    pause_all_on_limit?: boolean
  }
  by_instance?: InstanceUsageItem[]
  by_provider?: ProviderUsageItem[]
  by_model?: ProviderUsageItem[]
}

export interface EnvHealthKey {
  id: string
  label: string
  usage?: string
  configured: boolean
  masked?: string
  source?: string
}

export interface EnvHealthTool {
  id: string
  label: string
  ready: boolean
  detail?: string
}

export interface EnvHealthResponse {
  ok?: boolean
  all_core_ready?: boolean
  missing_count?: number
  keys?: EnvHealthKey[]
  tools?: EnvHealthTool[]
  checks?: Record<string, unknown>[]
  items?: Record<string, unknown>[]
  has_gemini_key?: boolean
  gemini_ready?: boolean
  has_deepseek_key?: boolean
  deepseek_ready?: boolean
  python_ok?: boolean
}

export interface StewardEnginePublicConfig {
  mode?: 'api_direct' | 'agent_driver' | string
  provider?: string
  protocol?: 'openai_chat' | 'anthropic' | string
  base_url?: string
  has_api_key?: boolean
  api_key_masked?: string
  has_env_llm?: boolean
  model?: string
  temperature?: number
  timeout_secs?: number
  has_search_api_key?: boolean
  search_api_key_masked?: string
  has_env_search?: boolean
  agent_driver_id?: string
  confirm_policy?: 'confirm_high_risk' | 'confirm_all' | string
}

export interface ProviderPreset {
  id: string
  name?: string
  label?: string
  sub?: string
  protocol?: string
  base_url?: string
  default_model?: string
  models?: string[]
}

export interface LiveStepProgress {
  stepId: string
  status: string
  updatedAt: number
}

export interface SupplyChainCardInfo {
  vault_id: string
  vault_title: string
  db_name: string
  main_rows: number
  unbroadcast_count: number
  fresh_24h_unbroadcast: number
  pinned_count: number
  ignored_count: number
  aired_count: number
  episodes_ready: number
  peer_card_ids: string[]
}

export interface SupplyChainStore {
  db_name: string
  vault_title: string
  card_ids: string[]
  main_rows: number
  unbroadcast_count: number
  fresh_24h_unbroadcast: number
  pinned_count: number
  ignored_count: number
  aired_count: number
  episodes_ready: number
}

export interface SupplyChainSnapshot {
  by_card: Record<string, SupplyChainCardInfo>
  shared_stores: SupplyChainStore[]
}

export interface VaultRecentItem {
  id: number
  title: string
  source?: string
  time?: string
  age_hours?: number | null
  is_fresh_24h?: boolean
  summary?: string
  editorial_flag?: 'normal' | 'pinned' | 'ignored' | string
  used_in_video?: string
  value_score?: number
  attention_tier?: string
  has_screenshot?: boolean
  status?: string
  url?: string
}

export interface DatastoreTableInfo {
  name: string
  count: number
}

export interface DatastoreProbe {
  ok?: boolean
  error?: string
  is_curatable?: boolean
  tables?: (string | DatastoreTableInfo)[]
  main_rows?: number
  total_rows?: number
  unbroadcast_count?: number
  fresh_24h_unbroadcast?: number
  pinned_count?: number
  ignored_count?: number
  aired_count?: number
  recent_items?: VaultRecentItem[]
}

export function formatCountdownShort(targetEpoch?: number | null): string {
  if (!targetEpoch || targetEpoch <= 0) return ''
  const now = Math.floor(Date.now() / 1000)
  const diff = targetEpoch - now
  if (diff <= 30) return '即将运行'
  if (diff < 3600) return `剩 ${Math.ceil(diff / 60)} 分钟`
  const h = Math.floor(diff / 3600)
  const m = Math.floor((diff % 3600) / 60)
  return m > 0 ? `剩 ${h} 小时 ${m} 分` : `剩 ${h} 小时`
}

export type RuntimePageTab = 'tasks' | 'vaults' | 'templates'
export type DashFilter = 'all' | 'active' | 'attention' | 'paused'
export type RoomTab = 'outputs' | 'settings' | 'logs'

export function isLocalFilePath(s: string): boolean {
  const t = s.trim()
  if (t.length < 4) return false
  return (/^[a-zA-Z]:[\\/]/.test(t) || (t.startsWith('/') && t.includes('.'))) && !t.includes('\n')
}

export function fileExt(path: string): string {
  const clean = path.split(/[?#]/)[0]
  const dot = clean.lastIndexOf('.')
  return dot >= 0 ? clean.slice(dot + 1).toLowerCase() : ''
}

export function formatEpochShort(epoch?: number | null): string {
  if (!epoch || epoch <= 0) return '—'
  const d = new Date(epoch * 1000)
  const mm = String(d.getMonth() + 1).padStart(2, '0')
  const dd = String(d.getDate()).padStart(2, '0')
  const hh = String(d.getHours()).padStart(2, '0')
  const mi = String(d.getMinutes()).padStart(2, '0')
  return `${mm}/${dd} ${hh}:${mi}`
}

export function formatTriggerLabel(trigger?: TriggerSpec | null): string {
  if (!trigger) return '手动运行'
  if (trigger.kind === 'interval') {
    const secs = trigger.interval_secs ?? 60
    if (secs < 60) return `每 ${secs} 秒`
    if (secs < 3600) return `每 ${Math.round(secs / 60)} 分钟`
    return `每 ${(secs / 3600).toFixed(secs % 3600 === 0 ? 0 : 1)} 小时`
  }
  if (trigger.kind === 'daily_at') {
    return `每天 ${trigger.daily_time || '08:00'}`
  }
  return '手动运行'
}

export function formatTokens(n?: number | null): string {
  const v = n ?? 0
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(2)}M`
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}k`
  return String(v)
}

export function formatUsd(n?: number | null): string {
  const v = n ?? 0
  if (v <= 0) return '$0.00'
  if (v < 0.01) return `$${v.toFixed(4)}`
  return `$${v.toFixed(2)}`
}

export function statusInfo(inst: InstanceView): {
  key: 'active' | 'attention' | 'paused'
  label: string
  dotCls: string
  pillCls: string
} {
  const needsAttn =
    inst.status === 'needs_attention' ||
    Boolean(inst.has_active_briefing) ||
    (inst.missed_pending_count ?? 0) > 0
  if (needsAttn) {
    return {
      key: 'attention',
      label: '需关注',
      dotCls: 'bg-acc-amber',
      pillCls: 'border-acc-amber/30 bg-acc-amber/10 text-acc-amber',
    }
  }
  if (inst.status === 'active') {
    return {
      key: 'active',
      label: '值守中',
      dotCls: 'bg-acc-green',
      pillCls: 'border-line bg-slot text-ink',
    }
  }
  return {
    key: 'paused',
    label: '已暂停',
    dotCls: 'bg-ink-3/60',
    pillCls: 'border-line bg-transparent text-ink-3',
  }
}

export function choiceDisplayLabel(card: CatalogCard | undefined, key: string, value: string): string {
  const meta = card?.input_meta?.[key]
  if (meta?.choice_labels && meta.choice_labels[value]) return meta.choice_labels[value]
  if (!value) return '留空默认'
  if (value === 'auto') return '自动优选'
  return value
}

export function shortenInputLabel(raw: string): string {
  return raw.split('（')[0].trim() || raw
}

export interface RoundAsset {
  label: string
  path: string
}

export interface RoundCollection {
  label: string
  items: Record<string, unknown>[]
}

export interface RoundObjectEntry {
  label: string
  value: Record<string, unknown>
}

export interface ParsedRoundOutputs {
  headline: string
  coverImage?: string
  images: RoundAsset[]
  videos: RoundAsset[]
  audios: RoundAsset[]
  docs: RoundAsset[]
  collections: RoundCollection[]
  objects: RoundObjectEntry[]
  scalars: { label: string; value: string }[]
}

export function parseOutputsList(
  entries: OutputSummaryEntry[] | null | undefined,
  fallbackHeadline?: string,
): ParsedRoundOutputs {
  const images: RoundAsset[] = []
  const videos: RoundAsset[] = []
  const audios: RoundAsset[] = []
  const docs: RoundAsset[] = []
  const collections: RoundCollection[] = []
  const objects: RoundObjectEntry[] = []
  const scalars: { label: string; value: string }[] = []
  const seenPaths = new Set<string>()
  let headline = ''

  const pushPathAsset = (label: string, pathStr: string) => {
    const clean = pathStr.trim()
    if (!clean || seenPaths.has(clean)) return
    const ext = fileExt(clean)
    if (['png', 'jpg', 'jpeg', 'webp', 'gif'].includes(ext)) {
      seenPaths.add(clean)
      images.push({ label, path: clean })
    } else if (['mp4', 'webm', 'mov'].includes(ext)) {
      seenPaths.add(clean)
      videos.push({ label, path: clean })
    } else if (['mp3', 'wav', 'm4a', 'ogg'].includes(ext)) {
      seenPaths.add(clean)
      audios.push({ label, path: clean })
    } else if (['md', 'txt', 'json', 'jsonl', 'srt', 'vtt', 'csv', 'yaml', 'yml', 'log'].includes(ext)) {
      seenPaths.add(clean)
      docs.push({ label, path: clean })
    }
  }

  const harvestNestedAssets = (node: unknown, hint: string, depth: number) => {
    if (depth > 4 || node === null || node === undefined) return
    if (typeof node === 'string') {
      if (isLocalFilePath(node.trim())) pushPathAsset(hint, node)
      return
    }
    if (Array.isArray(node)) {
      node.slice(0, 24).forEach((el, idx) => {
        const subHint =
          el && typeof el === 'object' && !Array.isArray(el)
            ? String(
                (el as Record<string, unknown>).headline ||
                  (el as Record<string, unknown>).title ||
                  `${hint} #${idx + 1}`,
              )
            : `${hint} #${idx + 1}`
        harvestNestedAssets(el, subHint, depth + 1)
      })
      return
    }
    if (typeof node === 'object') {
      for (const [k, v] of Object.entries(node as Record<string, unknown>)) {
        if (k === 'db_path') continue
        harvestNestedAssets(v, hint, depth + 1)
      }
    }
  }

  for (const item of entries ?? []) {
    const label = String(item.label || '产出').trim()
    const val = item.value
    if (val === null || val === undefined) continue

    if (typeof val === 'string') {
      const raw = val.trim()
      if (!raw) continue
      if (isLocalFilePath(raw)) {
        const ext = fileExt(raw)
        if (['db', 'sqlite', 'sqlite3'].includes(ext)) {
          scalars.push({ label, value: raw })
        } else {
          pushPathAsset(label, raw)
        }
        continue
      }
      if (!headline && (label.includes('标题') || label.includes('选题') || label.includes('摘要') || raw.length >= 6)) {
        headline = raw
      }
      scalars.push({ label, value: raw })
      continue
    }

    if (Array.isArray(val)) {
      if (val.length === 0) continue
      const objItems = val.filter(
        (x): x is Record<string, unknown> => Boolean(x) && typeof x === 'object' && !Array.isArray(x),
      )
      if (objItems.length > 0) {
        collections.push({ label, items: objItems })
        harvestNestedAssets(objItems, label, 0)
        continue
      }
      const strItems = val.filter((x): x is string => typeof x === 'string' && x.trim().length > 0)
      if (strItems.length > 0) {
        const pathItems = strItems.filter((s) => isLocalFilePath(s.trim()))
        if (pathItems.length > 0) {
          pathItems.forEach((p, idx) => pushPathAsset(`${label} #${idx + 1}`, p))
        } else {
          scalars.push({ label, value: strItems.slice(0, 8).join(' · ') })
        }
      }
      continue
    }

    if (typeof val === 'object') {
      const obj = val as Record<string, unknown>
      if (Object.keys(obj).length > 0) {
        objects.push({ label, value: obj })
        harvestNestedAssets(obj, label, 0)
      }
      continue
    }

    const raw = String(val).trim()
    if (!raw) continue
    scalars.push({ label, value: raw })
  }

  // 优先选封面图作为缩略图
  const coverItem =
    images.find((im) => im.label.includes('封面') || im.label.includes('头号')) ?? images[0]

  return {
    headline: headline || fallbackHeadline || '已完成本轮执行',
    coverImage: coverItem?.path,
    images,
    videos,
    audios,
    docs,
    collections,
    objects,
    scalars,
  }
}

export function humanizeNotice(raw?: string | null): string {
  if (!raw) return '最近一轮运行完成，可点开查看详情'
  let s = raw.trim()
  s = s.replace(/（\s*inst-[^）]+）/gi, '')
  s = s.replace(/\(\s*inst-[^)]+\)/gi, '')
  s = s.replace(/状态：\s*succeeded/gi, '已完成，请查看提醒')
  s = s.replace(/状态：\s*failed/gi, '运行异常，建议排查')
  s = s.replace(/状态：\s*unknown/gi, '状态待确认')
  s = s.replace(/\s{2,}/g, ' ').trim()
  return s || '最近一轮运行完成，可点开查看详情'
}

export function normalizeMemoryList(raw: unknown): MemoryRound[] {
  const list = Array.isArray(raw)
    ? raw
    : raw && typeof raw === 'object' && Array.isArray((raw as InstanceMemory).rounds)
      ? (raw as InstanceMemory).rounds!
      : []
  return list
    .map((x) => (x && typeof x === 'object' ? (x as MemoryRound) : null))
    .filter((x): x is MemoryRound => x !== null)
    .sort((a, b) => (b.timestamp_epoch ?? b.epoch ?? 0) - (a.timestamp_epoch ?? a.epoch ?? 0))
}

export function extractMemoryFacts(raw: unknown): Record<string, unknown> {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  const facts = (raw as InstanceMemory).facts
  if (!facts || typeof facts !== 'object' || Array.isArray(facts)) return {}
  return facts
}

export interface ParsedUsageOverview {
  todayTokens: number
  todayCostUsd: number
  todayRounds: number
  tokens24h: number
  cost24hUsd: number
  rounds24h: number
  tokens7d: number
  cost7dUsd: number
  rounds7d: number
  fleetPctUsed: number
  fleetAlertLevel: 'ok' | 'warn' | 'critical'
  byInstance: InstanceUsageItem[]
  byProvider: ProviderUsageItem[]
}

export function parseUsageRollup(usage: UsageRollup | null | undefined): ParsedUsageOverview {
  const alertRaw = usage?.fleet_alert_level
  const fleetAlertLevel: 'ok' | 'warn' | 'critical' =
    alertRaw === 'critical' ? 'critical' : alertRaw === 'warn' ? 'warn' : 'ok'
  return {
    todayTokens: usage?.today?.total_tokens ?? usage?.today_tokens ?? 0,
    todayCostUsd: usage?.today?.est_cost_usd ?? usage?.today_cost_usd ?? 0,
    todayRounds: usage?.today?.rounds ?? 0,
    tokens24h: usage?.last_24h?.total_tokens ?? usage?.tokens_24h ?? 0,
    cost24hUsd: usage?.last_24h?.est_cost_usd ?? usage?.cost_24h_usd ?? 0,
    rounds24h: usage?.last_24h?.rounds ?? 0,
    tokens7d: usage?.last_7d?.total_tokens ?? usage?.tokens_7d ?? 0,
    cost7dUsd: usage?.last_7d?.est_cost_usd ?? usage?.cost_7d_usd ?? 0,
    rounds7d: usage?.last_7d?.rounds ?? 0,
    fleetPctUsed: typeof usage?.fleet_pct_used === 'number' && Number.isFinite(usage.fleet_pct_used)
      ? usage.fleet_pct_used
      : 0,
    fleetAlertLevel,
    byInstance: Array.isArray(usage?.by_instance) ? usage!.by_instance! : [],
    byProvider: Array.isArray(usage?.by_provider) ? usage!.by_provider! : [],
  }
}

export interface ParsedEnvHealth {
  allCoreReady: boolean
  missingCount: number
  keys: EnvHealthKey[]
  tools: EnvHealthTool[]
}

export function parseEnvHealth(raw: EnvHealthResponse | Record<string, unknown> | null | undefined): ParsedEnvHealth {
  if (!raw || typeof raw !== 'object') {
    return { allCoreReady: false, missingCount: 0, keys: [], tools: [] }
  }
  const h = raw as EnvHealthResponse
  if (Array.isArray(h.keys) || Array.isArray(h.tools)) {
    const keys: EnvHealthKey[] = (Array.isArray(h.keys) ? h.keys : []).map((k) => ({
      id: String(k.id || ''),
      label: String(k.label || k.id || 'API Key'),
      usage: k.usage ? String(k.usage) : undefined,
      configured: Boolean(k.configured),
      masked: k.masked ? String(k.masked) : '',
      source: k.source ? String(k.source) : '未配置',
    }))
    const tools: EnvHealthTool[] = (Array.isArray(h.tools) ? h.tools : []).map((t) => ({
      id: String(t.id || ''),
      label: String(t.label || t.id || '工具'),
      ready: Boolean(t.ready),
      detail: t.detail ? String(t.detail) : '',
    }))
    const computedMissing =
      keys.filter((k) => !k.configured).length + tools.filter((t) => !t.ready).length
    return {
      allCoreReady:
        typeof h.all_core_ready === 'boolean'
          ? h.all_core_ready
          : keys.some((k) => k.configured) && tools.every((t) => t.id !== 'python' || t.ready),
      missingCount: typeof h.missing_count === 'number' ? h.missing_count : computedMissing,
      keys,
      tools,
    }
  }

  const probes = Array.isArray(h.checks) ? h.checks : Array.isArray(h.items) ? h.items : []
  if (probes.length > 0) {
    const tools: EnvHealthTool[] = probes.map((p, idx) => ({
      id: String(p.id ?? p.key ?? `probe-${idx}`),
      label: String(p.label ?? p.name ?? p.key ?? '检查项'),
      ready: Boolean(p.ok ?? p.ready ?? p.present),
      detail: String(p.detail ?? p.message ?? ''),
    }))
    const missing = tools.filter((t) => !t.ready).length
    return { allCoreReady: missing === 0, missingCount: missing, keys: [], tools }
  }

  const fallbackKeys: EnvHealthKey[] = [
    {
      id: 'DEEPSEEK_API_KEY',
      label: 'DeepSeek API Key',
      configured: Boolean(h.has_deepseek_key ?? h.deepseek_ready),
      source: Boolean(h.has_deepseek_key ?? h.deepseek_ready) ? '已配置' : '未配置',
    },
    {
      id: 'GEMINI_API_KEY',
      label: 'Google Gemini API Key',
      configured: Boolean(h.has_gemini_key ?? h.gemini_ready),
      source: Boolean(h.has_gemini_key ?? h.gemini_ready) ? '已配置' : '未配置',
    },
  ]
  const fallbackTools: EnvHealthTool[] = [
    {
      id: 'python',
      label: 'Python 运行环境',
      ready: Boolean(h.python_ok ?? true),
      detail: Boolean(h.python_ok ?? true) ? '已就绪' : '未检测到',
    },
  ]
  const missing =
    fallbackKeys.filter((k) => !k.configured).length + fallbackTools.filter((t) => !t.ready).length
  return {
    allCoreReady: fallbackKeys.some((k) => k.configured) && fallbackTools[0].ready,
    missingCount: missing,
    keys: fallbackKeys,
    tools: fallbackTools,
  }
}

export function isVaultCuratable(probe: DatastoreProbe | null | undefined): boolean {
  if (!probe) return false
  if (Boolean(probe.is_curatable)) return true
  const tables = Array.isArray(probe.tables) ? probe.tables : []
  return tables.some((t) =>
    typeof t === 'string'
      ? t === 'news_items'
      : Boolean(t && typeof t === 'object' && t.name === 'news_items'),
  )
}

export function filterDeclaredInputs(
  draft: Record<string, unknown>,
  card: Pick<CatalogCard, 'inputs'> | undefined,
): Record<string, string> {
  const declared = card?.inputs ?? []
  if (declared.length === 0) return {}
  const out: Record<string, string> = {}
  for (const inp of declared) {
    if (
      Object.prototype.hasOwnProperty.call(draft, inp.key) &&
      draft[inp.key] !== undefined &&
      draft[inp.key] !== null
    ) {
      out[inp.key] = String(draft[inp.key])
    }
  }
  return out
}

export function formatProposalAction(action: PendingProposal['action']): string {
  if (!action) return ''
  if (typeof action === 'string') return action
  if (typeof action === 'object') {
    try {
      return JSON.stringify(action)
    } catch {
      return String(action)
    }
  }
  return String(action)
}

export function stripDbSuffix(title: string, dbName: string): string {
  const escaped = dbName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return (
    title
      .replace(new RegExp(`\\s*[·•]\\s*${escaped}$`, 'i'), '')
      .replace(/\s*[·•]\s*[a-z0-9_.-]+\.(db|sqlite)$/i, '')
      .trim() || title
  )
}

export function isProducerCard(cid: string): boolean {
  const id = cid.toLowerCase()
  if (/(brief|studio|drama|broadcast|video)/.test(id)) return false
  return /(radar|harvest|forge|crawl|pulse)/.test(id)
}

export function splitPipelineDirection(cardIds: string[]): {
  upstream: string[]
  downstream: string[]
} {
  const producers = cardIds.filter(isProducerCard)
  const consumers = cardIds.filter((c) => !isProducerCard(c))
  if (producers.length > 0 && consumers.length > 0) {
    return { upstream: producers, downstream: consumers }
  }
  return { upstream: cardIds.slice(0, 1), downstream: cardIds.slice(1) }
}
