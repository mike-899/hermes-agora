// Bots: perfiles de Hermes con chat permanente (PLAN §17). Personales (todos los proyectos) o de un proyecto.
import { hub } from './hub.svelte'

export type Bot = { name: string; title: string; description?: string; color?: string; model?: string; scope: 'personal' | 'project'; project?: string }
export type NewBot = { name: string; title: string; soul: string; scope: Bot['scope']; model?: string; provider?: string }

class Bots {
  list = $state<Bot[]>([])
  /** Sesiones que son un Bot Chat (en esta pestaña): ahí /new compacta. */
  sids = $state(new Set<string>())

  async load(project: string) {
    const r = (await hub.call('hub.bot.list', { project })) as { bots: Bot[] }
    this.list = r.bots
  }

  async create(project: string, b: NewBot) {
    await hub.call('hub.bot.create', { ...b, description: b.title, project: b.scope === 'project' ? project : undefined })
    await this.load(project)
  }

  /** Abre (arrancando su gateway si hace falta) el Bot Chat y devuelve la sesión. */
  async chat(name: string): Promise<string> {
    const r = (await hub.call('hub.bot.chat', { name })) as { session_id: string }
    this.sids = new Set(this.sids).add(r.session_id)
    return r.session_id
  }
}

export const bots = new Bots()
