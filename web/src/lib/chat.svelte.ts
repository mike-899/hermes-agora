// Estado de un chat abierto: hilo, streaming, razonamiento, herramientas, aprobaciones y replay tras reconexión.
import { uuid } from './uuid'
import { mutate } from './models.svelte'
import { hub, type Frame } from './hub.svelte'
import { md, StreamRenderer } from './markdown'
import { cacheGet, cachePut } from './cache'

export type Item =
  | { kind: 'user'; text: string }
  | { kind: 'assistant'; text: string; html: string; streaming: boolean }
  | { kind: 'tool'; id: string; name: string; context: string; done: boolean; error?: boolean }
  | { kind: 'note'; text: string }

export type Approval = { request_id: string; command?: string; description?: string; choices: string[]; tool_name?: string }

export type ServerRequest = { id: string; method: 'clarify' | 'secret'; params: any }

function textOf(m: any): string {
  if (typeof m.content === 'string') return m.content
  if (Array.isArray(m.content)) return m.content.map((c: any) => c?.text ?? '').join('')
  return m.text ?? ''
}

export class Chat {
  items = $state<Item[]>([])
  running = $state(false)
  reasoning = $state('')
  status = $state('')
  model = $state('')
  title = $state('')
  approval = $state<Approval | null>(null)
  requests = $state<ServerRequest[]>([])
  usage = $state<Record<string, any>>({})
  info = $state<Record<string, any>>({}) // tools, skills, mcp_servers… de la sesión (barra de contexto)
  mode = $state('')
  effort = $state('')
  error = $state('')
  loading = $state(true)

  private lastSeq = 0
  private replayEpoch: string | undefined
  private cur: Extract<Item, { kind: 'assistant' }> | null = null
  private renderer = new StreamRenderer()
  private paintTimer: ReturnType<typeof setTimeout> | null = null
  private off: () => void
  private seenEpoch = -1
  private mine = false // el turno en curso lo mandó este dispositivo

  constructor(public sid: string) {
    this.off = hub.on((f) => this.onFrame(f))
    // Pinta ya lo último que se vio de este chat; sync() lo reconcilia con el Hub (session.resume no admite «desde»: reemplaza).
    cacheGet<Item>(sid).then((c) => {
      if (c.length && this.loading && !this.items.length) {
        this.items = c
        this.loading = false
      }
    })
  }

  private cacheTimer: ReturnType<typeof setTimeout> | null = null
  private saveCache() {
    if (this.cacheTimer) clearTimeout(this.cacheTimer)
    this.cacheTimer = setTimeout(() => {
      this.cacheTimer = null
      cachePut(this.sid, this.items.filter((i) => (i.kind === 'user' || i.kind === 'assistant') && !(i.kind === 'assistant' && i.streaming)))
    }, 500)
  }

  dispose() {
    this.off()
    if (this.paintTimer) clearTimeout(this.paintTimer)
    if (this.cacheTimer) clearTimeout(this.cacheTimer)
  }

  /** Abre la sesión (o resincroniza tras reconectar). Idempotente por época de conexión. */
  async sync() {
    if (!hub.ready || this.seenEpoch === hub.epoch) return
    const first = this.seenEpoch === -1
    this.seenEpoch = hub.epoch
    try {
      const r: any = await hub.call('session.resume', { session_id: this.sid, source: 'gui' })
      this.model = r.info?.model ?? ''
      this.title = r.info?.title ?? ''
      this.setInfo(r.info)
      this.running = !!r.running
      if (first || !this.lastSeq) {
        this.items = this.fromHistory(r.messages ?? [])
      }
      // Replay: lo que pasó mientras no estábamos (deltas, herramientas, aprobaciones abiertas).
      const ev: any = await hub.call('session.events.since', { session_id: this.sid, last_seen: this.lastSeq, replay_epoch: this.replayEpoch })
      if (ev.epoch !== this.replayEpoch && this.replayEpoch !== undefined && ev.truncated) {
        // Se perdió parte del buffer: el historial es la verdad.
        this.items = this.fromHistory(r.messages ?? [])
      }
      this.replayEpoch = ev.epoch
      if (!first) for (const e of ev.events ?? []) this.onEvent(e.type, e.payload ?? {}, e.seq)
      else {
        // Primera carga con turno en curso: el historial no trae la respuesta parcial; se reaplican los eventos
        // posteriores al último message.complete (texto en curso, herramientas abiertas).
        const evs: any[] = ev.events ?? []
        if (this.running) for (const e of evs.slice(evs.map((x) => x.type).lastIndexOf('message.complete') + 1)) this.onEvent(e.type, e.payload ?? {}, e.seq)
        this.lastSeq = ev.latest_seq ?? this.lastSeq
      }
      const opens: any[] = ev.open_requests ?? r.open_requests ?? []
      const open = opens.find((o) => o.method === 'approval')
      if (open) this.approval = { request_id: open.id ?? open.request_id, ...open.params }
      for (const o of opens) if (o.method === 'clarify' || o.method === 'secret') this.addRequest(String(o.id), o.method, o.params ?? {})
    } catch (e: any) {
      this.error = e.message
      this.seenEpoch = -1 // reintentar en el próximo sync, no solo al reconectar
    } finally {
      this.loading = false
      this.saveCache()
    }
  }

