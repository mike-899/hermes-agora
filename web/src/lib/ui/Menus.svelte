<script lang="ts">
  // Menús de la app (PLAN §5): configuración (solo lectura), cron y plugins, alimentados por métodos del gateway.
  import { hub } from '../hub.svelte'

  let { onclose }: { onclose: () => void } = $props()
  type Tab = 'config' | 'cron' | 'plugins'
  let tab = $state<Tab>('cron')
  let sections = $state<{ title: string; rows?: string[][] }[]>([])
  let jobs = $state<any[]>([])
  let plugins = $state<any[]>([])
  let error = $state('')
  let busy = $state(false)

  async function load() {
    error = ''
    try {
      if (tab === 'config') sections = (await hub.call('config.show', {})).sections ?? []
      else if (tab === 'cron') jobs = (await hub.call('cron.manage', { action: 'list', include_disabled: true })).jobs ?? []
      else plugins = (await hub.call('plugins.list', {})).plugins ?? []
    } catch (e: any) { error = e.message }
  }
  async function act(fn: () => Promise<unknown>) {
    busy = true
    try { await fn() } catch (e: any) { error = e.message }
    busy = false
    load()
  }
  const cron = (action: string, j: any) => act(() => hub.call('cron.manage', { action: action as any, name: j.job_id }))
  const toggle = (p: any) => act(() => hub.call('plugins.manage', { action: 'toggle', key: p.key ?? p.name, enable: !p.enabled }))
  $effect(() => { tab; load() })
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<button class="backdrop modal-bd" aria-label="Cerrar" onclick={onclose}></button>
<div class="modal" role="dialog" aria-modal="true" aria-label="Menús">
  <div class="row">
    {#each [['cron', 'Cron'], ['plugins', 'Plugins'], ['config', 'Configuración']] as [t, l]}
      <button class={tab === t ? 'primary' : 'ghost'} onclick={() => (tab = t as Tab)}>{l}</button>
    {/each}
    <span class="spacer"></span>
    <button class="ghost" onclick={onclose}>Cerrar</button>
  </div>
  {#if error}<p class="err">{error}</p>{/if}
  {#if tab === 'cron'}
    {#each jobs as j (j.job_id)}
      <div class="row">
        <span><b>{j.name || j.job_id}</b> <code>{j.schedule}</code> <small class="muted">{j.enabled === false ? 'pausado' : `próxima: ${j.next_run_at ?? '—'}`}{j.last_status ? ` · última: ${j.last_status}` : ''}</small></span>
        <span class="spacer"></span>
        <button class="ghost" disabled={busy} onclick={() => cron(j.enabled === false ? 'resume' : 'pause', j)}>{j.enabled === false ? 'Reanudar' : 'Pausar'}</button>
        <button class="ghost" disabled={busy} onclick={() => confirm(`¿Borrar ${j.name || j.job_id}?`) && cron('remove', j)}>Borrar</button>
      </div>
    {:else}<p class="muted">Sin tareas programadas. Pedile al agente que cree una.</p>{/each}
  {:else if tab === 'plugins'}
    {#each plugins as p (p.key ?? p.name)}
      <div class="row">
        <span><b>{p.name}</b> <small class="muted">{p.version} · {p.tools ?? 0} herramientas</small>{#if p.error}<small class="err"> {p.error}</small>{/if}</span>
        <span class="spacer"></span>
        <button class="ghost" disabled={busy} onclick={() => toggle(p)}>{p.enabled ? 'Desactivar' : 'Activar'}</button>
      </div>
    {:else}<p class="muted">Sin plugins.</p>{/each}
  {:else}
    {#each sections as s}
      <p class="label">{s.title}</p>
      <dl>{#each s.rows ?? [] as [k, v]}<div><dt>{k}</dt><dd class="mono">{v}</dd></div>{/each}</dl>
    {/each}
  {/if}
</div>
