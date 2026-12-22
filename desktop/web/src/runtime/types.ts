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

export interface CatalogCard {
  id: string
  title: string
  description?: string
  inputs: CatalogInput[]
  outputs: CatalogOutput[]
  presets?: { id: string; name: string; is_default?: boolean; inputs?: Record<string, string> }[]
  input_meta?: Record<string, { label?: string; choice_labels?: Record<string, string>; help?: string }>
}

export interface TriggerSpec {
  kind: 'manual' | 'interval' | 'daily_at' | string
  interval_secs?: number | null
  daily_time?: string | null
  tz_offset_mins?: number | null
  last_run_at_epoch?: number | null
  next_due_epoch?: number | null
  auto_pause_at_epoch?: number | null
  max_rounds_remaining?: number | null
}

export interface WatchdogSpec {
  enabled?: boolean
  empty_output_streak_threshold?: number
  duration_spike_multiplier?: number
  reflect_every_n_rounds?: number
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
  timestamp_epoch?: number
  epoch?: number
  duration_ms?: number | null
  reason?: string | null
  note?: string | null
  error_message?: string | null
  outputs_summary?: OutputSummaryEntry[]
  integrity?: string | null
  record_path?: string | null
  inputs_used?: Record<string, string>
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
  role?: string
  text?: string
  message?: string
  content?: string
  timestamp_epoch?: number
  executed_action?: string
}

export interface PendingProposal {
  id?: string
  proposal_id?: string
  scope?: string
  instance_id?: string
  title?: string
  summary?: string
  description?: string
  status?: string
  action?: string
}

export interface StewardBriefing {
  summary?: string
  severity?: string
  reason?: string
  timestamp_epoch?: number
  suggested_actions?: string[]
  acknowledged?: boolean
}

export interface StewardState {
  messages?: StewardMessage[]
  history?: StewardMessage[]
  pending_proposals?: PendingProposal[]
  latest_briefing?: StewardBriefing | null
}

export interface ReleaseInfo {
  card_id?: string
  current_rev?: string | null
  previous_rev?: string | null
  canary_status?: string
  canary_failures?: number
  rollback_reason?: string | null
  pending_release?: Record<string, unknown> | null
  history?: { rev_id?: string; created_at_epoch?: number; note?: string; status?: string }[]
}

export interface InstanceDetail {
  instance: InstanceView
  policy?: Record<string, unknown>
  memory?: MemoryRound[]
  logs?: InstanceLog[]
  steward_state?: StewardState
  latest_briefing?: StewardBriefing | null
  usage_summary?: InstanceUsageItem | null
  release?: ReleaseInfo
  rolling_vault?: { enabled?: boolean; max_slots?: number }
}

export interface InstanceUsageItem {
  instance_id: string
  instance_name?: string
  today_tokens?: number
  tokens_24h?: number
  tokens_7d?: number
  today_cost_usd?: number
  cost_24h_usd?: number
  cost_7d_usd?: number
  today_rounds?: number
  rounds_24h?: number
}

export interface UsageRollup {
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
  by_model?: { provider?: string; model?: string; tokens?: number; cost_usd?: number }[]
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

export interface DatastoreProbe {
  ok?: boolean
  error?: string
  tables?: string[]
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

export interface ParsedRoundOutputs {
  headline: string
  coverImage?: string
  images: RoundAsset[]
  videos: RoundAsset[]
  audios: RoundAsset[]
  docs: RoundAsset[]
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
  const scalars: { label: string; value: string }[] = []
  let headline = ''

  for (const item of entries ?? []) {
    const label = String(item.label || '产出').trim()
    const raw =
      typeof item.value === 'string'
        ? item.value.trim()
        : item.value === null || item.value === undefined
          ? ''
          : String(item.value)
    if (!raw) continue

    if (isLocalFilePath(raw)) {
      const ext = fileExt(raw)
      if (['png', 'jpg', 'jpeg', 'webp', 'gif'].includes(ext)) {
        images.push({ label, path: raw })
      } else if (['mp4', 'webm', 'mov'].includes(ext)) {
        videos.push({ label, path: raw })
      } else if (['mp3', 'wav', 'm4a', 'ogg'].includes(ext)) {
        audios.push({ label, path: raw })
      } else {
        docs.push({ label, path: raw })
      }
      continue
    }

    if (!headline && (label.includes('标题') || label.includes('选题') || raw.length >= 6)) {
      headline = raw
    }
    scalars.push({ label, value: raw })
  }

  // 优先选封面图作为缩略图
  const coverItem = images.find((im) => im.label.includes('封面')) ?? images[0]

  return {
    headline: headline || fallbackHeadline || '已完成本轮执行',
    coverImage: coverItem?.path,
    images,
    videos,
    audios,
    docs,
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
  if (!Array.isArray(raw)) return []
  return raw
    .map((x) => (x && typeof x === 'object' ? (x as MemoryRound) : null))
    .filter((x): x is MemoryRound => x !== null)
    .sort((a, b) => (b.timestamp_epoch ?? b.epoch ?? 0) - (a.timestamp_epoch ?? a.epoch ?? 0))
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
