import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { desktopRequest, listenRelayEvent, syncWindowTheme } from '../bridge/relayClient'
import { ToastStack, PrimaryButton, type ToastItem } from '../design/Primitives'
import AgentDrawer, { type AgentInjectPrompt } from './AgentDrawer'
import Canvas from './Canvas'
import Header, { type AuditSummary } from './Header'
import {
  DeployModal,
  LightboxModal,
  LogsModal,
  StepInspectorModal,
  SwitcherModal,
  TrialResultModal,
  VaultModal,
} from './Modals'
import {
  buildAuthorTopology,
  buildDraftSpec,
  buildSlotModels,
  extractPresetPauseSteps,
  extractTrialError,
  hydrateTrialRecord,
  parseValidationErrors,
  syncPresetPauseSteps,
  type AuthorLogLine,
  type CardJson,
  type CatalogCard,
  type PresetItem,
  type SlotFieldModel,
  type StepNodeModel,
  type StudioPrefs,
  type TrialSummary,
  type VaultNodeModel,
  type XrayDoc,
} from './types'

const THEME_KEY = 'cf.desktop.theme'

function nowTime(): string {
  const d = new Date()
  return d.toTimeString().slice(0, 8)
}

export default function AuthorApp() {
  const [theme, setTheme] = useState<'dark' | 'light'>(() => {
    const saved = localStorage.getItem(THEME_KEY)
    return saved === 'light' ? 'light' : 'dark'
  })

  // 卡带核心状态
  const [catalogLoaded, setCatalogLoaded] = useState(false)
  const [catalog, setCatalog] = useState<CatalogCard[]>([])
  const [cardId, setCardId] = useState<string>('')
  const [cardJson, setCardJson] = useState<CardJson | null>(null)
  const [xray, setXray] = useState<XrayDoc | null>(null)
  const [presets, setPresets] = useState<PresetItem[]>([])
  const [presetId, setPresetId] = useState<string>('')
  const [defaultPresetId, setDefaultPresetId] = useState<string>('')
  const [effectiveInputs, setEffectiveInputs] = useState<Record<string, string>>({})
  const [pauseSteps, setPauseSteps] = useState<Set<string>>(new Set())
  const [dirty, setDirty] = useState(false)
  const [saving, setSaving] = useState(false)

  // 画布与节点内嵌试跑状态
  const [activeIdx, setActiveIdx] = useState(0)
  const [focusKey, setFocusKey] = useState(0)
  const [highlightedSlot, setHighlightedSlot] = useState<string | null>(null)
  const [trialsByStep, setTrialsByStep] = useState<Record<string, TrialSummary>>({})
  const [trialHistory, setTrialHistory] = useState<TrialSummary[]>([])
  const [selectedTrial, setSelectedTrial] = useState<TrialSummary | null>(null)
  const [runningStepId, setRunningStepId] = useState<string | null>(null)
  const [logs, setLogs] = useState<AuthorLogLine[]>([])
  const logIdRef = useRef(0)

  // 辅助面板与弹窗状态（无底部挤压窄栏：节点内直接展示缩略与摘要，点击弹出宽敞大结果窗）
  const [picker, setPicker] = useState(false)
  const [agentOpen, setAgentOpen] = useState(false)
  const [mcpStatus, setMcpStatus] = useState<{ connected: boolean; clientName: string }>({
    connected: false,
    clientName: '',
  })
  const [agentPrompt, setAgentPrompt] = useState<AgentInjectPrompt | null>(null)
  const promptKeyRef = useRef(0)
  const cardIdRef = useRef(cardId)
  cardIdRef.current = cardId
  const activeIdxRef = useRef(activeIdx)
  activeIdxRef.current = activeIdx
  const presetIdRef = useRef(presetId)
  presetIdRef.current = presetId
  const [prefs, setPrefs] = useState<StudioPrefs>({ edgeFlow: true, grid: true })
  const [audit, setAudit] = useState<AuditSummary>({ loading: false, valid: null, issues: [] })

  const [switcherOpen, setSwitcherOpen] = useState(false)
  const [deployOpen, setDeployOpen] = useState(false)
  const [resultModalIdx, setResultModalIdx] = useState<number | null>(null)
  const [logsOpen, setLogsOpen] = useState(false)
  const [inspectIdx, setInspectIdx] = useState<number | null>(null)
  const [openVault, setOpenVault] = useState<VaultNodeModel | null>(null)
  const [lightbox, setLightbox] = useState<{ title: string; path: string } | null>(null)
  const [toasts, setToasts] = useState<ToastItem[]>([])
  const toastIdRef = useRef(0)

  const pushToast = useCallback((text: string, tone: ToastItem['tone'] = 'info') => {
    const id = ++toastIdRef.current
    setToasts((prev) => [...prev.slice(-2), { id, text, tone }])
    window.setTimeout(() => setToasts((prev) => prev.filter((t) => t.id !== id)), 2800)
  }, [])

  const pushLog = useCallback((stepId: string, level: AuthorLogLine['level'], message: string) => {
    setLogs((prev) => [...prev.slice(-240), { id: ++logIdRef.current, time: nowTime(), stepId, level, message }])
  }, [])

  useEffect(() => {
    document.documentElement.dataset.theme = theme
    localStorage.setItem(THEME_KEY, theme)
    void syncWindowTheme(theme === 'dark')
  }, [theme])

  const activeCatalogCard = useMemo(() => catalog.find((c) => c.id === cardId), [catalog, cardId])
  const activePreset = useMemo(() => presets.find((p) => p.id === presetId), [presets, presetId])

  const slotModels = useMemo(
    () => buildSlotModels(activeCatalogCard, cardJson, xray, effectiveInputs),
    [activeCatalogCard, cardJson, xray, effectiveInputs],
  )

  const { nodes, vaults } = useMemo(
    () => buildAuthorTopology(cardJson, xray, activePreset, trialsByStep, runningStepId),
    [cardJson, xray, activePreset, trialsByStep, runningStepId],
  )

  const activeStep = nodes[activeIdx]

  const draftSpec = useMemo(
    () => (cardJson ? buildDraftSpec(cardJson, activeCatalogCard, xray, effectiveInputs) : null),
    [cardJson, activeCatalogCard, xray, effectiveInputs],
  )

  const loadStepTrial = useCallback(async (cid: string, stepId: string) => {
    if (!cid || !stepId) return
    try {
      const listRes = await desktopRequest<Record<string, unknown>>({
        op: 'author_trial_list',
        step_id: stepId,
        limit: 12,
      })
      const raw = Array.isArray(listRes.trials) ? (listRes.trials as TrialSummary[]) : []
      const filtered = raw
        .filter((t) => !t.card_id || t.card_id === cid)
        .map((t) => ({ ...t, trial_id: t.trial_id || t.id || '' }))
        .filter((t) => Boolean(t.trial_id))
        .sort((a, b) => (b.epoch ?? 0) - (a.epoch ?? 0))
      setTrialHistory(filtered)
      if (filtered[0]?.trial_id) {
        try {
          const det = await desktopRequest<Record<string, unknown>>(
            {
              op: 'author_trial_read',
              trial_id: filtered[0].trial_id,
              include_logs: true,
              include_output: true,
              include_images: false,
            },
            { allowBusinessError: true },
          )
          const trialObj = hydrateTrialRecord(det, filtered[0]) ?? filtered[0]
          setSelectedTrial(trialObj)
          setTrialsByStep((prev) => ({ ...prev, [stepId]: trialObj }))
        } catch {
          setSelectedTrial(filtered[0])
          setTrialsByStep((prev) => ({ ...prev, [stepId]: filtered[0] }))
        }
      } else {
        setSelectedTrial(null)
      }
    } catch {
      setTrialHistory([])
      setSelectedTrial(null)
    }
  }, [])

  const applyPresetState = useCallback(
    (preset: PresetItem | undefined, catCard: CatalogCard | undefined, cJson: CardJson | null) => {
      const merged: Record<string, string> = {}
      for (const inp of catCard?.inputs ?? []) {
        if (inp.key && inp.default !== undefined) merged[inp.key] = String(inp.default)
      }
      if (cJson?.inputs) {
        for (const [k, spec] of Object.entries(cJson.inputs)) {
          if (merged[k] === undefined && typeof spec.default === 'string') merged[k] = spec.default
        }
      }
      if (preset?.inputs) {
        for (const [k, v] of Object.entries(preset.inputs)) {
          if (v !== undefined && v !== null) merged[k] = String(v)
        }
      }
      setEffectiveInputs(merged)
      setPauseSteps(extractPresetPauseSteps(preset))
      setDirty(false)
    },
    [],
  )

  const loadCard = useCallback(
    async (cid: string, catList?: CatalogCard[], opts?: { preservePosition?: boolean }) => {
      if (!cid) return
      try {
        const [insp, xr, pr] = await Promise.all([
          desktopRequest<Record<string, unknown>>({ op: 'inspect', card_id: cid }),
          desktopRequest<Record<string, unknown>>({ op: 'author_xray', card_id: cid }),
          desktopRequest<Record<string, unknown>>({ op: 'author_presets_list', card_id: cid }),
        ])
        const cJson = (insp.card as CardJson) ?? null
        const xDoc = (xr as unknown as XrayDoc) ?? null
        const pDoc = (pr.presets_doc as Record<string, unknown>) ?? pr
        const defPid = typeof pDoc.default_preset_id === 'string' ? pDoc.default_preset_id : ''
        const rawList = Array.isArray(pDoc.presets) ? (pDoc.presets as PresetItem[]) : []
        const pList = rawList.map((x) => ({
          ...x,
          is_default: x.is_default === true || (Boolean(defPid) && x.id === defPid),
        }))

        const sameCard = Boolean(opts?.preservePosition && cardIdRef.current === cid)
        const preservedPreset = sameCard ? pList.find((x) => x.id === presetIdRef.current) : undefined
        const defPreset =
          preservedPreset ??
          pList.find((x) => x.is_default) ??
          pList.find((x) => x.id === defPid) ??
          pList[0]

        const stepsArr = Array.isArray(cJson?.steps) ? cJson.steps : []
        const nextIdx = sameCard
          ? Math.min(Math.max(0, activeIdxRef.current), Math.max(0, stepsArr.length - 1))
          : 0

        const catCard = (catList ?? catalog).find((c) => c.id === cid)
        setCardId(cid)
        setCardJson(cJson)
        setXray(xDoc)
        setPresets(pList)
        setDefaultPresetId(defPid || defPreset?.id || '')
        setPresetId(defPreset?.id ?? '')
        setActiveIdx(nextIdx)
        if (!sameCard) {
          setSelectedTrial(null)
          setTrialHistory([])
        }
        applyPresetState(defPreset, catCard, cJson)

        // 为画布每个步骤补全最新一次试跑摘要（用于直接内嵌显示在节点卡片里）
        const allTrialsRes = await desktopRequest<Record<string, unknown>>(
          { op: 'author_trial_list', limit: 60 },
          { allowBusinessError: true },
        ).catch(() => ({ trials: [] }))
        const map: Record<string, TrialSummary> = {}
        const allArr = (Array.isArray(allTrialsRes.trials) ? (allTrialsRes.trials as TrialSummary[]) : [])
          .map((t) => ({ ...t, trial_id: t.trial_id || t.id || '' }))
          .sort((a, b) => (b.epoch ?? 0) - (a.epoch ?? 0))
        for (const t of allArr) {
          if (t.card_id && t.card_id !== cid) continue
          if (t.step_id && !map[t.step_id]) {
            map[t.step_id] = t
          }
        }
        setTrialsByStep(map)
        // 并行读取各已跑步骤的真实产出详情，使节点内缩略图与白话摘要立即可见
        const hydrateIds = Object.entries(map).slice(0, 8)
        void Promise.all(
          hydrateIds.map(async ([sid, summary]) => {
            const tid = summary.trial_id || summary.id
            if (!tid) return
            try {
              const det = await desktopRequest<Record<string, unknown>>(
                { op: 'author_trial_read', trial_id: tid, include_logs: false, include_output: true, include_images: false },
                { allowBusinessError: true },
              )
              const full = hydrateTrialRecord(det, summary) ?? summary
              setTrialsByStep((prev) => ({
                ...prev,
                [sid]: full,
              }))
            } catch {
              // 保留摘要即可
            }
          }),
        )

        const targetStepId = stepsArr[nextIdx]?.id ?? stepsArr[0]?.id
        if (targetStepId) {
          void loadStepTrial(cid, String(targetStepId))
        }
        if (!sameCard) {
          pushLog('system', 'info', `已加载卡带「${cJson?.title || catCard?.title || cid}」`)
        }
      } catch (err) {
        pushToast(err instanceof Error ? err.message : '加载卡带失败', 'warn')
      }
    },
    [catalog, applyPresetState, loadStepTrial, pushLog, pushToast],
  )

  useEffect(() => {
    void desktopRequest<Record<string, unknown>>({ op: 'catalog' })
      .then((res) => {
        const cards = Array.isArray(res.cards) ? (res.cards as CatalogCard[]) : []
        setCatalog(cards)
        setCatalogLoaded(true)
        const preferred = cards.find((c) => c.id === 'viral-kernel-forge') ?? cards[0]
        if (preferred) void loadCard(preferred.id, cards)
      })
      .catch((err) => {
        setCatalogLoaded(true)
        pushLog('system', 'warn', err instanceof Error ? err.message : '未连接到桌面宿主')
      })
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  useEffect(() => {
    let unlisten: (() => void) | null = null
    listenRelayEvent<Record<string, unknown>>('relay:event', (ev) => {
      const kind = String(ev.kind || ev.type || '')
      if (kind === 'step' && ev.step_id) {
        pushLog(String(ev.step_id), 'info', `步骤 ${String(ev.step_id)}：${String(ev.status || '推进中')}`)
      }
    }).then((fn) => {
      unlisten = fn
    })
    return () => {
      unlisten?.()
    }
  }, [pushLog])

  const selectStep = useCallback(
    (idx: number, focus = true) => {
      setActiveIdx(idx)
      if (focus) setFocusKey((k) => k + 1)
      const st = nodes[idx]
      if (st && cardId) {
        void loadStepTrial(cardId, st.id)
      }
    },
    [nodes, cardId, loadStepTrial],
  )

  const openStepResultModal = useCallback(
    (idx: number) => {
      setActiveIdx(idx)
      const st = nodes[idx]
      if (st && cardId) {
        setSelectedTrial(trialsByStep[st.id] ?? null)
        void loadStepTrial(cardId, st.id)
      }
      setResultModalIdx(idx)
    },
    [nodes, cardId, trialsByStep, loadStepTrial],
  )

  const handleSavePreset = useCallback(async () => {
    if (!cardId || !activePreset) return
    setSaving(true)
    try {
      const updatedPreset = syncPresetPauseSteps(activePreset, effectiveInputs, pauseSteps)
      const upsertRes = await desktopRequest<Record<string, unknown>>({
        op: 'author_preset_upsert',
        card_id: cardId,
        preset: updatedPreset,
      })
      if (draftSpec) {
        await desktopRequest(
          { op: 'author_sync_draft', card_id: cardId, draft: draftSpec },
          { allowBusinessError: true },
        ).catch(() => {})
      }
      const pDoc = (upsertRes.presets_doc as Record<string, unknown> | undefined) ?? undefined
      if (pDoc && Array.isArray(pDoc.presets)) {
        const defPid = typeof pDoc.default_preset_id === 'string' ? pDoc.default_preset_id : defaultPresetId
        setDefaultPresetId(defPid)
        setPresets(
          (pDoc.presets as PresetItem[]).map((x) => ({
            ...x,
            is_default: x.is_default === true || (Boolean(defPid) && x.id === defPid),
          })),
        )
      } else {
        setPresets((prev) => prev.map((p) => (p.id === updatedPreset.id ? updatedPreset : p)))
      }
      setDirty(false)
      pushToast(`已保存到预设「${updatedPreset.name}」`, 'ok')
    } catch (err) {
      pushToast(err instanceof Error ? err.message : '保存预设失败', 'warn')
    } finally {
      setSaving(false)
    }
  }, [cardId, activePreset, effectiveInputs, pauseSteps, draftSpec, defaultPresetId, pushToast])

  const handleRunStep = useCallback(
    async (stepIdx: number, runDownstream = false) => {
      const target = nodes[stepIdx]
      if (!target || !cardJson || runningStepId) return
      setActiveIdx(stepIdx)
      setRunningStepId(target.id)
      pushLog(target.id, 'info', `${runDownstream ? '连续试跑到终点' : '开始试跑'}：${target.no} ${target.label}`)

      try {
        const inlinePreset = activePreset
          ? syncPresetPauseSteps(activePreset, effectiveInputs, pauseSteps)
          : null
        const res = await desktopRequest<Record<string, unknown>>(
          {
            op: 'author_step_trial',
            card: cardJson,
            step_id: target.id,
            default_inputs: effectiveInputs,
            overrides: effectiveInputs,
            preset_id: presetId || null,
            preset: inlinePreset,
            stop_after: runDownstream ? null : target.id,
            downstream: runDownstream,
            auto_upstream: true,
          },
          { allowBusinessError: true },
        )
        const trialObj = hydrateTrialRecord(res)
        if (trialObj && trialObj.trial_id) {
          setSelectedTrial(trialObj)
          setTrialsByStep((prev) => ({ ...prev, [target.id]: trialObj }))
          void loadStepTrial(cardId, target.id)

          const isErr = trialObj.ok === false || trialObj.status === 'failed' || trialObj.status === 'error'
          if (isErr) {
            const errInfo = extractTrialError(trialObj)
            const msg = errInfo?.message || '本次试跑执行异常'
            pushLog(target.id, 'err', `试跑异常：${msg}`)
            pushToast(`「${target.label}」试跑异常，点开节点查看详情与日志`, 'warn')
          } else {
            pushLog(target.id, 'ok', `试跑完成：${target.no} ${target.label}`)
            pushToast(`「${target.label}」试跑完成，结果已显示在节点内`, 'ok')
          }
        } else {
          const errObj = res.error && typeof res.error === 'object' ? (res.error as Record<string, unknown>) : null
          const msg = String(errObj?.message ?? res.error_message ?? res.message ?? '试跑执行失败')
          pushLog(target.id, 'err', msg)
          pushToast(msg, 'warn')
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : '试跑执行失败'
        pushLog(target.id, 'err', msg)
        pushToast(msg, 'warn')
      } finally {
        setRunningStepId(null)
      }
    },
    [nodes, cardJson, runningStepId, activePreset, effectiveInputs, pauseSteps, presetId, cardId, loadStepTrial, pushLog, pushToast],
  )

  const runContractAudit = useCallback(async () => {
    if (!draftSpec) return
    setAudit({ loading: true, valid: null, issues: [] })
    try {
      const res = await desktopRequest<Record<string, unknown>>(
        { op: 'author_validate_draft', draft: draftSpec },
        { allowBusinessError: true },
      )
      const isOk = res.valid === true
      setAudit({ loading: false, valid: isOk, issues: isOk ? [] : parseValidationErrors(res) })
    } catch (e) {
      setAudit({ loading: false, valid: false, issues: [e instanceof Error ? e.message : '体检失败'] })
    }
  }, [draftSpec])

  const injectToAi = useCallback(
    (text: string, autoSend = false, refs: string[] = [], pickedContext?: Record<string, unknown> | null) => {
      setAgentOpen(true)
      setAgentPrompt({ key: ++promptKeyRef.current, text, refs, pickedContext, autoSend })
    },
    [],
  )

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement
      const typing = el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable
      const mod = e.ctrlKey || e.metaKey
      if (mod && e.key.toLowerCase() === 's') {
        e.preventDefault()
        if (dirty) void handleSavePreset()
        return
      }
      if (mod && e.key.toLowerCase() === 'j') {
        e.preventDefault()
        setAgentOpen((v) => !v)
        return
      }
      if (
        mod &&
        e.key === 'Enter' &&
        !switcherOpen &&
        !deployOpen &&
        inspectIdx === null &&
        resultModalIdx === null &&
        !openVault
      ) {
        e.preventDefault()
        void handleRunStep(activeIdx, false)
        return
      }
      if (typing) return
      if (e.key === 'Escape' && picker) setPicker(false)
      if (e.key === 'ArrowLeft') selectStep(Math.max(0, activeIdx - 1), true)
      if (e.key === 'ArrowRight') selectStep(Math.min(Math.max(0, nodes.length - 1), activeIdx + 1), true)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [
    dirty,
    handleSavePreset,
    switcherOpen,
    deployOpen,
    inspectIdx,
    resultModalIdx,
    openVault,
    activeIdx,
    handleRunStep,
    picker,
    selectStep,
    nodes.length,
  ])

  const toggleTheme = () => {
    const root = document.documentElement
    root.classList.add('cf-theme-fade')
    setTheme((t) => (t === 'dark' ? 'light' : 'dark'))
    window.setTimeout(() => root.classList.remove('cf-theme-fade'), 260)
  }

  return (
    <div className="flex h-full flex-col bg-canvas text-ink">
      <Header
        cardName={cardJson?.title || activeCatalogCard?.title || cardId}
        presetName={activePreset?.name ?? ''}
        dirty={dirty}
        saving={saving}
        onSave={() => void handleSavePreset()}
        onOpenSwitcher={() => setSwitcherOpen(true)}
        nodes={nodes}
        activeIdx={activeIdx}
        onSelectStep={(i) => selectStep(i, true)}
        picker={picker}
        onTogglePicker={() => setPicker((v) => !v)}
        agentOpen={agentOpen}
        onToggleAgent={() => setAgentOpen((v) => !v)}
        mcpConnected={mcpStatus.connected}
        mcpClientName={mcpStatus.clientName}
        theme={theme}
        onToggleTheme={toggleTheme}
        onOpenDeploy={() => setDeployOpen(true)}
        audit={audit}
        onRunAudit={() => void runContractAudit()}
        prefs={prefs}
        onPrefs={setPrefs}
      />

      {/* 100% 满屏高度画布 + 可折叠右侧 AI 助手（彻底移除拥挤的底部试跑窄条） */}
      <div className="flex min-h-0 flex-1">
        <main className="flex min-w-0 flex-1 flex-col">
          {catalogLoaded && catalog.length === 0 ? (
            <div className="flex min-h-0 flex-1 items-center justify-center bg-canvas px-6">
              <div
                className="w-full max-w-[440px] rounded-2xl border border-line bg-surface px-7 py-8 text-center"
                style={{ boxShadow: 'var(--cf-shadow)' }}
              >
                <div className="text-[16px] font-semibold text-ink">当前工作区还没有卡带</div>
                <p className="mt-2 text-[13px] leading-[1.6] text-ink-3">
                  已为你准备好空白工作区。先新建第一张卡带，或使用 <span className="font-mono text-ink-2">--config</span> 切换到已有工作区。
                </p>
                <div className="mt-5 flex items-center justify-center gap-2">
                  <PrimaryButton variant="run" onClick={() => setSwitcherOpen(true)} className="px-4">
                    新建第一张卡带
                  </PrimaryButton>
                </div>
              </div>
            </div>
          ) : (
            <Canvas
            cardId={cardId}
            presetName={activePreset?.name ?? ''}
            nodes={nodes}
            vaults={vaults}
            slots={slotModels}
            pauseSteps={pauseSteps}
            activeIdx={activeIdx}
            highlightedSlot={highlightedSlot}
            picker={picker}
            prefs={prefs}
            focusKey={focusKey}
            trialRunning={Boolean(runningStepId)}
            logCount={logs.length}
            onSelectStep={(i) => selectStep(i, false)}
            onSelectSlotOption={(key, value) => {
              setEffectiveInputs((prev) => ({ ...prev, [key]: value }))
              setHighlightedSlot(key)
              setDirty(true)
              pushToast('已切换选项（点顶部「保存修改」写入预设）', 'ok')
            }}
            onAskAiForSlot={(slot: SlotFieldModel, step: StepNodeModel) => {
              injectToAi(
                `请帮我修改步骤「${step.no} ${step.label}」里的「${slot.label}」（当前为：${slot.value || '默认'}），改为：`,
                false,
                [`设置项 · ${slot.label}`],
                { kind: 'slot', step_id: step.id, input_key: slot.key },
              )
            }}
            onAskAiPick={(label, ctx) => {
              setPicker(false)
              injectToAi('', false, [label], ctx)
              pushToast(`已定位「${label}」，在右侧输入你想改的内容`)
            }}
            onTogglePauseAfter={(sid) => {
              setPauseSteps((prev) => {
                const next = new Set(prev)
                if (next.has(sid)) next.delete(sid)
                else next.add(sid)
                return next
              })
              setDirty(true)
            }}
            onRunStep={(i) => void handleRunStep(i, false)}
            onRunDownstream={() => void handleRunStep(activeIdx, true)}
            onOpenStepResult={(i) => openStepResultModal(i)}
            onInspectStep={(i) => setInspectIdx(i)}
            onOpenVault={(v) => setOpenVault(v)}
            onOpenLogs={() => setLogsOpen(true)}
            onClearHighlight={() => setHighlightedSlot(null)}
          />
          )}
        </main>

        <AgentDrawer
          open={agentOpen}
          onClose={() => setAgentOpen(false)}
          cardId={cardId}
          activeStepId={activeStep?.id ?? ''}
          latestTrialId={selectedTrial?.trial_id}
          draftSnapshot={draftSpec}
          presetSnapshot={activePreset ?? null}
          injectPrompt={agentPrompt}
          onCardChanged={() => {
            if (cardIdRef.current) void loadCard(cardIdRef.current, undefined, { preservePosition: true })
          }}
          onMcpStatusChange={(connected, clientName) => {
            setMcpStatus((prev) =>
              prev.connected === connected && prev.clientName === (clientName || '')
                ? prev
                : { connected, clientName: clientName || '' },
            )
          }}
          onToast={pushToast}
        />
      </div>

      {/* 宽敞的试跑结果大视窗（从节点结果卡一键打开，绝不挤在底部窄缝里） */}
      <TrialResultModal
        step={resultModalIdx !== null ? (nodes[resultModalIdx] ?? null) : null}
        trial={selectedTrial}
        trialHistory={trialHistory}
        trialRunning={Boolean(runningStepId)}
        onClose={() => setResultModalIdx(null)}
        onRunAgain={() => {
          if (resultModalIdx !== null) void handleRunStep(resultModalIdx, false)
        }}
        onSelectHistory={async (tid) => {
          const fallback = trialHistory.find((h) => (h.trial_id || h.id) === tid)
          try {
            const det = await desktopRequest<Record<string, unknown>>(
              { op: 'author_trial_read', trial_id: tid, include_logs: true, include_output: true, include_images: false },
              { allowBusinessError: true },
            )
            const hydrated = hydrateTrialRecord(det, fallback)
            if (hydrated) setSelectedTrial(hydrated)
          } catch (e) {
            pushToast(e instanceof Error ? e.message : '读取历史试跑失败', 'warn')
          }
        }}
        onToggleLock={async () => {
          if (!selectedTrial?.trial_id) return
          if (selectedTrial.is_locked) {
            pushToast('该试跑结果已转正锁定，如需更换请重新试跑后锁定新样本', 'info')
            return
          }
          try {
            await desktopRequest({
              op: 'author_trial_promote',
              trial_id: selectedTrial.trial_id,
              step_id: activeStep?.id || selectedTrial.step_id || undefined,
              reason: '作者设计台一键转正锁定',
            })
            const updated: TrialSummary = { ...selectedTrial, is_locked: true }
            setSelectedTrial(updated)
            setTrialHistory((prev) =>
              prev.map((h) => ({ ...h, is_locked: (h.trial_id || h.id) === selectedTrial.trial_id })),
            )
            if (activeStep) setTrialsByStep((prev) => ({ ...prev, [activeStep.id]: updated }))
            pushToast('已转正锁定为基准样本（已追加写入 CHANGELOG.md）', 'ok')
          } catch (e) {
            pushToast(e instanceof Error ? e.message : '转正锁定失败', 'warn')
          }
        }}
        onAskAi={(prompt, autoSend) => {
          setResultModalIdx(null)
          injectToAi(prompt, Boolean(autoSend))
        }}
        onOpenLightbox={(title, path) => setLightbox({ title, path })}
      />

      <LogsModal
        open={logsOpen}
        onClose={() => setLogsOpen(false)}
        logs={logs}
        onClear={() => setLogs([])}
        activeTrial={selectedTrial}
        activeStepLabel={activeStep ? `${activeStep.no} ${activeStep.label}` : ''}
      />

      <SwitcherModal
        open={switcherOpen}
        onClose={() => setSwitcherOpen(false)}
        cards={catalog}
        activeCardId={cardId}
        presets={presets}
        activePresetId={presetId}
        defaultPresetId={defaultPresetId}
        onSelectCard={(cid) => void loadCard(cid)}
        onSelectPreset={(pid) => {
          setPresetId(pid)
          const pr = presets.find((p) => p.id === pid)
          applyPresetState(pr, activeCatalogCard, cardJson)
          pushToast(`已切换到预设「${pr?.name ?? pid}」`, 'ok')
        }}
        onSetDefaultPreset={async (pr) => {
          try {
            const res = await desktopRequest<Record<string, unknown>>({
              op: 'author_preset_upsert',
              card_id: cardId,
              preset: pr,
              set_default: true,
            })
            const pDoc = res.presets_doc as Record<string, unknown> | undefined
            const defPid = typeof pDoc?.default_preset_id === 'string' ? pDoc.default_preset_id : pr.id
            setDefaultPresetId(defPid)
            setPresets((prev) => prev.map((x) => ({ ...x, is_default: x.id === defPid })))
            pushToast(`已将「${pr.name}」设为默认预设`, 'ok')
          } catch (e) {
            pushToast(e instanceof Error ? e.message : '设置默认失败', 'warn')
          }
        }}
        onCreateCard={async (title, goal) => {
          const res = await desktopRequest<Record<string, unknown>>({
            op: 'author_card_scaffold',
            title,
            goal,
          })
          const newId = String(res.card_id ?? (res.card as Record<string, unknown>)?.id ?? '')
          const catRes = await desktopRequest<Record<string, unknown>>({ op: 'catalog' })
          const cards = Array.isArray(catRes.cards) ? (catRes.cards as CatalogCard[]) : []
          setCatalog(cards)
          if (newId) await loadCard(newId, cards)
          pushToast(`已新建卡带「${title}」`, 'ok')
        }}
        onDeleteCard={async (card) => {
          try {
            await desktopRequest<Record<string, unknown>>({
              op: 'author_card_delete',
              card_id: card.id,
            })
            const catRes = await desktopRequest<Record<string, unknown>>({ op: 'catalog' })
            const cards = Array.isArray(catRes.cards) ? (catRes.cards as CatalogCard[]) : []
            setCatalog(cards)
            if (card.id === cardId) {
              if (cards[0]) {
                await loadCard(cards[0].id, cards)
              } else {
                setCardId('')
                setCardJson(null)
                setXray(null)
                setPresets([])
                setPresetId('')
                setDefaultPresetId('')
                setTrialsByStep({})
                setTrialHistory([])
                setSelectedTrial(null)
              }
            }
            pushToast(`已删除卡带「${card.title || card.id}」`, 'ok')
          } catch (e) {
            pushToast(e instanceof Error ? e.message : '删除卡带失败', 'warn')
          }
        }}
      />

      <VaultModal
        vault={openVault}
        cardId={cardId}
        onClose={() => setOpenVault(null)}
        onAskAi={(prompt) => injectToAi(prompt, false)}
        onOpenLightbox={(title, path) => setLightbox({ title, path })}
      />

      <StepInspectorModal
        step={inspectIdx !== null ? (nodes[inspectIdx] ?? null) : null}
        cardId={cardId}
        slots={slotModels}
        onClose={() => setInspectIdx(null)}
        onAskAi={(prompt) => injectToAi(prompt, false)}
      />

      <DeployModal
        open={deployOpen}
        onClose={() => setDeployOpen(false)}
        cardTitle={cardJson?.title || activeCatalogCard?.title || cardId}
        draftSpec={draftSpec}
        onToast={pushToast}
      />

      <LightboxModal item={lightbox} onClose={() => setLightbox(null)} />
      <ToastStack items={toasts} />
    </div>
  )
}
