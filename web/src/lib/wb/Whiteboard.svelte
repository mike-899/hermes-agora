<!-- Pizarra SVG propia. Pointer events (ratón, lápiz y táctil), rueda/pellizco para zoom, pan con herramienta mano o 2 dedos.
     Con `project` se carga/guarda en el Hub (hub.wb.get/set) y se recarga con hub.wb.changed (lo que dibuja el agente por MCP wb_*). -->
<script lang="ts">
  import { Board, bench, type El, type Kind } from './wb'
  import { hub } from '$lib/hub.svelte'
  import { onMount } from 'svelte'

  let { board = new Board(), project = '' }: { board?: Board; project?: string } = $props()
  let els = $state<El[]>([])
  let tool = $state<'select' | 'hand' | Kind>('select')
  let sel = $state<string[]>([])
  let v = $state({ x: 0, y: 0, k: 1 })
  let result = $state('')
  let svg: SVGSVGElement
  const tools = ['select', 'hand', 'rectangle', 'ellipse', 'line', 'arrow', 'freedraw', 'text'] as const

  const sync = () => (els = [...board.elements])
  let saveT: ReturnType<typeof setTimeout> | undefined
  let saving = false
  const persist = () => {
    if (!project) return
    clearTimeout(saveT)
    saveT = setTimeout(async () => {
      saving = true
      try { await hub.call('hub.wb.set', { project, doc: board.toJSON() }) } catch (e) { result = `no se guardó: ${(e as Error).message}` }
      setTimeout(() => (saving = false), 300)
    }, 400)
  }
  /** Cambio del usuario: punto de deshacer + sync + guardado. */
  const edit = (f: () => void) => (board.checkpoint(), f(), sync(), persist())
  async function reload() {
    if (!project) return sync()
    try { board.load((await hub.call('hub.wb.get', { project })) as any) } catch (e) { result = `no se cargó: ${(e as Error).message}` }
    sync()
  }
  onMount(() => {
    reload()
    return hub.on((f) => {
      if (f.method === 'event' && f.params?.type === 'hub.wb.changed' && f.params.payload?.project === project && !saving) reload()
    })
  })
  const pt = (e: PointerEvent) => {
    const r = svg.getBoundingClientRect()
    return [(e.clientX - r.left - v.x) / v.k, (e.clientY - r.top - v.y) / v.k] as const
  }

  const ptrs = new Map<number, [number, number]>()
  let drag: { mode: 'move' | 'pan' | 'draw' | 'resize'; el?: El; last: readonly [number, number]; start: readonly [number, number] } | null = null
  let pinch = 0

  function down(e: PointerEvent) {
    svg.setPointerCapture(e.pointerId)
    ptrs.set(e.pointerId, [e.clientX, e.clientY])
    if (ptrs.size === 2) {
      drag = null // dos dedos: pellizco/pan, cancela lo que se dibujaba
      pinch = 0
      return
    }
    const p = pt(e)
    if (e.target instanceof Element && e.target.hasAttribute('data-handle') && sel[0]) {
      board.checkpoint()
      drag = { mode: 'resize', last: p, start: p }
      return
    }
    if (tool === 'hand') drag = { mode: 'pan', last: [e.clientX, e.clientY], start: p }
    else if (tool === 'select') {
      const h = board.hit(...p, 8 / v.k)
      sel = h ? [h.id] : []
      if (h) (board.checkpoint(), (drag = { mode: 'move', last: p, start: p }))
      else drag = { mode: 'pan', last: [e.clientX, e.clientY], start: p }
    } else if (tool === 'text') {
      const t = prompt('Texto')
      if (t) edit(() => board.addText(t, ...p))
    } else {
      board.checkpoint()
      const el = board.add({ type: tool, x: p[0], y: p[1], ...(tool === 'freedraw' || tool === 'line' || tool === 'arrow' ? { points: [[0, 0]] as [number, number][] } : {}) })
      drag = { mode: 'draw', el, last: p, start: p }
      sync()
    }
  }

  function moveP(e: PointerEvent) {
    const prev = ptrs.get(e.pointerId)
    if (!prev) return
    ptrs.set(e.pointerId, [e.clientX, e.clientY])
    if (ptrs.size === 2) {
      const [a, b] = [...ptrs.values()]
      const d = Math.hypot(a[0] - b[0], a[1] - b[1])
      const dx = (e.clientX - prev[0]) / 2, dy = (e.clientY - prev[1]) / 2
      v = { ...v, x: v.x + dx, y: v.y + dy }
      if (pinch) zoom(d / pinch, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
      pinch = d
      return
    }
    if (!drag) return
    if (drag.mode === 'pan') {
      v = { ...v, x: v.x + e.clientX - drag.last[0], y: v.y + e.clientY - drag.last[1] }
      drag.last = [e.clientX, e.clientY]
    } else if (drag.mode === 'resize') {
      const p = pt(e)
      const el = board.elements.find((x) => x.id === sel[0])
      if (el) board.resize(el.id, el.width + p[0] - drag.last[0], el.height + p[1] - drag.last[1])
      drag.last = p
      sync()
    } else if (drag.mode === 'move') {
      const p = pt(e)
      board.move(sel, p[0] - drag.last[0], p[1] - drag.last[1])
      drag.last = p
      sync()
    } else if (drag.el) {
      const p = pt(e)
      const el = drag.el
      el.width = p[0] - drag.start[0]
      el.height = p[1] - drag.start[1]
      if (el.type === 'freedraw') el.points!.push([el.width, el.height])
      else if (el.points) el.points = [[0, 0], [el.width, el.height]]
      sync()
    }
  }

  function up(e: PointerEvent) {
    ptrs.delete(e.pointerId)
    if (ptrs.size < 2) pinch = 0
    if (drag && drag.mode !== 'pan') persist()
    drag = null
  }

  function zoom(f: number, cx: number, cy: number) {
    const r = svg.getBoundingClientRect()
    const k = Math.min(8, Math.max(0.1, v.k * f))
    const g = k / v.k
    v = { k, x: cx - r.left - (cx - r.left - v.x) * g, y: cy - r.top - (cy - r.top - v.y) * g }
  }
  const wheel = (e: WheelEvent) => (e.preventDefault(), zoom(Math.exp(-e.deltaY * 0.0015), e.clientX, e.clientY))

  function key(e: KeyboardEvent) {
    if (e.target instanceof HTMLElement && /INPUT|TEXTAREA/.test(e.target.tagName)) return
    if ((e.key === 'Delete' || e.key === 'Backspace') && sel.length) (edit(() => board.remove(sel)), (sel = []))
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') (e.preventDefault(), (e.shiftKey ? board.redo() : board.undo()), sync(), persist())
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') (e.preventDefault(), board.redo(), sync(), persist())
  }

  function dbl(e: MouseEvent) {
    const h = board.hit(...((r) => [(e.clientX - r.left - v.x) / v.k, (e.clientY - r.top - v.y) / v.k] as const)(svg.getBoundingClientRect()), 8 / v.k)
    if (h?.type !== 'text') return
    const t = prompt('Texto', h.text)
    if (t) edit(() => board.setText(h.id, t))
  }
  const selEl = $derived(els.find((x) => x.id === sel[0]))
  const d = (e: El) => (e.points ?? []).map((p, i) => `${i ? 'L' : 'M'}${e.x + p[0]} ${e.y + p[1]}`).join('')
  const save = () => {
    const a = document.createElement('a')
    a.href = URL.createObjectURL(new Blob([JSON.stringify(board.toJSON())], { type: 'application/json' }))
    a.download = 'pizarra.excalidraw'
    a.click()
  }
  async function open(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0]
    if (f) {
      const t = await f.text()
      edit(() => board.load(t))
    }
  }
  function runBench(n: number) {
    // Cuenta hasta el siguiente frame pintado: es lo que se siente en pantalla.
    const r = bench(n, (b) => ((board.elements = b.elements), sync()))
    const t = performance.now()
    requestAnimationFrame(() => (result = `${r.n} elementos: armar ${r.buildMs.toFixed(0)} ms, hasta el frame ${(r.paintMs + performance.now() - t).toFixed(0)} ms`))
  }
