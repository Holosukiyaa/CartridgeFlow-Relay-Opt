import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Check, Info, TriangleAlert, X } from 'lucide-react'

export function cx(...parts: (string | false | null | undefined)[]) {
  return parts.filter(Boolean).join(' ')
}

export function GhostButton({
  icon,
  label,
  active,
  onClick,
  title,
  className,
  labelClassName,
  disabled,
}: {
  icon?: ReactNode
  label?: ReactNode
  active?: boolean
  onClick?: () => void
  title?: string
  className?: string
  labelClassName?: string
  disabled?: boolean
}) {
  return (
    <button
      type="button"
      title={title}
      disabled={disabled}
      onClick={onClick}
      aria-pressed={active}
      className={cx(
        'inline-flex h-7 items-center gap-1.5 rounded-md px-2.5 text-[12.5px] font-medium whitespace-nowrap transition-all duration-150 active:scale-[0.98]',
        active ? 'bg-hover text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink',
        disabled && 'pointer-events-none opacity-40',
        className,
      )}
    >
      {icon}
      {label !== undefined && <span className={labelClassName}>{label}</span>}
    </button>
  )
}

export function IconButton({
  children,
  onClick,
  title,
  active,
  className,
  size = 'md',
}: {
  children: ReactNode
  onClick?: (e: React.MouseEvent) => void
  title?: string
  active?: boolean
  className?: string
  size?: 'sm' | 'md'
}) {
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      onClick={onClick}
      className={cx(
        'inline-flex items-center justify-center rounded-md transition-all duration-150 active:scale-[0.96]',
        size === 'md' ? 'h-8 w-8' : 'h-6 w-6',
        active ? 'bg-hover text-ink' : 'text-ink-3 hover:bg-hover hover:text-ink',
        className,
      )}
    >
      {children}
    </button>
  )
}

export function PrimaryButton({
  children,
  onClick,
  variant = 'mono',
  className,
  disabled,
  title,
}: {
  children: ReactNode
  onClick?: () => void
  variant?: 'mono' | 'run' | 'outline' | 'subtle'
  className?: string
  disabled?: boolean
  title?: string
}) {
  return (
    <button
      type="button"
      title={title}
      onClick={onClick}
      disabled={disabled}
      className={cx(
        'inline-flex h-8 items-center justify-center gap-1.5 rounded-lg px-3 text-[12.5px] font-medium whitespace-nowrap transition-all duration-150 active:scale-[0.98]',
        variant === 'mono' && 'bg-cta text-cta-fg hover:opacity-90',
        variant === 'run' && 'bg-run text-run-fg font-medium hover:opacity-92',
        variant === 'outline' && 'border border-line text-ink-2 hover:border-line-hover hover:bg-hover hover:text-ink',
        variant === 'subtle' && 'bg-slot text-ink-2 hover:bg-slot-hover hover:text-ink',
        disabled && 'pointer-events-none opacity-45',
        className,
      )}
    >
      {children}
    </button>
  )
}

export function useOutsideClose(open: boolean, onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose()
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose()
    }
    document.addEventListener('mousedown', onDown)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('mousedown', onDown)
      document.removeEventListener('keydown', onKey)
    }
  }, [open, onClose])
  return ref
}

export function Dropdown({
  trigger,
  children,
  align = 'left',
  side = 'bottom',
  className,
  panelClassName,
}: {
  trigger: (open: boolean, toggle: () => void) => ReactNode
  children: (close: () => void) => ReactNode
  align?: 'left' | 'right'
  side?: 'bottom' | 'top'
  className?: string
  panelClassName?: string
}) {
  const [open, setOpen] = useState(false)
  const ref = useOutsideClose(open, () => setOpen(false))
  return (
    <div ref={ref} className={cx('relative', className)}>
      {trigger(open, () => setOpen((o) => !o))}
      {open && (
        <div
          className={cx(
            'cf-pop cf-glass absolute z-50 rounded-xl p-1.5',
            align === 'left' ? 'left-0' : 'right-0',
            side === 'bottom' ? 'top-full mt-1.5' : 'bottom-full mb-1.5',
            panelClassName,
          )}
          style={{ boxShadow: 'var(--cf-pop-shadow)' }}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  )
}

export function MenuItem({
  children,
  onClick,
  active,
  hint,
}: {
  children: ReactNode
  onClick?: () => void
  active?: boolean
  hint?: ReactNode
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cx(
        'flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12.5px] transition-colors duration-120',
        active ? 'bg-hover text-ink' : 'text-ink-2 hover:bg-hover hover:text-ink',
      )}
    >
      <span className="flex min-w-0 flex-1 items-center gap-2 truncate">{children}</span>
      {hint && <span className="shrink-0 text-[11px] text-ink-3">{hint}</span>}
    </button>
  )
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  size = 'md',
}: {
  value: T
  options: { value: T; label: ReactNode; icon?: ReactNode }[]
  onChange: (v: T) => void
  size?: 'sm' | 'md'
}) {
  return (
    <div className="inline-flex items-center rounded-lg bg-recess p-0.5" role="tablist">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="tab"
          aria-selected={value === o.value}
          onClick={() => onChange(o.value)}
          className={cx(
            'inline-flex items-center gap-1.5 rounded-[6px] font-medium whitespace-nowrap transition-all duration-150',
            size === 'md' ? 'h-6 px-2.5 text-[12px]' : 'h-5 px-2 text-[11.5px]',
            value === o.value
              ? 'bg-hover text-ink shadow-[inset_0_1px_0_rgba(255,255,255,0.06),0_1px_3px_rgba(0,0,0,0.28)]'
              : 'text-ink-3 hover:text-ink-2',
          )}
        >
          {o.icon}
          {o.label}
        </button>
      ))}
    </div>
  )
}

