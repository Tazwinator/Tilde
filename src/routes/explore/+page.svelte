<script lang="ts">
  import { tick, untrack } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { pushState } from "$app/navigation";
  import { page } from "$app/state";
  import { api } from "$lib/api";
  import { celebrate } from "$lib/celebrate.svelte";
  import { confettiCenter } from "$lib/confetti";
  import { sfx } from "$lib/sfx";
  import type { ConjRow, Phrase, WordDetail, WordHit } from "$lib/contract";
  import { articleNote, glossText, posLabel } from "$lib/defs";
  import { dueIn } from "$lib/format";
  import { onPhone } from "$lib/screen";
  import { createWordCard } from "$lib/wordCard";

  let query = $state("");
  let results = $state<WordHit[]>([]);
  let phrases = $state<Phrase[]>([]);
  let detail = $state<WordDetail | null>(null);
  let defLang = $state("en");
  let searching = $state(false);
  let activeTense = $state<string | null>(null);
  let detailEl = $state<HTMLElement>();
  let detailHeading = $state<HTMLElement>();

  const tenses = $derived.by(() => {
    const rows: ConjRow[] = detail?.conjugations ?? [];
    return [...new Set(rows.map((r) => r.tense))];
  });
  // the table opens on the present, wherever the data lists it
  const shownTense = $derived(activeTense ?? (tenses.includes("presente") ? "presente" : tenses[0]));
  const tenseRows = $derived((detail?.conjugations ?? []).filter((r) => r.tense === shownTense));

  // Both lines are joined here, not in the markup: there Svelte trims the
  // space at the edge of a block, and "verbo ·puesto" is what came out.
  const meta = $derived(
    detail
      ? [detail.word.ipa, detail.word.pos && posLabel(detail.word.pos, detail.word.gender), `puesto n.º ${detail.word.rank}`, detail.word.level].filter(Boolean).join(" · ")
      : "",
  );
  // "conocida" or "aprendiendo", by the same flag as the list beside it and
  // Home's count: never the scheduler's own state, which says something else
  const cardLine = $derived(
    detail?.card
      ? [
          detail.word.known ? "conocida" : "aprendiendo",
          `repaso ${dueIn(detail.card.dueInDays)}`,
          `fuerza ${Math.round(detail.card.strength * 100)}%`,
        ].join(" · ")
      : "",
  );

  let debounce: ReturnType<typeof setTimeout> | undefined;
  function onInput() {
    clearTimeout(debounce);
    debounce = setTimeout(() => void doSearch(), 250);
  }

  // The list shows this many words at most, the best matches first; when it
  // is full it says so, since it has no end to scroll to.
  const MOST = 50;

  // Answers can come back out of order; only the latest search fills the list.
  let searches = 0;
  async function doSearch() {
    const mine = ++searches;
    searching = true;
    try {
      const text = query.trim();
      const found = await Promise.all([api.searchWords(text, MOST), api.searchPhrases(text)]);
      if (mine === searches) [results, phrases] = found;
    } finally {
      if (mine === searches) searching = false;
    }
  }

  // The same for a word's card, which is asked for by opening a word and by
  // the two buttons on the open one: the last one asked for is the one shown.
  const card = createWordCard({ ...api, addOwnWord: async (wordId) => celebrate((await api.addOwnWord(wordId)).newBadges) });

  // On a phone the card takes the place of the list, and the phone's Back
  // must bring the list back, not leave Explorar. So there each card is an
  // entry of its own in the history, and Back goes through them.
  let entry: number | undefined; // the entry we are on: its word, or none for the list
  let listY = 0; // how far down the list was

  async function open(w: { wordId: number }) {
    sfx.click();
    const y = window.scrollY;
    if (!(await show(w.wordId)) || !onPhone()) return;
    if (entry === undefined) listY = y;
    entry = w.wordId;
    pushState("", { word: w.wordId });
  }

  $effect(() => {
    const word = page.state.word;
    untrack(() => {
      if (word === entry) return;
      entry = word;
      if (word === undefined) void closeCard();
      else void show(word);
    });
  });

  function back() {
    sfx.click();
    // no entry: the card was opened in a wider window
    if (entry === undefined) void closeCard();
    else history.back();
  }

  async function closeCard() {
    card.close();
    detail = null;
    await tick();
    window.scrollTo(0, listY);
  }

  /** Puts a word's card up. False if another was asked for meanwhile, or there is none. */
  async function show(wordId: number): Promise<boolean> {
    const answer = await card.open(wordId);
    if (!answer.current) return false;
    detail = answer.detail;
    activeTense = null;
    // a word the dictionary no longer has: the panel is back to its hint
    if (!detail) return false;
    await tick();
    if (!detailEl) return true;
    if (onPhone()) window.scrollTo(0, 0);
    // In one column the card opens below the list, out of sight. Beside the
    // list its top is already showing, and then the page stays where it is:
    // "nearest" would not do, as it pulls any card taller than the window up
    // to the top. (Measured on the panel, not the card, which is mid-pop.)
    const top = detailEl.getBoundingClientRect().top;
    if (top < 0 || top > window.innerHeight / 2) {
      detailEl.scrollIntoView({ block: "start", behavior: prefersReducedMotion.current ? "auto" : "smooth" });
    }
    // and focus goes with it, so the card's buttons are the next Tab stop
    detailHeading?.focus({ preventScroll: true });
    return true;
  }

  async function markKnown() {
    if (!detail) return;
    const answer = await card.markKnown(detail.word.wordId);
    if (answer.current) detail = answer.detail;
    // Only now that it is saved: a change that failed must not sound like
    // one that worked. Nor one that did nothing, the word being gone.
    if (!answer.current || answer.detail) {
      sfx.correct(0);
      confettiCenter(60);
    }
    await doSearch();
  }

  async function addOwn() {
    if (!detail) return;
    const answer = await card.addOwn(detail.word.wordId);
    if (answer.current) detail = answer.detail;
    sfx.pop();
    await doSearch();
  }

  async function resetWord() {
    if (!detail) return;
    sfx.click();
    const answer = await card.reset(detail.word.wordId);
    if (answer.current) detail = answer.detail;
    await doSearch();
  }

  $effect(() => {
    void (async () => {
      defLang = (await api.profile()).definitionLang;
      await doSearch();
    })();
  });
