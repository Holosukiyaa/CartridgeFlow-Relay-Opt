import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { desktopRequest, listenRelayEvent, syncWindowTheme } from '../bridge/relayClient'
import { ToastStack, type ToastItem } from '../design/Primitives'
import Dashboard from './Dashboard'
import Header from './Header'
import { CreateInstanceModal, EnvHealthModal, ImageLightbox, OpsModal } from './Modals'
import RoomView from './RoomView'
import StewardDrawer from './StewardDrawer'
import VaultCurateModal, { type VaultTarget } from './VaultCurateModal'
import {
  statusInfo,
  type CatalogCard,
  type DashFilter,
  type InstanceDetail,
  type InstanceView,
  type ReleaseInfo,
  type RoomTab,
  type RuntimePageTab,
  type SupplyChainSnapshot,
  type UsageRollup,
} from './types'

const THEME_KEY = 'cf.desktop.theme'

export default function RuntimeApp() {
  const [theme, setTheme] = useState<'dark' | 'light'>(() => {
    const saved = localStorage.getItem(THEME_KEY)
    return saved === 'dark' ? 'dark' : 'light'
  })

  const [cards, setCards] = useState<CatalogCard[]>([])
  const [instances, setInstances] = useState<InstanceView[]>([])
  const [usage, setUsage] = useState<UsageRollup | null>(null)
  const [supplyChain, setSupplyChain] = useState<SupplyChainSnapshot | null>(null)
  const [releases, setReleases] = useState<ReleaseInfo[]>([])
  const [pageTab, setPageTab] = useState<RuntimePageTab>('tasks')
  const [dashFilter, setDashFilter] = useState<DashFilter>('all')

  const [activeInstanceId, setActiveInstanceId] = useState<string | null>(null)
  const [activeDetail, setActiveDetail] = useState<InstanceDetail | null>(null)
  const [roomTab, setRoomTab] = useState<RoomTab>('outputs')
  const [runningIds, setRunningIds] = useState<Set<string>>(new Set())

  const [stewardOpen, setStewardOpen] = useState(false)
  const [createOpen, setCreateOpen] = useState(false)
  const [createDefaultCard, setCreateDefaultCard] = useState<string | undefined>(undefined)
  const [envOpen, setEnvOpen] = useState(false)
  const [opsOpen, setOpsOpen] = useState(false)
  const [vaultTarget, setVaultTarget] = useState<VaultTarget | null>(null)
  const [lightbox, setLightbox] = useState<{ title: string; path: string } | null>(null)
  const [, setTick] = useState(0)
  const [toasts, setToasts] = useState<ToastItem[]>([])
  const toastIdRef = useRef(0)

  const pushToast = useCallback((text: string, tone: ToastItem['tone'] = 'info') => {
    const id = ++toastIdRef.current
    setToasts((prev) => [...prev.slice(-2), { id, text, tone }])
    window.setTimeout(() => setToasts((prev) => prev.filter((t) => t.id !== id)), 2800)
  }, [])

  useEffect(() => {
    document.documentElement.dataset.theme = theme
    localStorage.setItem(THEME_KEY, theme)
    void syncWindowTheme(theme === 'dark')
  }, [theme])

  const refreshOverview = useCallback(async () => {
    const [catRes, listRes, usageRes, relRes, scRes] = await Promise.all([
      desktopRequest<Record<string, unknown>>({ op: 'catalog' }).catch(() => ({ cards: [] })),
      desktopRequest<Record<string, unknown>>({ op: 'instance_list' }).catch(() => ({ instances: [] })),
      desktopRequest<Record<string, unknown>>({ op: 'usage_overview' }).catch(() => ({} as Record<string, unknown>)),
      desktopRequest<Record<string, unknown>>({ op: 'card_releases_list' }).catch(() => ({ releases: [] })),
      desktopRequest<Record<string, unknown>>({ op: 'runtime_supply_chain' }).catch(() => ({} as Record<string, unknown>)),
    ])
    if (Array.isArray(catRes.cards)) setCards(catRes.cards as CatalogCard[])
    if (Array.isArray(listRes.instances)) setInstances(listRes.instances as InstanceView[])
    if (usageRes.usage && typeof usageRes.usage === 'object') setUsage(usageRes.usage as UsageRollup)
    if (Array.isArray(relRes.releases)) setReleases(relRes.releases as ReleaseInfo[])
    if (scRes.ok !== false && (scRes.by_card || scRes.shared_stores)) {
      setSupplyChain({
        by_card: (scRes.by_card as SupplyChainSnapshot['by_card']) ?? {},
        shared_stores: Array.isArray(scRes.shared_stores)
          ? (scRes.shared_stores as SupplyChainSnapshot['shared_stores'])
          : [],
      })
    }
  }, [])

  const loadInstanceDetail = useCallback(
    async (instanceId: string) => {
      try {
        const res = await desktopRequest<InstanceDetail>({
          op: 'instance_detail',
          instance_id: instanceId,
        })
        setActiveDetail(res)
      } catch (err) {
        pushToast(err instanceof Error ? err.message : '读取任务详情失败', 'warn')
      }
    },
    [pushToast],
  )

  useEffect(() => {
    void refreshOverview()
    const timer = window.setInterval(() => setTick((n) => n + 1), 30_000)
    return () => window.clearInterval(timer)
  }, [refreshOverview])

  useEffect(() => {
    if (activeInstanceId) {
      void loadInstanceDetail(activeInstanceId)
    } else {
      setActiveDetail(null)
    }
  }, [activeInstanceId, loadInstanceDetail])

  // 订阅后端实时事件推送（单轮起止、预算预警、实例状态刷新）
  const activeIdRef = useRef(activeInstanceId)
  activeIdRef.current = activeInstanceId
  useEffect(() => {
    let unlisten: (() => void) | null = null
    listenRelayEvent<Record<string, unknown>>('relay:event', (ev) => {
      const kind = String(ev.kind || '')
      const reqId = String(ev.request_id || '')
      if (kind === 'instance_running' && reqId) {
        setRunningIds((prev) => new Set(prev).add(reqId))
      } else if (kind === 'instance_updated' || kind === 'instance_done' || kind.startsWith('budget_')) {
        if (reqId && ev.status && ev.status !== 'running') {
          setRunningIds((prev) => {
            const next = new Set(prev)
            next.delete(reqId)
            return next
          })
        }
        void refreshOverview()
        if (activeIdRef.current && (!reqId || reqId === activeIdRef.current)) {
          void loadInstanceDetail(activeIdRef.current)
        }
      }
    }).then((fn) => {
      unlisten = fn
    })
    return () => {
      unlisten?.()
    }
  }, [refreshOverview, loadInstanceDetail])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey
      if (mod && e.key.toLowerCase() === 'j') {
        e.preventDefault()
        setStewardOpen((v) => !v)
      } else if (e.key === 'Escape' && lightbox) {
        setLightbox(null)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [lightbox])

  const activeInstance = useMemo(() => {
    if (!activeInstanceId) return null
    return activeDetail?.instance ?? instances.find((i) => i.id === activeInstanceId) ?? null
  }, [activeInstanceId, activeDetail, instances])

  const activeCard = useMemo(
    () => (activeInstance ? cards.find((c) => c.id === activeInstance.card_id) : undefined),
    [cards, activeInstance],
  )

  const attentionCount = useMemo(
    () => instances.filter((i) => statusInfo(i).key === 'attention').length,
    [instances],
  )

  const handleToggle = useCallback(
    async (inst: InstanceView) => {
      const action = inst.status === 'active' ? 'pause' : 'resume'
      try {
        await desktopRequest({
          op: 'instance_toggle',
          instance_id: inst.id,
          action,
        })
        pushToast(action === 'pause' ? `已暂停「${inst.name}」` : `已启用「${inst.name}」`, 'ok')
        await refreshOverview()
        if (activeInstanceId === inst.id) await loadInstanceDetail(inst.id)
      } catch (err) {
        pushToast(err instanceof Error ? err.message : '切换状态失败', 'warn')
      }
    },
    [pushToast, refreshOverview, activeInstanceId, loadInstanceDetail],
  )

  const handleWake = useCallback(
    async (inst: InstanceView) => {
      setRunningIds((prev) => new Set(prev).add(inst.id))
      pushToast(`已触发「${inst.name}」运行一轮`, 'info')
      try {
        await desktopRequest({
          op: 'instance_wake',
          instance_id: inst.id,
          reason: 'manual_wake',
        })
        pushToast(`「${inst.name}」本轮执行完毕`, 'ok')
      } catch (err) {
        pushToast(err instanceof Error ? err.message : '运行任务失败', 'warn')
      } finally {
        setRunningIds((prev) => {
          const next = new Set(prev)
          next.delete(inst.id)
          return next
        })
        await refreshOverview()
        if (activeInstanceId === inst.id) await loadInstanceDetail(inst.id)
      }
    },
    [pushToast, refreshOverview, activeInstanceId, loadInstanceDetail],
  )

  const handleDelete = useCallback(
    async (inst: InstanceView) => {
      try {
        await desktopRequest({
          op: 'instance_delete',
          instance_id: inst.id,
        })
        pushToast(`已删除任务「${inst.name}」`, 'ok')
        if (activeInstanceId === inst.id) setActiveInstanceId(null)
        await refreshOverview()
      } catch (err) {
        pushToast(err instanceof Error ? err.message : '删除任务失败', 'warn')
      }
    },
    [pushToast, activeInstanceId, refreshOverview],
  )

  const toggleTheme = () => {
    const root = document.documentElement
    root.classList.add('cf-theme-fade')
    setTheme((t) => (t === 'dark' ? 'light' : 'dark'))
    window.setTimeout(() => root.classList.remove('cf-theme-fade'), 220)
  }

  return (
    <div className="flex h-full flex-col bg-canvas text-ink">
      <Header
        activeInstance={activeInstance}
        cardTitle={activeCard?.title}
        pageTab={pageTab}
        onPageTab={(t) => {
          setPageTab(t)
          setActiveInstanceId(null)
        }}
        roomTab={roomTab}
        onRoomTab={setRoomTab}
        attentionCount={attentionCount}
        runningNow={Boolean(activeInstance && runningIds.has(activeInstance.id))}
        stewardOpen={stewardOpen}
        onToggleSteward={() => setStewardOpen((v) => !v)}
        theme={theme}
        onToggleTheme={toggleTheme}
        onBack={() => setActiveInstanceId(null)}
        onOpenCreate={() => {
          setCreateDefaultCard(undefined)
          setCreateOpen(true)
        }}
        onOpenEnv={() => setEnvOpen(true)}
        onOpenOps={() => {
          void refreshOverview()
          setOpsOpen(true)
        }}
        onWakeCurrent={() => {
          if (activeInstance) void handleWake(activeInstance)
        }}
      />

      <div className="flex min-h-0 flex-1 overflow-hidden">
        {activeInstanceId && activeDetail ? (
          <RoomView
            detail={activeDetail}
            card={activeCard}
            tab={roomTab}
            runningNow={runningIds.has(activeInstanceId)}
            onRefresh={() => {
              void refreshOverview()
              void loadInstanceDetail(activeInstanceId)
            }}
            onToggle={(i) => void handleToggle(i)}
            onWake={(i) => void handleWake(i)}
            onDelete={(i) => void handleDelete(i)}
            onOpenLightbox={(title, path) => setLightbox({ title, path })}
            onToast={pushToast}
          />
        ) : (
          <Dashboard
            pageTab={pageTab}
            instances={instances}
            cards={cards}
            filter={dashFilter}
            onFilter={setDashFilter}
            usage={usage}
            supplyChain={supplyChain}
            runningIds={runningIds}
            onOpenInstance={(id) => {
              setRoomTab('outputs')
              setActiveInstanceId(id)
            }}
            onToggleInstance={(i) => void handleToggle(i)}
            onWakeInstance={(i) => void handleWake(i)}
            onCreateWithCard={(cid) => {
              setCreateDefaultCard(cid)
              setCreateOpen(true)
            }}
            onOpenOps={() => {
              void refreshOverview()
              setOpsOpen(true)
            }}
            onOpenVault={(t) => setVaultTarget(t)}
          />
        )}

        <StewardDrawer
          open={stewardOpen}
          onClose={() => setStewardOpen(false)}
          instanceId={activeInstanceId}
          instanceName={activeInstance?.name}
          onDataChanged={() => {
            void refreshOverview()
            if (activeInstanceId) void loadInstanceDetail(activeInstanceId)
          }}
          onToast={pushToast}
        />
      </div>

      <CreateInstanceModal
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        cards={cards}
        defaultCardId={createDefaultCard}
        onCreated={(newId) => {
          void refreshOverview()
          setRoomTab('outputs')
          setActiveInstanceId(newId)
        }}
        onToast={pushToast}
      />

      <EnvHealthModal open={envOpen} onClose={() => setEnvOpen(false)} onToast={pushToast} />

      <OpsModal
        open={opsOpen}
        onClose={() => setOpsOpen(false)}
        usage={usage}
        releases={releases}
        onRefresh={() => void refreshOverview()}
        onToast={pushToast}
      />

      <VaultCurateModal
        target={vaultTarget}
        onClose={() => setVaultTarget(null)}
        onChanged={() => void refreshOverview()}
        onToast={pushToast}
      />

      <ImageLightbox item={lightbox} onClose={() => setLightbox(null)} />
      <ToastStack items={toasts} />
    </div>
  )
}
