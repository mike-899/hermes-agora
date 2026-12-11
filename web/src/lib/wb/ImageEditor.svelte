<!-- Editor de imágenes mínimo sobre el modelo de la pizarra (Board): dibujar, anotar, recortar y exportar PNG.
     Props: src (URL o data: de la imagen), onsave(blob: Blob) con el PNG resultante, oncancel? opcional. -->
<script lang="ts">
  import { Board, drawEl, type Kind } from './wb'

  let { src, onsave, oncancel }: { src: string; onsave: (png: Blob) => void; oncancel?: () => void } = $props()
  const board = new Board()
  let els = $state(board.elements)
  let tool = $state<'crop' | Exclude<Kind, 'line'>>('freedraw')
  let color = $state('#e5484d')
  let size = $state({ w: 0, h: 0 })
  let crop = $state<{ x: number; y: number; w: number; h: number } | null>(null)
  let img: HTMLImageElement | undefined = $state()
  let svg: SVGSVGElement | undefined = $state()
  let drag: { el?: ReturnType<Board['add']>; x: number; y: number } | null = null
  let error = $state('')
  let typing = $state<{ x: number; y: number; val: string } | null>(null)
  function commitText() {
    if (typing?.val.trim()) (board.checkpoint(), board.addText(typing.val, typing.x, typing.y, { strokeColor: color }), sync())
    typing = null
  }
  const TOOLS = [['freedraw', 'Lápiz'], ['arrow', 'Flecha'], ['rectangle', 'Rectángulo'], ['ellipse', 'Elipse'], ['text', 'Texto'], ['crop', 'Recortar']] as const

  const sync = () => (els = [...board.elements])
  const pt = (e: PointerEvent): [number, number] => {
    const r = svg!.getBoundingClientRect()
    return [((e.clientX - r.left) / r.width) * size.w, ((e.clientY - r.top) / r.height) * size.h]
  }
  function down(e: PointerEvent) {
    const [x, y] = pt(e)
    if (tool === 'text') {
      // prompt() está bloqueado en el shell: el texto se escribe en un campo de la barra
      return void (typing = { x, y, val: '' })
    }
    svg?.setPointerCapture(e.pointerId)
    if (tool === 'crop') return void ((drag = { x, y }), (crop = { x, y, w: 0, h: 0 }))
    board.checkpoint()
    const pts = tool === 'freedraw' || tool === 'arrow' ? { points: [[0, 0]] as [number, number][] } : {}
    drag = { x, y, el: board.add({ type: tool, x, y, strokeColor: color, strokeWidth: Math.max(2, size.w / 300), ...pts }) }
    sync()
  }
  function move(e: PointerEvent) {
    if (!drag) return
    const [x, y] = pt(e)
    const [w, h] = [x - drag.x, y - drag.y]
    if (tool === 'crop') crop = { x: Math.min(drag.x, x), y: Math.min(drag.y, y), w: Math.abs(w), h: Math.abs(h) }
    else if (drag.el) {
      Object.assign(drag.el, { width: w, height: h })
      if (tool === 'freedraw') drag.el.points!.push([w, h])
      else if (tool === 'arrow') drag.el.points = [[0, 0], [w, h]]
      sync()
    }
  }
  const up = () => {
    drag = null
    if (crop && (crop.w < 8 || crop.h < 8)) crop = null
  }
  const undo = () => (board.undo(), sync())

  async function save() {
    if (!img) return
    const r = crop ?? { x: 0, y: 0, w: size.w, h: size.h }
    const cv = document.createElement('canvas')
    cv.width = Math.round(r.w)
    cv.height = Math.round(r.h)
    const c = cv.getContext('2d')!
    c.translate(-r.x, -r.y)
    c.drawImage(img, 0, 0)
    board.elements.forEach((el) => drawEl(c, el))
    cv.toBlob((b) => (b ? onsave(b) : (error = 'No se pudo exportar')), 'image/png')
  }
</script>

<div class="ie">
  <div class="bar">
    {#each TOOLS as [t, label]}<button class:on={tool === t} onclick={() => (tool = t)}>{label}</button>{/each}
    <input type="color" bind:value={color} aria-label="Color" />
    <button onclick={undo}>Deshacer</button>
    {#if crop}<button onclick={() => (crop = null)}>Quitar recorte</button>{/if}
    {#if typing}
      <!-- svelte-ignore a11y_autofocus -->
      <input aria-label="Texto" placeholder="Texto y Enter" autofocus bind:value={typing.val}
        onkeydown={(e) => { e.stopPropagation(); if (e.key === 'Enter') commitText(); else if (e.key === 'Escape') typing = null }}
        onblur={commitText} />
    {/if}
    <span class="grow"></span>
    {#if error}<span class="err">{error}</span>{/if}
    {#if oncancel}<button onclick={oncancel}>Cancelar</button>{/if}
    <button class="primary" onclick={save} disabled={!size.w}>Guardar PNG</button>
  </div>
  <div class="stage">
    <div class="frame" style:aspect-ratio={size.w ? `${size.w} / ${size.h}` : undefined}>
      <img bind:this={img} {src} alt="Imagen a editar" onload={() => img && ((size = { w: img.naturalWidth, h: img.naturalHeight }), (crop = null))} onerror={() => (error = 'No se pudo cargar la imagen')} />
      {#if size.w}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <svg bind:this={svg} viewBox="0 0 {size.w} {size.h}" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
          {#each els as e (e.id)}
            {#if e.type === 'rectangle'}<rect x={Math.min(e.x, e.x + e.width)} y={Math.min(e.y, e.y + e.height)} width={Math.abs(e.width)} height={Math.abs(e.height)} stroke={e.strokeColor} fill="none" stroke-width={e.strokeWidth} />
            {:else if e.type === 'ellipse'}<ellipse cx={e.x + e.width / 2} cy={e.y + e.height / 2} rx={Math.abs(e.width / 2)} ry={Math.abs(e.height / 2)} stroke={e.strokeColor} fill="none" stroke-width={e.strokeWidth} />
            {:else if e.type === 'text'}<text x={e.x} y={e.y + 16} fill={e.strokeColor} font-size="16">{e.text}</text>
            {:else}<path d={(e.points ?? []).map((p, i) => `${i ? 'L' : 'M'}${e.x + p[0]} ${e.y + p[1]}`).join('')} stroke={e.strokeColor} fill="none" stroke-width={e.strokeWidth} stroke-linecap="round" stroke-linejoin="round" />{/if}
          {/each}
          {#if crop}<rect class="crop" x={crop.x} y={crop.y} width={crop.w} height={crop.h} />{/if}
        </svg>
      {/if}
    </div>
  </div>
</div>

<style>
  .ie { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .bar { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; padding: 6px 8px; border-bottom: var(--border-w, 1px) solid var(--line, #ddd); }
  .bar button.on { background: var(--accent, #36f); color: var(--accent-fg, #fff); }
  .bar input[type='color'] { width: 32px; height: 28px; padding: 0; border: 0; background: none; }
  .err { color: var(--danger, #c00); font-size: 12px; }
  .stage { flex: 1; min-height: 0; overflow: auto; display: flex; justify-content: center; align-items: center; padding: 8px; background: var(--surface-2, #eee); }
  .frame { position: relative; max-width: 100%; max-height: 100%; }
  .frame img { display: block; max-width: 100%; max-height: 70vh; user-select: none; }
  .frame svg { position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; cursor: crosshair; }
  .crop { fill: rgb(0 0 0 / 0.15); stroke: var(--accent, #36f); stroke-width: 3; stroke-dasharray: 8 6; vector-effect: non-scaling-stroke; }
</style>
