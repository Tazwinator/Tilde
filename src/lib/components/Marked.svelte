<script lang="ts">
  import { pieces } from "$lib/lessons";

  // A text of a lesson: what it has between asterisks stands out.
  let { text }: { text: string } = $props();
</script>

{#each pieces(text) as piece, i (i)}{#if piece.strong}<strong class="font-extrabold text-mango-500">{piece.text}</strong>{:else}{piece.text}{/if}{/each}
