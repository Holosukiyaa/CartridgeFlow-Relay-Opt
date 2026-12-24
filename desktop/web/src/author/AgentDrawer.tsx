import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowUp,
  Bot,
  Brain,
  Check,
  ChevronDown,
  Copy,
  History,
  LoaderCircle,
  Plus,
  Plug,
  RefreshCw,
  RotateCcw,
  Shield,
  ShieldAlert,
  Square,
  Terminal,
  Wrench,
  X,
} from 'lucide-react'
import { desktopRequest, listenRelayEvent } from '../bridge/relayClient'
import { HumanDataView, HumanMarkdown } from '../design/HumanDataView'
import { Dropdown, IconButton, MenuItem, PrimaryButton, Segmented, cx } from '../design/Primitives'
import { formatEpochTime } from './types'

export interface AgentInjectPrompt {
  key: number
  text: string
  refs: string[]
  pickedContext?: Record<string, unknown> | null
  autoSend: boolean
}

type PermissionProfile = 'card_dev' | 'safe_tune'

interface SelectOption {
  id: string
  label: string
}

interface DriverItem {
  id: string
  name: string
  available: boolean
  supportsTerminal: boolean
  models: SelectOption[]
}

interface SessionItem {
  session_id: string
  title?: string
  driver_id?: string
  model?: string
  permission_profile?: PermissionProfile
  status?: string
  last_error?: string | null
}

interface ToolCallBadge {
  id: string
  title: string
  status: string
}

interface AgentMsg {
  id: string
  role: 'user' | 'assistant' | 'system'
  sender?: string
  text: string
  thinking?: string
  richCards?: Record<string, unknown>[]
  toolCalls?: ToolCallBadge[]
  streaming?: boolean
}

interface PendingPermission {
  requestId: string
  title: string
  description?: string
  options: { id: string; label: string }[]
}

interface CheckpointItem {
  checkpoint_id: string
  seq: number
  is_baseline?: boolean
  kind?: string
  title: string
  detail?: string
  workspace_file_count?: number
  has_workspace_snapshot?: boolean
  created_at_epoch?: number
  conversation_id?: string
}

interface McpStatusInfo {
  connected: boolean
  clientName: string
  lastTool: string
  lastSummary: string
  mcpConfig: Record<string, unknown> | null
}

interface DisconnectedState {
  reason: string
  canResume: boolean
}

function normalizeOptions(raw: unknown, idKeys: string[], labelKeys: string[]): SelectOption[] {
  if (!Array.isArray(raw)) return []
  const out: SelectOption[] = []
  const seen = new Set<string>()
  for (const item of raw) {
    if (typeof item === 'string') {
      const s = item.trim()
      if (s && !seen.has(s)) {
        seen.add(s)
        out.push({ id: s, label: s })
      }
      continue
    }
    if (!item || typeof item !== 'object') continue
    const obj = item as Record<string, unknown>
    let id = ''
    for (const k of idKeys) {
      if (typeof obj[k] === 'string' && (obj[k] as string).trim()) {
        id = (obj[k] as string).trim()
        break
      }
    }
    if (!id || seen.has(id)) continue
    let label = id
    for (const k of labelKeys) {
      if (typeof obj[k] === 'string' && (obj[k] as string).trim()) {
        label = (obj[k] as string).trim()
        break
      }
    }
    seen.add(id)
    out.push({ id, label })
  }
  return out
}

function parseSingleBackendMessage(
  m: Record<string, unknown>,
  fallbackId: string,
  extraRichCard?: Record<string, unknown> | null,
): AgentMsg {
  const role = m.role === 'user' ? 'user' : m.role === 'system' ? 'system' : 'assistant'
  const body = String(m.text ?? m.content ?? m.markdown ?? '')
  const thinking =
    typeof m.thinking === 'string' && m.thinking.trim() ? m.thinking : undefined
  const sender = typeof m.sender === 'string' && m.sender.trim() ? m.sender : undefined

  const richList: Record<string, unknown>[] = []
  if (Array.isArray(m.rich_cards)) {
    for (const rc of m.rich_cards) {
      if (rc && typeof rc === 'object') richList.push(rc as Record<string, unknown>)
    }
  }
  if (m.rich_card && typeof m.rich_card === 'object') {
    richList.push(m.rich_card as Record<string, unknown>)
  } else if (extraRichCard && typeof extraRichCard === 'object') {
    richList.push(extraRichCard)
  }

  const rawTools = Array.isArray(m.tools)
    ? (m.tools as Record<string, unknown>[])
    : Array.isArray(m.tool_calls)
      ? (m.tool_calls as Record<string, unknown>[])
      : []
  const toolCalls: ToolCallBadge[] | undefined =
    rawTools.length > 0
      ? rawTools.map((tc, idx) => {
          const title = String(tc.title ?? tc.tool_name ?? tc.name ?? tc.tool ?? '工具调用')
          const id = String(tc.tool_call_id ?? tc.id ?? title ?? idx)
          return {
            id,
            title,
            status: String(tc.status ?? 'completed'),
          }
        })
      : undefined

  return {
    id: String(m.id ?? fallbackId),
    role,
    sender,
    text: body,
    thinking,
    richCards: richList.length > 0 ? richList : undefined,
    toolCalls,
  }
}

