import { describe, expect, it } from 'vitest'
import { stripSeed } from './chat.svelte'

describe('stripSeed', () => {
  it('un mensaje solo de contexto queda vacío (no se muestra)', () => {
    expect(stripSeed('[Contexto de la interfaz — arranque del setup]\nHola\n[/contexto]').trim()).toBe('')
    expect(stripSeed('[Contexto de la interfaz]\nx\n[/contexto]\nHola')).toBe('Hola')
  })
})
