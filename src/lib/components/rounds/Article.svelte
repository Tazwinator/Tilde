<script lang="ts">
  import { articleReason } from "$lib/articles";
  import { playRoundAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Round } from "$lib/contract";
  import { optionFromKey } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "article" }>;

  let {
    round,
    onAnswered,
  }: {
    round: RoundT;
    onAnswered: OnAnswered;
  } = $props();

  // always in this order, so that the hand learns where each one is
  const ARTICLES = ["el", "la"];

  let chosen = $state<string | null>(null);
  const reason = $derived(articleReason(round));

  function pick(article: string) {
    if (chosen !== null) return;
    chosen = article;
    const correct = article === round.article;
    if (correct) sfx.correct(0);
    else sfx.wrong();
    // the two together, which is how the noun is best learned
    playRoundAudio(round.audioBase64, `${round.article} ${round.noun}`);
    onAnswered(correct, { given: article });
  }

  function onKey(e: KeyboardEvent) {
    if (chosen !== null) return;
    const option = optionFromKey(e.key, ARTICLES.length);
    if (option !== null) pick(ARTICLES[option]);
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold phone:mb-4 phone:text-2xl">¿«El» o «la»?<En text="«El» or «la»: which one goes with it?" /></h1>
  <div class="card mb-6 p-6 text-center phone:mb-4 phone:p-4">
    <p class="text-4xl font-black leading-snug [overflow-wrap:anywhere] phone:text-3xl">
      {#if chosen === null}<span class="text-white/40">___</span>{:else}<span class="anim-pop inline-block text-lime-500">{round.article}</span>{/if}
      {round.noun}
    </p>
    <!-- There from the start: "la frente" is one thing and "el frente"
      another, and the meaning is not what is asked. -->
    <p class="mt-2 text-lg text-white/55">{round.gloss}</p>
  </div>
  <div class="grid grid-cols-2 gap-4 phone:gap-3">
    {#each ARTICLES as article, i (article)}
      <button
        class="min-h-24 rounded-3xl border-2 px-5 py-4 text-4xl font-black transition-all duration-150
          {chosen === null
          ? 'border-white/10 bg-white/5 hover:-translate-y-0.5 hover:border-grape-400/60 hover:bg-white/10'
          : article === round.article
            ? 'anim-reveal border-lime-500 bg-lime-500/25 shadow-lg shadow-lime-500/20'
            : article === chosen
              ? 'anim-shake border-coral-500 bg-coral-500/25'
              : 'border-white/5 bg-white/[0.02] opacity-40'}"
        disabled={chosen !== null}
        onclick={() => pick(article)}
      >
        <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{i + 1}</span>{article}
      </button>
    {/each}
  </div>
  {#if chosen !== null && chosen !== round.article}
    <div class="anim-rise mt-5 flex items-start gap-3 rounded-2xl bg-white/5 p-4 text-left" aria-live="polite">
      <div class="min-w-0 flex-1">
        <p class="text-lg"><English text={{ es: `💡 ${reason.es}`, en: reason.en }} class="text-white/85" /></p>
      </div>
      <EnglishButton />
    </div>
  {/if}
</div>
