// Tipos de chat custom y la vista del chat abierto (FASE8.md). Se recargan con los eventos del Hub.
import { hub } from '$lib/hub.svelte'
import type { Node } from './bind'

export type ChatType = { id: string; name: string; description: string; chat: 'main' | 'dock' | 'button' }
export type View = { view_id: string; type: string; name: string; chat: ChatType['chat']; layout: Node | Node[] | null; state: unknown }

class Views {
  types = $state<ChatType[]>([])
  /** session_id → {view_id, type} del proyecto activo. */
  bySession = $state<Record<string, { view_id: string; type: string }>>({})
  current = $state<View | null>(null)
  private project: string | null = null
  private sid: string | null = null

  constructor() {
    hub.on((f) => {
      if (f.method !== 'event') return
      const t = f.params?.type
      if (t === 'hub.view.changed' && f.params.payload?.view_id === this.current?.view_id) this.reloadView()
      if (t === 'hub.chattype.changed' && this.project) this.loadProject(this.project)
    })
  }

  async loadProject(project: string) {
    this.project = project
    const [types, map] = await Promise.all([
      hub.call('hub.chattype.list', { project }) as Promise<ChatType[]>,
      hub.call('hub.view.by_project', { project }) as Promise<Record<string, { view_id: string; type: string }>>
    ])
    if (this.project !== project) return
    this.types = types
    this.bySession = map
    if (this.sid) this.open(this.sid)
  }

  /** Abre (o limpia) la vista de una sesión. */
  async open(sid: string | null) {
    this.sid = sid
    const v = sid ? this.bySession[sid] : undefined
    if (!v) return void (this.current = null)
    if (this.current?.view_id !== v.view_id) this.current = null
    await this.reloadView(v.view_id)
  }

  private async reloadView(id = this.current?.view_id) {
    if (!id) return
    const v = (await hub.call('hub.view.get', { view_id: id })) as View
    if (this.sid && this.bySession[this.sid]?.view_id === v.view_id) this.current = v
  }

  /** Crea un chat de un tipo: el Hub arma la sesión con el contexto oculto y la vista. */
  async create(project: string, type: string, extra: Record<string, unknown>): Promise<string> {
    const r = (await hub.call('hub.chat.create', { project, type, ...extra })) as { session_id: string; view_id: string }
    this.bySession = { ...this.bySession, [r.session_id]: { view_id: r.view_id, type } }
    return r.session_id
  }
}

export const views = new Views()