  /** Turno mandado desde otro dispositivo: el gateway no emite el mensaje del usuario, se trae del historial
   *  y se conserva lo que ya llegó en vivo después (respuesta en curso). */
  private async pullRemote() {
    const keep = this.items.length
    try {
      const r: any = await hub.call('session.resume', { session_id: this.sid, source: 'gui' })
      this.items = [...this.fromHistory(r.messages ?? [], false), ...this.items.slice(keep)]
      this.saveCache()
    } catch {}
  }

  private fromHistory(messages: any[], reset = true): Item[] {
    if (reset) {
      this.cur = null
      this.renderer.reset()
    }
    return messages
      .filter((m) => m.role === 'user' || m.role === 'assistant')
      .map((m): Item => {
        const t = textOf(m)
        return m.role === 'user' ? { kind: 'user', text: stripSeed(t) } : { kind: 'assistant', text: t, html: md.render(t), streaming: false }
      })
      .filter((i) => (i.kind !== 'assistant' && i.kind !== 'user') || i.text.trim())
  }

  private onFrame(f: Frame) {
    const p = f.params ?? {}
    if (p.session_id && p.session_id !== this.sid) return
    if (f.method === 'event') return this.onEvent(p.type, p.payload ?? {}, p.seq)
    if ((f.method === 'clarify' || f.method === 'secret') && f.id != null) return this.addRequest(String(f.id), f.method, p)
    if (f.method === 'approval' && f.id != null) this.approval = { request_id: String(f.id), ...p, choices: p.choices ?? ['once', 'deny'] }
  }

  private addRequest(id: string, method: 'clarify' | 'secret', params: any) {
    if (!this.requests.some((r) => r.id === id)) this.requests.push({ id, method, params })
  }

  private setInfo(i: any) {
    if (!i) return
    if (i.usage) this.usage = i.usage
    for (const k of ['tools', 'skills', 'mcp_servers', 'system_prompt', 'cwd']) if (k in i) this.info[k] = i[k]
    if (i.reasoning_effort) this.effort = String(i.reasoning_effort)
    if ('approval_mode' in i) this.mode = i.yolo ? 'yolo' : String(i.approval_mode || '')
  }

  /** Cambia el esfuerzo de razonamiento de este chat (session.mutate 'reasoning'). */
  async setEffort(effort: string) {
    await mutate(this.sid, 'reasoning', { effort })
    try { localStorage.setItem(`agora-effort-${this.sid}`, effort) } catch {}
    this.effort = effort
  }

  /** Responde un clarify/secret con un frame JSON-RPC del mismo id. El valor de un secreto no se guarda ni se loguea. */
  answerRequest(id: string, result: unknown) {
    hub.respond(id, result)
    this.requests = this.requests.filter((r) => r.id !== id)
  }

