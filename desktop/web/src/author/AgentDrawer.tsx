import { useCallback, useEffect, useRef, useState } from 'react'
import {
  ArrowUp,
  Bot,
  Check,
  ChevronDown,
  LoaderCircle,
  Plus,
  ShieldAlert,
  Square,
  Terminal,
  Wrench,
  X,
} from 'lucide-react'
import { desktopRequest, listenRelayEvent } from '../bridge/relayClient'
import { HumanDataView, HumanMarkdown } from '../design/HumanDataView'
import { Dropdown, IconButton, MenuItem, PrimaryButton, Segmented, cx } from '../design/Primitives'

export interface AgentInjectPrompt {
  key: number
  text: string
  refs: string[]
  pickedContext?: Record<string, unknown> | null
  autoSend: boolean
}

interface DriverItem {
  id: string
  name: string
  available: boolean
  supportsTerminal: boolean
  models: { id: string; label: string }[]
}

interface SessionItem {
  session_id: string
  title?: string
  driver_id?: string
  model?: string
}

interface AgentMsg {
  id: string
  role: 'user' | 'assistant' | 'system'
  text: string
  richCards?: Record<string, unknown>[]
  toolCalls?: { title: string; status: string }[]
  streaming?: boolean
}

interface PendingPermission {
  requestId: string
  title: string
  options: { id: string; label: string }[]
}

