// Temas por proyecto: tokens CSS → hoja de estilo, y los tokens que genera el setup guiado.
// Un token `--dark-<x>` pisa a `--<x>` solo con prefers-color-scheme: dark (ver app.css).
const KEY = /^--[a-z0-9-]{1,60}$/i
const BAD = /[{};<]/

const URL_OK = /^(data:image\/(png|jpeg|webp|gif)|\/(?!\/))/i

/** Misma regla que ui::css_check del Hub: sin imports/scripts/recursos externos y llaves balanceadas. '' si no pasa. */
export function safeCss(css: unknown): string {
  if (typeof css !== 'string' || css.length > 32768) return ''
  if (/@import|@charset|@font-face|expression\(|javascript:|-moz-binding|behavior:|<|\\|\/\*|image-set\(|src\(/i.test(css.replace(/\s+/g, ''))) return ''
  for (const m of css.replace(/\s+/g, '').matchAll(/url\(["']?/gi)) if (!URL_OK.test(css.replace(/\s+/g, '').slice(m.index! + m[0].length))) return ''
  let d = 0
  for (const c of css) if ((d += c === '{' ? 1 : c === '}' ? -1 : 0) < 0) return ''
  return d ? '' : css
}

/** Extras `$css/$layout/$bg` del tema (project_set_style) → CSS. El css del proyecto va anidado bajo `sel`, así no escapa de la app. */
function extrasCss(t: Record<string, any>, sel: string): string {
  const out: string[] = []
  const l = t.$layout ?? {}
  if (l.left === false) out.push(`${sel} aside.left{display:none}`)
  if (l.right === false) out.push(`${sel} aside.right{display:none}`)
  if (l.header === false) out.push(`${sel} header{display:none}`)
  const img = t.$bg?.image
  if (typeof img === 'string' && safeCss(`a{background:url(${img})}`) && !/["')\\\s]/.test(img)) {
    const size = ['cover', 'contain', 'auto'].includes(t.$bg.size) ? t.$bg.size : 'cover'
    out.push(`${sel}{background-image:url("${img}");background-size:${size};background-position:center${t.$bg.fixed ? ';background-attachment:fixed' : ''}}`)
  }
  const css = safeCss(t.$css)
  if (css) out.push(`${sel}{${css}}`)
  return out.join('')
}

export function themeCss(tokens: Record<string, any>, sel = 'div.app'): string {
  const base: string[] = []
  const dark: string[] = []
  for (const [k, v] of Object.entries(tokens)) {
    if (!KEY.test(k) || typeof v !== 'string' || BAD.test(v)) continue
    const m = k.match(/^--dark-(.+)$/)
    ;(m ? dark : base).push(`${m ? '--' + m[1] : k}:${v}`)
  }
  return `${sel}{${base.join(';')}}` + (dark.length ? `@media (prefers-color-scheme:dark){${sel}{${dark.join(';')}}}` : '') + extrasCss(tokens, sel)
}

export type Scheme = 'auto' | 'light' | 'dark'

const LIGHT = { '--bg': '#f5f2ec', '--surface': '#fbf9f5', '--surface-2': '#ede8df', '--fg': '#1f1d1a', '--muted': '#6b655c', '--line': '#ddd6ca', '--code-bg': '#efeae1' }
const DARK = { '--bg': '#161715', '--surface': '#1d1f1c', '--surface-2': '#262925', '--fg': '#e9e6df', '--muted': '#9a958b', '--line': '#33362f', '--code-bg': '#121311' }

/** Texto sobre el color de acento: oscuro si el acento es claro. */
export function contrastFg(hex: string): string {
  const n = parseInt(hex.slice(1), 16)
  const lin = (c: number) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
  const l = 0.2126 * lin((n >> 16) & 255) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255)
  return l > 0.35 ? '#111' : '#fff'
}

/** Tokens del setup guiado: `auto` sigue al sistema (acento claro por variante `--dark-`); light/dark fijan la paleta. */
export function setupTokens(accent: string, scheme: Scheme): Record<string, string> {
  if (!/^#[0-9a-f]{6}$/i.test(accent)) throw new Error('color inválido')
  const lighter = `color-mix(in oklab, ${accent} 60%, white)`
  if (scheme === 'auto') return { '--accent': accent, '--accent-fg': contrastFg(accent), '--dark-accent': lighter, '--dark-accent-fg': '#111' }
  return scheme === 'dark'
    ? { ...DARK, '--accent': lighter, '--accent-fg': '#111' }
    : { ...LIGHT, '--accent': accent, '--accent-fg': contrastFg(accent) }
}
