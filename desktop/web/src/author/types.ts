export interface CatalogInputMeta {
  key: string
  label?: string
  default?: string
  choices?: string[]
  choice_labels?: Record<string, string>
  help?: string
  max_chars?: number
}

export interface CatalogCard {
  id: string
  title?: string
  description?: string
  summary?: string
  path?: string
  inputs?: CatalogInputMeta[]
  outputs?: { label: string; pointer: string }[]
  presets?: PresetItem[]
}

export interface PresetStepConfig {
  enabled?: boolean
  pause_after?: boolean
  gate?: {
    enabled?: boolean
    mode?: string
    [key: string]: unknown
  }
  [key: string]: unknown
}

export interface PresetItem {
  id: string
  name: string
  purpose?: string
  description?: string
  badge?: string
  is_default?: boolean
  inputs?: Record<string, string>
  stop_after?: string | null
  steps?: Record<string, PresetStepConfig>
  pause_steps?: string[]
  [key: string]: unknown
}

export interface CardStepRaw {
  id: string
  title?: string
  label?: string
  name?: string
  description?: string
  summary?: string
  freedom?: string
  locked?: boolean
  [key: string]: unknown
}

export interface CardJson {
  id?: string
  title?: string
  description?: string
  steps?: CardStepRaw[]
  inputs?: Record<string, Record<string, unknown>>
  outputs?: Record<string, unknown>
  [key: string]: unknown
}

export interface XrayStepMeta {
  label?: string
  title?: string
  summary?: string
  description?: string
  freedom?: string
  locked?: boolean
  bound_inputs?: string[]
  input_keys?: string[]
  code_entry?: {
    file?: string
    symbol?: string
    start_line?: number
    end_line?: number
  }
  [key: string]: unknown
}

export interface AttachedVaultRaw {
  id: string
  title?: string
  description?: string
  kind?: string
  vault_kind?: string
  type?: string
  attached_to_step?: string
  step_id?: string
  path?: string
  db_path?: string
  [key: string]: unknown
}

export interface XrayDoc {
  steps?: Record<string, XrayStepMeta>
  slots?:
    | Record<string, unknown>[]
    | {
        steps?: Record<string, XrayStepMeta>
        [key: string]: unknown
      }
  input_meta?: Record<string, Record<string, unknown>>
  attached_vaults?: AttachedVaultRaw[]
  vaults?: AttachedVaultRaw[]
  [key: string]: unknown
}

export interface TrialSummary {
  trial_id?: string
  id?: string
  epoch?: number
  card_id?: string
  step_id?: string
  status?: string
  ok?: boolean
  elapsed_ms?: number
  duration_ms?: number
  created_at?: string
  is_locked?: boolean
  error_code?: string | null
  error_message?: string | null
  stderr_tail?: string
  stderr_full?: string
  output?: unknown
  steps?: {
    step_id?: string
    output?: unknown
    status?: string
    ok?: boolean
    elapsed_ms?: number
    error_message?: string
  }[]
  images?: { label?: string; abs_path?: string; path?: string; data_url?: string }[]
  logs?: unknown[]
  [key: string]: unknown
}

export type NodeFreedom = 'slot' | 'vibe' | 'locked'

export interface SlotFieldModel {
  key: string
  label: string
  shortLabel: string
  value: string
  choices: { value: string; label: string }[]
  help: string
}

export interface InlineTrialPreview {
  trialId: string
  isError: boolean
  upstreamErrorFromStep?: string
  isLocked: boolean
  durationMs?: number
  headline: string
  thumbPath?: string
  videoPath?: string
  artifactCount: number
}

export interface StepNodeModel {
  idx: number
  no: string
  id: string
  label: string
  summary: string
  freedom: NodeFreedom
  bypassed: boolean
  boundInputKeys: string[]
  codeEntry?: { file: string; symbol?: string; start_line?: number; end_line?: number }
  lastDurationMs?: number
  lastStatus: 'idle' | 'running' | 'ok' | 'err'
  lastTrialId?: string
  inlinePreview?: InlineTrialPreview
}

export interface VaultNodeModel {
  id: string
  title: string
  badge?: string
  description: string
  kind: 'docs' | 'datastore' | 'media' | 'workbench'
  kindLabel: string
  stepIdx: number
  stackRank: number
}

