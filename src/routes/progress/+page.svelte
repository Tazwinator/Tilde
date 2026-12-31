<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { api } from "$lib/api";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import GiftCard from "$lib/components/GiftCard.svelte";
  import type { Bilingual, Gift, Progress, StuckWord, WordState } from "$lib/contract";
  import { countedOn, mineFirst, nearest, shelves } from "$lib/progress";
  import { sfx } from "$lib/sfx";
  import { TENSE_TEXTS } from "$lib/tenses";

  let progress = $state<Progress | null>(null);
  let words = $state<StuckWord[]>([]);
  let gifts = $state<Gift[]>([]);
  /** whose English is showing: a situation's id, or that of a section */
  let english = $state<Record<string, boolean>>({});

  const TOP: Bilingual = {
    es: "Aquí está lo que ya sabes hacer y lo que recuerdas. Sale de tus respuestas y de las palabras que ya conocías.",
    en: "Here is what you can do by now, and what you remember. It comes from your answers and from the words you already knew.",
  };
  const WORDS: Bilingual = {
    es: "Una palabra se te ha quedado cuando la aciertas un día, la aciertas otra vez otro día y no la has fallado desde entonces.",
    en: "A word has stuck when you get it right one day, get it right again another day, and haven't missed it since.",
  };
  const NO_WORDS: Bilingual = {
    es: "Todavía no hay ninguna: hace falta acertar una palabra en dos días diferentes. No hay prisa.",
    en: "There are none yet: it takes getting a word right on two different days. There's no hurry.",
  };
  const SITUATIONS: Bilingual = {
    es: "Cosas que se dicen todos los días en español. Ya tienes todas las palabras de estas frases.",
    en: "Things people say every day in Spanish. You have all the words of these sentences now.",
  };
  const NEXT: Bilingual = {
    es: "Lo que tienes más cerca. Las palabras llegan solas mientras juegas. Hay más, sin prisa.",
    en: "What you are nearest to. The words come by themselves while you play. There is more, and no hurry.",
  };
  const LEGEND: Bilingual = {
    es: "✓ se te ha quedado · • ya la conocías · 🌱 la has acertado un día",
    en: "✓ it has stuck · • you already knew it · 🌱 you have got it right on one day",
  };
  const GIFTS: Bilingual = {
    es: "Con los niveles llegan expresiones que se usan en España. Son tuyas para siempre.",
    en: "With the levels come expressions that people use in Spain. They are yours for good.",
  };

  // a year makes long lists: they start with the newest situations, and with
  // the commonest words of a shelf
  const SITUATIONS_FIRST = 6;
  const ON_SHELF = 40;
  /** the lists that show all they have: "situations", or a shelf's title */
  let whole = $state<Record<string, boolean>>({});

  const mine = $derived(mineFirst(progress?.situations ?? []));
  const listed = $derived(whole.situations ? mine : mine.slice(0, SITUATIONS_FIRST));
  const near = $derived(nearest(progress?.situations ?? [], 3));
  const stuck = $derived(shelves(words));
  const count = $derived(words.length > 0 ? ` (${words.length})` : "");
  const newestGifts = $derived([...gifts].reverse());

  const STATE: Record<WordState, { chip: string; mark: string; says: string }> = {
    stuck: { chip: "bg-lime-500/20 text-lime-500", mark: "✓", says: "se te ha quedado" },
    assumed: { chip: "bg-tubo-500/15 text-tubo-500", mark: "•", says: "ya la conocías" },
    fresh: { chip: "bg-mango-500/15 text-mango-500", mark: "🌱", says: "acertada un día" },
    missing: { chip: "bg-white/5 text-white/60", mark: "", says: "todavía no" },
  };

  $effect(() => {
    void Promise.all([api.progress(), api.stuckWords(), api.gifts()]).then(async ([p, w, g]) => {
      [progress, words, gifts] = [p, w, g];
      // Home links to a part of the page, which wasn't there until now
      await tick();
      const part = location.hash.slice(1);
      if (part) document.getElementById(part)?.scrollIntoView();
    });
  });

  onDestroy(stopAudio);
