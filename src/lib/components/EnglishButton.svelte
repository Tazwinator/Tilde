<script lang="ts">
  import { sfx } from "$lib/sfx";

  // The interface is in Spanish because reading it is practice too. Where a
  // text explains something, this is the way to its English: one tap, and
  // another to put it away.
  let { shown = $bindable(false) }: { shown?: boolean } = $props();
</script>

<button
  type="button"
  class="pressable shrink-0 rounded-full border px-3 py-1 text-sm font-extrabold tracking-wide transition-colors
    {shown ? 'border-tubo-500/60 bg-tubo-500/20 text-tubo-500' : 'border-white/15 bg-white/5 text-white/60 hover:bg-white/15 hover:text-white'}"
  aria-pressed={shown}
  aria-label="En inglés"
  title={shown ? "Ocultar el inglés" : "Ver en inglés"}
  onclick={() => {
    sfx.click();
    shown = !shown;
  }}
>
  EN
</button>
