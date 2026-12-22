import { ExternalLink, FileText, Film, Image as ImageIcon, Music } from 'lucide-react'
import { classifyPathKind, isLikelyLocalPath, toMediaUrl } from '../bridge/mediaUrl'
import { openExternalPath } from '../bridge/relayClient'
import { InlineMd } from './Primitives'

// 人类可读中文字段翻译词典（严禁对普通用户暴露英文键名与原始 JSON）
const FIELD_LABELS: Record<string, string> = {
  title: '标题',
  name: '名称',
  summary: '摘要',
  description: '说明',
  status: '状态',
  reason: '原因',
  error: '异常信息',
  message: '说明',
  url: '原片链接',
  origin_url: '原片链接',
  source: '来源',
  platform: '平台',
  author: '作者',
  views: '播放量',
  likes: '点赞数',
  score: '评分',
  kernel_score: '复刻价值分',
  track_badge: '赛道评级',
  recommended_pipeline: '推荐复刻路线',
  hook_formula: '选题钩子公式',
  slot_chain: '结构与幕次',
  feedstock_summary: '复刻施工单摘要',
  total_archived: '已入库储备',
  keywords: '关键词',
  tags: '标签',
  items: '条目列表',
  candidates: '候选列表',
  selected: '选中作品',
  kept: '保留条目',
  rejected: '拦截条目',
  count: '数量',
  total: '总计',
  passed: '通过数',
  dropped: '过滤数',
  duration_ms: '耗时',
  elapsed_ms: '耗时',
  resolution: '分辨率',
  duration_sec: '成片时长（秒）',
  clip_count: '镜头数',
  voice_label: '配音音色',
  video_path: '成片视频',
  cover_path: '封面图',
  srt_path: '字幕文件',
  origin_screenshot_path: '原片 9 宫格分镜',
  card_image_path: '逆向档案卡',
  blueprint_md_path: '完整复刻施工单',
  output_path: '输出文件',
  db_path: '数据仓路径',
  rules: '规则列表',
  redlines: '红线规则',
  blacklist: '屏蔽词',
  whitelist: '白名单',
  queries: '检索词',
  tracks: '赛道配置',
  weights: '权重配置',
  presets: '场景预设',
  created_at: '创建时间',
  updated_at: '更新时间',
}

const SKIP_TECHNICAL_KEYS = new Set([
  'ok',
  'op',
  'schema',
  'schema_version',
  'trace_id',
  'run_id',
  'trial_id',
  'raw_json',
  'stdout',
  'stderr',
  'exit_code',
  'digest',
  'sha256',
])

export function humanKeyLabel(key: string): string {
  const k = key.trim()
  if (FIELD_LABELS[k]) return FIELD_LABELS[k]
  const low = k.toLowerCase()
  if (FIELD_LABELS[low]) return FIELD_LABELS[low]
  if (low.endsWith('_path')) return `${k.replace(/_path$/i, '').replace(/_/g, ' ')}文件`
  if (low.endsWith('_count')) return `${k.replace(/_count$/i, '').replace(/_/g, ' ')}数`
  return k.replace(/_/g, ' ')
}

export function humanScalarValue(
  key: string,
  raw: string,
  inputMeta?: Record<string, Record<string, unknown>> | null,
): string {
  const trimmed = (raw ?? '').trim()
  const meta = inputMeta?.[key]
  if (meta) {
    const choiceLabels = meta.choice_labels as Record<string, string> | undefined
    if (choiceLabels && trimmed && choiceLabels[trimmed]) {
      return choiceLabels[trimmed]
    }
  }
  if (!trimmed) return '使用默认'
  if (trimmed === 'auto') return '自动优选'
  if (trimmed === 'true') return '已开启'
  if (trimmed === 'false') return '已关闭'
  if (trimmed === 'all_classic') return '不限时间（含经典爆款）'
  return trimmed
}

