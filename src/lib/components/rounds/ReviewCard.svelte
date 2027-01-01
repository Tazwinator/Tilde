<script lang="ts">
  import { onMount, tick } from "svelte";
  import AdultNoteCard from "$lib/components/AdultNoteCard.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import Hear from "$lib/components/Hear.svelte";
  import type { Round } from "$lib/contract";
  import { articleNote, fitWord, phraseSize, textSize } from "$lib/defs";
  import { playRoundAudio } from "$lib/audio";
  import { activates, optionFromKey } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "review_card" }>;

  let {
    round,
    onAnswered,
  }: {
    round: RoundT;
    onAnswered: OnAnswered;
  } = $props();

  let flipped = $state(false);
  let graded = $state<number | null>(null);
  const note = $derived(articleNote(round));

  const GRADES = [
    { q: 1, label: "Otra vez", en: "Again", emoji: "😶", style: "from-slate-500 to-slate-600" },
    { q: 2, label: "Difícil", en: "Hard", emoji: "😅", style: "from-coral-500 to-rose-600" },
    { q: 3, label: "Bien", en: "Good", emoji: "🙂", style: "from-grape-500 to-fuchsia-600" },
    { q: 4, label: "Fácil", en: "Easy", emoji: "😄", style: "from-lime-500 to-emerald-600" },
  ] as const;

  function grade(q: number) {
    if (graded !== null) return;
    graded = q;
    sfx.pop();
    onAnswered(q >= 2, { quality: q });
  }

  function onKey(e: KeyboardEvent) {
    if (!flipped) {
      if (activates(e)) {
        e.preventDefault();
        void flip();
      }
      return;
    }
    const option = optionFromKey(e, GRADES.length);
    if (option !== null) grade(GRADES[option].q);
  }

  let grades = $state<HTMLDivElement>();

  async function flip() {
    if (flipped) return;
    flipped = true;
    sfx.pop();
    // below the card, which is taller now: on a phone on its side that is off the screen
    await tick();
    grades?.scrollIntoView({ block: "nearest" });
  }

  onMount(() => {
    playRoundAudio(round.audioBase64, round.es);
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold short:mb-4 phone:mb-4 phone:text-2xl lying:mb-2">Repaso flash 🔁<En text="Flash card" /></h1>

  <button
    class="@container card pressable block w-full p-10 text-center short:p-6 phone:p-5 lying:py-3"
    onclick={flip}
    disabled={flipped}
    aria-label={flipped ? round.en : "Revelar significado"}
  >
    {#if !flipped}
      <p class="text-sm font-bold uppercase tracking-widest text-white/40">Toca para revelar<En text="Tap to reveal" small /></p>
      <p class="anim-pop mt-4 font-black {round.phrase ? phraseSize(round.es) : 'text-6xl'}"><span class="fit-word" style={fitWord(round.es)}>{round.es}</span></p>
      <p class="key-hint mt-4 text-lg text-white/40">Espacio o Enter para girar<En text="Space or Enter to turn it over" /></p>
    {:else}
      <!-- the article only now: which one it takes is worth recalling too -->
      <p class="anim-pop font-black text-balance text-grape-400 {round.phrase ? phraseSize(round.es) : 'text-5xl'}">
        <span class="fit-word" style={fitWord(round.es)}>
          {#if round.article}<span class="opacity-60">{round.article}</span>{" "}{/if}{round.es}
        </span>
      </p>
      {#if note}
        <p class="mt-1 text-base font-semibold"><English text={note} class="text-tubo-500" /></p>
      {/if}
      <p class="anim-pop mt-3 font-bold text-lime-500 [overflow-wrap:anywhere] {round.phrase ? textSize(round.en) : 'text-3xl phone:text-2xl'}">{round.en}</p>
      {#if round.exampleEs}
        <p class="mt-4 text-lg italic text-white/60 [overflow-wrap:anywhere]">"{round.exampleEs}"</p>
        {#if round.exampleEn}
          <p class="text-base text-white/40">{round.exampleEn}</p>
        {/if}
      {/if}
    {/if}
  </button>

  <!-- beside the card and not on it: the card is a button itself -->
  <p class="mt-3 text-center lying:mt-2"><Hear text={round.es} audio={round.audioBase64} /></p>

  {#if flipped && round.adultNote}
    <AdultNoteCard note={round.adultNote} class="anim-rise mt-4 short:mt-3" />
  {/if}

  {#if flipped}
    <div bind:this={grades} class="anim-rise mt-6 scroll-mb-4 short:mt-4 lying:mt-2">
      <p class="mb-3 text-center text-base text-white/50 lying:mb-2">
        Sé honesto: tu memoria decide cuándo volver a verla 🧠
        <En text="Be honest: your memory decides when you see it again" />
      </p>
      <div class="grid grid-cols-2 gap-3 sm:grid-cols-4 lying:gap-2">
        {#each GRADES as g, i (g.q)}
          <button
            class="pressable rounded-2xl bg-gradient-to-br {g.style} px-3 py-4 text-lg font-extrabold shadow-lg lying:py-2 transition-opacity hover:brightness-110
              {graded !== null && graded !== g.q ? 'opacity-30' : ''}"
            disabled={graded !== null}
            onclick={() => grade(g.q)}
          >
            <span aria-hidden="true">{g.emoji}</span>
            {g.label}<En text={g.en} plain small />
            <span class="key-hint mt-0.5 block text-xs font-bold opacity-60">tecla {i + 1}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
</div>
