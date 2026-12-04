import { expect, test } from 'vitest'
import { setupTokens, themeCss } from './theme'

test('themeCss separa las variantes --dark- y descarta valores peligrosos', () => {
  const css = themeCss({ '--accent': '#c33', '--dark-accent': '#f88', '--x': 'red;}body{', 'color': 'red' })
  expect(css).toBe('div.app{--accent:#c33}@media (prefers-color-scheme:dark){div.app{--accent:#f88}}')
})

test('setupTokens: auto agrega variante oscura, dark fija la paleta', () => {
  expect(setupTokens('#2f6f5e', 'auto')['--dark-accent']).toContain('#2f6f5e')
  expect(setupTokens('#ffffff', 'light')['--accent-fg']).toBe('#111')
  expect(setupTokens('#2f6f5e', 'dark')['--bg']).toBe('#161715')
  expect(() => setupTokens('red', 'auto')).toThrow()
})
