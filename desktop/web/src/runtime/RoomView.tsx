import { useEffect, useMemo, useState } from 'react'
import {
  AlertCircle,
  Check,
  Clock,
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
  Trash2,
} from 'lucide-react'
import { toMediaUrl } from '../bridge/mediaUrl'
import { desktopRequest, openExternalPath, readLocalTextFile } from '../bridge/relayClient'
import { formatDurationMs, HumanDataView, HumanMarkdown } from '../design/HumanDataView'
import { PrimaryButton, cx } from '../design/Primitives'
import {
  choiceDisplayLabel,
  formatEpochShort,
  formatTriggerLabel,
  normalizeMemoryList,
  parseOutputsList,
  shortenInputLabel,
  statusInfo,
  type CatalogCard,
  type InstanceDetail,
  type InstanceView,
  type MemoryRound,
  type RoomTab,
} from './types'

export default function RoomView({
  detail,
  card,
  tab,
  runningNow,
  onRefresh,
  onToggle,
  onWake,
  onDelete,
  onOpenLightbox,
  onToast,
}: {
  detail: InstanceDetail
  card: CatalogCard | undefined
  tab: RoomTab
  runningNow: boolean
  onRefresh: () => void
  onToggle: (inst: InstanceView) => void
  onWake: (inst: InstanceView) => void
  onDelete: (inst: InstanceView) => void
  onOpenLightbox: (title: string, path: string) => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const inst = detail.instance
  const st = statusInfo(inst)
  const memory = useMemo(() => normalizeMemoryList(detail.memory), [detail.memory])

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

  useEffect(() => {
    setActiveDocPath(parsedOutputs.docs[0]?.path ?? '')
    setDocBody('')
  }, [parsedOutputs.docs, activeRound?.round_id])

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
  const [savingSettings, setSavingSettings] = useState(false)
  const [confirmDelete, setConfirmDelete] = useState(false)
  const [rollingBack, setRollingBack] = useState(false)

  useEffect(() => {
    setInputsDraft({ ...(inst.pending_inputs ?? inst.active_inputs ?? {}) })
    setTriggerKind(inst.trigger?.kind || 'manual')
    setIntervalMins(String(Math.max(1, Math.round((inst.trigger?.interval_secs ?? 3600) / 60))))
    setDailyTime(inst.trigger?.daily_time || '08:00')
    setConfirmDelete(false)
  }, [inst.id, inst.updated_at_epoch])

  const handleSaveSettings = async () => {
    setSavingSettings(true)
    try {
      await desktopRequest({
        op: 'instance_update_inputs',
        instance_id: inst.id,
        inputs: inputsDraft,
      })
      const mins = Math.max(1, Number(intervalMins) || 60)
      await desktopRequest({
        op: 'instance_update_trigger',
        instance_id: inst.id,
        trigger_kind: triggerKind,
        interval_secs: triggerKind === 'interval' ? mins * 60 : null,
        daily_time: triggerKind === 'daily_at' ? dailyTime : null,
        tz_offset_mins: -new Date().getTimezoneOffset(),
      })
      onToast('已保存参数与定时计划（若正在跑将在下轮生效）', 'ok')
      onRefresh()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '保存设置失败', 'warn')
    } finally {
      setSavingSettings(false)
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
                    {activeRound.record_path && (
                      <button
                        type="button"
                        onClick={() => void openExternalPath(activeRound.record_path!)}
                        className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-line bg-slot px-3 text-[12px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                      >
                        存证记录
                        <ExternalLink size={12} />
                      </button>
                    )}
                  </div>

                  {activeRound.error_message && (
                    <div className="mt-3 rounded-lg border border-acc-red/30 bg-acc-red/8 px-3.5 py-2.5 text-[12.5px] text-acc-red">
                      {activeRound.error_message}
                    </div>
                  )}
                </div>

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

                {/* 摘要指标 */}
                {parsedOutputs.scalars.length > 0 && (
                  <section
                    className="space-y-3 rounded-xl border border-line bg-surface p-5"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    <div className="text-[13px] font-semibold text-ink">本轮关键指标</div>
                    <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                      {parsedOutputs.scalars.map((sc, i) => (
                        <div key={i} className="rounded-lg border border-line-soft bg-slot px-3.5 py-2.5">
                          <div className="text-[11.5px] text-ink-3">{sc.label}</div>
                          <div className="mt-0.5 break-words text-[13px] text-ink">{sc.value}</div>
                        </div>
                      ))}
                    </div>
                  </section>
                )}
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

                <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2">
                  {(card?.inputs ?? []).map((inp) => {
                    const val = inputsDraft[inp.key] ?? inp.default ?? ''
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
                      </div>
                    )
                  })}
                </div>
              </section>

              <section
                className="space-y-4 rounded-xl border border-line bg-surface p-5"
                style={{ boxShadow: 'var(--cf-shadow)' }}
              >
                <h2 className="text-[14px] font-semibold text-ink">定时运行计划</h2>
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

                <div className="flex items-center justify-end gap-2 border-t border-line-soft pt-4">
                  <PrimaryButton variant="run" disabled={savingSettings} onClick={() => void handleSaveSettings()}>
                    {savingSettings ? <LoaderCircle size={13} className="animate-spin" /> : <Save size={13} />}
                    {savingSettings ? '保存中…' : '保存并生效'}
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
    </div>
  )
}
