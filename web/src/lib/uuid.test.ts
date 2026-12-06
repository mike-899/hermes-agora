import { describe, expect, it, vi } from 'vitest'
import { uuid } from './uuid'

describe('uuid', () => {
  it('usa randomUUID si existe', () => {
    expect(uuid()).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/)
  })
  it('cae a getRandomValues sin randomUUID', () => {
    const real = crypto.randomUUID
    vi.stubGlobal('crypto', { getRandomValues: crypto.getRandomValues.bind(crypto) })
    const a = uuid(), b = uuid()
    vi.unstubAllGlobals()
    expect(crypto.randomUUID).toBe(real)
    expect(a).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/)
    expect(a).not.toBe(b)
  })
})
