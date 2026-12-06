import { describe, expect, it } from 'vitest'
import { cacheGet, cachePut, trim } from './cache'

describe('caché de conversaciones', () => {
  it('recorta a los últimos mensajes', () => {
    expect(trim(Array.from({ length: 250 }, (_, i) => i))[0]).toBe(50)
  })
  it('sin IndexedDB degrada a vacío sin lanzar', async () => {
    await cachePut('x', [{ a: 1 }])
    expect(await cacheGet('x')).toEqual([])
  })
})
