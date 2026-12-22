import { useEffect, useState } from 'react'
import { Check, ExternalLink, LoaderCircle, RefreshCw, RotateCcw, Save, X } from 'lucide-react'
import { toMediaUrl } from '../bridge/mediaUrl'
import { desktopRequest, openExternalPath } from '../bridge/relayClient'
import { Modal, PrimaryButton, cx } from '../design/Primitives'
import {
  choiceDisplayLabel,
  formatTokens,
  formatUsd,
  shortenInputLabel,
  type CatalogCard,
  type ReleaseInfo,
  type UsageRollup,
} from './types'

/* ============================================================================
 * 1. 新建任务弹窗
 * ============================================================================ */
export function CreateInstanceModal({
  open,
  onClose,
  cards,
  defaultCardId,
  onCreated,
  onToast,
}: {
  open: boolean
  onClose: () => void
  cards: CatalogCard[]
  defaultCardId?: string
  onCreated: (instanceId: string) => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [cardId, setCardId] = useState('')
  const [name, setName] = useState('')
  const [triggerKind, setTriggerKind] = useState<'manual' | 'interval' | 'daily_at'>('manual')
  const [intervalMins, setIntervalMins] = useState('60')
  const [dailyTime, setDailyTime] = useState('08:00')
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
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'instance_create',
        card_id: activeCard.id,
        name: name.trim(),
        trigger_kind: triggerKind,
        interval_secs: triggerKind === 'interval' ? Math.max(1, Number(intervalMins) || 60) * 60 : null,
        daily_time: triggerKind === 'daily_at' ? dailyTime : null,
        tz_offset_mins: -new Date().getTimezoneOffset(),
        inputs,
        missed_ask_threshold: 3,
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

        {activeCard && activeCard.inputs.length > 0 && (
          <div className="space-y-3 border-t border-line-soft pt-4">
            <div className="text-[12px] font-medium text-ink-2">任务参数（可保持默认，稍后随时修改）</div>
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
  const [health, setHealth] = useState<Record<string, unknown> | null>(null)
  const [geminiKey, setGeminiKey] = useState('')
  const [deepseekKey, setDeepseekKey] = useState('')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (!open) return
    void desktopRequest<Record<string, unknown>>({ op: 'runtime_env_health' })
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
      await desktopRequest({ op: 'runtime_env_save_keys', keys })
      setGeminiKey('')
      setDeepseekKey('')
      const refreshed = await desktopRequest<Record<string, unknown>>({ op: 'runtime_env_health' })
      setHealth(refreshed)
      onToast('密钥已安全保存至本机环境变量', 'ok')
    } catch (err) {
      onToast(err instanceof Error ? err.message : '保存密钥失败', 'warn')
    } finally {
      setSaving(false)
    }
  }

  const probes = (health?.checks ?? health?.items ?? []) as Record<string, unknown>[]
  const statusRows =
    probes.length > 0
      ? probes.map((p) => ({
          label: String(p.label ?? p.name ?? p.key ?? '检查项'),
          ok: Boolean(p.ok ?? p.ready ?? p.present),
          detail: String(p.detail ?? p.message ?? ''),
        }))
      : [
          { label: 'GEMINI_API_KEY', ok: Boolean(health?.has_gemini_key ?? health?.gemini_ready), detail: '' },
          { label: 'DEEPSEEK_API_KEY', ok: Boolean(health?.has_deepseek_key ?? health?.deepseek_ready), detail: '' },
          { label: 'Python 运行环境', ok: Boolean(health?.python_ok ?? true), detail: '' },
        ]

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="环境与模型密钥"
      subtitle="密钥仅保存在你本机目录，不会写入仓库或上传给第三方"
      width={560}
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
        <div className="space-y-2">
          <div className="text-[12px] font-medium text-ink-2">本机就绪检查</div>
          <div className="space-y-1.5">
            {statusRows.map((row, idx) => (
              <div
                key={idx}
                className="flex items-center justify-between gap-2 rounded-lg border border-line-soft bg-slot px-3 py-2 text-[12.5px]"
              >
                <span className="text-ink">{row.label}</span>
                <span className={cx('inline-flex items-center gap-1 text-[12px] font-medium', row.ok ? 'text-acc-green' : 'text-acc-amber')}>
                  {row.ok ? <Check size={13} /> : null}
                  {row.ok ? '已就绪' : row.detail || '未配置'}
                </span>
              </div>
            ))}
          </div>
        </div>

        <div className="space-y-3 border-t border-line-soft pt-4">
          <div className="text-[12px] font-medium text-ink-2">更新密钥（留空表示不修改原值）</div>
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
        </div>
      </div>
    </Modal>
  )
}

