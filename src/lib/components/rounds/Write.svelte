<script lang="ts">
  import { playRoundAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import TypedAnswer from "$lib/components/TypedAnswer.svelte";
  import type { Bilingual, Round } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { gradeWord, type Verdict } from "$lib/grading";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "write" }>;

  let {
    round,
    definitionLang = "en",
    onAnswered,
  }: {
    round: RoundT;
    definitionLang?: string;
    onAnswered: OnAnswered;
  } = $props();

  let typed = $state("");
  let verdict = $state<Verdict | null>(null);
  const english = englishHere();

  // the meaning is in Spanish if the player asked for that
  const question = $derived<Bilingual>(
    definitionLang === "es" && !round.phrase
      ? { es: `¿Qué palabra significa «${round.meaning}»?`, en: `Which word means «${round.meaning}»?` }
      : { es: `¿Cómo se dice «${round.meaning}»?`, en: `How do you say «${round.meaning}»?` },
  );

  function check() {
    // They came up with the word. What its spelling lacks is shown, and no miss.
    const how = gradeWord(typed, round.answer);
    verdict = how;
    if (how === "wrong") sfx.wrong();
    else sfx.correct(0);
    playRoundAudio(round.audioBase64, round.answer);
    onAnswered(how !== "wrong", { given: typed.trim(), hold: how === "slip" });
  }

  function dontKnow() {
    verdict = "wrong";
    sfx.click();
    playRoundAudio(round.audioBase64, round.answer);
    onAnswered(false, { dontKnow: true });
  }
</script>

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold [overflow-wrap:anywhere] phone:mb-4 phone:text-2xl">{question.es}<En text={question.en} /></h1>
  {#if round.sentenceEs}
    <div class="card mb-6 p-6 text-center phone:mb-3 phone:p-4">
      <p class="text-2xl font-bold leading-relaxed [overflow-wrap:anywhere] phone:text-xl">{round.sentenceEs}</p>
      <p class="mt-3 text-lg text-white/55 phone:mt-2">💡 {round.sentenceEn}</p>
    </div>
  {/if}

  <div class="mb-5 flex justify-center phone:mb-3">
    <span class="min-w-0 rounded-3xl bg-mango-500/15 px-5 py-2 text-center text-2xl font-bold tracking-widest text-mango-500 [overflow-wrap:anywhere] phone:py-1 phone:text-xl" title="Pista">
      {round.hint}
    </span>
  </div>

  <TypedAnswer
    bind:typed
    {verdict}
    ariaLabel={round.phrase ? "En español" : "La palabra en español"}
    placeholder={english.shown
      ? round.phrase
        ? "Type it in Spanish…"
        : "Type the word…"
      : round.phrase
        ? "Escríbelo en español…"
        : "Escribe la palabra…"}
    onCheck={check}
    onDontKnow={dontKnow}
  >
    <p class="mt-3 text-center text-lg text-white/70">
      {#if verdict === "slip"}
        ¡Bien! Se escribe así: <strong class="text-lime-500">{round.answer}</strong><En text="Good! This is how it is written." />
      {:else if verdict === "wrong"}
        Era: <strong class="text-lime-500">{round.answer}</strong><En text="It was this." />
      {/if}
    </p>
  </TypedAnswer>
</div>
