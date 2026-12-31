<script lang="ts">
  import { onMount } from "svelte";
  import type { Round, WordCard } from "$lib/contract";
  import { articleNote, fitWord, glossText, posLabel } from "$lib/defs";
  import { playRoundAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import { activates } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  // The card of a word that the player keeps missing: NewWord's, seen again.
  // If they keep taking it for another word, the two are side by side.
  type RoundT = Extract<Round, { type: "tricky_word" }>;

  let {
    round,
    definitionLang,
    onAnswered,
  }: {
    round: RoundT;
    definitionLang: string;
    onAnswered: OnAnswered;
  } = $props();

  const note = $derived(articleNote(round.word));

  onMount(() => playRoundAudio(round.audioBase64, round.word.lemma));

  let answered = false;

  function answer() {
    if (answered) return;
    answered = true;
    sfx.pop();
    onAnswered(true);
  }

  function onKey(e: KeyboardEvent) {
    if (!activates(e)) return;
    e.preventDefault();
    answer();
  }
</script>

<svelte:window onkeydown={onKey} />

{#snippet example(es: string, en: string | null)}
  <div class="flex items-center justify-center gap-2">
    <button
      class="pressable rounded-full bg-white/10 px-3 py-1 text-sm font-bold hover:bg-white/20 phone:h-11 phone:w-11 phone:shrink-0"
      aria-label="Escuchar ejemplo"
      onclick={() => playRoundAudio(null, es)}
    >
      🔊
    </button>
    <p class="min-w-0 text-lg italic [overflow-wrap:anywhere]">"{es}"</p>
  </div>
  {#if en}
    <p class="mt-1 text-base text-white/55">{en}</p>
  {/if}
{/snippet}

<!-- with "Español primero" it is a definition in Spanish -->
{#snippet meaning(word: WordCard)}
  {glossText(word, definitionLang)}{#if glossText(word, definitionLang) !== word.glossEn}<En text={word.glossEn} />{/if}
{/snippet}

{#snippet one(word: WordCard, es: string | null, en: string | null)}
  <div class="@container rounded-2xl bg-white/5 p-5 phone:p-3">
    <button class="pressable w-full" aria-label="Escuchar {word.lemma}" onclick={() => playRoundAudio(null, word.lemma)}>
      <h2 class="text-4xl font-black tracking-tight phone:text-3xl">
        <span class="fit-word" style={fitWord(word.lemma)}>
          {#if word.article}<span class="text-white/45">{word.article}</span>{" "}{/if}{word.lemma}
        </span>
      </h2>
    </button>
    <p class="mt-2 mb-3 text-xl font-bold text-grape-400 phone:mt-1 phone:mb-2 phone:text-lg">{@render meaning(word)}</p>
    {#if es}{@render example(es, en)}{/if}
  </div>
{/snippet}

{#if round.mixedUp}
  <div class="card anim-pop mx-auto max-w-2xl p-8 text-center short:p-6 phone:p-4">
    <h1 class="text-lg font-bold uppercase tracking-widest text-tubo-500">👀 ¿Cuál es cuál?<En text="Which is which?" /></h1>
    <p class="mt-2 text-lg text-white/70">
      A veces confundes estas dos. Míralas juntas.<En text="You sometimes mix these two up. Look at them together." />
    </p>
    <div class="mt-5 grid grid-cols-1 gap-4 sm:grid-cols-2 phone:mt-3 phone:gap-2.5">
      {@render one(round.word, round.exampleEs, round.exampleEn)}
      {@render one(round.mixedUp.word, round.mixedUp.exampleEs, round.mixedUp.exampleEn)}
    </div>
    {@render button()}
  </div>
{:else}
  <div class="@container card anim-pop mx-auto max-w-xl p-8 text-center short:p-6 phone:p-5">
    <p class="text-lg font-bold uppercase tracking-widest text-tubo-500">👀 Mírala otra vez<En text="Look at it again" /></p>
    <h1 class="anim-pop my-5 text-6xl font-black tracking-tight text-balance short:my-3 phone:my-3 phone:text-5xl">
      <span class="fit-word" style={fitWord(round.word.lemma)}>
        {#if round.word.article}<span class="text-white/45">{round.word.article}</span>{" "}{/if}{round.word.lemma}
      </span>
    </h1>
    {#if round.word.ipa}
      <p class="-mt-3 mb-3 text-lg text-white/45 short:-mt-2 short:mb-1">{round.word.ipa}</p>
    {/if}
    {#if round.word.pos}
      <p class="mb-2 text-sm font-semibold uppercase text-white/40">
        {posLabel(round.word.pos, round.word.gender).es}<En text={posLabel(round.word.pos, round.word.gender).en} small />
      </p>
    {/if}
    {#if note}
      <p class="mb-2 text-base font-semibold"><English text={note} class="text-tubo-500" /></p>
    {/if}
    <p class="text-2xl font-bold text-grape-400">{@render meaning(round.word)}</p>
    {#if round.synonyms.length > 0}
      <p class="mt-2 text-lg text-white/60">Sinónimos: <span class="font-bold text-white/80">{round.synonyms.join(", ")}</span><En text="Words that mean the same" /></p>
    {/if}
    {#if round.exampleEs}
      <div class="mt-6 rounded-2xl bg-white/5 p-4 short:mt-4 phone:mt-4 phone:p-3">{@render example(round.exampleEs, round.exampleEn)}</div>
    {/if}
    {@render button()}
  </div>
{/if}

{#snippet button()}
  <button
    class="pressable mt-8 w-full rounded-3xl bg-gradient-to-r from-lime-500 to-emerald-500 py-4 text-2xl font-extrabold text-night-900 shadow-xl shadow-lime-500/30 hover:brightness-110 short:mt-5 phone:mt-4"
    onclick={answer}
  >
    ¡Lo tengo! 💪 <span class="key-hint ml-1 text-base font-bold text-night-900/50" aria-hidden="true">Enter</span><En text="Got it!" plain />
  </button>
{/snippet}