/* ============================================================================
 * 3. 用量预算与版本管理弹窗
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
  const [tab, setTab] = useState<'usage' | 'releases'>('usage')
  const [dailyTokens, setDailyTokens] = useState('')
  const [dailyUsd, setDailyUsd] = useState('')
  const [warnPct, setWarnPct] = useState('80')
  const [pauseOnLimit, setPauseOnLimit] = useState(true)
  const [saving, setSaving] = useState(false)
  const [reloading, setReloading] = useState(false)

  useEffect(() => {
    if (!open) return
    const fb = usage?.fleet_budget
    setDailyTokens(fb?.daily_token_limit ? String(fb.daily_token_limit) : '')
    setDailyUsd(fb?.daily_cost_limit_usd ? String(fb.daily_cost_limit_usd) : '')
    setWarnPct(String(fb?.warn_pct ?? 80))
    setPauseOnLimit(fb?.pause_all_on_limit ?? true)
  }, [open, usage])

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
      await desktopRequest({ op: 'card_hot_reload' })
      onToast('已完成版本槽热更新检查', 'ok')
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '热更新检查失败', 'warn')
    } finally {
      setReloading(false)
    }
  }

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="用量预算与卡带版本"
      subtitle="控制每日 Token / 费用上限，以及查看零停机热更新版本槽"
      width={680}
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
          ) : (
            <PrimaryButton variant="mono" disabled={reloading} onClick={() => void triggerReload()}>
              <RefreshCw size={13} className={reloading ? 'animate-spin' : undefined} />
              检查热更新
            </PrimaryButton>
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
        </div>

        {tab === 'usage' ? (
          <div className="space-y-5">
            <div className="grid grid-cols-3 gap-3">
              {[
                ['今日消耗', formatTokens(usage?.today_tokens), formatUsd(usage?.today_cost_usd)],
                ['近 24 小时', formatTokens(usage?.tokens_24h), formatUsd(usage?.cost_24h_usd)],
                ['近 7 天', formatTokens(usage?.tokens_7d), formatUsd(usage?.cost_7d_usd)],
              ].map(([lbl, tok, usd]) => (
                <div key={lbl} className="rounded-lg border border-line-soft bg-slot px-3.5 py-3">
                  <div className="text-[11.5px] text-ink-3">{lbl}</div>
                  <div className="mt-1 font-mono text-[18px] font-semibold text-ink tabular-nums">{tok}</div>
                  <div className="font-mono text-[11.5px] text-ink-3 tabular-nums">{usd}</div>
                </div>
              ))}
            </div>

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
          </div>
        ) : releases.length === 0 ? (
          <div className="py-12 text-center text-[12.5px] text-ink-3">暂无已归档的版本槽记录。</div>
        ) : (
          <div className="space-y-2">
            {releases.map((rel, i) => (
              <div
                key={rel.card_id || i}
                className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-line-soft bg-slot px-3.5 py-3"
              >
                <div className="min-w-0">
                  <div className="text-[13px] font-medium text-ink">{rel.card_id || '卡带'}</div>
                  <div className="mt-0.5 font-mono text-[11.5px] text-ink-3">
                    当前 {rel.current_rev || '未归档'} · {rel.canary_status || 'legacy'}
                  </div>
                </div>
                {rel.previous_rev && rel.card_id && (
                  <PrimaryButton
                    variant="outline"
                    onClick={async () => {
                      try {
                        await desktopRequest({
                          op: 'card_rollback_release',
                          card_id: rel.card_id,
                          target_rev: rel.previous_rev,
                          reason: '运行台手动回滚',
                        })
                        onToast(`已回滚 ${rel.card_id}`, 'ok')
                        onRefresh()
                      } catch (err) {
                        onToast(err instanceof Error ? err.message : '回滚失败', 'warn')
                      }
                    }}
                  >
                    <RotateCcw size={12.5} />
                    回滚至 {rel.previous_rev}
                  </PrimaryButton>
                )}
              </div>
            ))}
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
