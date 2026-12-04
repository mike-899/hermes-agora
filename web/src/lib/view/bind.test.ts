import { describe, expect, it } from 'vitest'
import { resolve, nodes } from './bind'

describe('bind', () => {
  const st = { kpis: [{ v: 3 }], title: 'Ventas' }
  it('resuelve $state y $item, deja los hijos sin resolver', () => {
    expect(resolve('$state.kpis.0.v', st)).toBe(3)
    expect(resolve('$state.kpis', st)).toEqual([{ v: 3 }])
    expect(resolve({ text: '$item.name', children: ['$state.title'] }, st, { name: 'a' })).toEqual({ text: 'a', children: ['$state.title'] })
    expect(resolve('$state.nada.x', st)).toBeUndefined()
    expect(resolve('hola', st)).toBe('hola')
  })
  it('nodes normaliza', () => {
    expect(nodes(null)).toEqual([])
    expect(nodes({ type: 'x' })).toEqual([{ type: 'x' }])
  })
})

import { stripSeed } from '../chat.svelte'
it('stripSeed oculta el contexto', () => {
  expect(stripSeed('[Contexto de la interfaz — x]\nbla\n[/contexto]\n\nhola')).toBe('hola')
  expect(stripSeed('hola')).toBe('hola')
})
