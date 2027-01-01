<script lang="ts">
  import { onMount } from "svelte";
  import { playRoundAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import Hear from "$lib/components/Hear.svelte";
  import type { Bilingual, Round } from "$lib/contract";
  import { fitWord, textSize } from "$lib/defs";
  import { optionFromKey } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "choice" }>;

  let {
    round,
    definitionLang = "en",
    onAnswered,
  }: {
    round: RoundT;
    definitionLang?: string;
    onAnswered: OnAnswered;
  } = $props();

  let chosen = $state<number | null>(null);
  // what is asked about is a whole sentence, which stands on its own
  const isSentence = $derived(round.grammar !== null || (round.wordId === 0 && round.phrase === null));
  const answerText = $derived(round.options[round.answerIndex]);
  const question = $derived.by((): Bilingual => {
    const { prompt } = round;
    if (round.promptLang === "es") {
      if (isSentence) return { es: "¿Qué significa?", en: "What does it mean?" };
      return { es: `¿Qué significa «${prompt}»?`, en: `What does «${prompt}» mean?` };
    }
    // the prompt is a Spanish definition, but a phrase's meaning is always in English
    if (definitionLang === "es" && !round.phrase) return { es: `¿Qué palabra significa «${prompt}»?`, en: `Which word means «${prompt}»?` };
    return { es: `¿Cómo se dice «${prompt}»?`, en: `How do you say «${prompt}»?` };
  });

  // The round's audio is the Spanish word. As the question it is heard at
  // once; as the answer, only when it has been given.
  const heardFirst = $derived(round.promptLang === "es");

  onMount(() => {
    if (heardFirst) playRoundAudio(round.audioBase64, round.prompt);
  });

  function pick(i: number) {
    if (chosen !== null) return;
    chosen = i;
    const correct = i === round.answerIndex;
    if (correct) sfx.correct(0);
    else sfx.wrong();
    if (!heardFirst) playRoundAudio(round.audioBase64, answerText);
    onAnswered(correct, { given: round.options[i] });
  }

  function onKey(e: KeyboardEvent) {
    if (chosen !== null) return;
    const option = optionFromKey(e, round.options.length);
    if (option !== null) pick(option);
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold [overflow-wrap:anywhere] phone:mb-4 phone:text-2xl">{question.es}<En text={question.en} /></h1>
  {#if isSentence}
    <p class="card mb-6 p-6 text-center text-2xl font-bold leading-relaxed phone:mb-4 phone:p-4 phone:text-xl">{round.prompt}</p>
  {/if}
  {#if heardFirst}
    <p class="-mt-3 mb-5 text-center phone:-mt-1 phone:mb-3"><Hear text={round.prompt} audio={round.audioBase64} /></p>
  {/if}
  <div class="grid grid-cols-2 gap-4 max-sm:grid-cols-1 phone:gap-3">
    {#each round.options as opt, i (i)}
      <button
        class="@container anim-pop min-h-24 rounded-3xl border-2 px-5 py-4 phone:min-h-15 phone:py-3 {textSize(opt)} font-bold transition-all duration-150
          {chosen === null
          ? 'border-white/10 bg-white/5 hover:-translate-y-0.5 hover:border-grape-400/60 hover:bg-white/10'
          : i === round.answerIndex
            ? 'anim-reveal border-lime-500 bg-lime-500/25 shadow-lg shadow-lime-500/20'
            : i === chosen
              ? 'anim-shake border-coral-500 bg-coral-500/25'
              : 'border-white/5 bg-white/[0.02] opacity-40'}"
        disabled={chosen !== null}
        onclick={() => pick(i)}
      >
        <span class="fit-word" style={fitWord(opt)}>
          <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{i + 1}</span>{opt}
        </span>
      </button>
    {/each}
  </div>
</div>