export function Switch({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label?: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      onClick={() => onChange(!on)}
      className={cx(
        'relative inline-flex h-[18px] w-8 shrink-0 items-center rounded-full transition-colors duration-150',
        on ? 'bg-acc-green' : 'bg-slot-hover',
      )}
    >
      <span
        className={cx(
          'absolute h-3.5 w-3.5 rounded-full bg-white shadow transition-transform duration-150',
          on ? 'translate-x-[15px]' : 'translate-x-[2px]',
        )}
      />
    </button>
  )
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-[18px] min-w-[18px] items-center justify-center rounded border border-line bg-recess px-1.5 font-mono text-[10px] text-ink-3">
      {children}
    </kbd>
  )
}

export function Modal({
  open,
  onClose,
  title,
  subtitle,
  children,
  width = 760,
  footer,
}: {
  open: boolean
  onClose: () => void
  title: ReactNode
  subtitle?: ReactNode
  children: ReactNode
  width?: number
  footer?: ReactNode
}) {
  useEffect(() => {
    if (!open) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose()
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [open, onClose])
  if (!open) return null
  return (
    <div
      className="cf-fade fixed inset-0 z-[100] flex items-center justify-center p-6 backdrop-blur-[6px]"
      style={{ background: 'var(--cf-scrim)' }}
    >
      <div className="absolute inset-0" onClick={onClose} />
      <div
        role="dialog"
        aria-modal="true"
        className="cf-pop cf-glass relative flex max-h-[min(760px,calc(100vh-48px))] w-full flex-col overflow-hidden rounded-2xl border border-line"
        style={{ maxWidth: width, boxShadow: 'var(--cf-pop-shadow)' }}
      >
        <div className="flex items-start justify-between gap-4 border-b border-line-soft px-6 py-4">
          <div className="min-w-0">
            <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-ink">{title}</h2>
            {subtitle && <p className="mt-0.5 text-[12.5px] text-ink-3">{subtitle}</p>}
          </div>
          <IconButton title="关闭" onClick={onClose}>
            <X size={16} />
          </IconButton>
        </div>
        <div className="min-h-0 flex-1 overflow-auto">{children}</div>
        {footer && (
          <div className="flex items-center justify-end gap-2 border-t border-line-soft px-6 py-3.5">{footer}</div>
        )}
      </div>
    </div>
  )
}

export function InlineMd({ text }: { text: string }) {
  const parts = text.split(/(`[^`]+`|\*\*[^*]+\*\*)/g)
  return (
    <>
      {parts.map((part, i) => {
        if (part.startsWith('`') && part.endsWith('`')) {
          return (
            <code key={i} className="rounded bg-slot px-1.5 py-0.5 font-mono text-[11.5px] text-ink">
              {part.slice(1, -1)}
            </code>
          )
        }
        if (part.startsWith('**') && part.endsWith('**')) {
          return (
            <strong key={i} className="font-semibold text-ink">
              {part.slice(2, -2)}
            </strong>
          )
        }
        return <span key={i}>{part}</span>
      })}
    </>
  )
}

export type ToastItem = { id: number; text: string; tone: 'ok' | 'warn' | 'info' }

export function ToastStack({ items }: { items: ToastItem[] }) {
  if (!items.length) return null
  return (
    <div className="pointer-events-none fixed right-5 bottom-12 z-[120] flex flex-col items-end gap-2">
      {items.map((t) => (
        <div
          key={t.id}
          className="cf-pop cf-glass flex items-center gap-2 rounded-xl border border-line px-3.5 py-2 text-[12.5px] text-ink"
          style={{ boxShadow: 'var(--cf-pop-shadow)' }}
        >
          {t.tone === 'ok' && <Check size={14} className="text-acc-green" />}
          {t.tone === 'warn' && <TriangleAlert size={14} className="text-acc-amber" />}
          {t.tone === 'info' && <Info size={14} className="text-ink-2" />}
          <span>{t.text}</span>
        </div>
      ))}
    </div>
  )
}
