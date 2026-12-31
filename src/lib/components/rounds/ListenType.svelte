<script lang="ts">
  import { onMount } from "svelte";
  import En from "$lib/components/En.svelte";
  import type { Pace, Round } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { grade, wroteWord } from "$lib/grading";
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
  let checked = $state<null | boolean>(null);
  let accentSlip = $state(false);
  let input = $state<HTMLInputElement>();
  const english = englishHere();

  const lenientOk = $derived(checked !== null && checked);

  function play() {
    playRoundAudio(round.audioBase64, round.sentenceEs);
  }

  // hear it and type, without reaching for the mouse first
  onMount(() => {
    input?.focus();
    play();
  });

  function submit(e: Event) {
    e.preventDefault();
    if (checked !== null || typed.trim() === "") return;
    // hearing a sentence doesn't tell you its accents: count them, but show the spelling
    const verdict = grade(typed, round.answer);
    const ok = verdict !== "wrong";
    accentSlip = verdict === "accents";
    checked = ok;
    if (ok) sfx.correct(0);
    else sfx.wrong();
    // Only an exact answer moves on by itself: a missing accent shows the
    // sentence, and that takes longer to read than the reveal lasts.
    onAnswered(ok, {
      given: typed.trim(),
      wordCorrect: ok || wroteWord(typed, round.form, round.answer),
      hold: accentSlip,
    });
  }

  function onKey(e: KeyboardEvent) {
    // plain Space is a space in the box, so replaying takes Ctrl
    if (e.code === "Space" && e.ctrlKey) {
      e.preventDefault();
      play();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold phone:mb-4 phone:text-2xl">Escucha y escribe ✍️<En text="Listen and write" /></h1>
  <div class="mb-6 flex flex-col items-center gap-2 phone:mb-4">
    <div class="flex items-center gap-4">
      <!-- as wide as the 🐢, so that the 🔊 stays in the middle -->
      <span class="w-11" aria-hidden="true"></span>
      <button
        class="pressable flex h-20 w-20 items-center justify-center rounded-full bg-gradient-to-br from-tubo-500 to-grape-500 text-3xl shadow-xl shadow-tubo-500/30 hover:brightness-110 phone:h-16 phone:w-16"
        aria-label="Reproducir audio de nuevo (Ctrl+Espacio)"
        onclick={play}
      >
        🔊
      </button>
      <PaceButton {pace} onSwitched={onPace} onHear={play} />
    </div>
    <p class="key-hint text-sm text-white/40" aria-hidden="true">Ctrl+Espacio para oírlo otra vez<En text="Ctrl+Space to hear it again" small /></p>
  </div>
  <form onsubmit={submit}>
    <!-- the box shakes, not the input: WebKit moves the text of an animated input down -->
    <div class:anim-shake={checked === false}>
      <input
        bind:this={input}
        type="text"
        bind:value={typed}
        disabled={checked !== null}
        autocomplete="off"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        enterkeyhint="done"
        class="w-full rounded-3xl border-2 px-6 py-5 text-center text-2xl font-bold outline-none transition-colors phone:px-3 phone:py-3.5 phone:text-xl
          {checked === null
          ? 'border-white/15 bg-white/5 focus:border-grape-400'
          : lenientOk
            ? 'border-lime-500 bg-lime-500/15'
            : 'border-coral-500 bg-coral-500/15'}"
        placeholder={english.shown ? "Type what you hear…" : "Escribe lo que oyes…"}
        aria-label="Tu respuesta"
      />
    </div>
    {#if checked === false}
      <p class="mt-3 text-center text-lg text-white/70">
        Era: <strong class="text-lime-500">{round.answer}</strong><En text={round.sentenceEn ?? "It was this."} />
      </p>
    {:else if accentSlip}
      <p class="mt-3 text-center text-lg text-white/70">
        ¡Bien! Con sus tildes: <strong class="text-lime-500">{round.answer}</strong>
        <En text="Good! This is how it is written, with its accents." />
        {#if round.sentenceEn}<En text={`It means: ${round.sentenceEn}`} />{/if}
      </p>
    {/if}
    {#if checked === null}
      <button
        type="submit"
        class="pressable mt-5 w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40 phone:mt-3"
        disabled={typed.trim() === ""}
      >
        Comprobar <span class="key-hint">(Enter)</span><En text="Check" plain small />
      </button>
    {/if}
  </form>
</div>
