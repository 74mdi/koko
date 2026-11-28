<script lang="ts">
  import '$lib/site.css';
  import '$lib/app.css';
  import { onMount } from 'svelte';
  import { apply } from '$lib/ui.svelte';
  let { children } = $props();
  onMount(() => {
    apply();
    if (!import.meta.env.DEV && 'serviceWorker' in navigator) void navigator.serviceWorker.register('/service-worker.js').catch(() => {});
  });
</script>

<svelte:head><title>Koko</title><meta name="robots" content="noindex" /></svelte:head>
{@render children()}