export interface AuthorLogLine {
  id: number
  time: string
  stepId: string
  level: 'info' | 'ok' | 'warn' | 'err'
  message: string
}

export interface StudioPrefs {
  edgeFlow: boolean
  grid: boolean
}

export function inferVaultKind(v: AttachedVaultRaw): { kind: VaultNodeModel['kind']; label: string } {
  const raw = String(v.kind || v.vault_kind || v.type || '').toLowerCase()
  if (['datastore', 'sqlite', 'db', 'database', 'sqlite_datastore'].includes(raw)) {
    return { kind: 'datastore', label: 'SQLite 数据仓' }
  }
  if (['media', 'media_vault', 'assets', 'images'].includes(raw)) {
    return { kind: 'media', label: '媒体仓' }
  }
  if (['workbench', 'ui_workbench', 'studio'].includes(raw)) {
    return { kind: 'workbench', label: '工作台' }
  }
  const idL = String(v.id || '').toLowerCase()
  const titleL = String(v.title || '').toLowerCase()
  const pathL = String(v.path || v.db_path || '').toLowerCase()
  if (
    pathL.endsWith('.db') ||
    pathL.endsWith('.sqlite') ||
    idL.includes('datastore') ||
    idL.includes('arsenal') ||
    idL.endsWith('-db') ||
    titleL.includes('数据仓') ||
    titleL.includes('军火库') ||
    titleL.includes('sqlite')
  ) {
    return { kind: 'datastore', label: 'SQLite 数据仓' }
  }
  if (idL.includes('media') || titleL.includes('媒体') || titleL.includes('角色')) {
    return { kind: 'media', label: '媒体仓' }
  }
  return { kind: 'docs', label: '文档仓' }
}

function shortenSlotLabel(raw: string): string {
  const s = raw.split('（')[0].trim()
  return s
    .replace(/^Decision\s*\d+\s*/i, '')
    .replace(/^高流量作品/, '')
    .replace(/^选题与\s*C2V\s*/i, '')
    .replace(/^作品/, '')
    .replace(/^题材母题偏好词$/, '偏好关键词')
    .replace(/拆解槽$/, '')
    .replace(/^复刻价值最低分$/, '最低入选分')
    .replace(/^做法逆向引擎$/, '分析引擎')
    .trim() || s
}

function splitVaultTitle(raw: string): { title: string; badge?: string } {
  const parts = raw.split('·').map((x) => x.trim()).filter(Boolean)
  if (parts.length >= 2) {
    const last = parts[parts.length - 1]
    if (/^[a-z0-9_.-]+\.(db|sqlite|json|md)$/i.test(last)) {
      return { title: parts.slice(0, -1).join(' · '), badge: last }
    }
  }
  return { title: raw.trim() }
}

export function buildSlotModels(
  catalogCard: CatalogCard | undefined,
  cardJson: CardJson | null,
  xray: XrayDoc | null,
  effectiveInputs: Record<string, string>,
): Record<string, SlotFieldModel> {
  const out: Record<string, SlotFieldModel> = {}
  const inputMeta = xray?.input_meta ?? {}

  const register = (key: string, meta?: CatalogInputMeta, decl?: Record<string, unknown>) => {
    const xm = inputMeta[key] as Record<string, unknown> | undefined
    const rawLabel =
      (typeof xm?.label === 'string' && xm.label) ||
      (meta?.label && meta.label) ||
      (typeof decl?.label === 'string' && decl.label) ||
      key
    const cleanLabel = rawLabel.split('（')[0].trim() || rawLabel
    const rawChoices =
      (Array.isArray(meta?.choices) && meta.choices.length > 0 ? meta.choices : undefined) ??
      (Array.isArray(xm?.choices) ? (xm.choices as string[]) : undefined) ??
      (Array.isArray(decl?.enum) ? (decl.enum as string[]) : undefined) ??
      (Array.isArray(decl?.choices) ? (decl.choices as string[]) : [])
    const choiceLabels: Record<string, string> = {
      ...((xm?.choice_labels as Record<string, string> | undefined) ?? {}),
      ...(meta?.choice_labels ?? {}),
    }
    const choices = rawChoices.map((v) => ({
      value: String(v),
      label: choiceLabels[String(v)] || String(v),
    }))
    const help =
      (typeof xm?.help === 'string' && xm.help) ||
      (typeof xm?.description === 'string' && xm.description) ||
      meta?.help ||
      ''
    const value =
      effectiveInputs[key] ??
      meta?.default ??
      (typeof decl?.default === 'string' ? decl.default : '') ??
      ''
    out[key] = { key, label: cleanLabel, shortLabel: shortenSlotLabel(cleanLabel), value: String(value), choices, help }
  }

  for (const inp of catalogCard?.inputs ?? []) {
    if (inp.key) register(inp.key, inp, cardJson?.inputs?.[inp.key])
  }
  if (cardJson?.inputs) {
    for (const [k, decl] of Object.entries(cardJson.inputs)) {
      if (!out[k]) register(k, undefined, decl)
    }
  }
  return out
}