</script>

{#snippet phrase(p: Phrase)}
  <p class="text-lg font-extrabold">
    {p.es} <span class="text-base font-normal text-white/55">{p.glossEn}</span>
  </p>
  {#if p.exampleEs}
    <p class="text-base italic text-white/80">"{p.exampleEs}"</p>
    {#if p.exampleEn}<p class="text-base text-white/55">{p.exampleEn}</p>{/if}
  {/if}
{/snippet}

<!-- On a phone there is one thing at a time: the search and its list, or a
  word's card. -->
<div class="flex flex-col gap-6 phone:gap-4">
  <header class={detail ? "phone:hidden" : ""}>
    <h1 class="text-4xl font-extrabold">Explorar 🔍</h1>
    <p class="mt-1 text-lg text-white/60">Busca cualquier palabra y mira todo lo que sabemos de ella.</p>
  </header>

  <input
    type="search"
    bind:value={query}
    oninput={onInput}
    onkeydown={(e) => {
      // the results are there already: this is for the keyboard over them
      if (e.key === "Enter" && onPhone()) e.currentTarget.blur();
    }}
    enterkeyhint="search"
    autocapitalize="off"
    autocorrect="off"
    class="w-full rounded-3xl border-2 border-white/15 bg-white/5 px-6 py-4 text-xl font-semibold text-ellipsis outline-none transition-colors focus:border-grape-400 phone:px-5 phone:py-3 phone:text-lg {detail ? 'phone:hidden' : ''}"
    placeholder="Buscar palabra o forma… (p. ej. hablar, tengo)"
    aria-label="Buscar palabras"
  />

  <div class="grid grid-cols-1 gap-6 lg:grid-cols-[1fr_1.2fr]">
    <!-- Results list -->
    <div
      class="flex max-h-[60vh] flex-col gap-2 overflow-y-auto pr-1 phone:max-h-none phone:overflow-visible phone:pr-0 {detail ? 'phone:hidden' : ''}"
      aria-label="Resultados"
    >
      {#if searching && results.length + phrases.length === 0}
        <p class="p-4 text-lg text-white/50">Buscando…</p>
      {:else if results.length + phrases.length === 0}
        <div class="card p-8 text-center">
          <p class="text-4xl" aria-hidden="true">🕳️</p>
          <p class="mt-2 text-lg text-white/60">Nada por aquí. ¡Prueba otra palabra!</p>
        </div>
      {/if}
      {#each phrases as p (p.id)}
        <div class="card flex items-start gap-3 p-4">
          <div class="min-w-0 flex-1">{@render phrase(p)}</div>
          <button
            class="pressable rounded-full bg-white/10 px-3 py-1 text-sm font-bold hover:bg-white/20 phone:h-11 phone:w-11 phone:shrink-0"
            aria-label={`Escuchar «${p.es}»`}
            onclick={() => void api.speak(p.es)}
          >
            🔊
          </button>
        </div>
      {/each}
      {#each results as w (w.wordId)}
        <button
          class="card card-hover pressable flex items-center gap-3 p-4 text-left"
          onclick={() => open(w)}
        >
          <!-- A long lemma would squeeze the gloss to a letter or two: the
               gloss keeps room for a few words, and goes under it instead. -->
          <span class="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-3">
            <span class="min-w-0 text-2xl font-extrabold [overflow-wrap:anywhere]">
              {#if w.article}<span class="text-white/45">{w.article}</span>{" "}{/if}{w.lemma}
            </span>
            <span class="min-w-24 flex-1 truncate text-base text-white/55">{glossText(w, defLang)}</span>
          </span>
          <span class="rounded-full bg-tubo-500/15 px-2.5 py-0.5 text-sm font-bold text-tubo-500">{w.level}</span>
          <span
            class="whitespace-nowrap rounded-full px-2.5 py-0.5 text-sm font-bold
              {w.known ? 'bg-lime-500/20 text-lime-500' : w.inDeck ? 'bg-tubo-500/15 text-tubo-500' : 'bg-white/10 text-white/50'}"
          >
            {w.known ? "✓ conocida" : w.inDeck ? "aprendiendo" : "nueva"}
          </span>
        </button>
      {/each}
      {#if results.length >= MOST}
        <p class="px-2 py-1 text-sm text-white/45">
          {query.trim() ? `Las ${MOST} mejores coincidencias. Escribe más letras para afinar.` : `Las ${MOST} palabras más comunes. Escribe para buscar entre todas.`}
        </p>
      {/if}
    </div>

    <!-- Detail panel -->
    <div bind:this={detailEl} class="scroll-mt-6 {detail ? '' : 'phone:hidden'}">
      {#if detail}
        <button class="pressable mb-3 rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 side:hidden" onclick={back}>
          ← Volver
        </button>
        <div class="card anim-pop p-6 phone:p-5">
          <div class="flex items-start gap-3">
            <div class="min-w-0 flex-1">
              <h2 bind:this={detailHeading} tabindex="-1" class="text-4xl font-black [overflow-wrap:anywhere] phone:text-3xl">
                {#if detail.word.article}<span class="text-white/45">{detail.word.article}</span>{" "}{/if}{detail.word.lemma}
              </h2>
              <p class="mt-0.5 text-base text-white/50">{meta}</p>
              {#if articleNote(detail.word)}
                <p class="mt-0.5 text-base font-semibold text-tubo-500">{articleNote(detail.word)}</p>
              {/if}
            </div>
            <button
              class="pressable flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-tubo-500 to-grape-500 text-xl shadow-lg hover:brightness-110"
              aria-label="Pronunciar"
              onclick={() => void api.speak(detail!.word.lemma)}
            >
              🔊
            </button>
          </div>

          <dl class="mt-4 grid gap-2 text-lg">
            <div class="flex gap-2">
              <dt class="w-10 shrink-0 text-white/40">EN</dt>
              <dd class="font-semibold">{detail.word.glossEn ?? "—"}</dd>
            </div>
            <div class="flex gap-2">
              <dt class="w-10 shrink-0 text-white/40">ES</dt>
              <dd class="font-semibold">{detail.word.glossEs ?? "—"}</dd>
            </div>
          </dl>

          {#if detail.card && detail.card.reps === 0}
            <p class="mt-3 inline-block rounded-full bg-white/10 px-4 py-1.5 text-base font-bold">🌱 sale pronto</p>
          {:else if detail.card}
            <p class="mt-3 inline-block rounded-full bg-white/10 px-4 py-1.5 text-base font-bold">📚 {cardLine}</p>
          {:else}
            <p class="mt-3 inline-block rounded-full bg-white/10 px-4 py-1.5 text-base font-bold">🌱 sin tarjeta todavía</p>
          {/if}
          {#if detail.word.own}
            <a href="/words" class="pressable mt-3 inline-block rounded-full bg-grape-500/25 px-4 py-1.5 text-base font-bold hover:bg-grape-500/40">⭐ en Mis palabras</a>
          {:else}
            <button class="pressable mt-3 rounded-full border border-grape-400/50 px-4 py-1.5 text-base font-bold hover:bg-grape-500/25 phone:py-2.5" onclick={addOwn}>
              ⭐ Añadir a mis palabras
            </button>
          {/if}

          {#if detail.synonyms.length > 0}
            <h3 class="mt-5 text-lg font-extrabold">Sinónimos</h3>
            {#each detail.synonyms as group (group.meaning)}
              <div class="mt-2 flex flex-wrap items-center gap-2">
                <span class="text-base text-white/55">{group.meaning}</span>
                {#each group.words as w (w.wordId)}
                  <button
                    class="pressable rounded-full bg-white/10 px-3.5 py-1 text-base font-bold hover:bg-white/20 phone:py-2"
                    onclick={() => open(w)}
                  >
                    {w.lemma}
                  </button>
                {/each}
              </div>
            {/each}
          {/if}

          {#if detail.sentences.length > 0}
            <h3 class="mt-5 text-lg font-extrabold">Ejemplos</h3>
            {#each detail.sentences as s (s.id)}
              <div class="mt-2 rounded-2xl bg-white/5 p-3">
                <p class="text-lg italic">"{s.es}"</p>
                {#if s.en}<p class="text-base text-white/55">{s.en}</p>{/if}
                {#if s.author}<p class="mt-0.5 text-xs text-white/35">{s.author} · Tatoeba</p>{/if}
              </div>
            {/each}
          {/if}

          {#if detail.phrases.length > 0}
            <h3 class="mt-5 text-lg font-extrabold">Expresiones</h3>
            {#each detail.phrases as p (p.id)}
              <div class="mt-2 rounded-2xl bg-white/5 p-3">{@render phrase(p)}</div>
            {/each}
          {/if}

          {#if detail.conjugations && detail.conjugations.length > 0}
            <h3 class="mt-5 text-lg font-extrabold">Conjugación</h3>
            <div class="mt-2 flex flex-wrap gap-2">
              {#each tenses as t (t)}
                <button
                  class="rounded-full px-4 py-1.5 text-base font-bold transition-colors phone:py-2
                    {shownTense === t ? 'bg-grape-500 text-white' : 'bg-white/10 text-white/60 hover:bg-white/20'}"
                  onclick={() => (activeTense = t)}
                >
                  {t}
                </button>
              {/each}
            </div>
            <table class="mt-3 w-full text-lg">
              <tbody>
                {#each tenseRows as r (r.person + r.tense)}
                  <tr class="border-b border-white/5 last:border-0">
                    <td class="py-1.5 pr-4 text-white/55">{r.person}</td>
                    <td class="py-1.5 font-bold">{r.form}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}

          <div class="mt-6 flex gap-3 max-sm:flex-col">
            <button
              class="pressable flex-1 rounded-2xl bg-lime-500 py-3 text-lg font-extrabold text-night-900 hover:brightness-110 {detail.word.known ? 'opacity-40' : ''}"
              disabled={detail.word.known}
              onclick={markKnown}
            >
              ✓ Marcar como conocida
            </button>
            <button class="pressable rounded-2xl bg-white/10 px-5 py-3 text-lg font-bold hover:bg-white/20" onclick={resetWord}>
              ↺ Reiniciar
            </button>
          </div>
        </div>
      {:else}
        <div class="card flex h-full min-h-60 flex-col items-center justify-center p-8 text-center">
          <span class="anim-float text-5xl" aria-hidden="true">📖</span>
          <p class="mt-3 text-lg text-white/50">Toca una palabra para ver su ficha completa.</p>
        </div>
      {/if}
    </div>
  </div>
</div>