export default function AgentDrawer({
  open,
  onClose,
  cardId,
  activeStepId,
  latestTrialId,
  draftSnapshot,
  presetSnapshot,
  injectPrompt,
  onCardChanged,
  onToast,
}: {
  open: boolean
  onClose: () => void
  cardId: string
  activeStepId: string
  latestTrialId?: string
  draftSnapshot: Record<string, unknown> | null
  presetSnapshot: Record<string, unknown> | null
  injectPrompt: AgentInjectPrompt | null
  onCardChanged: () => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [mode, setMode] = useState<'agent' | 'cli'>('agent')
  const [drivers, setDrivers] = useState<DriverItem[]>([])
  const [activeDriver, setActiveDriver] = useState('cf-builtin')
  const [activeModel, setActiveModel] = useState('')
  const [sessions, setSessions] = useState<SessionItem[]>([])
  const [sessionId, setSessionId] = useState<string>('')
  const [messages, setMessages] = useState<AgentMsg[]>([])
  const [busy, setBusy] = useState(false)
  const [pendingPerm, setPendingPerm] = useState<PendingPermission | null>(null)
  const [cliPreview, setCliPreview] = useState('')
  const [text, setText] = useState('')
  const [refs, setRefs] = useState<string[]>([])
  const [pickedCtx, setPickedCtx] = useState<Record<string, unknown> | null>(null)
  const scrollRef = useRef<HTMLDivElement>(null)
  const sessionIdRef = useRef(sessionId)
  sessionIdRef.current = sessionId

  const parseBackendMessages = (rawList: unknown): AgentMsg[] => {
    if (!Array.isArray(rawList)) return []
    return rawList.map((m: Record<string, unknown>, i) => {
      const role = m.role === 'user' ? 'user' : m.role === 'system' ? 'system' : 'assistant'
      const body = String(m.text ?? m.content ?? m.markdown ?? '')
      const rich = Array.isArray(m.rich_cards)
        ? (m.rich_cards as Record<string, unknown>[])
        : m.rich_card && typeof m.rich_card === 'object'
          ? [m.rich_card as Record<string, unknown>]
          : undefined
      const tools = Array.isArray(m.tool_calls)
        ? (m.tool_calls as Record<string, unknown>[]).map((tc) => ({
            title: String(tc.title ?? tc.name ?? tc.tool ?? '工具调用'),
            status: String(tc.status ?? 'done'),
          }))
        : undefined
      return {
        id: String(m.id ?? `m-${i}`),
        role,
        text: body,
        richCards: rich,
        toolCalls: tools,
      }
    })
  }

  const refreshSessionsAndDrivers = useCallback(async () => {
    if (!cardId) return
    try {
      const [drvRes, sessRes] = await Promise.all([
        desktopRequest<Record<string, unknown>>({ op: 'agent_drivers_list' }),
        desktopRequest<Record<string, unknown>>({ op: 'agent_session_list', card_id: cardId }),
      ])

      const rawDrivers = Array.isArray(drvRes.drivers) ? (drvRes.drivers as Record<string, unknown>[]) : []
      const mappedDrivers: DriverItem[] = rawDrivers.map((d) => {
        const man = (d.manifest as Record<string, unknown>) ?? {}
        const rawModels = Array.isArray(d.models)
          ? (d.models as Record<string, unknown>[])
          : Array.isArray(man.models)
            ? (man.models as Record<string, unknown>[])
            : []
        return {
          id: String(man.id ?? d.id ?? 'cf-builtin'),
          name: String(man.name ?? man.id ?? d.id ?? 'AI 驱动'),
          available: d.available !== false,
          supportsTerminal: Boolean(man.supports_terminal),
          models: rawModels.map((m) => ({
            id: String(m.id ?? m.value ?? m),
            label: String(m.name ?? m.label ?? m.id ?? m),
          })),
        }
      })
      setDrivers(mappedDrivers)

      const recDrv = String(drvRes.recommended_driver_id || mappedDrivers[0]?.id || 'cf-builtin')
      const list = Array.isArray(sessRes.sessions) ? (sessRes.sessions as SessionItem[]) : []
      setSessions(list)
      const activeSid = String(sessRes.active_session_id || list[0]?.session_id || '')
      if (activeSid) {
        setSessionId(activeSid)
        const cur = list.find((s) => s.session_id === activeSid)
        if (cur?.driver_id) setActiveDriver(cur.driver_id)
        else setActiveDriver(recDrv)
        if (cur?.model) setActiveModel(cur.model)
        if (Array.isArray(sessRes.messages)) {
          setMessages(parseBackendMessages(sessRes.messages))
        } else {
          const readRes = await desktopRequest<Record<string, unknown>>({
            op: 'agent_session_read',
            session_id: activeSid,
            limit: 80,
          })
          setMessages(parseBackendMessages(readRes.messages))
        }
      } else {
        setActiveDriver(recDrv)
        setSessionId('')
        setMessages([])
      }
    } catch {
      // 静默降级（如纯浏览器预览模式）
    }
  }, [cardId])

  useEffect(() => {
    if (open && cardId) {
      void refreshSessionsAndDrivers()
    }
  }, [open, cardId, refreshSessionsAndDrivers])

  // 订阅真实后端流式推送事件 relay:agent_event
  useEffect(() => {
    let unlisten: (() => void) | null = null
    listenRelayEvent<Record<string, unknown>>('relay:agent_event', (ev) => {
      const evType = String(ev.type || ev.event || ev.kind || '')
      const evSid = String(ev.session_id || '')
      if (evSid && sessionIdRef.current && evSid !== sessionIdRef.current) return

      if (evType === 'message_delta') {
        const delta = String(ev.delta ?? ev.text ?? '')
        if (!delta) return
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant' && last.streaming) {
            return [...prev.slice(0, -1), { ...last, text: last.text + delta }]
          }
          return [...prev, { id: `stream-${Date.now()}`, role: 'assistant', text: delta, streaming: true }]
        })
      } else if (evType === 'tool_call_update') {
        const title = String(ev.title ?? ev.tool ?? ev.name ?? '执行工具')
        const status = String(ev.status ?? 'running')
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant' && last.streaming) {
            const tools = [...(last.toolCalls ?? [])]
            const idx = tools.findIndex((t) => t.title === title)
            if (idx >= 0) tools[idx] = { title, status }
            else tools.push({ title, status })
            return [...prev.slice(0, -1), { ...last, toolCalls: tools }]
          }
          return [
            ...prev,
            { id: `stream-${Date.now()}`, role: 'assistant', text: '', toolCalls: [{ title, status }], streaming: true },
          ]
        })
      } else if (evType === 'permission_requested') {
        const reqId = String(ev.request_id || '')
        const title = String(ev.title || ev.summary || 'AI 请求执行高权限操作，请确认')
        const opts = Array.isArray(ev.options)
          ? (ev.options as Record<string, unknown>[]).map((o) => ({
              id: String(o.option_id ?? o.id ?? ''),
              label: String(o.name ?? o.label ?? o.id ?? '确认'),
            }))
          : [
              { id: 'allow_once', label: '允许本次' },
              { id: 'reject', label: '拒绝' },
            ]
        setPendingPerm({ requestId: reqId, title, options: opts })
      } else if (evType === 'turn_completed' || evType === 'session_state_changed') {
        const st = String(ev.state || '')
        if (evType === 'turn_completed' || st === 'idle' || st === 'ready') {
          setBusy(false)
          setPendingPerm(null)
          if (sessionIdRef.current) {
            void desktopRequest<Record<string, unknown>>({
              op: 'agent_session_read',
              session_id: sessionIdRef.current,
              limit: 80,
            })
              .then((res) => setMessages(parseBackendMessages(res.messages)))
              .catch(() => {})
          }
          onCardChanged()
        }
      }
    }).then((fn) => {
      unlisten = fn
    })
    return () => {
      unlisten?.()
    }
  }, [onCardChanged])

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: scrollRef.current.scrollHeight, behavior: 'smooth' })
  }, [messages.length, busy, pendingPerm])

  const ensureSession = useCallback(async (): Promise<string> => {
    if (sessionIdRef.current) return sessionIdRef.current
    const started = await desktopRequest<Record<string, unknown>>({
      op: 'agent_session_start',
      card_id: cardId,
      active_step_id: activeStepId,
      driver_id: activeDriver || 'cf-builtin',
      permission_profile: 'card_dev',
    })
    const sess = (started.session as SessionItem | undefined) ?? { session_id: '' }
    if (!sess.session_id) throw new Error('未能建立 AI 会话')
    setSessionId(sess.session_id)
    sessionIdRef.current = sess.session_id
    setSessions((prev) => [sess, ...prev.filter((s) => s.session_id !== sess.session_id)])
    if (Array.isArray(started.messages)) {
      setMessages(parseBackendMessages(started.messages))
    }
    return sess.session_id
  }, [cardId, activeStepId, activeDriver])

  const handleSend = useCallback(
    async (overrideText?: string, overrideCtx?: Record<string, unknown> | null) => {
      const body = (overrideText ?? text).trim()
      if (!body || busy) return
      setText('')
      setBusy(true)
      const useCtx = overrideCtx !== undefined ? overrideCtx : pickedCtx
      setRefs([])
      setPickedCtx(null)

      setMessages((prev) => [...prev, { id: `u-${Date.now()}`, role: 'user', text: body }])

      try {
        const sid = await ensureSession()
        if (body.startsWith('/')) {
          const res = await desktopRequest<Record<string, unknown>>({
            op: 'agent_slash_exec',
            card_id: cardId,
            session_id: sid,
            command: body,
            active_step_id: activeStepId,
          })
          if (Array.isArray(res.messages)) {
            setMessages(parseBackendMessages(res.messages))
          } else {
            const rd = await desktopRequest<Record<string, unknown>>({
              op: 'agent_session_read',
              session_id: sid,
              limit: 80,
            })
            setMessages(parseBackendMessages(rd.messages))
          }
          setBusy(false)
          onCardChanged()
          return
        }

        const res = await desktopRequest<Record<string, unknown>>({
          op: 'agent_prompt_send',
          card_id: cardId,
          active_step_id: activeStepId,
          session_id: sid,
          text: body,
          picked_context: useCtx ?? null,
          annotation_ids: [],
          attachments: [],
          draft_snapshot: draftSnapshot,
          preset_snapshot: presetSnapshot,
          latest_trial_id: latestTrialId ?? null,
        })
        if (Array.isArray(res.messages)) {
          setMessages(parseBackendMessages(res.messages))
        }
        // 内置驱动同步返回时直接结束 busy；外部 ACP 流式驱动由 turn_completed 结束
        if (res.completed === true || activeDriver === 'cf-builtin') {
          setBusy(false)
          onCardChanged()
        }
      } catch (err) {
        setBusy(false)
        onToast(err instanceof Error ? err.message : '发送消息失败', 'warn')
      }
    },
    [
      text,
      busy,
      pickedCtx,
      ensureSession,
      cardId,
      activeStepId,
      draftSnapshot,
      presetSnapshot,
      latestTrialId,
      activeDriver,
      onCardChanged,
      onToast,
    ],
  )

  // 接收画布/试跑台注入的提问指令
  useEffect(() => {
    if (!injectPrompt) return
    setMode('agent')
    if (injectPrompt.refs.length > 0) setRefs(injectPrompt.refs)
    if (injectPrompt.pickedContext) setPickedCtx(injectPrompt.pickedContext)
    if (injectPrompt.autoSend) {
      void handleSend(injectPrompt.text, injectPrompt.pickedContext ?? null)
    } else if (injectPrompt.text) {
      setText(injectPrompt.text)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [injectPrompt?.key])

  // 加载外部驱动 CLI 预览
  useEffect(() => {
    if (mode !== 'cli' || !cardId) return
    void desktopRequest<Record<string, unknown>>(
      { op: 'agent_terminal_launch', card_id: cardId, driver_id: activeDriver, spawn_window: false },
      { allowBusinessError: true },
    )
      .then((res) => {
        const spec = (res.terminal_spec as Record<string, unknown>) ?? res
        const cmd = String(spec.display_command ?? spec.command_line ?? spec.command ?? '')
        setCliPreview(cmd || '当前驱动为内置模式，切换到支持终端的外部驱动可一键弹出原生 CLI。')
      })
      .catch(() => setCliPreview('未检测到可弹出的外部驱动 CLI。'))
  }, [mode, cardId, activeDriver])

  const activeDriverObj = drivers.find((d) => d.id === activeDriver)

  return (
    <aside
      className={cx(
        'relative shrink-0 overflow-hidden bg-chrome transition-[width] duration-250 ease-[cubic-bezier(.2,.8,.2,1)]',
        open ? 'w-[376px] border-l border-line' : 'w-0',
      )}
      aria-hidden={!open}
      aria-label="AI 助手"
    >
      <div className="flex h-full w-[376px] flex-col">
        {/* 顶栏 */}
        <div className="flex h-11 shrink-0 items-center gap-2 border-b border-line-soft pr-2 pl-4">
          <Bot size={15} className="text-acc-violet" />
          <span className="text-[13px] font-semibold text-ink">AI 助手</span>
          <div className="ml-auto flex items-center gap-1">
            <Segmented
              size="sm"
              value={mode}
              onChange={setMode}
              options={[
                { value: 'agent', label: '对话' },
                { value: 'cli', label: '终端' },
              ]}
            />
            <IconButton title="收起 (Ctrl+J)" onClick={onClose}>
              <X size={15} />
            </IconButton>
          </div>
        </div>

        {/* 会话条 */}
        <div className="flex h-9 shrink-0 items-center gap-1 overflow-x-auto px-3">
          {sessions.slice(0, 6).map((s, idx) => (
            <button
              key={s.session_id}
              type="button"
              onClick={() => {
                setSessionId(s.session_id)
                void desktopRequest<Record<string, unknown>>({
                  op: 'agent_session_read',
                  session_id: s.session_id,
                  limit: 80,
                })
                  .then((res) => setMessages(parseBackendMessages(res.messages)))
                  .catch(() => {})
              }}
              className={cx(
                'h-6 max-w-[130px] shrink-0 truncate rounded-full px-2.5 text-[11.5px] transition-colors',
                sessionId === s.session_id
                  ? 'bg-hover text-ink shadow-[inset_0_0_0_1px_var(--cf-line)]'
                  : 'text-ink-3 hover:text-ink-2',
              )}
            >
              {s.title || `会话 ${idx + 1}`}
            </button>
          ))}
          <button
            type="button"
            title="新建对话会话"
            onClick={async () => {
              try {
                const res = await desktopRequest<Record<string, unknown>>({
                  op: 'agent_session_start',
                  card_id: cardId,
                  active_step_id: activeStepId,
                  driver_id: activeDriver,
                  permission_profile: 'card_dev',
                })
                const sess = res.session as SessionItem | undefined
                if (sess?.session_id) {
                  setSessionId(sess.session_id)
                  setSessions((prev) => [sess, ...prev])
                  setMessages(parseBackendMessages(res.messages))
                }
              } catch (err) {
                onToast(err instanceof Error ? err.message : '新建会话失败', 'warn')
              }
            }}
            className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-ink-3 transition-colors hover:bg-hover hover:text-ink"
          >
            <Plus size={13} />
          </button>
        </div>

        {/* 驱动与模型选择 */}
        <div className="flex shrink-0 items-center gap-1.5 border-b border-line-soft px-3 pb-2.5">
          <Dropdown
            panelClassName="w-56"
            trigger={(o, toggle) => (
              <button
                type="button"
                onClick={toggle}
                className={cx(
                  'inline-flex h-6 items-center gap-1.5 rounded-md px-2 text-[11.5px] transition-colors',
                  o ? 'bg-hover text-ink' : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
                )}
              >
                <span className="text-ink-3">驱动</span>
                <span className="max-w-[110px] truncate font-medium text-ink">
                  {activeDriverObj?.name ?? activeDriver}
                </span>
                <ChevronDown size={11} className="text-ink-3" />
              </button>
            )}
          >
            {(close) =>
              drivers.map((d) => (
                <MenuItem
                  key={d.id}
                  active={d.id === activeDriver}
                  hint={d.available ? '就绪' : '未安装'}
                  onClick={async () => {
                    setActiveDriver(d.id)
                    if (d.models[0]) setActiveModel(d.models[0].id)
                    if (sessionId) {
                      await desktopRequest(
                        { op: 'agent_session_switch_driver', session_id: sessionId, driver_id: d.id },
                        { allowBusinessError: true },
                      ).catch(() => {})
                    }
                    close()
                  }}
                >
                  {d.name}
                </MenuItem>
              ))
            }
          </Dropdown>

          {activeDriverObj && activeDriverObj.models.length > 0 && (
            <Dropdown
              panelClassName="w-56"
              trigger={(o, toggle) => (
                <button
                  type="button"
                  onClick={toggle}
                  className={cx(
                    'inline-flex h-6 items-center gap-1 rounded-md px-2 font-mono text-[11px] transition-colors',
                    o ? 'bg-hover text-ink' : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
                  )}
                >
                  <span className="max-w-[120px] truncate">{activeModel || activeDriverObj.models[0].label}</span>
                  <ChevronDown size={11} className="text-ink-3" />
                </button>
              )}
            >
              {(close) =>
                activeDriverObj.models.map((m) => (
                  <MenuItem
                    key={m.id}
                    active={m.id === activeModel}
                    onClick={async () => {
                      setActiveModel(m.id)
                      if (sessionId) {
                        await desktopRequest(
                          { op: 'agent_session_set_config', session_id: sessionId, key: 'model', value: m.id },
                          { allowBusinessError: true },
                        ).catch(() => {})
                      }
                      close()
                    }}
                  >
                    <span className="truncate font-mono text-[11.5px]">{m.label}</span>
                  </MenuItem>
                ))
              }
            </Dropdown>
          )}
          <span className="ml-auto h-1.5 w-1.5 rounded-full bg-acc-green" title="AI 驱动已连接" />
        </div>

        {/* 主体内容 */}
        {mode === 'cli' ? (
          <div className="flex min-h-0 flex-1 flex-col gap-3 p-4">
            <div className="rounded-xl bg-recess p-3.5 font-mono text-[12px] leading-relaxed text-ink-2 break-all shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
              {cliPreview}
            </div>
            <PrimaryButton
              variant="mono"
              onClick={async () => {
                try {
                  await desktopRequest({
                    op: 'agent_terminal_launch',
                    card_id: cardId,
                    driver_id: activeDriver,
                    spawn_window: true,
                  })
                  onToast('已弹出原生驱动终端', 'ok')
                } catch (err) {
                  onToast(err instanceof Error ? err.message : '当前驱动不支持弹出终端', 'warn')
                }
              }}
              className="h-8 w-full"
            >
              <Terminal size={13} />
              弹出原生 CLI 终端
            </PrimaryButton>
          </div>
        ) : (
          <>
            <div ref={scrollRef} className="min-h-0 flex-1 space-y-3.5 overflow-auto p-4">
              {messages.length === 0 && (
                <div className="rounded-xl bg-surface p-3.5 text-[12.5px] leading-relaxed text-ink-2 shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
                  直接告诉我你想改哪一步、换什么题材或为什么觉得产出不对味，我会自动读取卡带结构、插槽与最新试跑结果并帮你改好。
                </div>
              )}

              {messages.map((m) => (
                <div key={m.id} className={cx('flex flex-col', m.role === 'user' ? 'items-end' : 'items-start')}>
                  {m.role === 'user' ? (
                    <div className="max-w-[85%] rounded-2xl rounded-tr-sm bg-cta px-3.5 py-2 text-[13px] leading-relaxed text-cta-fg">
                      {m.text}
                    </div>
                  ) : (
                    <div className="w-full space-y-2 rounded-2xl rounded-tl-sm bg-surface p-3.5 shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
                      {m.toolCalls && m.toolCalls.length > 0 && (
                        <div className="flex flex-wrap gap-1.5">
                          {m.toolCalls.map((tc, ti) => (
                            <span
                              key={ti}
                              className="inline-flex items-center gap-1.5 rounded-md bg-recess px-2 py-0.5 text-[11px] text-ink-2"
                            >
                              {tc.status === 'running' ? (
                                <LoaderCircle size={10.5} className="animate-spin text-acc-violet" />
                              ) : (
                                <Wrench size={10.5} className="text-acc-green" />
                              )}
                              {tc.title}
                            </span>
                          ))}
                        </div>
                      )}
                      {m.text && <HumanMarkdown text={m.text} />}
                      {m.richCards?.map((rc, ri) => (
                        <div key={ri} className="rounded-xl bg-recess p-3">
                          <HumanDataView value={rc} />
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              ))}

              {pendingPerm && (
                <div className="cf-pop rounded-xl border border-acc-amber/35 bg-acc-amber/8 p-3.5">
                  <div className="flex items-center gap-2 text-[12.5px] font-medium text-acc-amber">
                    <ShieldAlert size={14} />
                    需要你的确认
                  </div>
                  <p className="mt-1.5 text-[12.5px] text-ink-2">{pendingPerm.title}</p>
                  <div className="mt-3 flex flex-wrap gap-2">
                    {pendingPerm.options.map((opt) => (
                      <PrimaryButton
                        key={opt.id}
                        variant={opt.id.includes('reject') ? 'outline' : 'mono'}
                        onClick={async () => {
                          await desktopRequest({
                            op: 'agent_permission_reply',
                            session_id: sessionId,
                            request_id: pendingPerm.requestId,
                            option_id: opt.id,
                          }).catch(() => {})
                          setPendingPerm(null)
                        }}
                      >
                        <Check size={12} />
                        {opt.label}
                      </PrimaryButton>
                    ))}
                  </div>
                </div>
              )}

              {busy && (
                <div className="flex items-center gap-2 text-[12px] text-ink-3">
                  <LoaderCircle size={13} className="animate-spin text-acc-violet" />
                  <span>AI 助手正在处理…</span>
                </div>
              )}
            </div>

            {/* 底部极简输入区 */}
            <div className="shrink-0 border-t border-line-soft p-3">
              {refs.length > 0 && (
                <div className="mb-2 flex flex-wrap gap-1.5">
                  {refs.map((r) => (
                    <span
                      key={r}
                      className="inline-flex items-center gap-1 rounded-md bg-acc-violet/12 px-2 py-0.5 text-[11px] text-acc-violet"
                    >
                      {r}
                      <button
                        type="button"
                        onClick={() => {
                          setRefs((prev) => prev.filter((x) => x !== r))
                          setPickedCtx(null)
                        }}
                      >
                        <X size={10} />
                      </button>
                    </span>
                  ))}
                </div>
              )}

              <div className="flex items-end gap-2 rounded-xl border border-line bg-recess p-2 transition-colors focus-within:border-line-hover">
                <textarea
                  rows={2}
                  value={text}
                  onChange={(e) => setText(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' && !e.shiftKey) {
                      e.preventDefault()
                      void handleSend()
                    }
                  }}
                  placeholder="告诉 AI 想改哪一步、换什么方向… (Enter 发送)"
                  className="max-h-28 min-h-[38px] flex-1 resize-none bg-transparent px-1 text-[12.5px] leading-relaxed text-ink placeholder:text-ink-3 focus:outline-none"
                />
                {busy ? (
                  <button
                    type="button"
                    title="停止生成"
                    onClick={async () => {
                      if (sessionId) {
                        await desktopRequest(
                          { op: 'agent_prompt_cancel', session_id: sessionId },
                          { allowBusinessError: true },
                        ).catch(() => {})
                      }
                      setBusy(false)
                    }}
                    className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-acc-red/18 text-acc-red transition-colors hover:bg-acc-red/28"
                  >
                    <Square size={11} fill="currentColor" />
                  </button>
                ) : (
                  <button
                    type="button"
                    title="发送 (Enter)"
                    disabled={!text.trim()}
                    onClick={() => void handleSend()}
                    className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-cta text-cta-fg transition-all hover:brightness-95 disabled:opacity-35"
                  >
                    <ArrowUp size={14} />
                  </button>
                )}
              </div>
            </div>
          </>
        )}
      </div>
    </aside>
  )
}