function collectInputRefs(val: unknown, seen: Set<string>, out: string[]) {
  if (val === null || val === undefined) return
  if (typeof val === 'string') {
    if (val.startsWith('/inputs/')) {
      const key = val.slice('/inputs/'.length).split('/')[0].trim()
      if (key && !seen.has(key)) {
        seen.add(key)
        out.push(key)
      }
    }
    return
  }
  if (Array.isArray(val)) {
    for (const item of val) collectInputRefs(item, seen, out)
    return
  }
  if (typeof val === 'object') {
    const obj = val as Record<string, unknown>
    if (typeof obj.input === 'string') {
      const key = obj.input.trim()
      if (key && !seen.has(key)) {
        seen.add(key)
        out.push(key)
      }
    }
    if (typeof obj.from === 'string' && obj.from.startsWith('/inputs/')) {
      const key = obj.from.slice('/inputs/'.length).split('/')[0].trim()
      if (key && !seen.has(key)) {
        seen.add(key)
        out.push(key)
      }
    }
    for (const v of Object.values(obj)) {
      collectInputRefs(v, seen, out)
    }
  }
}

export function buildAuthorTopology(
  cardJson: CardJson | null,
  xray: XrayDoc | null,
  preset: PresetItem | undefined,
  trialsByStep: Record<string, TrialSummary>,
  runningStepId: string | null,
): { nodes: StepNodeModel[]; vaults: VaultNodeModel[] } {
  const rawSteps = Array.isArray(cardJson?.steps) ? cardJson!.steps! : []
  const legacySlotSteps =
    xray?.slots && !Array.isArray(xray.slots) && typeof xray.slots === 'object' && xray.slots.steps && typeof xray.slots.steps === 'object'
      ? xray.slots.steps
      : undefined
  const xraySteps =
    (xray?.steps && typeof xray.steps === 'object' ? xray.steps : undefined) ?? legacySlotSteps ?? {}

  const idToIdx = new Map<string, number>()
  const nodes: StepNodeModel[] = rawSteps.map((st, idx) => {
    const id = String(st.id || `step_${idx + 1}`)
    idToIdx.set(id, idx)
    const xm = (xraySteps as Record<string, XrayStepMeta>)[id] ?? {}

    // 100% 对齐 Rust contract.rs::build_metro_topology：从 step.args 递归解析绑定插槽
    const boundKeys: string[] = []
    const seenKeys = new Set<string>()
    collectInputRefs((st as Record<string, unknown>).args, seenKeys, boundKeys)
    const explicitKeys = Array.isArray(xm.bound_inputs)
      ? xm.bound_inputs
      : Array.isArray(xm.input_keys)
        ? xm.input_keys
        : []
    for (const k of explicitKeys) {
      const key = String(k).trim()
      if (key && !seenKeys.has(key)) {
        seenKeys.add(key)
        boundKeys.push(key)
      }
    }

    const rawFreedom = String(xm.freedom || st.freedom || '').toLowerCase()
    let freedom: NodeFreedom = 'locked'
    if (rawFreedom === 'vibe' || rawFreedom === 'ai' || rawFreedom === 'open') {
      freedom = 'vibe'
    } else if (rawFreedom === 'slot' || rawFreedom === 'slots' || rawFreedom === 'tunable') {
      freedom = 'slot'
    } else if (rawFreedom === 'locked' || xm.locked === true || st.locked === true) {
      freedom = 'locked'
    } else {
      freedom = boundKeys.length > 0 ? 'slot' : 'locked'
    }

    const label = String(xm.label || xm.title || st.label || st.title || st.name || id)
    const summary =
      String(xm.summary || xm.description || st.summary || st.description || '').trim() ||
      '按步骤自动执行并将清晰结果传递给下一步。'
    const bypassed = preset?.steps?.[id]?.enabled === false
    const latest = trialsByStep[id]
    const isErr =
      latest && (latest.ok === false || latest.status === 'failed' || latest.status === 'error')
    let lastStatus: StepNodeModel['lastStatus'] = 'idle'
    if (runningStepId === id) lastStatus = 'running'
    else if (latest) lastStatus = isErr ? 'err' : 'ok'

    const codeEntry =
      xm.code_entry?.file
        ? {
            file: xm.code_entry.file,
            symbol: xm.code_entry.symbol,
            start_line: xm.code_entry.start_line,
            end_line: xm.code_entry.end_line,
          }
        : undefined

    const inlinePreview = latest ? buildInlineTrialPreview(latest) : undefined

    return {
      idx,
      no: String(idx + 1).padStart(2, '0'),
      id,
      label,
      summary,
      freedom,
      bypassed,
      boundInputKeys: boundKeys,
      codeEntry,
      lastDurationMs: latest?.elapsed_ms ?? latest?.duration_ms,
      lastStatus,
      lastTrialId: latest?.trial_id ?? latest?.id,
      inlinePreview,
    }
  })

  const rawVaults = xray?.attached_vaults ?? xray?.vaults ?? []
  const stackCounts = new Map<number, number>()
  const vaults: VaultNodeModel[] = []
  for (const v of rawVaults) {
    const sid = String(v.attached_to_step || v.step_id || '')
    const stepIdx = idToIdx.get(sid)
    if (stepIdx === undefined) continue
    const rank = stackCounts.get(stepIdx) ?? 0
    stackCounts.set(stepIdx, rank + 1)
    const { kind, label: kindLabel } = inferVaultKind(v)
    const { title: vaultTitle, badge: vaultBadge } = splitVaultTitle(String(v.title || v.id || '外挂资料仓'))
    vaults.push({
      id: String(v.id || `vault-${stepIdx}-${rank}`),
      title: vaultTitle,
      badge: vaultBadge,
      description: String(v.description || '').trim() || '点击以白话卡片查看或交由 AI 调整',
      kind,
      kindLabel,
      stepIdx,
      stackRank: rank,
    })
  }

  // 上游失败去重：若后续步骤的报错文本与前面某一步完全一致，标记为上游受阻，避免整张画布连续飘红
  const firstErrByMsg = new Map<string, string>()
  for (const node of nodes) {
    const pv = node.inlinePreview
    if (!pv || !pv.isError) continue
    const sig = pv.headline.trim()
    if (!sig) continue
    const originNo = firstErrByMsg.get(sig)
    if (originNo) {
      pv.upstreamErrorFromStep = originNo
    } else {
      firstErrByMsg.set(sig, node.no)
    }
  }

  return { nodes, vaults }
}

