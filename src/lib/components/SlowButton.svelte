<script lang="ts">
  import { onDestroy } from "svelte";
  import { api } from "$lib/api";
  import { sfx } from "$lib/sfx";

  // "Voz más lenta", the switch in Ajustes, at hand where one is listening. It
  // is the same switch: it stays as it is left, for all that Tilde says.
  let {
    slow,
    onSwitched,
    onHear,
  }: {
    slow: boolean;
    /** It is saved. Speech that was made before is at the other pace. */
    onSwitched: (slow: boolean) => void;
    /** Time to hear it again, unless the player has gone on meanwhile. */
    onHear: () => void;
  } = $props();

  let busy = false;
  let gone = false;
  onDestroy(() => (gone = true));

  async function flip() {
    if (busy) return;
    busy = true;
    sfx.click();
    try {
      const saved = await api.setSettings({ ...(await api.getSettings()), slowSpeech: !slow });
      onSwitched(saved.slowSpeech);
      if (!gone) onHear();
    } finally {
      busy = false;
    }
  }
</script>

<!-- a press on it leaves the focus, and a phone's keyboard, where they are: in
  the box of a dictation -->
<button
  type="button"
  class="pressable flex h-11 w-11 shrink-0 items-center justify-center rounded-full border-2 text-xl transition-colors
    {slow ? 'border-lime-500 bg-lime-500/25' : 'border-white/10 bg-white/5 hover:bg-white/15'}"
  aria-pressed={slow}
  aria-label="Voz más lenta"
  title={slow ? "Voz normal" : "Voz más lenta"}
  onmousedown={(e) => e.preventDefault()}
  onclick={() => void flip()}
>
  <span class={slow ? "" : "opacity-60 grayscale"} aria-hidden="true">🐢</span>
</button>
