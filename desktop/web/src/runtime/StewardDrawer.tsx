import { useEffect, useRef, useState } from 'react'
import { AlertCircle, ArrowUp, Bot, Check, LoaderCircle, X } from 'lucide-react'
import { desktopRequest } from '../bridge/relayClient'
import { HumanMarkdown } from '../design/HumanDataView'
import { IconButton, PrimaryButton, cx } from '../design/Primitives'
import {
  formatProposalAction,
  type PendingProposal,
  type StewardBriefing,
  type StewardMessage,
} from './types'

export default function StewardDrawer({
  open,
  onClose,
  instanceId,
  instanceName,
  onDataChanged,
  onToast,
}: {
  open: boolean
  onClose: () => void
  instanceId: string | null
  instanceName?: string
  onDataChanged: () => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [messages, setMessages] = useState<StewardMessage[]>([])
  const [proposals, setProposals] = useState<PendingProposal[]>([])
  const [briefing, setBriefing] = useState<StewardBriefing | null>(null)
  const [text, setText] = useState('')
  const [busy, setBusy] = useState(false)
  const scrollRef = useRef<HTMLDivElement>(null)

  const loadState = async () => {
    try {
      if (instanceId) {
        const res = await desktopRequest<Record<string, unknown>>({
          op: 'steward_history',
          instance_id: instanceId,
        })
        const st = (res.steward_state as Record<string, unknown>) ?? res
        const msgs = Array.isArray(st.messages)
          ? (st.messages as StewardMessage[])
          : Array.isArray(st.history)
            ? (st.history as StewardMessage[])
            : []
        setMessages(msgs)
        const props = Array.isArray(st.pending_proposals) ? (st.pending_proposals as PendingProposal[]) : []
        setProposals(props.filter((p) => !p.status || p.status === 'pending'))
        const br = (res.latest_briefing ?? st.latest_briefing) as StewardBriefing | null | undefined
        setBriefing(br && !br.acknowledged ? br : null)
      } else {
        const res = await desktopRequest<Record<string, unknown>>({ op: 'fleet_overview' })
        const fst = (res.fleet_state as Record<string, unknown>) ?? {}
        const msgs = Array.isArray(fst.messages)
          ? (fst.messages as StewardMessage[])
          : Array.isArray(fst.history)
            ? (fst.history as StewardMessage[])
            : []
        setMessages(msgs)
        const props = Array.isArray(fst.pending_proposals) ? (fst.pending_proposals as PendingProposal[]) : []
        setProposals(props.filter((p) => !p.status || p.status === 'pending'))
        setBriefing(null)
      }
    } catch {
      // 保持当前视图即可
    }
  }

  useEffect(() => {
    if (open) void loadState()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, instanceId])

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: scrollRef.current.scrollHeight, behavior: 'smooth' })
  }, [messages.length, proposals.length, busy])

  const send = async (override?: string) => {
    const body = (override ?? text).trim()
    if (!body || busy) return
    setText('')
    setBusy(true)
    setMessages((prev) => [...prev, { role: 'user', text: body }])

    try {
      if (instanceId) {
        await desktopRequest({
          op: 'steward_ask',
          instance_id: instanceId,
          message: body,
          confirm_policy: 'confirm_high_risk',
        })
      } else {
        await desktopRequest({
          op: 'fleet_ask',
          message: body,
          confirm_policy: 'confirm_high_risk',
        })
      }
      await loadState()
      onDataChanged()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '管家暂时无法响应', 'warn')
    } finally {
      setBusy(false)
    }
  }

  const handleProposal = async (prop: PendingProposal, decision: 'confirm' | 'reject') => {
    const pid = prop.proposal_id || prop.id || ''
    if (!pid) return
    try {
      await desktopRequest({
        op: 'steward_confirm_proposal',
        scope: instanceId ? 'instance' : 'fleet',
        instance_id: instanceId || null,
        proposal_id: pid,
        decision,
      })
      onToast(decision === 'confirm' ? '已执行管家建议' : '已拒绝该建议', 'ok')
      await loadState()
      onDataChanged()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '确认操作失败', 'warn')
      await loadState()
    }
  }

  const quickPrompts = instanceId
    ? ['检查本任务最近运行状态', '把定时频率调慢一点', '暂停这个任务']
    : ['巡检全部任务状态', '哪些任务需要处理', '汇总今日消耗情况']

  return (
    <aside
      className={cx(
        'relative shrink-0 overflow-hidden bg-chrome transition-[width] duration-220 ease-[cubic-bezier(.2,.8,.2,1)]',
        open ? 'w-[372px] border-l border-line' : 'w-0',
      )}
      aria-hidden={!open}
    >
      <div className="flex h-full w-[372px] flex-col">
        <div className="flex h-[54px] shrink-0 items-center justify-between border-b border-line-soft px-4">
          <div className="flex min-w-0 items-center gap-2">
            <Bot size={15} className="shrink-0 text-ink" />
            <div className="min-w-0">
              <div className="truncate text-[13.5px] font-semibold text-ink">
                {instanceId ? '本任务管家' : '总管助手'}
              </div>
              <div className="truncate text-[11px] text-ink-3">
                {instanceId ? instanceName || '管理当前任务' : '统筹全部运行中的任务'}
              </div>
            </div>
          </div>
          <IconButton title="收起 (Ctrl+J)" onClick={onClose}>
            <X size={15} />
          </IconButton>
        </div>

        <div ref={scrollRef} className="min-h-0 flex-1 space-y-3 overflow-auto p-4">
          {briefing && instanceId && (
            <div className="rounded-xl border border-acc-amber/35 bg-acc-amber/8 p-3.5">
              <div className="flex items-center justify-between gap-2">
                <span className="flex items-center gap-1.5 text-[12px] font-semibold text-acc-amber">
                  <AlertCircle size={13.5} />
                  值班简报
                </span>
                {briefing.severity && (
                  <span className="rounded border border-acc-amber/30 bg-surface/70 px-1.5 py-0.5 text-[10.5px] font-medium text-acc-amber">
                    {briefing.severity}
                  </span>
                )}
              </div>
              <p className="mt-1.5 text-[12.5px] leading-relaxed text-ink">
                {briefing.summary || briefing.reason || '检测到需要关注的事项'}
              </p>
              {briefing.recommended_action && (
                <p className="mt-1.5 text-[12px] leading-relaxed text-ink-2">
                  建议：{briefing.recommended_action}
                </p>
              )}
              <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                {Array.isArray(briefing.suggested_quick_actions) &&
                  briefing.suggested_quick_actions.map((qa, idx) => (
                    <button
                      key={`${qa.label}-${idx}`}
                      type="button"
                      disabled={busy || !qa.prompt}
                      onClick={() => void send(qa.prompt)}
                      className="inline-flex h-7 items-center rounded-md border border-line bg-surface px-2.5 text-[11.5px] font-medium text-ink transition-colors hover:border-line-hover hover:bg-slot disabled:opacity-45"
                    >
                      {qa.label}
                    </button>
                  ))}
                <button
                  type="button"
                  onClick={async () => {
                    await desktopRequest({ op: 'steward_ack_briefing', instance_id: instanceId }).catch(() => {})
                    setBriefing(null)
                    onDataChanged()
                  }}
                  className="inline-flex h-7 items-center gap-1 rounded-md border border-line bg-surface px-2.5 text-[11.5px] font-medium text-ink-2 transition-colors hover:bg-slot hover:text-ink"
                >
                  <Check size={12} />
                  知道了
                </button>
              </div>
            </div>
          )}

          {messages.length === 0 && !briefing && (
            <div className="space-y-3">
              <div className="rounded-xl border border-line bg-slot p-3.5 text-[12.5px] leading-relaxed text-ink-2">
                {instanceId
                  ? '直接说你想怎么管这个任务，比如暂停、改频率、排查报错，管家会在改前先请你确认。'
                  : '用大白话吩咐我巡检任务、暂停异常实例或汇总用量，我会先核实再执行。'}
              </div>
              <div className="space-y-1.5">
                {quickPrompts.map((q) => (
                  <button
                    key={q}
                    type="button"
                    onClick={() => void send(q)}
                    className="block w-full rounded-lg border border-line bg-surface px-3 py-2 text-left text-[12.5px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                  >
                    {q}
                  </button>
                ))}
              </div>
            </div>
          )}

          {messages.map((m, i) => {
            const isUser = m.role === 'user'
            const content = String(m.text ?? m.content ?? m.message ?? '')
            return (
              <div key={i} className={cx('flex flex-col', isUser ? 'items-end' : 'items-start')}>
                {isUser ? (
                  <div className="max-w-[85%] rounded-xl rounded-tr-sm bg-cta px-3.5 py-2 text-[12.5px] leading-relaxed text-cta-fg">
                    {content}
                  </div>
                ) : (
                  <div className="w-full rounded-xl rounded-tl-sm border border-line bg-surface px-3.5 py-2.5">
                    <HumanMarkdown text={content} />
                  </div>
                )}
              </div>
            )
          })}

          {proposals.map((p, i) => {
            const summaryText =
              p.summary || p.description || formatProposalAction(p.action) || '确认后将自动执行此项变更。'
            const isHighRisk = p.risk_level === 'high'
            const diffLines = Array.isArray(p.diff_lines) ? p.diff_lines.filter(Boolean) : []
            return (
              <div key={p.proposal_id || p.id || i} className="rounded-xl border border-line-hover bg-slot p-3.5">
                <div className="flex items-start justify-between gap-2">
                  <div className="text-[12px] font-semibold text-ink">{p.title || '待你确认的操作'}</div>
                  {p.risk_level && (
                    <span
                      className={cx(
                        'shrink-0 rounded border px-1.5 py-0.5 text-[10.5px] font-medium',
                        isHighRisk
                          ? 'border-acc-amber/35 bg-acc-amber/10 text-acc-amber'
                          : 'border-line bg-surface text-ink-3',
                      )}
                    >
                      {isHighRisk ? '高风险' : p.risk_level === 'low' ? '低风险' : p.risk_level}
                    </span>
                  )}
                </div>
                <p className="mt-1 break-words text-[12px] leading-relaxed text-ink-2">{summaryText}</p>
                {diffLines.length > 0 && (
                  <div className="mt-2 space-y-1 rounded-lg border border-line-soft bg-surface/80 px-2.5 py-2 font-mono text-[11px] leading-relaxed text-ink-2">
                    {diffLines.map((line, idx) => (
                      <div key={idx} className="break-words">
                        {line}
                      </div>
                    ))}
                  </div>
                )}
                <div className="mt-3 flex gap-2">
                  <PrimaryButton variant="mono" onClick={() => void handleProposal(p, 'confirm')}>
                    <Check size={12} />
                    确认执行
                  </PrimaryButton>
                  <PrimaryButton variant="outline" onClick={() => void handleProposal(p, 'reject')}>
                    取消
                  </PrimaryButton>
                </div>
              </div>
            )
          })}

          {busy && (
            <div className="flex items-center gap-2 text-[12px] text-ink-3">
              <LoaderCircle size={13} className="animate-spin" />
              管家正在处理…
            </div>
          )}
        </div>

        <div className="shrink-0 border-t border-line-soft p-3">
          <div className="flex items-end gap-2 rounded-xl border border-line bg-slot p-2 focus-within:border-strong">
            <textarea
              rows={2}
              value={text}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault()
                  void send()
                }
              }}
              placeholder="对管家说一句话… (Enter 发送)"
              className="max-h-24 min-h-[38px] flex-1 resize-none bg-transparent px-1 text-[12.5px] leading-relaxed text-ink placeholder:text-ink-3 focus:outline-none"
            />
            <button
              type="button"
              disabled={!text.trim() || busy}
              onClick={() => void send()}
              className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-cta text-cta-fg transition-opacity hover:opacity-90 disabled:opacity-35"
              title="发送"
            >
              <ArrowUp size={14} />
            </button>
          </div>
        </div>
      </div>
    </aside>
  )
}
