<script lang="ts">
  import { onDestroy } from "svelte";
  import { api } from "$lib/api";
  import type { Pace } from "$lib/contract";
  import { nextPace, PACES } from "$lib/pace";
  import { sfx } from "$lib/sfx";

  // The speed of the voice, at hand where one is listening. It is the setting
  // in Ajustes: it stays as it is left, for all that Tilde says.
  let {
    pace,
    onSwitched,
    onHear,
  }: {
    pace: Pace;
    /** It is saved. Speech that was made before is at another pace. */
    onSwitched: (pace: Pace) => void;
    /** Time to hear it again, unless the player has gone on meanwhile. */
    onHear: () => void;
  } = $props();

  // what was pressed for, until it is saved
  let wanted = $state<Pace | null>(null);
  const shown = $derived(PACES.find((p) => p.id === (wanted ?? pace)) ?? PACES[0]);
  let saving = false;
  let gone = false;
  onDestroy(() => (gone = true));

  async function press() {
    sfx.click();
    wanted = nextPace(shown.id);
    // two quick presses are one change: the first sees to the second
    if (saving) return;
    saving = true;
    try {
      let asked: Pace;
      let saved: Pace;
      do {
        asked = wanted;
        saved = (await api.setSettings({ ...(await api.getSettings()), speechPace: asked })).speechPace;
      } while (asked !== wanted);
      onSwitched(saved);
      if (!gone) onHear();
    } finally {
      wanted = null;
      saving = false;
    }
  }
</script>

<!-- a press on it leaves the focus, and a phone's keyboard, where they are: in
  the box of a dictation -->
<button
  type="button"
  class="pressable relative flex h-11 w-11 shrink-0 items-center justify-center rounded-full border-2 text-xl transition-colors
    {shown.id === 'normal'
    ? 'border-white/10 bg-white/5 hover:bg-white/15'
    : shown.id === 'slow'
      ? 'border-lime-500 bg-lime-500/25'
      : 'border-mango-500 bg-mango-500/25'}"
  aria-label="Velocidad de la voz: {shown.name.es}"
  title="Velocidad de la voz: {shown.name.es}"
  onmousedown={(e) => e.preventDefault()}
  onclick={() => void press()}
>
  <span class={shown.id === "normal" ? "opacity-60 grayscale" : "-translate-y-0.5"} aria-hidden="true">🐢</span>
  {#if shown.mark}
    <span
      class="absolute -bottom-2 left-1/2 -translate-x-1/2 whitespace-nowrap rounded-full px-1.5 text-xs font-black leading-4 text-night-900
        {shown.id === 'slow' ? 'bg-lime-500' : 'bg-mango-500'}"
      aria-hidden="true">{shown.mark}</span
    >
  {/if}
</button>
