// Apariencia por dispositivo (localStorage): tema claro/oscuro/sistema y tamaño de texto.
export type Appearance = { theme: 'system' | 'light' | 'dark'; size: number }
const KEY = 'agora-appearance'
export const SIZES = [12, 14, 16, 18]

export function parseAppearance(raw: string | null): Appearance {
  try {
    const a = JSON.parse(raw ?? '')
    return { theme: ['light', 'dark'].includes(a?.theme) ? a.theme : 'system', size: SIZES.includes(a?.size) ? a.size : 14 }
  } catch { return { theme: 'system', size: 14 } }
}

export function loadAppearance(): Appearance {
  try { return parseAppearance(localStorage.getItem(KEY)) } catch { return parseAppearance(null) }
}

export function applyAppearance(a: Appearance, root: HTMLElement = document.documentElement) {
  if (a.theme === 'system') root.removeAttribute('data-theme'); else root.setAttribute('data-theme', a.theme)
  root.style.setProperty('--text-size', `${a.size}px`)
}

export function saveAppearance(a: Appearance) {
  try { localStorage.setItem(KEY, JSON.stringify(a)) } catch {}
  applyAppearance(a)
}
