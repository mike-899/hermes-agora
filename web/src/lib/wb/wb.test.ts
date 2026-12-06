import { describe, expect, it } from 'vitest'
import { Board } from './wb'

describe('pizarra', () => {
  it('añade, selecciona, mueve, borra y serializa', () => {
    const b = new Board()
    const r = b.addShape('rectangle', 0, 0, 10, 10)
    const l = b.add({ type: 'line', x: 100, y: 100, width: 50, height: 0, points: [[0, 0], [50, 0]] })
    expect(b.hit(5, 5)?.id).toBe(r.id)
    expect(b.hit(125, 103)?.id).toBe(l.id)
    expect(b.hit(125, 130)).toBeNull()
    b.move([r.id], 20, 0)
    expect(b.hit(25, 5)?.id).toBe(r.id)
    const copy = new Board()
    copy.load(JSON.stringify(b.toJSON()))
    expect(copy.elements.map((e) => e.id)).toEqual([r.id, l.id])
    b.remove([r.id])
    expect(b.elements.length).toBe(1)
    expect(() => b.add({ type: 'x' as any })).toThrow()
  })

  it('redimensiona, edita texto y deshace/rehace', () => {
    const b = new Board()
    const l = b.add({ type: 'line', x: 0, y: 0, width: 10, height: 10, points: [[0, 0], [10, 10]] })
    const t = b.addText('hola', 0, 0)
    b.checkpoint()
    b.resize(l.id, 20, 40)
    expect(b.elements[0].points).toEqual([[0, 0], [20, 40]])
    b.setText(t.id, 'adiós')
    expect(b.elements[1].text).toBe('adiós')
    expect(b.undo()).toBe(true)
    expect(b.elements[0].width).toBe(10)
    expect(b.redo()).toBe(true)
    expect(b.elements[0].width).toBe(20)
    expect(b.redo()).toBe(false)
  })
})

describe('drawEl (exportar a canvas)', () => {
  it('dibuja cada tipo sin fallar y traza la flecha', async () => {
    const { drawEl, Board } = await import('./wb')
    const calls: string[] = []
    const c: any = new Proxy({}, { get: (_, k: string) => (['save', 'restore', 'beginPath', 'moveTo', 'lineTo', 'stroke', 'fill', 'rect', 'ellipse', 'fillText'].includes(k) ? () => calls.push(k) : undefined), set: () => true })
    const b = new Board()
    b.addShape('rectangle', 0, 0, 5, 5); b.addShape('ellipse', 0, 0, 5, 5); b.addText('x', 0, 0)
    b.add({ type: 'arrow', x: 0, y: 0, width: 9, height: 9, points: [[0, 0], [9, 9]] })
    b.elements.forEach((e) => drawEl(c, e))
    expect(calls.filter((k) => k === 'lineTo').length).toBe(3)
    expect(calls).toContain('fillText')
  })
})
