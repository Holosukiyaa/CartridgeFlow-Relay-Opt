import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  Check,
  ChevronDown,
  Code2,
  Database,
  Download,
  ExternalLink,
  FileText,
  Film,
  FolderOpen,
  History,
  Image as ImageIcon,
  LoaderCircle,
  Lock,
  Play,
  Plus,
  RefreshCw,
  Rocket,
  Search,
  Sparkles,
  Trash2,
  TriangleAlert,
  Workflow,
  X,
} from 'lucide-react'
import { discoverArtifactsFromValue, toMediaUrl } from '../bridge/mediaUrl'
import { desktopRequest, openExternalPath, readLocalTextFile } from '../bridge/relayClient'
import { formatDurationMs, HumanDataView, HumanMarkdown } from '../design/HumanDataView'
import { Dropdown, MenuItem, Modal, PrimaryButton, Segmented, cx } from '../design/Primitives'
import {
  extractPrimaryTrialOutput,
  extractTrialError,
  type AuthorLogLine,
  type CatalogCard,
  type PresetItem,
  type SlotFieldModel,
  type StepNodeModel,
  type TrialSummary,
  type VaultNodeModel,
} from './types'

/* ============================================================================
 * 1. 卡带与场景预设切换器
 * ============================================================================ */
export function SwitcherModal({
  open,
  onClose,
  cards,
  activeCardId,
  presets,
  activePresetId,
  onSelectCard,
  onSelectPreset,
  onSetDefaultPreset,
  onCreateCard,
}: {
  open: boolean
  onClose: () => void
  cards: CatalogCard[]
  activeCardId: string
  presets: PresetItem[]
  activePresetId: string
  onSelectCard: (cardId: string) => void
  onSelectPreset: (presetId: string) => void
  onSetDefaultPreset: (preset: PresetItem) => void
  onCreateCard: (title: string, goal: string) => Promise<void>
}) {
  const [creating, setCreating] = useState(false)
  const [title, setTitle] = useState('')
  const [goal, setGoal] = useState('')
  const [submitting, setSubmitting] = useState(false)

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="切换卡带与场景预设"
      subtitle="选择正在打磨的卡带，或切换不同场景预设一键切换全链参数"
      width={780}
    >
      <div className="grid min-h-[420px] grid-cols-1 divide-y divide-line-soft md:grid-cols-2 md:divide-x md:divide-y-0">
        {/* 左栏：卡带列表 */}
        <div className="flex flex-col p-4">
          <div className="mb-2.5 flex items-center justify-between">
            <span className="text-[11.5px] font-medium text-ink-3">全部卡带（{cards.length}）</span>
            <button
              type="button"
              onClick={() => setCreating((v) => !v)}
              className="inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11.5px] text-ink-2 transition-colors hover:bg-hover hover:text-ink"
            >
              <Plus size={12} />
              新建卡带
            </button>
          </div>

          {creating && (
            <div className="cf-pop mb-3 space-y-2 rounded-xl bg-surface p-3 shadow-[inset_0_0_0_1px_var(--cf-line)]">
              <input
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="卡带名称，如：爆款短剧选题拆解厂"
                className="h-8 w-full rounded-lg border border-line bg-recess px-2.5 text-[12.5px] text-ink placeholder:text-ink-3 focus:border-line-hover focus:outline-none"
              />
              <input
                value={goal}
                onChange={(e) => setGoal(e.target.value)}
                placeholder="一句话描述目标产物"
                className="h-8 w-full rounded-lg border border-line bg-recess px-2.5 text-[12.5px] text-ink placeholder:text-ink-3 focus:border-line-hover focus:outline-none"
              />
              <div className="flex justify-end gap-1.5">
                <PrimaryButton variant="outline" onClick={() => setCreating(false)}>
                  取消
                </PrimaryButton>
                <PrimaryButton
                  variant="mono"
                  disabled={!title.trim() || submitting}
                  onClick={async () => {
                    setSubmitting(true)
                    try {
                      await onCreateCard(title.trim(), goal.trim())
                      setTitle('')
                      setGoal('')
                      setCreating(false)
                      onClose()
                    } finally {
                      setSubmitting(false)
                    }
                  }}
                >
                  {submitting ? '创建中…' : '创建'}
                </PrimaryButton>
              </div>
            </div>
          )}

          <div className="space-y-1">
            {cards.map((c) => {
              const act = c.id === activeCardId
              return (
                <button
                  key={c.id}
                  type="button"
                  onClick={() => {
                    onSelectCard(c.id)
                    if (c.id !== activeCardId) onClose()
                  }}
                  className={cx(
                    'flex w-full items-start gap-2.5 rounded-xl px-3 py-2.5 text-left transition-colors',
                    act ? 'bg-hover text-ink' : 'text-ink-2 hover:bg-surface hover:text-ink',
                  )}
                >
                  <Workflow size={14} className={cx('mt-0.5 shrink-0', act ? 'text-acc-green' : 'text-ink-3')} />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[13px] font-medium text-ink">{c.title || c.id}</div>
                    <div className="mt-0.5 truncate text-[11.5px] text-ink-3">{c.description || c.id}</div>
                  </div>
                  {act && <Check size={13} className="mt-0.5 shrink-0 text-acc-green" />}
                </button>
              )
            })}
          </div>
        </div>

        {/* 右栏：当前卡带的场景预设 */}
        <div className="flex flex-col p-4">
          <div className="mb-2.5 text-[11.5px] font-medium text-ink-3">场景预设（{presets.length}）</div>
          {presets.length === 0 ? (
            <div className="py-10 text-center text-[12.5px] text-ink-3">当前卡带使用默认直通配置。</div>
          ) : (
            <div className="space-y-1.5">
              {presets.map((pr) => {
                const act = pr.id === activePresetId
                return (
                  <div
                    key={pr.id}
                    className={cx(
                      'flex items-center gap-2 rounded-xl px-3 py-2.5 transition-colors',
                      act ? 'bg-hover' : 'hover:bg-surface',
                    )}
                  >
                    <button
                      type="button"
                      onClick={() => {
                        onSelectPreset(pr.id)
                        onClose()
                      }}
                      className="min-w-0 flex-1 text-left"
                    >
                      <div className="flex items-center gap-2">
                        <span className="truncate text-[13px] font-medium text-ink">{pr.name}</span>
                        {pr.is_default && (
                          <span className="rounded bg-acc-green/12 px-1.5 py-0.5 text-[10.5px] text-acc-green">
                            默认
                          </span>
                        )}
                      </div>
                      {pr.description && (
                        <div className="mt-0.5 truncate text-[11.5px] text-ink-3">{pr.description}</div>
                      )}
                    </button>
                    {!pr.is_default && (
                      <button
                        type="button"
                        onClick={() => onSetDefaultPreset(pr)}
                        className="shrink-0 rounded-md px-2 py-1 text-[11px] text-ink-3 transition-colors hover:bg-slot hover:text-ink"
                      >
                        设为默认
                      </button>
                    )}
                  </div>
                )
              })}
            </div>
          )}
        </div>
      </div>
    </Modal>
  )
}

