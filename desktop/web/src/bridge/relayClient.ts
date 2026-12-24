// 单一类型化后端桥接层：
// 1. 正式 Tauri 桌面端走 window.__TAURI__.core.invoke（零改动）
// 2. 浏览器模式（本地 cf-web-dev 或 VPS 无头服务 B6 / HTTPS 公网域名）走同源 HTTP + SSE

import { toMediaUrl } from './mediaUrl'

export interface TauriEvent<T = unknown> {
  event: string
  payload: T
}

interface GlobalTauri {
  core: {
    invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>
  }
  event: {
    listen: <T = unknown>(event: string, cb: (ev: TauriEvent<T>) => void) => Promise<() => void>
  }
}

declare global {
  interface Window {
    __TAURI__?: GlobalTauri
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__TAURI__?.core?.invoke)
}

export function isLocalWebBridge(): boolean {
  if (typeof window === 'undefined' || isTauriRuntime()) return false
  const host = window.location.hostname
  return host === '127.0.0.1' || host === 'localhost'
}

export function isHttpWebBridge(): boolean {
  if (typeof window === 'undefined' || isTauriRuntime()) return false
  return window.location.protocol === 'http:' || window.location.protocol === 'https:'
}

function detectWebRole(): 'author' | 'runtime' {
  if (typeof window !== 'undefined' && window.location.pathname.includes('author')) {
    return 'author'
  }
  return 'runtime'
}

function extractErrorMessage(err: unknown): string {
  if (typeof err === 'string') return err
  if (err && typeof err === 'object') {
    const obj = err as Record<string, unknown>
    if (typeof obj.message === 'string' && obj.message.trim()) return obj.message
    if (typeof obj.error === 'string' && obj.error.trim()) return obj.error
    if (obj.error && typeof obj.error === 'object') {
      const inner = obj.error as Record<string, unknown>
      if (typeof inner.message === 'string' && inner.message.trim()) return inner.message
      if (typeof inner.code === 'string' && inner.code.trim()) return inner.code
    }
    if (typeof obj.code === 'string' && obj.code.trim()) return obj.code
    if (typeof obj.reason === 'string' && obj.reason.trim()) return obj.reason
  }
  return '后端调用失败，请稍后重试'
}

export function checkOkPayload(val: Record<string, unknown>): void {
  if (val && val.ok === false) {
    throw new Error(extractErrorMessage(val))
  }
}

export async function desktopRequest<T = Record<string, unknown>>(
  request: Record<string, unknown>,
  opts?: { allowBusinessError?: boolean },
): Promise<T> {
  if (isTauriRuntime()) {
    try {
      const res = await window.__TAURI__!.core.invoke<T>('desktop_request', { request })
      if (!opts?.allowBusinessError && res && typeof res === 'object') {
        checkOkPayload(res as Record<string, unknown>)
      }
      return res
    } catch (err) {
      throw new Error(extractErrorMessage(err))
    }
  }

  if (isHttpWebBridge()) {
    const role = detectWebRole()
    const resp = await fetch(`/api/${role}/request`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(request),
    })
    const data = (await resp.json().catch(() => ({}))) as T
    if (!resp.ok) {
      throw new Error(extractErrorMessage(data))
    }
    if (!opts?.allowBusinessError && data && typeof data === 'object') {
      checkOkPayload(data as Record<string, unknown>)
    }
    return data
  }

  throw new Error(`当前处于纯浏览器预览模式，无法调用本地后端操作 (${String(request.op ?? 'unknown')})`)
}

let sharedSse: { role: string; es: EventSource; refs: number } | null = null

export async function listenRelayEvent<T = Record<string, unknown>>(
  eventName: 'relay:event' | 'relay:agent_event',
  handler: (payload: T) => void,
): Promise<() => void> {
  if (isTauriRuntime() && window.__TAURI__?.event?.listen) {
    return window.__TAURI__.event.listen<T>(eventName, (ev) => {
      handler(ev.payload)
    })
  }

  if (isHttpWebBridge() && typeof EventSource !== 'undefined') {
    const role = detectWebRole()
    if (!sharedSse || sharedSse.role !== role) {
      if (sharedSse) sharedSse.es.close()
      sharedSse = {
        role,
        es: new EventSource(`/api/${role}/events`),
        refs: 0,
      }
    }
    const holder = sharedSse
    holder.refs += 1
    const listener = (ev: Event) => {
      const me = ev as MessageEvent<string>
      try {
        handler(JSON.parse(me.data) as T)
      } catch {
        // 忽略格式异常的事件帧
      }
    }
    holder.es.addEventListener(eventName, listener)
    return () => {
      holder.es.removeEventListener(eventName, listener)
      holder.refs -= 1
      if (holder.refs <= 0 && sharedSse === holder) {
        holder.es.close()
        sharedSse = null
      }
    }
  }

  return () => {}
}

export async function syncWindowTheme(dark: boolean): Promise<void> {
  if (!isTauriRuntime()) return
  try {
    await window.__TAURI__!.core.invoke('sync_window_theme', { dark })
  } catch {
    // 忽略非 Windows 平台或窗口未就绪时的瞬态错误
  }
}

export async function openExternalPath(path: string): Promise<void> {
  if (isTauriRuntime()) {
    await window.__TAURI__!.core.invoke('open_external_path', { path })
    return
  }
  if (isLocalWebBridge()) {
    try {
      const resp = await fetch('/api/open-path', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ path }),
      })
      if (resp.ok) return
    } catch {
      // 走下方浏览器新标签页兜底（例如 SSH 转发到远端 Linux 无头服务）
    }
  }
  if (isHttpWebBridge()) {
    const url = toMediaUrl(path)
    if (url) {
      window.open(url, '_blank', 'noopener,noreferrer')
    }
  }
}

export async function readLocalTextFile(path: string): Promise<string> {
  if (isTauriRuntime()) {
    return window.__TAURI__!.core.invoke<string>('read_local_text_file', { path })
  }
  if (isHttpWebBridge()) {
    const resp = await fetch(`/api/local-text?path=${encodeURIComponent(path)}`)
    const text = await resp.text()
    if (!resp.ok) {
      throw new Error(text || '读取本地文本文件失败')
    }
    return text
  }
  throw new Error('仅桌面端或 HTTP 桥接模式可读取文本文件')
}