function parseBackendMessages(rawList: unknown): AgentMsg[] {
  if (!Array.isArray(rawList)) return []
  return rawList
    .filter((item): item is Record<string, unknown> => Boolean(item && typeof item === 'object'))
    .map((m, i) => parseSingleBackendMessage(m, `m-${i}`))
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
  onMcpStatusChange,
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
  onMcpStatusChange?: (connected: boolean, clientName?: string) => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [mode, setMode] = useState<'agent' | 'cli'>('agent')
  const [drivers, setDrivers] = useState<DriverItem[]>([])
  const [activeDriver, setActiveDriver] = useState('cf-builtin')
  const [liveModels, setLiveModels] = useState<SelectOption[]>([])
  const [liveModes, setLiveModes] = useState<SelectOption[]>([])
  const [activeModel, setActiveModel] = useState('')
  const [activeModeId, setActiveModeId] = useState('')
  const [permissionProfile, setPermissionProfile] = useState<PermissionProfile>('card_dev')
  const [sessions, setSessions] = useState<SessionItem[]>([])
  const [sessionId, setSessionId] = useState<string>('')
  const [messages, setMessages] = useState<AgentMsg[]>([])
  const [busy, setBusy] = useState(false)
  const [reconnecting, setReconnecting] = useState(false)
  const [disconnected, setDisconnected] = useState<DisconnectedState | null>(null)
  const [pendingPerm, setPendingPerm] = useState<PendingPermission | null>(null)
  const [confirmDeleteSid, setConfirmDeleteSid] = useState<string | null>(null)

  // 时光回滚检查点
  const [checkpoints, setCheckpoints] = useState<CheckpointItem[]>([])
  const [activeCheckpointId, setActiveCheckpointId] = useState<string>('')
  const [loadingCheckpoints, setLoadingCheckpoints] = useState(false)
  const [confirmRestoreCpId, setConfirmRestoreCpId] = useState<string | null>(null)
  const [restoringCpId, setRestoringCpId] = useState<string | null>(null)

  // 外部 author-mcp 实时桥接状态
  const [mcpStatus, setMcpStatus] = useState<McpStatusInfo>({
    connected: false,
    clientName: '',
    lastTool: '',
    lastSummary: '',
    mcpConfig: null,
  })

  const [cliPreview, setCliPreview] = useState('')
  const [text, setText] = useState('')
  const [refs, setRefs] = useState<string[]>([])
  const [pickedCtx, setPickedCtx] = useState<Record<string, unknown> | null>(null)

  const scrollRef = useRef<HTMLDivElement>(null)
  const sessionIdRef = useRef(sessionId)
  sessionIdRef.current = sessionId
  const cardIdRef = useRef(cardId)
  cardIdRef.current = cardId
  const bridgeRefreshTimer = useRef<number>(0)

  const applySessionMeta = useCallback((meta: unknown) => {
    if (!meta || typeof meta !== 'object') return
    const obj = meta as Record<string, unknown>
    const models = normalizeOptions(
      obj.available_models ?? obj.availableModels,
      ['modelId', 'id', 'value'],
      ['name', 'label', 'modelId', 'id'],
    )
    if (models.length > 0) setLiveModels(models)
    const curModel = obj.current_model_id ?? obj.currentModelId
    if (typeof curModel === 'string' && curModel.trim()) {
      setActiveModel(curModel.trim())
    }
    const modes = normalizeOptions(
      obj.available_modes ?? obj.availableModes,
      ['modeId', 'id', 'value'],
      ['name', 'label', 'modeId', 'id'],
    )
    if (modes.length > 0) setLiveModes(modes)
    const curMode = obj.current_mode_id ?? obj.currentModeId
    if (typeof curMode === 'string' && curMode.trim()) {
      setActiveModeId(curMode.trim())
    }
  }, [])

  const fetchCommandsAndMeta = useCallback(
    async (drvId: string, sid?: string) => {
      if (!drvId) return
      try {
        const res = await desktopRequest<Record<string, unknown>>(
          {
            op: 'agent_commands_list',
            driver_id: drvId,
            session_id: sid || undefined,
          },
          { allowBusinessError: true },
        )
        if (res.session_meta) {
          applySessionMeta(res.session_meta)
        }
      } catch {
        // 忽略离线预览异常
      }
    },
    [applySessionMeta],
  )

  const fetchCheckpoints = useCallback(async (cid: string) => {
    if (!cid) return
    setLoadingCheckpoints(true)
    try {
      const res = await desktopRequest<Record<string, unknown>>(
        { op: 'agent_checkpoint_list', card_id: cid },
        { allowBusinessError: true },
      )
      if (Array.isArray(res.checkpoints)) {
        setCheckpoints(res.checkpoints as CheckpointItem[])
      }
      if (typeof res.active_checkpoint_id === 'string') {
        setActiveCheckpointId(res.active_checkpoint_id)
      }
    } catch {
      // 静默降级
    } finally {
      setLoadingCheckpoints(false)
    }
  }, [])

  const fetchMcpStatus = useCallback(
    async (cid?: string) => {
      try {
        const res = await desktopRequest<Record<string, unknown>>(
          { op: 'author_agent_status', card_id: cid || undefined },
          { allowBusinessError: true },
        )
        const connected = res.connected === true
        const ag = (res.agent && typeof res.agent === 'object' ? (res.agent as Record<string, unknown>) : {})
        const clientName = String(ag.client_name ?? '')
        const lastTool = String(ag.last_tool ?? '')
        const lastSummary = String(ag.last_summary ?? '')
        const mcpConfig =
          res.mcp_config && typeof res.mcp_config === 'object'
            ? (res.mcp_config as Record<string, unknown>)
            : null
        setMcpStatus({ connected, clientName, lastTool, lastSummary, mcpConfig })
        onMcpStatusChange?.(connected, clientName)
      } catch {
        // 静默降级
      }
    },
    [onMcpStatusChange],
  )

  const syncDisconnectedFromSession = useCallback((sess?: SessionItem) => {
    if (sess?.status === 'disconnected') {
      setDisconnected({
        reason: sess.last_error || '上次会话连接已中断，点击重新连接即可无损续接。',
        canResume: true,
      })
    } else {
      setDisconnected(null)
    }
  }, [])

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
          ? d.models
          : Array.isArray(man.models)
            ? man.models
            : []
        return {
          id: String(man.id ?? d.id ?? 'cf-builtin'),
          name: String(man.name ?? man.id ?? d.id ?? 'AI 驱动'),
          available: d.available !== false,
          supportsTerminal: Boolean(man.supports_terminal),
          models: normalizeOptions(rawModels, ['modelId', 'id', 'value'], ['name', 'label', 'id']),
        }
      })
      setDrivers(mappedDrivers)

      const recDrv = String(drvRes.recommended_driver_id || mappedDrivers[0]?.id || 'cf-builtin')
      const list = Array.isArray(sessRes.sessions) ? (sessRes.sessions as SessionItem[]) : []
      setSessions(list)
      const activeSid = String(sessRes.active_session_id || list[0]?.session_id || '')
      setLiveModels([])
      setLiveModes([])
      if (activeSid) {
        setSessionId(activeSid)
        const cur = list.find((s) => s.session_id === activeSid)
        const drvToUse = cur?.driver_id || recDrv
        setActiveDriver(drvToUse)
        setPermissionProfile(cur?.permission_profile === 'safe_tune' ? 'safe_tune' : 'card_dev')
        if (cur?.model) setActiveModel(cur.model)
        syncDisconnectedFromSession(cur)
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
        void fetchCommandsAndMeta(drvToUse, activeSid)
      } else {
        setActiveDriver(recDrv)
        setPermissionProfile('card_dev')
        setSessionId('')
        setMessages([])
        setDisconnected(null)
        void fetchCommandsAndMeta(recDrv)
      }
      void fetchCheckpoints(cardId)
      void fetchMcpStatus(cardId)
    } catch {
      // 静默降级（如纯浏览器预览模式）
    }
  }, [cardId, fetchCommandsAndMeta, fetchCheckpoints, fetchMcpStatus, syncDisconnectedFromSession])

  useEffect(() => {
    if (cardId) {
      void fetchMcpStatus(cardId)
    }
  }, [cardId, fetchMcpStatus])

  useEffect(() => {
    if (open && cardId) {
      void refreshSessionsAndDrivers()
    }
  }, [open, cardId, refreshSessionsAndDrivers])

  // 订阅真实后端流式推送事件 relay:agent_event
  useEffect(() => {
    let unlisten: (() => void) | null = null
    listenRelayEvent<Record<string, unknown>>('relay:agent_event', (ev) => {
      const evType = String(ev.kind || ev.type || ev.event || '')

      // bridge_updated 不绑定 session_id：外部 author-mcp 修改或试跑推送实时刷新画布与 MCP 状态
      if (evType === 'bridge_updated') {
        const evCard = String(ev.card_id || '')
        if (!evCard || !cardIdRef.current || evCard === cardIdRef.current) {
          void fetchMcpStatus(cardIdRef.current)
          window.clearTimeout(bridgeRefreshTimer.current)
          bridgeRefreshTimer.current = window.setTimeout(() => {
            onCardChanged()
          }, 280)
        }
        return
      }

      const evSid = String(ev.session_id || '')
      if (evSid && sessionIdRef.current && evSid !== sessionIdRef.current) return

      if (evType === 'session_meta_updated') {
        applySessionMeta(ev.meta)
        return
      }

      if (evType === 'session_disconnected') {
        setBusy(false)
        setPendingPerm(null)
        setDisconnected({
          reason: String(ev.reason || '会话连接已断开'),
          canResume: ev.can_resume !== false,
        })
        if (evSid) {
          setSessions((prev) =>
            prev.map((s) => (s.session_id === evSid ? { ...s, status: 'disconnected' } : s)),
          )
        }
        return
      }

      if (evType === 'message_delta') {
        const delta = String(ev.delta ?? ev.text ?? '')
        if (!delta) return
        const channel = String(ev.channel ?? 'text')
        const msgId = String(ev.message_id || '')
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant' && last.streaming && (!msgId || last.id === msgId || last.id.startsWith('stream-'))) {
            const nextId = msgId || last.id
            if (channel === 'thinking') {
              return [...prev.slice(0, -1), { ...last, id: nextId, thinking: (last.thinking ?? '') + delta }]
            }
            return [...prev.slice(0, -1), { ...last, id: nextId, text: last.text + delta }]
          }
          const created: AgentMsg = {
            id: msgId || `stream-${Date.now()}`,
            role: 'assistant',
            text: channel === 'thinking' ? '' : delta,
            thinking: channel === 'thinking' ? delta : undefined,
            streaming: true,
          }
          return [...prev, created]
        })
        return
      }

      if (evType === 'tool_call_update') {
        const title = String(ev.title ?? ev.tool_name ?? ev.tool ?? ev.name ?? '执行工具')
        const callKey = String(ev.tool_call_id ?? title)
        const status = String(ev.status ?? 'in_progress')
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.role === 'assistant' && last.streaming) {
            const tools = [...(last.toolCalls ?? [])]
            const idx = tools.findIndex((t) => t.id === callKey)
            if (idx >= 0) tools[idx] = { id: callKey, title, status }
            else tools.push({ id: callKey, title, status })
            return [...prev.slice(0, -1), { ...last, toolCalls: tools }]
          }
          return [
            ...prev,
            {
              id: `stream-${Date.now()}`,
              role: 'assistant',
              text: '',
              toolCalls: [{ id: callKey, title, status }],
              streaming: true,
            },
          ]
        })
        return
      }

      if (evType === 'permission_requested') {
        const reqId = String(ev.request_id || '')
        const title = String(ev.title || ev.summary || 'AI 请求执行高权限操作，请确认')
        const description = typeof ev.description === 'string' && ev.description.trim() ? ev.description.trim() : undefined
        const opts = Array.isArray(ev.options)
          ? (ev.options as Record<string, unknown>[]).map((o) => ({
              id: String(o.optionId ?? o.option_id ?? o.id ?? ''),
              label: String(o.name ?? o.label ?? o.id ?? '确认'),
            }))
          : [
              { id: 'allow_once', label: '允许本次' },
              { id: 'reject', label: '拒绝' },
            ]
        setPendingPerm({ requestId: reqId, title, description, options: opts })
        return
      }

      if (evType === 'turn_completed') {
        setBusy(false)
        setPendingPerm(null)
        if (ev.message && typeof ev.message === 'object') {
          const finalMsg = parseSingleBackendMessage(ev.message as Record<string, unknown>, `a-${Date.now()}`)
          setMessages((prev) => {
            const idxById = prev.findIndex((m) => m.id === finalMsg.id)
            if (idxById >= 0) {
              const next = [...prev]
              next[idxById] = { ...finalMsg, streaming: false }
              return next
            }
            const last = prev[prev.length - 1]
            if (last && last.role === 'assistant' && last.streaming) {
              return [...prev.slice(0, -1), { ...finalMsg, streaming: false }]
            }
            return [...prev, { ...finalMsg, streaming: false }]
          })
        }
        onCardChanged()
        return
      }

      if (evType === 'session_state_changed') {
        const st = String(ev.status ?? ev.state ?? '')
        if (evSid && st) {
          setSessions((prev) =>
            prev.map((s) =>
              s.session_id === evSid
                ? {
                    ...s,
                    status: st,
                    driver_id: typeof ev.driver_id === 'string' ? ev.driver_id : s.driver_id,
                    last_error: typeof ev.error === 'string' ? ev.error : s.last_error,
                  }
                : s,
            ),
          )
        }
        if (st === 'ready') {
          setDisconnected(null)
        } else if (st === 'disconnected') {
          setBusy(false)
          setPendingPerm(null)
          setDisconnected({
            reason: typeof ev.error === 'string' && ev.error ? ev.error : '会话连接已中断',
            canResume: true,
          })
        }
        if (st === 'idle' || st === 'ready' || st === 'stopped' || st === 'error') {
          setBusy(false)
          setPendingPerm(null)
        }
      }
    }).then((fn) => {
      unlisten = fn
    })
    return () => {
      window.clearTimeout(bridgeRefreshTimer.current)
      unlisten?.()
    }
  }, [applySessionMeta, fetchMcpStatus, onCardChanged])

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: scrollRef.current.scrollHeight, behavior: 'smooth' })
  }, [messages.length, busy, pendingPerm, disconnected])

  const adoptStartedSession = useCallback(
    (payload: Record<string, unknown>) => {
      const sess = payload.session as SessionItem | undefined
      if (sess?.session_id) {
        setSessionId(sess.session_id)
        sessionIdRef.current = sess.session_id
        setSessions((prev) => [sess, ...prev.filter((s) => s.session_id !== sess.session_id)])
        if (sess.driver_id) setActiveDriver(sess.driver_id)
        if (sess.permission_profile) setPermissionProfile(sess.permission_profile)
        syncDisconnectedFromSession(sess)
      }
      if (Array.isArray(payload.messages)) {
        setMessages(parseBackendMessages(payload.messages))
      }
      if (payload.session_meta) {
        applySessionMeta(payload.session_meta)
      } else if (sess?.driver_id) {
        void fetchCommandsAndMeta(sess.driver_id, sess.session_id)
      }
      if (Array.isArray(payload.checkpoints)) {
        setCheckpoints(payload.checkpoints as CheckpointItem[])
      }
      if (typeof payload.active_checkpoint_id === 'string') {
        setActiveCheckpointId(payload.active_checkpoint_id)
      }
    },
    [applySessionMeta, fetchCommandsAndMeta, syncDisconnectedFromSession],
  )

  const ensureSession = useCallback(async (): Promise<string> => {
    if (sessionIdRef.current) return sessionIdRef.current
    const started = await desktopRequest<Record<string, unknown>>({
      op: 'agent_session_start',
      card_id: cardId,
      active_step_id: activeStepId,
      driver_id: activeDriver || 'cf-builtin',
      permission_profile: permissionProfile,
    })
    const sess = started.session as SessionItem | undefined
    if (!sess?.session_id) throw new Error('未能建立 AI 会话')
    adoptStartedSession(started)
    return sess.session_id
  }, [cardId, activeStepId, activeDriver, permissionProfile, adoptStartedSession])

  const reconcilePromptResponse = useCallback(
    (res: Record<string, unknown>, optimisticUserId: string) => {
      const sess = res.session as SessionItem | undefined
      if (sess?.session_id) {
        setSessions((prev) =>
          prev.map((s) => (s.session_id === sess.session_id ? { ...s, ...sess } : s)),
        )
        syncDisconnectedFromSession(sess)
      }
      if (res.session_meta) {
        applySessionMeta(res.session_meta)
      }
      if (Array.isArray(res.checkpoints)) {
        setCheckpoints(res.checkpoints as CheckpointItem[])
      }
      if (typeof res.active_checkpoint_id === 'string') {
        setActiveCheckpointId(res.active_checkpoint_id)
      }
      if (res.session_replaced) {
        const inner = (res.started ?? res.attached ?? res) as Record<string, unknown>
        adoptStartedSession(inner)
        return
      }
      if (Array.isArray(res.messages)) {
        setMessages(parseBackendMessages(res.messages))
        return
      }

      const rawUser =
        res.user_message && typeof res.user_message === 'object'
          ? parseSingleBackendMessage(res.user_message as Record<string, unknown>, optimisticUserId)
          : null
      const extraRich =
        res.rich_card && typeof res.rich_card === 'object'
          ? (res.rich_card as Record<string, unknown>)
          : null
      const rawReply =
        res.message && typeof res.message === 'object'
          ? parseSingleBackendMessage(res.message as Record<string, unknown>, `a-${Date.now()}`, extraRich)
          : null

      setMessages((prev) => {
        let next = [...prev]
        if (rawUser) {
          const uIdx = next.findIndex((m) => m.id === optimisticUserId)
          if (uIdx >= 0) next[uIdx] = rawUser
        }
        if (rawReply) {
          const existingIdx = next.findIndex((m) => m.id === rawReply.id)
          if (existingIdx >= 0) {
            next[existingIdx] = { ...rawReply, streaming: false }
          } else {
            const last = next[next.length - 1]
            if (last && last.role === 'assistant' && last.streaming) {
              next = [...next.slice(0, -1), { ...rawReply, streaming: false }]
            } else {
              next = [...next, { ...rawReply, streaming: false }]
            }
          }
        }
        return next
      })
    },
    [adoptStartedSession, applySessionMeta, syncDisconnectedFromSession],
  )

  const handleSend = useCallback(
    async (overrideText?: string, overrideCtx?: Record<string, unknown> | null) => {
      const body = (overrideText ?? text).trim()
      if (!body || busy) return
      setText('')
      setBusy(true)
      const useCtx = overrideCtx !== undefined ? overrideCtx : pickedCtx
      setRefs([])
      setPickedCtx(null)

      const optimisticUserId = `u-${Date.now()}`
      setMessages((prev) => [...prev, { id: optimisticUserId, role: 'user', text: body }])

      try {
        const sid = await ensureSession()
        let shouldSendPrompt = true

        if (body.startsWith('/')) {
          const slashRes = await desktopRequest<Record<string, unknown>>({
            op: 'agent_slash_exec',
            card_id: cardId,
            session_id: sid,
            driver_id: activeDriver,
            command: body,
            active_step_id: activeStepId,
          })
          if (slashRes.forward_to_agent === true) {
            shouldSendPrompt = true
          } else {
            shouldSendPrompt = false
            if (slashRes.session_replaced) {
              const inner = (slashRes.started ?? slashRes.attached ?? slashRes) as Record<string, unknown>
              adoptStartedSession(inner)
            } else {
              reconcilePromptResponse(slashRes, optimisticUserId)
              if (slashRes.session_action === 'stopped') {
                setSessions((prev) =>
                  prev.map((s) => (s.session_id === sid ? { ...s, status: 'stopped' } : s)),
                )
              }
            }
            setBusy(false)
            onCardChanged()
          }
        }

        if (shouldSendPrompt) {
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
          reconcilePromptResponse(res, optimisticUserId)
          setBusy(false)
          setPendingPerm(null)
          onCardChanged()
        }
      } catch (err) {
        setBusy(false)
        setPendingPerm(null)
        setMessages((prev) => {
          const last = prev[prev.length - 1]
          if (last && last.streaming) {
            if (!last.text && !last.thinking && !(last.toolCalls && last.toolCalls.length)) {
              return prev.slice(0, -1)
            }
            return [...prev.slice(0, -1), { ...last, streaming: false }]
          }
          return prev
        })
        onToast(err instanceof Error ? err.message : '发送消息失败', 'warn')
      }
    },
    [
      text,
      busy,
      pickedCtx,
      ensureSession,
      cardId,
      activeDriver,
      activeStepId,
      adoptStartedSession,
      reconcilePromptResponse,
      draftSnapshot,
      presetSnapshot,
      latestTrialId,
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
      {
        op: 'agent_terminal_launch',
        card_id: cardId,
        session_id: sessionId || undefined,
        driver_id: activeDriver,
        permission_profile: permissionProfile,
        spawn_window: false,
      },
      { allowBusinessError: true },
    )
      .then((res) => {
        const spec = (res.terminal_spec as Record<string, unknown>) ?? res
        const cmd = String(spec.display_command ?? spec.command_line ?? spec.command ?? '')
        setCliPreview(cmd || '当前驱动为内置模式，切换到支持终端的外部驱动可一键弹出原生 CLI。')
      })
      .catch(() => setCliPreview('未检测到可弹出的外部驱动 CLI。'))
  }, [mode, cardId, sessionId, activeDriver, permissionProfile])

  const activeDriverObj = drivers.find((d) => d.id === activeDriver)
  const effectiveModels = useMemo(() => {
    if (liveModels.length > 0) return liveModels
    return activeDriverObj?.models ?? []
  }, [liveModels, activeDriverObj])

  const activeModelLabel =
    effectiveModels.find((m) => m.id === activeModel)?.label || activeModel || effectiveModels[0]?.label || ''
  const activeModeLabel =
    liveModes.find((m) => m.id === activeModeId)?.label || activeModeId || liveModes[0]?.label || ''

  const handleReconnect = async () => {
    if (!sessionId || !cardId || reconnecting) return
    setReconnecting(true)
    try {
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'agent_session_resume',
        session_id: sessionId,
        card_id: cardId,
        active_step_id: activeStepId,
      })
      adoptStartedSession(res)
      setDisconnected(null)
      onToast('已重新连接会话', 'ok')
    } catch (err) {
      onToast(err instanceof Error ? err.message : '重新连接失败', 'warn')
    } finally {
      setReconnecting(false)
    }
  }

  const handleDeleteSession = async (targetSid: string) => {
    try {
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'agent_session_delete',
        session_id: targetSid,
      })
      const nextList = Array.isArray(res.sessions) ? (res.sessions as SessionItem[]) : []
      const nextActive = typeof res.active_session_id === 'string' ? res.active_session_id : ''
      setSessions(nextList)
      setSessionId(nextActive)
      sessionIdRef.current = nextActive
      setConfirmDeleteSid(null)
      if (Array.isArray(res.messages)) {
        setMessages(parseBackendMessages(res.messages))
      } else {
        setMessages([])
      }
      const cur = nextList.find((s) => s.session_id === nextActive)
      if (cur?.driver_id) setActiveDriver(cur.driver_id)
      setPermissionProfile(cur?.permission_profile === 'safe_tune' ? 'safe_tune' : 'card_dev')
      syncDisconnectedFromSession(cur)
      void fetchCommandsAndMeta(cur?.driver_id || activeDriver, nextActive || undefined)
      void fetchCheckpoints(cardId)
      onToast('已删除会话', 'ok')
    } catch (err) {
      onToast(err instanceof Error ? err.message : '删除会话失败', 'warn')
    }
  }

  const handleTogglePermission = async () => {
    const next: PermissionProfile = permissionProfile === 'card_dev' ? 'safe_tune' : 'card_dev'
    const prev = permissionProfile
    setPermissionProfile(next)
    if (!sessionId) {
      onToast(next === 'safe_tune' ? '已切换为安全微调档（新会话生效）' : '已切换为卡带开发档（新会话生效）', 'info')
      return
    }
    try {
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'agent_session_set_permission',
        session_id: sessionId,
        permission_profile: next,
      })
      const sess = res.session as SessionItem | undefined
      if (sess?.session_id) {
        setSessions((list) => list.map((s) => (s.session_id === sess.session_id ? { ...s, ...sess } : s)))
      }
      onToast(next === 'safe_tune' ? '已切换为安全微调档' : '已切换为卡带开发档', 'ok')
    } catch (err) {
      setPermissionProfile(prev)
      onToast(err instanceof Error ? err.message : '切换权限档位失败', 'warn')
    }
  }

  const handleRestoreCheckpoint = async (cp: CheckpointItem, closeMenu: () => void) => {
    if (!cardId || restoringCpId) return
    setRestoringCpId(cp.checkpoint_id)
    try {
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'agent_checkpoint_restore',
        card_id: cardId,
        checkpoint_id: cp.checkpoint_id,
      })
      adoptStartedSession(res)
      setConfirmRestoreCpId(null)
      closeMenu()
      const restoredFiles = typeof res.restored_files === 'number' ? res.restored_files : 0
      const detail = res.workspace_restored ? `（已还原 ${restoredFiles} 个工作区文件）` : ''
      onToast(`已回滚至 #${cp.seq} ${cp.title}${detail}`, 'ok')
      onCardChanged()
    } catch (err) {
      onToast(err instanceof Error ? err.message : '检查点回滚失败', 'warn')
    } finally {
      setRestoringCpId(null)
    }
  }

  const sortedCheckpoints = useMemo(() => [...checkpoints].reverse().slice(0, 18), [checkpoints])

  return (
    <aside
      className={cx(
        'relative shrink-0 overflow-hidden bg-chrome transition-[width] duration-250 ease-[cubic-bezier(.2,.8,.2,1)]',
        open ? 'w-[388px] border-l border-line' : 'w-0',
      )}
      aria-hidden={!open}
      aria-label="AI 助手"
    >
      <div className="flex h-full w-[388px] flex-col">
        {/* 顶栏 */}
        <div className="flex h-11 shrink-0 items-center gap-2 border-b border-line-soft pr-2 pl-4">
          <Bot size={15} className="text-acc-violet" />
          <span className="text-[13px] font-semibold text-ink">AI 助手</span>
          <div className="ml-auto flex items-center gap-1">
            {/* 时光回滚检查点下拉 */}
            <Dropdown
              align="right"
              panelClassName="w-80"
              trigger={(isOpen, toggle) => (
                <button
                  type="button"
                  title="时光回滚：还原历史检查点与工作区文件"
                  onClick={() => {
                    if (!isOpen && cardId) {
                      setConfirmRestoreCpId(null)
                      void fetchCheckpoints(cardId)
                    }
                    toggle()
                  }}
                  className={cx(
                    'inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11.5px] transition-colors',
                    isOpen ? 'bg-hover text-ink' : 'text-ink-3 hover:bg-hover hover:text-ink',
                  )}
                >
                  <History size={12} />
                  <span>时光回滚</span>
                </button>
              )}
            >
              {(close) => (
                <div className="p-1.5">
                  <div className="flex items-center justify-between px-1.5 pb-1.5">
                    <span className="text-[12px] font-semibold text-ink">时光回滚检查点</span>
                    <button
                      type="button"
                      onClick={() => cardId && void fetchCheckpoints(cardId)}
                      className="inline-flex items-center gap-1 text-[11px] text-ink-3 hover:text-ink"
                    >
                      <RefreshCw size={10.5} className={loadingCheckpoints ? 'animate-spin' : undefined} />
                      刷新
                    </button>
                  </div>
                  {loadingCheckpoints && sortedCheckpoints.length === 0 ? (
                    <div className="px-2 py-4 text-center text-[12px] text-ink-3">正在读取检查点…</div>
                  ) : sortedCheckpoints.length === 0 ? (
                    <div className="px-2 py-4 text-center text-[12px] text-ink-3">
                      发送对话后会自动生成可还原的检查点快照。
                    </div>
                  ) : (
                    <div className="max-h-[300px] space-y-1 overflow-auto">
                      {sortedCheckpoints.map((cp) => {
                        const isActive = cp.checkpoint_id === activeCheckpointId
                        const confirming = confirmRestoreCpId === cp.checkpoint_id
                        const restoring = restoringCpId === cp.checkpoint_id
                        return (
                          <div
                            key={cp.checkpoint_id}
                            className={cx(
                              'rounded-lg border px-2.5 py-2 transition-colors',
                              confirming
                                ? 'border-acc-amber/40 bg-acc-amber/8'
                                : isActive
                                  ? 'border-line-hover bg-slot'
                                  : 'border-transparent hover:bg-hover',
                            )}
                          >
                            <div className="flex items-center gap-1.5">
                              <span className="rounded bg-recess px-1.5 py-0.5 font-mono text-[10.5px] text-ink-2 tabular-nums">
                                #{cp.seq}
                              </span>
                              <span className="min-w-0 flex-1 truncate text-[12px] font-medium text-ink">
                                {cp.title || (cp.is_baseline ? '初始底稿' : '状态快照')}
                              </span>
                              {isActive && (
                                <span className="shrink-0 text-[10.5px] text-acc-green">当前</span>
                              )}
                            </div>
                            <div className="mt-1 flex items-center justify-between gap-2 text-[11px] text-ink-3">
                              <span className="truncate">
                                {formatEpochTime(cp.created_at_epoch, undefined, true) || '已存档'}
                                {cp.has_workspace_snapshot && cp.workspace_file_count
                                  ? ` · ${cp.workspace_file_count} 文件`
                                  : ''}
                              </span>
                              {confirming ? (
                                <span className="flex shrink-0 items-center gap-1">
                                  <button
                                    type="button"
                                    disabled={restoring}
                                    onClick={() => setConfirmRestoreCpId(null)}
                                    className="rounded border border-line bg-surface px-1.5 py-0.5 text-[11px] text-ink-2 hover:text-ink"
                                  >
                                    取消
                                  </button>
                                  <button
                                    type="button"
                                    disabled={restoring}
                                    onClick={() => void handleRestoreCheckpoint(cp, close)}
                                    className="rounded bg-acc-amber px-2 py-0.5 text-[11px] font-medium text-black hover:opacity-90 disabled:opacity-50"
                                  >
                                    {restoring ? '回滚中…' : '确认回滚'}
                                  </button>
                                </span>
                              ) : (
                                <button
                                  type="button"
                                  onClick={() => setConfirmRestoreCpId(cp.checkpoint_id)}
                                  className="inline-flex shrink-0 items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-ink-2 hover:bg-surface hover:text-ink"
                                >
                                  <RotateCcw size={10.5} />
                                  回滚
                                </button>
                              )}
                            </div>
                          </div>
                        )
                      })}
                    </div>
                  )}
                </div>
              )}
            </Dropdown>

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

        {/* 会话条（支持切换、新建与二次确认删除） */}
        <div className="flex h-9 shrink-0 items-center gap-1 overflow-x-auto px-3">
          {sessions.slice(0, 8).map((s, idx) => {
            const active = sessionId === s.session_id
            const confirmingDel = confirmDeleteSid === s.session_id
            return (
              <div
                key={s.session_id}
                className={cx(
                  'group flex h-6 max-w-[152px] shrink-0 items-center gap-1 rounded-full pr-1 pl-2.5 text-[11.5px] transition-colors',
                  active
                    ? 'bg-hover text-ink shadow-[inset_0_0_0_1px_var(--cf-line)]'
                    : 'text-ink-3 hover:bg-surface hover:text-ink-2',
                )}
              >
                <button
                  type="button"
                  onClick={() => {
                    setConfirmDeleteSid(null)
                    setSessionId(s.session_id)
                    sessionIdRef.current = s.session_id
                    if (s.driver_id) setActiveDriver(s.driver_id)
                    setPermissionProfile(s.permission_profile === 'safe_tune' ? 'safe_tune' : 'card_dev')
                    syncDisconnectedFromSession(s)
                    setLiveModels([])
                    setLiveModes([])
                    void desktopRequest<Record<string, unknown>>({
                      op: 'agent_session_read',
                      session_id: s.session_id,
                      limit: 80,
                    })
                      .then((res) => setMessages(parseBackendMessages(res.messages)))
                      .catch((err) => onToast(err instanceof Error ? err.message : '读取会话失败', 'warn'))
                    void fetchCommandsAndMeta(s.driver_id || activeDriver, s.session_id)
                  }}
                  className="min-w-0 flex-1 truncate text-left"
                >
                  {s.title || `会话 ${idx + 1}`}
                </button>
                {confirmingDel ? (
                  <button
                    type="button"
                    title="再次点击确认删除此会话"
                    onClick={(e) => {
                      e.stopPropagation()
                      void handleDeleteSession(s.session_id)
                    }}
                    className="rounded-full bg-acc-red px-1.5 py-0 text-[10px] font-medium text-white hover:opacity-90"
                  >
                    删?
                  </button>
                ) : (
                  <button
                    type="button"
                    title="删除此会话"
                    onClick={(e) => {
                      e.stopPropagation()
                      setConfirmDeleteSid(s.session_id)
                    }}
                    className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full text-ink-3 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-slot hover:text-acc-red"
                  >
                    <X size={10} />
                  </button>
                )}
              </div>
            )
          })}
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
                  permission_profile: permissionProfile,
                })
                adoptStartedSession(res)
                setConfirmDeleteSid(null)
              } catch (err) {
                onToast(err instanceof Error ? err.message : '新建会话失败', 'warn')
              }
            }}
            className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-ink-3 transition-colors hover:bg-hover hover:text-ink"
          >
            <Plus size={13} />
          </button>
        </div>

        {/* 驱动、模型、模式、权限档位与外部 MCP 状态条 */}
        <div className="flex shrink-0 flex-wrap items-center gap-1.5 border-b border-line-soft px-3 pb-2.5">
          <Dropdown
            panelClassName="w-56"
            trigger={(o, toggle) => (
              <button
                type="button"
                onClick={toggle}
                className={cx(
                  'inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11.5px] transition-colors',
                  o ? 'bg-hover text-ink' : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
                )}
              >
                <span className="max-w-[96px] truncate font-medium text-ink">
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
                    close()
                    if (d.id === activeDriver) return
                    const prevDriver = activeDriver
                    setActiveDriver(d.id)
                    setLiveModels([])
                    setLiveModes([])
                    if (d.models[0]) setActiveModel(d.models[0].id)
                    else setActiveModel('')
                    if (sessionId) {
                      try {
                        const res = await desktopRequest<Record<string, unknown>>({
                          op: 'agent_session_switch_driver',
                          card_id: cardId,
                          active_step_id: activeStepId,
                          from_session_id: sessionId,
                          target_driver_id: d.id,
                          driver_id: d.id,
                          permission_profile: permissionProfile,
                        })
                        adoptStartedSession(res)
                        onToast(`已切换驱动至「${d.name}」`, 'ok')
                      } catch (err) {
                        setActiveDriver(prevDriver)
                        onToast(err instanceof Error ? err.message : '切换驱动失败', 'warn')
                      }
                    } else {
                      void fetchCommandsAndMeta(d.id)
                    }
                  }}
                >
                  {d.name}
                </MenuItem>
              ))
            }
          </Dropdown>

          {effectiveModels.length > 0 && (
            <Dropdown
              panelClassName="w-60"
              trigger={(o, toggle) => (
                <button
                  type="button"
                  title={`模型：${activeModelLabel}`}
                  onClick={toggle}
                  className={cx(
                    'inline-flex h-6 items-center gap-1 rounded-md px-2 font-mono text-[11px] transition-colors',
                    o ? 'bg-hover text-ink' : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
                  )}
                >
                  <span className="max-w-[92px] truncate">{activeModelLabel}</span>
                  <ChevronDown size={11} className="text-ink-3" />
                </button>
              )}
            >
              {(close) =>
                effectiveModels.map((m) => (
                  <MenuItem
                    key={m.id}
                    active={m.id === activeModel}
                    onClick={async () => {
                      close()
                      const prevModel = activeModel
                      setActiveModel(m.id)
                      if (sessionId) {
                        try {
                          const res = await desktopRequest<Record<string, unknown>>({
                            op: 'agent_session_set_config',
                            session_id: sessionId,
                            kind: 'model',
                            value: m.id,
                          })
                          if (res.session_meta) applySessionMeta(res.session_meta)
                          onToast(`已切换模型：${m.label}`, 'ok')
                        } catch (err) {
                          setActiveModel(prevModel)
                          onToast(err instanceof Error ? err.message : '切换模型失败', 'warn')
                        }
                      }
                    }}
                  >
                    <span className="truncate font-mono text-[11.5px]">{m.label}</span>
                  </MenuItem>
                ))
              }
            </Dropdown>
          )}

          {liveModes.length > 0 && (
            <Dropdown
              panelClassName="w-48"
              trigger={(o, toggle) => (
                <button
                  type="button"
                  title={`执行模式：${activeModeLabel}`}
                  onClick={toggle}
                  className={cx(
                    'inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11px] transition-colors',
                    o ? 'bg-hover text-ink' : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
                  )}
                >
                  <span className="max-w-[68px] truncate">{activeModeLabel}</span>
                  <ChevronDown size={10.5} className="text-ink-3" />
                </button>
              )}
            >
              {(close) =>
                liveModes.map((m) => (
                  <MenuItem
                    key={m.id}
                    active={m.id === activeModeId}
                    onClick={async () => {
                      close()
                      const prevMode = activeModeId
                      setActiveModeId(m.id)
                      if (sessionId) {
                        try {
                          const res = await desktopRequest<Record<string, unknown>>({
                            op: 'agent_session_set_config',
                            session_id: sessionId,
                            kind: 'mode',
                            value: m.id,
                          })
                          if (res.session_meta) applySessionMeta(res.session_meta)
                          onToast(`已切换执行模式：${m.label}`, 'ok')
                        } catch (err) {
                          setActiveModeId(prevMode)
                          onToast(err instanceof Error ? err.message : '切换模式失败', 'warn')
                        }
                      }
                    }}
                  >
                    <span className="truncate text-[12px]">{m.label}</span>
                  </MenuItem>
                ))
              }
            </Dropdown>
          )}

          {/* 权限档位切换：安全微调档 vs 卡带开发档 */}
          <button
            type="button"
            onClick={() => void handleTogglePermission()}
            title={
              permissionProfile === 'safe_tune'
                ? '安全微调档：限制仅改插槽与预设（点击切回卡带开发档）'
                : '卡带开发档：允许完整迭代卡带源码与配置（点击切为安全微调档）'
            }
            className={cx(
              'inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11px] font-medium transition-colors',
              permissionProfile === 'safe_tune'
                ? 'border border-acc-amber/35 bg-acc-amber/10 text-acc-amber'
                : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
            )}
          >
            <Shield size={10.5} />
            {permissionProfile === 'safe_tune' ? '安全微调' : '卡带开发'}
          </button>

          {/* 外部 author-mcp 实时桥接状态胶囊 */}
          <Dropdown
            align="right"
            panelClassName="w-80"
            className="ml-auto"
            trigger={(o, toggle) => (
              <button
                type="button"
                title={
                  mcpStatus.connected
                    ? `外部 MCP 已连接：${mcpStatus.clientName || 'author-mcp'}`
                    : '查看或复制外部 author-mcp 接入配置'
                }
                onClick={() => {
                  if (!o) void fetchMcpStatus(cardId)
                  toggle()
                }}
                className={cx(
                  'inline-flex h-6 items-center gap-1.5 rounded-md px-2 text-[11px] transition-colors',
                  o ? 'bg-hover text-ink' : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
                )}
              >
                <span
                  className={cx(
                    'h-1.5 w-1.5 rounded-full',
                    mcpStatus.connected ? 'bg-acc-green' : 'bg-ink-3/50',
                  )}
                />
                <span>MCP</span>
              </button>
            )}
          >
            {() => (
              <div className="space-y-2.5 p-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="flex items-center gap-1.5 text-[12px] font-semibold text-ink">
                    <Plug size={12.5} className={mcpStatus.connected ? 'text-acc-green' : 'text-ink-3'} />
                    外部 author-mcp 桥接
                  </span>
                  <span
                    className={cx(
                      'rounded px-1.5 py-0.5 text-[10.5px] font-medium',
                      mcpStatus.connected
                        ? 'bg-acc-green/12 text-acc-green'
                        : 'bg-recess text-ink-3',
                    )}
                  >
                    {mcpStatus.connected ? '已连接' : '待接入'}
                  </span>
                </div>
                {mcpStatus.connected ? (
                  <div className="rounded-lg bg-recess px-2.5 py-2 text-[11.5px] text-ink-2">
                    <div className="font-medium text-ink">{mcpStatus.clientName || '外部 MCP 客户端'}</div>
                    {mcpStatus.lastTool && (
                      <div className="mt-0.5 truncate text-[11px] text-ink-3">
                        最近调用：<span className="font-mono">{mcpStatus.lastTool}</span>
                      </div>
                    )}
                    {mcpStatus.lastSummary && (
                      <div className="mt-0.5 line-clamp-2 text-[11px] text-ink-3">{mcpStatus.lastSummary}</div>
                    )}
                  </div>
                ) : (
                  <p className="text-[11.5px] leading-relaxed text-ink-3">
                    把下方配置粘贴到 Cursor / Claude Code / Codex 等外部 AI 工具即可实时联动本设计台。
                  </p>
                )}
                {mcpStatus.mcpConfig && (
                  <div className="space-y-1.5">
                    <pre className="max-h-36 overflow-auto rounded-lg bg-recess p-2.5 font-mono text-[10.5px] leading-relaxed text-ink-2">
                      {JSON.stringify(mcpStatus.mcpConfig, null, 2)}
                    </pre>
                    <PrimaryButton
                      variant="outline"
                      className="h-7 w-full text-[11.5px]"
                      onClick={() => {
                        void navigator.clipboard?.writeText(JSON.stringify(mcpStatus.mcpConfig, null, 2))
                        onToast('已复制 author-mcp 配置 JSON', 'ok')
                      }}
                    >
                      <Copy size={11.5} />
                      复制 MCP 配置 JSON
                    </PrimaryButton>
                  </div>
                )}
              </div>
            )}
          </Dropdown>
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
                    session_id: sessionId || undefined,
                    driver_id: activeDriver,
                    permission_profile: permissionProfile,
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
            {/* 断线重连横幅 */}
            {disconnected && (
              <div className="cf-pop flex shrink-0 items-center justify-between gap-2 border-b border-acc-amber/30 bg-acc-amber/8 px-3.5 py-2 text-[12px]">
                <div className="min-w-0 flex-1">
                  <div className="font-medium text-acc-amber">会话连接已断开</div>
                  <div className="truncate text-[11px] text-ink-3">{disconnected.reason}</div>
                </div>
                {disconnected.canResume && sessionId && (
                  <PrimaryButton
                    variant="outline"
                    disabled={reconnecting}
                    onClick={() => void handleReconnect()}
                    className="h-7 shrink-0 px-2.5 text-[11.5px]"
                  >
                    {reconnecting ? <LoaderCircle size={11.5} className="animate-spin" /> : <RefreshCw size={11.5} />}
                    {reconnecting ? '续接中…' : '重新连接'}
                  </PrimaryButton>
                )}
              </div>
            )}

            <div ref={scrollRef} className="min-h-0 flex-1 space-y-3.5 overflow-auto p-4">
              {messages.length === 0 && (
                <div className="rounded-xl bg-surface p-3.5 text-[12.5px] leading-relaxed text-ink-2 shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
                  直接告诉我你想改哪一步、换什么题材或为什么觉得产出不对味，我会自动读取卡带结构、插槽与最新试跑结果并帮你改好。输入 <code className="rounded bg-recess px-1 py-0.5 font-mono text-[11.5px]">/help</code> 可查看快捷斜杠命令。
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
                      {m.thinking && (
                        <details className="rounded-lg border border-line-soft bg-recess/70 px-2.5 py-1.5">
                          <summary className="flex cursor-pointer items-center gap-1.5 text-[11.5px] font-medium text-ink-3 hover:text-ink-2">
                            <Brain size={11.5} />
                            <span>思考过程</span>
                          </summary>
                          <div className="mt-1.5 max-h-48 overflow-auto whitespace-pre-wrap break-words font-mono text-[11px] leading-relaxed text-ink-3">
                            {m.thinking}
                          </div>
                        </details>
                      )}
                      {m.toolCalls && m.toolCalls.length > 0 && (
                        <div className="flex flex-wrap gap-1.5">
                          {m.toolCalls.map((tc) => (
                            <span
                              key={tc.id}
                              className="inline-flex items-center gap-1.5 rounded-md bg-recess px-2 py-0.5 text-[11px] text-ink-2"
                            >
                              {tc.status === 'running' || tc.status === 'in_progress' ? (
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
                  <p className="mt-1.5 text-[12.5px] text-ink">{pendingPerm.title}</p>
                  {pendingPerm.description && (
                    <p className="mt-1 text-[11.5px] text-ink-3">{pendingPerm.description}</p>
                  )}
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
                  placeholder="告诉 AI 想改哪一步，或输入 /usage /model /help… (Enter 发送)"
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