export function buildDraftSpec(
  cardJson: CardJson,
  catalogCard: CatalogCard | undefined,
  xray: XrayDoc | null,
  effectiveInputs: Record<string, string>,
): Record<string, unknown> {
  const viewInputs: Record<string, unknown>[] = []
  const seen = new Set<string>()
  const inputMeta = xray?.input_meta ?? {}

  for (const inp of catalogCard?.inputs ?? []) {
    const k = (inp.key || '').trim()
    if (!k || seen.has(k)) continue
    seen.add(k)
    viewInputs.push({
      key: k,
      label: inp.label || k,
      default: effectiveInputs[k] ?? inp.default ?? '',
      choices: Array.isArray(inp.choices) ? inp.choices : [],
      max_chars: Math.min(4096, Math.max(1, inp.max_chars ?? 512)),
      public: true,
    })
  }

  if (cardJson.inputs && typeof cardJson.inputs === 'object') {
    for (const [k, spec] of Object.entries(cardJson.inputs)) {
      if (seen.has(k)) continue
      seen.add(k)
      const xm = inputMeta[k] as Record<string, unknown> | undefined
      const label = (typeof xm?.label === 'string' && xm.label) || k
      const choices = Array.isArray(spec.enum)
        ? spec.enum
        : Array.isArray(spec.choices)
          ? spec.choices
          : []
      viewInputs.push({
        key: k,
        label,
        default: effectiveInputs[k] ?? (typeof spec.default === 'string' ? spec.default : ''),
        choices,
        max_chars: 512,
        public: true,
      })
    }
  }

  const viewOutputs: { label: string; pointer: string }[] = []
  for (const out of catalogCard?.outputs ?? []) {
    if (out.label?.trim() && out.pointer?.trim()) {
      viewOutputs.push({ label: out.label.trim(), pointer: out.pointer.trim() })
    }
  }
  if (viewOutputs.length === 0 && cardJson.outputs && typeof cardJson.outputs === 'object') {
    for (const k of Object.keys(cardJson.outputs)) {
      viewOutputs.push({ label: k, pointer: `/outputs/${k}` })
    }
  }

  return {
    card: cardJson,
    view_inputs: viewInputs,
    view_outputs: viewOutputs,
  }
}

