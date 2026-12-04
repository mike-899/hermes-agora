<!-- Peticiones `chats.ask_private` de la instancia común. El dueño concede o niega y, si concede, escribe él mismo el extracto
     (el chat crudo no sale de su Hub). Oculto si no hay peticiones o el Hub no tiene commons. -->
<script lang="ts">
  import { hub } from '$lib/hub.svelte'
  import { onMount } from 'svelte'

  type Ask = { id: string; asker: string; owner: string; chat_id: string; question: string; status: string; answer: string | null }
  let asks = $state<Ask[]>([])
  let draft = $state<Record<string, string>>({})
  let err = $state('')

  async function load() {
    try { asks = (await hub.call('hub.commons.ask.list', {})) as Ask[] } catch { asks = [] }
  }
  async function run(m: string, p: Record<string, unknown>) {
    err = ''
    try { await hub.call(m as `hub.${string}`, p) } catch (e) { err = (e as Error).message }
    load()
  }
  onMount(() => {
    load()
    return hub.on((f) => f.method === 'event' && f.params?.type === 'hub.commons.changed' && load())
  })
  const open = $derived(asks.filter((a) => a.status !== 'denied' || a.asker === hub.device))
</script>

{#if open.length}
  <p class="label">Peticiones compartidas</p>
  {#each open as a (a.id)}
    <div class="ask">
      {#if a.owner === hub.device}
        <p><b>{a.asker}</b> pregunta sobre el chat <code>{a.chat_id || '—'}</code>: {a.question}</p>
        {#if a.status === 'pending'}
          <button onclick={() => run('hub.commons.ask.resolve', { id: a.id, allow: true })}>Permitir</button>
          <button class="ghost" onclick={() => run('hub.commons.ask.resolve', { id: a.id, allow: false })}>Negar</button>
        {:else if a.status === 'granted'}
          <textarea rows="3" placeholder="Extracto que compartís (máx. 4000 caracteres)" bind:value={draft[a.id]}></textarea>
          <button disabled={!draft[a.id]?.trim()} onclick={() => run('hub.commons.ask.answer', { id: a.id, extract: draft[a.id] })}>Enviar extracto</button>
        {:else}<p class="muted">Respondida.</p>{/if}
      {:else}
        <p>A <b>{a.owner}</b>: {a.question}</p>
        <p class="muted">{a.status}</p>
        {#if a.answer}<blockquote>{a.answer}</blockquote>{/if}
      {/if}
    </div>
  {/each}
  {#if err}<p class="muted">{err}</p>{/if}
{/if}

<style>
  .ask { border: 1px solid var(--line, #8884); border-radius: var(--radius-sm, 6px); padding: .5rem; margin-bottom: .5rem; }
  textarea { width: 100%; box-sizing: border-box; }
</style>
