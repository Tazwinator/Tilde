<script lang="ts">
  import { onMount } from "svelte";
  import En from "$lib/components/En.svelte";
  import TypedAnswer from "$lib/components/TypedAnswer.svelte";
  import type { Pace, Round } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { grade, wroteWord, type Verdict } from "$lib/grading";
  import { replaysDictation } from "$lib/keys";
  import { playRoundAudio } from "$lib/audio";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";
  import PaceButton from "$lib/components/PaceButton.svelte";

  type RoundT = Extract<Round, { type: "listen_type" }>;

  let {
    round,
    pace,
    onPace,
    onAnswered,
  }: {
    round: RoundT;
    /** how fast Tilde speaks */
    pace: Pace;
    onPace: (pace: Pace) => void;
    onAnswered: OnAnswered;
  } = $props();

  let typed = $state("");
  let verdict = $state<Verdict | null>(null);
  let answer = $state<TypedAnswer>();
  const english = englishHere();

  function play() {
    playRoundAudio(round.audioBase64, round.sentenceEs);
  }

  onMount(play);

  function check() {
    // hearing a sentence doesn't tell you its accents: count them, but show the spelling
    const how = grade(typed, round.answer);
    verdict = how;
    if (how === "wrong") sfx.wrong();
    else sfx.correct(0);
    // Only an exact answer moves on by itself: a missing accent shows the
    // sentence, and that takes longer to read than the reveal lasts.
    onAnswered(how !== "wrong", {
      given: typed.trim(),
      wordCorrect: how !== "wrong" || wroteWord(typed, round.form, round.answer),
      hold: how === "slip",
    });
  }

  function dontKnow() {
    verdict = "wrong";
    sfx.click();
    onAnswered(false, { dontKnow: true, wordCorrect: false });
  }

  function onKey(e: KeyboardEvent) {
    if (!replaysDictation(e)) return;
    e.preventDefault();
    play();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold phone:mb-4 phone:text-2xl">Escucha y escribe ✍️<En text="Listen and write" /></h1>
  <div class="mb-6 flex flex-col items-center gap-2 phone:mb-4">
    <div class="flex items-center gap-4">
      <!-- as wide as the 🐢, so that the 🔊 stays in the middle -->
      <span class="w-11" aria-hidden="true"></span>
      <!-- a click leaves the focus where it was, in the middle of a sentence too -->
      <button
        class="pressable flex h-20 w-20 items-center justify-center rounded-full bg-gradient-to-br from-tubo-500 to-grape-500 text-3xl shadow-xl shadow-tubo-500/30 hover:brightness-110 phone:h-16 phone:w-16"
        aria-label="Reproducir audio de nuevo (Ctrl+Espacio)"
        onmousedown={(e) => e.preventDefault()}
        onclick={(e) => {
          play();
          // pressed with a key: back to the box. A click has left it there.
          if (e.detail === 0) answer?.focus();
        }}
      >
        🔊
      </button>
      <PaceButton {pace} onSwitched={onPace} onHear={play} />
    </div>
    <p class="key-hint text-sm text-white/40" aria-hidden="true">Ctrl+Espacio o Ctrl+Enter para oírlo otra vez<En text="Ctrl+Space or Ctrl+Enter to hear it again" small /></p>
  </div>
  <TypedAnswer
    bind:this={answer}
    bind:typed
    {verdict}
    ariaLabel="Tu respuesta"
    placeholder={english.shown ? "Type what you hear…" : "Escribe lo que oyes…"}
    onCheck={check}
    onDontKnow={dontKnow}
  >
    <p class="mt-3 text-center text-lg text-white/70">
      {#if verdict === "wrong"}
        Era: <strong class="text-lime-500">{round.answer}</strong><En text={round.sentenceEn ?? "It was this."} />
      {:else if verdict === "slip"}
        ¡Bien! Se escribe así: <strong class="text-lime-500">{round.answer}</strong>
        <En text="Good! This is how it is written." />
        {#if round.sentenceEn}<En text={`It means: ${round.sentenceEn}`} />{/if}
      {/if}
    </p>
  </TypedAnswer>
</div>
