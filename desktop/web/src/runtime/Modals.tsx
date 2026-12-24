import { useEffect, useState } from 'react'
import {
  AlertCircle,
  Check,
  ExternalLink,
  LoaderCircle,
  PlugZap,
  RefreshCw,
  RotateCcw,
  Save,
  Trash2,
  X,
} from 'lucide-react'
import { toMediaUrl } from '../bridge/mediaUrl'
import { desktopRequest, openExternalPath } from '../bridge/relayClient'
import { Modal, PrimaryButton, cx } from '../design/Primitives'
import {
  choiceDisplayLabel,
  filterDeclaredInputs,
  formatTokens,
  formatUsd,
  parseEnvHealth,
  parseUsageRollup,
  shortenInputLabel,
  type CatalogCard,
  type EnvHealthResponse,
  type InstanceView,
  type ProviderPreset,
  type ReleaseInfo,
  type StewardEnginePublicConfig,
  type UsageRollup,
} from './types'

/* ============================================================================
 * 1. 新建任务弹窗
 * ============================================================================ */
export function CreateInstanceModal({
  open,
  onClose,
  cards,
  instances = [],
  defaultCardId,
  onCreated,
  onToast,
}: {
  open: boolean
  onClose: () => void
  cards: CatalogCard[]
  instances?: InstanceView[]
  defaultCardId?: string
  onCreated: (instanceId: string) => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [cardId, setCardId] = useState('')
  const [name, setName] = useState('')
  const [triggerKind, setTriggerKind] = useState<'manual' | 'interval' | 'daily_at'>('manual')
  const [intervalMins, setIntervalMins] = useState('60')
  const [dailyTime, setDailyTime] = useState('08:00')
  const [runForHours, setRunForHours] = useState('')
  const [maxRounds, setMaxRounds] = useState('')
  const [handoffTargetId, setHandoffTargetId] = useState('')
  const [freshWakeCount, setFreshWakeCount] = useState('')
  const [inputs, setInputs] = useState<Record<string, string>>({})
  const [submitting, setSubmitting] = useState(false)

  const activeCard = cards.find((c) => c.id === cardId) ?? cards[0]

  useEffect(() => {
    if (!open) return
    const nextCard = cards.find((c) => c.id === defaultCardId) ?? cards[0]
    if (!nextCard) return
    setCardId(nextCard.id)
    setName(`${nextCard.title} · 任务`)
    const defs: Record<string, string> = {}
    for (const i of nextCard.inputs) defs[i.key] = i.default ?? ''
    setInputs(defs)
    setTriggerKind('manual')
    setRunForHours('')
    setMaxRounds('')
    setHandoffTargetId('')
    setFreshWakeCount('')
  }, [open, defaultCardId, cards])

  const handleSelectCard = (cid: string) => {
    const next = cards.find((c) => c.id === cid)
    if (!next) return
    setCardId(cid)
    setName(`${next.title} · 任务`)
    const defs: Record<string, string> = {}
    for (const i of next.inputs) defs[i.key] = i.default ?? ''
    setInputs(defs)
  }

  const submit = async () => {
    if (!activeCard || !name.trim() || submitting) return
    setSubmitting(true)
    try {
      const hrs = Number(runForHours)
      const mr = Math.floor(Number(maxRounds) || 0)
      const fc = Math.floor(Number(freshWakeCount) || 0)
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'instance_create',
        card_id: activeCard.id,
        name: name.trim(),
        trigger_kind: triggerKind,
        interval_secs: triggerKind === 'interval' ? Math.max(1, Number(intervalMins) || 60) * 60 : null,
        daily_time: triggerKind === 'daily_at' ? dailyTime : null,
        tz_offset_mins: -new Date().getTimezoneOffset(),
        inputs: filterDeclaredInputs(inputs, activeCard),
        missed_ask_threshold: 3,
        run_for_secs: runForHours.trim() && Number.isFinite(hrs) && hrs > 0 ? Math.round(hrs * 3600) : null,
        max_rounds: mr > 0 ? mr : null,
        on_complete_wake_instance_id: handoffTargetId || null,
        auto_wake_on_fresh_count: fc > 0 ? fc : null,
      })
      const instObj = res.instance as { id?: string } | undefined
      const newId = String(instObj?.id ?? res.instance_id ?? '')
      onToast(`已创建任务「${name.trim()}」`, 'ok')
      onClose()
      if (newId) onCreated(newId)
    } catch (err) {
      onToast(err instanceof Error ? err.message : '创建任务失败', 'warn')
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="新建运行任务"
      subtitle="选一个卡带模板、起个容易认的名字，即可开始手动或定时自动生产"
      width={680}
      footer={
        <>
          <PrimaryButton variant="outline" onClick={onClose}>
            取消
          </PrimaryButton>
          <PrimaryButton variant="run" disabled={!activeCard || !name.trim() || submitting} onClick={() => void submit()}>
            {submitting ? <LoaderCircle size={13} className="animate-spin" /> : null}
            {submitting ? '创建中…' : '创建任务'}
          </PrimaryButton>
        </>
      }
    >
      <div className="space-y-4 p-5">
        {cards.length === 0 && (
          <div className="rounded-lg border border-line bg-slot px-3.5 py-2.5 text-[12.5px] leading-[1.55] text-ink-2">
            当前工作区还没有可用卡带模板。请先在「作者设计台」导出并部署卡带，或使用 <span className="font-mono">--config</span> 切换到已有工作区。
          </div>
        )}
        <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
          <div className="space-y-1.5">
            <label className="block text-[12px] font-medium text-ink-2">选择卡带模板</label>
            <select
              value={activeCard?.id ?? ''}
              onChange={(e) => handleSelectCard(e.target.value)}
              className="h-9 w-full rounded-lg border border-line bg-slot px-3 text-[13px] text-ink focus:border-strong focus:outline-none"
            >
              {cards.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.title}
                </option>
              ))}
            </select>
          </div>
          <div className="space-y-1.5">
            <label className="block text-[12px] font-medium text-ink-2">任务名称</label>
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="比如：每日早晨自动出片"
              className="h-9 w-full rounded-lg border border-line bg-slot px-3 text-[13px] text-ink focus:border-strong focus:outline-none"
            />
          </div>
        </div>

        <div className="space-y-2">
          <label className="block text-[12px] font-medium text-ink-2">运行方式</label>
          <div className="flex flex-wrap gap-2">
            {([
              ['manual', '仅手动运行'],
              ['interval', '每隔一段时间跑'],
              ['daily_at', '每天定时跑'],
            ] as const).map(([k, lbl]) => (
              <button
                key={k}
                type="button"
                onClick={() => setTriggerKind(k)}
                className={cx(
                  'h-8 rounded-lg border px-3 text-[12.5px] font-medium transition-colors',
                  triggerKind === k ? 'border-cta bg-cta text-cta-fg' : 'border-line bg-slot text-ink-2 hover:border-line-hover',
                )}
              >
                {lbl}
              </button>
            ))}
          </div>
          {triggerKind === 'interval' && (
            <div className="flex items-center gap-2 pt-1 text-[12.5px] text-ink-2">
              <span>每隔</span>
              <input
                type="number"
                min={1}
                value={intervalMins}
                onChange={(e) => setIntervalMins(e.target.value)}
                className="h-8 w-20 rounded-lg border border-line bg-slot px-2 text-center font-mono text-ink"
              />
              <span>分钟</span>
            </div>
          )}
          {triggerKind === 'daily_at' && (
            <div className="flex items-center gap-2 pt-1 text-[12.5px] text-ink-2">
              <span>每天</span>
              <input
                type="time"
                value={dailyTime}
                onChange={(e) => setDailyTime(e.target.value)}
                className="h-8 rounded-lg border border-line bg-slot px-2 font-mono text-ink"
              />
            </div>
          )}
        </div>

        <div className="space-y-3 border-t border-line-soft pt-4">
          <div className="text-[12px] font-medium text-ink-2">24h 限额与联动（可选）</div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1">
              <label className="block text-[11.5px] text-ink-3">限时自动停机（小时）</label>
              <input
                type="number"
                min={0}
                step="0.5"
                value={runForHours}
                onChange={(e) => setRunForHours(e.target.value)}
                placeholder="留空不限，如 8"
                className="h-8 w-full rounded-lg border border-line bg-slot px-2.5 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
              />
            </div>
            <div className="space-y-1">
              <label className="block text-[11.5px] text-ink-3">定量轮数上限</label>
              <input
                type="number"
                min={0}
                value={maxRounds}
                onChange={(e) => setMaxRounds(e.target.value)}
                placeholder="留空不限，如 10"
                className="h-8 w-full rounded-lg border border-line bg-slot px-2.5 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
              />
            </div>
            <div className="space-y-1">
              <label className="block text-[11.5px] text-ink-3">收官 / 达标后唤醒下游任务</label>
              <select
                value={handoffTargetId}
                onChange={(e) => setHandoffTargetId(e.target.value)}
                className="h-8 w-full rounded-lg border border-line bg-slot px-2.5 text-[12.5px] text-ink focus:border-strong focus:outline-none"
              >
                <option value="">不联动</option>
                {instances.map((inst) => (
                  <option key={inst.id} value={inst.id}>
                    {inst.name}（{inst.card_id}）
                  </option>
                ))}
              </select>
            </div>
            <div className="space-y-1">
              <label className="block text-[11.5px] text-ink-3">24h 新料达标自动唤醒（条）</label>
              <input
                type="number"
                min={0}
                value={freshWakeCount}
                onChange={(e) => setFreshWakeCount(e.target.value)}
                placeholder="留空关闭"
                className="h-8 w-full rounded-lg border border-line bg-slot px-2.5 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
              />
            </div>
          </div>
        </div>

        {activeCard && activeCard.inputs.length > 0 && (
          <div className="space-y-3 border-t border-line-soft pt-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-[12px] font-medium text-ink-2">任务参数（可保持默认，稍后随时修改）</div>
              {activeCard.presets && activeCard.presets.length > 0 && (
                <div className="flex flex-wrap items-center gap-1.5">
                  {activeCard.presets.map((preset) => (
                    <button
                      key={preset.id}
                      type="button"
                      onClick={() => {
                        if (!preset.inputs) return
                        setInputs((prev) => filterDeclaredInputs({ ...prev, ...preset.inputs }, activeCard))
                      }}
                      title={preset.description || preset.name}
                      className="inline-flex h-6 items-center gap-1 rounded border border-line bg-slot px-2 text-[11px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                    >
                      <span>{preset.name}</span>
                      {(preset.is_default || activeCard.default_preset_id === preset.id) && (
                        <span className="text-[10px] text-ink-3">默认</span>
                      )}
                    </button>
                  ))}
                </div>
              )}
            </div>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              {activeCard.inputs.map((inp) => (
                <div key={inp.key} className="space-y-1">
                  <label className="block text-[11.5px] text-ink-3">{shortenInputLabel(inp.label)}</label>
                  {inp.choices.length > 0 ? (
                    <select
                      value={inputs[inp.key] ?? inp.default ?? ''}
                      onChange={(e) => setInputs((p) => ({ ...p, [inp.key]: e.target.value }))}
                      className="h-8 w-full rounded-lg border border-line bg-slot px-2.5 text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    >
                      {inp.choices.map((ch) => (
                        <option key={ch} value={ch}>
                          {choiceDisplayLabel(activeCard, inp.key, ch)}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <input
                      value={inputs[inp.key] ?? inp.default ?? ''}
                      onChange={(e) => setInputs((p) => ({ ...p, [inp.key]: e.target.value }))}
                      className="h-8 w-full rounded-lg border border-line bg-slot px-2.5 text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </Modal>
  )
}

/* ============================================================================
 * 2. 环境与密钥配置弹窗
 * ============================================================================ */
export function EnvHealthModal({
  open,
  onClose,
  onToast,
}: {
  open: boolean
  onClose: () => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [health, setHealth] = useState<EnvHealthResponse | null>(null)
  const [geminiKey, setGeminiKey] = useState('')
  const [deepseekKey, setDeepseekKey] = useState('')
  const [saving, setSaving] = useState(false)
  const [clearingKeyId, setClearingKeyId] = useState<string | null>(null)

  useEffect(() => {
    if (!open) return
    void desktopRequest<EnvHealthResponse>({ op: 'runtime_env_health' })
      .then((res) => setHealth(res))
      .catch(() => setHealth(null))
  }, [open])

  const saveKeys = async () => {
    const keys: Record<string, string> = {}
    if (geminiKey.trim()) keys.GEMINI_API_KEY = geminiKey.trim()
    if (deepseekKey.trim()) keys.DEEPSEEK_API_KEY = deepseekKey.trim()
    if (Object.keys(keys).length === 0) {
      onToast('请先填写需要更新的密钥', 'info')
      return
    }
    setSaving(true)
    try {
      const updated = await desktopRequest<EnvHealthResponse>({ op: 'runtime_env_save_keys', keys })
      setGeminiKey('')
      setDeepseekKey('')
      setHealth(updated)
      onToast('密钥已安全保存至本机环境变量', 'ok')
    } catch (err) {
      onToast(err instanceof Error ? err.message : '保存密钥失败', 'warn')
    } finally {
      setSaving(false)
    }
  }

  const clearKey = async (keyId: string, label: string) => {
    if (clearingKeyId) return
    setClearingKeyId(keyId)
    try {
      const updated = await desktopRequest<EnvHealthResponse>({
        op: 'runtime_env_save_keys',
        keys: { [`clear_${keyId}`]: true },
      })
      setHealth(updated)
      onToast(`已清除 ${label}`, 'ok')
    } catch (err) {
      onToast(err instanceof Error ? err.message : '清除密钥失败', 'warn')
    } finally {
      setClearingKeyId(null)
    }
  }

  const parsed = parseEnvHealth(health)

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="环境与模型密钥"
      subtitle="密钥仅保存在你本机目录，不会写入仓库或上传给第三方"
      width={600}
      footer={
        <>
          <PrimaryButton variant="outline" onClick={onClose}>
            关闭
          </PrimaryButton>
          <PrimaryButton variant="mono" disabled={saving} onClick={() => void saveKeys()}>
            {saving ? <LoaderCircle size={13} className="animate-spin" /> : <Save size={13} />}
            保存密钥
          </PrimaryButton>
        </>
      }
    >
      <div className="space-y-5 p-5">
        {health && (
          <div
            className={cx(
              'flex items-center justify-between gap-2 rounded-lg border px-3.5 py-2.5 text-[12.5px]',
              parsed.allCoreReady
                ? 'border-acc-green/30 bg-acc-green/8 text-ink'
                : 'border-acc-amber/35 bg-acc-amber/8 text-ink',
            )}
          >
            <span className="flex items-center gap-2 font-medium">
              {parsed.allCoreReady ? (
                <Check size={14} className="text-acc-green" />
              ) : (
                <AlertCircle size={14} className="text-acc-amber" />
              )}
              {parsed.allCoreReady ? '核心运行环境已就绪' : '尚有核心环境或密钥未就绪'}
            </span>
            <span className="text-[12px] text-ink-2 tabular-nums">
              {parsed.missingCount === 0 ? '全部检测通过' : `待补充 ${parsed.missingCount} 项`}
            </span>
          </div>
        )}

        {parsed.keys.length > 0 && (
          <div className="space-y-2">
            <div className="text-[12px] font-medium text-ink-2">模型密钥状态</div>
            <div className="space-y-2">
              {parsed.keys.map((k) => (
                <div
                  key={k.id}
                  className="flex items-center justify-between gap-3 rounded-lg border border-line-soft bg-slot px-3.5 py-2.5"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-[12.5px] font-medium text-ink">{k.label}</span>
                      {k.configured && k.masked && (
                        <span className="rounded bg-surface px-1.5 py-0.5 font-mono text-[11px] text-ink-3">
                          {k.masked}
                        </span>
                      )}
                    </div>
                    {k.usage && <div className="mt-0.5 text-[11.5px] text-ink-3">{k.usage}</div>}
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <span
                      className={cx(
                        'inline-flex items-center gap-1 text-[12px] font-medium',
                        k.configured ? 'text-acc-green' : 'text-acc-amber',
                      )}
                    >
                      {k.configured ? <Check size={13} /> : null}
                      {k.configured ? k.source || '已配置' : '未配置'}
                    </span>
                    {k.configured && (k.id === 'DEEPSEEK_API_KEY' || k.id === 'GEMINI_API_KEY') && (
                      <button
                        type="button"
                        disabled={clearingKeyId === k.id}
                        onClick={() => void clearKey(k.id, k.label)}
                        className="inline-flex h-6 items-center gap-1 rounded border border-line bg-surface px-2 text-[11px] text-ink-3 transition-colors hover:border-line-hover hover:text-acc-red disabled:opacity-45"
                      >
                        {clearingKeyId === k.id ? (
                          <LoaderCircle size={10.5} className="animate-spin" />
                        ) : (
                          <Trash2 size={10.5} />
                        )}
                        清除
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {parsed.tools.length > 0 && (
          <div className="space-y-2">
            <div className="text-[12px] font-medium text-ink-2">本机运行工具探测</div>
            <div className="space-y-1.5">
              {parsed.tools.map((row) => (
                <div
                  key={row.id}
                  className="flex items-center justify-between gap-3 rounded-lg border border-line-soft bg-slot px-3.5 py-2 text-[12.5px]"
                >
                  <span className="text-ink">{row.label}</span>
                  <span
                    className={cx(
                      'inline-flex items-center gap-1 text-[12px]',
                      row.ready ? 'text-acc-green' : 'text-acc-amber',
                    )}
                  >
                    {row.ready ? <Check size={13} /> : null}
                    <span className="max-w-[260px] truncate">{row.detail || (row.ready ? '已就绪' : '未检测到')}</span>
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}

        <div className="space-y-3 border-t border-line-soft pt-4">
          <div className="text-[12px] font-medium text-ink-2">更新密钥（留空表示不修改原值）</div>
          <div className="space-y-1.5">
            <label className="block text-[11.5px] text-ink-3">DeepSeek API Key</label>
            <input
              type="password"
              value={deepseekKey}
              onChange={(e) => setDeepseekKey(e.target.value)}
              placeholder="输入新的 DEEPSEEK_API_KEY"
              className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
            />
          </div>
          <div className="space-y-1.5">
            <label className="block text-[11.5px] text-ink-3">Gemini API Key</label>
            <input
              type="password"
              value={geminiKey}
              onChange={(e) => setGeminiKey(e.target.value)}
              placeholder="输入新的 GEMINI_API_KEY"
              className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
            />
          </div>
        </div>
      </div>
    </Modal>
  )
}

/* ============================================================================
 * 3. 用量预算、版本槽与管家引擎弹窗
 * ============================================================================ */
export function OpsModal({
  open,
  onClose,
  usage,
  releases,
  onRefresh,
  onToast,
}: {
  open: boolean
  onClose: () => void
  usage: UsageRollup | null
  releases: ReleaseInfo[]
  onRefresh: () => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [tab, setTab] = useState<'usage' | 'releases' | 'steward'>('usage')
  const [dailyTokens, setDailyTokens] = useState('')
  const [dailyUsd, setDailyUsd] = useState('')
  const [warnPct, setWarnPct] = useState('80')
  const [pauseOnLimit, setPauseOnLimit] = useState(true)
  const [saving, setSaving] = useState(false)
  const [reloading, setReloading] = useState(false)
  const [rollbackSelection, setRollbackSelection] = useState<Record<string, string>>({})
  const [rollingBackCard, setRollingBackCard] = useState<string | null>(null)

  // 管家引擎配置状态
  const [engineLoading, setEngineLoading] = useState(false)
  const [engineMeta, setEngineMeta] = useState<StewardEnginePublicConfig | null>(null)
  const [presets, setPresets] = useState<ProviderPreset[]>([])
  const [provider, setProvider] = useState('deepseek')
  const [protocol, setProtocol] = useState('openai_chat')
  const [baseUrl, setBaseUrl] = useState('https://api.deepseek.com/v1')
  const [model, setModel] = useState('deepseek-chat')
  const [apiKeyInput, setApiKeyInput] = useState('')
  const [confirmPolicy, setConfirmPolicy] = useState<'confirm_high_risk' | 'confirm_all'>('confirm_high_risk')
  const [savingEngine, setSavingEngine] = useState(false)
  const [testingEngine, setTestingEngine] = useState(false)
  const [testResult, setTestResult] = useState<{ ok: boolean; message: string } | null>(null)

  const usageView = parseUsageRollup(usage)

  useEffect(() => {
    if (!open) return
    const fb = usage?.fleet_budget
    setDailyTokens(fb?.daily_token_limit ? String(fb.daily_token_limit) : '')
    setDailyUsd(fb?.daily_cost_limit_usd ? String(fb.daily_cost_limit_usd) : '')
    setWarnPct(String(fb?.warn_pct ?? 80))
    setPauseOnLimit(fb?.pause_all_on_limit ?? true)
  }, [open, usage])

  const loadStewardEngine = async () => {
    setEngineLoading(true)
    setTestResult(null)
    try {
      const res = await desktopRequest<Record<string, unknown>>({ op: 'steward_engine_get' })
      const cfg = (res.config as StewardEnginePublicConfig | undefined) ?? {}
      setEngineMeta(cfg)
      setPresets(Array.isArray(res.provider_presets) ? (res.provider_presets as ProviderPreset[]) : [])
      setProvider(cfg.provider || 'deepseek')
      setProtocol(cfg.protocol || 'openai_chat')
      setBaseUrl(cfg.base_url || 'https://api.deepseek.com/v1')
      setModel(cfg.model || 'deepseek-chat')
      setConfirmPolicy(cfg.confirm_policy === 'confirm_all' ? 'confirm_all' : 'confirm_high_risk')
      setApiKeyInput('')
    } catch (err) {
      onToast(err instanceof Error ? err.message : '读取管家引擎配置失败', 'warn')
    } finally {
      setEngineLoading(false)
    }
  }

  useEffect(() => {
    if (open && tab === 'steward') {
      void loadStewardEngine()
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, tab])

  const saveBudget = async () => {
    setSaving(true)
    try {
      await desktopRequest({
        op: 'budget_update',
        scope: 'fleet',
        daily_token_limit: Number(dailyTokens) || 0,
        daily_cost_limit_usd: Number(dailyUsd) || 0,
        warn_pct: Math.min(95, Math.max(10, Number(warnPct) || 80)),
        pause_on_limit: pauseOnLimit,
      })
      onToast('全局预算护栏已保存', 'ok')
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '保存预算失败', 'warn')
    } finally {
      setSaving(false)
    }
  }

  const triggerReload = async () => {
    setReloading(true)
    try {
      const res = await desktopRequest<Record<string, unknown>>({ op: 'card_hot_reload' })
      const actCount = Array.isArray(res.activated) ? res.activated.length : 0
      const defCount = Array.isArray(res.deferred) ? res.deferred.length : 0
      const reloaded = Number(res.reloaded_cards ?? 0)
      if (actCount > 0 || defCount > 0) {
        onToast(`热更新完成：已激活 ${actCount} 个，忙时延后 ${defCount} 个`, 'ok')
      } else {
        onToast(`已完成热更新检查：暂无待激活版本（已同步 ${reloaded} 张卡带）`, 'info')
      }
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '热更新检查失败', 'warn')
    } finally {
      setReloading(false)
    }
  }

  const saveStewardEngine = async (clearApiKey = false) => {
    setSavingEngine(true)
    try {
      const configPatch: Record<string, unknown> = {
        mode: 'api_direct',
        provider,
        protocol,
        base_url: baseUrl.trim(),
        model: model.trim(),
        confirm_policy: confirmPolicy,
      }
      if (clearApiKey) {
        configPatch.clear_api_key = true
      } else if (apiKeyInput.trim()) {
        configPatch.api_key = apiKeyInput.trim()
      }
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'steward_engine_save',
        config: configPatch,
      })
      if (res.config && typeof res.config === 'object') {
        setEngineMeta(res.config as StewardEnginePublicConfig)
      }
      setApiKeyInput('')
      onToast(clearApiKey ? '已清除管家专用 API Key' : '管家引擎配置已保存', 'ok')
    } catch (err) {
      onToast(err instanceof Error ? err.message : '保存管家引擎配置失败', 'warn')
    } finally {
      setSavingEngine(false)
    }
  }

  const testStewardEngine = async () => {
    setTestingEngine(true)
    setTestResult(null)
    try {
      const res = await desktopRequest<Record<string, unknown>>(
        { op: 'steward_engine_test' },
        { allowBusinessError: true },
      )
      const ok = res.ok !== false
      const message = String(res.message || (ok ? '连通测试通过' : '连通测试失败'))
      setTestResult({ ok, message })
      onToast(message, ok ? 'ok' : 'warn')
    } catch (err) {
      const message = err instanceof Error ? err.message : '连通测试失败'
      setTestResult({ ok: false, message })
      onToast(message, 'warn')
    } finally {
      setTestingEngine(false)
    }
  }

  const activePreset = presets.find((p) => p.id === provider)

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="运营护栏与系统设置"
      subtitle="管理每日预算护栏、卡带版本槽热更新以及 AI 管家模型引擎"
      width={720}
      footer={
        <>
          <PrimaryButton variant="outline" onClick={onClose}>
            关闭
          </PrimaryButton>
          {tab === 'usage' ? (
            <PrimaryButton variant="mono" disabled={saving} onClick={() => void saveBudget()}>
              <Save size={13} />
              {saving ? '保存中…' : '保存预算'}
            </PrimaryButton>
          ) : tab === 'releases' ? (
            <PrimaryButton variant="mono" disabled={reloading} onClick={() => void triggerReload()}>
              <RefreshCw size={13} className={reloading ? 'animate-spin' : undefined} />
              检查热更新
            </PrimaryButton>
          ) : (
            <>
              <PrimaryButton
                variant="outline"
                disabled={testingEngine || engineLoading}
                onClick={() => void testStewardEngine()}
              >
                {testingEngine ? <LoaderCircle size={13} className="animate-spin" /> : <PlugZap size={13} />}
                测试连通
              </PrimaryButton>
              <PrimaryButton
                variant="mono"
                disabled={savingEngine || engineLoading}
                onClick={() => void saveStewardEngine(false)}
              >
                {savingEngine ? <LoaderCircle size={13} className="animate-spin" /> : <Save size={13} />}
                保存引擎配置
              </PrimaryButton>
            </>
          )}
        </>
      }
    >
      <div className="space-y-5 p-5">
        <div className="flex w-fit gap-1 rounded-lg bg-recess p-0.5">
          <button
            type="button"
            onClick={() => setTab('usage')}
            className={cx(
              'h-7 rounded-md px-3 text-[12.5px] font-medium transition-colors',
              tab === 'usage' ? 'bg-surface text-ink shadow-xs' : 'text-ink-3 hover:text-ink',
            )}
          >
            用量与预算护栏
          </button>
          <button
            type="button"
            onClick={() => setTab('releases')}
            className={cx(
              'h-7 rounded-md px-3 text-[12.5px] font-medium transition-colors',
              tab === 'releases' ? 'bg-surface text-ink shadow-xs' : 'text-ink-3 hover:text-ink',
            )}
          >
            版本槽（{releases.length}）
          </button>
          <button
            type="button"
            onClick={() => setTab('steward')}
            className={cx(
              'h-7 rounded-md px-3 text-[12.5px] font-medium transition-colors',
              tab === 'steward' ? 'bg-surface text-ink shadow-xs' : 'text-ink-3 hover:text-ink',
            )}
          >
            管家引擎
          </button>
        </div>

        {tab === 'usage' ? (
          <div className="space-y-5">
            <div className="grid grid-cols-3 gap-3">
              {[
                ['今日消耗', formatTokens(usageView.todayTokens), formatUsd(usageView.todayCostUsd), usageView.todayRounds],
                ['近 24 小时', formatTokens(usageView.tokens24h), formatUsd(usageView.cost24hUsd), usageView.rounds24h],
                ['近 7 天', formatTokens(usageView.tokens7d), formatUsd(usageView.cost7dUsd), usageView.rounds7d],
              ].map(([lbl, tok, usd, rnds]) => (
                <div key={String(lbl)} className="rounded-lg border border-line-soft bg-slot px-3.5 py-3">
                  <div className="text-[11.5px] text-ink-3">{lbl}</div>
                  <div className="mt-1 font-mono text-[18px] font-semibold text-ink tabular-nums">{tok}</div>
                  <div className="mt-0.5 flex items-center justify-between font-mono text-[11.5px] text-ink-3 tabular-nums">
                    <span>{usd}</span>
                    <span>{rnds} 轮</span>
                  </div>
                </div>
              ))}
            </div>

            {(usageView.fleetPctUsed > 0 || usageView.fleetAlertLevel !== 'ok') && (
              <div
                className={cx(
                  'flex items-center justify-between rounded-lg border px-3.5 py-2 text-[12px]',
                  usageView.fleetAlertLevel === 'critical'
                    ? 'border-acc-red/35 bg-acc-red/8 text-acc-red'
                    : usageView.fleetAlertLevel === 'warn'
                      ? 'border-acc-amber/35 bg-acc-amber/8 text-acc-amber'
                      : 'border-line-soft bg-slot text-ink-2',
                )}
              >
                <span>
                  全站今日预算使用率：{Math.round(usageView.fleetPctUsed)}%
                </span>
                <span className="font-medium">
                  {usageView.fleetAlertLevel === 'critical'
                    ? '已达红线'
                    : usageView.fleetAlertLevel === 'warn'
                      ? '黄线预警'
                      : '正常'}
                </span>
              </div>
            )}

            <div className="grid grid-cols-1 gap-3.5 border-t border-line-soft pt-4 sm:grid-cols-3">
              <div className="space-y-1">
                <label className="block text-[11.5px] text-ink-3">日 Token 上限（0=不限）</label>
                <input
                  type="number"
                  min={0}
                  value={dailyTokens}
                  onChange={(e) => setDailyTokens(e.target.value)}
                  className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[13px] text-ink"
                />
              </div>
              <div className="space-y-1">
                <label className="block text-[11.5px] text-ink-3">日费用上限 USD</label>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  value={dailyUsd}
                  onChange={(e) => setDailyUsd(e.target.value)}
                  className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[13px] text-ink"
                />
              </div>
              <div className="space-y-1">
                <label className="block text-[11.5px] text-ink-3">黄线预警比例（%）</label>
                <input
                  type="number"
                  min={10}
                  max={95}
                  value={warnPct}
                  onChange={(e) => setWarnPct(e.target.value)}
                  className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[13px] text-ink"
                />
              </div>
            </div>

            <label className="flex cursor-pointer items-center gap-2 text-[12.5px] text-ink-2">
              <input
                type="checkbox"
                checked={pauseOnLimit}
                onChange={(e) => setPauseOnLimit(e.target.checked)}
                className="h-4 w-4 rounded accent-[#1b6e50]"
              />
              达到红线 100% 时，当前轮完成后自动软暂停任务
            </label>

            {usageView.byInstance.length > 0 && (
              <div className="space-y-2 border-t border-line-soft pt-4">
                <div className="text-[12px] font-medium text-ink-2">各任务今日消耗</div>
                <div className="space-y-1.5">
                  {usageView.byInstance.slice(0, 6).map((item) => (
                    <div
                      key={item.instance_id}
                      className="flex items-center justify-between gap-2 rounded-lg border border-line-soft bg-slot px-3 py-2 text-[12px]"
                    >
                      <span className="truncate font-medium text-ink">
                        {item.instance_name || item.instance_id}
                      </span>
                      <span className="flex shrink-0 items-center gap-2 font-mono text-ink-2 tabular-nums">
                        <span>{formatTokens(item.today_tokens)}</span>
                        <span className="text-ink-3">{formatUsd(item.today_cost_usd)}</span>
                        {item.alert_level && item.alert_level !== 'ok' && (
                          <span
                            className={cx(
                              'rounded px-1.5 py-0.5 text-[10.5px] font-medium',
                              item.alert_level === 'critical'
                                ? 'bg-acc-red/10 text-acc-red'
                                : 'bg-acc-amber/10 text-acc-amber',
                            )}
                          >
                            {Math.round(item.pct_used ?? 0)}%
                          </span>
                        )}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {usageView.byProvider.length > 0 && (
              <div className="space-y-2 border-t border-line-soft pt-4">
                <div className="text-[12px] font-medium text-ink-2">按模型供应商统计（近 7 天）</div>
                <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                  {usageView.byProvider.map((p, idx) => (
                    <div
                      key={`${p.name || p.provider || idx}`}
                      className="flex items-center justify-between gap-2 rounded-lg border border-line-soft bg-slot px-3 py-2 text-[12px]"
                    >
                      <span className="truncate text-ink">{p.name || p.provider || '未标注'}</span>
                      <span className="shrink-0 font-mono text-ink-2 tabular-nums">
                        {formatTokens(p.last_7d_tokens ?? p.tokens)} · {formatUsd(p.last_7d_cost_usd ?? p.cost_usd)}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        ) : tab === 'releases' ? (
          releases.length === 0 ? (
            <div className="py-12 text-center text-[12.5px] text-ink-3">暂无已归档的版本槽记录。</div>
          ) : (
            <div className="space-y-2.5">
              {releases.map((rel, i) => {
                const cid = rel.card_id || `card-${i}`
                const avail = Array.isArray(rel.available_revs) ? rel.available_revs : []
                const rollbackCandidates = avail.filter((r) => r.rev_id && r.rev_id !== rel.current_rev)
                if (
                  rollbackCandidates.length === 0 &&
                  rel.previous_rev &&
                  rel.previous_rev !== rel.current_rev
                ) {
                  rollbackCandidates.push({ rev_id: rel.previous_rev })
                }
                const selectedRev =
                  rollbackSelection[cid] ||
                  (rel.previous_rev && rollbackCandidates.some((r) => r.rev_id === rel.previous_rev)
                    ? rel.previous_rev
                    : rollbackCandidates[0]?.rev_id || '')

                return (
                  <div
                    key={cid}
                    className="space-y-2 rounded-lg border border-line-soft bg-slot px-3.5 py-3"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-[13px] font-medium text-ink">
                            {rel.title || rel.card_id || '卡带'}
                          </span>
                          {rel.card_id && rel.title && rel.title !== rel.card_id && (
                            <span className="font-mono text-[11px] text-ink-3">{rel.card_id}</span>
                          )}
                          {(rel.canary_failures ?? 0) > 0 && (
                            <span className="rounded border border-acc-amber/35 bg-acc-amber/10 px-1.5 py-0.5 text-[10.5px] font-medium text-acc-amber">
                              金丝雀失败 {rel.canary_failures} 次
                            </span>
                          )}
                        </div>
                        <div className="mt-0.5 font-mono text-[11.5px] text-ink-3">
                          当前 {rel.current_rev || '未归档'} · 状态 {rel.canary_status || 'legacy'}
                        </div>
                      </div>

                      {rollbackCandidates.length > 0 && rel.card_id && (
                        <div className="flex items-center gap-1.5">
                          <select
                            value={selectedRev}
                            onChange={(e) =>
                              setRollbackSelection((prev) => ({ ...prev, [cid]: e.target.value }))
                            }
                            className="h-8 max-w-[190px] rounded-lg border border-line bg-surface px-2 font-mono text-[11.5px] text-ink focus:border-strong focus:outline-none"
                          >
                            {rollbackCandidates.map((r) => (
                              <option key={r.rev_id} value={r.rev_id}>
                                {r.rev_id}
                                {r.note ? ` · ${r.note.slice(0, 14)}` : ''}
                              </option>
                            ))}
                          </select>
                          <PrimaryButton
                            variant="outline"
                            disabled={!selectedRev || rollingBackCard === cid}
                            onClick={async () => {
                              if (!rel.card_id || !selectedRev) return
                              setRollingBackCard(cid)
                              try {
                                await desktopRequest({
                                  op: 'card_rollback_release',
                                  card_id: rel.card_id,
                                  target_rev: selectedRev,
                                  reason: '运行台手动回滚',
                                })
                                onToast(`已将 ${rel.card_id} 回滚至 ${selectedRev}`, 'ok')
                                onRefresh()
                              } catch (err) {
                                onToast(err instanceof Error ? err.message : '回滚失败', 'warn')
                              } finally {
                                setRollingBackCard(null)
                              }
                            }}
                          >
                            {rollingBackCard === cid ? (
                              <LoaderCircle size={12.5} className="animate-spin" />
                            ) : (
                              <RotateCcw size={12.5} />
                            )}
                            回滚
                          </PrimaryButton>
                        </div>
                      )}
                    </div>

                    {rel.pending_release?.target_rev && (
                      <div className="rounded-md border border-acc-amber/30 bg-acc-amber/8 px-2.5 py-1.5 text-[11.5px] text-acc-amber">
                        待空闲激活：<span className="font-mono">{rel.pending_release.target_rev}</span>
                        {rel.pending_release.note ? ` · ${rel.pending_release.note}` : ''}
                      </div>
                    )}

                    {rel.rollback_reason && (
                      <div className="rounded-md border border-line bg-surface px-2.5 py-1.5 text-[11.5px] text-ink-2">
                        上次回滚原因：{rel.rollback_reason}
                      </div>
                    )}
                  </div>
                )
              })}
            </div>
          )
        ) : (
          /* 管家引擎设置 tab */
          <div className="space-y-4">
            {engineLoading && !engineMeta ? (
              <div className="flex items-center justify-center gap-2 py-12 text-[12.5px] text-ink-3">
                <LoaderCircle size={15} className="animate-spin" />
                正在加载管家引擎配置…
              </div>
            ) : (
              <>
                <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">模型服务商预设</label>
                    <select
                      value={provider}
                      onChange={(e) => {
                        const nextId = e.target.value
                        setProvider(nextId)
                        const p = presets.find((x) => x.id === nextId)
                        if (p) {
                          if (p.protocol) setProtocol(p.protocol)
                          if (p.base_url !== undefined && p.id !== 'custom') setBaseUrl(p.base_url)
                          if (p.default_model) setModel(p.default_model)
                        }
                      }}
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    >
                      {(presets.length > 0
                        ? presets
                        : [{ id: provider, label: provider }]
                      ).map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.label || p.name || p.id}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">接口协议</label>
                    <select
                      value={protocol}
                      onChange={(e) => setProtocol(e.target.value)}
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    >
                      <option value="openai_chat">OpenAI 兼容（Chat Completions）</option>
                      <option value="anthropic">Anthropic Messages</option>
                    </select>
                  </div>

                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">模型名称</label>
                    <input
                      value={model}
                      onChange={(e) => setModel(e.target.value)}
                      placeholder="如 deepseek-chat"
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                    {activePreset?.models && activePreset.models.length > 0 && (
                      <div className="flex flex-wrap gap-1 pt-0.5">
                        {activePreset.models.map((m) => (
                          <button
                            key={m}
                            type="button"
                            onClick={() => setModel(m)}
                            className={cx(
                              'rounded border px-1.5 py-0.5 font-mono text-[10.5px] transition-colors',
                              model === m
                                ? 'border-strong bg-surface text-ink'
                                : 'border-line bg-slot text-ink-3 hover:text-ink',
                            )}
                          >
                            {m}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>

                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">Base URL</label>
                    <input
                      value={baseUrl}
                      onChange={(e) => setBaseUrl(e.target.value)}
                      placeholder="https://api.deepseek.com/v1"
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>
                </div>

                <div className="space-y-1.5">
                  <div className="flex items-center justify-between">
                    <label className="text-[12px] font-medium text-ink-2">
                      管家专用 API Key（支持填写 env:DEEPSEEK_API_KEY）
                    </label>
                    {engineMeta?.has_api_key && (
                      <button
                        type="button"
                        disabled={savingEngine}
                        onClick={() => void saveStewardEngine(true)}
                        className="text-[11.5px] text-ink-3 hover:text-acc-red"
                      >
                        当前：{engineMeta.api_key_masked || '已设置'} · 清除
                      </button>
                    )}
                  </div>
                  <input
                    type="password"
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                    placeholder={
                      engineMeta?.has_api_key
                        ? `已配置（${engineMeta.api_key_masked || '••••'}），留空保持原值`
                        : engineMeta?.has_env_llm
                          ? '已检测到环境变量密钥，留空自动复用'
                          : '留空则以零付费本地契约引擎运行'
                    }
                    className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                  />
                </div>

                <div className="space-y-2 border-t border-line-soft pt-4">
                  <label className="block text-[12px] font-medium text-ink-2">管家操作二次确认策略</label>
                  <div className="flex flex-wrap gap-2">
                    {([
                      ['confirm_high_risk', '仅高风险操作需确认（推荐）'],
                      ['confirm_all', '全部写操作均需确认'],
                    ] as const).map(([val, lbl]) => (
                      <button
                        key={val}
                        type="button"
                        onClick={() => setConfirmPolicy(val)}
                        className={cx(
                          'h-8 rounded-lg border px-3 text-[12px] font-medium transition-colors',
                          confirmPolicy === val
                            ? 'border-cta bg-cta text-cta-fg'
                            : 'border-line bg-slot text-ink-2 hover:border-line-hover hover:text-ink',
                        )}
                      >
                        {lbl}
                      </button>
                    ))}
                  </div>
                </div>

                {testResult && (
                  <div
                    className={cx(
                      'rounded-lg border px-3.5 py-2.5 text-[12px] leading-relaxed',
                      testResult.ok
                        ? 'border-acc-green/30 bg-acc-green/8 text-ink'
                        : 'border-acc-amber/35 bg-acc-amber/8 text-acc-amber',
                    )}
                  >
                    {testResult.message}
                  </div>
                )}
              </>
            )}
          </div>
        )}
      </div>
    </Modal>
  )
}

/* ============================================================================
 * 4. 图片放大灯箱
 * ============================================================================ */
export function ImageLightbox({
  item,
  onClose,
}: {
  item: { title: string; path: string } | null
  onClose: () => void
}) {
  if (!item) return null
  return (
    <div
      className="cf-fade fixed inset-0 z-[130] flex flex-col items-center justify-center p-8 backdrop-blur-sm"
      style={{ background: 'rgba(10, 10, 9, 0.84)' }}
      onClick={onClose}
    >
      <div
        className="cf-pop flex max-h-[90vh] max-w-[92vw] flex-col overflow-hidden rounded-xl border border-line bg-chrome"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between gap-4 border-b border-line-soft px-4 py-3">
          <span className="truncate text-[13px] font-medium text-ink">{item.title}</span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void openExternalPath(item.path)}
              className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[12px] text-ink-2 hover:bg-slot hover:text-ink"
            >
              系统打开 <ExternalLink size={12} />
            </button>
            <button
              type="button"
              onClick={onClose}
              className="flex h-7 w-7 items-center justify-center rounded-md text-ink-3 hover:bg-slot hover:text-ink"
            >
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="flex min-h-0 flex-1 items-center justify-center overflow-auto bg-black/50 p-4">
          <img src={toMediaUrl(item.path)} alt={item.title} className="max-h-[78vh] max-w-full rounded-lg object-contain" />
        </div>
      </div>
    </div>
  )
}
