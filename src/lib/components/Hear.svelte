<script lang="ts">
  import { playRoundAudio } from "$lib/audio";

  // Says something again: the 🔊 beside a word or a sentence of a round.
  let {
    text,
    audio = null,
    ariaLabel = `Escuchar «${text}»`,
  }: {
    text: string;
    /** the round's own clip of it, if it came with one */
    audio?: string | null;
    ariaLabel?: string;
  } = $props();
</script>

<button
  type="button"
  class="pressable shrink-0 rounded-full bg-white/10 px-3 py-1 text-sm font-bold hover:bg-white/20 phone:h-11 phone:w-11 touch:h-11 touch:w-11"
  aria-label={ariaLabel}
  onclick={() => playRoundAudio(audio, text)}
>
  🔊
</button>
