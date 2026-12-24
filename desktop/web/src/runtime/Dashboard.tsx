import {
  ArrowRight,
  Database,
  Film,
  Layers,
  LoaderCircle,
  Pause,
  Play,
  Plus,
} from 'lucide-react'
import { toMediaUrl } from '../bridge/mediaUrl'
import { PrimaryButton, cx } from '../design/Primitives'
import {
  formatCountdownShort,
  formatEpochShort,
  formatTokens,
  formatTriggerLabel,
  formatUsd,
  humanizeNotice,
  parseOutputsList,
  parseUsageRollup,
  splitPipelineDirection,
  statusInfo,
  stripDbSuffix,
  type CatalogCard,
  type DashFilter,
  type InstanceView,
  type RuntimePageTab,
  type SupplyChainSnapshot,
  type UsageRollup,
} from './types'
import type { VaultTarget } from './VaultCurateModal'

export default function Dashboard({
  pageTab,
  instances,
  cards,
  filter,
  onFilter,
  usage,
  supplyChain,
  runningIds,
  onOpenInstance,
  onToggleInstance,
  onWakeInstance,
  onCreateWithCard,
  onOpenOps,
  onOpenVault,
}: {
  pageTab: RuntimePageTab
  instances: InstanceView[]
  cards: CatalogCard[]
  filter: DashFilter
  onFilter: (f: DashFilter) => void
  usage: UsageRollup | null
  supplyChain: SupplyChainSnapshot | null
  runningIds: Set<string>
  onOpenInstance: (id: string) => void
  onToggleInstance: (inst: InstanceView) => void
  onWakeInstance: (inst: InstanceView) => void
  onCreateWithCard: (cardId?: string) => void
  onOpenOps: () => void
  onOpenVault: (target: VaultTarget) => void
}) {
  const cardById = new Map(cards.map((c) => [c.id, c]))
  const sharedStores = supplyChain?.shared_stores ?? []
  const byCard = supplyChain?.by_card ?? {}
  const multiCardStores = sharedStores.filter((s) => s.card_ids.length >= 2)
  const soloStores = sharedStores.filter((s) => s.card_ids.length === 1)

  const shortCardName = (cid: string) => {
    const full = cardById.get(cid)?.title || cid
    const head = full.split('·')[0].trim()
    return head.replace(/一手溯源与实拍证据/g, '').replace(/\s{2,}/g, ' ').trim() || head
  }

  const jumpToCard = (cid: string) => {
    const inst = instances.find((x) => x.card_id === cid)
    if (inst) onOpenInstance(inst.id)
    else onCreateWithCard(cid)
  }

  /* ==================== 分页 2：料仓（专注看流水线与挑料） ==================== */
  if (pageTab === 'vaults') {
    return (
      <div className="min-h-0 flex-1 overflow-auto bg-canvas">
        <div className="mx-auto max-w-[1100px] space-y-6 px-6 py-7">
          <div>
            <h1 className="text-[16px] font-semibold text-ink">内容生产线与料仓</h1>
            <p className="mt-1 text-[12.5px] text-ink-3">点击任意料仓即可置顶好选题，或跳过不想拍的条目</p>
          </div>

          {multiCardStores.length > 0 && (
            <div className="space-y-3">
              {multiCardStores.map((store) => {
                const firstCid = store.card_ids[0]
                const storeInfo = firstCid ? byCard[firstCid] : undefined
                const { upstream, downstream } = splitPipelineDirection(store.card_ids)
                const cleanTitle = stripDbSuffix(store.vault_title, store.db_name)
                const openStore = () => {
                  if (!firstCid || !storeInfo) return
                  onOpenVault({
                    cardId: firstCid,
                    vaultId: storeInfo.vault_id,
                    title: cleanTitle,
                    dbName: store.db_name,
                  })
                }
                return (
                  <div
                    key={store.db_name}
                    className="flex flex-wrap items-center gap-3 rounded-xl border border-line bg-surface px-5 py-4"
                    style={{ boxShadow: 'var(--cf-shadow)' }}
                  >
                    {upstream.map((ucid) => (
                      <button
                        key={ucid}
                        type="button"
                        onClick={() => jumpToCard(ucid)}
                        className="inline-flex h-9 items-center rounded-lg border border-line bg-slot px-3.5 text-[13px] font-medium text-ink transition-colors hover:border-line-hover hover:bg-surface"
                      >
                        {shortCardName(ucid)}
                      </button>
                    ))}
                    <ArrowRight size={15} className="shrink-0 text-edge" />
                    <button
                      type="button"
                      onClick={openStore}
                      className="flex min-h-9 flex-1 basis-[280px] flex-wrap items-center justify-between gap-2 rounded-lg border border-line-hover bg-slot px-4 py-2 text-left transition-colors hover:border-strong hover:bg-surface"
                    >
                      <span className="flex items-center gap-2 text-[13px] font-semibold text-ink">
                        <Database size={15} className="text-ink-2" />
                        {cleanTitle}
                      </span>
                      <span className="flex items-center gap-2.5 text-[12px] text-ink-2 tabular-nums">
                        <span>待拍 {store.unbroadcast_count}</span>
                        {store.pinned_count > 0 && <span>置顶 {store.pinned_count}</span>}
                        {store.episodes_ready > 0 && (
                          <span className="rounded bg-cta px-2 py-0.5 text-[11px] font-medium text-cta-fg">
                            够拍 {store.episodes_ready} 期
                          </span>
                        )}
                      </span>
                    </button>
                    <ArrowRight size={15} className="shrink-0 text-edge" />
                    {downstream.map((dcid) => (
                      <button
                        key={dcid}
                        type="button"
                        onClick={() => jumpToCard(dcid)}
                        className="inline-flex h-9 items-center rounded-lg border border-line bg-slot px-3.5 text-[13px] font-medium text-ink transition-colors hover:border-line-hover hover:bg-surface"
                      >
                        {shortCardName(dcid)}
                      </button>
                    ))}
                  </div>
                )
              })}
            </div>
          )}

          {soloStores.length > 0 && (
            <div className="space-y-3">
              <h2 className="text-[13px] font-medium text-ink-3">各卡带独立料仓</h2>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                {soloStores.map((store) => {
                  const cid = store.card_ids[0]
                  const info = cid ? byCard[cid] : undefined
                  const cleanTitle = stripDbSuffix(store.vault_title, store.db_name)
                  const hasQueue = store.unbroadcast_count > 0 || store.aired_count > 0 || store.pinned_count > 0
                  return (
                    <button
                      key={store.db_name}
                      type="button"
                      onClick={() => {
                        if (!cid || !info) return
                        onOpenVault({
                          cardId: cid,
                          vaultId: info.vault_id,
                          title: cleanTitle,
                          dbName: store.db_name,
                        })
                      }}
                      className="flex items-center justify-between gap-3 rounded-xl border border-line bg-surface px-4 py-3.5 text-left transition-colors hover:border-line-hover"
                      style={{ boxShadow: 'var(--cf-shadow)' }}
                    >
                      <div className="flex min-w-0 items-center gap-3">
                        <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-slot text-ink-2">
                          <Database size={15} />
                        </span>
                        <div className="min-w-0">
                          <div className="truncate text-[13.5px] font-medium text-ink">{cleanTitle}</div>
                          <div className="mt-0.5 truncate text-[12px] text-ink-3">{shortCardName(cid)}</div>
                        </div>
                      </div>
                      <span className="shrink-0 font-mono text-[12px] text-ink-2 tabular-nums">
                        {hasQueue ? `待拍 ${store.unbroadcast_count}` : `${store.main_rows} 条`}
                      </span>
                    </button>
                  )
                })}
              </div>
            </div>
          )}

          {multiCardStores.length === 0 && soloStores.length === 0 && (
            <div
              className="rounded-2xl border border-line bg-surface px-6 py-16 text-center text-[13px] text-ink-3"
              style={{ boxShadow: 'var(--cf-shadow)' }}
            >
              当前工作区还没有挂载的数据料仓。
            </div>
          )}
        </div>
      </div>
    )
  }

  /* ==================== 分页 3：模板（专注新建任务） ==================== */
  if (pageTab === 'templates') {
    return (
      <div className="min-h-0 flex-1 overflow-auto bg-canvas">
        <div className="mx-auto max-w-[1100px] space-y-6 px-6 py-7">
          <div>
            <h1 className="text-[16px] font-semibold text-ink">卡带模板（{cards.length}）</h1>
            <p className="mt-1 text-[12.5px] text-ink-3">挑一个模板创建定时或手动任务</p>
          </div>
          {cards.length === 0 ? (
            <div
              className="rounded-2xl border border-line bg-surface px-6 py-16 text-center text-[13px] text-ink-3"
              style={{ boxShadow: 'var(--cf-shadow)' }}
            >
              当前工作区还没有卡带模板。请先在作者设计台导出并部署卡带，或通过 --config 切换到已有工作区。
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {cards.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  onClick={() => onCreateWithCard(c.id)}
                  className="group flex flex-col justify-between gap-4 rounded-xl border border-line bg-surface p-4 text-left transition-colors hover:border-line-hover"
                  style={{ boxShadow: 'var(--cf-shadow)' }}
                >
                  <div>
                    <div className="text-[14px] font-semibold leading-snug text-ink">{c.title}</div>
                    {(c.summary || c.description) && (
                      <p className="mt-1 line-clamp-2 text-[12px] leading-relaxed text-ink-2">
                        {c.summary || c.description}
                      </p>
                    )}
                    <div className="mt-1.5 text-[12px] text-ink-3">
                      {c.inputs.length} 项选项 · {c.outputs.length} 项产出
                    </div>
                  </div>
                  <span className="inline-flex h-7 w-fit items-center gap-1 rounded-md border border-line bg-slot px-2.5 text-[12px] font-medium text-ink-2 transition-colors group-hover:border-line-hover group-hover:text-ink">
                    <Plus size={12} />
                    创建任务
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    )
  }

  /* ==================== 分页 1（默认首屏）：极致克制的「任务」视图 ==================== */
  const usageView = parseUsageRollup(usage)
  const totalCount = instances.length
  const activeInstances = instances.filter((i) => i.status === 'active')
  const activeCount = activeInstances.length
  const attentionCount = instances.filter((i) => statusInfo(i).key === 'attention').length
  const nextDueEpoch = activeInstances
    .map((i) => i.trigger?.next_due_epoch ?? 0)
    .filter((t) => t > 0)
    .sort((a, b) => a - b)[0]

  const filtered = instances.filter((i) => {
    if (filter === 'all') return true
    return statusInfo(i).key === filter
  })

  return (
    <div className="min-h-0 flex-1 overflow-auto bg-canvas">
      <div className="mx-auto max-w-[1160px] space-y-5 px-6 py-6">
        {/* 唯一的一行轻状态栏：直接写在底板上，零多余卡片框 */}
        <div className="flex flex-wrap items-center justify-between gap-3 px-0.5">
          <div className="flex flex-wrap items-center gap-3 text-[12.5px] text-ink-3">
            <span className="font-medium text-ink-2 tabular-nums">{totalCount} 个任务</span>
            <span className="opacity-35">·</span>
            <span className="tabular-nums">
              {activeCount > 0
                ? `${activeCount} 个值守中${nextDueEpoch ? `（下次 ${formatEpochShort(nextDueEpoch).slice(6)}，${formatCountdownShort(nextDueEpoch)}）` : ''}`
                : '当前均已暂停'}
            </span>
            {attentionCount > 0 && (
              <>
                <span className="opacity-35">·</span>
                <button
                  type="button"
                  onClick={() => onFilter(filter === 'attention' ? 'all' : 'attention')}
                  className="font-medium text-acc-amber underline-offset-4 hover:underline"
                >
                  {attentionCount} 个需关注
                </button>
              </>
            )}
            <span className="opacity-35">·</span>
            <button
              type="button"
              onClick={onOpenOps}
              className={cx(
                'tabular-nums transition-colors hover:text-ink',
                usageView.fleetAlertLevel === 'critical'
                  ? 'font-medium text-acc-red'
                  : usageView.fleetAlertLevel === 'warn'
                    ? 'font-medium text-acc-amber'
                    : '',
              )}
              title="查看用量与预算"
            >
              今日 {formatTokens(usageView.todayTokens)}
              {usageView.todayCostUsd > 0 ? ` · ${formatUsd(usageView.todayCostUsd)}` : ''}
              {usageView.fleetAlertLevel !== 'ok' && usageView.fleetPctUsed > 0
                ? ` (${Math.round(usageView.fleetPctUsed)}%)`
                : ''}
            </button>
          </div>

          {totalCount > 0 && (
            <div className="flex items-center gap-1 text-[12px]">
              {([
                ['all', '全部'],
                ['attention', '需关注'],
                ['active', '值守中'],
                ['paused', '已暂停'],
              ] as [DashFilter, string][]).map(([k, lbl]) => (
                <button
                  key={k}
                  type="button"
                  onClick={() => onFilter(k)}
                  className={cx(
                    'rounded-md px-2.5 py-1 transition-colors',
                    filter === k
                      ? 'bg-surface font-medium text-ink shadow-[0_1px_2px_rgba(20,20,18,0.06)] ring-1 ring-line'
                      : 'text-ink-3 hover:text-ink',
                  )}
                >
                  {lbl}
                </button>
              ))}
            </div>
          )}
        </div>

        {/* 极简核心任务卡片墙（每张卡只保留 4 个关键信息：封面/摘要 · 标题与状态 · 频率 · 启用/跑一轮） */}
        {filtered.length === 0 ? (
          <div
            className="flex flex-col items-center justify-center rounded-2xl border border-line bg-surface px-6 py-20 text-center"
            style={{ boxShadow: 'var(--cf-shadow)' }}
          >
            <Layers size={22} className="text-ink-3" />
            <div className="mt-3 text-[15px] font-semibold text-ink">
              {totalCount === 0 ? '还没有运行中的任务' : '当前筛选下没有任务'}
            </div>
            {totalCount === 0 && (
              <PrimaryButton variant="run" onClick={() => onCreateWithCard()} className="mt-4 px-4">
                <Plus size={14} />
                创建第一个任务
              </PrimaryButton>
            )}
          </div>
        ) : (
          <div
            className={cx(
              'grid grid-cols-1 gap-5',
              filtered.length === 1
                ? 'max-w-[580px]'
                : filtered.length === 2 || filtered.length === 4
                  ? 'md:grid-cols-2'
                  : 'md:grid-cols-2 xl:grid-cols-3',
            )}
          >
            {filtered.map((inst) => {
              const st = statusInfo(inst)
              const isRunning = runningIds.has(inst.id)
              const roundSource =
                inst.last_outputs && inst.last_outputs.length > 0
                  ? inst.last_outputs
                  : inst.last_succeeded_round?.outputs_summary
              const parsed = parseOutputsList(
                roundSource,
                humanizeNotice(
                  inst.notice || (inst.total_rounds ? '点开查看详情' : '尚未运行'),
                ),
              )
              const hasVideo = parsed.videos.length > 0
              const isActiveStatus = inst.status === 'active'
              const isAttention = st.key === 'attention'
              const previewText =
                inst.has_active_briefing && inst.briefing_summary
                  ? humanizeNotice(inst.briefing_summary)
                  : parsed.headline

              return (
                <div
                  key={inst.id}
                  role="button"
                  tabIndex={0}
                  onClick={() => onOpenInstance(inst.id)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault()
                      onOpenInstance(inst.id)
                    }
                  }}
                  className={cx(
                    'group flex flex-col overflow-hidden rounded-2xl border bg-surface text-left transition-[border-color,box-shadow,transform] duration-150 hover:-translate-y-[1px]',
                    isAttention ? 'border-acc-amber/40 hover:border-acc-amber/60' : 'border-line hover:border-line-hover',
                  )}
                  style={{ boxShadow: 'var(--cf-shadow)' }}
                >
                  {/* 视觉主区：等高纯净预览（有图展图，无图留白居中金句） */}
                  {parsed.coverImage ? (
                    <div className="relative h-[196px] w-full overflow-hidden border-b border-line-soft bg-recess">
                      <img
                        src={toMediaUrl(parsed.coverImage)}
                        alt={parsed.headline}
                        className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.02]"
                        loading="lazy"
                      />
                      {hasVideo && (
                        <span className="absolute right-3 bottom-3 inline-flex items-center gap-1 rounded-md bg-black/70 px-2 py-0.5 text-[11px] font-medium text-white">
                          <Film size={10.5} />
                          成片
                        </span>
                      )}
                    </div>
                  ) : (
                    <div className="flex h-[196px] flex-col justify-between border-b border-line-soft bg-slot/70 px-6 py-5">
                      <div className="line-clamp-4 text-[14.5px] leading-[1.65] font-medium text-ink">
                        {previewText}
                      </div>
                      {byCard[inst.card_id] && (
                        <div className="flex flex-wrap items-center gap-2 text-[11.5px] text-ink-3 tabular-nums">
                          <span className="inline-flex items-center gap-1 rounded border border-line bg-surface px-2 py-0.5 text-ink-2">
                            <Database size={11} />
                            累计 {byCard[inst.card_id].main_rows} 条
                          </span>
                          {byCard[inst.card_id].fresh_24h_unbroadcast > 0 && (
                            <span>24h 新鲜 {byCard[inst.card_id].fresh_24h_unbroadcast} 条</span>
                          )}
                          {byCard[inst.card_id].pinned_count > 0 && (
                            <span>置顶 {byCard[inst.card_id].pinned_count}</span>
                          )}
                        </div>
                      )}
                    </div>
                  )}

                  {/* 精简信息区：标题 + 状态点 + 1 行摘要 */}
                  <div className="px-5 pt-4 pb-3">
                    <div className="flex items-center justify-between gap-3">
                      <h3 className="min-w-0 flex-1 truncate text-[15px] font-semibold tracking-[-0.01em] text-ink">
                        {inst.name}
                      </h3>
                      <span
                        className={cx(
                          'inline-flex shrink-0 items-center gap-1.5 text-[12px] font-medium',
                          isRunning ? 'text-acc-green' : isAttention ? 'text-acc-amber' : isActiveStatus ? 'text-ink-2' : 'text-ink-3',
                        )}
                      >
                        {isRunning ? (
                          <LoaderCircle size={11} className="animate-spin" />
                        ) : (
                          <span className={cx('h-1.5 w-1.5 rounded-full', st.dotCls)} />
                        )}
                        {isRunning ? '运行中' : st.label}
                      </span>
                    </div>
                    {parsed.coverImage && (
                      <p className="mt-1 line-clamp-1 text-[12.5px] text-ink-2">{previewText}</p>
                    )}
                  </div>

                  {/* 安静底栏：只留频率 + 两个干净动作 */}
                  <div className="mt-auto flex items-center justify-between gap-2 px-5 pb-4 pt-1">
                    <span className="text-[12px] text-ink-3 tabular-nums">
                      {formatTriggerLabel(inst.trigger)} · {inst.total_rounds ?? 0} 轮
                    </span>
                    <div className="flex items-center gap-1.5" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        onClick={() => onToggleInstance(inst)}
                        className="inline-flex h-7 items-center gap-1 rounded-md px-2.5 text-[12px] text-ink-3 transition-colors hover:bg-slot hover:text-ink"
                      >
                        {isActiveStatus ? <Pause size={11.5} /> : <Play size={11.5} />}
                        {isActiveStatus ? '暂停' : '启用'}
                      </button>
                      <button
                        type="button"
                        disabled={isRunning}
                        onClick={() => onWakeInstance(inst)}
                        className="inline-flex h-7 items-center gap-1 rounded-md border border-line bg-surface px-2.5 text-[12px] font-medium text-ink transition-colors hover:border-line-hover hover:bg-slot disabled:opacity-45"
                      >
                        {isRunning ? <LoaderCircle size={11.5} className="animate-spin" /> : <Play size={10.5} fill="currentColor" />}
                        跑一轮
                      </button>
                    </div>
                  </div>
                </div>
              )
            })}
          </div>
        )}
      </div>
    </div>
  )
}
