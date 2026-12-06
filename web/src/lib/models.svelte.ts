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
    const s: any = await hub.call('session.resume', { session_id: sid, source: 'gui' })
    // session.mutate no está en los tipos generados (el esquema no lo publica).
    await (hub.call as any)('session.mutate', {
      session_id: sid, operation: 'model', request_id: uuid(),
      expected_revision: s.revision, expected_generation: s.execution_generation, payload: p
    })
  }
}

export const models = new Models()
