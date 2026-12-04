import { describe, expect, it } from 'vitest'
import { md, stableCut, StreamRenderer } from './markdown'

describe('markdown incremental', () => {
  it('no corta dentro de un bloque de código', () => {
    const t = 'hola\n\n```js\na\n\nb\n'
    expect(stableCut(t)).toBe(6)
  })

  it('el resultado por pasos es igual al render completo', () => {
    const full = '# T\n\n- a\n- b\n\n```py\nx = 1\n\ny = 2\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nfin <b>x</b>'
    const r = new StreamRenderer()
    let out = ''
    for (let i = 1; i <= full.length; i += 3) out = r.render(full.slice(0, i))
    out = r.render(full)
    expect(out).toBe(md.render(full))
    expect(out).not.toContain('<b>')
  })
})
