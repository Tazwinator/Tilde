<script lang="ts">
  // What the tab, the history and a bookmark call this page, and what a screen
  // reader says on arriving at it. Every page has one: without it, a page
  // would keep the name of the one before.
  let { is }: { is: string } = $props();
</script>

<svelte:head><title>{is} · Tilde</title></svelte:head>
