// Temas por proyecto: tokens CSS → hoja de estilo, y los tokens que genera el setup guiado.
// Un token `--dark-<x>` pisa a `--<x>` solo con prefers-color-scheme: dark (ver app.css).
const KEY = /^--[a-z0-9-]{1,60}$/i
const BAD = /[{};<]/

export function themeCss(tokens: Record<string, string>, sel = 'div.app'): string {
  const base: string[] = []
  const dark: string[] = []
  for (const [k, v] of Object.entries(tokens)) {
    if (!KEY.test(k) || typeof v !== 'string' || BAD.test(v)) continue
    const m = k.match(/^--dark-(.+)$/)
    ;(m ? dark : base).push(`${m ? '--' + m[1] : k}:${v}`)
  }
  return `${sel}{${base.join(';')}}` + (dark.length ? `@media (prefers-color-scheme:dark){${sel}{${dark.join(';')}}}` : '')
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
