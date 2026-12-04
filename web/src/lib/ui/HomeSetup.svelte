<script lang="ts">
  // Setup del Home (primera apertura): quién sos, cómo es tu agente (personalidad vía personaje de ficción), estética y modelo.
  // Persistencia: el agente es un bot personal (perfil de Hermes); la estética va al tema de Home; la marca de "hecho" a `_global`.
  import { hub } from '../hub.svelte'
  import { bots } from '../bots.svelte'
  import { models } from '../models.svelte'
  import { projects } from '../projects.svelte'
  import { Chat } from '../chat.svelte'
  import { setupTokens, type Scheme } from '../theme'

  let { ondone }: { ondone: () => void } = $props()

  const STEPS = ['Bienvenida', 'Tu agente', 'Personalidad', 'Estética', 'Modelo', 'Listo']
  const TRAITS = ['directo', 'cálido', 'curioso', 'con humor', 'formal', 'conciso', 'detallista', 'paciente', 'crítico', 'creativo']
  const ACCENTS = ['#1a1a1a', '#c4402f', '#d9822b', '#2f9a55', '#2b7fd9', '#8a5cd0', '#d94f8b']
  const SHAPES = { Cuadrada: { '--radius': '0px', '--radius-sm': '0px', '--radius-lg': '0px' }, Suave: { '--radius': '6px', '--radius-sm': '4px', '--radius-lg': '8px' }, Redonda: { '--radius': '14px', '--radius-sm': '9px', '--radius-lg': '20px' }, Chaflán: { '--radius': '0px', '--radius-sm': '0px', '--radius-lg': '0px', '--cut': '10px' } } as Record<string, Record<string, string>>
  const FONTS = { Sistema: 'system-ui, -apple-system, "Segoe UI", Roboto, sans-serif', Serif: 'Georgia, "Times New Roman", serif', Mono: 'ui-monospace, "SF Mono", Menlo, Consolas, monospace', Humanista: '"Gill Sans", "Trebuchet MS", Candara, sans-serif' } as Record<string, string>
  const SIZES = { Compacta: '13px', Normal: '14px', Amplia: '16px' } as Record<string, string>

  let step = $state(0)
  let me = $state('')
  let agent = $state('')
  let traits = $state<string[]>([])
  let character = $state('')
  let busy = $state(false)
  let error = $state('')

  let chat = $state<Chat | null>(null)
  let created = $state(false)
  let described = $state('') // descripción propuesta por el agente
  let approved = $state(false)
  let base = $state(Infinity) // items del chat antes de pedir la descripción: solo cuenta lo posterior

  let scheme = $state<Scheme>('auto')
  let accent = $state(ACCENTS[0])
  let shape = $state('Suave')
  let font = $state('Sistema')
  let size = $state('Normal')

  const slug = (s: string) => s.trim().toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9_-]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 32)
  const botName = $derived(slug(agent))
  const tokens = $derived({ ...setupTokens(accent, scheme), ...SHAPES[shape], '--font-sans': FONTS[font], '--text-size': SIZES[size] })

  // Vista previa en vivo: la página entera toma la estética mientras se elige.
  $effect(() => {
    if (step === 3) projects.theme = { ...projects.theme, ...tokens }
  })

  const canNext = $derived(step === 0 ? !!me.trim() : step === 1 ? !!botName : true)

  function seedSoul() {
    return `Sos ${agent.trim()}, el agente personal de ${me.trim()}.\nRasgos: ${traits.join(', ') || 'a tu criterio'}.\nPersonaje de referencia: ${character.trim()}.`
  }

  async function ensureBot() {
    if (!created) {
      await bots.create(projects.activeId ?? '', { name: botName, title: agent.trim(), soul: seedSoul(), scope: 'personal', ...models.pick })
      created = true
    }
    chat ??= new Chat(await bots.chat(botName))
  }

  async function describe() {
    busy = true
    error = ''
    approved = false
    try {
      await ensureBot()
      await chat!.sync()
      base = chat!.items.length
      chat!.send(`Mi personaje de referencia para vos es "${character.trim()}". Describí en primera persona, en 4 o 5 líneas y sin saludar, cómo sería tu personalidad y tu forma de hablar conmigo, inspirada en ese personaje y en los rasgos: ${traits.join(', ') || 'a tu criterio'}. Solo la descripción.`)
    } catch (e: any) {
      error = e.message
      busy = false
    }
  }

  // La respuesta llegó: el turno terminó.
  $effect(() => {
    if (!chat || chat.running) return
    const a = chat.items.length > base ? chat.items.findLast((it) => it.kind === 'assistant') : null
    if (a && 'text' in a && busy) {
      described = a.text.trim()
      busy = false
    }
  })

  async function approve() {
    busy = true
    error = ''
    try {
      const soul = `${seedSoul()}\n\nPersonalidad aprobada por ${me.trim()}:\n${described}`
      await hub.call('profiles.configure', { name: botName, soul })
      approved = true
      step++
    } catch (e: any) {
      error = e.message
    }
    busy = false
  }

  async function finish() {
    busy = true
    error = ''
    try {
      await projects.setTheme(tokens)
      await hub.call('hub.theme.set', { project: '_global', tokens: { '--hermes-setup': '1' }, merge: true })
      try { localStorage.setItem('hermes-home-setup', '1') } catch {}
      chat?.dispose()
      ondone()
    } catch (e: any) {
      error = e.message
      busy = false
    }
  }

  function next() {
    if (step === 2 && !approved) return approve()
    if (step === 4) models.choose(models.pick)
    step === STEPS.length - 1 ? finish() : step++
  }
  const toggle = (t: string) => (traits = traits.includes(t) ? traits.filter((x) => x !== t) : [...traits, t])
  const pickKey = (p: { model: string; provider: string }) => `${p.provider}|${p.model}`
