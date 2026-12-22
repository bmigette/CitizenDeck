// HTTP + WebSocket client. The same code runs in the desktop window (local access) and on
// paired phones and tablets (device token).

import { useStore } from './store'
import type { DevicePrefs, LayoutDoc } from './types'

const TOKEN_KEY = 'cd.token'
const LEGACY_TOKEN_KEY = 'scc.token'

export const getToken = () => {
  const token = localStorage.getItem(TOKEN_KEY)
  if (token) return token
  const legacy = localStorage.getItem(LEGACY_TOKEN_KEY)
  if (legacy) {
    localStorage.setItem(TOKEN_KEY, legacy)
    localStorage.removeItem(LEGACY_TOKEN_KEY)
  }
  return legacy
}
export const setToken = (token: string | null) => {
  localStorage.removeItem(LEGACY_TOKEN_KEY)
  if (token) localStorage.setItem(TOKEN_KEY, token)
  else localStorage.removeItem(TOKEN_KEY)
}

export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

export async function api<T = unknown>(path: string, init: RequestInit & { json?: unknown } = {}): Promise<T> {
  const headers: Record<string, string> = {}
  const token = getToken()
  if (token) headers.authorization = `Bearer ${token}`
  if (init.json !== undefined) headers['content-type'] = 'application/json'
  const res = await fetch(path, {
    ...init,
    headers: { ...headers, ...(init.headers as Record<string, string>) },
    body: init.json !== undefined ? JSON.stringify(init.json) : init.body,
  })
  if (!res.ok) {
    let message = res.statusText
    try {
      message = (await res.json()).error ?? message
    } catch {
      /* not JSON */
    }
    throw new ApiError(res.status, message)
  }
  if (res.status === 204) return undefined as T
  return (await res.json()) as T
}

export const saveLayout = (layout: LayoutDoc) =>
  api(`/api/layouts/${encodeURIComponent(layout.id)}`, { method: 'PUT', json: layout })

export const deleteLayout = (id: string) => api(`/api/layouts/${encodeURIComponent(id)}`, { method: 'DELETE' })

export const saveDevicePrefs = (prefs: DevicePrefs) =>
  api<DevicePrefs>('/api/device/prefs', { method: 'PUT', json: prefs })

export const saveRemoteDevicePrefs = (deviceId: string, prefs: DevicePrefs) =>
  api<DevicePrefs>(`/api/devices/${encodeURIComponent(deviceId)}/prefs`, { method: 'PUT', json: prefs })

export const fetchShips = () => api<string[]>('/api/ships')

export const triggerAction = (name: string, hold_ms?: number) =>
  api<{ status: string }>('/api/action', { method: 'POST', json: { name, hold_ms } })

/** Keeps one WebSocket open, reconnecting with backoff. */
export function connect() {
  let socket: WebSocket | null = null
  let retry = 500
  let stopped = false

  const open = () => {
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    const token = getToken()
    const url = `${proto}://${location.host}/ws${token ? `?token=${encodeURIComponent(token)}` : ''}`
    socket = new WebSocket(url)
    useStore.getState().setLink('connecting')

    socket.onopen = () => {
      retry = 500
    }
    socket.onmessage = (ev) => {
      try {
        useStore.getState().receive(JSON.parse(ev.data as string))
      } catch (e) {
        console.error('bad message', e)
      }
    }
    socket.onclose = async () => {
      if (stopped) return
      // A refused upgrade looks like a close: ask the server whether we are allowed in.
      try {
        const who = await api<{ access: string }>('/api/whoami')
        if (who.access === 'anonymous') {
          useStore.getState().setAccess('anonymous')
          useStore.getState().setLink('offline')
          setTimeout(open, 3000)
          return
        }
      } catch {
        /* server unreachable */
      }
      useStore.getState().setLink('offline')
      setTimeout(open, retry)
      retry = Math.min(retry * 2, 5000)
    }
  }
  open()
  return () => {
    stopped = true
    socket?.close()
  }
}

/** The code from a `#pair=123456` link (the pairing QR code). */
export function pairCodeFromHash() {
  const m = /pair=(\d{6})/.exec(location.hash)
  return m ? m[1] : null
}
