<script lang="ts">
  import '../app.css'
  import { onMount } from 'svelte'
  let { children } = $props()
  // Shell Android: el puente nativo comprueba si hay APK nuevo en <hub>/shell/ (no existe en navegador ni en escritorio).
  onMount(() => (window as { HermesUpdater?: { check(): void } }).HermesUpdater?.check())
</script>

{@render children()}