  private onEvent(type: string, p: any, seq?: number) {
    if (typeof seq === 'number') {
      if (seq <= this.lastSeq) return // ya visto (replay solapado con eventos en vivo)
      this.lastSeq = seq
    }
    switch (type) {
      case 'message.start':
        this.startAssistant()
        break
      case 'message.delta':
        if (!p.text) break
        if (!this.cur) this.startAssistant()
        this.cur!.text += p.text
        this.reasoning = ''
        this.paint()
        break
      case 'message.complete': {
        const full = typeof p.text === 'string' ? p.text : ''
        if (!this.cur && full) this.startAssistant()
        if (this.cur) {
          this.cur.text = full || this.cur.text
          this.cur.html = md.render(this.cur.text)
          this.cur.streaming = false
        }
        this.cur = null
        this.running = false
        this.mine = false
        this.saveCache()
        this.reasoning = ''
        this.status = ''
        if (p.usage) this.usage = p.usage
        break
      }
      case 'turn.start':
        this.running = true
        if (!this.mine) this.pullRemote()
        break
      case 'turn.error':
        this.running = false
        if (this.cur) this.cur.streaming = false
        this.cur = null
        this.mine = false
        this.reasoning = ''
        this.status = ''
        this.items.push({ kind: 'note', text: '⚠ ' + (p.message ?? p.error ?? 'error en el turno') })
        break
      case 'reasoning.delta':
      case 'thinking.delta':
        this.reasoning = (this.reasoning + (p.text ?? '')).slice(-600)
        break
      case 'status.update':
        this.status = p.text ?? p.status ?? ''
        break
      case 'tool.start':
        this.cur = null
        this.items.push({ kind: 'tool', id: p.tool_id ?? p.id ?? '', name: p.name ?? '?', context: p.context ?? '', done: false })
        break
      case 'tool.complete': {
        const id = p.tool_id ?? p.id
        const t = this.items.findLast((i) => i.kind === 'tool' && (!id || i.id === id) && !i.done)
        if (t && t.kind === 'tool') {
          t.done = true
          t.error = !!p.error
        }
        break
      }
      case 'session.info':
        if (p.model) this.model = p.model
        if (p.title) this.title = p.title
        if (typeof p.running === 'boolean') this.running = p.running
        this.setInfo(p)
        break
      case 'session.usage':
        if (p.usage) this.usage = p.usage
        break
      case 'request.cancel':
        this.requests = this.requests.filter((r) => r.id !== p.id)
        if (p.method === 'approval') this.approval = null
        break
      case 'session.title':
        this.title = p.title ?? this.title
        break
      case 'approval.cancelled':
        this.approval = null
        break
    }
  }

  private startAssistant() {
    this.renderer.reset()
    this.items.push({ kind: 'assistant', text: '', html: '', streaming: true })
    this.cur = this.items[this.items.length - 1] as any
  }

  // setTimeout y no requestAnimationFrame: rAF no corre con la pestaña oculta (celular en segundo plano).
  private paint() {
    if (this.paintTimer) return
    this.paintTimer = setTimeout(() => {
      this.paintTimer = null
      if (this.cur) this.cur.html = this.renderer.render(this.cur.text)
    }, 33)
  }

  async send(text: string): Promise<boolean> {
    const t = text.trim()
    if (!t) return false
    if (stripSeed(t).trim()) this.items.push({ kind: 'user', text: t }) // un mensaje solo de contexto no se muestra
    this.running = true
    this.mine = true
    this.error = ''
    try {
      // Si hay un turno en curso, el gateway lo encola.
      await hub.call('prompt.submit', { session_id: this.sid, text: t, submission_id: uuid() })
      return true
    } catch (e: any) {
      this.running = false
      this.mine = false
      this.items.push({ kind: 'note', text: '⚠ ' + e.message })
      return false
    }
  }

  async interrupt() {
    await hub.call('session.interrupt', { session_id: this.sid }).catch(() => {})
  }

  async answer(choice: string) {
    const a = this.approval
    if (!a) return
    this.approval = null
    await hub.call('approval.respond', { session_id: this.sid, request_id: a.request_id, choice }).catch((e) => {
      this.approval = a
      this.error = e.message
    })
  }
}

/** Oculta el contexto que el Hub antepone al primer mensaje de un chat custom (FASE8.md). */
export const stripSeed = (t: string) => t.replace(/^\[Contexto de la interfaz[\s\S]*?\[\/contexto\]\n*/, '')
