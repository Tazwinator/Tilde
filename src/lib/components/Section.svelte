<script lang="ts">
  import type { Snippet } from "svelte";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Bilingual } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";

  // A card with a title, and an "EN" for all that is in it.
  let {
    title,
    danger = false,
    control,
    children,
  }: {
    title: Bilingual;
    danger?: boolean;
    /** a switch, beside the title */
    control?: Snippet;
    children: Snippet;
  } = $props();

  ownEnglish();
</script>

<section class="card p-6 phone:p-5 {danger ? 'border-coral-500/40' : ''}">
  <div class="flex items-start gap-4 phone:gap-3">
    <h2 class="min-w-0 flex-1 text-2xl font-extrabold {danger ? 'text-coral-500' : ''}">{title.es}<En text={title.en} /></h2>
    <span class="mt-0.5"><EnglishButton /></span>
    {@render control?.()}
  </div>
  {@render children()}
</section>
