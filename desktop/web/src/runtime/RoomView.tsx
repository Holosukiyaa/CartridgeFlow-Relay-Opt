import { useEffect, useMemo, useState } from 'react'
import {
  AlertCircle,
  Check,
  Clock,
  Database,
  ExternalLink,
  FileText,
  Film,
  Image as ImageIcon,
  LoaderCircle,
  Music,
  Pause,
  Play,
  RotateCcw,
  Save,
  ShieldCheck,
  Sparkles,
  Trash2,
} from 'lucide-react'
import { toMediaUrl } from '../bridge/mediaUrl'
import { desktopRequest, openExternalPath, readLocalTextFile } from '../bridge/relayClient'
import { formatDurationMs, HumanDataView, HumanMarkdown } from '../design/HumanDataView'
import { Modal, PrimaryButton, Switch, cx } from '../design/Primitives'
import RoundEvidenceFeed from './RoundEvidenceFeed'
import type { VaultTarget } from './VaultCurateModal'
import {
  choiceDisplayLabel,
  extractMemoryFacts,
  filterDeclaredInputs,
  formatCountdownShort,
  formatEpochShort,
  formatTokens,
  formatTriggerLabel,
  formatUsd,
  normalizeMemoryList,
  parseOutputsList,
  shortenInputLabel,
  statusInfo,
  stripDbSuffix,
  type CatalogCard,
  type InstanceDetail,
  type InstanceView,
  type LiveStepProgress,
  type MemoryRound,
  type RoomTab,
  type SupplyChainCardInfo,
} from './types'

function formatStepStatus(status?: string): string {
  if (status === 'running') return '执行中'
  if (status === 'succeeded') return '已完成'
  if (status === 'failed') return '异常'
  if (status === 'cancelled') return '已取消'
  return status || '执行中'
}

