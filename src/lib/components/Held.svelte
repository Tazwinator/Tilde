<script lang="ts">
  import { onMount, tick } from "svelte";
  import type { Round } from "$lib/contract";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import Marked from "$lib/components/Marked.svelte";
  import { reasonsFor } from "$lib/held";
  import { activates } from "$lib/keys";
  import { englishHere } from "$lib/english.svelte";
  import type { Flow, FlowView } from "$lib/sessionFlow";

  // What a round that stays up says and asks, whatever kind of round it is:
  // "Seguir", and after a miss "No ha sido culpa mía". The round above it
  // shows the right answer.
  let {
    view,
    flow,
    round,
    quiet = false,
  }: {
    view: FlowView;
    flow: Flow;
    round: Round;
    /** the sidecar's: small, and the page behind keeps the keys and the focus */
    quiet?: boolean;
  } = $props();

  const reasons = $derived(reasonsFor(round.type, view.dontKnow));
  const missed = $derived(view.undo !== "none");
  // a question about grammar says why its answer is the right one
  const why = $derived(missed && "grammar" in round ? (round.grammar?.why ?? null) : null);
  // as wide as the round above it
  const wide = $derived(["build", "cloze", "match"].includes(round.type));
  const english = englishHere();

  let panel = $state<HTMLDivElement>();

  // The button or the box that had the focus is disabled by now. From here
  // Tab goes to "Seguir" next, and a screen reader reads this out. Not from
  // under a dialog opened in the meantime.
  onMount(() => {
    if (quiet) return;
    if (!document.querySelector('[role="dialog"]')) panel?.focus({ preventScroll: true });
    panel?.scrollIntoView({ block: "nearest" });
  });

  // What happened is asked below the buttons: on a phone that is off the screen.
  $effect(() => {
    if (view.undo === "done") void tick().then(() => panel?.scrollIntoView({ block: "nearest" }));
  });

  // Undo has no key on purpose: it isn't to be pressed by accident.
  function onKey(e: KeyboardEvent) {
    if (quiet || !activates(e)) return;
    e.preventDefault();
    flow.continue();
  }
</script>

<svelte:window onkeydown={onKey} />

<div
  bind:this={panel}
  tabindex="-1"
  data-held
  class="outline-none {quiet ? 'flex flex-col items-center gap-2 text-center lying:flex-row lying:flex-wrap lying:justify-center lying:gap-x-4' : `anim-rise mx-auto mt-6 scroll-mb-6 text-center phone:mt-4 ${wide ? 'max-w-2xl' : 'max-w-xl'}`}"
>
  {#if why}
    <div class="card mb-4 flow-root p-4 text-left">
      <div class="float-right ml-3"><EnglishButton /></div>
      <p class="text-lg"><Marked text={why.es} /></p>
      {#if english.shown}
        <p class="text-base text-tubo-500/90" lang="en"><Marked text={why.en} /></p>
      {/if}
    </div>
  {/if}
  {#if missed}
    <p class={quiet ? "text-lg text-white/60" : "mb-3 text-lg text-white/70"} aria-live="polite">
      {#if view.undo === "offered"}
        Sin prisa. Sigue cuando quieras.<En text="No hurry. Go on when you like." />
      {:else if view.reason === "slip"}
        No pasa nada. Nos pasa a todos.<En text="Never mind. It happens to all of us." />
      {:else if view.reason}
        ¡Gracias! Te la guardo en Ajustes.<En text="Thanks! It is kept for you in Settings." />
      {:else}
        Vale, no cuenta.<En text="All right, it doesn't count." />
      {/if}
    </p>
  {/if}
  <button
    type="button"
    class={quiet
      ? "rounded-full bg-white/10 px-5 py-2 text-lg hover:bg-white/20 disabled:opacity-40 phone:px-10 phone:py-2.5 touch:px-10 touch:py-2.5"
      : "pressable w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40"}
    disabled={view.undoing}
    onclick={flow.continue}
  >
    {#if quiet}seguir <span class="key-hint text-white/40">(Enter)</span>{:else}Seguir <span class="key-hint">(Enter)</span>{/if}
    <En text="Continue" plain small />
  </button>
  {#if view.undo === "offered"}
    <button
      type="button"
      class={quiet
        ? "px-3 py-1 text-base text-white/50 underline underline-offset-4 touch:py-2.5 phone:py-2.5 hover:text-white/80 disabled:opacity-40"
        : "pressable mt-3 w-full rounded-3xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20 disabled:opacity-40"}
      disabled={view.undoing}
      onclick={() => void flow.undo()}
    >
      {quiet ? "no ha sido culpa mía" : "No ha sido culpa mía"}<En text="That wasn't my fault" plain small />
    </button>
  {:else if view.undo === "done" && !view.reason && reasons.length > 0}
    <!-- asked, not required: "Seguir" is still the way on -->
    <div class={quiet ? "" : "mt-4"} role="group" aria-label="¿Qué ha pasado?">
      <p class="text-base text-white/50">¿Qué ha pasado? Solo si te apetece decirlo.<En text="What happened? Only if you feel like saying." /></p>
      <div class="mt-2 flex flex-wrap justify-center gap-2">
        {#each reasons as r (r.reason)}
          <button
            type="button"
            class="rounded-full border border-white/15 bg-white/5 px-4 py-2 text-base font-semibold hover:bg-white/15 disabled:opacity-40"
            disabled={view.undoing}
            onclick={() => void flow.undo(r.reason)}
          >
            {r.label.es}<En text={r.label.en} plain small />
          </button>
        {/each}
      </div>
    </div>
  {/if}
</div>
