<script lang="ts">
  import { onMount } from "svelte";
  import En from "$lib/components/En.svelte";
  import type { Pace, Round } from "$lib/contract";
  import { playRoundAudio } from "$lib/audio";
  import { fitWord } from "$lib/defs";
  import { onControl, optionFromKey } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";
  import PaceButton from "$lib/components/PaceButton.svelte";

  type RoundT = Extract<Round, { type: "listen" }>;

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

  let chosen = $state<number | null>(null);

  function play() {
    playRoundAudio(round.audioBase64, round.es);
  }

  onMount(play);

  function pick(i: number) {
    if (chosen !== null) return;
    chosen = i;
    const correct = i === round.answerIndex;
    if (correct) sfx.correct(0);
    else sfx.wrong();
    onAnswered(correct, { given: round.options[i] });
  }

  function onKey(e: KeyboardEvent) {
    // once it is answered, Space is the way on after a miss, as everywhere
    if (chosen !== null) return;
    if (e.code === "Space" && !onControl(e)) {
      e.preventDefault();
      // held down it would stammer
      if (!e.repeat) play();
      return;
    }
    const option = optionFromKey(e, round.options.length);
    if (option !== null) pick(option);
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold phone:mb-4 phone:text-2xl">Escucha y elige 🎧<En text="Listen and choose" /></h1>
  <div class="mb-6 flex items-center justify-center gap-4 phone:mb-4">
    <!-- as wide as the 🐢, so that the 🔊 stays in the middle -->
    <span class="w-11" aria-hidden="true"></span>
    <button
      class="pressable flex h-24 w-24 items-center justify-center rounded-full bg-gradient-to-br from-tubo-500 to-grape-500 text-4xl shadow-xl shadow-tubo-500/30 hover:brightness-110 phone:h-16 phone:w-16 phone:text-3xl"
      aria-label="Reproducir audio"
      onclick={play}
    >
      🔊
    </button>
    <PaceButton {pace} onSwitched={onPace} onHear={play} />
  </div>
  <p class="key-hint -mt-3 mb-5 text-center text-sm text-white/40" aria-hidden="true">Espacio para oírlo otra vez<En text="Space to hear it again" small /></p>
  <div class="grid grid-cols-2 gap-4 max-sm:grid-cols-1 phone:gap-3">
    {#each round.options as opt, i (i)}
      <button
        class="@container min-h-20 rounded-3xl border-2 px-5 py-4 text-2xl font-bold transition-all phone:min-h-15 phone:py-3
          {chosen === null
          ? 'border-white/10 bg-white/5 hover:border-grape-400/60 hover:bg-white/10'
          : i === round.answerIndex
            ? 'border-lime-500 bg-lime-500/25'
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
  {#if chosen !== null && chosen !== round.answerIndex}
    <p class="mt-4 text-center text-lg text-white/70">
      Has oído: <strong class="text-lime-500">{round.es}</strong><En text={round.en ? `You heard: ${round.en}` : "You heard this."} />
    </p>
  {/if}
</div>
