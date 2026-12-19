// Árbol de proyectos y chats (projects.tree del gateway) + tema por proyecto (hub.theme.*).
import { uuid } from './uuid'
import { hub } from './hub.svelte'
import { dialog } from './ui/dialog.svelte'
import { models } from './models.svelte'
import type { ProjectTreeNode, ProjectTreeSession } from './gateway-types'

export type Project = ProjectTreeNode & { sessions: ProjectTreeSession[] }

function sessionsOf(p: ProjectTreeNode): ProjectTreeSession[] {
  const seen = new Map<string, ProjectTreeSession>()
  for (const s of p.previewSessions ?? []) seen.set(s.id, s)
  for (const r of p.repos ?? []) for (const g of r.groups ?? []) for (const s of g.sessions ?? []) seen.set(s.id, s)
  return [...seen.values()].filter((s) => !s.archived).sort((a, b) => (b.last_active ?? 0) - (a.last_active ?? 0))
}

class Projects {
  list = $state<Project[]>([])
  activeId = $state<string | null>(null)
  theme = $state<Record<string, string>>({})

  constructor() {
    // El Hub avisa cuando otro cliente (o el agente) cambia el tema.
    hub.on((f) => {
      if (f.method === 'event' && f.params?.type === 'hub.theme.changed' && f.params.payload?.project === this.activeId) this.loadTheme()
    })
  }

  get active() {
    return this.list.find((p) => p.id === this.activeId) ?? null
  }

  async load() {
    const r = await hub.call('projects.tree', {})
    this.list = r.projects.map((p) => ({ ...p, sessions: sessionsOf(p) }))
    // Por defecto Home; un id activo que ya no existe (proyecto borrado) también cae a Home.
    if (!this.list.some((p) => p.id === this.activeId)) this.activeId = (this.list.find((p) => p.isNoProject) ?? this.list[0])?.id ?? null
    await this.loadTheme()
  }

  async select(id: string) {
    this.activeId = id
    await this.loadTheme()
  }

  async loadTheme() {
    const id = this.activeId
    this.theme = id && /^[A-Za-z0-9_-]{1,64}$/.test(id) ? await hub.call('hub.theme.get', { project: id }).catch(() => ({})) : {}
  }

  /** `share = false` (el Home en ~): sin marcador, así Plugin-Agora no lo trata como proyecto compartido. */
  async create(name: string, folder?: string, share = true): Promise<string | undefined> {
    const r: any = await hub.call('projects.create', { name, folders: folder ? [folder] : undefined })
    if (share) await this.mark(r?.project, folder)
    await this.load()
    const id = r?.project?.id ?? r?.id
    if (id) await this.select(id)
    return id
  }

  /** Marcador `.agora/project.yaml` (admin y miembros para Plugin-Agora): el Hub lo escribe a nombre de su persona. */
  private async mark(info: { slug?: string } | undefined, path?: string) {
    if (!info?.slug || !path) return
    const m: any = await hub.call('hub.project.mark', { project: info.slug, path }).catch(() => null)
    if (m?.created === false) dialog.alert(`Esta carpeta ya es el proyecto ${m.project ?? info.slug}${m.admin ? `, admin ${m.admin}` : ''}.`)
  }

  async setTheme(tokens: Record<string, string>) {
    if (!this.activeId) return
    this.theme = await hub.call('hub.theme.set', { project: this.activeId, tokens })
  }

  /** Carpeta del proyecto activo. Sin carpeta el gateway manda los chats a Home: se pide una y se asocia. */
  async requirePath(): Promise<string> {
    const p = this.active
    if (!p) throw new Error('No hay proyecto activo')
    if (p.path) return p.path
    const path = (await dialog.prompt(`"${p.label}" no tiene carpeta y sus chats irían a Home. Ruta en el servidor:`))?.trim()
    if (!path) throw new Error('El proyecto necesita una carpeta')
    const r: any = await hub.call('projects.add_folder', { id: p.id, path, is_primary: true })
    await this.mark(r?.project, path)
    await this.load()
    return this.active?.path ?? path
  }

  async remove(id: string) {
    await hub.call('projects.delete', { id })
    await hub.call('hub.theme.set', { project: id, tokens: {} }).catch(() => {}) // no dejar el tema huérfano
    if (this.activeId === id) this.activeId = null
    await this.load()
  }

  async removeChat(sid: string) {
    // El gateway no tiene session.delete: el Hub lo hace con el CLI de Hermes.
    await hub.call('hub.session.delete', { session_id: sid })
    await this.load()
  }

  /** Crea un chat nuevo en el proyecto activo. Título único: con uno repetido el gateway devuelve la sesión vieja. */
  async newChat(): Promise<string> {
    const cwd = await this.requirePath()
    const r: any = await hub.call('session.create', {
      source: 'gui',
      title: `Chat ${new Date().toLocaleString()} · ${uuid().slice(0, 4)}`,
      cwd,
      cwd_explicit: true,
      ...models.pick
    })
    this.load().catch(() => {}) // de fondo: el chat abre sin esperar la lista
    return r.session_id
  }
}

export const projects = new Projects()
