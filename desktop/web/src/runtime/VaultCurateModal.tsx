import { useCallback, useEffect, useMemo, useState } from 'react'
import { Ban, Check, Database, ExternalLink, LoaderCircle, MessageSquareQuote, Pin, RefreshCw, Search } from 'lucide-react'
import { desktopRequest, isHttpWebBridge } from '../bridge/relayClient'
import { Modal, PrimaryButton, cx } from '../design/Primitives'
import { isVaultCuratable, type DatastoreProbe, type VaultRecentItem } from './types'

interface EnrichedEvidenceMeta {
  quotes: { speaker?: string; role_or_channel?: string; text: string }[]
  assets: { url: string; caption: string; isShot: boolean }[]
}

type CurateFilter = 'all' | 'fresh' | 'unbroadcast' | 'pinned' | 'aired' | 'ignored'

export interface VaultTarget {
  cardId: string
  vaultId: string
  title: string
  dbName?: string
}

export default function VaultCurateModal({
  target,
  onClose,
  onChanged,
  onOpenLightbox,
  onToast,
}: {
  target: VaultTarget | null
  onClose: () => void
  onChanged: () => void
  onOpenLightbox?: (title: string, path: string) => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [loading, setLoading] = useState(false)
  const [probe, setProbe] = useState<DatastoreProbe | null>(null)
  const [evidenceById, setEvidenceById] = useState<Record<number, EnrichedEvidenceMeta>>({})
  const [err, setErr] = useState('')
  const [filter, setFilter] = useState<CurateFilter>('all')
  const [query, setQuery] = useState('')
  const [busyItemId, setBusyItemId] = useState<number | null>(null)

  const load = useCallback(async () => {
    if (!target) return
    setLoading(true)
    setErr('')
    try {
      const [res, newsRes] = await Promise.all([
        desktopRequest<Record<string, unknown>>({
          op: 'runtime_vault_list',
          card_id: target.cardId,
          vault_id: target.vaultId,
        }),
        isHttpWebBridge()
          ? fetch('/api/news?limit=80&sort=latest')
              .then((r) => (r.ok ? r.json() : null))
              .catch(() => null)
          : Promise.resolve(null),
      ])
      const ds = (res.datastore as DatastoreProbe | undefined) ?? null
      setProbe(ds)
      if (!ds || ds.ok === false) {
        setErr(String(ds?.error || '无法读取料仓数据'))
      }
      if (newsRes && Array.isArray((newsRes as Record<string, unknown>).items)) {
        const map: Record<number, EnrichedEvidenceMeta> = {}
        for (const raw of (newsRes as { items: Record<string, unknown>[] }).items) {
          const id = Number(raw.id)
          if (!Number.isFinite(id) || id <= 0) continue
          const quotes = Array.isArray(raw.quotes)
            ? (raw.quotes as Record<string, unknown>[])
                .map((q) => ({
                  speaker: typeof q.speaker === 'string' ? q.speaker : undefined,
                  role_or_channel: typeof q.role_or_channel === 'string' ? q.role_or_channel : undefined,
                  text: String(q.zh_translation || q.quote_text || '').trim(),
                }))
                .filter((q) => q.text.length > 0)
            : []
          const assets = Array.isArray(raw.assets)
            ? (raw.assets as Record<string, unknown>[])
                .map((a) => {
                  const rel = String(a.local_rel_path || '').replace(/^\/+/, '')
                  if (!rel) return null
                  return {
                    url: `/api/evidence/file/${rel.split('/').map(encodeURIComponent).join('/')}`,
                    caption: String(a.caption || raw.title || ''),
                    isShot: a.asset_type === 'screenshot',
                  }
                })
                .filter((x): x is { url: string; caption: string; isShot: boolean } => x !== null)
            : []
          if (quotes.length > 0 || assets.length > 0) {
            map[id] = { quotes, assets }
          }
        }
        setEvidenceById(map)
      } else {
        setEvidenceById({})
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : '读取料仓失败')
      setProbe(null)
    } finally {
      setLoading(false)
    }
  }, [target])

  useEffect(() => {
    if (!target) return
    setFilter('all')
    setQuery('')
    void load()
  }, [target, load])

  const hasNewsTable = useMemo(() => isVaultCuratable(probe), [probe])

  const items = useMemo(() => {
    const raw = Array.isArray(probe?.recent_items) ? probe!.recent_items! : []
    const kw = query.trim().toLowerCase()
    return raw.filter((it) => {
      const flag = it.editorial_flag || 'normal'
      const aired = Boolean(it.used_in_video)
      if (filter === 'fresh' && !(it.is_fresh_24h && !aired && flag !== 'ignored')) return false
      if (filter === 'unbroadcast' && (aired || flag === 'ignored')) return false
      if (filter === 'pinned' && flag !== 'pinned') return false
      if (filter === 'aired' && !aired) return false
      if (filter === 'ignored' && flag !== 'ignored') return false
      if (kw) {
        const hay = `${it.title || ''} ${it.source || ''} ${it.summary || ''}`.toLowerCase()
        if (!hay.includes(kw)) return false
      }
      return true
    })
  }, [probe, filter, query])

  const curate = async (item: VaultRecentItem, nextFlag: 'pinned' | 'ignored' | 'normal') => {
    if (!target || !item.id || busyItemId !== null) return
    setBusyItemId(item.id)
    try {
      const res = await desktopRequest<Record<string, unknown>>({
        op: 'runtime_vault_curate',
        card_id: target.cardId,
        vault_id: target.vaultId,
        item_id: item.id,
        editorial_flag: nextFlag,
      })
      if (res.datastore && typeof res.datastore === 'object') {
        setProbe(res.datastore as DatastoreProbe)
      } else {
        await load()
      }
      onChanged()
      onToast(
        nextFlag === 'pinned'
          ? '已置顶：下轮将优先采用此条'
          : nextFlag === 'ignored'
            ? '已忽略：后续自动跳过'
            : '已恢复默认排序',
        'ok',
      )
    } catch (e) {
      onToast(e instanceof Error ? e.message : '更新挑料状态失败', 'warn')
    } finally {
      setBusyItemId(null)
    }
  }

  return (
    <Modal
      open={Boolean(target)}
      onClose={onClose}
      width={860}
      title={
        <span className="flex items-center gap-2">
          <Database size={15} className="text-ink-2" />
          <span>{target?.title || '共享料仓'}</span>
          {target?.dbName && (
            <span className="rounded bg-slot px-1.5 py-0.5 font-mono text-[11px] font-normal text-ink-3">
              {target.dbName}
            </span>
          )}
        </span>
      }
      subtitle="在这里把好选题置顶（下轮优先出片），或跳过不想拍的条目；无需碰数据库"
      footer={
        <div className="flex w-full items-center justify-between">
          <span className="text-[12px] text-ink-3">
            当前库存 {probe?.main_rows ?? probe?.total_rows ?? 0} 条 · 待拍 {probe?.unbroadcast_count ?? 0} 条 · 置顶{' '}
            {probe?.pinned_count ?? 0} 条
          </span>
          <div className="flex items-center gap-2">
            <PrimaryButton variant="outline" disabled={loading} onClick={() => void load()}>
              <RefreshCw size={12.5} className={loading ? 'animate-spin' : undefined} />
              刷新
            </PrimaryButton>
            <PrimaryButton variant="mono" onClick={onClose}>
              完成
            </PrimaryButton>
          </div>
        </div>
      }
    >
      <div className="flex h-[540px] flex-col">
        {/* 筛选条 */}
        <div className="flex flex-wrap items-center justify-between gap-2.5 border-b border-line-soft px-5 py-3">
          <div className="flex flex-wrap gap-1 rounded-lg bg-recess p-0.5">
            {([
              ['all', `全部 ${probe?.recent_items?.length ?? 0}`],
              ['fresh', `24h 新鲜 ${probe?.fresh_24h_unbroadcast ?? 0}`],
              ['unbroadcast', `待拍 ${probe?.unbroadcast_count ?? 0}`],
              ['pinned', `置顶 ${probe?.pinned_count ?? 0}`],
              ['aired', `已用 ${probe?.aired_count ?? 0}`],
              ['ignored', `跳过 ${probe?.ignored_count ?? 0}`],
            ] as [CurateFilter, string][]).map(([k, lbl]) => (
              <button
                key={k}
                type="button"
                onClick={() => setFilter(k)}
                className={cx(
                  'h-6 rounded-md px-2.5 text-[11.5px] font-medium transition-colors',
                  filter === k ? 'bg-surface text-ink shadow-xs' : 'text-ink-3 hover:text-ink',
                )}
              >
                {lbl}
              </button>
            ))}
          </div>

          <div className="flex w-52 items-center gap-1.5 rounded-lg border border-line bg-slot px-2.5 py-1">
            <Search size={13} className="shrink-0 text-ink-3" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="搜索标题或来源…"
              className="w-full bg-transparent text-[12px] text-ink placeholder:text-ink-3 focus:outline-none"
            />
          </div>
        </div>

        {/* 条目列表 */}
        <div className="min-h-0 flex-1 overflow-auto p-5">
          {loading && !probe ? (
            <div className="flex h-full items-center justify-center gap-2 text-[13px] text-ink-3">
              <LoaderCircle size={16} className="animate-spin" />
              正在读取料仓条目…
            </div>
          ) : err ? (
            <div className="rounded-xl border border-acc-amber/30 bg-acc-amber/8 px-4 py-3 text-[12.5px] text-acc-amber">
              {err}
            </div>
          ) : items.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center text-center text-[13px] text-ink-3">
              <p>当前筛选下暂无条目。</p>
              <p className="mt-1 text-[12px]">上游采集任务跑完后，新素材会自动进入这里。</p>
            </div>
          ) : (
            <div className="space-y-2.5">
              {!hasNewsTable && (
                <div className="mb-3 rounded-lg border border-line bg-slot px-3.5 py-2 text-[12px] text-ink-2">
                  当前料仓为只读母版库存表，仅展示最近条目；置顶/跳过标记适用于含素材队列的数据仓。
                </div>
              )}

              {items.map((it) => {
                const flag = it.editorial_flag || 'normal'
                const isPinned = flag === 'pinned'
                const isIgnored = flag === 'ignored'
                const isAired = Boolean(it.used_in_video)
                const isBusy = busyItemId === it.id

                return (
                  <div
                    key={it.id}
                    className={cx(
                      'rounded-xl border px-4 py-3 transition-colors',
                      isPinned
                        ? 'border-strong bg-surface shadow-[0_1px_4px_rgba(20,20,18,0.06)]'
                        : isIgnored
                          ? 'border-line-soft bg-slot/60 opacity-60'
                          : 'border-line bg-surface',
                    )}
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-1.5">
                          {isPinned && (
                            <span className="inline-flex items-center gap-1 rounded bg-cta px-1.5 py-0.5 text-[10.5px] font-medium text-cta-fg">
                              <Pin size={9.5} />
                              置顶必拍
                            </span>
                          )}
                          {isAired && (
                            <span className="inline-flex items-center gap-1 rounded border border-line bg-slot px-1.5 py-0.5 text-[10.5px] text-ink-2">
                              <Check size={9.5} className="text-acc-green" />
                              已使用
                            </span>
                          )}
                          {isIgnored && (
                            <span className="rounded bg-recess px-1.5 py-0.5 text-[10.5px] text-ink-3">已跳过</span>
                          )}
                          {!isAired && !isIgnored && it.is_fresh_24h && (
                            <span className="rounded border border-line bg-slot px-1.5 py-0.5 text-[10.5px] text-ink-2">
                              24h 新鲜
                            </span>
                          )}
                          <span className="text-[13.5px] leading-snug font-medium text-ink">{it.title}</span>
                        </div>

                        {it.summary && (
                          <p className="mt-1.5 line-clamp-2 text-[12px] leading-[1.55] text-ink-2">{it.summary}</p>
                        )}

                        {evidenceById[it.id]?.quotes?.length ? (
                          <div className="mt-2 rounded-lg border-l-2 border-strong/35 bg-slot/60 px-2.5 py-1.5 text-[11.5px] leading-relaxed text-ink-2">
                            <span className="inline-flex items-center gap-1 align-middle text-ink-3">
                              <MessageSquareQuote size={11.5} />
                            </span>{' '}
                            “{evidenceById[it.id].quotes[0].text}”
                            {evidenceById[it.id].quotes[0].speaker && (
                              <span className="ml-1 text-[10.5px] text-ink-3">
                                — {evidenceById[it.id].quotes[0].speaker}
                              </span>
                            )}
                          </div>
                        ) : null}

                        {evidenceById[it.id]?.assets?.length ? (
                          <div className="mt-2 flex flex-wrap gap-2">
                            {evidenceById[it.id].assets.slice(0, 3).map((a, ai) => (
                              <button
                                key={ai}
                                type="button"
                                onClick={() => onOpenLightbox?.(a.caption || it.title, a.url)}
                                className="group relative h-[64px] w-[114px] overflow-hidden rounded-md border border-line bg-recess transition-colors hover:border-strong"
                              >
                                <img
                                  src={a.url}
                                  alt={a.caption}
                                  className="h-full w-full object-cover transition-transform duration-150 group-hover:scale-[1.03]"
                                  loading="lazy"
                                />
                                {a.isShot && (
                                  <span className="absolute right-1 bottom-1 rounded bg-black/70 px-1 py-0.2 text-[9.5px] text-white">
                                    实拍
                                  </span>
                                )}
                              </button>
                            ))}
                          </div>
                        ) : null}

                        <div className="mt-2 flex flex-wrap items-center gap-2 text-[11px] text-ink-3">
                          {it.source && <span>{it.source}</span>}
                          {it.time && (
                            <>
                              <span className="opacity-40">·</span>
                              <span className="font-mono tabular-nums">{it.time}</span>
                            </>
                          )}
                          {typeof it.value_score === 'number' && it.value_score > 0 && (
                            <>
                              <span className="opacity-40">·</span>
                              <span className="font-mono tabular-nums">评分 {it.value_score.toFixed(1)}</span>
                            </>
                          )}
                          {it.url && /^https?:\/\//i.test(it.url) && (
                            <>
                              <span className="opacity-40">·</span>
                              <a
                                href={it.url}
                                target="_blank"
                                rel="noreferrer"
                                className="inline-flex items-center gap-0.5 text-ink-2 hover:text-ink"
                              >
                                原文 <ExternalLink size={10} />
                              </a>
                            </>
                          )}
                        </div>
                      </div>

                      {hasNewsTable && it.id > 0 && (
                        <div className="flex shrink-0 items-center gap-1.5">
                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={() => void curate(it, isPinned ? 'normal' : 'pinned')}
                            className={cx(
                              'inline-flex h-7 items-center gap-1 rounded-md border px-2.5 text-[11.5px] font-medium transition-colors disabled:opacity-45',
                              isPinned
                                ? 'border-cta bg-cta text-cta-fg'
                                : 'border-line bg-slot text-ink-2 hover:border-line-hover hover:text-ink',
                            )}
                          >
                            <Pin size={11} />
                            {isPinned ? '取消置顶' : '置顶'}
                          </button>
                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={() => void curate(it, isIgnored ? 'normal' : 'ignored')}
                            className={cx(
                              'inline-flex h-7 items-center gap-1 rounded-md border px-2.5 text-[11.5px] transition-colors disabled:opacity-45',
                              isIgnored
                                ? 'border-line-hover bg-surface text-ink'
                                : 'border-line bg-surface text-ink-3 hover:border-line-hover hover:text-ink',
                            )}
                          >
                            <Ban size={11} />
                            {isIgnored ? '恢复' : '跳过'}
                          </button>
                        </div>
                      )}
                    </div>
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
