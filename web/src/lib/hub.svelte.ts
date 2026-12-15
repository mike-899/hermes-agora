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

const TOKEN_KEY = 'agora-hub-token'

// Puente nativo de Android (SharedPreferences): sobrevive a lo que pierda el WebView. En escritorio y navegador: localStorage + cookie de respaldo.
type Native = { get(k: string): string; set(k: string, v: string): void }
const native = (): Native | undefined => (globalThis as { HermesNative?: Native }).HermesNative
const COOKIE = new RegExp(`(?:^|; )${TOKEN_KEY}=([^;]*)`)

function readToken(): string {
  let t = ''
  try { t = native()?.get(TOKEN_KEY) ?? '' } catch {}
  try { t ||= localStorage.getItem(TOKEN_KEY) ?? '' } catch {}
  try { t ||= decodeURIComponent(document.cookie.match(COOKIE)?.[1] ?? '') } catch {}
  return t
}

function writeToken(t: string) {
  try { native()?.set(TOKEN_KEY, t) } catch {}
  try { t ? localStorage.setItem(TOKEN_KEY, t) : localStorage.removeItem(TOKEN_KEY) } catch {}
  try { document.cookie = `${TOKEN_KEY}=${encodeURIComponent(t)}; max-age=${t ? 31536000 : 0}; path=/; SameSite=Strict` } catch {}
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
  /** El Hub respondió pero rechazó el token (distinto de una red caída): hay que volver a emparejar. */
  authFailed = $state(false)

  private ws: WebSocket | null = null
  private seq = 1
  private pending = new Map<string, { res: (v: any) => void; rej: (e: Error) => void }>()
  private listeners = new Set<Listener>()
  private retry = 0
  private closing = false
  private lastRx = 0
  private beat: ReturnType<typeof setInterval> | undefined

  get ready() {
    return this.socket === 'open' && this.upstream
  }

  login(token: string) {
    this.token = token.trim()
    this.authFailed = false
    writeToken(this.token)
    try { sessionStorage.setItem('agora-relogin', '1') } catch {} // la web ofrece el setup al volver a entrar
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
    this.authFailed = false
    this.token = ''
    writeToken('')
  }

  resetRetry() {
    this.retry = 0
  }

  connect() {
    if (!this.token || this.ws) return
    this.closing = false
    this.socket = 'connecting'
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    const ws = new WebSocket(`${proto}://${location.host}/ws`, ['hub-v1', `hub-token.${this.token}`])
    this.ws = ws
    let opened = false
    ws.onopen = () => {
      opened = true
      this.socket = 'open'
      this.retry = 0
      this.lastRx = Date.now()
      clearInterval(this.beat)
      this.beat = setInterval(() => this.heartbeat(ws), 10000)
    }
    ws.onclose = () => {
      if (this.ws !== ws) return
      clearInterval(this.beat)
      this.ws = null
      this.socket = 'off'
      this.upstream = false
      for (const p of this.pending.values()) p.rej(new RpcError(-32000, 'conexión cerrada'))
      this.pending.clear()
      if (this.closing || !this.token) return
      const again = () => setTimeout(() => this.connect(), Math.min(1000 * 2 ** this.retry++, 15000))
      // Nunca abrió pero el servidor (que sirve esta misma web) contesta: el Hub rechazó el token.
      if (opened) return void again()
      fetch('/', { method: 'HEAD', cache: 'no-store' }).then(
        (r) => (r.ok ? (this.authFailed = true) : again()),
        again
      )
    }
    ws.onmessage = (m) => {
      this.lastRx = Date.now()
      for (const line of String(m.data).split('\n')) if (line) this.onFrame(JSON.parse(line))
    }
  }

  /** Corte de red sin cierre del socket: si no llega nada, se pregunta; sin respuesta en 10 s se da por caído. */
  private heartbeat(ws: WebSocket) {
    if (ws !== this.ws || ws.readyState !== WebSocket.OPEN) return
    if (Date.now() - this.lastRx > 25000) {
      ws.close()
      ws.onclose?.(new CloseEvent('close')) // el close real de un enlace muerto tarda minutos
    } else if (Date.now() - this.lastRx > 12000) {
      ws.send(JSON.stringify({ jsonrpc: '2.0', id: `p${this.seq++}`, method: 'hub.ping', params: {} }))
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

// Al volver a la app o recuperar red, reconectar ya en vez de esperar el retardo creciente.
if (typeof window !== 'undefined') {
  const wake = () => {
    if (document.visibilityState !== 'hidden' && hub.token && hub.socket === 'off') {
      hub.resetRetry()
      hub.connect()
    }
  }
  window.addEventListener('online', wake)
  document.addEventListener('visibilitychange', wake)
}
