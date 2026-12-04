// Última captura que el agente pidió a un workspace (el Hub la publica en `hub.workspace.image`).
import { hub } from './hub.svelte'

class Workspace {
  shot = $state<{ src: string; tool: string; at: number } | null>(null)
  constructor() {
    hub.on((f) => {
      const p = f.method === 'event' && f.params?.type === 'hub.workspace.image' ? f.params.payload : null
      if (p) this.shot = { src: `data:${p.mime};base64,${p.data}`, tool: p.tool, at: Date.now() }
    })
  }
}
export const workspace = new Workspace()