export default function RoomView({
  detail,
  card,
  vaultInfo,
  allInstances,
  tab,
  runningNow,
  liveStep,
  onRefresh,
  onToggle,
  onWake,
  onDelete,
  onOpenVault,
  onOpenLightbox,
  onToast,
}: {
  detail: InstanceDetail
  card: CatalogCard | undefined
  vaultInfo?: SupplyChainCardInfo | null
  allInstances: InstanceView[]
  tab: RoomTab
  runningNow: boolean
  liveStep?: LiveStepProgress | null
  onRefresh: () => void
  onToggle: (inst: InstanceView) => void
  onWake: (inst: InstanceView) => void
  onDelete: (inst: InstanceView) => void
  onOpenVault?: (target: VaultTarget) => void
  onOpenLightbox: (title: string, path: string) => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const inst = detail.instance
  const st = statusInfo(inst)
  const memory = useMemo(() => normalizeMemoryList(detail.memory), [detail.memory])
  const memoryFacts = useMemo(() => extractMemoryFacts(detail.memory), [detail.memory])
  const lastReflectionSummary =
    (typeof memoryFacts.last_reflection_summary === 'string' && memoryFacts.last_reflection_summary.trim()) ||
    inst.last_reflection_summary ||
    ''
  const otherInstances = useMemo(
    () => allInstances.filter((x) => x.id !== inst.id),
    [allInstances, inst.id],
  )

  const [roundFilter, setRoundFilter] = useState<'all' | 'succeeded' | 'failed'>('all')
  const [selectedRoundId, setSelectedRoundId] = useState<string>('')
  const [logFilter, setLogFilter] = useState<'all' | 'error' | 'round'>('all')

  const filteredRounds = useMemo(() => {
    return memory.filter((r) => {
      if (roundFilter === 'all') return true
      if (roundFilter === 'succeeded') return r.status === 'succeeded'
      return r.status !== 'succeeded'
    })
  }, [memory, roundFilter])

  useEffect(() => {
    if (!selectedRoundId || !memory.some((m) => m.round_id === selectedRoundId)) {
      setSelectedRoundId(memory[0]?.round_id ?? '')
    }
  }, [memory, selectedRoundId])

  const activeRound: MemoryRound | undefined =
    memory.find((m) => m.round_id === selectedRoundId) ?? memory[0]

  const parsedOutputs = useMemo(
    () =>
      parseOutputsList(
        activeRound?.outputs_summary,
        activeRound?.error_message || activeRound?.note || '本轮未输出额外文字摘要',
      ),
    [activeRound],
  )

  // 文档懒加载
  const [activeDocPath, setActiveDocPath] = useState('')
  const [docBody, setDocBody] = useState('')
  const [docLoading, setDocLoading] = useState(false)

  // 存证记录内联查看弹窗
  const [recordModalOpen, setRecordModalOpen] = useState(false)
  const [recordModalBody, setRecordModalBody] = useState('')
  const [recordModalLoading, setRecordModalLoading] = useState(false)

  const openRecordPreview = async (recordPath: string) => {
    setRecordModalOpen(true)
    setRecordModalBody('')
    setRecordModalLoading(true)
    try {
      const txt = await readLocalTextFile(recordPath)
      setRecordModalBody(txt)
    } catch (err) {
      setRecordModalBody(`读取存证记录失败：${err instanceof Error ? err.message : String(err)}`)
    } finally {
      setRecordModalLoading(false)
    }
  }

  const cardHasDatastore = useMemo(() => {
    if (vaultInfo) return true
    if (card?.attached_vaults?.some((v) => v.kind === 'datastore')) return true
    return parsedOutputs.scalars.some(
      (s) => s.label.includes('数据库') || s.value.endsWith('.db') || s.value.endsWith('.sqlite'),
    )
  }, [vaultInfo, card, parsedOutputs.scalars])

  // 自动加载本轮结构化重点清单 JSON（标量路径），供本轮成果卡片流直出渲染
  const [loadedRoundCollections, setLoadedRoundCollections] = useState<
    { label: string; items: Record<string, unknown>[] }[]
  >([])

  const highlightsDoc = useMemo(
    () =>
      parsedOutputs.docs.find(
        (d) =>
          d.path.toLowerCase().endsWith('.json') &&
          (d.label.includes('重点') || d.label.includes('清单') || d.path.includes('round_')),
      ) ?? null,
    [parsedOutputs.docs],
  )

  const readableDocs = useMemo(
    () => parsedOutputs.docs.filter((d) => d.path !== highlightsDoc?.path),
    [parsedOutputs.docs, highlightsDoc],
  )

  useEffect(() => {
    setActiveDocPath(readableDocs[0]?.path ?? parsedOutputs.docs[0]?.path ?? '')
    setDocBody('')
  }, [readableDocs, parsedOutputs.docs, activeRound?.round_id])

  useEffect(() => {
    if (!highlightsDoc || tab !== 'outputs') {
      setLoadedRoundCollections([])
      return
    }
    let alive = true
    void readLocalTextFile(highlightsDoc.path)
      .then((txt) => {
        if (!alive) return
        try {
          const doc = JSON.parse(txt) as Record<string, unknown>
          const items = Array.isArray(doc.items)
            ? doc.items.filter(
                (x): x is Record<string, unknown> =>
                  Boolean(x) && typeof x === 'object' && !Array.isArray(x),
              )
            : []
          setLoadedRoundCollections(items.length > 0 ? [{ label: '本轮抓回重点', items }] : [])
        } catch {
          setLoadedRoundCollections([])
        }
      })
      .catch(() => {
        if (alive) setLoadedRoundCollections([])
      })
    return () => {
      alive = false
    }
  }, [highlightsDoc, tab])

  const mergedCollections = useMemo(
    () => [...parsedOutputs.collections, ...loadedRoundCollections],
    [parsedOutputs.collections, loadedRoundCollections],
  )

  useEffect(() => {
    if (!activeDocPath || tab !== 'outputs') return
    let alive = true
    setDocLoading(true)
    void readLocalTextFile(activeDocPath)
      .then((txt) => {
        if (alive) setDocBody(txt)
      })
      .catch(() => {
        if (alive) setDocBody('')
      })
      .finally(() => {
        if (alive) setDocLoading(false)
      })
    return () => {
      alive = false
    }
  }, [activeDocPath, tab])

  // 设置页表单状态
  const [inputsDraft, setInputsDraft] = useState<Record<string, string>>({})
  const [triggerKind, setTriggerKind] = useState<string>('manual')
  const [intervalMins, setIntervalMins] = useState<string>('60')
  const [dailyTime, setDailyTime] = useState<string>('08:00')
  const [runForHours, setRunForHours] = useState<string>('')
  const [runForTouched, setRunForTouched] = useState(false)
  const [maxRounds, setMaxRounds] = useState<string>('')
  const [handoffTargetId, setHandoffTargetId] = useState<string>('')
  const [freshWakeCount, setFreshWakeCount] = useState<string>('')
  const [savingSettings, setSavingSettings] = useState(false)

  // 看门狗、自动复盘与单任务预算状态
  const [watchdogEnabled, setWatchdogEnabled] = useState(true)
  const [emptyStreak, setEmptyStreak] = useState('2')
  const [reflectEvery, setReflectEvery] = useState('5')
  const [instDailyTokens, setInstDailyTokens] = useState('')
  const [instDailyUsd, setInstDailyUsd] = useState('')
  const [instPauseOnLimit, setInstPauseOnLimit] = useState(true)
  const [savingWatchdog, setSavingWatchdog] = useState(false)
  const [reflectingNow, setReflectingNow] = useState(false)

  // 漏跑处理与危险操作状态
  const [resolvingMissed, setResolvingMissed] = useState<'catch_up_once' | 'skip_to_next' | null>(null)
  const [confirmDelete, setConfirmDelete] = useState(false)
  const [rollingBack, setRollingBack] = useState(false)

  const cardInputKeySig = card ? card.inputs.map((i) => i.key).join('|') : ''

  useEffect(() => {
    const rawInputs = (inst.pending_inputs ?? inst.active_inputs ?? {}) as Record<string, unknown>
    setInputsDraft(card ? filterDeclaredInputs(rawInputs, card) : { ...(inst.pending_inputs ?? inst.active_inputs ?? {}) })
    setTriggerKind(inst.trigger?.kind || 'manual')
    setIntervalMins(String(Math.max(1, Math.round((inst.trigger?.interval_secs ?? 3600) / 60))))
    setDailyTime(inst.trigger?.daily_time || '08:00')
    setRunForHours('')
    setRunForTouched(false)
    setMaxRounds(inst.watchdog?.max_rounds_remaining ? String(inst.watchdog.max_rounds_remaining) : '')
    setHandoffTargetId(inst.watchdog?.on_complete_wake_instance_id || '')
    setFreshWakeCount(inst.watchdog?.auto_wake_on_fresh_count ? String(inst.watchdog.auto_wake_on_fresh_count) : '')

    setWatchdogEnabled(inst.watchdog?.enabled ?? true)
    setEmptyStreak(String(inst.watchdog?.empty_output_streak_threshold ?? 2))
    setReflectEvery(String(inst.watchdog?.reflect_every_n_rounds ?? 5))
    setInstDailyTokens(inst.watchdog?.daily_token_limit ? String(inst.watchdog.daily_token_limit) : '')
    setInstDailyUsd(inst.watchdog?.daily_cost_limit_usd ? String(inst.watchdog.daily_cost_limit_usd) : '')
    setInstPauseOnLimit(inst.watchdog?.budget_pause_on_limit ?? true)
    setConfirmDelete(false)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [inst.id, inst.updated_at_epoch, card?.id, cardInputKeySig])

  const handleResolveMissed = async (decision: 'catch_up_once' | 'skip_to_next') => {
    if (resolvingMissed) return
    setResolvingMissed(decision)
    try {
      await desktopRequest({
        op: 'instance_resolve_missed',
        instance_id: inst.id,
        decision,
      })
      onToast(
        decision === 'catch_up_once' ? '已补跑一轮并恢复定时值守' : '已跳过漏跑，等待下一轮计划',
        'ok',
      )
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '处理漏跑失败', 'warn')
    } finally {
      setResolvingMissed(null)
    }
  }

  const handleSaveSettings = async () => {
    setSavingSettings(true)
    try {
      if (card && card.inputs.length > 0) {
        const cleanInputs = filterDeclaredInputs(inputsDraft, card)
        await desktopRequest({
          op: 'instance_update_inputs',
          instance_id: inst.id,
          inputs: cleanInputs,
        })
      }
      const mins = Math.max(1, Number(intervalMins) || 60)
      const trigReq: Record<string, unknown> = {
        op: 'instance_update_trigger',
        instance_id: inst.id,
        trigger_kind: triggerKind,
        interval_secs: triggerKind === 'interval' ? mins * 60 : null,
        daily_time: triggerKind === 'daily_at' ? dailyTime : null,
        tz_offset_mins: -new Date().getTimezoneOffset(),
        max_rounds: maxRounds.trim() === '' ? 0 : Math.max(0, Math.floor(Number(maxRounds) || 0)),
        on_complete_wake_instance_id: handoffTargetId,
        auto_wake_on_fresh_count:
          freshWakeCount.trim() === '' ? 0 : Math.max(0, Math.floor(Number(freshWakeCount) || 0)),
      }
      if (runForTouched) {
        const hrs = Number(runForHours)
        trigReq.run_for_secs =
          !runForHours.trim() || !Number.isFinite(hrs) || hrs <= 0 ? 0 : Math.round(hrs * 3600)
      }
      await desktopRequest(trigReq)
      onToast('已保存参数与定时计划（若正在跑将在下轮生效）', 'ok')
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '保存设置失败', 'warn')
    } finally {
      setSavingSettings(false)
    }
  }

  const handleSaveWatchdog = async () => {
    setSavingWatchdog(true)
    try {
      await desktopRequest({
        op: 'instance_update_watchdog',
        instance_id: inst.id,
        enabled: watchdogEnabled,
        empty_output_streak_threshold: Math.max(0, Math.min(20, Math.floor(Number(emptyStreak) || 0))),
        reflect_every_n_rounds: Math.max(0, Math.min(200, Math.floor(Number(reflectEvery) || 0))),
        daily_token_limit: Math.max(0, Math.floor(Number(instDailyTokens) || 0)),
        daily_cost_limit_usd: Math.max(0, Number(instDailyUsd) || 0),
        budget_pause_on_limit: instPauseOnLimit,
      })
      onToast('看门狗与单任务预算配置已保存', 'ok')
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '保存看门狗设置失败', 'warn')
    } finally {
      setSavingWatchdog(false)
    }
  }

  const handleRunReflection = async () => {
    if (reflectingNow) return
    setReflectingNow(true)
    try {
      await desktopRequest({
        op: 'instance_run_reflection',
        instance_id: inst.id,
      })
      onToast('已完成本任务运维复盘，结论已写入记忆与管家对话', 'ok')
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '执行复盘失败', 'warn')
    } finally {
      setReflectingNow(false)
    }
  }

  const handleRollback = async () => {
    if (!detail.release?.previous_rev) return
    setRollingBack(true)
    try {
      await desktopRequest({
        op: 'card_rollback_release',
        card_id: inst.card_id,
        target_rev: detail.release.previous_rev,
        reason: '运行台手动回滚',
      })
      onToast('已回滚至上一稳定版本', 'ok')
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '回滚失败', 'warn')
    } finally {
      setRollingBack(false)
    }
  }

  const logs = useMemo(() => {
    const raw = Array.isArray(detail.logs) ? detail.logs : []
    return [...raw]
      .reverse()
      .filter((l) => {
        if (logFilter === 'all') return true
        const msg = String(l.message ?? l.text ?? '').toLowerCase()
        const kind = String(l.kind ?? l.level ?? '').toLowerCase()
        if (logFilter === 'error') return kind.includes('err') || kind.includes('fail') || msg.includes('失败') || msg.includes('异常')
        return kind.includes('round') || msg.includes('轮')
      })
  }, [detail.logs, logFilter])

  const release = detail.release

  return (
    <div className="flex min-h-0 flex-1 overflow-hidden">
      {/* 左侧栏：退后半档的轮次历史列表 */}
      <aside className="flex w-[286px] shrink-0 flex-col border-r border-line bg-[var(--cf-surface-locked)]">
        <div className="border-b border-line-soft px-3.5 py-3">
          <div className="flex items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 text-[12px] font-medium text-ink">
              {runningNow ? (
                <LoaderCircle size={12} className="animate-spin text-acc-green" />
              ) : (
                <span className={cx('h-2 w-2 rounded-full', st.dotCls)} />
              )}
              {runningNow ? '正在执行新一轮' : st.label}
            </span>
            <button
              type="button"
              onClick={() => onToggle(inst)}
              className="inline-flex h-6 items-center gap-1 rounded-md border border-line bg-surface px-2 text-[11.5px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
            >
              {inst.status === 'active' ? <Pause size={10.5} /> : <Play size={10.5} />}
              {inst.status === 'active' ? '暂停' : '启用'}
            </button>
          </div>
          <div className="mt-1.5 flex items-center gap-1.5 text-[11.5px] text-ink-3">
            <Clock size={11} />
            <span>{formatTriggerLabel(inst.trigger)}</span>
            <span className="opacity-40">·</span>
            <span className="tabular-nums">共 {inst.total_rounds ?? 0} 轮</span>
          </div>
          {runningNow && liveStep?.stepId && (
            <div className="mt-1.5 flex items-center gap-1.5 rounded-md border border-acc-green/25 bg-acc-green/8 px-2 py-1 text-[11px] text-ink-2">
              <LoaderCircle size={11} className="shrink-0 animate-spin text-acc-green" />
              <span className="truncate font-mono">{liveStep.stepId}</span>
              <span className="ml-auto shrink-0 text-acc-green">{formatStepStatus(liveStep.status)}</span>
            </div>
          )}

          <div className="mt-2.5 flex gap-1 rounded-md bg-recess p-0.5">
            {([
              ['all', '全部'],
              ['succeeded', '成功'],
              ['failed', '异常'],
            ] as const).map(([k, lbl]) => (
              <button
                key={k}
                type="button"
                onClick={() => setRoundFilter(k)}
                className={cx(
                  'h-6 flex-1 rounded text-[11.5px] font-medium transition-colors',
                  roundFilter === k ? 'bg-surface text-ink shadow-xs' : 'text-ink-3 hover:text-ink-2',
                )}
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>

        <div className="min-h-0 flex-1 space-y-1 overflow-auto p-2">
          {filteredRounds.length === 0 ? (
            <div className="px-3 py-10 text-center text-[12px] text-ink-3">
              {memory.length === 0 ? '还没有运行记录，点击右上角「立即跑一轮」开始。' : '当前筛选下无轮次。'}
            </div>
          ) : (
            filteredRounds.map((r, idx) => {
              const rid = r.round_id || `r-${idx}`
              const active = activeRound?.round_id === r.round_id && Boolean(r.round_id)
              const ok = r.status === 'succeeded'
              const parsed = parseOutputsList(
                r.outputs_summary,
                r.error_message || r.note || (ok ? '执行成功' : '运行异常'),
              )
              return (
                <button
                  key={rid}
                  type="button"
                  onClick={() => setSelectedRoundId(r.round_id || '')}
                  className={cx(
                    'flex w-full items-start gap-2 rounded-lg border px-2.5 py-2 text-left transition-colors',
                    active
                      ? 'border-strong bg-surface shadow-[0_1px_3px_rgba(20,20,18,0.08)]'
                      : 'border-transparent hover:border-line hover:bg-surface/70',
                  )}
                >
                  <span
                    className={cx(
                      'mt-1.5 h-2 w-2 shrink-0 rounded-full',
                      ok ? 'bg-acc-green' : r.status === 'unknown' ? 'bg-acc-amber' : 'bg-acc-red',
                    )}
                  />
                  <div className="min-w-0 flex-1">
                    <div className="line-clamp-2 text-[12px] leading-[1.45] font-medium text-ink">
                      {parsed.headline}
                    </div>
                    <div className="mt-1 flex items-center gap-1.5 font-mono text-[10.5px] text-ink-3 tabular-nums">
                      <span>{formatEpochShort(r.timestamp_epoch ?? r.epoch)}</span>
                      {r.duration_ms ? (
                        <>
                          <span className="opacity-40">·</span>
                          <span>{formatDurationMs(r.duration_ms)}</span>
                        </>
                      ) : null}
                    </div>
                  </div>
                </button>
              )
            })
          )}
        </div>
      </aside>

      {/* 右主舞台：#E9E9E4 哑光底板承托纯白内容卡 */}
      <main className="min-w-0 flex-1 overflow-auto bg-canvas p-6">
        <div className="mx-auto max-w-[920px] space-y-5">
          {/* 实时步骤进度条 */}
          {runningNow && (
            <div
              className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-acc-green/30 bg-surface px-4 py-3 text-[12.5px]"
              style={{ boxShadow: 'var(--cf-shadow)' }}
            >
              <div className="flex items-center gap-2 text-ink">
                <LoaderCircle size={14} className="shrink-0 animate-spin text-acc-green" />
                <span className="font-medium">正在执行新一轮</span>
                {liveStep?.stepId ? (
                  <>
                    <span className="text-ink-3">·</span>
                    <span className="rounded bg-slot px-2 py-0.5 font-mono text-[11.5px] text-ink">
                      {liveStep.stepId}
                    </span>
                    <span className="text-[12px] text-acc-green">{formatStepStatus(liveStep.status)}</span>
                  </>
                ) : (
                  <span className="text-[12px] text-ink-3">等待步骤回报…</span>
                )}
              </div>
              <span className="text-[11.5px] text-ink-3">完成后自动刷新成品</span>
            </div>
          )}

          {/* 漏跑与待关注处理横幅 */}
          {(inst.status === 'needs_attention' || (inst.missed_pending_count ?? 0) > 0) && (
            <div
              className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-acc-amber/35 bg-acc-amber/8 px-4 py-3"
              style={{ boxShadow: 'var(--cf-shadow)' }}
            >
              <div className="flex min-w-0 flex-1 items-start gap-2.5">
                <AlertCircle size={16} className="mt-0.5 shrink-0 text-acc-amber" />
                <div className="min-w-0">
                  <div className="text-[13px] font-semibold text-ink">
                    {(inst.missed_pending_count ?? 0) > 0
                      ? `离线期间漏跑 ${inst.missed_pending_count} 轮，等待确认处理方式`
                      : '当前任务需要人工关注'}
                  </div>
                  {inst.notice && (
                    <p className="mt-0.5 text-[12px] leading-relaxed text-ink-2">{inst.notice}</p>
                  )}
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                <PrimaryButton
                  variant="run"
                  disabled={Boolean(resolvingMissed) || runningNow}
                  onClick={() => void handleResolveMissed('catch_up_once')}
                >
                  {resolvingMissed === 'catch_up_once' ? (
                    <LoaderCircle size={12} className="animate-spin" />
                  ) : (
                    <Play size={11.5} fill="currentColor" />
                  )}
                  补跑一轮
                </PrimaryButton>
                <PrimaryButton
                  variant="outline"
                  disabled={Boolean(resolvingMissed)}
                  onClick={() => void handleResolveMissed('skip_to_next')}
                >
                  {resolvingMissed === 'skip_to_next' ? (
                    <LoaderCircle size={12} className="animate-spin" />
                  ) : null}
                  跳过等下次
                </PrimaryButton>
              </div>
            </div>
          )}

          {tab === 'outputs' ? (
            !activeRound ? (
              <div
                className="flex flex-col items-center justify-center rounded-2xl border border-line bg-surface px-6 py-20 text-center"
                style={{ boxShadow: 'var(--cf-shadow)' }}
              >
                <div className="text-[15px] font-semibold text-ink">尚未产出内容</div>
                <p className="mt-1.5 text-[12.5px] text-ink-3">
                  点击右上角「立即跑一轮」，生成的视频、图文和报告会直接展示在这里。
                </p>
                <PrimaryButton variant="run" disabled={runningNow} onClick={() => onWake(inst)} className="mt-4 px-4">
                  <Play size={12} fill="currentColor" />
                  立即跑一轮
                </PrimaryButton>
              </div>
            ) : (
              <>
                {/* 轮次标题卡 */}
                <div
                  className="rounded-xl border border-line bg-surface px-5 py-4"
                  style={{ boxShadow: 'var(--cf-shadow)' }}
                >
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2 text-[11.5px] text-ink-3">
                        <span
                          className={cx(
                            'inline-flex items-center gap-1 rounded-md border px-2 py-0.5 font-medium',
                            activeRound.status === 'succeeded'
                              ? 'border-line bg-slot text-ink'
                              : 'border-acc-red/30 bg-acc-red/8 text-acc-red',
                          )}
                        >
                          {activeRound.status === 'succeeded' ? <Check size={11} className="text-acc-green" /> : <AlertCircle size={11} />}
                          {activeRound.status === 'succeeded' ? '执行成功' : '执行异常'}
                        </span>
                        <span className="font-mono tabular-nums">
                          {formatEpochShort(activeRound.timestamp_epoch ?? activeRound.epoch)}
                        </span>
                        {activeRound.duration_ms ? (
                          <>
                            <span className="opacity-40">·</span>
                            <span className="font-mono tabular-nums">{formatDurationMs(activeRound.duration_ms)}</span>
                          </>
                        ) : null}
                      </div>
                      <h2 className="mt-2 text-[17px] leading-snug font-semibold text-ink">
                        {parsedOutputs.headline}
                      </h2>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      {vaultInfo && onOpenVault && (
                        <button
                          type="button"
                          onClick={() =>
                            onOpenVault({
                              cardId: inst.card_id,
                              vaultId: vaultInfo.vault_id,
                              title: stripDbSuffix(vaultInfo.vault_title, vaultInfo.db_name),
                              dbName: vaultInfo.db_name,
                            })
                          }
                          className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-line bg-slot px-3 text-[12px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                        >
                          <Database size={12.5} />
                          挑料仓（{vaultInfo.main_rows}）
                        </button>
                      )}
                      {activeRound.record_path && (
                        <button
                          type="button"
                          onClick={() => void openRecordPreview(activeRound.record_path!)}
                          className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-line bg-slot px-3 text-[12px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                        >
                          存证记录
                          <ExternalLink size={12} />
                        </button>
                      )}
                    </div>
                  </div>

                  {activeRound.error_message && (
                    <div className="mt-3 rounded-lg border border-acc-red/30 bg-acc-red/8 px-3.5 py-2.5 text-[12.5px] text-acc-red">
                      {activeRound.error_message}
                    </div>
                  )}
                </div>

                {/* 本轮真实内容直出：结构化热点卡片 + 数据仓实抓情报与实拍证据 */}
                <RoundEvidenceFeed
                  cardId={inst.card_id}
                  hasDatastore={cardHasDatastore}
                  activeRound={activeRound}
                  collections={mergedCollections}
                  onOpenLightbox={onOpenLightbox}
                  onToast={onToast}
                />

                {/* 视频成片 */}
                {parsedOutputs.videos.length > 0 && (
                  <section
                    className="space-y-3 rounded-xl border border-line bg-surface p-5"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    <div className="flex items-center gap-2 text-[13px] font-semibold text-ink">
                      <Film size={15} className="text-ink-2" />
                      视频成品（{parsedOutputs.videos.length}）
                    </div>
                    <div className="space-y-3">
                      {parsedOutputs.videos.map((v, i) => (
                        <div key={i} className="overflow-hidden rounded-lg border border-line bg-black">
                          <video
                            src={toMediaUrl(v.path)}
                            controls
                            playsInline
                            preload="metadata"
                            className="max-h-[420px] w-full object-contain"
                          />
                          <div className="flex items-center justify-between border-t border-line bg-slot px-3.5 py-2 text-[12px]">
                            <span className="truncate font-medium text-ink">{v.label}</span>
                            <button
                              type="button"
                              onClick={() => void openExternalPath(v.path)}
                              className="inline-flex items-center gap-1 text-ink-3 hover:text-ink"
                            >
                              系统打开 <ExternalLink size={11.5} />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </section>
                )}

                {/* 图片画廊 */}
                {parsedOutputs.images.length > 0 && (
                  <section
                    className="space-y-3 rounded-xl border border-line bg-surface p-5"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    <div className="flex items-center gap-2 text-[13px] font-semibold text-ink">
                      <ImageIcon size={15} className="text-ink-2" />
                      画面与封面（{parsedOutputs.images.length}，点击放大）
                    </div>
                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
                      {parsedOutputs.images.map((im, i) => (
                        <button
                          key={i}
                          type="button"
                          onClick={() => onOpenLightbox(im.label, im.path)}
                          className="group overflow-hidden rounded-lg border border-line bg-slot text-left transition-colors hover:border-line-hover"
                        >
                          <div className="aspect-video overflow-hidden bg-recess">
                            <img
                              src={toMediaUrl(im.path)}
                              alt={im.label}
                              className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                              loading="lazy"
                            />
                          </div>
                          <div className="truncate px-2.5 py-2 text-[12px] text-ink-2">{im.label}</div>
                        </button>
                      ))}
                    </div>
                  </section>
                )}

                {/* 音频 */}
                {parsedOutputs.audios.length > 0 && (
                  <section
                    className="space-y-2.5 rounded-xl border border-line bg-surface p-5"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    <div className="flex items-center gap-2 text-[13px] font-semibold text-ink">
                      <Music size={15} className="text-ink-2" />
                      音频成品（{parsedOutputs.audios.length}）
                    </div>
                    {parsedOutputs.audios.map((a, i) => (
                      <div key={i} className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-line-soft bg-slot px-3.5 py-2.5">
                        <span className="text-[12.5px] font-medium text-ink">{a.label}</span>
                        <audio src={toMediaUrl(a.path)} controls preload="metadata" className="h-8 max-w-full" />
                      </div>
                    ))}
                  </section>
                )}

                {/* 文档正文 */}
                {parsedOutputs.docs.length > 0 && (
                  <section
                    className="space-y-3 rounded-xl border border-line bg-surface p-5"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2 text-[13px] font-semibold text-ink">
                        <FileText size={15} className="text-ink-2" />
                        文稿与字幕（{parsedOutputs.docs.length}）
                      </div>
                      {activeDocPath && (
                        <button
                          type="button"
                          onClick={() => void openExternalPath(activeDocPath)}
                          className="inline-flex items-center gap-1 text-[12px] text-ink-3 hover:text-ink"
                        >
                          外部打开 <ExternalLink size={11.5} />
                        </button>
                      )}
                    </div>
                    {parsedOutputs.docs.length > 1 && (
                      <div className="flex flex-wrap gap-1.5">
                        {parsedOutputs.docs.map((d) => (
                          <button
                            key={d.path}
                            type="button"
                            onClick={() => setActiveDocPath(d.path)}
                            className={cx(
                              'rounded-md border px-2.5 py-1 text-[12px] transition-colors',
                              activeDocPath === d.path
                                ? 'border-strong bg-slot font-medium text-ink'
                                : 'border-line bg-surface text-ink-2 hover:border-line-hover',
                            )}
                          >
                            {d.label}
                          </button>
                        ))}
                      </div>
                    )}
                    <div className="rounded-lg border border-line-soft bg-slot/50 p-4">
                      {docLoading ? (
                        <div className="flex items-center gap-2 text-[12.5px] text-ink-3">
                          <LoaderCircle size={14} className="animate-spin" />
                          正在读取文档…
                        </div>
                      ) : activeDocPath.toLowerCase().endsWith('.json') ? (
                        <HumanDataView value={docBody} onOpenImage={onOpenLightbox} />
                      ) : (
                        <HumanMarkdown text={docBody || '文档内容为空。'} />
                      )}
                    </div>
                  </section>
                )}

                {/* 摘要指标（紧凑卡片排布，过滤已展示的顶栏主摘要） */}
                {parsedOutputs.scalars.filter((sc) => sc.value !== parsedOutputs.headline).length > 0 && (
                  <section
                    className="space-y-2.5 rounded-xl border border-line bg-surface p-5"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    <div className="text-[13px] font-semibold text-ink">本轮关键指标</div>
                    <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                      {parsedOutputs.scalars
                        .filter((sc) => sc.value !== parsedOutputs.headline)
                        .map((sc, i) => (
                          <div key={i} className="rounded-lg border border-line-soft bg-slot px-3 py-2">
                            <div className="truncate text-[11px] text-ink-3">{sc.label}</div>
                            <div
                              title={sc.value}
                              className="mt-0.5 truncate font-mono text-[13px] font-medium text-ink tabular-nums"
                            >
                              {sc.value}
                            </div>
                          </div>
                        ))}
                    </div>
                  </section>
                )}

                {/* 结构化对象产出（如有） */}
                {parsedOutputs.objects.map((obj, oi) => (
                  <section
                    key={`${obj.label}-${oi}`}
                    className="space-y-2.5 rounded-xl border border-line bg-surface p-5"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    <div className="text-[13px] font-semibold text-ink">{obj.label}</div>
                    <HumanDataView value={obj.value} onOpenImage={onOpenLightbox} />
                  </section>
                ))}
              </>
            )
          ) : tab === 'settings' ? (
            <>
              <section
                className="space-y-4 rounded-xl border border-line bg-surface p-5"
                style={{ boxShadow: 'var(--cf-shadow)' }}
              >
                <div className="flex items-center justify-between">
                  <div>
                    <h2 className="text-[14px] font-semibold text-ink">任务选项（修改后下轮自动生效）</h2>
                    <p className="mt-0.5 text-[12px] text-ink-3">所有选项均使用中文直白描述，保存支持零停机热更新。</p>
                  </div>
                  {inst.has_pending_hot_update && (
                    <span className="rounded-md border border-acc-amber/30 bg-acc-amber/10 px-2 py-0.5 text-[11.5px] font-medium text-acc-amber">
                      有待生效的新设置
                    </span>
                  )}
                </div>

                {card?.presets && card.presets.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5 border-b border-line-soft pb-3.5">
                    <span className="mr-1 text-[11.5px] font-medium text-ink-3">快捷预设</span>
                    {card.presets.map((preset) => (
                      <button
                        key={preset.id}
                        type="button"
                        onClick={() => {
                          if (!preset.inputs) return
                          setInputsDraft((prev) => filterDeclaredInputs({ ...prev, ...preset.inputs }, card))
                          onToast(`已填入预设「${preset.name}」，点击下方保存生效`, 'info')
                        }}
                        title={preset.description || preset.name}
                        className="inline-flex h-7 items-center gap-1 rounded-md border border-line bg-slot px-2.5 text-[12px] text-ink-2 transition-colors hover:border-line-hover hover:bg-surface hover:text-ink"
                      >
                        <span>{preset.name}</span>
                        {(preset.is_default || card.default_preset_id === preset.id) && (
                          <span className="text-[10px] text-ink-3">默认</span>
                        )}
                      </button>
                    ))}
                  </div>
                )}

                <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2">
                  {(card?.inputs ?? []).map((inp) => {
                    const val = inputsDraft[inp.key] ?? inp.default ?? ''
                    const metaHelp =
                      card?.input_meta?.[inp.key]?.description || card?.input_meta?.[inp.key]?.help
                    return (
                      <div key={inp.key} className="space-y-1.5">
                        <label className="block text-[12px] font-medium text-ink-2">
                          {shortenInputLabel(inp.label)}
                        </label>
                        {inp.choices && inp.choices.length > 0 ? (
                          <select
                            value={val}
                            onChange={(e) => setInputsDraft((p) => ({ ...p, [inp.key]: e.target.value }))}
                            className="h-9 w-full rounded-lg border border-line bg-slot px-3 text-[13px] text-ink focus:border-strong focus:outline-none"
                          >
                            {inp.choices.map((ch) => (
                              <option key={ch} value={ch}>
                                {choiceDisplayLabel(card, inp.key, ch)}
                              </option>
                            ))}
                          </select>
                        ) : (
                          <input
                            value={val}
                            maxLength={inp.max_chars || 512}
                            onChange={(e) => setInputsDraft((p) => ({ ...p, [inp.key]: e.target.value }))}
                            className="h-9 w-full rounded-lg border border-line bg-slot px-3 text-[13px] text-ink focus:border-strong focus:outline-none"
                          />
                        )}
                        {metaHelp && <p className="text-[11px] leading-snug text-ink-3">{metaHelp}</p>}
                      </div>
                    )
                  })}
                </div>
              </section>

              <section
                className="space-y-4 rounded-xl border border-line bg-surface p-5"
                style={{ boxShadow: 'var(--cf-shadow)' }}
              >
                <h2 className="text-[14px] font-semibold text-ink">定时运行计划与联动</h2>
                <div className="flex flex-wrap gap-2">
                  {([
                    ['manual', '仅手动运行'],
                    ['interval', '按间隔自动跑'],
                    ['daily_at', '每天定时跑'],
                  ] as const).map(([k, lbl]) => (
                    <button
                      key={k}
                      type="button"
                      onClick={() => setTriggerKind(k)}
                      className={cx(
                        'h-8 rounded-lg border px-3.5 text-[12.5px] font-medium transition-colors',
                        triggerKind === k
                          ? 'border-cta bg-cta text-cta-fg'
                          : 'border-line bg-slot text-ink-2 hover:border-line-hover hover:text-ink',
                      )}
                    >
                      {lbl}
                    </button>
                  ))}
                </div>

                {triggerKind === 'interval' && (
                  <div className="flex items-center gap-2 text-[13px] text-ink-2">
                    <span>每隔</span>
                    <input
                      type="number"
                      min={1}
                      value={intervalMins}
                      onChange={(e) => setIntervalMins(e.target.value)}
                      className="h-8 w-24 rounded-lg border border-line bg-slot px-2.5 text-center font-mono text-ink focus:border-strong focus:outline-none"
                    />
                    <span>分钟自动执行一轮</span>
                  </div>
                )}

                {triggerKind === 'daily_at' && (
                  <div className="flex items-center gap-2 text-[13px] text-ink-2">
                    <span>每天</span>
                    <input
                      type="time"
                      value={dailyTime}
                      onChange={(e) => setDailyTime(e.target.value)}
                      className="h-8 rounded-lg border border-line bg-slot px-2.5 font-mono text-ink focus:border-strong focus:outline-none"
                    />
                    <span>自动执行一轮</span>
                  </div>
                )}

                <div className="grid grid-cols-1 gap-3.5 border-t border-line-soft pt-4 md:grid-cols-2">
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <label className="text-[12px] font-medium text-ink-2">限时自动停机（小时）</label>
                      {inst.watchdog?.auto_pause_at_epoch ? (
                        <button
                          type="button"
                          onClick={() => {
                            setRunForHours('0')
                            setRunForTouched(true)
                          }}
                          className="text-[11px] text-acc-amber hover:underline"
                        >
                          当前 {formatEpochShort(inst.watchdog.auto_pause_at_epoch)}（{formatCountdownShort(inst.watchdog.auto_pause_at_epoch)}）· 清除
                        </button>
                      ) : null}
                    </div>
                    <input
                      type="number"
                      min={0}
                      step="0.5"
                      value={runForHours}
                      onChange={(e) => {
                        setRunForHours(e.target.value)
                        setRunForTouched(true)
                      }}
                      placeholder={inst.watchdog?.auto_pause_at_epoch ? '留空保持当前，填 0 取消' : '留空不限，如 8'}
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>

                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">定量轮数上限（0=不限）</label>
                    <input
                      type="number"
                      min={0}
                      value={maxRounds}
                      onChange={(e) => setMaxRounds(e.target.value)}
                      placeholder="留空不限，如 12"
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>

                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">收官 / 达标后联动唤醒下游任务</label>
                    <select
                      value={handoffTargetId}
                      onChange={(e) => setHandoffTargetId(e.target.value)}
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    >
                      <option value="">不联动其他任务</option>
                      {otherInstances.map((other) => (
                        <option key={other.id} value={other.id}>
                          {other.name}（{other.card_id}）
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">24h 新料达标自动唤醒阈值（条）</label>
                    <input
                      type="number"
                      min={0}
                      value={freshWakeCount}
                      onChange={(e) => setFreshWakeCount(e.target.value)}
                      placeholder="0 或留空表示关闭"
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>
                </div>

                <div className="flex items-center justify-end gap-2 border-t border-line-soft pt-4">
                  <PrimaryButton variant="run" disabled={savingSettings} onClick={() => void handleSaveSettings()}>
                    {savingSettings ? <LoaderCircle size={13} className="animate-spin" /> : <Save size={13} />}
                    {savingSettings ? '保存中…' : '保存参数与计划'}
                  </PrimaryButton>
                </div>
              </section>

              {/* 看门狗、自动复盘与单任务预算 */}
              <section
                className="space-y-4 rounded-xl border border-line bg-surface p-5"
                style={{ boxShadow: 'var(--cf-shadow)' }}
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-3">
                    <div>
                      <h2 className="flex items-center gap-1.5 text-[14px] font-semibold text-ink">
                        <ShieldCheck size={15} className="text-ink-2" />
                        看门狗巡检与单任务预算
                      </h2>
                      <p className="mt-0.5 text-[12px] text-ink-3">
                        0 Token 软异常检测、定期复盘沉淀与单任务日消耗护栏
                      </p>
                    </div>
                  </div>
                  <div className="flex items-center gap-3">
                    <label className="flex items-center gap-2 text-[12px] text-ink-2">
                      <span>看门狗</span>
                      <Switch
                        on={watchdogEnabled}
                        onChange={setWatchdogEnabled}
                        label="启用看门狗"
                      />
                    </label>
                    <PrimaryButton
                      variant="outline"
                      disabled={reflectingNow}
                      onClick={() => void handleRunReflection()}
                    >
                      {reflectingNow ? (
                        <LoaderCircle size={12.5} className="animate-spin" />
                      ) : (
                        <Sparkles size={12.5} />
                      )}
                      {reflectingNow ? '复盘中…' : '立即复盘'}
                    </PrimaryButton>
                  </div>
                </div>

                {lastReflectionSummary && (
                  <div className="rounded-lg border border-line-soft bg-slot/70 px-3.5 py-2.5 text-[12px] leading-relaxed text-ink-2">
                    <span className="font-medium text-ink">最近复盘：</span>
                    {lastReflectionSummary}
                  </div>
                )}

                {detail.usage_summary && (
                  <div className="flex flex-wrap items-center gap-3 rounded-lg border border-line-soft bg-slot/50 px-3.5 py-2 text-[12px] text-ink-2 tabular-nums">
                    <span>今日已用 {formatTokens(detail.usage_summary.today_tokens)}</span>
                    <span className="opacity-35">·</span>
                    <span>估算 {formatUsd(detail.usage_summary.today_cost_usd)}</span>
                    <span className="opacity-35">·</span>
                    <span>今日 {detail.usage_summary.today_rounds ?? 0} 轮</span>
                    {typeof detail.usage_summary.pct_used === 'number' && detail.usage_summary.pct_used > 0 && (
                      <>
                        <span className="opacity-35">·</span>
                        <span
                          className={cx(
                            'font-medium',
                            detail.usage_summary.alert_level === 'critical'
                              ? 'text-acc-red'
                              : detail.usage_summary.alert_level === 'warn'
                                ? 'text-acc-amber'
                                : 'text-ink-2',
                          )}
                        >
                          预算占比 {Math.round(detail.usage_summary.pct_used)}%
                        </span>
                      </>
                    )}
                  </div>
                )}

                <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2">
                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">
                      连续空产出告警阈值（轮，0=关闭）
                    </label>
                    <input
                      type="number"
                      min={0}
                      max={20}
                      value={emptyStreak}
                      onChange={(e) => setEmptyStreak(e.target.value)}
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>
                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">
                      每 N 轮自动复盘（0=关闭）
                    </label>
                    <input
                      type="number"
                      min={0}
                      max={200}
                      value={reflectEvery}
                      onChange={(e) => setReflectEvery(e.target.value)}
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>
                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">
                      本任务日 Token 上限（0=不限）
                    </label>
                    <input
                      type="number"
                      min={0}
                      value={instDailyTokens}
                      onChange={(e) => setInstDailyTokens(e.target.value)}
                      placeholder="0 或留空表示不限"
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>
                  <div className="space-y-1.5">
                    <label className="block text-[12px] font-medium text-ink-2">
                      本任务日费用上限 USD（0=不限）
                    </label>
                    <input
                      type="number"
                      min={0}
                      step="0.5"
                      value={instDailyUsd}
                      onChange={(e) => setInstDailyUsd(e.target.value)}
                      placeholder="0 或留空表示不限"
                      className="h-9 w-full rounded-lg border border-line bg-slot px-3 font-mono text-[12.5px] text-ink focus:border-strong focus:outline-none"
                    />
                  </div>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line-soft pt-4">
                  <label className="flex cursor-pointer items-center gap-2 text-[12.5px] text-ink-2">
                    <input
                      type="checkbox"
                      checked={instPauseOnLimit}
                      onChange={(e) => setInstPauseOnLimit(e.target.checked)}
                      className="h-4 w-4 rounded accent-[#1b6e50]"
                    />
                    达到本任务预算红线后，当前轮完成自动软暂停
                  </label>
                  <PrimaryButton variant="mono" disabled={savingWatchdog} onClick={() => void handleSaveWatchdog()}>
                    {savingWatchdog ? <LoaderCircle size={13} className="animate-spin" /> : <Save size={13} />}
                    {savingWatchdog ? '保存中…' : '保存看门狗与预算'}
                  </PrimaryButton>
                </div>
              </section>

              {/* 版本与危险操作 */}
              <section
                className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-line bg-surface p-5"
                style={{ boxShadow: 'var(--cf-shadow)' }}
              >
                <div className="space-y-1">
                  <div className="text-[13px] font-semibold text-ink">卡带版本与任务管理</div>
                  <div className="text-[12px] text-ink-3">
                    当前版本：{release?.current_rev || '默认直连'}
                    {release?.canary_status ? ` · 状态 ${release.canary_status}` : ''}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  {release?.previous_rev && (
                    <PrimaryButton variant="outline" disabled={rollingBack} onClick={() => void handleRollback()}>
                      <RotateCcw size={13} />
                      {rollingBack ? '回滚中…' : '回滚上一版'}
                    </PrimaryButton>
                  )}
                  {confirmDelete ? (
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        onClick={() => setConfirmDelete(false)}
                        className="h-8 rounded-lg border border-line px-3 text-[12px] text-ink-2 hover:bg-slot"
                      >
                        取消
                      </button>
                      <button
                        type="button"
                        onClick={() => onDelete(inst)}
                        className="h-8 rounded-lg bg-acc-red px-3 text-[12px] font-medium text-white hover:opacity-90"
                      >
                        确认删除
                      </button>
                    </div>
                  ) : (
                    <PrimaryButton variant="outline" onClick={() => setConfirmDelete(true)}>
                      <Trash2 size={13} />
                      删除任务
                    </PrimaryButton>
                  )}
                </div>
              </section>
            </>
          ) : (
            /* 运行记录 tab */
            <section
              className="space-y-4 rounded-xl border border-line bg-surface p-5"
              style={{ boxShadow: 'var(--cf-shadow)' }}
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="text-[14px] font-semibold text-ink">运行记录（{logs.length}）</h2>
                <div className="flex gap-1 rounded-md bg-recess p-0.5">
                  {([
                    ['all', '全部'],
                    ['round', '轮次'],
                    ['error', '异常'],
                  ] as const).map(([k, lbl]) => (
                    <button
                      key={k}
                      type="button"
                      onClick={() => setLogFilter(k)}
                      className={cx(
                        'h-6 rounded px-2.5 text-[11.5px] font-medium transition-colors',
                        logFilter === k ? 'bg-surface text-ink shadow-xs' : 'text-ink-3 hover:text-ink',
                      )}
                    >
                      {lbl}
                    </button>
                  ))}
                </div>
              </div>

              {logs.length === 0 ? (
                <div className="py-12 text-center text-[12.5px] text-ink-3">暂无匹配的运行记录。</div>
              ) : (
                <div className="space-y-1.5">
                  {logs.map((row, idx) => {
                    const msg = String(row.message ?? row.text ?? '')
                    const kind = String(row.kind ?? row.level ?? '').toLowerCase()
                    const isErr = kind.includes('err') || kind.includes('fail') || msg.includes('失败')
                    return (
                      <div
                        key={idx}
                        className="flex items-start gap-3 rounded-lg border border-line-soft bg-slot/60 px-3.5 py-2.5 text-[12.5px]"
                      >
                        <span
                          className={cx(
                            'mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full',
                            isErr ? 'bg-acc-red' : 'bg-ink-3/60',
                          )}
                        />
                        <span className="shrink-0 font-mono text-[11.5px] text-ink-3 tabular-nums">
                          {formatEpochShort(row.timestamp_epoch ?? row.epoch)}
                        </span>
                        <span className="min-w-0 flex-1 break-words text-ink">{msg}</span>
                      </div>
                    )
                  })}
                </div>
              )}
            </section>
          )}
        </div>
      </main>

      <Modal
        open={recordModalOpen}
        onClose={() => setRecordModalOpen(false)}
        width={820}
        title="本轮完整存证记录"
        subtitle={activeRound?.record_path || ''}
        footer={
          <PrimaryButton variant="mono" onClick={() => setRecordModalOpen(false)}>
            关闭
          </PrimaryButton>
        }
      >
        <div className="max-h-[68vh] overflow-auto p-5">
          {recordModalLoading ? (
            <div className="flex items-center justify-center gap-2 py-12 text-[13px] text-ink-3">
              <LoaderCircle size={15} className="animate-spin" />
              正在加载存证记录…
            </div>
          ) : (
            <HumanDataView value={recordModalBody} onOpenImage={onOpenLightbox} />
          )}
        </div>
      </Modal>
    </div>
  )
}
