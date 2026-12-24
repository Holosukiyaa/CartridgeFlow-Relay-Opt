// 本地绝对路径 -> Tauri cfmedia:// 自定义协议流 URL（支持图片原图与 MP4 Range 拖播）

export type MediaKind = 'image' | 'video' | 'audio' | 'text' | 'other'

const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg'])
const VIDEO_EXTS = new Set(['mp4', 'webm', 'mov'])
const AUDIO_EXTS = new Set(['mp3', 'wav', 'm4a'])
const TEXT_EXTS = new Set(['md', 'txt', 'json', 'jsonl', 'srt', 'csv', 'yaml', 'yml', 'toml', 'log'])

export function getExt(path: string): string {
  const clean = path.split('?')[0].split('#')[0]
  const dot = clean.lastIndexOf('.')
  if (dot < 0) return ''
  return clean.slice(dot + 1).toLowerCase()
}

export function classifyPathKind(path: string): MediaKind {
  const ext = getExt(path)
  if (IMAGE_EXTS.has(ext)) return 'image'
  if (VIDEO_EXTS.has(ext)) return 'video'
  if (AUDIO_EXTS.has(ext)) return 'audio'
  if (TEXT_EXTS.has(ext)) return 'text'
  return 'other'
}

export function isLikelyLocalPath(s: string): boolean {
  const t = s.trim()
  if (t.length < 4 || t.length > 520 || t.includes('\n')) return false
  if (/^[a-zA-Z]:[\\/]/.test(t)) return true
  if (t.startsWith('/') && !t.startsWith('//') && t.includes('.')) return true
  return false
}

export function toMediaUrl(localPath: string): string {
  const trimmed = localPath.trim()
  if (!trimmed) return ''
  if (
    trimmed.startsWith('http://') ||
    trimmed.startsWith('https://') ||
    trimmed.startsWith('data:') ||
    trimmed.startsWith('/api/') ||
    trimmed.startsWith('/cfmedia/')
  ) {
    return trimmed
  }
  // 浏览器模式（本地开发桥接或 VPS 无头服务 HTTPS 同源）统一走 /cfmedia/file 代理
  if (
    typeof window !== 'undefined' &&
    !window.__TAURI__?.core?.invoke &&
    (window.location.protocol === 'http:' || window.location.protocol === 'https:')
  ) {
    return `/cfmedia/file?path=${encodeURIComponent(trimmed)}`
  }
  // Windows WebView2 中 Tauri 2 自定义协议自动映射到 http://<scheme>.localhost/
  return `http://cfmedia.localhost/file?path=${encodeURIComponent(trimmed)}`
}

export interface DiscoveredArtifacts {
  images: { label: string; path: string }[]
  videos: { label: string; path: string }[]
  audios: { label: string; path: string }[]
  textFiles: { label: string; path: string }[]
}

export function discoverArtifactsFromValue(val: unknown): DiscoveredArtifacts {
  const images: { label: string; path: string }[] = []
  const videos: { label: string; path: string }[] = []
  const audios: { label: string; path: string }[] = []
  const textFiles: { label: string; path: string }[] = []
  const seen = new Set<string>()

  const walk = (node: unknown, hint: string, depth: number) => {
    if (depth > 6 || node === null || node === undefined) return
    if (typeof node === 'string') {
      const s = node.trim()
      if (!isLikelyLocalPath(s) || seen.has(s)) return
      const kind = classifyPathKind(s)
      if (kind === 'other') return
      seen.add(s)
      const base = s.split(/[\\/]/).pop() || s
      const label = hint || base
      if (kind === 'image') images.push({ label, path: s })
      else if (kind === 'video') videos.push({ label, path: s })
      else if (kind === 'audio') audios.push({ label, path: s })
      else if (kind === 'text') textFiles.push({ label, path: s })
      return
    }
    if (Array.isArray(node)) {
      node.slice(0, 40).forEach((item, idx) => walk(item, hint || `#${idx + 1}`, depth + 1))
      return
    }
    if (typeof node === 'object') {
      for (const [k, v] of Object.entries(node as Record<string, unknown>)) {
        walk(v, k, depth + 1)
      }
    }
  }

  walk(val, '', 0)
  return { images, videos, audios, textFiles }
}
