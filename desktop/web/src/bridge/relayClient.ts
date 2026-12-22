// 单一类型化后端桥接层（外包友好：脱离 Tauri 在 Chrome 跑 npm run dev 时也能优雅降级）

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
  if (!isTauriRuntime()) {
    throw new Error(`当前处于纯浏览器预览模式，无法调用本地后端操作 (${String(request.op ?? 'unknown')})`)
  }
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

export async function listenRelayEvent<T = Record<string, unknown>>(
  eventName: 'relay:event' | 'relay:agent_event',
  handler: (payload: T) => void,
): Promise<() => void> {
  if (!isTauriRuntime() || !window.__TAURI__?.event?.listen) {
    return () => {}
  }
  return window.__TAURI__.event.listen<T>(eventName, (ev) => {
    handler(ev.payload)
  })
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
  if (!isTauriRuntime()) return
  await window.__TAURI__!.core.invoke('open_external_path', { path })
}

export async function readLocalTextFile(path: string): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error('仅桌面端可读取本地文件')
  }
  return window.__TAURI__!.core.invoke<string>('read_local_text_file', { path })
}
