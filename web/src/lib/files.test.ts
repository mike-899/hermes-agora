import { describe, expect, it } from 'vitest'
import { compose, nextN, token, type Attachment } from './files'

const a = (kind: 'img' | 'file', n: number, path: string): Attachment => ({ kind, n, name: 'x', path })

describe('adjuntos', () => {
  it('numera por clase', () => {
    expect(nextN([], 'img')).toBe(1)
    expect(nextN([a('img', 1, '/a'), a('file', 1, '/b')], 'img')).toBe(2)
    expect(nextN([a('img', 1, '/a'), a('file', 1, '/b')], 'file')).toBe(2)
  })

  it('agrega una línea por referencia que sigue en el texto', () => {
    const atts = [a('img', 1, '/p/dump/g/1.png'), a('img', 2, '/p/dump/g/2.png'), a('file', 1, '/p/dump/g/log.txt')]
    const t = `Esta parte ${token(atts[0])} está mal y ${token(atts[2])} lo explica`
    expect(compose(t, atts)).toBe(`${t}\n\nimg1: /p/dump/g/1.png\nfile1: /p/dump/g/log.txt`) // img 2 se borró del texto → no se manda
  })

  it('sin referencias deja el texto igual', () => {
    expect(compose('hola', [a('img', 1, '/x')])).toBe('hola')
  })
})
