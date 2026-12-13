// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { applyAppearance, parseAppearance } from './appearance'

describe('appearance', () => {
  it('ignora valores inválidos', () => {
    expect(parseAppearance('{"theme":"neon","size":99}')).toEqual({ theme: 'system', size: 14 })
    expect(parseAppearance(null)).toEqual({ theme: 'system', size: 14 })
    expect(parseAppearance('{"theme":"dark","size":18}')).toEqual({ theme: 'dark', size: 18 })
  })
  it('aplica tema y tamaño al elemento raíz', () => {
    const el = document.createElement('html')
    applyAppearance({ theme: 'dark', size: 16 }, el)
    expect(el.getAttribute('data-theme')).toBe('dark')
    expect(el.style.getPropertyValue('--text-size')).toBe('16px')
    applyAppearance({ theme: 'system', size: 16 }, el)
    expect(el.hasAttribute('data-theme')).toBe(false)
  })
})