/* ============================================================================
 * 2. 外挂资料仓阅读弹窗（文档仓 / SQLite 数据仓 / 媒体仓 —— 零原始 JSON）
 * ============================================================================ */
export function VaultModal({
  vault,
  cardId,
  onClose,
  onAskAi,
  onOpenLightbox,
}: {
  vault: VaultNodeModel | null
  cardId: string
  onClose: () => void
  onAskAi: (prompt: string) => void
  onOpenLightbox: (title: string, path: string) => void
}) {
  const [loading, setLoading] = useState(false)
  const [files, setFiles] = useState<{ rel_path: string; name?: string; size?: number }[]>([])
  const [activeRel, setActiveRel] = useState('')
  const [docContent, setDocContent] = useState('')
  const [dsItems, setDsItems] = useState<Record<string, unknown>[]>([])
  const [mediaItems, setMediaItems] = useState<Record<string, unknown>[]>([])
  const [search, setSearch] = useState('')
  const [err, setErr] = useState('')

  useEffect(() => {
    if (!vault || !cardId) return
    let alive = true
    setLoading(true)
    setErr('')
    setFiles([])
    setDocContent('')
    setDsItems([])
    setMediaItems([])
    setActiveRel('')

    const load = async () => {
      try {
        if (vault.kind === 'datastore') {
          const res = await desktopRequest<Record<string, unknown>>({
            op: 'author_datastore_query',
            card_id: cardId,
            vault_id: vault.id,
            q: '',
            limit: 40,
          })
          if (alive) setDsItems(Array.isArray(res.items) ? (res.items as Record<string, unknown>[]) : [])
        } else if (vault.kind === 'media') {
          const res = await desktopRequest<Record<string, unknown>>({
            op: 'author_media_vault_list',
            card_id: cardId,
            vault_id: vault.id,
          })
          if (alive) setMediaItems(Array.isArray(res.items) ? (res.items as Record<string, unknown>[]) : [])
        } else {
          const opened = await desktopRequest<Record<string, unknown>>({
            op: 'author_vault_open',
            card_id: cardId,
            vault_id: vault.id,
          })
          const meta = (opened.docs_vault_meta as Record<string, unknown>) ?? opened
          const flist = Array.isArray(meta.files)
            ? (meta.files as { rel_path: string; name?: string; size?: number }[])
            : []
          if (alive) {
            setFiles(flist)
            if (flist[0]?.rel_path) {
              setActiveRel(flist[0].rel_path)
            }
          }
        }
      } catch (e) {
        if (alive) setErr(e instanceof Error ? e.message : '加载资料仓失败')
      } finally {
        if (alive) setLoading(false)
      }
    }
    void load()
    return () => {
      alive = false
    }
  }, [vault, cardId])

  useEffect(() => {
    if (!vault || vault.kind !== 'docs' || !activeRel || !cardId) return
    let alive = true
    void desktopRequest<Record<string, unknown>>({
      op: 'author_docs_vault_read',
      card_id: cardId,
      vault_id: vault.id,
      rel_path: activeRel,
    })
      .then((res) => {
        if (alive) setDocContent(String(res.content ?? ''))
      })
      .catch(() => {
        if (alive) setDocContent('')
      })
    return () => {
      alive = false
    }
  }, [vault, activeRel, cardId])

  const filteredFiles = files.filter((f) => f.rel_path.toLowerCase().includes(search.trim().toLowerCase()))
  const filteredDs = dsItems.filter((it) => JSON.stringify(it).toLowerCase().includes(search.trim().toLowerCase()))

  return (
    <Modal
      open={Boolean(vault)}
      onClose={onClose}
      title={
        <span className="flex items-center gap-2">
          {vault?.kind === 'datastore' ? (
            <Database size={15} className="text-acc-green" />
          ) : vault?.kind === 'media' ? (
            <ImageIcon size={15} className="text-acc-amber" />
          ) : (
            <FolderOpen size={15} className="text-acc-violet" />
          )}
          {vault?.title}
        </span>
      }
      subtitle={vault?.description}
      width={880}
      footer={
        vault && (
          <div className="flex w-full items-center justify-between">
            <span className="text-[12px] text-ink-3">所有规则与数据均以白话卡片呈现，无需手动编辑代码。</span>
            <div className="flex items-center gap-2">
              <PrimaryButton
                variant="subtle"
                onClick={() => {
                  const target = activeRel ? `资料仓「${vault.title}」中的 ${activeRel}` : `资料仓「${vault.title}」`
                  onClose()
                  onAskAi(`请帮我修改${target}的规则或内容，我希望：`)
                }}
              >
                <Sparkles size={12} className="text-acc-violet" />
                让 AI 修改此仓
              </PrimaryButton>
              <PrimaryButton variant="mono" onClick={onClose}>
                完成
              </PrimaryButton>
            </div>
          </div>
        )
      }
    >
      {loading ? (
        <div className="flex h-72 items-center justify-center gap-2 text-[13px] text-ink-3">
          <LoaderCircle size={16} className="animate-spin text-acc-green" />
          正在读取资料仓…
        </div>
      ) : err ? (
        <div className="p-6 text-[13px] text-acc-amber">{err}</div>
      ) : vault?.kind === 'docs' ? (
        <div className="grid h-[480px] grid-cols-[240px_1fr] divide-x divide-line-soft">
          <div className="flex min-h-0 flex-col p-3">
            <div className="mb-2 flex items-center gap-1.5 rounded-lg bg-recess px-2.5 py-1.5">
              <Search size={13} className="text-ink-3" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="筛选文档…"
                className="w-full bg-transparent text-[12px] text-ink placeholder:text-ink-3 focus:outline-none"
              />
            </div>
            <div className="min-h-0 flex-1 space-y-0.5 overflow-auto">
              {filteredFiles.map((f) => (
                <button
                  key={f.rel_path}
                  type="button"
                  onClick={() => setActiveRel(f.rel_path)}
                  className={cx(
                    'flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-left text-[12px] transition-colors',
                    activeRel === f.rel_path ? 'bg-hover font-medium text-ink' : 'text-ink-2 hover:bg-surface',
                  )}
                >
                  <span className="truncate">{f.rel_path}</span>
                </button>
              ))}
            </div>
          </div>
          <div className="min-h-0 overflow-auto p-5">
            {activeRel.toLowerCase().endsWith('.json') ? (
              <HumanDataView value={docContent} onOpenImage={onOpenLightbox} />
            ) : (
              <HumanMarkdown text={docContent || '请选择左侧文档查看内容。'} />
            )}
          </div>
        </div>
      ) : vault?.kind === 'datastore' ? (
        <div className="flex h-[480px] flex-col p-4">
          <div className="mb-3 flex items-center gap-2">
            <div className="flex flex-1 items-center gap-2 rounded-lg bg-recess px-3 py-1.5">
              <Search size={13} className="text-ink-3" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="搜索数据仓记录…"
                className="w-full bg-transparent text-[12.5px] text-ink placeholder:text-ink-3 focus:outline-none"
              />
            </div>
            <PrimaryButton
              variant="outline"
              onClick={async () => {
                setLoading(true)
                try {
                  const res = await desktopRequest<Record<string, unknown>>({
                    op: 'author_datastore_query',
                    card_id: cardId,
                    vault_id: vault.id,
                    q: search,
                    limit: 40,
                  })
                  setDsItems(Array.isArray(res.items) ? (res.items as Record<string, unknown>[]) : [])
                } finally {
                  setLoading(false)
                }
              }}
            >
              <RefreshCw size={12} />
              刷新
            </PrimaryButton>
          </div>
          <div className="min-h-0 flex-1 overflow-auto">
            <HumanDataView value={filteredDs} emptyHint="数据仓内暂无匹配条目。" onOpenImage={onOpenLightbox} />
          </div>
        </div>
      ) : (
        <div className="h-[460px] overflow-auto p-5">
          {mediaItems.length === 0 ? (
            <div className="py-16 text-center text-[13px] text-ink-3">媒体仓暂无素材。</div>
          ) : (
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
              {mediaItems.map((m, i) => {
                const path = String(m.abs_path ?? m.path ?? '')
                const name = String(m.label ?? m.name ?? path.split(/[\\/]/).pop() ?? `素材 ${i + 1}`)
                return (
                  <button
                    key={i}
                    type="button"
                    onClick={() => path && onOpenLightbox(name, path)}
                    className="group overflow-hidden rounded-xl border border-line bg-surface text-left transition-all hover:border-line-hover"
                  >
                    {path && (
                      <div className="aspect-video overflow-hidden bg-recess">
                        <img src={toMediaUrl(path)} alt={name} className="h-full w-full object-cover" loading="lazy" />
                      </div>
                    )}
                    <div className="truncate px-3 py-2 text-[12px] text-ink-2">{name}</div>
                  </button>
                )
              })}
            </div>
          )}
        </div>
      )}
    </Modal>
  )
}

