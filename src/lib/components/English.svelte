<script lang="ts">
  import type { Bilingual } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";

  // A Spanish text with its English under it, while that is asked for.
  let {
    text,
    shown,
    class: look = "",
    small = false,
  }: {
    text: Bilingual;
    /** left out: whatever the "EN" of this part of the screen says */
    shown?: boolean;
    /** how the Spanish looks */
    class?: string;
    small?: boolean;
  } = $props();

  const here = englishHere();
</script>

<span class="block {look}" lang="es">{text.es}</span>
{#if (shown ?? here.shown) && text.en}
  <span class="mt-0.5 block text-tubo-500/90 {small ? 'text-sm' : 'text-base'}" lang="en">{text.en}</span>
{/if}
