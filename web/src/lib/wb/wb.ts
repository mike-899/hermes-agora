// Pizarra: modelo puro (subconjunto de Excalidraw) y API `wb.*`. Sin DOM, para poder probarlo y llamarlo desde el Hub.
export type Kind = 'rectangle' | 'ellipse' | 'line' | 'arrow' | 'text' | 'freedraw'
export type El = {
  id: string
  type: Kind
  x: number
  y: number
  width: number
  height: number
  /** line/arrow/freedraw: puntos relativos a (x,y). */
  points?: [number, number][]
  text?: string
  strokeColor: string
  backgroundColor: string
  strokeWidth: number
}
export type Doc = { type: 'excalidraw'; version: 2; elements: El[] }

const KINDS: Kind[] = ['rectangle', 'ellipse', 'line', 'arrow', 'text', 'freedraw']
let n = 0
const uid = () => `e${Date.now().toString(36)}${(n++).toString(36)}`

export class Board {
  elements: El[] = []

  add(e: Partial<El> & { type: Kind }): El {
    if (!KINDS.includes(e.type)) throw new Error(`tipo desconocido: ${e.type}`)
    const el: El = { id: uid(), x: 0, y: 0, width: 0, height: 0, strokeColor: '#1e1e1e', backgroundColor: 'transparent', strokeWidth: 2, ...e }
    this.elements.push(el)
    return el
  }
  /** wb.add_shape / wb.add_text del MCP. */
  addShape = (type: Exclude<Kind, 'text'>, x: number, y: number, width: number, height: number, o: Partial<El> = {}) => this.add({ ...o, type, x, y, width, height })
  addText = (text: string, x: number, y: number, o: Partial<El> = {}) => this.add({ ...o, type: 'text', text, x, y, width: text.length * 10, height: 20 })
  move(ids: string[], dx: number, dy: number) {
    for (const e of this.elements) if (ids.includes(e.id)) (e.x += dx), (e.y += dy)
  }
  remove(ids: string[]) {
    this.elements = this.elements.filter((e) => !ids.includes(e.id))
  }
  clear() {
    this.elements = []
  }
  /** Cambia el tamaño; line/arrow/lápiz escalan sus puntos. Ignora tamaños degenerados. */
  resize(id: string, width: number, height: number) {
    const e = this.elements.find((x) => x.id === id)
    if (!e || e.type === 'text') return
    if (e.points && e.width && e.height) {
      const sx = width / e.width, sy = height / e.height
      e.points = e.points.map(([px, py]) => [px * sx, py * sy])
    }
    e.width = width
    e.height = height
  }
  setText(id: string, text: string) {
    const e = this.elements.find((x) => x.id === id)
    if (e?.type === 'text') (e.text = text), (e.width = text.length * 10)
  }
  // Deshacer/rehacer por instantáneas JSON (pizarras chicas; shortcut: con miles de elementos conviene guardar diffs).
  private past: string[] = []
  private future: string[] = []
  /** Llamar justo antes de cada cambio del usuario. */
  checkpoint() {
    this.past.push(JSON.stringify(this.elements))
    if (this.past.length > 100) this.past.shift()
    this.future = []
  }
  undo() {
    const p = this.past.pop()
    if (p == null) return false
    this.future.push(JSON.stringify(this.elements))
    this.elements = JSON.parse(p)
    return true
  }
  redo() {
    const f = this.future.pop()
    if (f == null) return false
    this.past.push(JSON.stringify(this.elements))
    this.elements = JSON.parse(f)
    return true
  }
  /** Elemento más alto bajo el punto (tolerancia en unidades de la pizarra). Línea/lápiz: cerca de algún segmento. */
  hit(px: number, py: number, tol = 6): El | null {
    for (let i = this.elements.length - 1; i >= 0; i--) if (hitEl(this.elements[i], px, py, tol)) return this.elements[i]
    return null
  }
  toJSON(): Doc {
    return { type: 'excalidraw', version: 2, elements: this.elements }
  }
  load(src: string | Doc) {
    const d: Doc = typeof src === 'string' ? JSON.parse(src) : src
    if (!Array.isArray(d?.elements)) throw new Error('JSON de pizarra inválido')
    this.elements = []
    for (const e of d.elements) this.add(e as El).id = e.id ?? this.elements.at(-1)!.id
  }
}

