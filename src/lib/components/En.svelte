<script lang="ts">
  import { englishHere } from "$lib/english.svelte";

  // The English of the Spanish it stands under, while that is asked for. For
  // a text in the markup or on a button; `English` is for one that comes in
  // both languages. Without a text (the player's own have none) it is nothing.
  let {
    text,
    shown,
    plain = false,
    small = false,
  }: {
    text: string | null | undefined;
    /** left out: whatever the "EN" of this part of the screen says */
    shown?: boolean;
    /** on a coloured button or chip: in the colour of its text */
    plain?: boolean;
    small?: boolean;
  } = $props();

  const here = englishHere();
</script>

{#if text && (shown ?? here.shown)}
  <span
    class="block text-balance font-semibold normal-case [p>&]:font-normal leading-snug tracking-normal {small ? 'text-sm' : 'text-base'} {plain ? 'opacity-80' : 'text-tubo-500/90'}"
    lang="en">{text}</span
  >
{/if}
