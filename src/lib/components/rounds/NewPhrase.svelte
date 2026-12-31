<script lang="ts">
  import { onMount } from "svelte";
  import En from "$lib/components/En.svelte";
  import type { Round } from "$lib/contract";
  import { playRoundAudio } from "$lib/audio";
  import { phraseSize, textSize } from "$lib/defs";
  import { activates } from "$lib/keys";
  import { KNOWN_ALREADY, type OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  // The card of a set phrase, the first time it comes up: NewWord's, with
  // less to say. Its words are all known; what is new is what they mean
  // together. It is also the card of a text that the player typed in.
  type RoundT = Extract<Round, { type: "new_phrase" }>;

  let {
    round,
    onAnswered,
  }: {
    round: RoundT;
    onAnswered: OnAnswered;
  } = $props();

  onMount(() => playRoundAudio(round.audioBase64, round.phrase.es));

  let answered = false;

  function answer(quality?: number) {
    if (answered) return;
    answered = true;
    sfx.pop();
    onAnswered(true, { quality });
  }

  function onKey(e: KeyboardEvent) {
    if (!activates(e)) return;
    e.preventDefault();
    answer();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="card anim-pop mx-auto max-w-xl p-8 text-center short:p-6 phone:p-5">
  <p class="text-lg font-bold uppercase tracking-widest text-tubo-500">
    {round.own ? "⭐ De tus palabras" : "✨ Frase hecha nueva"}<En text={round.own ? "One of your own" : "A new set phrase"} />
  </p>
  <h1 class="anim-pop my-5 font-black tracking-tight text-balance [overflow-wrap:anywhere] short:my-3 {phraseSize(round.phrase.es)}">{round.phrase.es}</h1>
  <p class="font-bold text-grape-400 [overflow-wrap:anywhere] {textSize(round.phrase.en)}">{round.phrase.en}</p>

  {#if round.exampleEs}
    <div class="mt-6 rounded-2xl bg-white/5 p-4 short:mt-4 phone:mt-4 phone:p-3">
      <div class="flex items-center justify-center gap-2">
        <button
          class="pressable rounded-full bg-white/10 px-3 py-1 text-sm font-bold hover:bg-white/20 phone:h-11 phone:w-11 phone:shrink-0"
          aria-label="Escuchar ejemplo"
          onclick={() => playRoundAudio(null, round.exampleEs ?? undefined)}
        >
          🔊
        </button>
        <p class="min-w-0 text-lg italic [overflow-wrap:anywhere]">"{round.exampleEs}"</p>
      </div>
      {#if round.exampleEn}
        <p class="mt-1 text-base text-white/55">{round.exampleEn}</p>
      {/if}
    </div>
  {/if}

  <button
    class="pressable mt-8 w-full rounded-3xl bg-gradient-to-r from-lime-500 to-emerald-500 py-4 text-2xl font-extrabold text-night-900 shadow-xl shadow-lime-500/30 hover:brightness-110 short:mt-5"
    onclick={() => answer()}
  >
    ¡Lo tengo! 💪 <span class="key-hint ml-1 text-base font-bold text-night-900/50" aria-hidden="true">Enter</span><En text="Got it!" plain />
  </button>
  <!-- no key of its own, as on NewWord -->
  <button
    class="pressable mt-2.5 rounded-2xl bg-white/5 px-5 py-1.5 text-base font-bold text-white/60 hover:bg-white/15 hover:text-white phone:py-2.5"
    onclick={() => answer(KNOWN_ALREADY)}
  >
    Ya me la sé<En text="I know it already" plain small />
  </button>
</div>
