<script lang="ts">
  import { trap } from './focus'
  // Nuevo proyecto: solo nombre y carpeta. El resto (idea, estética, organización) lo guía el agente de setup.
  import { projects } from '../projects.svelte'

  let { onclose, ondone }: { onclose: () => void; ondone: () => void } = $props()

  let name = $state('')
  let folder = $state('')
  let busy = $state(false)
  let error = $state('')

  async function finish(e: Event) {
    e.preventDefault()
    if (busy) return
    busy = true
    error = ''
    try {
      if (!(await projects.create(name.trim(), folder.trim()))) throw new Error('el gateway no devolvió el proyecto')
      ondone()
    } catch (err: any) {
      error = err.message
      busy = false
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<button class="backdrop modal-bd" aria-label="Cerrar" onclick={onclose}></button>
<div class="modal" use:trap role="dialog" aria-modal="true" aria-label="Nuevo proyecto">
<form onsubmit={finish}>
  <p class="label">Nuevo proyecto</p>
  <label>Nombre
    <input bind:value={name} placeholder="inari" required />
  </label>
  <label>Carpeta <small class="muted">(ruta en el servidor)</small>
    <input bind:value={folder} placeholder="/home/…/proyecto" required />
  </label>
  <p class="muted">Un agente de setup te va a entrevistar para armar el proyecto.</p>
  {#if error}<p class="err">{error}</p>{/if}
  <div class="row">
    <button type="button" class="ghost" onclick={onclose}>Cancelar</button>
    <button class="primary" disabled={busy || !name.trim()}>{busy ? 'Creando…' : 'Crear y empezar'}</button>
  </div>
</form>
</div>

<style>
  .modal { position: fixed; z-index: 41; top: 50%; left: 50%; transform: translate(-50%, -50%); width: min(440px, calc(100% - 32px)); display: grid; gap: 12px; padding: 20px; background: var(--bg); border: 1px solid var(--line); border-radius: var(--radius-lg); box-shadow: var(--shadow); }
  .modal :global(.label) { margin: 0; }
  label { display: grid; gap: 6px; font-weight: 500; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; justify-content: flex-end; }
  form { display: grid; gap: 12px; }
  p { margin: 0; }
  .err { color: var(--danger); }
</style>
