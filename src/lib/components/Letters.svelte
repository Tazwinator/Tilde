<script lang="ts">
  import En from "$lib/components/En.svelte";
  import { LETTERS, markBefore, write } from "$lib/letters";

  // A button for each letter that an English keyboard lacks, for a box where
  // Spanish is typed. With the keyboard, an apostrophe does the same.
  let {
    box,
    quiet = false,
  }: {
    /** what is typed into */
    box: HTMLInputElement | HTMLTextAreaElement | undefined;
    /** the sidecar's: without colours of its own */
    quiet?: boolean;
  } = $props();

  function press(letter: string) {
    if (!box) return;
    write(box, letter);
    // pressed with a key, or before anything was typed
    box.focus();
  }

  $effect(() => {
    const at = box;
    if (!at) return;
    function onKey(e: Event) {
      const { key, ctrlKey, altKey, metaKey, isComposing } = e as KeyboardEvent;
      if (key !== "'" || ctrlKey || altKey || metaKey || isComposing) return;
      if (at && markBefore(at)) e.preventDefault();
    }
    at.addEventListener("keydown", onKey);
    return () => at.removeEventListener("keydown", onKey);
  });
</script>

<!-- A press leaves the focus in the box, and so a phone's keyboard where it is.
  Tab goes past them: with a keyboard there is the apostrophe. -->
<div class="flex justify-center gap-1.5 phone:gap-1" role="group" aria-label="Letras del español">
  {#each LETTERS as letter (letter)}
    <button
      type="button"
      tabindex="-1"
      class="pressable h-10 max-w-12 min-w-0 flex-1 rounded-xl text-xl font-bold phone:h-11 touch:h-11
        {quiet ? 'bg-white/8 text-white/80 hover:bg-white/20' : 'border border-white/10 bg-white/8 hover:bg-white/15'}"
      onmousedown={(e) => e.preventDefault()}
      onclick={() => press(letter)}
    >
      {letter}
    </button>
  {/each}
</div>
<p class="key-hint mt-1.5 text-center text-sm text-white/40">
  Con el teclado: n' → ñ, a' → á<En text="On the keyboard: n' → ñ, a' → á" small />
</p>