const segDist = (px: number, py: number, ax: number, ay: number, bx: number, by: number) => {
  const dx = bx - ax, dy = by - ay
  const t = dx || dy ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy))) : 0
  return Math.hypot(px - ax - t * dx, py - ay - t * dy)
}

export function hitEl(e: El, px: number, py: number, tol: number): boolean {
  if (e.points?.length) {
    const p = e.points
    if (p.length === 1) return Math.hypot(px - e.x - p[0][0], py - e.y - p[0][1]) <= tol
    for (let i = 1; i < p.length; i++) if (segDist(px, py, e.x + p[i - 1][0], e.y + p[i - 1][1], e.x + p[i][0], e.y + p[i][1]) <= tol) return true
    return false
  }
  const x0 = Math.min(e.x, e.x + e.width), x1 = Math.max(e.x, e.x + e.width)
  const y0 = Math.min(e.y, e.y + e.height), y1 = Math.max(e.y, e.y + e.height)
  return px >= x0 - tol && px <= x1 + tol && py >= y0 - tol && py <= y1 + tol
}

/** Benchmark: dibuja N rectángulos/elipses/líneas y mide el tiempo de armar y pintar el SVG. Mídelo en el celular. */
export function bench(n: number, paint: (b: Board) => void): { n: number; buildMs: number; paintMs: number } {
  const b = new Board()
  const t0 = performance.now()
  for (let i = 0; i < n; i++) {
    const x = (i % 100) * 30, y = Math.floor(i / 100) * 30
    if (i % 3 === 0) b.addShape('rectangle', x, y, 24, 24)
    else if (i % 3 === 1) b.addShape('ellipse', x, y, 24, 24)
    else b.add({ type: 'line', x, y, width: 24, height: 24, points: [[0, 0], [24, 24]] })
  }
  const t1 = performance.now()
  paint(b)
  return { n, buildMs: t1 - t0, paintMs: performance.now() - t1 }
}

/** Dibuja un elemento en un contexto 2D (exportar a PNG en el editor de imágenes). */
export function drawEl(c: Pick<CanvasRenderingContext2D, 'beginPath' | 'moveTo' | 'lineTo' | 'stroke' | 'fill' | 'rect' | 'ellipse' | 'fillText' | 'save' | 'restore'> & Record<string, any>, e: El) {
  c.save()
  c.strokeStyle = e.strokeColor
  c.fillStyle = e.backgroundColor
  c.lineWidth = e.strokeWidth
  c.lineCap = c.lineJoin = 'round'
  c.beginPath()
  if (e.type === 'rectangle') c.rect(Math.min(e.x, e.x + e.width), Math.min(e.y, e.y + e.height), Math.abs(e.width), Math.abs(e.height))
  else if (e.type === 'ellipse') c.ellipse(e.x + e.width / 2, e.y + e.height / 2, Math.abs(e.width / 2), Math.abs(e.height / 2), 0, 0, Math.PI * 2)
  else if (e.type === 'text') {
    c.fillStyle = e.strokeColor
    c.font = '16px system-ui, sans-serif'
    c.fillText(e.text ?? '', e.x, e.y + 16)
    return c.restore()
  } else {
    const p = e.points ?? []
    p.forEach(([px, py], i) => (i ? c.lineTo(e.x + px, e.y + py) : c.moveTo(e.x + px, e.y + py)))
    if (e.type === 'arrow' && p.length > 1) {
      const [a, b] = [p.at(-2)!, p.at(-1)!]
      const t = Math.atan2(b[1] - a[1], b[0] - a[0])
      for (const s of [-0.5, 0.5]) (c.moveTo(e.x + b[0], e.y + b[1]), c.lineTo(e.x + b[0] - 12 * Math.cos(t + s), e.y + b[1] - 12 * Math.sin(t + s)))
    }
    return (c.stroke(), c.restore())
  }
  if (e.backgroundColor !== 'transparent') c.fill()
  c.stroke()
  c.restore()
}
