// Acción de Svelte para el contenedor del hilo: monta cada placeholder `.hw-widget` que aparece en el DOM.
// Las definiciones se cachean por proyecto+id y se invalidan con el evento `hub.widget.changed`.
import { hub } from './hub.svelte'
import { parseSpec, renderInto, type WidgetDef, type WidgetTools } from './widgets'
import { download } from './files'
import { views } from './view/views.svelte'

type Opts = { project: string | null; onPrompt: (text: string) => void }

// Solo existe en el shell Tauri de escritorio. El permiso por widget lo aplica widgets.ts (CALLS) y la confirmación, el shell.
const tauri = (globalThis as any).__TAURI_INTERNALS__ as { invoke?: (cmd: string, a: object) => Promise<unknown> } | undefined
const system = (widget: string) => (action: string, args: unknown) =>
  tauri?.invoke ? tauri.invoke('system', { widget, action, args }) : Promise.reject(new Error('hermes.system solo está en la app de escritorio'))

const toolsFor = (project: string, id: string, approved: boolean): WidgetTools => {
  const t: WidgetTools = {
  download,
  secrets: (vars) => hub.call('hub.secrets.submit', { vars }),
  viewGet: () => views.current?.state ?? null,
  viewPatch: async (ops) => {
    if (!views.current) throw new Error('este chat no tiene vista')
    return hub.call('hub.view.patch', { view_id: views.current.view_id, ops })
  },
  mcp: (name, args) => hub.call('hub.mcp.call', { name, args, project, id }),
  storeGet: () => hub.call('hub.widget.store.get', { project, id }),
  storeSet: (key, value) => hub.call('hub.widget.store.set', { project, id, key, value }),
  system: system(id),
  approved,
  approve: async () => {
    await hub.call('hub.widget.approval.set', { project, id, approved: true })
    t.approved = true
  }
  }
  return t
}

const cache = new Map<string, Promise<WidgetDef>>()
const mounted = new Set<HTMLElement>()

hub.on((f) => {
  if (f.method !== 'event' || f.params?.type !== 'hub.widget.changed') return
  const id = f.params.payload?.id
  for (const k of [...cache.keys()]) if (k.endsWith(`:${id}`)) cache.delete(k)
  // Redibuja los que ya están en pantalla con la versión nueva.
  for (const el of mounted) if (el.isConnected) el.removeAttribute('data-mounted')
  remounts.forEach((f) => f())
})

const remounts = new Set<() => void>()

function get(project: string, id: string): Promise<WidgetDef> {
  const k = `${project}:${id}`
  let p = cache.get(k)
  if (!p) {
    p = hub.call('hub.widget.get', { project, id }) as Promise<WidgetDef>
    p.catch(() => cache.delete(k))
    cache.set(k, p)
  }
  return p
}

export function widgetHost(node: HTMLElement, opts: Opts) {
  let current = opts

  const scan = () => {
    for (const el of node.querySelectorAll<HTMLElement>('.hw-widget:not([data-mounted])')) {
      el.setAttribute('data-mounted', '1')
      mounted.add(el)
      const spec = parseSpec(el.dataset.spec ?? '')
      if (!spec) {
        renderInto(el, null, { id: '?' }, current.onPrompt, 'bloque widget con JSON inválido')
        continue
      }
      if (!current.project) {
        renderInto(el, null, spec, current.onPrompt, 'sin proyecto activo')
        continue
      }
      const project = current.project
      get(project, spec.id).then(
        async (def) => {
          const ap = await hub.call('hub.widget.approval.get', { project, id: spec.id }).then((r: any) => !!r.approved, () => false)
          if (el.isConnected) renderInto(el, def, spec, current.onPrompt, undefined, toolsFor(project, spec.id, ap))
        },
        (e) => el.isConnected && renderInto(el, null, spec, current.onPrompt, e.message)
      )
    }
    for (const el of node.querySelectorAll<HTMLElement>('.hw-preview:not([data-mounted])')) {
      el.setAttribute('data-mounted', '1')
      hub.call('hub.preview.get', { file: el.dataset.file ?? '' }).then(
        (r: any) => {
          const f = document.createElement('iframe')
          f.sandbox.add('allow-scripts') // sin allow-same-origin: el HTML del agente no toca la página ni el token
          f.srcdoc = r.html
          f.title = 'Vista previa'
          f.className = 'hw-preview-frame'
          el.replaceChildren(f)
        },
        (e) => (el.textContent = `No se pudo abrir la vista previa: ${e.message}`)
      )
    }
    for (const el of mounted) if (!el.isConnected) mounted.delete(el)
  }

  const obs = new MutationObserver(scan)
  obs.observe(node, { childList: true, subtree: true })
  remounts.add(scan)
  scan()

  return {
    update(o: Opts) {
      if (o.project !== current.project) node.querySelectorAll('.hw-widget').forEach((el) => el.removeAttribute('data-mounted'))
      current = o
      scan()
    },
    destroy() {
      obs.disconnect()
      remounts.delete(scan)
    }
  }
}
