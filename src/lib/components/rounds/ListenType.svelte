<script lang="ts">
  import { onMount } from "svelte";
  import type { Round } from "$lib/contract";
  import { grade } from "$lib/grading";
  import { playRoundAudio } from "$lib/audio";
  import { activates } from "$lib/keys";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "listen_type" }>;

  let {
    round,
    held,
    onAnswered,
    onContinue,
  }: {
    round: RoundT;
    /** the answer is in, and the round stays up until onContinue */
    held: boolean;
    onAnswered: (correct: boolean, correctText?: string | null, quality?: number, missedWordIds?: number[], hold?: boolean) => void;
    onContinue: () => void;
  } = $props();

  let typed = $state("");
  let checked = $state<null | boolean>(null);
  let accentSlip = $state(false);
  let input = $state<HTMLInputElement>();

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
    // Only an exact answer moves on by itself. A miss or a missing accent
    // shows the sentence, and that takes longer to read than the reveal
    // lasts: the round stays until the player goes on.
    onAnswered(ok, round.answer, undefined, undefined, verdict !== "right");
  }

  function onKey(e: KeyboardEvent) {
    // plain Space is a space in the box, so replaying takes Ctrl
    if (e.code === "Space" && e.ctrlKey) {
      e.preventDefault();
      play();
      return;
    }
    if (held && activates(e)) {
      e.preventDefault();
      onContinue();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold">Escucha y escribe ✍️</h1>
  <div class="mb-6 flex flex-col items-center gap-2">
    <button
      class="pressable flex h-20 w-20 items-center justify-center rounded-full bg-gradient-to-br from-tubo-500 to-grape-500 text-3xl shadow-xl shadow-tubo-500/30 hover:brightness-110"
      aria-label="Reproducir audio de nuevo (Ctrl+Espacio)"
      onclick={play}
    >
      🔊
    </button>
    <p class="text-sm text-white/40" aria-hidden="true">Ctrl+Espacio para oírlo otra vez</p>
  </div>
  <form onsubmit={submit}>
    <!-- the box shakes, not the input: WebKit moves the text of an animated input down -->
    <div class:anim-shake={checked === false}>
      <input
        bind:this={input}
        type="text"
        bind:value={typed}
        disabled={checked !== null}
        class="w-full rounded-3xl border-2 px-6 py-5 text-center text-2xl font-bold outline-none transition-colors
          {checked === null
          ? 'border-white/15 bg-white/5 focus:border-grape-400'
          : lenientOk
            ? 'border-lime-500 bg-lime-500/15'
            : 'border-coral-500 bg-coral-500/15'}"
        placeholder="Escribe lo que oyes…"
        aria-label="Tu respuesta"
      />
    </div>
    {#if checked === false}
      <p class="mt-3 text-center text-lg text-white/70">Casi — era: <strong class="text-lime-500">{round.answer}</strong></p>
    {:else if accentSlip}
      <p class="mt-3 text-center text-lg text-white/70">¡Bien! Con sus tildes: <strong class="text-lime-500">{round.answer}</strong></p>
    {/if}
    {#if checked === null}
      <button
        type="submit"
        class="pressable mt-5 w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40"
        disabled={typed.trim() === ""}
      >
        Comprobar (Enter)
      </button>
    {:else if !checked || accentSlip}
      <button
        type="button"
        class="pressable mt-5 w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40"
        disabled={!held}
        onclick={onContinue}
      >
        Seguir (Enter)
      </button>
    {/if}
  </form>
</div>