</script>

<svelte:window onkeydown={key} />
<div class="wb">
  <div class="bar">
    {#each tools as t}<button class:on={tool === t} onclick={() => (tool = t)}>{t}</button>{/each}
    <button onclick={save}>guardar</button>
    <label>abrir<input type="file" accept=".json,.excalidraw" onchange={open} hidden /></label>
    <button onclick={() => runBench(500)}>bench 500</button>
    <button onclick={() => runBench(2000)}>bench 2000</button>
    <button onclick={() => (board.undo(), sync(), persist())}>deshacer</button>
    <button onclick={() => (board.redo(), sync(), persist())}>rehacer</button>
    <button onclick={() => edit(() => board.clear())}>limpiar</button>
    <span>{result}</span>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <svg bind:this={svg} onpointerdown={down} onpointermove={moveP} onpointerup={up} onpointercancel={up} onwheel={wheel} ondblclick={dbl}>
    <g transform="translate({v.x} {v.y}) scale({v.k})">
      {#each els as e (e.id)}
        {@const s = sel.includes(e.id) ? 'var(--accent, #36f)' : e.strokeColor}
        {#if e.type === 'rectangle'}
          <rect x={Math.min(e.x, e.x + e.width)} y={Math.min(e.y, e.y + e.height)} width={Math.abs(e.width)} height={Math.abs(e.height)} stroke={s} fill={e.backgroundColor} stroke-width={e.strokeWidth} />
        {:else if e.type === 'ellipse'}
          <ellipse cx={e.x + e.width / 2} cy={e.y + e.height / 2} rx={Math.abs(e.width / 2)} ry={Math.abs(e.height / 2)} stroke={s} fill={e.backgroundColor} stroke-width={e.strokeWidth} />
        {:else if e.type === 'text'}
          <text x={e.x} y={e.y + 16} fill={s} font-size="16">{e.text}</text>
        {:else}
          <path d={d(e)} stroke={s} fill="none" stroke-width={e.strokeWidth} stroke-linecap="round" marker-end={e.type === 'arrow' ? 'url(#hd)' : undefined} />
        {/if}
      {/each}
      {#if selEl && selEl.type !== 'text'}
        <rect data-handle x={selEl.x + selEl.width - 6 / v.k} y={selEl.y + selEl.height - 6 / v.k} width={12 / v.k} height={12 / v.k} fill="var(--accent, #36f)" style="cursor:nwse-resize" />
      {/if}
    </g>
    <defs><marker id="hd" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto"><path d="M0 0L8 4L0 8" fill="none" stroke="context-stroke" /></marker></defs>
  </svg>
</div>

<style>
  .wb { display: flex; flex-direction: column; height: 100%; }
  .bar { display: flex; gap: 4px; flex-wrap: wrap; padding: 4px; align-items: center; }
  .on { outline: 2px solid var(--accent, #36f); }
  svg { flex: 1; width: 100%; touch-action: none; background: var(--surface, #fff); }
</style>