</script>

<div class="setup" role="dialog" aria-modal="true" aria-label="Configuración inicial">
  <div class="card">
    <ol class="steps" aria-label="Progreso">
      {#each STEPS as s, i}<li class:on={i === step} class:done={i < step}>{s}</li>{/each}
    </ol>

    {#if step === 0}
      <h1>Bienvenido a Hermes</h1>
      <p class="muted">Vamos a dejar tu Home a tu gusto: cómo te llama el agente, cómo es, cómo se ve y qué modelo usa. Se puede cambiar después.</p>
      <label>¿Cómo te llamás?<input bind:value={me} placeholder="Tu nombre" autocomplete="off" /></label>
    {:else if step === 1}
      <h1>Tu agente</h1>
      <label>Nombre del agente <small class="muted">(letras y números; será el id de su perfil)</small>
        <input bind:value={agent} placeholder="Hermes" autocomplete="off" />
      </label>
      {#if agent.trim() && !botName}<p class="err">Usá al menos una letra o número.</p>{/if}
      <p class="label">Rasgos</p>
      <div class="chips">{#each TRAITS as t}<button type="button" class:sel={traits.includes(t)} onclick={() => toggle(t)}>{t}</button>{/each}</div>
    {:else if step === 2}
      <h1>Personalidad</h1>
      <p class="muted">Decime un personaje de ficción y {agent.trim() || 'tu agente'} se describe a sí mismo inspirado en él. Si te gusta, queda.</p>
      <label>Personaje<input bind:value={character} placeholder="Jarvis, Sherlock Holmes, Mafalda…" disabled={busy} /></label>
      {#if busy}<p class="muted"><span class="spinner"></span> {created ? 'Escribiendo la descripción…' : 'Creando al agente (puede tardar un poco)…'}</p>{/if}
      {#if described && !busy}<blockquote>{described}</blockquote>{/if}
      <div class="row">
        <button type="button" disabled={busy || !character.trim()} onclick={describe}>{described ? 'Otra versión / otro personaje' : 'Describir personalidad'}</button>
      </div>
    {:else if step === 3}
      <h1>Estética</h1>
      <p class="muted">La página cambia en vivo mientras elegís.</p>
      <p class="label">Tema</p>
      <div class="chips">{#each [['auto', 'Sistema'], ['light', 'Claro'], ['dark', 'Oscuro']] as [v, l]}<button type="button" class:sel={scheme === v} onclick={() => (scheme = v as Scheme)}>{l}</button>{/each}</div>
      <p class="label">Color de acento</p>
      <div class="chips">
        {#each ACCENTS as c}<button type="button" class="sw" class:sel={accent === c} style:background={c} aria-label={c} onclick={() => (accent = c)}></button>{/each}
        <input type="color" bind:value={accent} aria-label="Color propio" />
      </div>
      <p class="label">Forma</p>
      <div class="chips">{#each Object.keys(SHAPES) as k}<button type="button" class:sel={shape === k} onclick={() => (shape = k)}>{k}</button>{/each}</div>
      <p class="label">Tipografía</p>
      <div class="chips">{#each Object.keys(FONTS) as k}<button type="button" class:sel={font === k} style:font-family={FONTS[k]} onclick={() => (font = k)}>{k}</button>{/each}</div>
      <p class="label">Densidad</p>
      <div class="chips">{#each Object.keys(SIZES) as k}<button type="button" class:sel={size === k} onclick={() => (size = k)}>{k}</button>{/each}</div>
    {:else if step === 4}
      <h1>Modelo</h1>
      <p class="muted">Modelo por defecto para tus chats nuevos.</p>
      <select value={pickKey(models.pick)} onchange={(e) => { const [provider, model] = e.currentTarget.value.split('|'); models.pick = { provider, model } }}>
        {#if !models.options.some((o) => pickKey(o) === pickKey(models.pick))}<option value={pickKey(models.pick)}>{models.pick.model}</option>{/if}
        {#each models.options as o}<option value={pickKey(o)}>{o.model} · {o.provider}</option>{/each}
      </select>
    {:else}
      <h1>Todo listo, {me.trim()}</h1>
      <ul>
        <li><b>{agent.trim()}</b> es tu agente{character.trim() ? `, a lo ${character.trim()}` : ''}. Lo encontrás en Bots.</li>
        <li>Estética: tema {scheme === 'auto' ? 'del sistema' : scheme === 'dark' ? 'oscuro' : 'claro'}, forma {shape.toLowerCase()}, tipografía {font.toLowerCase()}.</li>
        <li>Modelo: {models.pick.model}.</li>
      </ul>
    {/if}

    {#if error}<p class="err">{error}</p>{/if}
    <div class="row nav">
      {#if step > 0}<button type="button" class="ghost" disabled={busy} onclick={() => step--}>Atrás</button>{/if}
      <span class="spacer"></span>
      <button class="primary" disabled={busy || (step === 2 ? !described : !canNext)} onclick={next}>
        {step === STEPS.length - 1 ? (busy ? 'Guardando…' : 'Empezar') : step === 2 && !approved ? 'Me gusta, usar esta' : 'Siguiente'}
      </button>
    </div>
  </div>
</div>

<style>
  .setup { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; padding: 16px; background: color-mix(in oklab, var(--bg) 78%, transparent); overflow: auto; }
  .card { width: min(560px, 100%); display: grid; gap: 12px; padding: 24px; background: var(--bg); border: var(--border-w) solid var(--line); border-radius: var(--radius-lg); box-shadow: var(--shadow); }
  h1 { margin: 0; font: 600 1.4em/1.2 var(--font-display); }
  p { margin: 0; }
  label { display: grid; gap: 6px; font-weight: 500; }
  .steps { display: flex; flex-wrap: wrap; gap: 4px 12px; margin: 0; padding: 0; list-style: none; font-size: 12px; color: var(--muted); }
  .steps .on { color: var(--fg); font-weight: 600; }
  .steps .done { text-decoration: line-through; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .chips button.sel { background: var(--accent); color: var(--accent-fg); border-color: transparent; }
  .sw { width: 26px; height: 26px; padding: 0; border-radius: 50%; }
  .sw.sel { outline: 2px solid var(--fg); outline-offset: 2px; }
  input[type='color'] { width: 34px; height: 28px; padding: 0; }
  blockquote { margin: 0; padding: 10px 12px; border-left: 3px solid var(--accent); background: var(--surface); white-space: pre-wrap; }
  .row { display: flex; flex-wrap: wrap; gap: 8px; }
  .nav { margin-top: 6px; }
  .label { margin: 4px 0 0; }
  .err { color: var(--danger); }
  ul { margin: 0; padding-left: 18px; display: grid; gap: 6px; }
</style>
