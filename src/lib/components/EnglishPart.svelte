<script lang="ts">
  import type { Snippet } from "svelte";
  import { ownEnglish, type EnglishHelp } from "$lib/english.svelte";

  // A part of a page with an "EN" of its own, for a page long enough to need
  // several: the `EnglishButton` that stands in it answers for all of it. It
  // draws nothing itself.
  let { children }: { children: Snippet<[EnglishHelp]> } = $props();

  const english = ownEnglish();
</script>

{@render children(english)}
