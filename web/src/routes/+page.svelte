<script lang="ts">
  import { updater } from '$lib/update.svelte'
  import { hub } from '$lib/hub.svelte'
  import { dialog } from '$lib/ui/dialog.svelte'
  import { projects } from '$lib/projects.svelte'
  import { Chat } from '$lib/chat.svelte'
  import { themeCss } from '$lib/theme'
  import ProjectSetup from '$lib/ui/ProjectSetup.svelte'
  import BotForm from '$lib/ui/BotForm.svelte'
  import { workspace } from '$lib/workspace.svelte'
  import Settings from '$lib/ui/Settings.svelte'
  import { bots } from '$lib/bots.svelte'
  import RequestCard from '$lib/ui/RequestCard.svelte'
  import { autogrow } from '$lib/ui/autogrow'
  import { widgetHost } from '$lib/widgetHost'
  import { models } from '$lib/models.svelte'
  import { views } from '$lib/view/views.svelte'
  import { nodes } from '$lib/view/bind'
  import ViewNode from '$lib/view/ViewNode.svelte'
  import Region from '$lib/view/Region.svelte'
  import CommonsAsks from '$lib/ui/CommonsAsks.svelte'
  import { upload, nextN, compose, splitAtts, blobUrl, type Attachment } from '$lib/files'
  import { loadDraft, saveDraft } from '$lib/drafts'
  import { cacheDel } from '$lib/cache'
  import { trap } from '$lib/ui/focus'
  import ImageEditor from '$lib/wb/ImageEditor.svelte'

  let tokenInput = $state('')
  let chat = $state<Chat | null>(null)
  let draft = $state('')
  let leftOpen = $state(false)
  let rightOpen = $state(innerWidth >= 1024)
  let thread = $state<HTMLElement>()
  let setupOpen = $state(false)
  let botFormOpen = $state(false)
  // Setup: se ofrece (siempre preguntando) la primera vez, si no hay ningún proyecto o al volver a iniciar sesión.
  // Corre en el proyecto Home (~), que se crea si falta; la primera vez es el setup inicial y sigue con el de Home.
  const INTEGRATIONS = 'Después proponeme conectar cosas útiles, como WhatsApp, Discord u otras mensajerías y servicios que Hermes soporte; para cada una explicame qué gano y hacelo solo si digo que sí. Para lo visual usá widgets custom en este chat (widget_save y la vista): por ejemplo, para vincular WhatsApp mostrame el QR en un widget (convertí el código con qr_svg) y pasos claros, y para Discord un widget con los pasos (crear la aplicación y el bot, copiar el token, invitarlo al servidor) y un campo para pegar el token, nunca solo texto en la terminal.'
  const FIRST_HELLO = `Hola, es mi primera vez en Agora. Primero hagamos el setup inicial: entrevistame sobre quién soy y cómo querés que sea mi asistente (nombre y personalidad, p. ej. un personaje; guardala en ~/.hermes/SOUL.md) y la estética general. No me preguntes por la carpeta ni toques archivos: trabajás siempre sobre ~. ${INTEGRATIONS} Empecemos.`
  const HOME_HELLO = `Hola. Hagamos el setup de mi asistente: entrevistame sobre quién soy y cómo querés que seas (nombre y personalidad; guardala en ~/.hermes/SOUL.md). No me preguntes por la carpeta ni toques archivos: trabajás siempre sobre ~. ${INTEGRATIONS} Empecemos.`
  let setupAsked = false
  async function checkHomeSetup() {
    let relogin = false
    try { relogin = !!sessionStorage.getItem('agora-relogin') } catch {}
    if ((setupAsked && !relogin) || pending) return
    const [g, me] = (await Promise.all([hub.call('hub.theme.get', { project: '_global' }).catch(() => null), hub.call('hub.settings.get', {}).catch(() => null)])) as [Record<string, string> | null, any]
    if (!g) return
    const first = !g['--hermes-setup']
    try { sessionStorage.removeItem('agora-relogin') } catch {}
    if (!first && !relogin && projects.list.length) return
    setupAsked = true
    const q = first ? '¡Bienvenido a Agora! ¿Arrancamos con el setup inicial? Tu asistente te entrevista para conocerte y elegir cómo ser.' : !projects.list.length ? 'No tenés ningún proyecto. ¿Configuramos tu asistente?' : '¿Querés volver a configurar tu asistente?'
    if (!(await dialog.confirm(q))) return
    if (!me?.home) return
    const home = projects.list.find((p) => p.path?.replace(/\/$/, '') === me.home)
    if (home) await projects.select(home.id)
    else if (!(await projects.create('Home', me.home, false).catch((e) => void dialog.alert(`No se pudo crear el proyecto Home: ${e?.message ?? e}`)))) return
    if (!projects.active || !(await startSetup(projects.active.id, first ? FIRST_HELLO : HOME_HELLO))) return
    if (first) await hub.call('hub.theme.set', { project: '_global', tokens: { '--hermes-setup': '1' }, merge: true })
  }
  let menusOpen = $state(false)
  let profileOpen = $state(false)
  let person = $state('') // la persona dueña del Hub (el dispositivo solo da acceso)
  let openedBot = $state('')
  // Setup en curso (lo guarda el hub): mientras exista, la interfaz solo deja seguir ese chat.
  let pending = $state<{ project: string; session_id: string } | null>(null)
  let chatOpen = $state(false) // vistas dock/button: conversación desplegada
  let stopping = $state(false)
  $effect(() => { if (!chat?.running) stopping = false })
  let ta = $state<HTMLTextAreaElement>()
  let picker = $state<HTMLInputElement>()
  let atts = $state<Attachment[]>([]) // path vacío = subiendo
  let attError = $state('')
  const uploading = $derived(atts.some((a) => !a.path))

  const view = $derived(views.current)
  const full = $derived(!!view && view.chat !== 'main')
  const lastReply = $derived.by(() => {
    const a = chat?.items.findLast((it) => it.kind === 'assistant')
    return a && 'html' in a ? a.html : ''
  })

  $effect(() => {
    const id = projects.activeId
    if (id && hub.ready) {
      views.loadProject(id).catch(() => {})
      bots.load(id).catch(() => {})
    }
  })

  const themeSheet = $derived(`<style>${themeCss(projects.theme)}.ws-shot { width: 100%; border: var(--border-w, 1px) solid var(--border, currentColor); }
  .err { color: var(--danger); }
  @media (pointer: coarse) {
    .composer .box :global(.icon-btn), .top :global(.icon-btn), .box .actions :global(.send) { width: 40px; height: 40px; }
    .box .actions { height: auto; }
  }
</style>`)
  const nf = new Intl.NumberFormat('es-AR', { notation: 'compact', maximumFractionDigits: 1 })

  hub.loginFromHash()
  hub.connect()

  // Al (re)conectar con el gateway: recargar proyectos y resincronizar el chat abierto (replay).
  $effect(() => {
    hub.epoch
    if (!hub.ready) return
    projects.load().then(loadPending).then(restore).then(checkHomeSetup).catch(() => {})
    hub.call('hub.settings.get', {}).then((m: any) => (person = m?.person ?? '')).catch(() => {})
    models.load().catch(() => {})
    chat?.sync()
  })

  // Variantes de estética que publica el agente de setup (view.state.variants): previsualizar y aceptar.
  type Variant = { name: string; note?: string; tokens: Record<string, string> }
  const variants = $derived(pending && Array.isArray((view?.state as any)?.variants) ? ((view!.state as any).variants as Variant[]) : [])
  let previewing = $state(-1)
  function preview(i: number) {
    previewing = i
    projects.theme = { ...projects.theme, ...variants[i].tokens }
  }
  async function accept() {
    const v = variants[previewing]
    if (!v || !projects.activeId) return
    try { await hub.call('hub.theme.set', { project: projects.activeId, tokens: v.tokens, merge: true }) }
    catch (e: any) { return dialog.alert(`No se pudo aplicar la variante: ${e?.message ?? e}`) }
    previewing = -1
    chat?.send(`Acepto la variante "${v.name}".`)
  }
  async function finishSetup() {
    if (!pending || !(await dialog.confirm('¿Terminar el setup? Se habilita el resto de la interfaz.'))) return
    try {
      await hub.call('hub.setup.finish', { project: pending.project })
      await loadPending()
    } catch (e: any) { dialog.alert(`No se pudo terminar el setup: ${e?.message ?? e}`) }
  }
  const swatch = (v: Variant) => ['--bg', '--surface', '--accent', '--fg'].map((k) => v.tokens[k]).filter(Boolean)

  // El agente cambia tema y vista por MCP y a veces el aviso no llega a esta página: al terminar su turno, recargar.
  let wasRunning = false
  $effect(() => {
    const r = !!chat?.running
    if (wasRunning && !r) {
      projects.loadTheme().catch(() => {})
      if (chat) views.open(chat.sid).catch(() => {})
      if (pending) loadPending().catch(() => {})
    }
    wasRunning = r
  })

  async function loadPending() {
    const l = (await hub.call('hub.setup.pending', {})) as { project: string; session_id: string }[]
    pending = l[0] ?? null
    if (!pending) return
    await projects.select(pending.project)
    if (chat?.sid !== pending.session_id) open(pending.session_id)
  }
  hub.on((f) => {
    if (f.method === 'event' && f.params?.type === 'hub.setup.changed') loadPending().catch(() => {})
  })

  // Seguir el final del hilo mientras llega texto.
  $effect(() => {
    chat?.items.length
    chat?.items.at(-1)
    const last = chat?.items.at(-1)
    if (last && 'html' in last) last.html
    // Solo si ya estaba cerca del final: no arrastrar a quien sube a leer.
    if (thread && thread.scrollHeight - thread.scrollTop - thread.clientHeight < 80) queueMicrotask(() => thread?.scrollTo({ top: thread.scrollHeight }))
  })

  // Último proyecto y chat abiertos: sobreviven a F5.
  const LAST = 'agora-last'
  let restored = false
  async function restore() {
    if (restored || chat || pending) return
    restored = true
    try {
      const l = JSON.parse(localStorage.getItem(LAST) ?? '')
      if (!l?.sid || !projects.list.some((p) => p.id === l.project)) return
      await projects.select(l.project)
      open(l.sid)
    } catch {}
  }
  $effect(() => {
    if (chat && projects.activeId) try { localStorage.setItem(LAST, JSON.stringify({ project: projects.activeId, sid: chat.sid })) } catch {}
  })

  function open(sid: string) {
    chat?.dispose()
    const d = loadDraft(sid)
    draft = d.text
    atts = d.atts
    attError = ''
    chat = new Chat(sid)
    chat.sync().then(() => {
      let e = ''
      try { e = localStorage.getItem(`agora-effort-${sid}`) ?? '' } catch {}
      if (e && chat?.sid === sid && e !== chat.effort) chat.setEffort(e).catch(() => {})
    })
    views.open(sid).catch(() => {})
    chatOpen = false
    leftOpen = false
  }

  async function pickModel(e: Event) {
    const [provider, model] = (e.currentTarget as HTMLSelectElement).value.split('|')
    try {
      await models.choose({ model, provider }, chat?.sid)
      if (chat) chat.model = model
    } catch (err: any) {
      dialog.alert(`No se pudo cambiar el modelo: ${err?.message ?? err}`)
    }
  }

  async function pickEffort(e: Event) {
    try { await chat?.setEffort((e.currentTarget as HTMLSelectElement).value) } catch (err: any) {
      dialog.alert(`No se pudo cambiar el esfuerzo: ${err?.message ?? err}`)
    }
  }

  // Ancho de las barras laterales: arrastrable y recordado.
  const W = (k: string, d: number) => { try { return +(localStorage.getItem(k) || d) } catch { return d } }
  let leftW = $state(W('hermes-left-w', 252))
  let rightW = $state(W('hermes-right-w', 280))
  function resize(side: 'left' | 'right', e: PointerEvent) {
    e.preventDefault()
    document.body.style.userSelect = 'none'
    const x0 = e.clientX, w0 = side === 'left' ? leftW : rightW
    const move = (m: PointerEvent) => {
      const w = Math.min(560, Math.max(180, w0 + (side === 'left' ? m.clientX - x0 : x0 - m.clientX)))
      if (side === 'left') leftW = w; else rightW = w
    }
    const up = () => {
      removeEventListener('pointermove', move)
      document.body.style.userSelect = ''
      try { localStorage.setItem(side === 'left' ? 'hermes-left-w' : 'hermes-right-w', String(side === 'left' ? leftW : rightW)) } catch {}
    }
    addEventListener('pointermove', move)
    addEventListener('pointerup', up, { once: true })
  }

  async function newTyped(type: string) {
    const p = projects.active
    if (!p) return
    try {
      const sid = await views.create(p.id, type, { cwd: await projects.requirePath(), ...models.pick })
      projects.load().catch(() => {}) // de fondo: no frena la apertura del chat
      open(sid)
    } catch (e: any) {
      dialog.alert(`No se pudo crear el chat: ${e?.message ?? e}`)
    }
  }

  // Pizarras, dashboards y setups pueden no figurar en projects.tree (sin mensajes): se agregan desde las vistas.
  const TYPE_ICON: Record<string, string> = {
    whiteboard: 'M4 20l4-1 11-11-3-3L5 16zM14 6l3 3', dashboard: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
    setup: 'M12 8a4 4 0 100 8 4 4 0 000-8zM12 3v3M12 18v3M3 12h3M18 12h3'
  }
  function rows(p: (typeof projects.list)[number]) {
    const seen = new Set(p.sessions.map((s) => s.id))
    const n: Record<string, number> = {}
    const extra = Object.entries(views.bySession).filter(([sid, v]) => !seen.has(sid) && sid !== mainSid && v.type !== 'principal').map(([sid, v]) => {
      const name = views.types.find((t) => t.id === v.type)?.name ?? v.type
      return { id: sid, type: v.type, label: `${name} ${(n[v.type] = (n[v.type] ?? 0) + 1)}` }
    })
    return [...p.sessions.filter((s) => s.id !== mainSid).map((s) => ({ id: s.id, type: views.bySession[s.id]?.type ?? '', label: s.title || (s.preview?.startsWith('[Contexto de la interfaz') ? 'Setup' : s.preview) || 'Sin título' })), ...extra]
  }

  const mainSid = $derived(Object.entries(views.bySession).find(([, v]) => v.type === 'principal')?.[0])

  // Chat principal: uno por proyecto, creado la primera vez.
  async function openMain() {
    const p = projects.active
    if (!p) return
    try {
      const r: any = await hub.call('hub.main.ensure', { project: p.id, cwd: await projects.requirePath(), ...models.pick })
      await Promise.all([projects.load(), views.loadProject(p.id)])
      open(r.session_id)
    } catch (e: any) {
      dialog.alert(`No se pudo abrir el chat principal: ${e?.message ?? e}`)
    }
  }

  async function openBot(name: string) {
    try {
      open(await bots.chat(name))
    } catch (e: any) {
      dialog.alert(`No se pudo abrir el bot: ${e?.message ?? e}`)
    }
  }

  let newMenu = $state(false)
  async function newChat() {
    newMenu = false
    try {
      open(await projects.newChat())
    } catch (e: any) {
      dialog.alert(`No se pudo crear el chat: ${e?.message ?? e}`)
    }
  }

  async function delProject(id: string, label: string) {
    if (!(await dialog.confirm(`¿Eliminar el proyecto "${label}"? No se puede deshacer.`))) return
    try {
      await projects.remove(id)
      if (chat && !projects.list.some((p) => p.sessions.some((s) => s.id === chat!.sid))) chat = null
    } catch (e: any) {
      dialog.alert(`No se pudo eliminar el proyecto: ${e?.message ?? e}`)
    }
  }

  async function delChat(sid: string, title: string) {
    if (!(await dialog.confirm(`¿Eliminar el chat "${title}"? No se puede deshacer.`))) return
    try {
      await projects.removeChat(sid)
      cacheDel(sid)
      saveDraft(sid, '', [])
      try { localStorage.removeItem(`agora-effort-${sid}`); if (JSON.parse(localStorage.getItem(LAST) ?? '{}').sid === sid) localStorage.removeItem(LAST) } catch {}
      if (chat?.sid === sid) {
        chat.dispose()
        chat = null
      }
    } catch (e: any) {
      dialog.alert(`No se pudo eliminar el chat: ${e?.message ?? e}`)
    }
  }

  async function startSetup(id: string, hello: string, withPath = true): Promise<boolean> {
    try {
      // Agente de setup: reasoning bajo, con el modelo elegido en la página.
      const sid = await views.create(id, 'setup', { ...(withPath ? { cwd: await projects.requirePath() } : {}), ...models.pick, reasoning: 'low' })
      projects.load().catch(() => {}) // de fondo: no frena la apertura del chat
      open(sid)
      pending = { project: id, session_id: sid }
      // El saludo de arranque va como contexto oculto: lo lee el agente, no aparece como mensaje del usuario.
      return (await chat?.send(`[Contexto de la interfaz — arranque del setup]\n${hello}\n[/contexto]`)) !== false
    } catch (e: any) {
      dialog.alert(`No se pudo iniciar el setup: ${e?.message ?? e}`)
      await newChat()
      return false
    }
  }

  async function projectCreated() {
    setupOpen = false
    if (projects.active) await startSetup(projects.active.id, 'Hola, acabo de crear el proyecto. Empecemos.')
  }

  function send(e?: Event) {
    e?.preventDefault()
    if (!chat || (!draft.trim() && !atts.length) || uploading) return
    // En el chat principal y en los Bot Chat /new y /reset compactan: contexto nuevo, misma conversación.
    if ((chat.sid === mainSid || bots.sids.has(chat.sid)) && /^\/(new|reset)\s*$/i.test(draft)) {
      const c = chat
      draft = ''
      c.items.push({ kind: 'note', text: 'Compactando el contexto…' })
      hub.call('session.compress', { session_id: c.sid }).then(
        () => c.items.push({ kind: 'note', text: 'Contexto compactado.' }),
        (e: any) => c.items.push({ kind: 'note', text: '⚠ ' + e.message })
      )
      return
    }
    const c = chat, t = draft, a = atts
    c.send(compose(t, a)).then((ok) => { if (ok === false && chat === c && !draft) { draft = t; atts = a } })
    draft = ''
    atts = []
    attError = ''
  }

  // Archivos e imágenes: se suben a <proyecto>/dump/<dispositivo>/ y quedan como chips (el texto no se toca); al enviar,
  // el mensaje lleva `img1: /ruta` por cada adjunto para que el agente sepa dónde mirar.
  function dropAtt(a: Attachment) {
    atts = atts.filter((x) => x !== a)
  }

  // Editor de imagen: la versión editada reemplaza al adjunto original (se vuelve a subir).
  let editing = $state<{ a: Attachment; src: string } | null>(null)
    async function editAtt(a: Attachment) {
    const src = a.thumb ?? (a.path ? await blobUrl(a.path) : '')
    if (src) editing = { a, src }
  }
  function saveEdit(png: Blob) {
    if (!editing) return
    const { a } = editing
    editing = null
    dropAtt(a)
    addFiles([new File([png], a.name.replace(/\.\w+$/, '') + '.png', { type: 'image/png' })])
  }

  // Borrador por chat: se restaura al abrir el chat y se guarda en cada cambio.
  $effect(() => {
    if (chat) saveDraft(chat.sid, draft, atts)
  })

  async function addFiles(files: File[]) {
    const project = projects.activeId
    if (!project) return void (attError = 'Elegí un proyecto para subir archivos')
    attError = ''
    const sid = chat?.sid
    for (const f of files) {
      if (chat?.sid !== sid) break // se cambió de chat a mitad: no mezclar adjuntos entre borradores
      const kind = f.type.startsWith('image/') ? 'img' : 'file'
      atts.push({ n: nextN(atts, kind), kind, name: f.name === 'image.png' ? 'pegado.png' : f.name || 'archivo', path: '', thumb: kind === 'img' ? URL.createObjectURL(f) : undefined })
      const a = atts[atts.length - 1]
      try {
        a.path = await upload(project, new File([f], a.name, { type: f.type }))
      } catch (e: any) {
        attError = `No se pudo subir ${a.name}: ${e?.message ?? e}`
        dropAtt(a)
      }
    }
  }

  function paste(e: ClipboardEvent) {
    const files = [...(e.clipboardData?.files ?? [])]
    if (files.length && !e.clipboardData?.getData('text/plain')) {
      e.preventDefault()
      addFiles(files)
    }
  }

  function drop(e: DragEvent) {
    const files = [...(e.dataTransfer?.files ?? [])]
    if (!files.length) return
    e.preventDefault()
    addFiles(files)
  }

  function picked() {
    addFiles([...(picker?.files ?? [])])
    if (picker) picker.value = ''
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) send(e)
  }

  // Cambiar de host: abre la web de otro Hub (acepta también el enlace de emparejamiento con #token=).
  let otherHub = $state(location.host)
  let hostErr = $state('')
  let askHost = $state(false)
  // «Volver» del paso del token: en el shell, a su pantalla local de servidor; en el navegador, al paso 1 acá mismo.
  function back() {
    const g = globalThis as any
    if (!g.HermesNative && !g.__TAURI_INTERNALS__) { askHost = true; return }
    const base = /Android|Windows/.test(navigator.userAgent) ? 'http://tauri.localhost' : 'tauri://localhost'
    location.href = `${base}/index.html?cambiar`
  }
  function changeHost(e: Event) {
    e.preventDefault()
    try {
      const u = new URL(/^https?:\/\//i.test(otherHub.trim()) ? otherHub.trim() : `http://${otherHub.trim()}`)
      location.href = u.href
    } catch { hostErr = 'Dirección inválida: usá host:puerto o http(s)://…' }
  }

  // Android: el shell expone HermesNative.scan() (Google Code Scanner) también a la web del Hub.
  const native = (globalThis as any).HermesNative as { scan?: () => void } | undefined
  let scanErr = $state('')
  function scan() {
    scanErr = ''
    ;(globalThis as any).onScan = (raw: string) => {
      try {
        const u = new URL(raw)
        const t = new URLSearchParams(u.hash.slice(1)).get('token')
        if (!/^https?:$/.test(u.protocol) || !t) throw 0
        if (u.origin === location.origin) hub.login(t)
        else location.href = u.href // QR de otro servidor: la web de ese Hub toma el token
      } catch { scanErr = 'El QR no es un enlace de emparejamiento de Agora' }
    }
    native?.scan?.()
  }

  function login(e: Event) {
    e.preventDefault()
    hub.login(tokenInput)
    tokenInput = ''
  }
</script>

{#snippet update()}
{#if updater.installable}
  <div class="update" role="status">
    <span class="grow">¿Instalar Agora en este equipo? Queda en tu menú de aplicaciones.</span>
    <button class="btn" onclick={() => updater.installApp()}>Instalar</button>
    <button class="btn" onclick={() => updater.skipInstall()}>Ahora no</button>
    {#if updater.error && !updater.version}<small class="err">{updater.error}</small>{/if}
  </div>
{/if}
{#if updater.version}
  <div class="update" role="status">
    {#if updater.ready}
      <span class="grow">Agora {updater.version} instalada</span>
      <button class="btn" onclick={() => updater.restart()}>Reiniciar</button>
    {:else if updater.progress > -2}
      <span class="grow">Actualizando a {updater.version}…{updater.progress >= 0 ? ` ${updater.progress} %` : ''}</span>
      <progress max="100" value={updater.progress >= 0 ? updater.progress : undefined}></progress>
    {:else}
      <span class="grow">Hay una versión nueva: {updater.version}</span>
      <button class="btn" onclick={() => updater.install()}>Actualizar</button>
    {/if}
    {#if updater.error}<small class="err">{updater.error}</small>{/if}
  </div>
{/if}
{/snippet}

{#snippet icon(d: string)}
  <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d={d} /></svg>
{/snippet}

<svelte:head>{@html themeSheet}</svelte:head>

{#if !hub.token || hub.authFailed}
  <main class="gate">
    {@render update()}
    {#if !askHost}
    <form onsubmit={login}>
      <span class="step">Paso 2 de 2 · Código de acceso</span>
      <h1>Ingresá tu código</h1>
      {#if hub.authFailed}<p class="err" role="alert">El servidor rechazó este dispositivo: el código venció o fue revocado. Pedí uno nuevo (Configuración → Dispositivos en otro dispositivo, o <code>agora pair &lt;nombre&gt;</code>).</p>
      {:else}<p>Se genera en el servidor con <code>agora pair &lt;nombre&gt;</code>.</p>{/if}
      <!-- svelte-ignore a11y_autofocus -->
      <input type="password" bind:value={tokenInput} placeholder="código de acceso" autocomplete="off" aria-label="Código de acceso" autofocus />
      <button class="primary" disabled={!tokenInput.trim()}>Entrar</button>
      {#if native?.scan}<button type="button" class="ghost" onclick={scan}>Escanear QR de emparejamiento</button>{/if}
      {#if scanErr}<p class="err" role="alert">{scanErr}</p>{/if}
      <button type="button" class="ghost" onclick={back}>Volver</button>
    </form>
    {:else}
    <form onsubmit={changeHost}>
      <span class="step">Paso 1 de 2 · Servidor</span>
      <h1>¿Dónde está tu servidor?</h1>
      <p>La dirección de tu Agora-Hub, por ejemplo <code>100.x.y.z:7001</code>.</p>
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={otherHub} placeholder="100.x.y.z:7001" autocomplete="off" aria-label="Dirección del servidor" autofocus />
      {#if hostErr}<p class="err">{hostErr}</p>{/if}
      <button class="primary" disabled={!otherHub.trim()}>Continuar</button>
      <button type="button" class="ghost" onclick={() => (askHost = false)}>Volver</button>
    </form>
    {/if}
  </main>
{:else}
  <div class="app" class:right-open={rightOpen} class:locked={!!pending} style:--left-w="{leftW}px" style:--right-w="{rightW}px">
    {#if menusOpen}<Settings onclose={() => (menusOpen = false)} />{/if}
    {#if botFormOpen}<BotForm onclose={() => (botFormOpen = false)} ondone={(n) => { botFormOpen = false; openBot(n) }} />{/if}
    {#if setupOpen}<ProjectSetup onclose={() => (setupOpen = false)} ondone={projectCreated} />{/if}
    {#if leftOpen && !pending}<button class="backdrop" aria-label="Cerrar proyectos" onclick={() => (leftOpen = false)}></button>{/if}
    {#if !pending}<aside class="left" class:open={leftOpen}>
      <div class="left-head">
        <span class="brand">Agora</span>
        <button class="icon-btn" onclick={() => (setupOpen = true)} title="Nuevo proyecto" aria-label="Nuevo proyecto">{@render icon('M12 5v14M5 12h14')}</button>
      </div>
      <p class="label">Proyectos</p>
      <nav>
        {#each projects.list as p (p.id)}
          <section class:active={p.id === projects.activeId}>
            <button class="project" aria-expanded={p.id === projects.activeId} onclick={() => projects.select(p.id)}>
              <span class="grow">{p.label}</span>
              {@render icon('M9 6l6 6-6 6')}
            </button>
            <button class="icon-btn del" onclick={() => delProject(p.id, p.label)} title="Eliminar proyecto" aria-label="Eliminar proyecto">{@render icon('M5 7h14M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3')}</button>
            {#if p.id === projects.activeId}
              <div class="chats">
                <button class="chat" class:current={!!mainSid && chat?.sid === mainSid} onclick={openMain}>★ Chat principal</button>
                <div class="newwrap">
                  <button class="chat new split" onclick={newChat}>{@render icon('M12 5v14M5 12h14')} Nuevo</button>
                  <button class="chat new caret" onclick={() => (newMenu = !newMenu)} aria-expanded={newMenu} aria-label="Tipos de chat">{@render icon('M6 9l6 6 6-6')}</button>
                  {#if newMenu}
                    <div class="menu">
                      {#each views.types.filter((t) => t.id !== 'principal' && t.id !== 'setup') as t (t.id)}
                        <button class="chat" onclick={() => { newMenu = false; newTyped(t.id) }} title={t.description}>{t.name}</button>
                      {/each}
                      <button class="chat" onclick={() => { newMenu = false; botFormOpen = true }}>Nuevo bot</button>
                    </div>
                  {/if}
                </div>
                {#each bots.list as b (b.name)}
                  <button class="chat" class:current={chat && bots.sids.has(chat.sid) && b.name === openedBot} onclick={() => { openedBot = b.name; openBot(b.name) }} title={b.scope === 'project' ? 'Bot del proyecto' : 'Bot personal'}>🤖 {b.title}</button>
                {/each}
                {#each rows(p) as s (s.id)}
                  <div class="chatrow">
                    <button class="chat grow" class:current={chat?.sid === s.id} onclick={() => open(s.id)}>{#if s.type}{@render icon(TYPE_ICON[s.type] ?? TYPE_ICON.setup)}{/if}{s.label}</button>
                    <button class="icon-btn del" onclick={() => delChat(s.id, s.label)} title="Eliminar chat" aria-label="Eliminar chat">{@render icon('M6 6l12 12M18 6L6 18')}</button>
                  </div>
                {/each}
              </div>
            {/if}
          </section>
        {/each}
      </nav>
      {@render update()}
      <footer class="profile">
        {#if profileOpen}
          <div class="menu" role="menu">
            <button class="chat" role="menuitem" onclick={() => { profileOpen = false; menusOpen = true }}>{@render icon('M12 8a4 4 0 100 8 4 4 0 000-8zM12 3v3M12 18v3M3 12h3M18 12h3')} Configuración</button>
            <button class="chat" role="menuitem" onclick={() => hub.logout()}>{@render icon('M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10')} Cerrar sesión</button>
          </div>
        {/if}
        <button class="me" onclick={() => (profileOpen = !profileOpen)} aria-expanded={profileOpen} aria-haspopup="menu">
          <span class="avatar" aria-hidden="true">{(person || hub.device || '?').slice(0, 1).toUpperCase()}</span>
          <span class="grow who">
            <b>{person || '…'}</b>
            <small><span class="dot" class:on={hub.ready}></span>{hub.ready ? 'conectado' : 'sin conexión'}{hub.device ? ` · ${hub.device}` : ''}</small>
          </span>
          {@render icon('M6 15l6-6 6 6')}
        </button>
      </footer>
      <div class="grip l" role="separator" aria-orientation="vertical" onpointerdown={(e) => resize('left', e)}></div>
    </aside>{/if}

    <main class="center" class:view-full={full} class:chat-open={chatOpen}>
      <header class="top">
        {#if !pending}<button class="icon-btn mobile-only" onclick={() => (leftOpen = !leftOpen)} aria-label="Proyectos">{@render icon('M4 7h16M4 12h16M4 17h10')}</button>{/if}
        <div class="title-wrap">
          <b class="title">{chat?.title || projects.active?.label || 'Agora'}</b>
        </div>
        <span class="spacer"></span>
        <div class="tabs" aria-label="Pestañas"></div>
        {#if !hub.ready}<span class="conn">{hub.socket === 'open' ? 'esperando al gateway…' : 'reconectando…'}</span>{/if}
        <button class="icon-btn" class:on={rightOpen} onclick={() => (rightOpen = !rightOpen)} aria-label="Contexto" aria-pressed={rightOpen}>{@render icon('M4 5h16v14H4zM15 5v14')}</button>
      </header>

      {#snippet viewBody()}
        {#each nodes(view?.layout) as n, i (i)}<ViewNode node={n} state={view?.state} />{/each}
      {/snippet}
      {#if full}
        <section class="viewpane" aria-label={view?.name} use:widgetHost={{ project: projects.activeId, onPrompt: (t) => chat?.send(t) }}>
          <div class="view-col">{@render viewBody()}</div>
        </section>
        <button class="dock-toggle" onclick={() => (chatOpen = !chatOpen)} aria-expanded={chatOpen}>
          {@render icon(chatOpen ? 'M6 9l6 6 6-6' : 'M6 15l6-6 6 6')} {chatOpen ? 'Ocultar chat' : 'Chat'}{#if chat?.running}<span class="spinner"></span>{/if}
        </button>
      {/if}

      <Region slot="top" />

      {#if variants.length}
        <section class="variants" aria-label="Variantes de estética">
          {#each variants as v, i (i)}
            <button class="variant" class:sel={previewing === i} onclick={() => preview(i)} title={v.note}>
              <span class="sw">{#each swatch(v) as c}<i style:background={c}></i>{/each}</span>
              <b>{v.name}</b>
            </button>
          {/each}
          <button class="primary" disabled={previewing < 0} onclick={accept}>Aceptar</button>
        </section>
      {/if}
      {#if pending}<span class="finish"><button class="ghost" onclick={() => hub.logout()} title="Cerrar sesión para entrar con otro token o en otro host">Cerrar sesión</button><button class="ghost" onclick={finishSetup}>Terminar setup</button></span>{/if}

      <div class="thread" bind:this={thread} use:widgetHost={{ project: projects.activeId, onPrompt: (t) => chat?.send(t) }}>
        <div class="col">
          {#if !chat}
            <div class="empty">
              <p>Elegí un chat o creá uno nuevo.</p>
              {#if projects.active}<button class="ghost" onclick={newChat}>Nuevo chat</button>{/if}
            </div>
          {:else if chat.loading}
            <div class="loading" aria-live="polite"><span class="spinner"></span>Abriendo chat…</div>
          {:else}
            {#if view && !full}<section class="viewpane inline" aria-label={view.name}>{@render viewBody()}</section>{/if}
            {#each chat.items as it, i (i)}
              {#if it.kind === 'user'}
                {@const u = splitAtts(it.text)}
                <div class="msg user">
                  {#if u.text}{u.text}{/if}
                  {#each u.atts as f}
                    {#if f.kind === 'img'}
                      {#await blobUrl(f.path) then src}<img class="att-img" {src} alt={f.path.split('/').pop()} />{:catch}<code>{f.path.split('/').pop()}</code>{/await}
                    {:else}<code class="att-file">{f.path.split('/').pop()}</code>{/if}
                  {/each}
                </div>
              {:else if it.kind === 'assistant'}
                <div class="msg assistant md" class:streaming={it.streaming}>{@html it.html}</div>
              {:else if it.kind === 'tool'}
                <div class="tool" class:done={it.done} class:err={it.error}>
                  <span class="tool-dot"></span><b>{it.name}</b>{#if it.context}<span class="ctx">{it.context}</span>{/if}
                </div>
              {:else}
                <div class="note">{it.text}</div>
              {/if}
            {/each}
            {#if chat.running && (chat.reasoning || chat.status)}
              <div class="thinking" aria-live="polite"><b>{chat.status || 'pensando'}…</b> <span>{chat.reasoning}</span></div>
            {/if}
          {/if}
        </div>
      </div>

      {#if chat?.approval}
        {@const a = chat.approval}
        <div class="approval" role="alertdialog" aria-label="Aprobación">
          <b>El agente pide permiso{a.tool_name ? ` (${a.tool_name})` : ''}</b>
          {#if a.description}<p>{a.description}</p>{/if}
          {#if a.command}<pre>{a.command}</pre>{/if}
          <div class="row">
            {#each a.choices as c}
              <button class:danger={c === 'deny'} class:primary={c !== 'deny'} onclick={() => chat?.answer(c)}>{({ once: 'Permitir una vez', session: 'Permitir en esta sesión', always: 'Permitir siempre', deny: 'Rechazar' } as Record<string, string>)[c] ?? c}</button>
            {/each}
          </div>
        </div>
      {/if}

      {#each chat?.requests ?? [] as rq (rq.id)}
        <RequestCard req={rq} onanswer={(res) => chat?.answerRequest(rq.id, res)} />
      {/each}

      {#if chat}
        {#if full && view?.chat === 'button' && !chatOpen && lastReply}
          <div class="last-reply md">{@html lastReply}</div>
        {/if}
        <Region slot="bottom" />
        <form class="composer" onsubmit={send}>
          <div class="box" role="group" ondragover={(e) => e.preventDefault()} ondrop={drop}>
            <input type="file" multiple hidden bind:this={picker} onchange={picked} />
            <textarea rows="2" bind:this={ta} use:autogrow={draft} bind:value={draft} onkeydown={key} onpaste={paste} placeholder="Escribí en markdown… (pegá o soltá imágenes y archivos)" aria-label="Mensaje"></textarea>
            <div class="actions">
              <button type="button" class="icon-btn" onclick={() => picker?.click()} title="Adjuntar archivos" aria-label="Adjuntar archivos">{@render icon('M21 11l-8.5 8.5a5 5 0 01-7-7L14 4a3.5 3.5 0 015 5l-8.5 8.5a2 2 0 01-3-3L14 7')}</button>
              {#if chat.running}<button type="button" class="ghost" disabled={stopping} onclick={() => { stopping = true; chat?.interrupt() }}>{stopping ? 'Deteniendo…' : 'Parar'}</button>{/if}
              <button class="primary send" disabled={!hub.ready || (!draft.trim() && !atts.length) || uploading} aria-label="Enviar" title="Enviar">{@render icon('M12 19V5M6 11l6-6 6 6')}</button>
            </div>
          </div>
          {#if atts.length}
            <ul class="chips" aria-label="Adjuntos">
              {#each atts as a (a)}
                <li class:pending={!a.path} title={a.path || 'subiendo…'}>
                  {#if a.kind === 'img'}
                    {#if a.thumb}<img class="thumb" src={a.thumb} alt="" />
                    {:else if a.path}{#await blobUrl(a.path) then src}<img class="thumb" {src} alt="" />{/await}{/if}
                  {/if}
                  <span class="nm">{a.name}</span>
                  {#if a.kind === 'img'}<button type="button" aria-label={`Editar ${a.name}`} title="Editar" onclick={() => editAtt(a)}>✎</button>{/if}
                  <button type="button" aria-label={`Quitar ${a.name}`} onclick={() => dropAtt(a)}>×</button>
                </li>
              {/each}
            </ul>
          {/if}
          <div class="statusbar">
            <select class="pill" aria-label="Modelo" value={`${models.pick.provider}|${chat.model || models.pick.model}`} onchange={pickModel} disabled={chat.running || !!pending}>
              {#each models.options.length ? models.options : [models.pick] as o}
                <option value={`${o.provider}|${o.model}`}>{o.model}</option>
              {/each}
            </select>
            <select class="pill" aria-label="Esfuerzo" value={chat.effort || 'medium'} onchange={pickEffort} disabled={chat.running || !!pending}>
              {#each ['low', 'medium', 'high', 'xhigh'] as l}<option value={l}>{l}</option>{/each}
            </select>
            {#if chat.mode}<span class="pill" class:warn={chat.mode === 'yolo'} title="Permisos">{chat.mode}</span>{/if}
            <span class="grow"></span>
            {#if chat.usage.plan_gauge}{@const g = chat.usage.plan_gauge}<span class="pill" title="Uso del plan{g.resets_at_ms ? ` · reinicia ${new Date(g.resets_at_ms).toLocaleString()}` : ''}">{g.label} {Math.round(g.used_bp / 100)}%</span>{/if}
            {#if chat.error}<span class="err">{chat.error}</span>{/if}
            {#if attError}<span class="err">{attError}</span>{/if}
          </div>
        </form>
      {/if}
    </main>

    {#if rightOpen}<button class="backdrop sheet-bd" aria-label="Cerrar contexto" onclick={() => (rightOpen = false)}></button>{/if}
    <aside class="right" aria-hidden={!rightOpen}>
      <div class="grip r" role="separator" aria-orientation="vertical" onpointerdown={(e) => resize('right', e)}></div>
      <span class="grab" aria-hidden="true"></span>
      <p class="label">Proyecto</p>
      <h3>{projects.active?.label ?? 'Proyecto'}</h3>
      {#if projects.active?.path}<p class="muted mono">{projects.active.path}</p>{/if}
      <dl>
        <div><dt>Chats</dt><dd>{projects.active?.sessionCount ?? 0}</dd></div>
        {#if projects.active?.totalCostUsd}<div><dt>Costo</dt><dd>${projects.active.totalCostUsd.toFixed(2)}</dd></div>{/if}
      </dl>
      <CommonsAsks />
      {#if workspace.shot}
        <img class="ws-shot" src={workspace.shot.src} alt="Captura del workspace" />
        <p class="muted">{workspace.shot.tool} · {new Date(workspace.shot.at).toLocaleTimeString()}</p>
      {/if}

      <p class="label">Contexto</p>
      {#if chat}
        {@const u = chat.usage}
        {@const n = (o: any) => Object.values(o ?? {}).reduce((t: number, l: any) => t + (l?.length ?? 0), 0)}
        {#if u.context_percent != null}
          <p class="ctx"><b>{u.context_percent}% usado</b>{#if u.context_used && u.context_max} <span class="muted">{nf.format(u.context_used)} / {nf.format(u.context_max)}</span>{/if}</p>
          <progress max="100" value={u.context_percent}></progress>
        {/if}
        <dl>
          {#if chat.info.system_prompt}<div><dt>Prompt del sistema</dt><dd>{nf.format(Math.round(chat.info.system_prompt.length / 4))} tok</dd></div>{/if}
          <div><dt>Herramientas</dt><dd>{n(chat.info.tools)}</dd></div>
          <div><dt>Skills</dt><dd>{n(chat.info.skills)}</dd></div>
          <div><dt>Mensajes</dt><dd>{chat.items.length}</dd></div>
          {#if u.total}<div><dt>Tokens totales</dt><dd>{nf.format(u.total)}</dd></div>{/if}
          {#if u.cache_read}<div><dt>Caché leída</dt><dd>{nf.format(u.cache_read)}</dd></div>{/if}
          {#if u.compressions}<div><dt>Compactaciones</dt><dd>{u.compressions}</dd></div>{/if}
        </dl>
      {:else}<p class="muted">Sin chat abierto.</p>{/if}

      <p class="label">Conectores</p>
      {#each chat?.info.mcp_servers ?? [] as m}
        <dl><div><dt>{m.name}</dt><dd class:err={m.error || (m.status && m.status !== 'connected' && m.status !== 'ok')}>{m.error ? 'error' : m.status ?? '—'}{m.tool_count != null ? ` · ${m.tool_count}` : ''}</dd></div></dl>
      {:else}<p class="muted">Ninguno conectado.</p>{/each}
    </aside>
  </div>
{/if}

{#if dialog.msg}
  <div class="dlg-bg" role="presentation">
    <div class="dlg" role="alertdialog" tabindex="-1" aria-modal="true" use:trap onkeydown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); dialog.close(false) } }}>
      <p>{dialog.msg}</p>
      {#if dialog.input !== null}
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={dialog.input} autofocus aria-label={dialog.msg} onkeydown={(e) => e.key === 'Enter' && dialog.close(true)} />
      {/if}
      <div>
        {#if dialog.ask}<button class="ghost" onclick={() => dialog.close(false)}>Cancelar</button>{/if}
        <button onclick={() => dialog.close(true)}>{dialog.ask ? 'Aceptar' : 'Cerrar'}</button>
      </div>
    </div>
  </div>
{/if}

{#if editing}
  <div class="img-ed" role="dialog" aria-modal="true" aria-label="Editar imagen" tabindex="-1" onkeydown={(e) => e.key === 'Escape' && (editing = null)} use:trap><ImageEditor src={editing.src} onsave={saveEdit} oncancel={() => (editing = null)} /></div>
{/if}

<style>
  .img-ed { position: fixed; inset: 0; z-index: 90; background: var(--bg, #111); }
  .thumb { width: 36px; height: 36px; object-fit: cover; border-radius: 4px; flex: none; }
  .chips li { align-items: center; padding-left: 4px; }
  .chips .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 14rem; }
  .att-img { display: block; max-width: 100%; height: auto; box-sizing: border-box; max-height: 240px; border-radius: 6px; margin-top: 6px; }
  .att-file { display: block; margin-top: 4px; }
  .thread :global(.col) { padding-bottom: 48px; }
  .composer .box :global(.icon-btn), .top :global(.icon-btn) { width: 30px; height: 30px; padding: 0; justify-content: center; align-items: center; }
  .box .actions { align-self: flex-end; align-items: center; height: calc(2.4em + 2px); padding: 0; }
  .box .actions :global(.ic), .top :global(.ic) { width: 16px; height: 16px; display: block; }
  .box .actions :global(.send) { width: 30px; height: 30px; }
  .dlg-bg { position: fixed; inset: 0; background: #0008; display: grid; place-items: center; z-index: 100; }
  .dlg { background: var(--bg); color: inherit; padding: 20px; border: 1px solid var(--line); border-radius: var(--radius-lg); box-shadow: var(--shadow); max-width: min(28rem, 90vw); }
  .dlg input { width: 100%; margin: 0 0 .75rem; }
  .dlg div { display: flex; gap: .5rem; justify-content: flex-end; }
</style>
