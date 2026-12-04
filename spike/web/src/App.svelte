<script>
  import MarkdownIt from 'markdown-it'

  // html:false → el HTML crudo del modelo se escapa; así {@html} solo recibe lo que genera markdown-it.
  const md = new MarkdownIt({ linkify: true, breaks: true, html: false })

  let token = $state(localStorage.getItem('hub-token') ?? '')
  let tokenInput = $state('')
  let status = $state('desconectado')
  let msgs = $state([])
  let text = $state('')
  let busy = $state(false)
  let ttft = $state(null)
  let model = $state('')
  let main

  let ws = null, sid = localStorage.getItem('hub-sid'), nextId = 1, sentAt = 0, raf = 0, retry = 0, closing = false
  const pending = new Map()
  let cur = null // mensaje del asistente en streaming

  const rpc = (method, params) => new Promise((res) => {
    const id = nextId++
    pending.set(id, res)
    ws.send(JSON.stringify({ jsonrpc: '2.0', id, method, params }))
  })

  function paint() {
    if (raf) return
    // setTimeout y no requestAnimationFrame: rAF no corre con la pestaña oculta (celular en segundo plano).
    raf = setTimeout(() => {
      raf = 0
      if (cur) cur.html = md.render(cur.text)
      main?.scrollTo({ top: main.scrollHeight })
    }, 33)
  }

  function connect() {
    closing = false
    status = 'conectando…'
    ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws`, ['hub-v1', `hub-token.${token}`])
    ws.onopen = () => trace('ws.open')
    ws.onclose = () => {
      trace('ws.close')
      status = 'desconectado'
      busy = false
      if (!closing && token) setTimeout(connect, Math.min(1000 * 2 ** retry++, 8000))
    }
    ws.onmessage = (m) => {
      for (const line of String(m.data).split('\n').filter(Boolean)) onFrame(JSON.parse(line))
    }
  }

  async function onReady() {
    retry = 0
    // Reconexión: reanudar y reconstruir el hilo desde el servidor (spike: sin replay por secuencia).
    if (sid) {
      const r = await rpc('session.resume', { session_id: sid })
      if (!r.error) {
        msgs = (r.result.messages ?? [])
          .filter((x) => x.role === 'user' || x.role === 'assistant')
          .map((x) => {
            const t = typeof x.content === 'string' ? x.content : (x.text ?? '')
            return { role: x.role, text: t, html: x.role === 'assistant' ? md.render(t) : '' }
          })
        busy = !!r.result.running
        cur = null // el mensaje en curso quedó fuera de la lista reconstruida; el deltas/complete siguientes crean uno nuevo
        model = r.result.info?.model ?? '?'
        status = 'conectado'
        paint()
        return
      }
    }
    const c = await rpc('session.create', { request_id: crypto.randomUUID(), source: 'gui', title: 'hub-spike-' + Date.now(), model: 'claude-haiku-5-5', provider: 'anthropic', client: { name: 'hub-spike', version: '0' } })
    if (c.error) { status = 'error: ' + c.error.message; return }
    sid = c.result.session_id
    localStorage.setItem('hub-sid', sid)
    model = c.result.info?.model ?? '?'
    status = 'conectado'
  }

  const trace = (x) => (window.__ev ??= []).push([Math.round(performance.now()), x, document.visibilityState[0]])
  function onFrame(f) {
    if (f.params?.type !== 'message.delta') trace(f.params?.type ?? 'rpc')
    if (f.id && pending.has(f.id)) { pending.get(f.id)(f); pending.delete(f.id); return }
    const t = f.params?.type, p = f.params?.payload ?? {}
    if (t === 'gateway.ready') return void onReady()
    if (f.params?.session_id && f.params.session_id !== sid) return
    if (t === 'message.start') { cur = { role: 'assistant', text: '', html: '' }; msgs.push(cur); cur = msgs[msgs.length - 1] }
    else if (t === 'message.delta' && p.text) {
      if (!cur) { msgs.push({ role: 'assistant', text: '', html: '' }); cur = msgs[msgs.length - 1] }
      if (ttft === null) ttft = Math.round(performance.now() - sentAt)
      cur.text += p.text
      paint()
    } else if (t === 'tool.start') msgs.push({ role: 'note', text: `🔧 ${p.name}${p.context ? ' · ' + p.context : ''}` })
    else if (t === 'message.complete') {
      // El payload trae el texto completo: si la conexión se cortó a mitad del turno, converge igual.
      const full = typeof p.text === 'string' ? p.text : ''
      if (!cur && full) { msgs.push({ role: 'assistant', text: full, html: '' }); cur = msgs[msgs.length - 1] }
      if (cur) { cur.text = full || cur.text; cur.html = md.render(cur.text) }
      cur = null; busy = false; paint()
    }
  }

  async function send(e) {
    e?.preventDefault()
    const t = text.trim()
    if (!t || busy || status !== 'conectado') return
    text = ''; busy = true; ttft = null; cur = null; sentAt = performance.now()
    msgs.push({ role: 'user', text: t })
    paint()
    const r = await rpc('prompt.submit', { session_id: sid, submission_id: crypto.randomUUID(), text: t })
    if (r.error) { busy = false; msgs.push({ role: 'note', text: '⚠ ' + r.error.message }) }
  }

  function login(e) {
    e.preventDefault()
    token = tokenInput.trim()
    localStorage.setItem('hub-token', token)
    connect()
  }
  function logout() { closing = true; ws?.close(); localStorage.removeItem('hub-token'); localStorage.removeItem('hub-sid'); token = ''; sid = null; msgs = [] }
  function key(e) { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) send(e) }

  if (token) connect()
  // Para pruebas: cortar el socket sin cerrar la app.
  window.__drop = () => ws?.close()
</script>

{#if !token}
  <form class="gate" onsubmit={login}>
    <b>Hub</b>
    <input type="password" placeholder="token del Hub" bind:value={tokenInput} autocomplete="off" />
    <button>Entrar</button>
  </form>
{:else}
  <div class="app">
    <header>
      <span class="dot" class:on={status === 'conectado'}></span>
      <b>{status}</b>
      {#if model}<span>{model}</span>{/if}
      {#if ttft !== null}<span>primer texto: {ttft} ms</span>{/if}
      <span style="margin-left:auto"></span>
      <button style="padding:4px 10px" onclick={logout}>salir</button>
    </header>
    <main bind:this={main}>
      {#each msgs as m}
        {#if m.role === 'user'}<div class="msg user">{m.text}</div>
        {:else if m.role === 'note'}<div class="msg note">{m.text}</div>
        {:else}<div class="msg assistant">{@html m.html}</div>{/if}
      {/each}
    </main>
    <form onsubmit={send}>
      <textarea rows="2" placeholder="Escribí en markdown…" bind:value={text} onkeydown={key}></textarea>
      <button disabled={busy || status !== 'conectado'}>{busy ? '…' : 'Enviar'}</button>
    </form>
  </div>
{/if}