/* ============================================================================
 * 3. 步骤详解弹窗（白话说明 + 可选只读底层代码）
 * ============================================================================ */
export function StepInspectorModal({
  step,
  cardId,
  slots,
  onClose,
  onAskAi,
}: {
  step: StepNodeModel | null
  cardId: string
  slots: Record<string, SlotFieldModel>
  onClose: () => void
  onAskAi: (prompt: string) => void
}) {
  const [tab, setTab] = useState<'overview' | 'code'>('overview')
  const [code, setCode] = useState('')
  const [loadingCode, setLoadingCode] = useState(false)

  useEffect(() => {
    setTab('overview')
    setCode('')
  }, [step?.id])

  useEffect(() => {
    if (tab !== 'code' || !step?.codeEntry?.file || !cardId) return
    let alive = true
    setLoadingCode(true)
    void desktopRequest<Record<string, unknown>>({
      op: 'author_read_code_file',
      card_id: cardId,
      file: step.codeEntry.file,
    })
      .then((res) => {
        if (alive) setCode(String(res.content ?? res.code ?? ''))
      })
      .catch((e) => {
        if (alive) setCode(`读取失败：${e instanceof Error ? e.message : String(e)}`)
      })
      .finally(() => {
        if (alive) setLoadingCode(false)
      })
    return () => {
      alive = false
    }
  }, [tab, step, cardId])

  const bound = (step?.boundInputKeys ?? []).map((k) => slots[k]).filter(Boolean)

  return (
    <Modal
      open={Boolean(step)}
      onClose={onClose}
      title={step ? `${step.no} · ${step.label}` : ''}
      subtitle={
        step?.freedom === 'locked'
          ? '锁死底座步骤 · 保障稳定性，不直接暴露手调插槽'
          : step?.freedom === 'vibe'
            ? 'AI 自由改步骤 · 适合交给 AI 按你的意图大幅迭代做法'
            : '插槽可调步骤 · 可通过场景插槽快速切换方向'
      }
      width={760}
      footer={
        step && (
          <div className="flex w-full items-center justify-between">
            {step.codeEntry ? (
              <Segmented
                size="sm"
                value={tab}
                onChange={setTab}
                options={[
                  { value: 'overview', label: '步骤白话说明' },
                  { value: 'code', label: '底层实现（只读）', icon: <Code2 size={11} /> },
                ]}
              />
            ) : (
              <span />
            )}
            <div className="flex items-center gap-2">
              <PrimaryButton
                variant="subtle"
                onClick={() => {
                  onClose()
                  onAskAi(`请帮我解释或优化步骤「${step.no} ${step.label}」：`)
                }}
              >
                <Sparkles size={12} className="text-acc-violet" />
                让 AI 改这一步
              </PrimaryButton>
              <PrimaryButton variant="mono" onClick={onClose}>
                关闭
              </PrimaryButton>
            </div>
          </div>
        )
      }
    >
      {step && tab === 'overview' ? (
        <div className="space-y-4 p-5">
          <div className="rounded-xl bg-surface p-4 shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
            <div className="text-[11.5px] font-medium text-ink-3">这一步负责做什么</div>
            <p className="mt-1.5 text-[13.5px] leading-relaxed text-ink">{step.summary}</p>
          </div>

          <div className="rounded-xl bg-surface p-4 shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
            <div className="mb-2.5 text-[11.5px] font-medium text-ink-3">关联的可调选项（{bound.length}）</div>
            {bound.length === 0 ? (
              <div className="flex items-center gap-2 text-[12.5px] text-ink-3">
                <Lock size={13} />
                无外部可调参数，由上游自动传递。
              </div>
            ) : (
              <div className="space-y-2">
                {bound.map((s) => (
                  <div key={s.key} className="flex items-center justify-between rounded-lg bg-recess px-3 py-2 text-[12.5px]">
                    <span className="text-ink-2">{s.label}</span>
                    <span className="font-medium text-ink">
                      {s.choices.find((c) => c.value === s.value)?.label || s.value || '默认'}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      ) : (
        <div className="p-4">
          {loadingCode ? (
            <div className="flex h-64 items-center justify-center gap-2 text-[12.5px] text-ink-3">
              <LoaderCircle size={15} className="animate-spin" />
              正在加载 {step?.codeEntry?.file}…
            </div>
          ) : (
            <pre className="max-h-[460px] overflow-auto rounded-xl bg-recess p-4 font-mono text-[12px] leading-relaxed text-ink-2">
              {code}
            </pre>
          )}
        </div>
      )}
    </Modal>
  )
}

/* ============================================================================
 * 4. 部署与分享弹窗（真实 author_validate_draft + author_deploy_to_runtime + author_export_package）
 * ============================================================================ */
export function DeployModal({
  open,
  onClose,
  cardTitle,
  draftSpec,
  onToast,
}: {
  open: boolean
  onClose: () => void
  cardTitle: string
  draftSpec: Record<string, unknown> | null
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [validating, setValidating] = useState(false)
  const [valid, setValid] = useState<boolean | null>(null)
  const [issues, setIssues] = useState<string[]>([])
  const [deploying, setDeploying] = useState(false)
  const [exporting, setExporting] = useState(false)
  const [resultMsg, setResultMsg] = useState('')

  useEffect(() => {
    if (!open || !draftSpec) return
    let alive = true
    setValidating(true)
    setResultMsg('')
    void desktopRequest<Record<string, unknown>>(
      { op: 'author_validate_draft', draft: draftSpec },
      { allowBusinessError: true },
    )
      .then((res) => {
        if (!alive) return
        setValid(res.valid === true)
        const errs = Array.isArray(res.errors)
          ? (res.errors as unknown[]).map((x) => (typeof x === 'string' ? x : JSON.stringify(x)))
          : []
        setIssues(errs)
      })
      .catch((e) => {
        if (!alive) return
        setValid(false)
        setIssues([e instanceof Error ? e.message : '校验失败'])
      })
      .finally(() => {
        if (alive) setValidating(false)
      })
    return () => {
      alive = false
    }
  }, [open, draftSpec])

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="部署到运行台 / 导出分享"
      subtitle={`当前卡带：${cardTitle}`}
      width={560}
      footer={
        <div className="flex w-full items-center justify-end gap-2">
          <PrimaryButton
            variant="outline"
            disabled={!valid || exporting || !draftSpec}
            onClick={async () => {
              if (!draftSpec) return
              setExporting(true)
              try {
                const res = await desktopRequest<Record<string, unknown>>({
                  op: 'author_export_package',
                  draft: draftSpec,
                })
                const outPath = String(res.package_path ?? res.path ?? '')
                setResultMsg(outPath ? `已导出成品包：${outPath}` : '卡带成品包导出成功')
                onToast('卡带包已导出', 'ok')
              } catch (e) {
                onToast(e instanceof Error ? e.message : '导出失败', 'warn')
              } finally {
                setExporting(false)
              }
            }}
          >
            <Download size={13} />
            {exporting ? '导出中…' : '导出 .cfcard 包'}
          </PrimaryButton>
          <PrimaryButton
            variant="run"
            disabled={!valid || deploying || !draftSpec}
            onClick={async () => {
              if (!draftSpec) return
              setDeploying(true)
              try {
                await desktopRequest({ op: 'author_deploy_to_runtime', draft: draftSpec })
                setResultMsg('已热推送至客户运行台（零停机版本槽将在下轮生效）')
                onToast('已部署到运行台', 'ok')
              } catch (e) {
                onToast(e instanceof Error ? e.message : '部署失败', 'warn')
              } finally {
                setDeploying(false)
              }
            }}
          >
            <Rocket size={13} />
            {deploying ? '部署中…' : '零停机热部署到运行台'}
          </PrimaryButton>
        </div>
      }
    >
      <div className="space-y-4 p-5">
        <div className="rounded-xl bg-surface p-4 shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
          <div className="text-[12px] font-medium text-ink-3">发布前契约校验</div>
          {validating ? (
            <div className="mt-2 flex items-center gap-2 text-[13px] text-ink-2">
              <LoaderCircle size={14} className="animate-spin text-acc-green" />
              正在检查步骤契约、插槽与输出声明…
            </div>
          ) : valid ? (
            <div className="mt-2 flex items-center gap-2 text-[13px] text-acc-green">
              <Check size={15} />
              校验通过，可安全热更新到 24h 客户运行台。
            </div>
          ) : (
            <div className="mt-2 space-y-1.5">
              {issues.map((m, i) => (
                <div key={i} className="flex items-start gap-2 text-[12.5px] text-acc-amber">
                  <TriangleAlert size={14} className="mt-0.5 shrink-0" />
                  <span>{m}</span>
                </div>
              ))}
            </div>
          )}
        </div>

        {resultMsg && (
          <div className="cf-pop rounded-xl bg-acc-green/12 px-4 py-3 text-[12.5px] text-acc-green">{resultMsg}</div>
        )}
      </div>
    </Modal>
  )
}

/* ============================================================================
 * 5. 高清图片灯箱
 * ============================================================================ */
export function LightboxModal({
  item,
  onClose,
}: {
  item: { title: string; path: string } | null
  onClose: () => void
}) {
  if (!item) return null
  return (
    <div
      className="cf-fade fixed inset-0 z-[130] flex flex-col items-center justify-center p-8 backdrop-blur-md"
      style={{ background: 'rgba(5, 6, 9, 0.86)' }}
      onClick={onClose}
    >
      <div
        className="cf-pop relative flex max-h-[90vh] max-w-[92vw] flex-col overflow-hidden rounded-2xl border border-line bg-chrome"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between gap-4 border-b border-line-soft px-4 py-3">
          <span className="truncate text-[13px] font-medium text-ink">{item.title}</span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void openExternalPath(item.path)}
              className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[12px] text-ink-2 hover:bg-hover hover:text-ink"
            >
              外部打开 <ExternalLink size={12} />
            </button>
            <button
              type="button"
              onClick={onClose}
              className="flex h-7 w-7 items-center justify-center rounded-md text-ink-3 hover:bg-hover hover:text-ink"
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

/* ============================================================================
 * 6. 宽敞的试跑结果大视窗（取代拥挤的底部窄条：视频/画廊/文档/白话卡片 + 1键验收）
 * ============================================================================ */
export function TrialResultModal({
  step,
  trial,
  trialHistory,
  trialRunning,
  onClose,
  onRunAgain,
  onSelectHistory,
  onToggleLock,
  onAskAi,
  onOpenLightbox,
}: {
  step: StepNodeModel | null
  trial: TrialSummary | null
  trialHistory: TrialSummary[]
  trialRunning: boolean
  onClose: () => void
  onRunAgain: () => void
  onSelectHistory: (trialId: string) => void
  onToggleLock: () => void
  onAskAi: (prompt: string, autoSend?: boolean) => void
  onOpenLightbox: (title: string, path: string) => void
}) {
  const primaryOutput = useMemo(() => extractPrimaryTrialOutput(trial), [trial])
  const trialError = useMemo(() => extractTrialError(trial), [trial])
  const artifacts = useMemo(() => {
    const discovered = discoverArtifactsFromValue(primaryOutput)
    const imgSeen = new Set(discovered.images.map((x) => x.path))
    if (Array.isArray(trial?.images)) {
      for (const im of trial.images) {
        const p = String(im.abs_path ?? im.path ?? '').trim()
        if (p && !imgSeen.has(p)) {
          imgSeen.add(p)
          discovered.images.unshift({
            label: String(im.label || p.split(/[\\/]/).pop() || '产出画面'),
            path: p,
          })
        }
      }
    }
    return discovered
  }, [primaryOutput, trial])

  const [activeDocPath, setActiveDocPath] = useState('')
  const [docContent, setDocContent] = useState('')
  const [docLoading, setDocLoading] = useState(false)

  useEffect(() => {
    const firstDoc = artifacts.textFiles[0]?.path ?? ''
    setActiveDocPath(firstDoc)
    setDocContent('')
  }, [artifacts.textFiles, trial?.trial_id])

  useEffect(() => {
    if (!activeDocPath || !step) return
    let alive = true
    setDocLoading(true)
    void readLocalTextFile(activeDocPath)
      .then((txt) => {
        if (alive) setDocContent(txt)
      })
      .catch(() => {
        if (alive) setDocContent('')
      })
      .finally(() => {
        if (alive) setDocLoading(false)
      })
    return () => {
      alive = false
    }
  }, [activeDocPath, step])

  const isError = Boolean(trial && (trial.ok === false || trial.status === 'failed' || trial.status === 'error'))
  const durationMs = trial?.elapsed_ms ?? trial?.duration_ms
  const activeTid = trial?.trial_id || trial?.id || ''

  const quickActions = useMemo(() => {
    if (!step) return []
    if (isError) {
      return [
        {
          label: '自动诊断并修复报错',
          desc: '让 AI 结合这次失败记录直接定位根因并给出修正方案',
          prompt: `步骤「${step.no} ${step.label}」刚才试跑报错了，请结合这次试跑记录帮我定位原因并直接修复。`,
          autoSend: true,
        },
        {
          label: '检查依赖接口与凭证',
          desc: '排查是不是上游数据为空、超时或外部服务限流',
          prompt: `请帮我检查步骤「${step.no} ${step.label}」的依赖输入与外部调用，看看为什么会异常。`,
          autoSend: true,
        },
        {
          label: '换成更稳妥的做法',
          desc: '保留目标不变，降低这一步出错概率',
          prompt: `步骤「${step.no} ${step.label}」不够稳，请帮我改成更稳妥的实现思路，我具体希望：`,
          autoSend: false,
        },
      ]
    }
    return [
      {
        label: '提高筛选/产出精度',
        desc: '觉得结果太泛或不够惊艳？让 AI 收紧标准',
        prompt: `步骤「${step.no} ${step.label}」刚才试跑的结果有点偏泛，请帮我提高这一步的标准与精准度。`,
        autoSend: true,
      },
      {
        label: '压缩废话，更直白好用',
        desc: '去掉套话与冗余字段，让下一步接手更顺畅',
        prompt: `请帮我优化步骤「${step.no} ${step.label}」，把产出精简得更干练、更聚焦重点。`,
        autoSend: true,
      },
      {
        label: '按我的想法微调这一步',
        desc: '打开右侧 AI 助手，直接说出你要改的方向',
        prompt: `基于步骤「${step.no} ${step.label}」刚才这次试跑结果，我想这样调整：`,
        autoSend: false,
      },
    ]
  }, [step, isError])

  const trialLogs = useMemo(() => {
    if (!Array.isArray(trial?.logs)) return []
    return trial.logs
      .map((item) => {
        if (typeof item === 'string') return item
        if (item && typeof item === 'object') {
          const rec = item as Record<string, unknown>
          return String(rec.message ?? rec.msg ?? rec.text ?? '')
        }
        return ''
      })
      .filter(Boolean)
      .slice(-24)
  }, [trial])

  return (
    <Modal
      open={Boolean(step)}
      onClose={onClose}
      width={940}
      title={
        step && (
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-mono text-[13px] text-ink-3 tabular-nums">{step.no}</span>
            <span>{step.label}</span>
            {trialRunning ? (
              <span className="inline-flex items-center gap-1 rounded-full bg-acc-green/14 px-2 py-0.5 text-[11px] font-medium text-acc-green">
                <LoaderCircle size={11} className="animate-spin" />
                正在试跑…
              </span>
            ) : trial ? (
              <span
                className={cx(
                  'inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium',
                  isError ? 'bg-acc-red/14 text-acc-red' : 'bg-acc-green/14 text-acc-green',
                )}
              >
                {isError ? <TriangleAlert size={11} /> : <Check size={11} />}
                {isError ? '本次异常' : '试跑完成'}
                {durationMs ? ` · ${formatDurationMs(durationMs)}` : ''}
              </span>
            ) : (
              <span className="rounded-full bg-slot px-2 py-0.5 text-[11px] text-ink-3">尚未试跑</span>
            )}
          </div>
        )
      }
      subtitle={step?.summary}
      footer={
        step && (
          <div className="flex w-full items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              {trialHistory.length > 0 && (
                <Dropdown
                  side="top"
                  panelClassName="w-72"
                  trigger={(_open, toggle) => (
                    <button
                      type="button"
                      onClick={toggle}
                      className="inline-flex h-7 items-center gap-1.5 rounded-lg border border-line bg-surface px-2.5 text-[12px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                    >
                      <History size={12.5} className="text-ink-3" />
                      <span>历史记录（{trialHistory.length}）</span>
                      <ChevronDown size={12} className="text-ink-3" />
                    </button>
                  )}
                >
                  {(close) => (
                    <div className="max-h-60 overflow-auto">
                      {trialHistory.map((h, i) => {
                        const tid = h.trial_id || h.id || ''
                        const hErr = h.ok === false || h.status === 'failed' || h.status === 'error'
                        const dur = h.elapsed_ms ?? h.duration_ms
                        return (
                          <MenuItem
                            key={tid || i}
                            active={tid === activeTid}
                            onClick={() => {
                              if (tid) onSelectHistory(tid)
                              close()
                            }}
                            hint={dur ? formatDurationMs(dur) : undefined}
                          >
                            <span
                              className={cx(
                                'h-1.5 w-1.5 shrink-0 rounded-full',
                                hErr ? 'bg-acc-red' : 'bg-acc-green',
                              )}
                            />
                            <span className="truncate">
                              {h.created_at ? h.created_at.replace('T', ' ').slice(5, 16) : `第 ${trialHistory.length - i} 次试跑`}
                            </span>
                            {h.is_locked && <Lock size={11} className="shrink-0 text-acc-amber" />}
                          </MenuItem>
                        )
                      })}
                    </div>
                  )}
                </Dropdown>
              )}
              {trial?.created_at && (
                <span className="hidden text-[11.5px] text-ink-3 sm:inline">
                  时间：{trial.created_at.replace('T', ' ').slice(0, 19)}
                </span>
              )}
            </div>

            <div className="flex items-center gap-2">
              <PrimaryButton variant="run" disabled={trialRunning} onClick={onRunAgain}>
                {trialRunning ? <LoaderCircle size={12.5} className="animate-spin" /> : <Play size={12} fill="currentColor" />}
                {trialRunning ? '试跑中…' : '重新试跑本步'}
              </PrimaryButton>
              <PrimaryButton variant="outline" onClick={onClose}>
                关闭
              </PrimaryButton>
            </div>
          </div>
        )
      }
    >
      {step && (
        <div className="grid min-h-[460px] grid-cols-1 divide-y divide-line-soft lg:grid-cols-[1fr_272px] lg:divide-x lg:divide-y-0">
          {/* 左主区：宽敞的成果检阅台（零原始 JSON） */}
          <div className="min-h-0 space-y-5 overflow-auto p-5">
            {trialRunning ? (
              <div className="flex h-72 flex-col items-center justify-center gap-3 text-center">
                <LoaderCircle size={24} className="animate-spin text-acc-green" />
                <div className="text-[14px] font-medium text-ink">正在试跑「{step.label}」…</div>
                <div className="text-[12.5px] text-ink-3">完成后将自动以白话卡片、图片或视频方式呈现在这里</div>
              </div>
            ) : !trial ? (
              <div className="flex h-72 flex-col items-center justify-center gap-3 text-center">
                <div className="text-[14px] font-medium text-ink">这一步还没有试跑过</div>
                <div className="max-w-sm text-[12.5px] text-ink-3">
                  点击下方按钮运行一次真实试跑，产出画面、文档或白话数据都会同步内嵌到画布节点卡片里。
                </div>
                <PrimaryButton variant="run" onClick={onRunAgain} className="mt-1 h-8 px-4">
                  <Play size={12} fill="currentColor" />
                  立即试跑这一步
                </PrimaryButton>
              </div>
            ) : (
              <>
                {/* 1. 视频成片直播区 */}
                {artifacts.videos.length > 0 && (
                  <section className="space-y-2.5">
                    <div className="flex items-center gap-1.5 text-[12px] font-medium text-ink-3">
                      <Film size={13} className="text-acc-green" />
                      视频成品（{artifacts.videos.length}）
                    </div>
                    <div className="space-y-3">
                      {artifacts.videos.map((v, i) => (
                        <div key={i} className="overflow-hidden rounded-xl border border-line bg-recess">
                          <video
                            src={toMediaUrl(v.path)}
                            controls
                            playsInline
                            preload="metadata"
                            className="max-h-[340px] w-full bg-black object-contain"
                          />
                          <div className="flex items-center justify-between gap-2 px-3 py-2 text-[12px]">
                            <span className="truncate font-medium text-ink">{v.label}</span>
                            <button
                              type="button"
                              onClick={() => void openExternalPath(v.path)}
                              className="inline-flex shrink-0 items-center gap-1 text-ink-3 transition-colors hover:text-ink"
                            >
                              外部打开 <ExternalLink size={11.5} />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </section>
                )}

                {/* 2. 实拍/分镜图片画廊 */}
                {artifacts.images.length > 0 && (
                  <section className="space-y-2.5">
                    <div className="flex items-center gap-1.5 text-[12px] font-medium text-ink-3">
                      <ImageIcon size={13} className="text-acc-amber" />
                      产出画面（{artifacts.images.length}，点击查看大图）
                    </div>
                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
                      {artifacts.images.map((im, i) => (
                        <button
                          key={i}
                          type="button"
                          onClick={() => onOpenLightbox(im.label, im.path)}
                          className="group overflow-hidden rounded-xl border border-line bg-surface text-left transition-all hover:border-line-hover"
                        >
                          <div className="aspect-video overflow-hidden bg-recess">
                            <img
                              src={toMediaUrl(im.path)}
                              alt={im.label}
                              className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                              loading="lazy"
                            />
                          </div>
                          <div className="truncate px-2.5 py-1.5 text-[11.5px] text-ink-2">{im.label}</div>
                        </button>
                      ))}
                    </div>
                  </section>
                )}

                {/* 2.5 音频配音/音轨试听 */}
                {artifacts.audios.length > 0 && (
                  <section className="space-y-2">
                    <div className="text-[12px] font-medium text-ink-3">产出音频（{artifacts.audios.length}）</div>
                    <div className="space-y-2">
                      {artifacts.audios.map((a, i) => (
                        <div
                          key={i}
                          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-line bg-surface px-3.5 py-2.5"
                        >
                          <span className="truncate text-[12.5px] font-medium text-ink">{a.label}</span>
                          <audio src={toMediaUrl(a.path)} controls preload="metadata" className="h-8 max-w-full" />
                        </div>
                      ))}
                    </div>
                  </section>
                )}

                {/* 3. 自动展开的关联文档/蓝图 */}
                {artifacts.textFiles.length > 0 && (
                  <section className="space-y-2.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5 text-[12px] font-medium text-ink-3">
                        <FileText size={13} className="text-acc-violet" />
                        产出文档（{artifacts.textFiles.length}）
                      </div>
                      {activeDocPath && (
                        <button
                          type="button"
                          onClick={() => void openExternalPath(activeDocPath)}
                          className="inline-flex items-center gap-1 text-[11.5px] text-ink-3 hover:text-ink"
                        >
                          外部打开 <ExternalLink size={11} />
                        </button>
                      )}
                    </div>
                    {artifacts.textFiles.length > 1 && (
                      <div className="flex flex-wrap gap-1.5">
                        {artifacts.textFiles.map((d) => (
                          <button
                            key={d.path}
                            type="button"
                            onClick={() => setActiveDocPath(d.path)}
                            className={cx(
                              'rounded-lg px-2.5 py-1 text-[11.5px] transition-colors',
                              activeDocPath === d.path
                                ? 'bg-hover font-medium text-ink'
                                : 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
                            )}
                          >
                            {d.label}
                          </button>
                        ))}
                      </div>
                    )}
                    <div className="rounded-xl border border-line-soft bg-surface p-4">
                      {docLoading ? (
                        <div className="flex items-center gap-2 text-[12.5px] text-ink-3">
                          <LoaderCircle size={14} className="animate-spin" />
                          正在读取产出文档…
                        </div>
                      ) : activeDocPath.toLowerCase().endsWith('.json') ? (
                        <HumanDataView value={docContent} onOpenImage={onOpenLightbox} />
                      ) : (
                        <HumanMarkdown text={docContent || '文档内容为空。'} />
                      )}
                    </div>
                  </section>
                )}

                {/* 4. 异常说明卡片（干净人类语言，绝不倾倒底层的 schema/exit_code 信封） */}
                {trialError && (
                  <section className="space-y-2.5">
                    <div className="rounded-xl border border-acc-red/30 bg-acc-red/8 p-4">
                      <div className="flex items-center gap-2 text-[13px] font-semibold text-acc-red">
                        <TriangleAlert size={15} />
                        本步试跑遇到异常
                      </div>
                      <p className="mt-2 break-all text-[12.5px] leading-relaxed text-ink">{trialError.message}</p>
                    </div>
                    {trialError.stderrTail && (
                      <details className="rounded-xl border border-line-soft bg-surface px-3.5 py-2.5">
                        <summary className="cursor-pointer text-[12px] font-medium text-ink-3 hover:text-ink">
                          展开运行器原始日志摘录（供排查参考）
                        </summary>
                        <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-recess p-3 font-mono text-[11.5px] leading-relaxed text-ink-2">
                          {trialError.stderrTail}
                        </pre>
                      </details>
                    )}
                  </section>
                )}

                {/* 5. 结构化白话结果卡片 */}
                {primaryOutput !== null && (
                  <section className="space-y-2.5">
                    <div className="text-[12px] font-medium text-ink-3">本步结构化产出</div>
                    <HumanDataView
                      value={primaryOutput}
                      emptyHint="这一步已完成，没有额外的文字输出。"
                      onOpenImage={onOpenLightbox}
                    />
                  </section>
                )}

                {/* 5. 异常或有日志时提供简洁运行摘录 */}
                {isError && trialLogs.length > 0 && (
                  <section className="space-y-2">
                    <div className="text-[12px] font-medium text-acc-amber">执行过程摘录</div>
                    <div className="space-y-1 rounded-xl border border-acc-amber/25 bg-recess p-3 text-[12px] text-ink-2">
                      {trialLogs.map((line, idx) => (
                        <div key={idx} className="leading-relaxed">
                          {line}
                        </div>
                      ))}
                    </div>
                  </section>
                )}
              </>
            )}
          </div>

          {/* 右侧栏：锁定满意样本 + 1 键 AI 调优（无手填参数框！） */}
          <aside className="flex flex-col justify-between gap-5 bg-recess/40 p-4">
            <div className="space-y-5">
              {/* 样本验收锁定 */}
              <div className="space-y-2">
                <div className="text-[11.5px] font-medium text-ink-3">样本验收</div>
                <button
                  type="button"
                  disabled={!trial?.trial_id}
                  onClick={onToggleLock}
                  className={cx(
                    'flex w-full items-center justify-between rounded-xl border px-3.5 py-2.5 text-left text-[12.5px] font-medium transition-all disabled:opacity-40',
                    trial?.is_locked
                      ? 'border-acc-amber/40 bg-acc-amber/12 text-acc-amber'
                      : 'border-line bg-surface text-ink hover:border-line-hover hover:bg-hover',
                  )}
                >
                  <span className="flex items-center gap-2">
                    <Lock size={13.5} />
                    {trial?.is_locked ? '已锁定为满意样本' : '锁定为满意样本'}
                  </span>
                  {trial?.is_locked && <Check size={13.5} />}
                </button>
                <p className="text-[11.5px] leading-relaxed text-ink-3">
                  锁定后，后续让 AI 改动上下游步骤时，会自动把这份产出作为参照基准。
                </p>
              </div>

              {/* 1 键 AI 调优动作 */}
              <div className="space-y-2">
                <div className="text-[11.5px] font-medium text-ink-3">一键交给 AI 调优</div>
                <div className="space-y-2">
                  {quickActions.map((act) => (
                    <button
                      key={act.label}
                      type="button"
                      onClick={() => onAskAi(act.prompt, act.autoSend)}
                      className="group flex w-full items-start gap-2.5 rounded-xl border border-line bg-surface p-3 text-left transition-all hover:border-line-hover hover:bg-hover"
                    >
                      <Sparkles size={13.5} className="mt-0.5 shrink-0 text-acc-violet" />
                      <div className="min-w-0 flex-1">
                        <div className="text-[12.5px] font-medium text-ink">{act.label}</div>
                        <div className="mt-0.5 text-[11.5px] leading-snug text-ink-3">{act.desc}</div>
                      </div>
                      <ArrowRight
                        size={13}
                        className="mt-0.5 shrink-0 text-ink-3 transition-transform group-hover:translate-x-0.5 group-hover:text-ink"
                      />
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <PrimaryButton
              variant="mono"
              className="h-9 w-full rounded-xl"
              onClick={() => onAskAi(`请帮我一起打磨步骤「${step.no} ${step.label}」，我的想法是：`, false)}
            >
              <Sparkles size={13} />
              和 AI 对话改这一步
            </PrimaryButton>
          </aside>
        </div>
      )}
    </Modal>
  )
}

/* ============================================================================
 * 7. 运行轨迹记录弹窗
 * ============================================================================ */
export function LogsModal({
  open,
  onClose,
  logs,
  onClear,
}: {
  open: boolean
  onClose: () => void
  logs: AuthorLogLine[]
  onClear: () => void
}) {
  return (
    <Modal
      open={open}
      onClose={onClose}
      title="运行轨迹记录"
      subtitle={`本次设计会话已记录 ${logs.length} 条动态`}
      width={720}
      footer={
        <div className="flex w-full items-center justify-between">
          <PrimaryButton variant="outline" disabled={logs.length === 0} onClick={onClear}>
            <Trash2 size={12.5} />
            清空记录
          </PrimaryButton>
          <PrimaryButton variant="mono" onClick={onClose}>
            关闭
          </PrimaryButton>
        </div>
      }
    >
      <div className="min-h-[340px] max-h-[500px] overflow-auto p-4">
        {logs.length === 0 ? (
          <div className="flex h-64 items-center justify-center text-[13px] text-ink-3">
            还没有运行记录，点击画布上任意步骤的「试跑」即可查看过程动态。
          </div>
        ) : (
          <div className="space-y-1.5">
            {[...logs].reverse().map((row) => (
              <div
                key={row.id}
                className="flex items-start gap-2.5 rounded-xl bg-surface px-3.5 py-2.5 text-[12.5px] shadow-[inset_0_0_0_1px_var(--cf-line-soft)]"
              >
                <span
                  className={cx(
                    'mt-1.5 h-2 w-2 shrink-0 rounded-full',
                    row.level === 'ok'
                      ? 'bg-acc-green'
                      : row.level === 'err'
                        ? 'bg-acc-red'
                        : row.level === 'warn'
                          ? 'bg-acc-amber'
                          : 'bg-ink-3',
                  )}
                />
                <span className="shrink-0 font-mono text-[11.5px] text-ink-3 tabular-nums">{row.time}</span>
                <span className="min-w-0 flex-1 text-ink">{row.message}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    </Modal>
  )
}
