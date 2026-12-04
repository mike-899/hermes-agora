<script lang="ts">
  // Tarjeta para peticiones del gateway que esperan respuesta: clarify (preguntas) y secret (valor oculto).
  import type { ServerRequest } from '../chat.svelte'

  let { req, onanswer }: { req: ServerRequest; onanswer: (result: unknown) => void } = $props()

  type Q = { qid: string; question: string; choices?: string[]; multi_select?: boolean }
  const questions: Q[] = $derived(req.method === 'clarify' ? (req.params.questions ?? []) : [])
  let picked = $state<Record<string, string[]>>({})
  let other = $state<Record<string, string>>({})
  let secret = $state('')

  function ans(q: Q): string | null {
    const o = (other[q.qid] ?? '').trim()
    const p = picked[q.qid] ?? []
    if (q.multi_select) return p.length || o ? JSON.stringify(o ? [...p, o] : p) : null
    return o || p[0] || null
  }
  function toggle(q: Q, c: string) {
    const p = picked[q.qid] ?? []
    picked[q.qid] = q.multi_select ? (p.includes(c) ? p.filter((x) => x !== c) : [...p, c]) : [c]
    if (!q.multi_select) other[q.qid] = ''
  }
  const ready = $derived(questions.every((q) => ans(q)))

  function submit() {
    if (req.method === 'secret') {
      const value = secret
      secret = ''
      return onanswer({ value })
    }
    onanswer({ answers: Object.fromEntries(questions.map((q) => [q.qid, ans(q)])) })
  }
</script>

<div class="approval request" role="alertdialog" aria-label={req.method === 'secret' ? 'Dato secreto' : 'Pregunta del agente'}>
  {#if req.method === 'secret'}
    <b>El agente necesita un secreto{req.params.env_var ? ` (${req.params.env_var})` : ''}</b>
    {#if req.params.prompt}<p>{req.params.prompt}</p>{/if}
    <input type="password" bind:value={secret} autocomplete="off" aria-label="Valor del secreto" />
    <div class="row">
      <button class="primary" disabled={!secret} onclick={submit}>Guardar</button>
      <button class="ghost" onclick={() => onanswer({})}>Omitir</button>
    </div>
  {:else}
    <b>El agente pregunta</b>
    {#each questions as q (q.qid)}
      <fieldset>
        <legend>{q.question}</legend>
        {#if q.choices?.length}
          <div class="row">
            {#each q.choices as c}
              <button type="button" class:primary={(picked[q.qid] ?? []).includes(c)} aria-pressed={(picked[q.qid] ?? []).includes(c)} onclick={() => toggle(q, c)}>{c}</button>
            {/each}
          </div>
        {/if}
        <input bind:value={other[q.qid]} placeholder={q.choices?.length ? 'Otra respuesta…' : 'Tu respuesta…'} aria-label={q.question} />
      </fieldset>
    {/each}
    <div class="row">
      <button class="primary" disabled={!ready} onclick={submit}>Responder</button>
      <button class="ghost" onclick={() => onanswer({})}>Omitir</button>
    </div>
  {/if}
</div>

<style>
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: 6px; }
  legend { padding: 0; margin-bottom: 6px; }
</style>
