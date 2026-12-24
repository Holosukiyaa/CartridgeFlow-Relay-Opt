import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  Ban,
  Camera,
  Database,
  ExternalLink,
  Flame,
  LoaderCircle,
  MessageSquareQuote,
  Pin,
  RefreshCw,
  Search,
} from 'lucide-react'
import { toMediaUrl } from '../bridge/mediaUrl'
import { isHttpWebBridge } from '../bridge/relayClient'
import { cx } from '../design/Primitives'
import { formatEpochShort, type MemoryRound, type RoundCollection } from './types'

interface ApiNewsQuote {
  id?: number
  speaker?: string
  role_or_channel?: string
  quote_text?: string
  zh_translation?: string
  permalink?: string
}

interface ApiNewsAsset {
  id?: number
  asset_type?: string
  local_rel_path?: string
  caption?: string
  width?: number
  height?: number
}

interface ApiNewsItem {
  id: number
  cluster_id?: string
  title?: string
  zh_title?: string
  headline?: string
  zh_headline?: string
  source?: string
  cluster_sources?: string[]
  summary?: string
  key_takeaway?: string
  primary_source_url?: string
  url?: string
  primary_source_type?: string
  heat_score?: number
  fetched_at?: number
  published_at?: number
  editorial_flag?: string
  evidence_status?: string
  quotes?: ApiNewsQuote[]
  assets?: ApiNewsAsset[]
}

interface ApiNewsResponse {
  ok?: boolean
  total?: number
  clusters_total?: number
  quotes_total?: number
  assets_total?: number
  items?: ApiNewsItem[]
}

type FeedTab = 'round' | 'evidence' | 'all'

function evidenceAssetUrl(relPath: string): string {
  const clean = relPath.replace(/^\/+/, '')
  return `/api/evidence/file/${clean.split('/').map(encodeURIComponent).join('/')}`
}

function originLabel(originType?: string): string {
  switch (originType) {
    case 'github_repo':
      return 'GitHub 一手'
    case 'arxiv_paper':
    case 'hf_paper':
      return '论文一手'
    case 'official_blog':
      return '官方博客'
    case 'community_post':
      return '社区热议'
    default:
      return ''
  }
}

function pickStr(obj: Record<string, unknown>, keys: string[]): string {
  for (const k of keys) {
    const v = obj[k]
    if (typeof v === 'string' && v.trim()) return v.trim()
  }
  return ''
}

