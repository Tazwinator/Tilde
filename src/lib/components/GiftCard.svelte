<script lang="ts">
  import { playRoundAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Gift } from "$lib/contract";

  // An expression that a level brought. Its English is a tap away, like that
  // of every other text: the Spanish that explains it can be read first.
  let {
    gift,
    compact = false,
  }: {
    gift: Gift;
    /** where it is handed over: there is little room, and its example is on its page */
    compact?: boolean;
  } = $props();

  let english = $state(false);
</script>

<article class="w-full rounded-3xl border border-mango-500/30 bg-mango-500/10 text-left {compact ? 'p-4 short:p-3' : 'p-5 phone:p-4'}">
  <div class="flex items-start gap-3">
    <button
      class="pressable flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-white/10 text-base hover:bg-white/20 touch:h-11 touch:w-11"
      aria-label="Escuchar «{gift.es}»"
      onclick={() => playRoundAudio(null, gift.es)}
    >
      🔊
    </button>
    <div class="min-w-0 flex-1">
      <p class="text-sm font-bold text-white/60">
        {compact ? "🎁 Un regalo para ti" : `Nivel ${gift.level}`}<En text={compact ? "A gift for you" : `Level ${gift.level}`} shown={english} small />
      </p>
      <h3 class="text-xl font-extrabold text-mango-500 [overflow-wrap:anywhere]">{gift.es}</h3>
      {#if english}
        <p class="text-base text-tubo-500/90" lang="en">
          {gift.en}
          {#if gift.literal}<span class="text-white/50">(word for word: {gift.literal})</span>{/if}
        </p>
      {/if}
    </div>
    <EnglishButton bind:shown={english} />
  </div>
  <p class="text-white/80 {compact ? 'mt-2 text-base' : 'mt-3 text-lg'}">{gift.when.es}</p>
  {#if english}
    <p class="text-base text-tubo-500/90" lang="en">{gift.when.en}</p>
  {/if}
  {#if !compact}
    <div class="mt-2 border-l-2 border-mango-500/40 pl-3">
      <p class="text-base text-white/70">
        {gift.example.es}
        <button
          class="pressable relative min-h-0 px-1 after:absolute after:-inset-x-2.5 after:-inset-y-3"
          aria-label="Escuchar ejemplo"
          onclick={() => playRoundAudio(null, gift.example.es)}>🔊</button
        >
      </p>
      {#if english}
        <p class="text-base text-tubo-500/90" lang="en">{gift.example.en}</p>
      {/if}
      {#if gift.author}
        <p class="text-xs text-white/40">{gift.author}, Tatoeba</p>
      {/if}
    </div>
  {/if}
</article>
