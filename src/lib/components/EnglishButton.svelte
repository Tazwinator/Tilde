<script lang="ts">
  import { englishHere } from "$lib/english.svelte";
  import { sfx } from "$lib/sfx";

  // The interface is in Spanish because reading it is practice too. This is
  // the way to its English: one tap, and another to put it away. It stands at
  // the top right of what it answers for.
  let {
    shown = $bindable(),
    small = false,
  }: {
    /** left out: it switches the English of the part of the screen it is in */
    shown?: boolean;
    /** for one at the end of a sentence, in the middle of a text */
    small?: boolean;
  } = $props();

  const here = englishHere();
  const on = $derived(shown ?? here.shown);

  function toggle() {
    sfx.click();
    if (shown === undefined) here.shown = !here.shown;
    else shown = !shown;
  }
</script>

<!-- Smaller than a fingertip, with the room round it to make up for that.
  A click leaves the focus where it was: in a round the keys stay the
  round's, and a phone's keyboard stays up. -->
<button
  type="button"
  class="pressable relative min-h-0 shrink-0 rounded-full border font-extrabold tracking-wide transition-colors
    {small ? 'px-1.5 align-middle text-[0.65rem] leading-5 after:absolute after:-inset-x-1.5 after:-inset-y-[0.7rem]' : 'px-3 py-1 text-sm after:absolute after:-inset-2'}
    {on ? 'border-tubo-500/60 bg-tubo-500/20 text-tubo-500' : 'border-white/15 bg-white/5 text-white/60 hover:bg-white/15 hover:text-white'}"
  aria-pressed={on}
  aria-label="En inglés"
  title={on ? "Ocultar el inglés" : "Ver en inglés"}
  onmousedown={(e) => e.preventDefault()}
  onclick={toggle}
>
  EN
</button>
