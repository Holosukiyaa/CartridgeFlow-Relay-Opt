import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowUpRight,
  BookOpen,
  Check,
  ChevronDown,
  Crosshair,
  Database,
  Expand,
  FastForward,
  Film,
  FolderOpen,
  Image as ImageIcon,
  Info,
  LoaderCircle,
  Lock,
  Maximize,
  Minus,
  Pause,
  Play,
  Plus,
  ScrollText,
  SlidersHorizontal,
  Sparkles,
  TriangleAlert,
  Wrench,
} from 'lucide-react'
import { toMediaUrl } from '../bridge/mediaUrl'
import { formatDurationMs } from '../design/HumanDataView'
import { PrimaryButton, cx } from '../design/Primitives'
import type { SlotFieldModel, StepNodeModel, StudioPrefs, VaultNodeModel } from './types'

const COLS = 4
const NODE_W = 326
const DEFAULT_NODE_H = 166
const DEFAULT_VAULT_H = 56
const GAP_X = 28
const ROW_GUTTER = 44
const VAULT_STEM_GAP = 8
const VAULT_STACK_GAP = 6
const BUS_OUTSET = 18

export type LayoutMode = 'flow' | 'h'
type Pt = { x: number; y: number }

interface NodeBox {
  x: number
  y: number
  w: number
  h: number
}

interface EdgeGeom {
  d: string
  s: Pt
  t: Pt
  mid: Pt
  arrow: string
}

function roundedOrthPath(pts: Pt[], radius = 12): string {
  if (pts.length < 2) return ''
  let d = `M ${pts[0].x} ${pts[0].y}`
  for (let i = 1; i < pts.length - 1; i++) {
    const prev = pts[i - 1]
    const curr = pts[i]
    const next = pts[i + 1]
    const dx1 = curr.x - prev.x
    const dy1 = curr.y - prev.y
    const len1 = Math.hypot(dx1, dy1)
    const dx2 = next.x - curr.x
    const dy2 = next.y - curr.y
    const len2 = Math.hypot(dx2, dy2)
    if (len1 < 0.01 || len2 < 0.01) continue
    const r = Math.min(radius, len1 / 2, len2 / 2)
    const p1 = { x: curr.x - (dx1 / len1) * r, y: curr.y - (dy1 / len1) * r }
    const p2 = { x: curr.x + (dx2 / len2) * r, y: curr.y + (dy2 / len2) * r }
    d += ` L ${p1.x} ${p1.y} Q ${curr.x} ${curr.y} ${p2.x} ${p2.y}`
  }
  const last = pts[pts.length - 1]
  d += ` L ${last.x} ${last.y}`
  return d
}

function formatSlotDisplayValue(raw: string): string {
  // 把紧贴的英文逗号换成自然断行友好的顿号，避免中文词组从中间劈断（如“故 / 事”）
  if (raw.includes(',') && !/\d,\d/.test(raw) && !/^https?:\/\//i.test(raw)) {
    return raw
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean)
      .join('、')
  }
  return raw
}

function leftArrowHead(tx: number, ty: number): string {
  return `M ${tx - 6} ${ty - 3.75} L ${tx - 1} ${ty} L ${tx - 6} ${ty + 3.75}`
}