export function formatDurationMs(ms?: number | null): string {
  if (!ms || ms <= 0) return ''
  if (ms < 1000) return `${Math.round(ms)}ms`
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)}s`
  const mins = Math.floor(ms / 60_000)
  const secs = Math.round((ms % 60_000) / 1000)
  return `${mins}分${secs}秒`
}

export function HumanMarkdown({ text }: { text: string }) {
  const lines = text.replace(/\r\n/g, '\n').split('\n')
  return (
    <div className="space-y-1.5 text-[13px] leading-[1.68] text-ink-2">
      {lines.map((line, i) => {
        const trimmed = line.trim()
        if (!trimmed) return <div key={i} className="h-1.5" />
        if (trimmed.startsWith('### ')) {
          return (
            <h4 key={i} className="pt-2 text-[13.5px] font-semibold text-ink">
              {trimmed.slice(4)}
            </h4>
          )
        }
        if (trimmed.startsWith('## ')) {
          return (
            <h3 key={i} className="pt-2.5 text-[14.5px] font-semibold text-ink">
              {trimmed.slice(3)}
            </h3>
          )
        }
        if (trimmed.startsWith('# ')) {
          return (
            <h2 key={i} className="pt-2 text-[15.5px] font-semibold text-ink">
              {trimmed.slice(2)}
            </h2>
          )
        }
        if (/^[-*•]\s+/.test(trimmed)) {
          return (
            <div key={i} className="flex items-start gap-2 pl-1">
              <span className="mt-[9px] h-1 w-1 shrink-0 rounded-full bg-ink-3" />
              <span className="min-w-0 flex-1">
                <InlineMd text={trimmed.replace(/^[-*•]\s+/, '')} />
              </span>
            </div>
          )
        }
        if (/^>\s?/.test(trimmed)) {
          return (
            <div key={i} className="border-l-2 border-acc-green/60 pl-3 text-[12.5px] text-ink-3">
              <InlineMd text={trimmed.replace(/^>\s?/, '')} />
            </div>
          )
        }
        return (
          <p key={i}>
            <InlineMd text={trimmed} />
          </p>
        )
      })}
    </div>
  )
}

function PathChip({ path, onOpenImage }: { path: string; onOpenImage?: (title: string, path: string) => void }) {
  const kind = classifyPathKind(path)
  const base = path.split(/[\\/]/).pop() || path
  if (kind === 'image') {
    return (
      <div className="mt-1.5 space-y-1.5">
        <button
          type="button"
          onClick={() => (onOpenImage ? onOpenImage(base, path) : void openExternalPath(path))}
          className="group relative block max-w-[360px] overflow-hidden rounded-xl border border-line bg-recess transition-all duration-150 hover:border-line-hover"
        >
          <img src={toMediaUrl(path)} alt={base} className="max-h-[220px] w-full object-cover" loading="lazy" />
          <div className="flex items-center gap-1.5 px-2.5 py-1.5 text-[11.5px] text-ink-2">
            <ImageIcon size={12} className="text-ink-3" />
            <span className="truncate">{base}</span>
            <ExternalLink size={11} className="ml-auto shrink-0 text-ink-3 opacity-0 transition-opacity group-hover:opacity-100" />
          </div>
        </button>
      </div>
    )
  }
  if (kind === 'video') {
    return (
      <div className="mt-1.5 max-w-[420px] overflow-hidden rounded-xl border border-line bg-black">
        <video src={toMediaUrl(path)} controls className="max-h-[260px] w-full" preload="metadata" />
        <div className="flex items-center gap-1.5 bg-recess px-2.5 py-1.5 text-[11.5px] text-ink-2">
          <Film size={12} className="text-acc-green" />
          <span className="truncate">{base}</span>
          <button
            type="button"
            onClick={() => void openExternalPath(path)}
            className="ml-auto text-[11px] text-ink-3 hover:text-ink"
          >
            外部打开
          </button>
        </div>
      </div>
    )
  }
  const Icon = kind === 'audio' ? Music : FileText
  return (
    <button
      type="button"
      onClick={() => void openExternalPath(path)}
      className="inline-flex max-w-full items-center gap-1.5 rounded-lg bg-slot px-2.5 py-1 text-[12px] text-ink-2 transition-colors hover:bg-slot-hover hover:text-ink"
    >
      <Icon size={12} className="shrink-0 text-ink-3" />
      <span className="truncate">{base}</span>
      <ExternalLink size={11} className="shrink-0 text-ink-3" />
    </button>
  )
}

export function HumanDataView({
  value,
  emptyHint = '暂无可展示的内容',
  onOpenImage,
  depth = 0,
}: {
  value: unknown
  emptyHint?: string
  onOpenImage?: (title: string, path: string) => void
  depth?: number
}) {
  if (value === null || value === undefined) {
    return <p className="text-[12.5px] text-ink-3">{emptyHint}</p>
  }

  if (typeof value === 'string') {
    const trimmed = value.trim()
    if (!trimmed) return <p className="text-[12.5px] text-ink-3">{emptyHint}</p>
    if (isLikelyLocalPath(trimmed)) {
      return <PathChip path={trimmed} onOpenImage={onOpenImage} />
    }
    // 尝试将字符串内的 JSON 解析为可读卡片，避免裸露大括号
    if ((trimmed.startsWith('{') && trimmed.endsWith('}')) || (trimmed.startsWith('[') && trimmed.endsWith(']'))) {
      try {
        const parsed = JSON.parse(trimmed)
        return <HumanDataView value={parsed} emptyHint={emptyHint} onOpenImage={onOpenImage} depth={depth + 1} />
      } catch {
        // 普通文本继续按 Markdown 渲染
      }
    }
    return <HumanMarkdown text={trimmed} />
  }

  if (typeof value === 'number' || typeof value === 'boolean') {
    return (
      <span className="font-mono text-[12.5px] text-ink tabular-nums">
        {typeof value === 'boolean' ? (value ? '是' : '否') : String(value)}
      </span>
    )
  }

  if (Array.isArray(value)) {
    if (value.length === 0) {
      return <p className="text-[12.5px] text-ink-3">{emptyHint}</p>
    }
    const allPrimitive = value.every((x) => typeof x === 'string' || typeof x === 'number' || typeof x === 'boolean')
    if (allPrimitive && value.length <= 24) {
      return (
        <div className="flex flex-wrap gap-1.5">
          {value.map((item, idx) => {
            const s = String(item)
            if (isLikelyLocalPath(s)) {
              return <PathChip key={idx} path={s} onOpenImage={onOpenImage} />
            }
            return (
              <span
                key={idx}
                className="inline-flex items-center rounded-md bg-slot px-2 py-0.5 text-[12px] text-ink-2"
              >
                {s}
              </span>
            )
          })}
        </div>
      )
    }
    return (
      <div className="space-y-2.5">
        {value.slice(0, 30).map((item, idx) => {
          const rec = item && typeof item === 'object' ? (item as Record<string, unknown>) : null
          const heading =
            (typeof rec?.title === 'string' && rec.title) ||
            (typeof rec?.name === 'string' && rec.name) ||
            (typeof rec?.label === 'string' && rec.label) ||
            `第 ${idx + 1} 项`
          return (
            <div key={idx} className="rounded-xl bg-surface/80 p-3.5 shadow-[inset_0_0_0_1px_var(--cf-line-soft)]">
              <div className="mb-2 flex items-center gap-2">
                <span className="font-mono text-[11px] text-ink-3 tabular-nums">
                  {String(idx + 1).padStart(2, '0')}
                </span>
                <span className="truncate text-[13px] font-medium text-ink">{heading}</span>
              </div>
              <HumanDataView value={item} emptyHint={emptyHint} onOpenImage={onOpenImage} depth={depth + 1} />
            </div>
          )
        })}
        {value.length > 30 && (
          <p className="text-[11.5px] text-ink-3">共 {value.length} 项，当前展示前 30 项。</p>
        )}
      </div>
    )
  }

  const obj = value as Record<string, unknown>
  const entries = Object.entries(obj).filter(([k, v]) => {
    if (SKIP_TECHNICAL_KEYS.has(k.toLowerCase())) return false
    if (v === null || v === undefined) return false
    if (typeof v === 'string' && !v.trim()) return false
    if (Array.isArray(v) && v.length === 0) return false
    return true
  })

  if (entries.length === 0) {
    return <p className="text-[12.5px] text-ink-3">{emptyHint}</p>
  }

  const scalarEntries = entries.filter(
    ([, v]) =>
      typeof v === 'number' ||
      typeof v === 'boolean' ||
      (typeof v === 'string' && !v.includes('\n') && v.length <= 120 && !isLikelyLocalPath(v)),
  )
  const complexEntries = entries.filter((e) => !scalarEntries.includes(e))

  return (
    <div className="space-y-3">
      {scalarEntries.length > 0 && (
        <div
          className={
            depth === 0
              ? 'grid grid-cols-1 gap-2 sm:grid-cols-2'
              : 'grid grid-cols-1 gap-x-4 gap-y-1.5 sm:grid-cols-2'
          }
        >
          {scalarEntries.map(([k, v]) => (
            <div
              key={k}
              className={
                depth === 0
                  ? 'rounded-lg bg-slot px-3 py-2'
                  : 'flex items-baseline justify-between gap-2 text-[12.5px]'
              }
            >
              <div className="text-[11.5px] text-ink-3">{humanKeyLabel(k)}</div>
              <div className="mt-0.5 break-words text-[13px] text-ink">
                {typeof v === 'boolean' ? (v ? '是' : '否') : String(v)}
              </div>
            </div>
          ))}
        </div>
      )}

      {complexEntries.map(([k, v]) => (
        <div key={k} className="space-y-1.5">
          <div className="text-[11.5px] font-medium text-ink-3">{humanKeyLabel(k)}</div>
          <HumanDataView value={v} emptyHint={emptyHint} onOpenImage={onOpenImage} depth={depth + 1} />
        </div>
      ))}
    </div>
  )
}
