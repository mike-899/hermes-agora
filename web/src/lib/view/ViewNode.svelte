<script lang="ts">
  // Dibuja un nodo del layout de una vista. Los widgets salen como `.hw-widget` y los monta widgetHost.
  import { md } from '$lib/markdown'
  import { resolve, text, nodes, type Node } from './bind'
  import Self from './ViewNode.svelte'
  import Whiteboard from '$lib/wb/Whiteboard.svelte'
  import { views } from './views.svelte'

  let { node, state: data, item = undefined }: { node: Node; state: unknown; item?: unknown } = $props()

  const n = $derived(resolve(node, data, item) as Record<string, any>)
  let tab = $state(0)

  const cols = (c: unknown) =>
    typeof c === 'number' ? `repeat(${Math.max(1, Math.min(12, c))}, minmax(0, 1fr))` : `repeat(auto-fill, minmax(min(${/^\d+px$/.test(String(c)) ? c : '220px'}, 100%), 1fr))`
  const gap = (g: unknown) => `${typeof g === 'number' ? Math.min(g, 64) : 12}px`
  const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : [])
  const keys = (rows: unknown[]) => [...new Set(rows.flatMap((r) => (r && typeof r === 'object' ? Object.keys(r) : [])))]
</script>

{#if n.type === 'stack'}
  <div class="v-stack" style:flex-direction={n.direction === 'row' ? 'row' : 'column'} style:gap={gap(n.gap)}>
    {#each nodes(node.children) as c, i (i)}<Self node={c} state={data} {item} />{/each}
  </div>
{:else if n.type === 'grid'}
  <div class="v-grid" style:grid-template-columns={cols(n.columns)} style:gap={gap(n.gap)}>
    {#each nodes(node.children) as c, i (i)}<Self node={c} state={data} {item} />{/each}
  </div>
{:else if n.type === 'tabs'}
  {@const tabs = list(node.tabs) as Record<string, any>[]}
  <div class="v-tabs">
    <div class="v-tabbar" role="tablist">
      {#each tabs as t, i (i)}
        <button role="tab" aria-selected={tab === i} class:on={tab === i} onclick={() => (tab = i)}>{text(resolve(t.label, data, item))}</button>
      {/each}
    </div>
    {#if tabs[tab]}{#each nodes(tabs[tab].children) as c, i (i)}<Self node={c} state={data} {item} />{/each}{/if}
  </div>
{:else if n.type === 'each'}
  {#each list(n.items) as it, i (i)}<Self node={node.node as Node} state={data} item={it} />{/each}
{:else if n.type === 'widget'}
  {@const spec = JSON.stringify({ id: n.widget, params: n.params ?? {} })}
  {#key spec}<div class="hw-widget" data-spec={spec}></div>{/key}
{:else if n.type === 'whiteboard'}
  {#if views.current}{#key views.current.view_id}<div class="v-wb"><Whiteboard project={views.current.view_id} /></div>{/key}{/if}
{:else if n.type === 'markdown'}
  <div class="v-md md">{@html md.render(text(n.text))}</div>
{:else if n.type === 'heading'}
  <svelte:element this={`h${Math.min(4, Math.max(1, Number(n.level) || 2))}`} class="v-heading">{text(n.text)}</svelte:element>
{:else if n.type === 'stat'}
  <div class="v-stat">
    <span class="v-stat-label">{text(n.label)}</span>
    <b class="v-stat-value">{text(n.value)}</b>
    {#if n.hint != null}<span class="v-stat-hint">{text(n.hint)}</span>{/if}
  </div>
{:else if n.type === 'list'}
  <ul class="v-list">
    {#each list(n.items) as it, i (i)}<li>{text(n.text ? resolve(n.text, data, it) : it)}</li>{/each}
  </ul>
{:else if n.type === 'table'}
  {@const rows = list(n.rows)}
  {@const cs = list(n.columns).length ? list(n.columns).map(String) : keys(rows)}
  <div class="v-table-wrap">
    <table class="v-table">
      <thead><tr>{#each cs as c}<th>{c}</th>{/each}</tr></thead>
      <tbody>{#each rows as r, i (i)}<tr>{#each cs as c}<td>{text((r as any)?.[c])}</td>{/each}</tr>{/each}</tbody>
    </table>
  </div>
{:else}
  <div class="v-unknown">Nodo desconocido: {text(n.type)}</div>
{/if}

<style>
  .v-wb { height: 72vh; min-height: 360px; display: flex; flex-direction: column; }
  .v-wb > :global(.wb) { flex: 1; min-height: 0; }
  .v-wb { height: min(100%, 80vh); min-height: 420px; display: flex; flex-direction: column; flex: 1; }
  .v-wb > :global(.wb) { flex: 1; min-height: 0; }
</style>