export default function Canvas({
  cardId,
  nodes,
  vaults,
  slots,
  pauseSteps,
  activeIdx,
  highlightedSlot,
  picker,
  prefs,
  focusKey,
  trialRunning,
  logCount,
  onSelectStep,
  onSelectSlotOption,
  onAskAiForSlot,
  onAskAiPick,
  onTogglePauseAfter,
  onRunStep,
  onRunDownstream,
  onOpenStepResult,
  onInspectStep,
  onOpenVault,
  onOpenLogs,
  onClearHighlight,
}: {
  cardId: string
  presetName: string
  nodes: StepNodeModel[]
  vaults: VaultNodeModel[]
  slots: Record<string, SlotFieldModel>
  pauseSteps: Set<string>
  activeIdx: number
  highlightedSlot: string | null
  picker: boolean
  prefs: StudioPrefs
  focusKey: number
  trialRunning: boolean
  logCount: number
  onSelectStep: (idx: number) => void
  onSelectSlotOption: (slotKey: string, value: string) => void
  onAskAiForSlot: (slot: SlotFieldModel, step: StepNodeModel) => void
  onAskAiPick: (label: string, ctx: Record<string, unknown>) => void
  onTogglePauseAfter: (stepId: string) => void
  onRunStep: (idx: number) => void
  onRunDownstream: () => void
  onOpenStepResult: (idx: number) => void
  onInspectStep: (idx: number) => void
  onOpenVault: (v: VaultNodeModel) => void
  onOpenLogs: () => void
  onClearHighlight: () => void
}) {
  const wrapRef = useRef<HTMLDivElement>(null)
  const [layout, setLayout] = useState<LayoutMode>('flow')
  const [size, setSize] = useState({ w: 0, h: 0 })
  const [view, setView] = useState({ x: 40, y: 52, k: 1 })
  const [anim, setAnim] = useState(false)
  const [panning, setPanning] = useState(false)
  const [openMenu, setOpenMenu] = useState<{ stepIdx: number; slotKey: string } | null>(null)

  const [nodeHeights, setNodeHeights] = useState<Record<string, number>>({})
  const [vaultHeights, setVaultHeights] = useState<Record<string, number>>({})
  const nodeEls = useRef<Map<string, HTMLDivElement>>(new Map())
  const vaultEls = useRef<Map<string, HTMLButtonElement>>(new Map())

  const animTimer = useRef<number>(0)
  const drag = useRef<{ x: number; y: number; vx: number; vy: number; moved: boolean } | null>(null)
  const viewRef = useRef(view)
  viewRef.current = view

  useLayoutEffect(() => {
    const measure = () => {
      setNodeHeights((prev) => {
        let changed = false
        const next: Record<string, number> = { ...prev }
        nodeEls.current.forEach((el, id) => {
          const h = Math.ceil(el.offsetHeight)
          if (h > 40 && Math.abs((prev[id] ?? 0) - h) > 1) {
            next[id] = h
            changed = true
          }
        })
        return changed ? next : prev
      })
      setVaultHeights((prev) => {
        let changed = false
        const next: Record<string, number> = { ...prev }
        vaultEls.current.forEach((el, id) => {
          const h = Math.ceil(el.offsetHeight)
          if (h > 30 && Math.abs((prev[id] ?? 0) - h) > 1) {
            next[id] = h
            changed = true
          }
        })
        return changed ? next : prev
      })
    }

    measure()
    const ro = new ResizeObserver(measure)
    nodeEls.current.forEach((el) => ro.observe(el))
    vaultEls.current.forEach((el) => ro.observe(el))
    return () => ro.disconnect()
  }, [nodes, vaults, slots, openMenu])

  const { nodeBoxes, vaultBoxes, rowBottoms, graphBounds } = useMemo(() => {
    const vaultsByStep = new Map<number, VaultNodeModel[]>()
    for (const v of vaults) {
      const list = vaultsByStep.get(v.stepIdx) ?? []
      list.push(v)
      vaultsByStep.set(v.stepIdx, list)
    }

    const getNh = (n: StepNodeModel) => nodeHeights[n.id] ?? DEFAULT_NODE_H
    const getVh = (v: VaultNodeModel) => vaultHeights[`${v.id}-${v.stepIdx}`] ?? DEFAULT_VAULT_H

    const rowCount = layout === 'h' ? 1 : Math.max(1, Math.ceil(nodes.length / COLS))
    const rowY: number[] = []
    const rBottoms: number[] = []
    let cursorY = 0

    for (let r = 0; r < rowCount; r++) {
      rowY.push(cursorY)
      const start = layout === 'h' ? 0 : r * COLS
      const end = layout === 'h' ? nodes.length : Math.min(nodes.length, start + COLS)
      let maxH = DEFAULT_NODE_H
      for (let i = start; i < end; i++) {
        const n = nodes[i]
        let colH = getNh(n)
        const vs = vaultsByStep.get(i) ?? []
        if (vs.length > 0) {
          colH += VAULT_STEM_GAP
          vs.forEach((v, idx) => {
            colH += getVh(v) + (idx > 0 ? VAULT_STACK_GAP : 0)
          })
        }
        if (colH > maxH) maxH = colH
      }
      rBottoms.push(cursorY + maxH)
      cursorY += maxH + ROW_GUTTER
    }

    const nBoxes: NodeBox[] = nodes.map((n, i) => {
      const row = layout === 'h' ? 0 : Math.floor(i / COLS)
      const col = layout === 'h' ? i : i % COLS
      return {
        x: col * (NODE_W + GAP_X),
        y: rowY[row] ?? 0,
        w: NODE_W,
        h: getNh(n),
      }
    })

    const vBoxes = new Map<string, NodeBox>()
    nodes.forEach((_, i) => {
      const vs = (vaultsByStep.get(i) ?? []).sort((a, b) => a.stackRank - b.stackRank)
      let vy = nBoxes[i].y + nBoxes[i].h + VAULT_STEM_GAP
      for (const v of vs) {
        const key = `${v.id}-${v.stepIdx}`
        const vh = getVh(v)
        vBoxes.set(key, { x: nBoxes[i].x, y: vy, w: NODE_W, h: vh })
        vy += vh + VAULT_STACK_GAP
      }
    })

    let minX = 0
    let minY = 0
    let maxX = NODE_W
    let maxY = DEFAULT_NODE_H
    if (nBoxes.length > 0) {
      minX = Infinity
      minY = Infinity
      maxX = -Infinity
      maxY = -Infinity
      nBoxes.forEach((b) => {
        minX = Math.min(minX, b.x)
        minY = Math.min(minY, b.y)
        maxX = Math.max(maxX, b.x + b.w)
        maxY = Math.max(maxY, b.y + b.h)
      })
      vBoxes.forEach((b) => {
        maxY = Math.max(maxY, b.y + b.h)
      })
      if (layout === 'flow' && nodes.length > COLS) {
        minX -= BUS_OUTSET
        maxX += BUS_OUTSET
      }
    }

    return {
      nodeBoxes: nBoxes,
      vaultBoxes: vBoxes,
      rowBottoms: rBottoms,
      graphBounds: { x: minX, y: minY, w: Math.max(NODE_W, maxX - minX), h: Math.max(DEFAULT_NODE_H, maxY - minY) },
    }
  }, [nodes, vaults, nodeHeights, vaultHeights, layout])

  const animateTo = useCallback((next: { x: number; y: number; k: number }) => {
    setAnim(true)
    setView(next)
    window.clearTimeout(animTimer.current)
    animTimer.current = window.setTimeout(() => setAnim(false), 300)
  }, [])

  const fit = useCallback(
    (animate = true) => {
      const el = wrapRef.current
      if (!el || nodes.length === 0) return
      const w = el.clientWidth
      const h = el.clientHeight
      if (w < 120 || h < 120) return
      const padX = 28
      const padTop = 52
      const padBot = 66
      const availW = Math.max(200, w - padX * 2)
      const availH = Math.max(200, h - padTop - padBot)
      const rawK = Math.min(availW / graphBounds.w, availH / graphBounds.h)
      const k = Math.min(1, Math.max(0.72, rawK))
      const x = Math.round((w - graphBounds.w * k) / 2 - graphBounds.x * k)
      const y = Math.round(padTop + Math.max(0, (availH - graphBounds.h * k) / 2) - graphBounds.y * k)
      if (animate) animateTo({ x, y, k })
      else setView({ x, y, k })
    },
    [nodes.length, graphBounds, animateTo],
  )

  const fitKey = `${cardId}:${nodes.length}:${layout}:${Math.round(graphBounds.h / 24)}`
  const lastFitKey = useRef('')
  useLayoutEffect(() => {
    const el = wrapRef.current
    if (!el) return
    let prev = { w: el.clientWidth, h: el.clientHeight }
    const ro = new ResizeObserver(() => {
      const next = { w: el.clientWidth, h: el.clientHeight }
      setSize(next)
      if (next.w > 120 && nodes.length > 0 && lastFitKey.current !== fitKey) {
        lastFitKey.current = fitKey
        fit(false)
      } else if (lastFitKey.current === fitKey) {
        const dx = (next.w - prev.w) / 2
        const dy = (next.h - prev.h) / 2
        if (Math.abs(dx) > 1 || Math.abs(dy) > 1) {
          setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }))
        }
      }
      prev = next
    })
    ro.observe(el)
    if (el.clientWidth > 120 && nodes.length > 0 && lastFitKey.current !== fitKey) {
      lastFitKey.current = fitKey
      fit(false)
    }
    return () => ro.disconnect()
  }, [fitKey, fit, nodes.length])

  useEffect(() => {
    if (!focusKey || !nodeBoxes[activeIdx]) return
    const el = wrapRef.current
    if (!el) return
    const { x, y, k } = viewRef.current
    const n = nodeBoxes[activeIdx]
    const w = el.clientWidth
    const h = el.clientHeight - 72
    const left = x + n.x * k
    const top = y + n.y * k
    const m = 32
    const visible = left >= m && top >= m && left + n.w * k <= w - m && top + n.h * k <= h - m
    if (!visible) {
      animateTo({ k, x: w / 2 - (n.x + n.w / 2) * k, y: h / 2 - (n.y + n.h / 2) * k })
    }
  }, [focusKey, activeIdx, nodeBoxes, animateTo])

  useEffect(() => {
    const el = wrapRef.current
    if (!el) return
    const onWheel = (e: WheelEvent) => {
      if ((e.target as HTMLElement)?.closest('[data-slot-menu]')) return
      e.preventDefault()
      setAnim(false)
      const rect = el.getBoundingClientRect()
      const cx0 = e.clientX - rect.left
      const cy0 = e.clientY - rect.top
      setView((v) => {
        if (Math.abs(e.deltaX) > Math.abs(e.deltaY) && !e.ctrlKey) {
          return { ...v, x: v.x - e.deltaX }
        }
        const k = Math.min(1.75, Math.max(0.45, v.k * Math.exp(-e.deltaY * (e.ctrlKey ? 0.009 : 0.0014))))
        const r = k / v.k
        return { k, x: cx0 - (cx0 - v.x) * r, y: cy0 - (cy0 - v.y) * r }
      })
    }
    el.addEventListener('wheel', onWheel, { passive: false })
    return () => el.removeEventListener('wheel', onWheel)
  }, [])

  const zoomBy = (f: number) => {
    const { x, y, k } = viewRef.current
    const k2 = Math.min(1.75, Math.max(0.45, k * f))
    const cx0 = (size.w || 1200) / 2
    const cy0 = ((size.h || 720) - 64) / 2
    const r = k2 / k
    animateTo({ k: k2, x: cx0 - (cx0 - x) * r, y: cy0 - (cy0 - y) * r })
  }

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0 && e.button !== 1) return
    if ((e.target as HTMLElement).closest('[data-interactive]')) return
    drag.current = { x: e.clientX, y: e.clientY, vx: view.x, vy: view.y, moved: false }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    setAnim(false)
  }
  const onPointerMove = (e: React.PointerEvent) => {
    const d = drag.current
    if (!d) return
    const dx = e.clientX - d.x
    const dy = e.clientY - d.y
    if (!d.moved && Math.hypot(dx, dy) > 3) {
      d.moved = true
      setPanning(true)
      setOpenMenu(null)
    }
    if (d.moved) setView((v) => ({ ...v, x: d.vx + dx, y: d.vy + dy }))
  }
  const onPointerUp = () => {
    const d = drag.current
    drag.current = null
    setPanning(false)
    if (d && !d.moved) {
      setOpenMenu(null)
      onClearHighlight()
    }
  }

  const edges = useMemo<EdgeGeom[]>(() => {
    const out: EdgeGeom[] = []
    for (let i = 0; i < nodes.length - 1; i++) {
      const a = nodeBoxes[i]
      const b = nodeBoxes[i + 1]
      if (!a || !b) continue
      const rowA = layout === 'h' ? 0 : Math.floor(i / COLS)
      const rowB = layout === 'h' ? 0 : Math.floor((i + 1) / COLS)
      const sy = a.y + Math.min(72, a.h * 0.44)
      const ty = b.y + Math.min(72, b.h * 0.44)
      const s = { x: a.x + a.w, y: sy }
      const t = { x: b.x, y: ty }

      if (rowA === rowB) {
        const d =
          Math.abs(sy - ty) < 2
            ? `M ${s.x} ${s.y} L ${t.x} ${t.y}`
            : `M ${s.x} ${s.y} C ${s.x + GAP_X * 0.5} ${s.y}, ${t.x - GAP_X * 0.5} ${t.y}, ${t.x} ${t.y}`
        out.push({
          d,
          s,
          t,
          mid: { x: (s.x + t.x) / 2, y: (s.y + t.y) / 2 },
          arrow: leftArrowHead(t.x, t.y),
        })
      } else {
        const laneY = (rowBottoms[rowA] ?? a.y + a.h) + ROW_GUTTER / 2
        const pts: Pt[] = [
          s,
          { x: s.x + BUS_OUTSET, y: sy },
          { x: s.x + BUS_OUTSET, y: laneY },
          { x: t.x - BUS_OUTSET, y: laneY },
          { x: t.x - BUS_OUTSET, y: ty },
          t,
        ]
        out.push({
          d: roundedOrthPath(pts, 12),
          s,
          t,
          mid: { x: (s.x + BUS_OUTSET + (t.x - BUS_OUTSET)) / 2, y: laneY },
          arrow: leftArrowHead(t.x, t.y),
        })
      }
    }
    return out
  }, [nodes.length, nodeBoxes, rowBottoms, layout])

  const gridSize = 24 * view.k
  const transformTransition = anim ? 'transform 300ms cubic-bezier(.2,.8,.2,1)' : 'none'
  const pauseCount = nodes.filter((n) => pauseSteps.has(n.id)).length
  const activeStep = nodes[activeIdx]

  return (
    <div
      ref={wrapRef}
      className={cx(
        'relative min-h-0 flex-1 overflow-hidden bg-canvas select-none',
        panning ? 'cursor-grabbing' : picker ? 'cursor-crosshair' : 'cursor-default',
      )}
      style={{
        backgroundImage: prefs.grid ? `radial-gradient(var(--cf-dot) 1px, transparent 1px)` : 'none',
        backgroundSize: `${gridSize}px ${gridSize}px`,
        backgroundPosition: `${view.x}px ${view.y}px`,
      }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
    >
      {/* 左上轻文字提示（直接落在底板上，不加白框，避免和步骤卡抢视觉重点） */}
      <div className="pointer-events-none absolute top-3.5 left-5 z-10 flex items-center gap-3 text-[11.5px] text-ink-3">
        <span className="font-medium text-ink-2">从左到右按序执行</span>
        <span className="h-3 w-px bg-line-hover/70" />
        <span className="inline-flex items-center gap-1">
          <SlidersHorizontal size={11} />
          可调选项（直接点改）
        </span>
        <span className="inline-flex items-center gap-1">
          <Sparkles size={11} />
          AI 创作
        </span>
        <span className="inline-flex items-center gap-1">
          <Lock size={11} />
          自动执行
        </span>
        {pauseCount > 0 && (
          <span className="inline-flex items-center gap-1 font-medium text-acc-amber">
            <Pause size={10.5} fill="currentColor" />
            {pauseCount} 处停顿
          </span>
        )}
      </div>

      {/* 拾取模式浮条 */}
      {picker && (
        <div
          className="cf-pop pointer-events-none absolute top-3.5 left-1/2 z-20 flex -translate-x-1/2 items-center gap-2 rounded-lg border border-strong bg-surface px-4 py-1.5 text-[12px] text-ink"
          style={{ boxShadow: 'var(--cf-pop-shadow)' }}
        >
          <Crosshair size={13} className="text-ink" />
          <span>点击任意步骤、选项或资料仓，交给 AI 助手修改</span>
          <span className="text-ink-3">Esc 退出</span>
        </div>
      )}

      {/* 主画布 */}
      <div
        className="absolute top-0 left-0 origin-top-left"
        style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.k})`, transition: transformTransition }}
      >
        {/* 1. 单色建筑级矢量连线 + 箭头 + 资料仓连接杆 */}
        <svg className="pointer-events-none absolute top-0 left-0 overflow-visible" width="1" height="1">
          {vaults.map((v) => {
            const nb = nodeBoxes[v.stepIdx]
            const vb = vaultBoxes.get(`${v.id}-${v.stepIdx}`)
            if (!nb || !vb) return null
            const cxp = nb.x + nb.w / 2
            const y1 = v.stackRank === 0 ? nb.y + nb.h : vb.y - VAULT_STACK_GAP
            return (
              <g key={`vl-${v.id}-${v.stepIdx}`}>
                <line
                  x1={cxp}
                  y1={y1}
                  x2={cxp}
                  y2={vb.y}
                  stroke="var(--cf-edge)"
                  strokeWidth={1.5}
                  strokeLinecap="round"
                />
                {v.stackRank === 0 && <circle cx={cxp} cy={y1} r={2.4} fill="var(--cf-edge)" />}
              </g>
            )
          })}

          {edges.map((e, i) => {
            const from = nodes[i]
            const to = nodes[i + 1]
            const incoming = i + 1 === activeIdx
            const outgoing = i === activeIdx
            const running = from?.lastStatus === 'running' || to?.lastStatus === 'running'
            const paused = pauseSteps.has(from.id)
            const color = paused
              ? 'var(--cf-amber)'
              : outgoing || incoming
                ? 'var(--cf-strong)'
                : 'var(--cf-edge)'
            const hot = outgoing || incoming || paused
            return (
              <g key={`edge-${from.id}-${to.id}`}>
                <path
                  d={e.d}
                  fill="none"
                  stroke={color}
                  strokeWidth={hot ? 1.85 : 1.35}
                  strokeOpacity={to?.bypassed ? 0.35 : hot ? 1 : 0.9}
                  strokeDasharray={to?.bypassed ? '4 4' : undefined}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  className={cx((outgoing || running) && !to?.bypassed && prefs.edgeFlow && 'cf-edge-flow')}
                />
                <path
                  d={e.arrow}
                  fill="none"
                  stroke={color}
                  strokeWidth={hot ? 1.85 : 1.35}
                  strokeOpacity={to?.bypassed ? 0.35 : 1}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
                <circle cx={e.s.x} cy={e.s.y} r={3} fill="var(--cf-surface)" stroke={color} strokeWidth={1.6} />
              </g>
            )
          })}
        </svg>

        {/* 2. 停顿口开关（悬停浮现） */}
        {edges.map((e, i) => {
          const from = nodes[i]
          const isPause = pauseSteps.has(from.id)
          return (
            <button
              key={`gate-${from.id}`}
              type="button"
              data-interactive
              onClick={() => onTogglePauseAfter(from.id)}
              title={isPause ? '已设停顿口（点击改为直通）' : '点击在此步后加设人工确认停顿'}
              className="group absolute flex -translate-x-1/2 -translate-y-1/2 items-center justify-center"
              style={{ left: e.mid.x, top: e.mid.y }}
            >
              {isPause ? (
                <span className="cf-pop flex h-[22px] items-center gap-1 rounded-md border border-acc-amber/35 bg-surface px-2 text-[11.5px] font-medium text-acc-amber shadow-sm">
                  <Pause size={10} fill="currentColor" />
                  停顿
                </span>
              ) : (
                <span className="flex h-6 w-6 items-center justify-center rounded-full opacity-0 transition-opacity duration-150 group-hover:opacity-100">
                  <span className="flex h-[18px] w-[18px] items-center justify-center rounded-full border border-line-hover bg-surface text-ink-3 shadow-sm hover:text-ink">
                    <Pause size={9} />
                  </span>
                </span>
              )}
            </button>
          )
        })}

        {/* 3. 纯平单色专业步骤卡（零渐变 / 零彩虹 / 小白一眼读懂） */}
        {nodes.map((node) => {
          const box = nodeBoxes[node.idx]
          if (!box) return null
          const active = node.idx === activeIdx
          const boundSlots = node.boundInputKeys.slice(0, 2).map((k) => slots[k]).filter(Boolean)
          const hasOpenMenuHere = openMenu?.stepIdx === node.idx
          const preview = node.inlinePreview
          const isUpstreamErr = Boolean(preview?.upstreamErrorFromStep)

          // 纯单色克制角色语义：靠底色明暗 + 图标 + 大白话标签区分，绝不用花花绿绿
          const isLocked = node.freedom === 'locked' && !node.bypassed
          const isVibe = node.freedom === 'vibe' && !node.bypassed
          const roleLabel = node.bypassed
            ? '已跳过'
            : isVibe
              ? 'AI 创作'
              : isLocked
                ? '自动执行'
                : '可调选项'

          const footerStatus =
            node.lastStatus === 'running'
              ? '正在运行…'
              : node.lastStatus === 'idle'
                ? '未试跑'
                : isUpstreamErr
                  ? `等待第 ${preview?.upstreamErrorFromStep} 步`
                  : preview?.isError
                    ? '需要处理'
                    : preview?.isLocked
                      ? '已锁定样本'
                      : '已跑通'

          return (
            <div
              key={node.id}
              ref={(el) => {
                if (el) nodeEls.current.set(node.id, el)
                else nodeEls.current.delete(node.id)
              }}
              data-interactive
              role="button"
              tabIndex={0}
              aria-pressed={active}
              onClick={() => {
                setOpenMenu(null)
                if (picker) {
                  onAskAiPick(`步骤 ${node.no} · ${node.label}`, { kind: 'step', step_id: node.id })
                } else {
                  onSelectStep(node.idx)
                }
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault()
                  onSelectStep(node.idx)
                }
              }}
              className={cx(
                'group/node absolute flex min-h-[126px] flex-col rounded-xl border transition-[box-shadow,border-color,background-color] duration-150',
                hasOpenMenuHere ? 'z-40' : active ? 'z-20' : 'z-10',
                isLocked ? 'bg-[var(--cf-surface-locked)]' : 'bg-surface',
                active ? 'border-transparent' : 'border-line hover:border-line-hover',
                node.bypassed && 'opacity-55',
                picker && 'cursor-crosshair hover:border-strong',
              )}
              style={{
                left: box.x,
                top: box.y,
                width: NODE_W,
                boxShadow: active ? 'var(--cf-shadow-active)' : 'var(--cf-shadow)',
              }}
            >
              {/* 顶栏：强主次序号 + 醒目步骤名 + 分层身份胶囊 */}
              <div className="flex items-center gap-2 px-3.5 pt-3 pb-1.5">
                <span
                  className={cx(
                    'inline-flex h-[22px] min-w-[26px] shrink-0 items-center justify-center rounded-md px-1 font-mono text-[11.5px] font-semibold tabular-nums',
                    active
                      ? 'bg-cta text-cta-fg'
                      : isLocked
                        ? 'bg-recess text-ink-3'
                        : 'bg-recess text-ink',
                  )}
                >
                  {node.no}
                </span>
                <span
                  className={cx(
                    'min-w-0 flex-1 truncate text-[15px] tracking-[-0.015em]',
                    isLocked && !active ? 'font-semibold text-ink-2' : 'font-semibold text-ink',
                  )}
                >
                  {node.label}
                </span>
                <span
                  className={cx(
                    'inline-flex shrink-0 items-center gap-1 rounded-md px-1.5 py-[3px] text-[11px] font-medium',
                    isVibe
                      ? 'bg-cta text-cta-fg'
                      : isLocked
                        ? 'bg-transparent text-ink-3'
                        : 'bg-slot text-ink-2 ring-1 ring-line-slot',
                  )}
                >
                  {isLocked ? (
                    <Lock size={10} />
                  ) : isVibe ? (
                    <Sparkles size={10} />
                  ) : (
                    <SlidersHorizontal size={10} />
                  )}
                  {roleLabel}
                </span>
              </div>

              {/* 中部：清晰易懂说明 + 零截断设置项 + 简洁结果卡 */}
              <div className="flex flex-1 flex-col gap-2 px-3.5 pb-2.5">
                <p className="text-[12px] leading-[1.52] text-ink-2">{node.summary}</p>

                {boundSlots.length > 0 && (
                  <div className="space-y-1.5">
                    {boundSlots.map((slot) => {
                      const isEnum = slot.choices.length > 1
                      const isMenuOpen = openMenu?.stepIdx === node.idx && openMenu.slotKey === slot.key
                      const hl = isMenuOpen || highlightedSlot === slot.key
                      const rawDisplayVal =
                        slot.choices.find((c) => c.value === slot.value)?.label ||
                        (slot.value === 'auto' ? '自动优选' : slot.value || '使用默认')
                      const displayVal = formatSlotDisplayValue(rawDisplayVal)

                      return (
                        <div key={slot.key} className="relative">
                          <button
                            type="button"
                            title={`${slot.label}：${displayVal}`}
                            onClick={(e) => {
                              e.stopPropagation()
                              if (picker) {
                                onAskAiPick(`设置项 · ${slot.label}`, {
                                  kind: 'slot',
                                  step_id: node.id,
                                  input_key: slot.key,
                                })
                                return
                              }
                              onSelectStep(node.idx)
                              setOpenMenu(isMenuOpen ? null : { stepIdx: node.idx, slotKey: slot.key })
                            }}
                            className={cx(
                              'flex w-full items-start gap-2 rounded-lg border px-2.5 py-1.5 text-left transition-colors duration-150',
                              hl
                                ? 'border-strong bg-surface shadow-[0_1px_2px_rgba(20,20,18,0.08)]'
                                : 'border-[var(--cf-line-slot)] bg-slot hover:border-line-hover hover:bg-surface',
                            )}
                          >
                            <div className="min-w-0 flex-1">
                              <div className="text-[11px] leading-tight text-ink-3">{slot.shortLabel}</div>
                              <div className="mt-0.5 break-words text-[12px] leading-[16.5px] font-medium text-ink">
                                {displayVal}
                              </div>
                            </div>
                            <span className="mt-1 shrink-0 text-ink-3">
                              {isEnum ? (
                                <ChevronDown
                                  size={13}
                                  className={cx('transition-transform duration-150', isMenuOpen && 'rotate-180 text-ink')}
                                />
                              ) : (
                                <Sparkles size={12} />
                              )}
                            </span>
                          </button>

                          {isMenuOpen && (
                            <div
                              data-slot-menu
                              onClick={(e) => e.stopPropagation()}
                              className="cf-pop absolute top-full right-0 left-0 z-50 mt-1.5 max-h-[240px] overflow-auto rounded-lg border border-line bg-surface p-1"
                              style={{ boxShadow: 'var(--cf-pop-shadow)' }}
                            >
                              {isEnum ? (
                                slot.choices.map((opt) => {
                                  const sel = opt.value === slot.value
                                  return (
                                    <button
                                      key={opt.value}
                                      type="button"
                                      onClick={() => {
                                        onSelectSlotOption(slot.key, opt.value)
                                        setOpenMenu(null)
                                      }}
                                      className={cx(
                                        'flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[12.5px] transition-colors',
                                        sel ? 'bg-slot font-medium text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink',
                                      )}
                                    >
                                      <span className="min-w-0 flex-1 leading-snug">{opt.label}</span>
                                      {sel && <Check size={13} className="shrink-0 text-ink" />}
                                    </button>
                                  )
                                })
                              ) : (
                                <div className="space-y-2 p-2">
                                  <div className="text-[12px] font-medium text-ink">{slot.label}</div>
                                  <div className="break-words rounded-md bg-recess px-2.5 py-1.5 text-[12px] leading-relaxed text-ink-2">
                                    {displayVal}
                                  </div>
                                  <button
                                    type="button"
                                    onClick={() => {
                                      setOpenMenu(null)
                                      onAskAiForSlot(slot, node)
                                    }}
                                    className="flex h-8 w-full items-center justify-center gap-1.5 rounded-md bg-cta text-[12px] font-medium text-cta-fg transition-opacity hover:opacity-90"
                                  >
                                    <Sparkles size={12} />
                                    让 AI 帮我修改
                                  </button>
                                </div>
                              )}
                            </div>
                          )}
                        </div>
                      )
                    })}
                  </div>
                )}

                {/* 节点内嵌试跑结果（平实克制，仅真异常用砖红） */}
                {node.lastStatus === 'running' ? (
                  <div className="flex items-center gap-2 rounded-lg border border-line bg-slot px-3 py-2 text-[12px] text-ink">
                    <LoaderCircle size={13} className="shrink-0 animate-spin text-acc-green" />
                    <span className="font-medium">正在试跑这一步…</span>
                  </div>
                ) : preview ? (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation()
                      setOpenMenu(null)
                      onOpenStepResult(node.idx)
                    }}
                    className={cx(
                      'group/res flex w-full items-start gap-2 rounded-lg border px-2.5 py-1.5 text-left transition-colors duration-150',
                      isUpstreamErr
                        ? 'border-acc-amber/35 bg-acc-amber/8 hover:bg-acc-amber/12'
                        : preview.isError
                          ? 'border-acc-red/35 bg-acc-red/8 hover:bg-acc-red/12'
                          : 'border-line bg-slot/85 hover:border-line-hover hover:bg-slot',
                    )}
                  >
                    {preview.thumbPath ? (
                      <img
                        src={toMediaUrl(preview.thumbPath)}
                        alt=""
                        className="mt-0.5 h-9 w-12 shrink-0 rounded bg-black/15 object-cover"
                        loading="lazy"
                      />
                    ) : preview.videoPath ? (
                      <span className="mt-0.5 flex h-9 w-10 shrink-0 items-center justify-center rounded bg-recess text-ink-2">
                        <Film size={15} />
                      </span>
                    ) : isUpstreamErr ? (
                      <Info size={14} className="mt-0.5 shrink-0 text-acc-amber" />
                    ) : preview.isError ? (
                      <TriangleAlert size={14} className="mt-0.5 shrink-0 text-acc-red" />
                    ) : (
                      <Check size={14} className="mt-0.5 shrink-0 text-acc-green" />
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5 text-[11px]">
                        <span
                          className={cx(
                            'font-medium',
                            isUpstreamErr
                              ? 'text-acc-amber'
                              : preview.isError
                                ? 'text-acc-red'
                                : 'text-ink-2',
                          )}
                        >
                          {isUpstreamErr
                            ? `第 ${preview.upstreamErrorFromStep} 步未通过`
                            : preview.isError
                              ? '上次出错'
                              : '试跑结果'}
                        </span>
                        {preview.durationMs && !isUpstreamErr ? (
                          <span className="font-mono text-ink-3 tabular-nums">
                            · {formatDurationMs(preview.durationMs)}
                          </span>
                        ) : null}
                      </div>
                      <div className="mt-0.5 break-words text-[12px] leading-[17px] text-ink">
                        {isUpstreamErr
                          ? `先处理第 ${preview.upstreamErrorFromStep} 步即可继续`
                          : preview.headline}
                      </div>
                    </div>
                    <Expand
                      size={12}
                      className="mt-1 shrink-0 text-ink-3 transition-colors group-hover/res:text-ink"
                    />
                  </button>
                ) : null}
              </div>

              {/* 节点底栏 */}
              <div className="flex h-8 shrink-0 items-center border-t border-line-soft px-3.5">
                <span className="text-[11.5px] text-ink-3">{footerStatus}</span>
                <div className="ml-auto flex items-center gap-1">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation()
                      setOpenMenu(null)
                      onInspectStep(node.idx)
                    }}
                    className="inline-flex h-6 items-center gap-1 rounded-md px-2 text-[12px] text-ink-3 transition-colors hover:bg-slot hover:text-ink"
                  >
                    <BookOpen size={12} />
                    详情
                  </button>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation()
                      setOpenMenu(null)
                      onRunStep(node.idx)
                    }}
                    className={cx(
                      'inline-flex h-6 items-center gap-1 rounded-md px-2 text-[12px] font-medium transition-colors',
                      active
                        ? 'border border-line-hover bg-slot text-ink hover:bg-slot-hover'
                        : 'text-ink-2 hover:bg-slot hover:text-ink',
                    )}
                  >
                    <Play size={11} />
                    试跑
                  </button>
                </div>
              </div>
            </div>
          )
        })}

        {/* 4. 下挂资料仓（统一单色素雅质感，零彩虹方块） */}
        {vaults.map((v) => {
          const key = `${v.id}-${v.stepIdx}`
          const vb = vaultBoxes.get(key)
          if (!vb) return null
          const Icon =
            v.kind === 'datastore'
              ? Database
              : v.kind === 'media'
                ? ImageIcon
                : v.kind === 'workbench'
                  ? Wrench
                  : FolderOpen

          return (
            <button
              key={`vault-${key}`}
              ref={(el) => {
                if (el) vaultEls.current.set(key, el)
                else vaultEls.current.delete(key)
              }}
              type="button"
              data-interactive
              onClick={() => {
                setOpenMenu(null)
                if (picker) {
                  onAskAiPick(`资料仓 · ${v.title}`, { kind: 'vault', vault_id: v.id, vault_kind: v.kind })
                } else {
                  onOpenVault(v)
                }
              }}
              title={`${v.title}\n${v.description}`}
              className="group absolute flex items-center gap-2.5 rounded-xl border border-line bg-vault px-3 py-2 text-left transition-colors duration-150 hover:border-line-hover hover:bg-surface"
              style={{ left: vb.x, top: vb.y, width: NODE_W, boxShadow: '0 1px 2px rgba(20,20,18,0.04)' }}
            >
              <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border border-line-soft bg-surface text-ink-2">
                <Icon size={13.5} />
              </span>
              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate text-[12px] leading-tight font-medium text-ink">{v.title}</span>
                  <ArrowUpRight
                    size={12.5}
                    className="shrink-0 text-ink-3 transition-colors group-hover:text-ink"
                  />
                </div>
                <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-ink-3">
                  <span className="shrink-0">{v.kindLabel}</span>
                  {v.badge && (
                    <>
                      <span className="opacity-40">·</span>
                      <span className="shrink-0 font-mono">{v.badge}</span>
                    </>
                  )}
                  <span className="opacity-40">·</span>
                  <span className="truncate">{v.description}</span>
                </div>
              </div>
            </button>
          )
        })}
      </div>

      {/* 左下辅助缩放条（刻意退后半档，不抢底部主试跑栏重点） */}
      <div
        data-interactive
        className="absolute bottom-4 left-4 z-20 flex h-9 items-center gap-0.5 rounded-lg border border-line bg-vault px-1 text-[12px] text-ink-3 shadow-[0_1px_4px_rgba(20,20,18,0.08)]"
      >
        <button
          type="button"
          title="缩小"
          onClick={() => zoomBy(1 / 1.18)}
          className="flex h-7 w-7 items-center justify-center rounded-md transition-colors hover:bg-slot hover:text-ink"
        >
          <Minus size={13} />
        </button>
        <button
          type="button"
          onClick={() => animateTo({ ...view, k: 1 })}
          className="h-7 w-11 rounded-md font-mono text-[12px] text-ink-2 tabular-nums transition-colors hover:bg-slot hover:text-ink"
          title="重置 100%"
        >
          {Math.round(view.k * 100)}%
        </button>
        <button
          type="button"
          title="放大"
          onClick={() => zoomBy(1.18)}
          className="flex h-7 w-7 items-center justify-center rounded-md transition-colors hover:bg-slot hover:text-ink"
        >
          <Plus size={13} />
        </button>
        <span className="mx-1 h-3.5 w-px bg-line" />
        <button
          type="button"
          onClick={() => fit(true)}
          className="flex h-7 items-center gap-1 rounded-md px-2 transition-colors hover:bg-slot hover:text-ink"
        >
          <Maximize size={12} />
          适配
        </button>
        <span className="mx-1 h-3.5 w-px bg-line" />
        {([
          ['flow', '双排'],
          ['h', '横向'],
        ] as const).map(([m, label], i) => (
          <span key={m} className="flex items-center gap-0.5">
            {i > 0 && <span className="opacity-35">/</span>}
            <button
              type="button"
              onClick={() => setLayout(m)}
              className={cx(
                'rounded-md px-2 py-0.5 transition-colors',
                layout === m ? 'font-medium text-ink' : 'hover:text-ink-2',
              )}
            >
              {label}
            </button>
          </span>
        ))}
      </div>

      {/* 底部居中执行栏（唯一主色按钮 + 清爽辅助按钮） */}
      <div
        data-interactive
        className="absolute bottom-4 left-1/2 z-20 flex h-11 -translate-x-1/2 items-center gap-1 rounded-xl border border-line bg-surface px-1.5"
        style={{ boxShadow: 'var(--cf-pop-shadow)' }}
      >
        <PrimaryButton
          variant="run"
          disabled={trialRunning || !activeStep}
          onClick={() => onRunStep(activeIdx)}
          className="h-8 rounded-lg px-4 text-[12.5px]"
        >
          {trialRunning ? (
            <LoaderCircle size={13} className="animate-spin" />
          ) : (
            <Play size={12} fill="currentColor" strokeWidth={2} />
          )}
          {trialRunning ? '正在试跑…' : `试跑 ${activeStep?.no ?? ''} ${activeStep?.label ?? '本步'}`}
        </PrimaryButton>

        <button
          type="button"
          disabled={trialRunning}
          onClick={onRunDownstream}
          className="inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-[12.5px] font-medium text-ink-2 transition-colors hover:bg-slot hover:text-ink disabled:opacity-40"
        >
          <FastForward size={13} />
          跑到终点
        </button>

        {activeStep?.inlinePreview && (
          <button
            type="button"
            onClick={() => onOpenStepResult(activeIdx)}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-[12.5px] font-medium text-ink transition-colors hover:bg-slot"
          >
            <Expand size={12.5} />
            查看结果
          </button>
        )}

        <span className="mx-0.5 h-4 w-px bg-line" />

        <button
          type="button"
          onClick={onOpenLogs}
          className="inline-flex h-8 items-center gap-1.5 rounded-lg px-2.5 text-[12px] text-ink-3 transition-colors hover:bg-slot hover:text-ink"
          title="查看运行记录"
        >
          <ScrollText size={13.5} />
          <span className="font-mono text-[11.5px] tabular-nums">{logCount}</span>
        </button>
      </div>
    </div>
  )
}
