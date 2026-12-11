<script lang="ts">
  import { trap } from './focus'
  // Nuevo bot: un agente adicional con nombre, personalidad (SOUL.md) y alcance.
  import { bots } from '../bots.svelte'
  import { models } from '../models.svelte'
  import { projects } from '../projects.svelte'

  let { onclose, ondone }: { onclose: () => void; ondone: (name: string) => void } = $props()

  let name = $state('')
  let title = $state('')
  let soul = $state('')
  let scope = $state<'personal' | 'project'>('project')
  let busy = $state(false)
  let error = $state('')
  const valid = $derived(/^[A-Za-z0-9_][A-Za-z0-9_-]{0,31}$/.test(name.trim()))

  async function finish(e: Event) {
    e.preventDefault()
    if (busy || !projects.activeId) return
    busy = true
    error = ''
    try {
      await bots.create(projects.activeId, { name: name.trim(), title: title.trim() || name.trim(), soul: soul.trim(), scope, ...models.pick })
      ondone(name.trim())
    } catch (err: any) {
      error = err.message
      busy = false
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<button class="backdrop modal-bd" aria-label="Cerrar" onclick={onclose}></button>
<div class="modal" use:trap role="dialog" aria-modal="true" aria-label="Nuevo bot">
  <form onsubmit={finish}>
    <p class="label">Nuevo bot</p>
    <label>Nombre <small class="muted">(letras, números, - o _)</small>
      <input bind:value={name} placeholder="revisor" required />
    </label>
    <label>Título
      <input bind:value={title} placeholder="Revisor de código" />
    </label>
    <label>Personalidad <small class="muted">(su alma, opcional)</small>
      <textarea bind:value={soul} rows="4" placeholder="Sos un revisor estricto pero amable…"></textarea>
    </label>
    <label>Alcance
      <select bind:value={scope}>
        <option value="project">Solo este proyecto (usa su memoria y su carpeta)</option>
        <option value="personal">Personal (en todos mis proyectos)</option>
      </select>
    </label>
    <p class="muted">Usa el modelo elegido ahora ({models.pick.model}).</p>
    {#if error}<p class="err">{error}</p>{/if}
    <div class="row">
      <button type="button" class="ghost" onclick={onclose}>Cancelar</button>
      <button class="primary" disabled={busy || !valid}>{busy ? 'Creando…' : 'Crear bot'}</button>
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
