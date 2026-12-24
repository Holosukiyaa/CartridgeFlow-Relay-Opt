import {
  Bot,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Crosshair,
  Lock,
  Moon,
  Settings,
  ShieldCheck,
  Sun,
  TriangleAlert,
  Workflow,
} from 'lucide-react'
import { Dropdown, GhostButton, IconButton, Kbd, MenuItem, PrimaryButton, Switch, cx } from '../design/Primitives'
import type { StepNodeModel, StudioPrefs } from './types'

export interface AuditSummary {
  loading: boolean
  valid: boolean | null
  issues: string[]
}

export default function Header({
  cardName,
  presetName,
  dirty,
  saving,
  onSave,
  onOpenSwitcher,
  nodes,
  activeIdx,
  onSelectStep,
  picker,
  onTogglePicker,
  agentOpen,
  onToggleAgent,
  mcpConnected,
  mcpClientName,
  theme,
  onToggleTheme,
  onOpenDeploy,
  audit,
  onRunAudit,
  prefs,
  onPrefs,
}: {
  cardName: string
  presetName: string
  dirty: boolean
  saving: boolean
  onSave: () => void
  onOpenSwitcher: () => void
  nodes: StepNodeModel[]
  activeIdx: number
  onSelectStep: (idx: number) => void
  picker: boolean
  onTogglePicker: () => void
  agentOpen: boolean
  onToggleAgent: () => void
  mcpConnected?: boolean
  mcpClientName?: string
  theme: 'dark' | 'light'
  onToggleTheme: () => void
  onOpenDeploy: () => void
  audit: AuditSummary
  onRunAudit: () => void
  prefs: StudioPrefs
  onPrefs: (p: StudioPrefs) => void
}) {
  const step = nodes[activeIdx]
  const total = nodes.length

  return (
    <header className="relative z-30 flex h-[54px] shrink-0 items-center border-b border-line bg-chrome px-4">
      {/* 左区：卡带标题 + 当前场景副标（纯平克制，无杂色） */}
      <div className="flex min-w-0 flex-[1.35] basis-0 items-center gap-2.5">
        <button
          type="button"
          onClick={onOpenSwitcher}
          className="group flex min-w-0 max-w-full items-center gap-2.5 rounded-lg py-1 pr-2.5 pl-1.5 text-left transition-colors duration-150 hover:bg-slot"
          title={presetName ? `${cardName} · ${presetName}（点击切换）` : '切换卡带或场景预设'}
        >
          <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-line bg-surface text-ink">
            <Workflow size={15} />
          </span>
          <span className="min-w-0">
            <span className="flex items-center gap-1.5">
              <span className="truncate text-[14px] font-semibold tracking-[-0.01em] text-ink">
                {cardName || '加载中…'}
              </span>
              <ChevronDown size={13} className="shrink-0 text-ink-3 transition-colors group-hover:text-ink" />
            </span>
            {presetName && (
              <span className="block truncate text-[11.5px] leading-tight text-ink-3">
                当前方案：{presetName}
              </span>
            )}
          </span>
        </button>

        {dirty && (
          <button
            type="button"
            disabled={saving}
            onClick={onSave}
            className="cf-pop inline-flex h-7 shrink-0 items-center gap-1.5 rounded-lg border border-line-hover bg-slot px-2.5 text-[12px] font-medium text-ink transition-colors hover:bg-slot-hover"
            title="保存预设修改 (Ctrl+S)"
          >
            <span className="h-1.5 w-1.5 rounded-full bg-acc-amber" />
            {saving ? '保存中…' : '保存修改'}
          </button>
        )}
      </div>

      {/* 中区：清晰克制的步骤导航 */}
      <div className="flex h-8 shrink-0 items-center gap-0.5 rounded-lg border border-line bg-slot/60 px-0.5">
        <IconButton
          size="sm"
          title="上一步 (←)"
          onClick={() => onSelectStep(Math.max(0, activeIdx - 1))}
          className={activeIdx <= 0 ? 'h-7 w-7 opacity-35' : 'h-7 w-7'}
        >
          <ChevronLeft size={14} />
        </IconButton>

        <Dropdown
          trigger={(open, toggle) => (
            <button
              type="button"
              onClick={toggle}
              className={cx(
                'flex h-7 items-center gap-2 rounded-md px-2.5 transition-colors duration-150',
                open ? 'bg-surface text-ink' : 'hover:bg-surface',
              )}
            >
              <span className="font-mono text-[12px] text-ink-3 tabular-nums">
                {step ? step.no : '00'} / {String(total).padStart(2, '0')}
              </span>
              <span className="text-ink-3/50">·</span>
              <span className="max-w-[190px] truncate text-[12.5px] font-medium text-ink">
                {step?.label ?? '未选择步骤'}
              </span>
            </button>
          )}
          panelClassName="w-64 left-1/2! -translate-x-1/2"
        >
          {(close) => (
            <div className="max-h-[360px] overflow-auto">
              {nodes.map((n) => (
                <MenuItem
                  key={n.id}
                  active={n.idx === activeIdx}
                  onClick={() => {
                    onSelectStep(n.idx)
                    close()
                  }}
                  hint={
                    n.freedom === 'locked' ? (
                      <Lock size={11} className="text-ink-3" />
                    ) : undefined
                  }
                >
                  <span className="font-mono text-[11.5px] text-ink-3 tabular-nums">{n.no}</span>
                  <span className="truncate">{n.label}</span>
                  {n.lastStatus === 'ok' && <Check size={12} className="shrink-0 text-acc-green" />}
                </MenuItem>
              ))}
            </div>
          )}
        </Dropdown>

        <IconButton
          size="sm"
          title="下一步 (→)"
          onClick={() => onSelectStep(Math.min(Math.max(0, total - 1), activeIdx + 1))}
          className={activeIdx >= total - 1 ? 'h-7 w-7 opacity-35' : 'h-7 w-7'}
        >
          <ChevronRight size={14} />
        </IconButton>
      </div>

      {/* 右区：纯平单色工具组 + AI 助手 + 发布 */}
      <div className="flex min-w-0 flex-1 basis-0 items-center justify-end gap-1.5">
        <div className="flex items-center gap-0.5 rounded-lg border border-line bg-slot/50 p-0.5">
          <IconButton
            title="点选页面元素让 AI 修改"
            active={picker}
            onClick={onTogglePicker}
            className={cx('h-7 w-7', picker && 'bg-cta text-cta-fg hover:bg-cta hover:text-cta-fg')}
          >
            <Crosshair size={14} />
          </IconButton>

          <Dropdown
            align="right"
            panelClassName="w-76"
            trigger={(open, toggle) => (
              <IconButton
                title="检查流程是否完整"
                active={open}
                className="h-7 w-7"
                onClick={() => {
                  if (!open) onRunAudit()
                  toggle()
                }}
              >
                <ShieldCheck size={14} className={audit.valid === false ? 'text-acc-amber' : undefined} />
              </IconButton>
            )}
          >
            {() => (
              <div className="p-2">
                <div className="flex items-center justify-between px-1 pb-2">
                  <span className="text-[12.5px] font-semibold text-ink">流程健康检查</span>
                  <button
                    type="button"
                    onClick={onRunAudit}
                    className="text-[12px] text-ink-3 transition-colors hover:text-ink"
                  >
                    {audit.loading ? '检查中…' : '重新检查'}
                  </button>
                </div>
                {audit.loading ? (
                  <div className="px-1 py-3 text-[12px] text-ink-3">正在检查步骤与选项配置…</div>
                ) : audit.valid ? (
                  <div className="flex items-center gap-2 rounded-lg border border-line bg-slot px-2.5 py-2 text-[12.5px] text-ink">
                    <Check size={14} className="text-acc-green" />
                    <span>配置完整，可以正常试跑或发布</span>
                  </div>
                ) : audit.issues.length > 0 ? (
                  <div className="space-y-1">
                    {audit.issues.slice(0, 6).map((msg, i) => (
                      <div key={i} className="flex items-start gap-2 rounded-lg border border-acc-amber/25 bg-acc-amber/8 px-2.5 py-1.5 text-[12px] text-acc-amber">
                        <TriangleAlert size={13} className="mt-0.5 shrink-0" />
                        <span>{msg}</span>
                      </div>
                    ))}
                  </div>
                ) : (
                  <div className="px-1 py-2 text-[12px] text-ink-3">点击「重新检查」验证当前配置。</div>
                )}
              </div>
            )}
          </Dropdown>

          <IconButton
            title={theme === 'dark' ? '切换到浅色模式' : '切换到深色模式'}
            onClick={onToggleTheme}
            className="h-7 w-7"
          >
            {theme === 'dark' ? <Sun size={14} /> : <Moon size={14} />}
          </IconButton>

          <Dropdown
            align="right"
            panelClassName="w-60"
            trigger={(open, toggle) => (
              <IconButton title="显示偏好与快捷键" active={open} onClick={toggle} className="h-7 w-7">
                <Settings size={14} />
              </IconButton>
            )}
          >
            {() => (
              <div className="p-1.5">
                <div className="px-1.5 pt-0.5 pb-1.5 text-[11.5px] font-medium text-ink-3">画布</div>
                <label className="flex cursor-pointer items-center justify-between rounded-lg px-2 py-1.5 text-[12.5px] text-ink-2 transition-colors hover:bg-hover">
                  选中连线微动提示
                  <Switch
                    on={prefs.edgeFlow}
                    onChange={(v) => onPrefs({ ...prefs, edgeFlow: v })}
                    label="选中连线微动提示"
                  />
                </label>
                <label className="flex cursor-pointer items-center justify-between rounded-lg px-2 py-1.5 text-[12.5px] text-ink-2 transition-colors hover:bg-hover">
                  显示点阵参考线
                  <Switch on={prefs.grid} onChange={(v) => onPrefs({ ...prefs, grid: v })} label="显示点阵参考线" />
                </label>
                <div className="my-1.5 h-px bg-line-soft" />
                <div className="px-1.5 pt-0.5 pb-1 text-[11.5px] font-medium text-ink-3">快捷键</div>
                {[
                  ['切换步骤', '← →'],
                  ['试跑本步', 'Ctrl ↵'],
                  ['AI 助手', 'Ctrl J'],
                  ['保存修改', 'Ctrl S'],
                ].map(([k, v]) => (
                  <div key={k} className="flex items-center justify-between px-2 py-1 text-[12px] text-ink-2">
                    <span>{k}</span>
                    <Kbd>{v}</Kbd>
                  </div>
                ))}
              </div>
            )}
          </Dropdown>
        </div>

        <GhostButton
          icon={
            <span className="relative inline-flex items-center">
              <Bot size={14} />
              {mcpConnected && (
                <span
                  className="absolute -top-0.5 -right-1 h-1.5 w-1.5 rounded-full bg-acc-green ring-2 ring-chrome"
                  title={`外部 MCP 已连接${mcpClientName ? `：${mcpClientName}` : ''}`}
                />
              )}
            </span>
          }
          label={mcpConnected ? 'AI 助手 · MCP' : 'AI 助手'}
          active={agentOpen}
          onClick={onToggleAgent}
          title={
            mcpConnected
              ? `外部 MCP 已连接（${mcpClientName || 'author-mcp'}）· 打开或收起 AI 助手 (Ctrl+J)`
              : '打开或收起 AI 助手 (Ctrl+J)'
          }
          className={cx(
            'h-8 rounded-lg border px-3',
            agentOpen
              ? 'border-strong bg-slot text-ink'
              : 'border-line bg-surface hover:border-line-hover',
          )}
        />

        <PrimaryButton onClick={onOpenDeploy} className="px-3.5">
          部署 / 分享
        </PrimaryButton>
      </div>
    </header>
  )
}
