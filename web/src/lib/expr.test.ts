// Parser de fórmulas de los widgets graficador/diagramador (hub/builtin/expr.js, script suelto que se inyecta en la plantilla).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const hxExpr: (s: string) => (e: Record<string, number>) => number = new Function(readFileSync('../hub/builtin/expr.js', 'utf8') + '; return hxExpr')()

describe('hxExpr', () => {
  const ev = (s: string, e: Record<string, number> = {}) => hxExpr(s)(e)
  it('precedencia, potencia y unarios', () => {
    expect(ev('1+2*3')).toBe(7)
    expect(ev('-2^2')).toBe(-4)
    expect(ev('2^3^2')).toBe(512)
    expect(ev('(1+2)*3 % 5')).toBe(4)
  })
  it('variables, constantes, funciones y producto implícito', () => {
    expect(ev('2x+1', { x: 3 })).toBe(7)
    expect(ev('a*sin(pi/2)', { a: 4 })).toBeCloseTo(4)
    expect(ev('max(1, x, 2)', { x: 5 })).toBe(5)
    expect(ev('x', Object.create({ x: 9 }))).toBe(9) // env heredado
    expect(ev('zzz')).toBeNaN()
    expect(ev('constructor')).toBeNaN() // no filtra el prototipo
  })
  it('rechaza lo que no es una fórmula', () => {
    for (const bad of ['', '1+', 'foo(1)', 'alert(1)', '1 $ 2', '(1', 'x;y'])
      expect(() => ev(bad)).toThrow()
  })
})