export function extractPrimaryTrialOutput(trial: TrialSummary | null): unknown {
  if (!trial) return null
  if (trial.output !== undefined && trial.output !== null) return trial.output
  if (Array.isArray(trial.steps) && trial.steps.length > 0) {
    const target =
      (trial.step_id ? trial.steps.find((s) => s.step_id === trial.step_id) : undefined) ??
      trial.steps[trial.steps.length - 1]
    if (target?.output !== undefined && target.output !== null) return target.output
  }
  return null
}

export function hydrateTrialRecord(
  det: Record<string, unknown>,
  fallback?: TrialSummary,
): TrialSummary | null {
  const candidate =
    (det.trial && typeof det.trial === 'object' ? (det.trial as TrialSummary) : undefined) ??
    (typeof det.trial_id === 'string' && det.trial_id ? (det as unknown as TrialSummary) : undefined) ??
    fallback
  if (!candidate) return null
  const merged: TrialSummary = fallback && candidate !== fallback ? { ...fallback, ...candidate } : { ...candidate }
  const tid = merged.trial_id || merged.id || fallback?.trial_id || fallback?.id || ''
  return { ...merged, trial_id: tid }
}

export function extractPresetPauseSteps(preset: PresetItem | undefined): Set<string> {
  const pauses = new Set<string>()
  if (!preset) return pauses
  if (Array.isArray(preset.pause_steps)) {
    preset.pause_steps.forEach((sid) => {
      if (sid) pauses.add(String(sid))
    })
  }
  if (preset.steps && typeof preset.steps === 'object') {
    for (const [sid, cfg] of Object.entries(preset.steps)) {
      if (cfg?.pause_after === true || cfg?.gate?.enabled === true) {
        pauses.add(sid)
      }
    }
  }
  return pauses
}

export function syncPresetPauseSteps(
  preset: PresetItem,
  effectiveInputs: Record<string, string>,
  pauseSteps: Set<string>,
): PresetItem {
  const prevSteps =
    preset.steps && typeof preset.steps === 'object'
      ? (preset.steps as Record<string, PresetStepConfig>)
      : {}
  const nextSteps: Record<string, PresetStepConfig> = {}
  const allStepIds = new Set([...Object.keys(prevSteps), ...Array.from(pauseSteps)])
  for (const sid of allStepIds) {
    const existing: PresetStepConfig = prevSteps[sid] ? { ...prevSteps[sid] } : {}
    if (pauseSteps.has(sid)) {
      existing.pause_after = true
      existing.gate = { ...(existing.gate ?? {}), enabled: true, mode: 'pause' }
      nextSteps[sid] = existing
    } else {
      delete existing.pause_after
      delete existing.gate
      if (Object.keys(existing).length > 0) {
        nextSteps[sid] = existing
      }
    }
  }
  return {
    ...preset,
    inputs: { ...effectiveInputs },
    pause_steps: Array.from(pauseSteps),
    steps: nextSteps,
  }
}

