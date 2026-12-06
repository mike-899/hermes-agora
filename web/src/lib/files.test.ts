import { describe, expect, it } from 'vitest'
import { compose, nextN, splitAtts, type Attachment } from './files'

const a = (kind: 'img' | 'file', n: number, path: string): Attachment => ({ kind, n, name: 'x', path })

describe('adjuntos', () => {
  it('numera por clase', () => {
    expect(nextN([], 'img')).toBe(1)
    expect(nextN([a('img', 1, '/a'), a('file', 1, '/b')], 'img')).toBe(2)
    expect(nextN([a('img', 1, '/a'), a('file', 1, '/b')], 'file')).toBe(2)
  })

  it('agrega una línea por adjunto subido, sin marcas en el texto', () => {
    const atts = [a('img', 1, '/p/dump/g/1.png'), a('file', 1, '/p/dump/g/log.txt'), a('img', 2, '')]
    expect(compose('mirá esto', atts)).toBe('mirá esto\n\nimg1: /p/dump/g/1.png\nfile1: /p/dump/g/log.txt')
  })

  it('imagen sin texto y sin adjuntos', () => {
    expect(compose('', [a('img', 1, '/x.png')])).toBe('img1: /x.png')
    expect(compose('hola', [])).toBe('hola')
  })

  it('splitAtts invierte compose', () => {
    const t = compose('hola\nmundo', [a('img', 1, '/p/a b.png'), a('file', 1, '/p/l.txt')])
    expect(splitAtts(t)).toEqual({ text: 'hola\nmundo', atts: [{ kind: 'img', path: '/p/a b.png' }, { kind: 'file', path: '/p/l.txt' }] })
    expect(splitAtts('sin nada')).toEqual({ text: 'sin nada', atts: [] })
  })
})