</script>

{#snippet text(t: Bilingual, key: string, look: string)}
  <p class={look}>{t.es}</p>
  {#if english[key]}
    <p class="mt-0.5 text-base text-tubo-500/90" lang="en">{t.en}</p>
  {/if}
{/snippet}

{#snippet sectionTop(id: string, title: Bilingual, about: Bilingual)}
  <header class="flex items-start gap-4">
    <div class="min-w-0 flex-1">
      <h2 {id} class="scroll-mt-5 text-2xl font-extrabold">{title.es}</h2>
      {#if english[id]}
        <p class="text-lg font-bold text-tubo-500/90" lang="en">{title.en}</p>
      {/if}
      <div class="mt-1">{@render text(about, id, "text-lg text-white/70")}</div>
    </div>
    <EnglishButton bind:shown={() => english[id] ?? false, (v) => (english[id] = v)} />
  </header>
{/snippet}

<!-- the rest of a list -->
{#snippet more(left: number, list: string)}
  <button
    class="pressable rounded-full bg-white/10 px-4 py-1 text-base font-bold hover:bg-white/20 phone:py-2"
    onclick={() => {
      sfx.click();
      whole[list] = true;
    }}
  >
    y {left} más
  </button>
{/snippet}

{#if progress}
  <div class="flex flex-col gap-10 phone:gap-8">
    <header class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h1 class="text-4xl font-extrabold phone:text-3xl">Lo que ya es tuyo 🌱</h1>
        {#if english.top}
          <p class="text-lg font-bold text-tubo-500/90" lang="en">What is yours by now</p>
        {/if}
        <div class="mt-1">{@render text(TOP, "top", "text-lg text-white/70")}</div>
      </div>
      <EnglishButton bind:shown={() => english.top ?? false, (v) => (english.top = v)} />
    </header>

    {#if mine.length > 0}
      <section class="flex flex-col gap-4" aria-labelledby="situations">
        {@render sectionTop("situations", { es: "Ya tienes las palabras para…", en: "You now have the words to…" }, SITUATIONS)}
        <ul class="grid grid-cols-1 gap-4 lg:grid-cols-2">
          {#each listed as situation (situation.id)}
            {@const note = countedOn(situation)}
            <li class="card p-5 phone:p-4">
              <div class="flex items-start gap-3">
                <div class="min-w-0 flex-1">
                  <h3 class="text-xl font-extrabold text-lime-500">✓ {situation.title.es}</h3>
                  {#if english[situation.id]}
                    <p class="text-base text-tubo-500/90" lang="en">{situation.title.en}</p>
                  {/if}
                </div>
                <EnglishButton bind:shown={() => english[situation.id] ?? false, (v) => (english[situation.id] = v)} />
              </div>
              <ul class="mt-2 flex flex-col gap-1">
                {#each situation.sentences as sentence (sentence.es)}
                  <li class="flex items-start gap-3">
                    <button
                      class="pressable flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-white/10 text-base hover:bg-white/20"
                      aria-label="Escuchar «{sentence.es}»"
                      onclick={() => playRoundAudio(null, sentence.es)}
                    >
                      🔊
                    </button>
                    <div class="min-w-0 flex-1 py-1.5">
                      <p class="text-lg font-semibold leading-snug [overflow-wrap:anywhere]">{sentence.es}</p>
                      {#if english[situation.id]}
                        <p class="text-base text-tubo-500/90" lang="en">{sentence.en}</p>
                      {/if}
                    </div>
                  </li>
                {/each}
              </ul>
              {#if note}
                <div class="mt-2">{@render text(note, situation.id, "text-sm text-white/50")}</div>
              {/if}
            </li>
          {/each}
        </ul>
        {#if listed.length < mine.length}
          <div class="text-center">{@render more(mine.length - listed.length, "situations")}</div>
        {/if}
      </section>
    {/if}

    {#if near.length > 0}
      <section class="flex flex-col gap-4" aria-labelledby="next">
        {@render sectionTop("next", { es: "En camino", en: "On the way" }, NEXT)}
        {#if near.some((s) => s.words.some((w) => w.state !== "missing"))}
          <div class="-mt-2">{@render text(LEGEND, "next", "text-base text-white/50")}</div>
        {/if}
        <ul class="grid grid-cols-1 gap-3 lg:grid-cols-3">
          {#each near as situation (situation.id)}
            <li class="card p-4">
              <h3 class="text-lg font-extrabold">{situation.title.es}</h3>
              {#if english.next}
                <p class="text-base text-tubo-500/90" lang="en">{situation.title.en}</p>
              {/if}
              <ul class="mt-2 flex flex-wrap gap-1.5">
                {#each situation.words as word (word.wordId)}
                  {@const look = STATE[word.state]}
                  <li class="rounded-full px-2.5 py-0.5 text-base font-bold {look.chip}" title={look.says}>
                    {#if look.mark}<span aria-hidden="true">{look.mark}</span>{/if}
                    {word.lemma}<span class="sr-only">, {look.says}</span>
                  </li>
                {/each}
              </ul>
              {#if situation.closedTense}
                {@const name = TENSE_TEXTS[situation.closedTense].name}
                <p class="mt-2 text-sm text-white/60">
                  Necesita el {name.es.toLowerCase()}, que está en <a class="font-bold text-grape-400 hover:underline" href="/grammar">Gramática</a>.
                </p>
                {#if english.next}
                  <p class="text-sm text-tubo-500/90" lang="en">It needs the {name.en.toLowerCase()} tense, which is in Gramática.</p>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <section class="flex flex-col gap-4" aria-labelledby="words">
      {@render sectionTop("words", { es: `Palabras que se te han quedado${count}`, en: `Words that have stuck${count}` }, WORDS)}
      {#if stuck.length === 0}
        <div class="card p-5">{@render text(NO_WORDS, "words", "text-lg text-white/70")}</div>
      {/if}
      {#each stuck as shelf (shelf.title.es)}
        {@const shown = whole[shelf.title.es] ? shelf.words : shelf.words.slice(0, ON_SHELF)}
        <div class="card p-5 phone:p-4">
          <h3 class="text-xl font-extrabold">
            {shelf.title.es} <span class="text-base font-semibold text-white/50">({shelf.words.length})</span>
          </h3>
          {#if english.words}
            <p class="text-base text-tubo-500/90" lang="en">{shelf.title.en}</p>
          {/if}
          <ul class="mt-3 flex flex-wrap gap-2">
            {#each shown as word (word.wordId)}
              <li class="max-w-full rounded-full bg-lime-500/15 px-3 py-1 text-base font-bold text-lime-500 [overflow-wrap:anywhere]">{word.lemma}</li>
            {/each}
            {#if shown.length < shelf.words.length}
              <li>{@render more(shelf.words.length - shown.length, shelf.title.es)}</li>
            {/if}
          </ul>
        </div>
      {/each}
    </section>

    <section class="flex flex-col gap-4" aria-labelledby="gifts">
      {@render sectionTop("gifts", { es: "Tus regalos 🎁", en: "Your gifts" }, GIFTS)}
      <ul class="grid grid-cols-1 gap-4 lg:grid-cols-2">
        {#each newestGifts as gift (gift.level)}
          <li class="flex"><GiftCard {gift} /></li>
        {/each}
        {#if progress.nextGift !== null}
          <li class="flex min-h-24 items-center justify-center rounded-3xl border border-dashed border-white/15 p-5 text-center text-lg text-white/60">
            🎁 En el nivel {progress.nextGift} hay {progress.gifts === 0 ? "uno" : "otro"} para ti.
          </li>
        {/if}
      </ul>
    </section>

    <footer class="text-sm text-white/40">
      Las frases son de Tatoeba (CC BY 2.0), escritas por {progress.authors.join(", ")}.
    </footer>
  </div>
{/if}
