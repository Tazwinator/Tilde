<script lang="ts">
  import type { Snippet } from "svelte";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import { closesOnBack } from "$lib/back";
  import type { Bilingual } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";

  let {
    open,
    title,
    onclose,
    children,
    danger = false,
    returnFocus,
  }: {
    open: boolean;
    title: Bilingual;
    onclose: () => void;
    children: Snippet;
    danger?: boolean;
    /** Where focus goes when the dialog closes, when that isn't where it came from. */
    returnFocus?: () => HTMLElement | null | undefined;
  } = $props();

  let panel = $state<HTMLDivElement>();
  let content = $state<HTMLDivElement>();

  const english = ownEnglish();

  // While open, every key press belongs to the dialog. Stopping it on its way
  // down, at the window, keeps it from the window listeners the page behind
  // uses for shortcuts (a round answering to 1–4); a focused button still
  // clicks on Enter or Space, as that's the browser's default action.
  function onkeydowncapture(e: KeyboardEvent) {
    if (!open) return;
    e.stopPropagation();
    if (e.key === "Escape") {
      // or the browser would close it once more (back.ts)
      e.preventDefault();
      onclose();
    }
    if (e.key === "Tab" && panel) {
      // keep focus inside the dialog
      const items = [...panel.querySelectorAll<HTMLElement>("button:not([disabled]), input, select, textarea, a[href]")];
      const at = items.indexOf(document.activeElement as HTMLElement);
      const next = at === -1 ? 0 : (at + (e.shiftKey ? items.length - 1 : 1)) % items.length;
      e.preventDefault();
      items[next]?.focus();
    }
  }

  // Focus starts on the first button of what it holds, which is always the
  // safe choice, and goes back where it was when the dialog closes. A page can name another
  // place: after play's exit dialog the keys belong to the round again, not
  // to the ✕ that opened it (Enter there would open the dialog once more).
  $effect(() => {
    if (!open || !content) return;
    const before = document.activeElement;
    english.shown = false;
    content.querySelector("button")?.focus();
    return () => {
      const target = returnFocus ? returnFocus() : before;
      if (target instanceof HTMLElement && target.isConnected) target.focus();
    };
  });
  $effect(() => {
    if (open) return closesOnBack(() => onclose());
  });
</script>

<svelte:window {onkeydowncapture} />

{#if open}
  <div class="fixed inset-0 z-[9000] flex items-center justify-center" role="dialog" aria-modal="true" aria-label={title.es}>
    <button
      type="button"
      tabindex="-1"
      class="absolute inset-0 cursor-default bg-black/60 backdrop-blur-sm"
      aria-label="Cerrar"
      onclick={onclose}
    ></button>
    <div class="anim-pop modal-panel rounded-3xl border border-white/15 bg-night-700 shadow-2xl relative max-h-[calc(100dvh-2rem)] w-[min(92vw,26rem)] overflow-y-auto p-6" bind:this={panel}>
      <div class="mb-4 flex items-start gap-3">
        <h2 class="min-w-0 flex-1 text-2xl font-extrabold" class:text-coral-500={danger}>{title.es}<En text={title.en} /></h2>
        <span class="mt-0.5"><EnglishButton /></span>
      </div>
      <div bind:this={content}>{@render children()}</div>
    </div>
  </div>
{/if}
