<script lang="ts">
  import type { Round } from "$lib/contract";
  import En from "$lib/components/En.svelte";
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
</script>

<div class="mx-auto max-w-xl text-center">
  <h1 class="mb-6 text-3xl font-extrabold phone:mb-4 phone:text-2xl">Dilo en voz alta 🎙️<En text="Say it aloud" /></h1>

  <div class="card mb-6 p-6 phone:mb-4 phone:p-4">
    <p class="text-2xl font-bold leading-relaxed text-balance [overflow-wrap:anywhere] phone:text-xl" lang="es">{round.sentenceEs}</p>
    <En text={round.sentenceEn} />
  </div>

  <SayAloud
    text={round.sentenceEs}
    audioBase64={round.audioBase64}
    {interrupted}
    leaveLabel={{ es: "Ahora no puedo hablar", en: "I can't speak now" }}
    onDone={() => onAnswered(true)}
    onLeave={onSkip}
  />
</div>
