<script lang="ts">
  import { api } from "$lib/api";
  import { celebrate } from "$lib/celebrate.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { StoryPiece, WordHit } from "$lib/contract";
  import { articleNote, glossText, posLabel } from "$lib/defs";
  import { ownEnglish } from "$lib/english.svelte";
  import { sfx } from "$lib/sfx";

  // What a word of a story means, at the foot of the screen. The story stays
  // in sight above it.
  let {
    word,
    piece,
    definitionLang,
    audioAvailable,
    height = $bindable(0),
    onHear,
    onChange,
    onClose,
  }: {
    word: WordHit;
    piece: StoryPiece;
    definitionLang: string;
    audioAvailable: boolean;
    height?: number;
    onHear: () => void;
    onChange: (change: Pick<WordHit, "known" | "inDeck">) => void;
    onClose: () => void;
  } = $props();

  ownEnglish();

  let busy = $state(false);
  // Only a word that had no card before gets "Deshacer": taking the card
  // away would throw out the progress of any other.
  let changed = $state<number[]>([]);
  // where those that were added are on the player's list, by their word
  const added = new Map<number, number>();

  const form = $derived(piece.text.toLowerCase());
  const note = $derived(articleNote(word));

  async function add(wordId: number) {
    const { word: own, newBadges } = await api.addOwnWord(wordId);
    added.set(wordId, own.id);
    celebrate(newBadges);
  }

  async function undo(wordId: number) {
    await api.resetWord(wordId);
    const own = added.get(wordId);
    if (own !== undefined) await api.removeOwn(own);
    added.delete(wordId);
  }

  async function change(call: (wordId: number) => Promise<void>, to: Pick<WordHit, "known" | "inDeck">) {
    if (busy) return;
    busy = true;
    const { wordId, inDeck } = word;
    try {
      await call(wordId);
      if (!inDeck) changed.push(wordId);
      else if (!to.inDeck) changed = changed.filter((id) => id !== wordId);
      onChange(to);
      if (to.inDeck) sfx.correct(0);
      else sfx.click();
    } finally {
      busy = false;
    }
  }
</script>

<div class="pointer-events-none fixed bottom-[calc(0.75rem+var(--bottom,0px))] left-[var(--nav-w)] right-0 z-40 px-3">
  <section
    bind:clientHeight={height}
    class="anim-rise pointer-events-auto mx-auto max-h-[55vh] max-w-2xl lying:max-h-[calc(100dvh-var(--bar-h)-11rem)] lying:p-3 overflow-y-auto rounded-3xl border border-white/15 bg-night-700 p-4 shadow-2xl sm:p-5"
    aria-label="Qué significa"
    aria-live="polite"
  >
    <div class="flex items-start gap-3">
      <div class="min-w-0 flex-1">
        {#if form !== word.lemma}
          <p class="text-sm text-white/55">«{form}» viene de<En text={`“${form}” comes from`} small /></p>
        {/if}
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h2 class="text-2xl font-black [overflow-wrap:anywhere]">
            {#if word.article}<span class="text-white/45">{word.article}</span>{" "}{/if}{word.lemma}
          </h2>
          <span
            class="whitespace-nowrap rounded-full px-2.5 py-0.5 text-sm font-bold
              {word.known ? 'bg-lime-500/20 text-lime-500' : word.inDeck ? 'bg-tubo-500/15 text-tubo-500' : 'bg-white/10 text-white/60'}"
          >
            {word.known ? "✓ conocida" : word.inDeck ? "aprendiendo" : "nueva"}<En text={word.known ? "known" : word.inDeck ? "learning" : "new"} plain small />
          </span>
        </div>
      </div>
      {#if audioAvailable}
        <button
          class="pressable flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-tubo-500 to-grape-500 text-lg hover:brightness-110"
          aria-label={`Escuchar «${word.lemma}»`}
          onclick={onHear}
        >
          🔊
        </button>
      {/if}
      <button
        class="pressable flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-white/10 text-lg font-black text-white/70 hover:bg-white/20"
        aria-label="Cerrar"
        onclick={onClose}
      >
        ✕
      </button>
    </div>

    <div class="mt-1 flex items-start gap-3">
      <p class="min-w-0 flex-1 text-lg font-semibold">
        {glossText(word, definitionLang)}
        {#if word.pos}
          <span class="text-sm font-normal text-white/50">· {posLabel(word.pos, word.gender).es}</span>
          <En text={posLabel(word.pos, word.gender).en} small />
        {/if}
      </p>
      <EnglishButton />
    </div>
    {#if note}
      <p class="text-sm font-semibold"><English text={note} class="text-tubo-500" small /></p>
    {/if}
    {#if piece.note}
      <p class="mt-2 rounded-2xl bg-white/[0.07] px-3 py-2 text-base">
        <span class="text-white/60">Aquí: «{piece.note.es}»</span>
        <span class="font-bold text-tubo-500" lang="en">{piece.note.en}</span>
      </p>
    {/if}

    {#if !word.known || changed.includes(word.wordId)}
      <div class="mt-3 flex flex-wrap gap-2">
        {#if !word.inDeck}
          <button
            class="pressable flex-1 basis-36 rounded-2xl bg-lime-500 px-3 py-2 text-base font-extrabold text-night-900 hover:brightness-110 disabled:opacity-40"
            disabled={busy}
            onclick={() => change(add, { known: false, inDeck: true })}
          >
            + Añadir a mis palabras<En text="Add to my words" plain small />
          </button>
        {/if}
        {#if !word.known}
          <button
            class="pressable flex-1 whitespace-nowrap rounded-2xl bg-white/10 px-3 py-2 text-base font-bold hover:bg-white/20 disabled:opacity-40"
            disabled={busy}
            onclick={() => change(api.markWordKnown, { known: true, inDeck: true })}
          >
            ✓ Ya me la sé<En text="I know it already" plain small />
          </button>
        {/if}
        {#if changed.includes(word.wordId)}
          <button
            class="pressable rounded-2xl bg-white/5 px-4 py-2 text-base font-bold text-white/70 hover:bg-white/15 disabled:opacity-40"
            disabled={busy}
            onclick={() => change(undo, { known: false, inDeck: false })}
          >
            ↺ Deshacer<En text="Undo" plain small />
          </button>
        {/if}
      </div>
    {/if}
  </section>
</div>
