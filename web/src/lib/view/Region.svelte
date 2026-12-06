<!-- Región personalizada de la página (project_set_style → regions.top / regions.bottom): nodos de layout (widgets, markdown…) del proyecto. -->
<script lang="ts">
  import { projects } from '$lib/projects.svelte'
  import { widgetHost } from '$lib/widgetHost'
  import { nodes } from './bind'
  import ViewNode from './ViewNode.svelte'

  let { slot }: { slot: 'top' | 'bottom' } = $props()
  const list = $derived(nodes((projects.theme as Record<string, any>).$regions?.[slot]))
</script>

{#if list.length}
  <section class="region" aria-label="Región {slot}" use:widgetHost={{ project: projects.activeId, onPrompt: () => {} }}>
    {#each list as n, i (i)}<ViewNode node={n} state={null} />{/each}
  </section>
{/if}
