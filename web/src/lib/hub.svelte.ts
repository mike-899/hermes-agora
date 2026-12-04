// Conexión al Hub: un WebSocket, JSON-RPC con promesas, reconexión con espera creciente.
// El token va como subprotocolo (nunca en la URL).
import type { GatewayMethods } from './gateway-types'

export type Frame = {
  id?: string | number
  method?: string
  params?: any
  result?: any
  error?: { code: number; message: string }
}
type Listener = (f: Frame) => void

const TOKEN_KEY = 'hermes-hub-token'

function readToken(): string {
  try {
    return localStorage.getItem(TOKEN_KEY) ?? ''
  } catch {
    return ''
  }
}

/** Token de emparejamiento en `#token=…` (QR de `hub pair`), o ''. */
export function tokenFromHash(hash: string): string {
  return new URLSearchParams(hash.replace(/^#/, '')).get('token')?.trim() ?? ''
}

export class RpcError extends Error {
  constructor(public code: number, message: string) {
    super(message)
  }
}

class Hub {
  token = $state(readToken())
  /** socket: estado del WebSocket con el Hub; upstream: si el Hub tiene conexión con el gateway. */
  socket = $state<'off' | 'connecting' | 'open'>('off')
  upstream = $state(false)
  device = $state('')
  /** Sube cada vez que (re)conecta con el gateway: las vistas lo usan para resincronizar. */
  epoch = $state(0)

  private ws: WebSocket | null = null
  private seq = 1
  private pending = new Map<string, { res: (v: any) => void; rej: (e: Error) => void }>()
  private listeners = new Set<Listener>()
  private retry = 0
  private closing = false

  get ready() {
    return this.socket === 'open' && this.upstream
  }

  login(token: string) {
    this.token = token.trim()
    try {
      localStorage.setItem(TOKEN_KEY, this.token)
    } catch {}
    this.connect()
  }

  /** Si la URL trae `#token=`, inicia sesión y borra el fragmento del historial. */
  loginFromHash() {
    const t = tokenFromHash(location.hash)
    if (!t) return
    history.replaceState(null, '', location.pathname + location.search)
    this.login(t)
  }

  /** Responde una petición servidor→cliente (clarify, secret…): el Hub reenvía el frame sin `method` al gateway. */
  respond(id: string | number, result: unknown) {
    if (this.ws && this.socket === 'open') this.ws.send(JSON.stringify({ jsonrpc: '2.0', id, result }))
  }

  logout() {
    this.closing = true
    this.ws?.close()
    this.token = ''
    try {
      localStorage.removeItem(TOKEN_KEY)
    } catch {}
  }

  connect() {
    if (!this.token || this.ws) return
    this.closing = false
    this.socket = 'connecting'
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    const ws = new WebSocket(`${proto}://${location.host}/ws`, ['hub-v1', `hub-token.${this.token}`])
    this.ws = ws
    ws.onopen = () => {
      this.socket = 'open'
      this.retry = 0
    }
    ws.onclose = () => {
      this.ws = null
      this.socket = 'off'
      this.upstream = false
      for (const p of this.pending.values()) p.rej(new RpcError(-32000, 'conexión cerrada'))
      this.pending.clear()
      if (!this.closing && this.token) setTimeout(() => this.connect(), Math.min(1000 * 2 ** this.retry++, 15000))
    }
    ws.onmessage = (m) => {
      for (const line of String(m.data).split('\n')) if (line) this.onFrame(JSON.parse(line))
    }
  }

  private onFrame(f: Frame) {
    if (f.id != null && f.method == null) {
      const p = this.pending.get(String(f.id))
      if (!p) return
      this.pending.delete(String(f.id))
      f.error ? p.rej(new RpcError(f.error.code, f.error.message)) : p.res(f.result)
      return
    }
    if (f.method === 'event') {
      const t = f.params?.type
      if (t === 'hub.hello') this.device = f.params.payload?.device ?? ''
      if (t === 'hub.upstream') {
        const on = !!f.params.payload?.online
        if (on && !this.upstream) this.epoch++
        this.upstream = on
      }
    }
    for (const l of this.listeners) l(f)
  }

  /** Suscribe a eventos y peticiones del gateway. Devuelve la función para desuscribir. */
  on(l: Listener) {
    this.listeners.add(l)
    return () => this.listeners.delete(l)
  }

  call<M extends keyof GatewayMethods>(method: M, params: Partial<GatewayMethods[M]['params']> & Record<string, unknown>): Promise<GatewayMethods[M]['result']>
  call(method: `hub.${string}`, params: Record<string, unknown>): Promise<any>
  call(method: string, params: Record<string, unknown>): Promise<any> {
    return new Promise((res, rej) => {
      if (!this.ws || this.socket !== 'open') return rej(new RpcError(-32000, 'sin conexión con el Hub'))
      const id = `c${this.seq++}`
      this.pending.set(id, { res, rej })
      this.ws.send(JSON.stringify({ jsonrpc: '2.0', id, method, params }))
    })
  }
}

export const hub = new Hub()
