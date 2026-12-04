import MarkdownIt from 'markdown-it'

// html:false → el HTML crudo del modelo se escapa; {@html} solo recibe lo que genera markdown-it.
export const md = new MarkdownIt({ linkify: true, breaks: true, html: false })

// ```widget {json}``` → placeholder; el componente del hilo lo monta (lib/widgets.ts). El JSON va escapado en un atributo.
const fence = md.renderer.rules.fence!
md.renderer.rules.fence = (tokens, idx, opts, env, self) => {
  const t = tokens[idx]
  if (t.info.trim() !== 'widget') return fence(tokens, idx, opts, env, self)
  return `<div class="hw-widget" data-spec="${md.utils.escapeHtml(t.content.trim())}"></div>\n`
}

// `::preview{file="…"}` (directiva de Hermes Desktop para HTML con JS) → placeholder; widgetHost lo monta en un iframe aislado.
const PREVIEW = /^::preview\{file="([^"]+)"\}$/
md.core.ruler.push('hw_preview', (state) => {
  const t = state.tokens
  for (let i = 0; i + 2 < t.length; i++) {
    const m = t[i].type === 'paragraph_open' && t[i + 1].content.trim().match(PREVIEW)
    if (!m) continue
    const h = new state.Token('html_block', '', 0)
    h.content = `<div class="hw-preview" data-file="${md.utils.escapeHtml(m[1])}"></div>\n`
    t.splice(i, 3, h)
  }
})

/** Último corte seguro: fin de un párrafo en blanco fuera de un bloque ``` . Antes de él, el markdown ya no cambia. */
export function stableCut(text: string): number {
  let fence = false
  let cut = 0
  let pos = 0
  for (const line of text.split('\n')) {
    const end = pos + line.length + 1
    if (/^\s*(```|~~~)/.test(line)) fence = !fence
    else if (!fence && line.trim() === '' && end <= text.length) cut = end
    pos = end
  }
  return cut
}

/**
 * Render incremental para streaming: la parte estable se renderiza una vez y se cachea,
 * solo la cola se vuelve a renderizar en cada paso (el spike re-renderizaba todo: cuadrático).
 */
export class StreamRenderer {
  private doneLen = 0
  private doneHtml = ''

  render(text: string): string {
    if (text.length < this.doneLen) this.reset()
    const cut = stableCut(text)
    if (cut > this.doneLen) {
      this.doneHtml += md.render(text.slice(this.doneLen, cut))
      this.doneLen = cut
    }
    return this.doneHtml + md.render(text.slice(this.doneLen))
  }

  reset() {
    this.doneLen = 0
    this.doneHtml = ''
  }
}
