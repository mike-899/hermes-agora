<script lang="ts">
  import '../app.css'
  import { onMount } from 'svelte'
  import { updater } from '$lib/update.svelte'
  import { applyAppearance, loadAppearance } from '$lib/appearance'
  let { children } = $props()
  onMount(() => applyAppearance(loadAppearance()))
  // Shell de escritorio y Android: busca versión nueva al abrir y cada hora; el aviso va arriba del perfil.
  onMount(() => updater.init())
</script>

{@render children()}