export function parseValidationErrors(res: Record<string, unknown>): string[] {
  const out: string[] = []
  const pushItem = (item: unknown) => {
    if (!item) return
    if (typeof item === 'string') {
      const s = item.trim()
      if (s && !out.includes(s)) out.push(s)
      return
    }
    if (typeof item === 'object') {
      const obj = item as Record<string, unknown>
      const code = typeof obj.code === 'string' ? obj.code.trim() : ''
      const msg = typeof obj.message === 'string' ? obj.message.trim() : ''
      const text = msg ? (code ? `[${code}] ${msg}` : msg) : code || JSON.stringify(obj)
      if (text && !out.includes(text)) out.push(text)
    }
  }
  if (Array.isArray(res.errors)) {
    res.errors.forEach(pushItem)
  }
  if (res.error) {
    pushItem(res.error)
  }
  if (res.card_validation && typeof res.card_validation === 'object') {
    const cv = res.card_validation as Record<string, unknown>
    if (cv.error) pushItem(cv.error)
  }
  if (res.valid !== true && out.length === 0) {
    out.push('草稿校验未通过，请检查步骤契约与输入输出声明')
  }
  return out
}

export function formatEpochTime(epoch?: number | null, fallbackIso?: string, compact = false): string {
  if (typeof epoch === 'number' && Number.isFinite(epoch) && epoch > 0) {
    const ms = epoch < 1e12 ? epoch * 1000 : epoch
    const d = new Date(ms)
    if (!Number.isNaN(d.getTime())) {
      const pad = (n: number) => String(n).padStart(2, '0')
      const md = `${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
      const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`
      if (compact) return `${md} ${hm}`
      return `${d.getFullYear()}-${md} ${hm}:${pad(d.getSeconds())}`
    }
  }
  if (typeof fallbackIso === 'string' && fallbackIso.trim()) {
    const clean = fallbackIso.replace('T', ' ')
    return compact ? clean.slice(5, 16) : clean.slice(0, 19)
  }
  return ''
}

function extractErrorText(v: unknown): string {
  if (typeof v === 'string') return v.trim()
  if (v && typeof v === 'object') {
    const o = v as Record<string, unknown>
    if (typeof o.message === 'string' && o.message.trim()) return o.message.trim()
    if (typeof o.code === 'string' && o.code.trim()) return o.code.trim()
  }
  return ''
}

export function extractTrialError(trial: TrialSummary | null): { message: string; stderrTail?: string } | null {
  if (!trial) return null
  const isError = trial.ok === false || trial.status === 'failed' || trial.status === 'error'
  const rec = trial as Record<string, unknown>
  let rawMsg =
    extractErrorText(rec.error_message) ||
    extractErrorText(rec.error) ||
    extractErrorText(rec.message)
  if (!rawMsg && Array.isArray(trial.steps)) {
    for (const s of trial.steps) {
      const sr = s as Record<string, unknown>
      const m = extractErrorText(sr.error_message) || extractErrorText(sr.error)
      if (m) {
        rawMsg = m
        break
      }
    }
  }
  if (!isError && !rawMsg) return null
  const stderrTail =
    (typeof rec.stderr_full === 'string' && rec.stderr_full.trim() ? rec.stderr_full.trim() : undefined) ??
    (typeof rec.stderr_tail === 'string' && rec.stderr_tail.trim() ? rec.stderr_tail.trim() : undefined)
  return {
    message: rawMsg || '本次试跑执行异常，可点击交给 AI 自动诊断原因',
    stderrTail,
  }
}

