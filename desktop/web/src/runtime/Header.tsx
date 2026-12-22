import {
  Activity,
  ArrowLeft,
  Bot,
  KeyRound,
  Layers,
  LoaderCircle,
  Moon,
  Play,
  Plus,
  Sun,
} from 'lucide-react'
import { GhostButton, IconButton, PrimaryButton, cx } from '../design/Primitives'
import type { InstanceView, RoomTab, RuntimePageTab } from './types'

export default function Header({
  activeInstance,
  cardTitle,
  pageTab,
  onPageTab,
  roomTab,
  onRoomTab,
  attentionCount,
  runningNow,
  stewardOpen,
  onToggleSteward,
  theme,
  onToggleTheme,
  onBack,
  onOpenCreate,
  onOpenEnv,
  onOpenOps,
  onWakeCurrent,
}: {
  activeInstance: InstanceView | null
  cardTitle?: string
  pageTab: RuntimePageTab
  onPageTab: (t: RuntimePageTab) => void
  roomTab: RoomTab
  onRoomTab: (t: RoomTab) => void
  attentionCount: number
  runningNow: boolean
  stewardOpen: boolean
  onToggleSteward: () => void
  theme: 'dark' | 'light'
  onToggleTheme: () => void
  onBack: () => void
  onOpenCreate: () => void
  onOpenEnv: () => void
  onOpenOps: () => void
  onWakeCurrent: () => void
}) {
  return (
    <header className="relative z-30 flex h-[52px] shrink-0 items-center border-b border-line bg-chrome px-5">
      {/* 左区：极简标题 / 返回按钮 */}
      <div className="flex min-w-0 flex-1 basis-0 items-center gap-2.5">
        {activeInstance ? (
          <>
            <button
              type="button"
              onClick={onBack}
              className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-line bg-surface px-2.5 text-[12.5px] font-medium text-ink-2 transition-colors hover:border-line-hover hover:bg-slot hover:text-ink"
            >
              <ArrowLeft size={14} />
              返回
            </button>
            <div className="min-w-0">
              <div className="truncate text-[14px] font-semibold tracking-[-0.01em] text-ink">
                {activeInstance.name}
              </div>
              {cardTitle && cardTitle !== activeInstance.name && (
                <div className="truncate text-[11.5px] leading-tight text-ink-3">{cardTitle}</div>
              )}
            </div>
          </>
        ) : (
          <div className="flex items-center gap-2.5">
            <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border border-line bg-surface text-ink">
              <Layers size={14} />
            </span>
            <span className="text-[14px] font-semibold tracking-[-0.01em] text-ink">运行台</span>
          </div>
        )}
      </div>

      {/* 中区：一屏只干一件事（任务 / 料仓 / 模板） */}
      <div className="flex h-8 shrink-0 items-center gap-0.5 rounded-lg border border-line bg-slot/70 p-0.5">
        {activeInstance
          ? ([
              ['outputs', '成品'],
              ['settings', '设置'],
              ['logs', '记录'],
            ] as [RoomTab, string][]).map(([key, label]) => (
              <button
                key={key}
                type="button"
                onClick={() => onRoomTab(key)}
                className={cx(
                  'h-7 rounded-md px-3.5 text-[12.5px] font-medium transition-colors',
                  roomTab === key
                    ? 'bg-surface text-ink shadow-[0_1px_2px_rgba(20,20,18,0.08)]'
                    : 'text-ink-3 hover:text-ink',
                )}
              >
                {label}
              </button>
            ))
          : ([
              ['tasks', '任务'],
              ['vaults', '料仓'],
              ['templates', '模板'],
            ] as [RuntimePageTab, string][]).map(([key, label]) => (
              <button
                key={key}
                type="button"
                onClick={() => onPageTab(key)}
                className={cx(
                  'inline-flex h-7 items-center gap-1.5 rounded-md px-3.5 text-[12.5px] font-medium transition-colors',
                  pageTab === key
                    ? 'bg-surface text-ink shadow-[0_1px_2px_rgba(20,20,18,0.08)]'
                    : 'text-ink-3 hover:text-ink',
                )}
              >
                <span>{label}</span>
                {key === 'tasks' && attentionCount > 0 && (
                  <span className="h-1.5 w-1.5 rounded-full bg-acc-amber" />
                )}
              </button>
            ))}
      </div>

      {/* 右区：安静退后的辅助图标 + 管家 + 主按钮 */}
      <div className="flex min-w-0 flex-1 basis-0 items-center justify-end gap-1.5">
        <div className="flex items-center gap-0.5">
          <IconButton title="用量与预算" onClick={onOpenOps} className="h-7 w-7 opacity-75 hover:opacity-100">
            <Activity size={14} />
          </IconButton>
          <IconButton title="密钥与环境" onClick={onOpenEnv} className="h-7 w-7 opacity-75 hover:opacity-100">
            <KeyRound size={14} />
          </IconButton>
          <IconButton
            title={theme === 'dark' ? '浅色模式' : '深色模式'}
            onClick={onToggleTheme}
            className="h-7 w-7 opacity-75 hover:opacity-100"
          >
            {theme === 'dark' ? <Sun size={14} /> : <Moon size={14} />}
          </IconButton>
        </div>

        <span className="mx-0.5 h-3.5 w-px bg-line" />

        <GhostButton
          icon={<Bot size={14} />}
          label="管家"
          active={stewardOpen}
          onClick={onToggleSteward}
          title="打开管家 (Ctrl+J)"
          className={cx(
            'h-8 rounded-lg border px-2.5',
            stewardOpen ? 'border-strong bg-slot text-ink' : 'border-line bg-surface hover:border-line-hover',
          )}
        />

        {activeInstance ? (
          <PrimaryButton variant="run" disabled={runningNow} onClick={onWakeCurrent} className="px-3.5">
            {runningNow ? <LoaderCircle size={13} className="animate-spin" /> : <Play size={12} fill="currentColor" />}
            {runningNow ? '运行中…' : '跑一轮'}
          </PrimaryButton>
        ) : (
          <PrimaryButton variant="mono" onClick={onOpenCreate} className="px-3.5">
            <Plus size={14} />
            新建
          </PrimaryButton>
        )}
      </div>
    </header>
  )
}