export default function RoundEvidenceFeed({
  cardId,
  hasDatastore,
  activeRound,
  collections,
  onOpenLightbox,
  onToast,
}: {
  cardId: string
  hasDatastore: boolean
  activeRound: MemoryRound | undefined
  collections: RoundCollection[]
  onOpenLightbox: (title: string, path: string) => void
  onToast: (msg: string, tone?: 'ok' | 'warn' | 'info') => void
}) {
  const [newsData, setNewsData] = useState<ApiNewsResponse | null>(null)
  const [loading, setLoading] = useState(false)
  const [feedTab, setFeedTab] = useState<FeedTab>('round')
  const [query, setQuery] = useState('')
  const [busyId, setBusyId] = useState<number | null>(null)

  const shouldQueryNewsApi = hasDatastore && isHttpWebBridge()

  const loadNews = useCallback(async () => {
    if (!shouldQueryNewsApi) return
    setLoading(true)
    try {
      const resp = await fetch('/api/news?limit=80&sort=latest')
      if (!resp.ok) {
        setNewsData(null)
        return
      }
      const data = (await resp.json()) as ApiNewsResponse
      if (data && data.ok !== false && Array.isArray(data.items)) {
        setNewsData(data)
      }
    } catch {
      setNewsData(null)
    } finally {
      setLoading(false)
    }
  }, [shouldQueryNewsApi])

  useEffect(() => {
    void loadNews()
  }, [loadNews, activeRound?.round_id, cardId])

  const roundEpoch = activeRound?.timestamp_epoch ?? activeRound?.epoch ?? 0
  const roundDurSecs = Math.max(30, Math.ceil((activeRound?.duration_ms ?? 60_000) / 1000))

  const allItems = useMemo(() => newsData?.items ?? [], [newsData])

  const roundMatchedItems = useMemo(() => {
    if (!roundEpoch || allItems.length === 0) return []
    const startTs = roundEpoch - roundDurSecs - 180
    const endTs = roundEpoch + 180
    return allItems.filter((it) => {
      const ts = it.fetched_at || it.published_at || 0
      return ts >= startTs && ts <= endTs
    })
  }, [allItems, roundEpoch, roundDurSecs])

  const evidenceItems = useMemo(
    () =>
      allItems.filter(
        (it) =>
          (Array.isArray(it.assets) && it.assets.length > 0) ||
          (Array.isArray(it.quotes) && it.quotes.length > 0),
      ),
    [allItems],
  )

  // 当切换轮次时，若本轮时间窗有匹配项优先停在「本轮新抓」，否则自动落到「证据齐备」避免空白
  useEffect(() => {
    if (roundMatchedItems.length > 0) {
      setFeedTab('round')
    } else if (evidenceItems.length > 0) {
      setFeedTab('evidence')
    } else {
      setFeedTab('all')
    }
  }, [activeRound?.round_id, roundMatchedItems.length, evidenceItems.length])

  const visibleItems = useMemo(() => {
    const base =
      feedTab === 'round'
        ? roundMatchedItems
        : feedTab === 'evidence'
          ? evidenceItems
          : allItems
    const kw = query.trim().toLowerCase()
    if (!kw) return base.slice(0, 30)
    return base
      .filter((it) => {
        const hay = `${it.zh_title || ''} ${it.zh_headline || ''} ${it.title || ''} ${it.headline || ''} ${it.source || ''} ${it.summary || ''} ${it.key_takeaway || ''}`.toLowerCase()
        return hay.includes(kw)
      })
      .slice(0, 30)
  }, [feedTab, roundMatchedItems, evidenceItems, allItems, query])

  const setItemFlag = async (item: ApiNewsItem, nextFlag: 'pinned' | 'ignored' | 'normal') => {
    if (!item.id || busyId !== null) return
    setBusyId(item.id)
    try {
      const resp = await fetch('/api/news/flag', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ id: item.id, flag: nextFlag }),
      })
      const data = (await resp.json().catch(() => ({}))) as Record<string, unknown>
      if (!resp.ok || data.ok === false) {
        throw new Error(String(data.error || '更新标记失败'))
      }
      setNewsData((prev) =>
        prev
          ? {
              ...prev,
              items: (prev.items ?? []).map((x) =>
                x.id === item.id ? { ...x, editorial_flag: nextFlag } : x,
              ),
            }
          : prev,
      )
      onToast(
        nextFlag === 'pinned' ? '已置顶该条情报' : nextFlag === 'ignored' ? '已跳过该条情报' : '已恢复默认状态',
        'ok',
      )
    } catch (err) {
      onToast(err instanceof Error ? err.message : '操作失败', 'warn')
    } finally {
      setBusyId(null)
    }
  }

  return (
    <div className="space-y-4">
      {/* A. 本轮直接返回的结构化成果列表（如 news-harvester 新版的 highlights 或任意卡带的列表产出） */}
      {collections.map((col, ci) => (
        <section
          key={`${col.label}-${ci}`}
          className="space-y-3 rounded-xl border border-line bg-surface p-5"
          style={{ boxShadow: 'var(--cf-shadow)' }}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-[13.5px] font-semibold text-ink">
              <Flame size={15} className="text-ink-2" />
              <span>{col.label}</span>
              <span className="rounded bg-slot px-1.5 py-0.5 font-mono text-[11px] font-normal text-ink-3 tabular-nums">
                {col.items.length} 条
              </span>
            </div>
            <span className="text-[11.5px] text-ink-3">本轮直出实抓内容 · 点图可放大</span>
          </div>

          <div className="space-y-3">
            {col.items.map((item, idx) => {
              const title = pickStr(item, ['zh_headline', 'headline', 'zh_title', 'title', 'name']) || `条目 #${idx + 1}`
              const rawTitle = pickStr(item, ['raw_headline'])
              const source = pickStr(item, ['source', 'primary_source_name', 'channel'])
              const origin = originLabel(pickStr(item, ['origin_type', 'primary_source_type']))
              const url = pickStr(item, ['url', 'primary_source_url', 'link'])
              const summary = pickStr(item, ['summary', 'key_takeaway', 'description', 'excerpt'])
              const score = typeof item.heat_score === 'number' ? item.heat_score : null
              const isHarvested = Boolean(item.is_harvested_this_round)
              const isNew = Boolean(item.is_new_this_round)
              const quotes = Array.isArray(item.quotes)
                ? (item.quotes as Record<string, unknown>[])
                : []
              const shots = Array.isArray(item.screenshots)
                ? (item.screenshots as unknown[]).filter((s): s is string => typeof s === 'string' && s.trim().length > 0)
                : []

              return (
                <div
                  key={idx}
                  className="rounded-xl border border-line-soft bg-slot/40 p-4 transition-colors hover:border-line"
                >
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        {isHarvested && (
                          <span className="rounded bg-cta px-1.5 py-0.5 text-[10.5px] font-medium text-cta-fg">
                            本轮深扒
                          </span>
                        )}
                        {!isHarvested && isNew && (
                          <span className="rounded border border-line bg-surface px-1.5 py-0.5 text-[10.5px] font-medium text-ink">
                            本轮新抓
                          </span>
                        )}
                        {source && (
                          <span className="rounded border border-line-soft bg-surface px-1.5 py-0.5 text-[10.5px] text-ink-2">
                            {source}
                          </span>
                        )}
                        {origin && (
                          <span className="rounded bg-recess px-1.5 py-0.5 text-[10.5px] text-ink-3">
                            {origin}
                          </span>
                        )}
                        {score !== null && score > 0 && (
                          <span className="font-mono text-[11px] text-ink-3 tabular-nums">
                            热度 {score.toFixed(1)}
                          </span>
                        )}
                      </div>

                      <div className="mt-1.5 text-[14px] leading-snug font-semibold text-ink">
                        {title}
                      </div>
                      {rawTitle && rawTitle !== title && (
                        <div className="mt-0.5 text-[11.5px] text-ink-3">{rawTitle}</div>
                      )}
                    </div>

                    {url && /^https?:\/\//i.test(url) && (
                      <a
                        href={url}
                        target="_blank"
                        rel="noreferrer"
                        className="inline-flex h-7 shrink-0 items-center gap-1 rounded-md border border-line bg-surface px-2.5 text-[11.5px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                      >
                        原文 <ExternalLink size={11} />
                      </a>
                    )}
                  </div>

                  {summary && (
                    <p className="mt-2 text-[12.5px] leading-[1.6] text-ink-2">{summary}</p>
                  )}

                  {quotes.length > 0 && (
                    <div className="mt-2.5 space-y-1.5">
                      {quotes.slice(0, 2).map((q, qi) => {
                        const qText = pickStr(q, ['text', 'zh', 'quote_text'])
                        const sp = pickStr(q, ['speaker'])
                        const ch = pickStr(q, ['channel', 'role_or_channel'])
                        if (!qText) return null
                        return (
                          <div
                            key={qi}
                            className="rounded-lg border-l-2 border-strong/40 bg-surface px-3 py-2 text-[12px] leading-relaxed text-ink-2"
                          >
                            <div className="flex items-start gap-1.5">
                              <MessageSquareQuote size={12.5} className="mt-0.5 shrink-0 text-ink-3" />
                              <div className="min-w-0 flex-1">
                                <span>“{qText}”</span>
                                {(sp || ch) && (
                                  <span className="ml-1.5 text-[11px] text-ink-3">
                                    — {sp}
                                    {ch ? ` · ${ch}` : ''}
                                  </span>
                                )}
                              </div>
                            </div>
                          </div>
                        )
                      })}
                    </div>
                  )}

                  {shots.length > 0 && (
                    <div className="mt-3 flex flex-wrap gap-2">
                      {shots.slice(0, 4).map((p, si) => (
                        <button
                          key={si}
                          type="button"
                          onClick={() => onOpenLightbox(`${title}（图 ${si + 1}）`, p)}
                          className="group relative h-[92px] w-[164px] overflow-hidden rounded-lg border border-line bg-recess transition-colors hover:border-strong"
                        >
                          <img
                            src={toMediaUrl(p)}
                            alt={title}
                            className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                            loading="lazy"
                          />
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              )
            })}
          </div>
        </section>
      ))}

      {/* B. 数据仓实抓情报与证据实拍（直接连 /api/news + /api/evidence/file，历史轮次也能立刻看到实抓内容与截图） */}
      {shouldQueryNewsApi && (loading || (newsData && allItems.length > 0)) && (
        <section
          className="space-y-3.5 rounded-xl border border-line bg-surface p-5"
          style={{ boxShadow: 'var(--cf-shadow)' }}
        >
          <div className="flex flex-wrap items-center justify-between gap-2.5">
            <div className="flex items-center gap-2">
              <Database size={15} className="text-ink-2" />
              <span className="text-[13.5px] font-semibold text-ink">
                {collections.length > 0 ? '证据仓累计情报与实拍图库' : '本轮实抓情报与证据实拍'}
              </span>
              {newsData && (
                <span className="text-[11.5px] text-ink-3 tabular-nums">
                  累计 {newsData.total ?? allItems.length} 条 · 原话 {newsData.quotes_total ?? 0} · 图/截图{' '}
                  {newsData.assets_total ?? 0}
                </span>
              )}
            </div>

            <button
              type="button"
              disabled={loading}
              onClick={() => void loadNews()}
              className="inline-flex h-7 items-center gap-1 rounded-md border border-line bg-slot px-2.5 text-[11.5px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink disabled:opacity-50"
            >
              <RefreshCw size={11.5} className={loading ? 'animate-spin' : undefined} />
              刷新
            </button>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap gap-1 rounded-lg bg-recess p-0.5">
              {([
                ['round', `本轮新抓 ${roundMatchedItems.length}`],
                ['evidence', `含实拍/原话 ${evidenceItems.length}`],
                ['all', `全库最新 ${allItems.length}`],
              ] as [FeedTab, string][]).map(([k, lbl]) => (
                <button
                  key={k}
                  type="button"
                  onClick={() => setFeedTab(k)}
                  className={cx(
                    'h-6 rounded-md px-2.5 text-[11.5px] font-medium transition-colors',
                    feedTab === k ? 'bg-surface text-ink shadow-xs' : 'text-ink-3 hover:text-ink',
                  )}
                >
                  {lbl}
                </button>
              ))}
            </div>

            <div className="flex w-52 items-center gap-1.5 rounded-lg border border-line bg-slot px-2.5 py-1">
              <Search size={12.5} className="shrink-0 text-ink-3" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="筛选标题、来源或关键词…"
                className="w-full bg-transparent text-[12px] text-ink placeholder:text-ink-3 focus:outline-none"
              />
            </div>
          </div>

          {loading && allItems.length === 0 ? (
            <div className="flex items-center justify-center gap-2 py-10 text-[12.5px] text-ink-3">
              <LoaderCircle size={15} className="animate-spin" />
              正在加载实抓情报与证据截图…
            </div>
          ) : visibleItems.length === 0 ? (
            <div className="rounded-lg border border-line-soft bg-slot/50 px-4 py-8 text-center text-[12.5px] text-ink-3">
              {feedTab === 'round'
                ? '这一轮在时间窗内没有新入库条目（可能只对已有热点补抓了证据包），可切到「含实拍/原话」或「全库最新」查看。'
                : '当前筛选下暂无匹配条目。'}
            </div>
          ) : (
            <div className="space-y-3">
              {visibleItems.map((it) => {
                const title = it.zh_headline || it.zh_title || it.headline || it.title || `#${it.id}`
                const rawSub = it.headline || it.title || ''
                const url = it.primary_source_url || it.url || ''
                const srcLabel =
                  (Array.isArray(it.cluster_sources) && it.cluster_sources.length > 0
                    ? it.cluster_sources.join(' / ')
                    : it.source) || ''
                const orig = originLabel(it.primary_source_type)
                const summary = it.key_takeaway || it.summary || ''
                const quotes = Array.isArray(it.quotes) ? it.quotes : []
                const assets = Array.isArray(it.assets)
                  ? it.assets.filter((a) => Boolean(a.local_rel_path))
                  : []
                const flag = it.editorial_flag || 'normal'
                const isPinned = flag === 'pinned'
                const isIgnored = flag === 'ignored'
                const isBusy = busyId === it.id

                return (
                  <div
                    key={it.id}
                    className={cx(
                      'rounded-xl border p-4 transition-colors',
                      isPinned
                        ? 'border-strong bg-surface'
                        : isIgnored
                          ? 'border-line-soft bg-slot/40 opacity-55'
                          : 'border-line-soft bg-slot/35 hover:border-line',
                    )}
                  >
                    <div className="flex flex-col gap-3 sm:flex-row sm:items-start">
                      {/* 左侧内容 */}
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-1.5 text-[10.5px]">
                          {isPinned && (
                            <span className="inline-flex items-center gap-0.5 rounded bg-cta px-1.5 py-0.5 font-medium text-cta-fg">
                              <Pin size={9.5} />
                              置顶
                            </span>
                          )}
                          {srcLabel && (
                            <span className="rounded border border-line-soft bg-surface px-1.5 py-0.5 text-ink-2">
                              {srcLabel}
                            </span>
                          )}
                          {orig && (
                            <span className="rounded bg-recess px-1.5 py-0.5 text-ink-3">{orig}</span>
                          )}
                          {typeof it.heat_score === 'number' && it.heat_score > 0 && (
                            <span className="font-mono text-ink-3 tabular-nums">
                              热度 {it.heat_score.toFixed(1)}
                            </span>
                          )}
                          {it.fetched_at ? (
                            <span className="font-mono text-ink-3 tabular-nums">
                              · {formatEpochShort(it.fetched_at)}
                            </span>
                          ) : null}
                        </div>

                        <div className="mt-1.5 text-[14px] leading-snug font-semibold text-ink">
                          {title}
                        </div>
                        {rawSub && rawSub !== title && (
                          <div className="mt-0.5 text-[11.5px] text-ink-3">{rawSub}</div>
                        )}
                        {summary && (
                          <p className="mt-1.5 line-clamp-2 text-[12.5px] leading-[1.6] text-ink-2">
                            {summary}
                          </p>
                        )}

                        {quotes.length > 0 && (
                          <div className="mt-2 space-y-1.5">
                            {quotes.slice(0, 2).map((q, qi) => {
                              const qt = q.zh_translation || q.quote_text || ''
                              if (!qt) return null
                              return (
                                <div
                                  key={q.id ?? qi}
                                  className="rounded-lg border-l-2 border-strong/35 bg-surface px-3 py-1.5 text-[12px] leading-relaxed text-ink-2"
                                >
                                  “{qt}”
                                  {q.speaker && (
                                    <span className="ml-1.5 text-[11px] text-ink-3">
                                      — {q.speaker}
                                      {q.role_or_channel ? `（${q.role_or_channel}）` : ''}
                                    </span>
                                  )}
                                </div>
                              )
                            })}
                          </div>
                        )}

                        <div className="mt-2.5 flex flex-wrap items-center gap-2">
                          {url && /^https?:\/\//i.test(url) && (
                            <a
                              href={url}
                              target="_blank"
                              rel="noreferrer"
                              className="inline-flex h-6 items-center gap-1 rounded border border-line bg-surface px-2 text-[11px] text-ink-2 transition-colors hover:border-line-hover hover:text-ink"
                            >
                              打开一手出处 <ExternalLink size={10} />
                            </a>
                          )}
                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={() => void setItemFlag(it, isPinned ? 'normal' : 'pinned')}
                            className={cx(
                              'inline-flex h-6 items-center gap-1 rounded border px-2 text-[11px] transition-colors disabled:opacity-45',
                              isPinned
                                ? 'border-cta bg-cta text-cta-fg'
                                : 'border-line bg-surface text-ink-2 hover:border-line-hover hover:text-ink',
                            )}
                          >
                            <Pin size={10} />
                            {isPinned ? '取消置顶' : '置顶'}
                          </button>
                          <button
                            type="button"
                            disabled={isBusy}
                            onClick={() => void setItemFlag(it, isIgnored ? 'normal' : 'ignored')}
                            className="inline-flex h-6 items-center gap-1 rounded border border-line bg-surface px-2 text-[11px] text-ink-3 transition-colors hover:border-line-hover hover:text-ink disabled:opacity-45"
                          >
                            <Ban size={10} />
                            {isIgnored ? '恢复' : '跳过'}
                          </button>
                          {assets.length > 1 && (
                            <span className="inline-flex items-center gap-1 text-[11px] text-ink-3">
                              <Camera size={11} />
                              共 {assets.length} 张实拍/原图
                            </span>
                          )}
                        </div>
                      </div>

                      {/* 右侧实拍截图缩略图（点图灯箱放大） */}
                      {assets.length > 0 && (
                        <div className="flex shrink-0 gap-2 sm:flex-col">
                          {assets.slice(0, 2).map((a, ai) => {
                            const imgUrl = evidenceAssetUrl(a.local_rel_path!)
                            const cap = a.caption || title
                            return (
                              <button
                                key={a.id ?? ai}
                                type="button"
                                onClick={() => onOpenLightbox(cap, imgUrl)}
                                title={cap}
                                className="group relative h-[90px] w-[156px] overflow-hidden rounded-lg border border-line bg-recess transition-colors hover:border-strong"
                              >
                                <img
                                  src={imgUrl}
                                  alt={cap}
                                  className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
                                  loading="lazy"
                                />
                                {a.asset_type === 'screenshot' && (
                                  <span className="absolute right-1.5 bottom-1.5 rounded bg-black/70 px-1.5 py-0.5 text-[10px] text-white">
                                    网页实拍
                                  </span>
                                )}
                              </button>
                            )
                          })}
                        </div>
                      )}
                    </div>
                  </div>
                )
              })}
            </div>
          )}
        </section>
      )}
    </div>
  )
}
