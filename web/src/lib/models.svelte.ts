// Modelo elegido en la página: se usa para los chats nuevos y se puede cambiar en el chat abierto.
import { uuid } from './uuid'
import { hub } from './hub.svelte'

export type Pick = { model: string; provider: string }
const KEY = 'hermes-model'
const DEFAULT: Pick = { model: 'claude-haiku-5-5', provider: 'anthropic' }

function stored(): Pick {
  try {
    const p = JSON.parse(localStorage.getItem(KEY) ?? '')
    if (p?.model && p?.provider) return p
  } catch {}
  return DEFAULT
}

class Models {
  pick = $state<Pick>(stored())
  options = $state<Pick[]>([])

  async load() {
    const r: any = await hub.call('model.options', {})
    this.options = (r.providers ?? [])
      .filter((p: any) => p.authenticated !== false)
      .flatMap((p: any) => (p.models ?? []).map((model: string) => ({ model, provider: p.slug })))
  }

  /** Cambia el modelo por defecto y, si hay un chat abierto, también el de ese chat. */
  async choose(p: Pick, sid?: string) {
    this.pick = p
    try { localStorage.setItem(KEY, JSON.stringify(p)) } catch {}
    if (!sid) return
    await mutate(sid, 'model', p)
  }
}

export const models = new Models()

/** session.mutate con la generación al día; si el chat recién se creó (stale_generation) se refresca y se reintenta una vez. */
export async function mutate(sid: string, operation: string, payload: unknown) {
  for (let i = 0; ; i++) {
    const s: any = await hub.call('session.resume', { session_id: sid, source: 'gui' })
    try {
      // session.mutate no está en los tipos generados (el esquema no lo publica).
      return await (hub.call as any)('session.mutate', {
        session_id: sid, operation, request_id: uuid(),
        expected_revision: s.revision, expected_generation: s.execution_generation, payload
      })
    } catch (e: any) {
      if (!/stale_/.test(e?.message ?? '')) throw e
      if (i) throw new Error('Todavía estoy preparando el chat, probá de nuevo')
    }
  }
}
