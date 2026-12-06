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

test('extras del tema: css anidado, layout, fondo; rechaza css peligroso', () => {
  const css = themeCss({ '$css': '.msg{color:red}', '$layout': { left: false, header: false }, '$bg': { image: '/files/bg.png', fixed: true } })
  expect(css).toContain('div.app{.msg{color:red}}')
  expect(css).toContain('div.app aside.left{display:none}')
  expect(css).toContain('div.app header{display:none}')
  expect(css).toContain('url("/files/bg.png")')
  for (const bad of ['@import "x";', 'a{background:url(https://x.io/a.png)}', '} body{x:y} a{', 'a{background:url(//x.io/a)}']) {
    expect(themeCss({ '$css': bad })).not.toContain(bad)
  }
  expect(themeCss({ '$bg': { image: 'https://x.io/a.png' } })).not.toContain('x.io')
})