function summarizeErrorForBadge(raw: string): string {
  const cleaned = raw.replace(/^Error executing tool\s+[\w-]+:\s*/i, '').trim()
  if (/Permission denied/i.test(cleaned)) {
    const file = cleaned.match(/([^\\/'"\s]+\.\w+)['"]?$/)?.[1]
    return file ? `无法写入 ${file}（权限受限）` : '目录写入权限受限，点开排查'
  }
  if (/timed?\s*out|timeout/i.test(cleaned)) {
    return '外部接口请求超时，可重试或交给 AI 排查'
  }
  if (/401|403|api[_ ]?key|unauthorized/i.test(cleaned)) {
    return '接口凭证未生效或额度不足，点开查看'
  }
  return cleaned.replace(/\s+/g, ' ').slice(0, 96)
}

const IGNORED_PREVIEW_KEYS = new Set([
  'ok',
  'op',
  'schema',
  'mode',
  'trial_id',
  'id',
  'card_id',
  'step_id',
  'tool_name',
  'role',
  'epoch',
  'status',
  'error_code',
  'preset_id',
  'preset_name',
  'stop_after',
  'output_digest',
  'stderr_log_path',
  'stderr_tail',
  'prev_trial_id',
  'locked_trial_id',
  'awaiting_human_step',
  'kind',
  'type',
  'exit_code',
])

export function buildInlineTrialPreview(trial: TrialSummary): InlineTrialPreview {
  const isError = trial.ok === false || trial.status === 'failed' || trial.status === 'error'
  const trialId = trial.trial_id || trial.id || ''
  const durationMs = trial.elapsed_ms ?? trial.duration_ms
  const primary = extractPrimaryTrialOutput(trial)
  const trialErr = extractTrialError(trial)

  let thumbPath: string | undefined
  let videoPath: string | undefined
  let artifactCount = 0
  let headline = isError && trialErr ? summarizeErrorForBadge(trialErr.message) : ''

  if (Array.isArray(trial.images) && trial.images.length > 0) {
    const first = trial.images[0]
    const p = String(first.abs_path || first.path || '').trim()
    if (p) {
      thumbPath = p
      artifactCount += trial.images.length
    }
  }

  const walk = (v: unknown, key: string, depth: number) => {
    if (depth > 4 || v === null || v === undefined) return
    if (typeof v === 'string') {
      const s = v.trim()
      if (!s) return
      const low = s.toLowerCase()
      if (/\.(png|jpg|jpeg|webp)$/.test(low) && (/^[a-z]:[\\/]/i.test(s) || s.startsWith('/'))) {
        if (!thumbPath) thumbPath = s
        artifactCount += 1
        return
      }
      if (/\.(mp4|webm|mov)$/.test(low) && (/^[a-z]:[\\/]/i.test(s) || s.startsWith('/'))) {
        if (!videoPath) videoPath = s
        artifactCount += 1
        return
      }
      if (
        !headline &&
        !IGNORED_PREVIEW_KEYS.has(key) &&
        !/^[a-z]:[\\/]/i.test(s) &&
        !s.startsWith('/') &&
        !s.startsWith('{') &&
        !s.startsWith('[') &&
        !/^[a-z0-9_.-]+\.[a-z0-9_.-]+$/i.test(s) &&
        (key === 'title' ||
          key === 'summary' ||
          key === 'message' ||
          key === 'error_message' ||
          key === 'error' ||
          key === 'reason' ||
          key === 'feedstock_summary' ||
          key === 'hook_formula' ||
          s.length >= 6)
      ) {
        headline = s.replace(/\s+/g, ' ').slice(0, 72)
      }
      return
    }
    if (Array.isArray(v)) {
      if (!headline && v.length > 0 && typeof v[0] === 'object' && v[0] !== null) {
        const firstRec = v[0] as Record<string, unknown>
        const firstTitle = String(firstRec.title ?? firstRec.name ?? '').trim()
        if (firstTitle) headline = `共 ${v.length} 项 · ${firstTitle.slice(0, 44)}`
      }
      v.slice(0, 12).forEach((item) => walk(item, key, depth + 1))
      return
    }
    if (typeof v === 'object') {
      const obj = v as Record<string, unknown>
      for (const priorityKey of ['error_message', 'error', 'message', 'title', 'summary', 'feedstock_summary', 'hook_formula', 'reason']) {
        if (obj[priorityKey] !== undefined) walk(obj[priorityKey], priorityKey, depth + 1)
      }
      for (const [k, val] of Object.entries(obj)) {
        if (!IGNORED_PREVIEW_KEYS.has(k)) {
          walk(val, k, depth + 1)
        }
      }
    }
  }

  walk(primary, '', 0)
  if (!headline) {
    if (isError) {
      headline = '上次试跑异常，点开查看原因或交给 AI 诊断'
    } else if (videoPath) {
      headline = '已产出视频成片，点击展开全屏播放'
    } else if (thumbPath) {
      headline = `已产出 ${Math.max(1, artifactCount)} 张实拍/分镜画面`
    } else {
      headline = '试跑已完成，点击查看完整白话结果'
    }
  }

  return {
    trialId,
    isError,
    isLocked: Boolean(trial.is_locked),
    durationMs,
    headline,
    thumbPath,
    videoPath,
    artifactCount,
  }
}
