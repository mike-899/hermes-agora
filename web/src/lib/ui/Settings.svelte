<script lang="ts">
  import { untrack } from 'svelte'
  import { trap } from './focus'
  // Configuración: secciones a la izquierda (arriba en pantallas angostas). Todo lo que escribe pasa por métodos `hub.settings.*`
  // del Hub, que valida claves y valores; lo de solo lectura (config.show) y cron/plugins siguen por el gateway.
  import { hub } from '../hub.svelte'
  import { updater } from '../update.svelte'
  import { dialog } from './dialog.svelte'
  import { models } from '../models.svelte'
  import { SIZES, loadAppearance, saveAppearance, type Appearance } from '../appearance'

  let { onclose }: { onclose: () => void } = $props()
  const RELEASES = 'https://github.com/mike-899/hermes-agora/releases'
  type Sec = 'assistant' | 'behavior' | 'memory' | 'devices' | 'projects' | 'users' | 'whatsapp' | 'cron' | 'plugins' | 'appearance' | 'reset' | 'about'
  let sec = $state<Sec>('assistant')
  let me = $state<any>(null)
  let error = $state('')
  let note = $state('')
  let busy = $state(false)

  const call = (m: string, p: Record<string, unknown> = {}) => hub.call(`hub.settings.${m}`, p)
  /** Corre una acción; muestra el error o el aviso y deja de estar ocupado. */
  async function act<T>(fn: () => Promise<T>, ok = ''): Promise<T | undefined> {
    busy = true; error = ''; note = ''
    try { const r = await fn(); note = ok; return r } catch (e: any) { error = e.message } finally { busy = false }
  }

  // Asistente / comportamiento
  let name = $state(''), soul = $state('')
  let vals = $state<Record<string, string | null>>({})
  const setKey = (key: string, value: unknown, ok = 'Guardado') => act(async () => { await call('set', { key, value }); if (key in vals) vals[key] = String(value) }, ok)
  // Memoria
  let mem = $state<any>(null)
  // Dispositivos
  let devices = $state<{ name: string; created: number }[]>([])
  let newDevice = $state(''), paired = $state<{ name: string; url: string; qr?: string } | null>(null)
  // Proyectos
  let projs = $state<any[]>([]), members = $state<Record<string, string[]>>({}), addTo = $state<Record<string, string>>({})
  // Usuarios (anfitrión)
  let users = $state<string[]>([]), newUser = $state('')
  // WhatsApp (anfitrión): chats pendientes y asignados; cada chat nuevo es un Bot distinto
  let wa = $state<{ pending: any[]; routes: any[] }>({ pending: [], routes: [] }), people = $state<string[]>([]), pick = $state<Record<string, string>>({})
  // Cron / plugins / config de solo lectura
  let jobs = $state<any[]>([]), plugins = $state<any[]>([]), sections = $state<{ title: string; rows?: string[][] }[]>([])
  let look = $state<Appearance>(loadAppearance())

  const NAV: [Sec, string][] = [['assistant', 'Asistente'], ['behavior', 'Comportamiento'], ['memory', 'Memoria'], ['devices', 'Dispositivos'], ['projects', 'Proyectos'], ['users', 'Usuarios'], ['whatsapp', 'WhatsApp'], ['cron', 'Tareas'], ['plugins', 'Plugins'], ['appearance', 'Apariencia'], ['reset', 'Empezar de cero'], ['about', 'Acerca de']]
  const nav = $derived(NAV.filter(([s]) => (s !== 'users' && s !== 'whatsapp') || me?.host))

  async function load() {
    error = ''; note = ''
    try {
      if (!me) me = await call('get')
      if (sec === 'assistant' || sec === 'behavior') { name = me.assistant.name; soul = me.assistant.soul; vals = { ...me.values }; if (!models.options.length) models.load().catch(() => {}) }
      else if (sec === 'memory') mem = await call('memory')
      else if (sec === 'devices') devices = (await call('devices')).devices
      else if (sec === 'projects') {
        projs = (await call('projects')).projects
        for (const p of projs) members[p.slug] = (await call('members', { project: p.slug }).catch(() => ({ members: [] }))).members
      } else if (sec === 'users') users = (await call('users')).users
      else if (sec === 'whatsapp') { wa = await hub.call('hub.whatsapp.list', {}); projs = (await call('projects')).projects; people = (await call('users')).users.filter((u: string) => u !== me.person && u !== 'commons') }
      else if (sec === 'cron') jobs = (await hub.call('cron.manage', { action: 'list', include_disabled: true })).jobs ?? []
      else if (sec === 'plugins') plugins = (await hub.call('plugins.list', {})).plugins ?? []
      else if (sec === 'about') sections = (await hub.call('config.show', {})).sections ?? []
    } catch (e: any) { error = e.message }
  }
  $effect(() => { sec; untrack(load) }) // solo al cambiar de sección: load() lee `me` y no debe re-dispararse

  const pair = () => act(async () => { paired = await call('pair', { name: newDevice.trim() }); newDevice = ''; devices = (await call('devices')).devices })
  const revoke = async (d: string) => (await dialog.confirm(`¿Quitar el acceso de «${d}»? Ese dispositivo deja de funcionar.`)) && act(async () => { await call('revoke', { name: d }); devices = (await call('devices')).devices })
  const member = (slug: string, op: 'add' | 'remove', person: string) => act(async () => { await call('member', { project: slug, op, person }); members[slug] = (await call('members', { project: slug })).members; addTo[slug] = '' }, op === 'add' ? 'Miembro sumado' : 'Miembro quitado')
  const addUser = () => act(async () => { await call('user.add', { name: newUser.trim() }); newUser = ''; users = (await call('users')).users }, 'Persona creada')
  async function removeUser(u: string) {
    if (!(await dialog.confirm(`Se borra a ${u} con TODO su home (memoria local, claves, archivos). No se puede deshacer.`))) return
    const typed = await dialog.prompt(`Escribí «${u}» para confirmar`)
    if (typed !== u) return void (error = 'Cancelado: el nombre no coincide')
    await act(async () => { await call('user.remove', { name: u, confirm: typed }); users = (await call('users')).users }, 'Persona borrada')
  }
  // pick[chat] = 'person' (tu asistente) o el slug de un proyecto
  const assign = (chat: string) => act(async () => {
    const t = pick[chat], isP = t === 'person' || t.startsWith('p:'), r = await hub.call('hub.whatsapp.assign', { chat_id: chat, kind: isP ? 'person' : 'project', target: t === 'person' ? me.person : t.replace(/^p:/, '') })
    wa = await hub.call('hub.whatsapp.list', {})
    if (r.restart_gateway) note = 'Asignado. Reiniciá el gateway de Hermes para que empiece a atender este chat.'
  })
  const unassign = async (c: any) => (await dialog.confirm(`¿Dejar de atender «${c.name}»?`)) && act(async () => { await hub.call('hub.whatsapp.unassign', { chat_id: c.chat_id }); wa = await hub.call('hub.whatsapp.list', {}) }, 'Chat desasignado. Reiniciá el gateway para aplicarlo.')
  const cron = (action: string, j: any) => act(async () => { await hub.call('cron.manage', { action: action as any, name: j.job_id }); await load() })
  const toggle = (p: any) => act(async () => { await hub.call('plugins.manage', { action: 'toggle', key: p.key ?? p.name, enable: !p.enabled }); await load() })
  const look_ = (patch: Partial<Appearance>) => { look = { ...look, ...patch }; saveAppearance(look) }
  const check = () => { if (updater.native) { updater.check(); note = 'Buscando actualizaciones… si hay una, aparece arriba de tu nombre, abajo a la izquierda.' } else note = 'En el navegador siempre ves la última versión.' }
  // Reset
  let backup = $state(true), typed = $state('')
  async function reset() {
    if (!(await dialog.confirm(backup ? 'Se guarda un backup y después se borra todo. ¿Seguir?' : 'Se borra todo SIN backup. No se puede deshacer. ¿Seguir?'))) return
    const r: any = await act(() => call('reset', { backup, confirm: typed }))
    if (!r) return
    await dialog.alert(r.output.trim())
    try { localStorage.clear() } catch {}
    setTimeout(() => location.reload(), 4000) // el Hub se reinicia a los 3 s
  }
  const when = (t: number) => new Date(t * 1000).toLocaleDateString()
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<button class="backdrop modal-bd" aria-label="Cerrar" onclick={onclose}></button>
<div class="modal" use:trap role="dialog" aria-modal="true" aria-label="Configuración">
  <nav aria-label="Secciones">
    {#each nav as [s, l]}<button class={sec === s ? 'primary' : 'ghost'} aria-current={sec === s} onclick={() => (sec = s)}>{l}</button>{/each}
  </nav>
  <section>
    <div class="row"><h2>{NAV.find(([s]) => s === sec)?.[1]}</h2><span class="spacer"></span><button class="ghost" onclick={onclose}>Cerrar</button></div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#if note}<p class="muted" role="status">{note}</p>{/if}

    {#if sec === 'assistant'}
      <label>Nombre <input bind:value={name} maxlength="40" placeholder="Asistente" /></label>
      <button class="primary fit" disabled={busy} onclick={() => setKey('assistant.name', name)}>Guardar nombre</button>
      <label>Alma <small class="muted">(cómo piensa y habla tu asistente; se aplica en los chats nuevos)</small>
        <textarea bind:value={soul} rows="8" maxlength="20000" placeholder="Sos un asistente cercano y directo…"></textarea>
      </label>
      <button class="primary fit" disabled={busy} onclick={() => setKey('assistant.soul', soul)}>Guardar alma</button>
      <label>Modelo por defecto
        <input list="model-list" value={vals['model.default'] ?? ''} onchange={(e) => setKey('model.default', e.currentTarget.value)} placeholder="claude-sonnet-5-5" />
        <datalist id="model-list">{#each models.options as o}<option value={o.model}></option>{/each}</datalist>
      </label>
      <label>Esfuerzo de razonamiento
        <select value={vals['agent.reasoning_effort'] ?? ''} onchange={(e) => setKey('agent.reasoning_effort', e.currentTarget.value)}>
          <option value="" disabled>Sin definir</option>
          {#each ['none', 'minimal', 'low', 'medium', 'high', 'xhigh'] as v}<option value={v}>{v}</option>{/each}
        </select>
      </label>
    {:else if sec === 'behavior'}
      <label>Aprobaciones de comandos
        <select value={vals['approvals.mode'] ?? ''} onchange={(e) => setKey('approvals.mode', e.currentTarget.value)}>
          <option value="" disabled>Sin definir</option>
          <option value="manual">Preguntar siempre</option><option value="smart">Inteligente (pregunta solo lo riesgoso)</option><option value="off">Desactivado</option>
        </select>
      </label>
      {#if vals['approvals.mode'] === 'off'}<p class="warn">Con las aprobaciones desactivadas el asistente ejecuta comandos sin pedirte permiso.</p>{/if}
      <label>Límite de pasos por turno
        <input type="number" min="1" max="500" value={vals['agent.max_turns'] ?? ''} onchange={(e) => setKey('agent.max_turns', e.currentTarget.value)} />
      </label>
      <p class="muted">Idioma y tono: se definen en el alma del asistente.</p>
    {:else if sec === 'memory'}
      <p>Hindsight (memoria): <b class={mem?.hindsight ? 'ok' : 'err'}>{mem ? (mem.hindsight ? 'activo' : 'no responde') : '…'}</b></p>
      <p class="muted">Propuestas pendientes de los proyectos donde sos admin: pendiente. El plugin todavía no expone la cola por el Hub; verificá o rechazá desde el chat con tu asistente.</p>
    {:else if sec === 'devices'}
      {#each devices as d (d.name)}
        <div class="row"><span><b>{d.name}</b> <small class="muted">desde {when(d.created)}{d.name === me?.device ? ' · este dispositivo' : ''}</small></span><span class="spacer"></span>
          <button class="ghost" disabled={busy} onclick={() => revoke(d.name)}>Revocar</button></div>
      {:else}<p class="muted">Sin dispositivos.</p>{/each}
      <form class="row" onsubmit={(e) => { e.preventDefault(); pair() }}>
        <input bind:value={newDevice} placeholder="Nombre del dispositivo nuevo" maxlength="64" aria-label="Nombre del dispositivo nuevo" />
        <button class="primary" disabled={busy || !newDevice.trim()}>Emparejar</button>
      </form>
      {#if paired}
        <p>Escaneá el QR desde «{paired.name}» o abrí el enlace (se muestra una sola vez):</p>
        <!-- SVG que arma el Hub (solo rects), no texto de usuario -->
        {#if paired.qr}<div class="qr">{@html paired.qr}</div>{/if}
        <code class="url">{paired.url}</code>
        <button class="ghost fit" onclick={() => navigator.clipboard?.writeText(paired!.url)}>Copiar enlace</button>
      {/if}
    {:else if sec === 'projects'}
      {#each projs as p (p.slug)}
        <div class="card"><b>{p.slug}</b> <small class="muted">admin: {p.admin}</small>
          <div class="row">{#each members[p.slug] ?? [] as m}<span class="chip">{m}{#if p.isAdmin && m !== p.admin}<button class="ghost" aria-label={`Quitar a ${m}`} disabled={busy} onclick={() => member(p.slug, 'remove', m)}>×</button>{/if}</span>{/each}</div>
          {#if p.isAdmin}<form class="row" onsubmit={(e) => { e.preventDefault(); member(p.slug, 'add', (addTo[p.slug] ?? '').trim()) }}>
            <input bind:value={addTo[p.slug]} placeholder="Persona a sumar" aria-label={`Persona a sumar a ${p.slug}`} /><button class="ghost" disabled={busy || !addTo[p.slug]?.trim()}>Sumar</button></form>{/if}
        </div>
      {:else}<p class="muted">Sin proyectos.</p>{/each}
    {:else if sec === 'users'}
      {#each users as u (u)}
        <div class="row"><b>{u}</b><span class="spacer"></span>{#if u !== me?.person && u !== 'commons'}<button class="ghost" disabled={busy} onclick={() => removeUser(u)}>Borrar</button>{/if}</div>
      {/each}
      <form class="row" onsubmit={(e) => { e.preventDefault(); addUser() }}>
        <input bind:value={newUser} placeholder="Nombre (minúsculas)" maxlength="32" aria-label="Nombre de la persona nueva" />
        <button class="primary" disabled={busy || !/^[a-z][a-z0-9_-]{0,31}$/.test(newUser)}>{busy ? 'Creando… (puede tardar minutos)' : 'Crear persona'}</button>
      </form>
    {:else if sec === 'whatsapp'}
      <p class="muted">Cada chat o grupo que le escriba al número vinculado aparece acá. Asignalo a tu asistente o a un proyecto: se crea un Bot propio para ese chat. Mientras no esté asignado, solo responde que todavía no está habilitado.</p>
      {#each wa.pending as c (c.chat_id)}
        <div class="card"><b>{c.name}</b> <small class="muted">{c.group ? 'grupo' : 'chat directo'} · {c.n} mensaje{c.n === 1 ? '' : 's'}</small>
          {#if c.text}<small class="muted">«{c.text}»</small>{/if}
          <form class="row" onsubmit={(e) => { e.preventDefault(); assign(c.chat_id) }}>
            <select bind:value={pick[c.chat_id]} aria-label={`Asignar ${c.name}`}>
              <option value={undefined}>Asignar a…</option>
              <option value="person">Bot de Persona: {me?.person}</option>
              {#each people as u (u)}<option value={`p:${u}`}>Bot de Persona: {u}</option>{/each}
              {#each projs as p (p.slug)}<option value={p.slug}>Bot de Proyecto: {p.slug}</option>{/each}
            </select>
            <button class="primary" disabled={busy || !pick[c.chat_id]}>Asignar</button></form>
        </div>
      {:else}<p class="muted">Sin chats pendientes.</p>{/each}
      {#if wa.routes.length}<p class="label">Asignados</p>{/if}
      {#each wa.routes as c (c.chat_id)}
        <div class="row"><span><b>{c.name}</b> <small class="muted">{c.kind === 'project' ? `proyecto ${c.target}` : `persona ${c.target}`} · bot {c.profile}</small></span><span class="spacer"></span>
          <button class="ghost" disabled={busy} onclick={() => unassign(c)}>Quitar</button></div>
      {/each}
    {:else if sec === 'cron'}
      {#each jobs as j (j.job_id)}
        <div class="row"><span><b>{j.name || j.job_id}</b> <code>{j.schedule}</code> <small class="muted">{j.enabled === false ? 'pausado' : `próxima: ${j.next_run_at ?? '—'}`}{j.last_status ? ` · última: ${j.last_status}` : ''}</small></span><span class="spacer"></span>
          <button class="ghost" disabled={busy} onclick={() => cron(j.enabled === false ? 'resume' : 'pause', j)}>{j.enabled === false ? 'Reanudar' : 'Pausar'}</button>
          <button class="ghost" disabled={busy} onclick={async () => (await dialog.confirm(`¿Borrar ${j.name || j.job_id}?`)) && cron('remove', j)}>Borrar</button></div>
      {:else}<p class="muted">Sin tareas programadas. Pedile al asistente que cree una.</p>{/each}
    {:else if sec === 'plugins'}
      {#each plugins as p (p.key ?? p.name)}
        <div class="row"><span><b>{p.name}</b> <small class="muted">{p.version} · {p.tools ?? 0} herramientas</small>{#if p.error}<small class="err"> {p.error}</small>{/if}</span><span class="spacer"></span>
          <button class="ghost" disabled={busy} onclick={() => toggle(p)}>{p.enabled ? 'Desactivar' : 'Activar'}</button></div>
      {:else}<p class="muted">Sin plugins.</p>{/each}
    {:else if sec === 'appearance'}
      <label>Tema
        <select value={look.theme} onchange={(e) => look_({ theme: e.currentTarget.value as Appearance['theme'] })}>
          <option value="system">Según el sistema</option><option value="light">Claro</option><option value="dark">Oscuro</option>
        </select>
      </label>
      <label>Tamaño de texto
        <select value={look.size} onchange={(e) => look_({ size: +e.currentTarget.value })}>{#each SIZES as s}<option value={s}>{s} px{s === 14 ? ' (normal)' : ''}</option>{/each}</select>
      </label>
      <p class="muted">Se guarda solo en este dispositivo.</p>
    {:else if sec === 'reset'}
      <p>Borra tus chats, proyectos, bots, memoria privada y los ajustes de la app, y arranca el primer uso de nuevo. No toca tus archivos ni los dispositivos emparejados.</p>
      <label class="row"><input type="checkbox" bind:checked={backup} /> Hacer un backup antes (queda en <code>~/agora-backups/</code> en el servidor)</label>
      <form class="row" onsubmit={(e) => { e.preventDefault(); reset() }}>
        <input bind:value={typed} placeholder="Escribí BORRAR" aria-label="Escribí BORRAR para confirmar" autocomplete="off" />
        <button class="primary" disabled={busy || typed !== 'BORRAR'}>{busy ? 'Borrando…' : 'Empezar de cero'}</button>
      </form>
    {:else}
      <p>hermes-agora <b>{me?.version ?? '…'}</b> · persona <b>{me?.person}</b>{me?.host ? ' (anfitrión)' : ''}</p>
      <div class="row"><a href={RELEASES} target="_blank" rel="noopener">Novedades</a><button class="ghost" onclick={check}>Buscar actualizaciones</button></div>
      {#each sections as s}
        <p class="label">{s.title}</p>
        <dl>{#each s.rows ?? [] as [k, v]}<div><dt>{k}</dt><dd class="mono">{v}</dd></div>{/each}</dl>
      {/each}
    {/if}
  </section>
</div>

<style>
  .modal { position: fixed; z-index: 41; top: 50%; left: 50%; transform: translate(-50%, -50%); width: min(820px, calc(100% - 16px)); height: min(86dvh, 680px); display: grid; grid-template-columns: 170px 1fr; background: var(--bg); border: 1px solid var(--line); border-radius: var(--radius-lg); box-shadow: var(--shadow); overflow: hidden; }
  nav { display: flex; flex-direction: column; gap: 2px; padding: 12px 8px; border-right: 1px solid var(--line); overflow: auto; }
  nav button { justify-content: flex-start; border-color: transparent; }
  section { display: grid; align-content: start; gap: 12px; padding: 16px 20px; overflow: auto; min-width: 0; }
  h2 { margin: 0; font-size: 16px; }
  label { display: grid; gap: 6px; font-weight: 500; }
  label :global(input), label :global(select), label :global(textarea) { font-weight: 400; width: 100%; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .row > span:not(.spacer) { min-width: 0; overflow-wrap: anywhere; }
  .row input { flex: 1; min-width: 160px; }
  .fit { justify-self: start; }
  .card { display: grid; gap: 8px; padding: 10px; border: 1px solid var(--line); border-radius: var(--radius); }
  .chip { display: inline-flex; align-items: center; gap: 2px; padding: 1px 4px 1px 10px; background: var(--surface-2); border-radius: 999px; }
  .chip button { padding: 0 6px; border: 0; }
  .url { word-break: break-all; padding: 8px; background: var(--code-bg); border-radius: var(--radius-sm); }
  dl { display: grid; margin: 0; }
  dl div { display: flex; justify-content: space-between; gap: 12px; padding: 2px 0; }
  dd { margin: 0; text-align: right; overflow-wrap: anywhere; }
  p { margin: 0; }
  .err { color: var(--danger); } .ok { color: var(--ok); } .warn { color: var(--warn); }
  @media (max-width: 640px) {
    .modal { grid-template-columns: 1fr; grid-template-rows: auto 1fr; height: min(92dvh, 720px); }
    nav { flex-direction: row; border-right: 0; border-bottom: 1px solid var(--line); padding: 8px; }
    nav button { flex: none; }
    section { padding: 12px; }
    input, select, textarea { font-size: 16px; } /* evita zoom de iOS */
  }
  .qr { width: min(240px, 100%); }
  .qr :global(svg) { display: block; width: 100%; height: auto; }
</style>
