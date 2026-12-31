<script lang="ts">
  import type { Round } from "$lib/contract";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import SayAloud from "$lib/components/SayAloud.svelte";
  import type { OnAnswered } from "$lib/sessionFlow";

  type RoundT = Extract<Round, { type: "speak" }>;

  // Say a sentence, then hear Tilde and yourself.
  let {
    round,
    interrupted,
    onAnswered,
    onSkip,
  }: {
    round: RoundT;
    /** a dialog is over the round: nothing records or plays under it */
    interrupted: boolean;
    onAnswered: OnAnswered;
    /** "Ahora no puedo hablar" */
    onSkip: () => void;
  } = $props();

  let english = $state(false);
</script>

<div class="mx-auto max-w-xl text-center">
  <h1 class="mb-6 text-3xl font-extrabold phone:mb-4 phone:text-2xl">Dilo en voz alta 🎙️</h1>

  <div class="card mb-6 flex items-start gap-3 p-6 phone:mb-4 phone:p-4">
    <div class="min-w-0 flex-1">
      <p class="text-2xl font-bold leading-relaxed text-balance [overflow-wrap:anywhere] phone:text-xl" lang="es">{round.sentenceEs}</p>
      {#if english && round.sentenceEn}
        <p class="mt-1 text-lg text-tubo-500/90" lang="en">{round.sentenceEn}</p>
      {/if}
    </div>
    <EnglishButton bind:shown={english} />
  </div>

  <SayAloud
    text={round.sentenceEs}
    audioBase64={round.audioBase64}
    {english}
    {interrupted}
    leaveLabel="Ahora no puedo hablar"
    onDone={() => onAnswered(true)}
    onLeave={onSkip}
  />
</div>
