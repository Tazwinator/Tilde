<script lang="ts">
  import { tick, untrack } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { pushState } from "$app/navigation";
  import { page } from "$app/state";
  import { api } from "$lib/api";
  import AdultNoteCard from "$lib/components/AdultNoteCard.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import { celebrate } from "$lib/celebrate.svelte";
  import { confettiCenter } from "$lib/confetti";
  import { sfx } from "$lib/sfx";
  import type { Bilingual, ConjRow, Phrase, WordDetail, WordHit } from "$lib/contract";
  import { articleNote, fitWord, glossText, posLabel } from "$lib/defs";
  import { ownEnglish } from "$lib/english.svelte";
  import { commonness, dueIn } from "$lib/format";
  import { isStacked, onTouch } from "$lib/screen";
  import { PERSONS, tenseEnglish } from "$lib/tenses";
  import { createWordCard } from "$lib/wordCard";

  // of the search and its list; a word's card has its own
  const english = ownEnglish();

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
  const joined = (parts: (string | null)[]) => parts.filter(Boolean).join(" · ");
  const meta = $derived.by((): Bilingual => {
    if (!detail) return { es: "", en: "" };
    const { ipa, pos, gender, rank } = detail.word;
    const howCommon = commonness(rank);
    const label = pos ? posLabel(pos, gender) : null;
    return {
      es: joined([ipa, label && label.es, howCommon.es, `n.º ${rank}`]),
      en: joined([label && label.en, howCommon.en, `number ${rank}`]),
    };
  });
  // "conocida" or "aprendiendo", by the same flag as the list beside it and
  // Home's count: never the scheduler's own state, which says something else
  const cardLine = $derived.by((): Bilingual => {
    if (!detail?.card) return { es: "🌱 todavía no la has visto", en: "you haven't met it yet" };
    if (detail.card.reps === 0) return { es: "🌱 sale pronto", en: "coming up soon" };
    const due = dueIn(detail.card.dueInDays);
    const strength = Math.round(detail.card.strength * 100);
    return {
      es: joined([detail.word.known ? "📚 conocida" : "📚 aprendiendo", `repaso ${due.es}`, `fuerza ${strength}\u00a0%`]),
      en: joined([detail.word.known ? "known" : "learning", `review ${due.en}`, `memory ${strength}%`]),
    };
  });
  // nobody orders "él" or "ella" to do anything
  const personOf = (row: ConjRow) =>
    row.tense === "imperativo" ? row.person.replace("él/ella/usted", "usted").replace("ellos/ellas/ustedes", "ustedes") : row.person;

  const note = $derived(detail ? articleNote(detail.word) : null);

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
  /** what the list answers, and the box it scrolls in */
  let answered = "";
  let list = $state<HTMLElement>();
  async function doSearch() {
    const mine = ++searches;
    searching = true;
    try {
      const text = query.trim();
      const found = await Promise.all([api.searchWords(text, MOST), api.searchPhrases(text)]);
      if (mine !== searches) return;
      [results, phrases] = found;
      if (text === answered) return;
      // the best match is the first one, wherever the list was before
      answered = text;
      list?.scrollTo(0, 0);
      if (isStacked() && !detail) window.scrollTo(0, 0);
    } finally {
      if (mine === searches) searching = false;
    }
  }

  // The same for a word's card, which is asked for by opening a word and by
  // the two buttons on the open one: the last one asked for is the one shown.
  const card = createWordCard({ ...api, addOwnWord: async (wordId) => celebrate((await api.addOwnWord(wordId)).newBadges) });

  // In one column the card takes the place of the list, and a phone's Back
  // must bring the list back, not leave Explorar. So there each card is an
  // entry of its own in the history, and Back goes through them.
  let entry: number | undefined; // the entry we are on: its word, or none for the list
  let listY = 0; // how far down the list was

  async function open(w: { wordId: number }) {
    sfx.click();
    const y = window.scrollY;
    if (!(await show(w.wordId)) || !isStacked()) return;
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
    if (isStacked()) window.scrollTo(0, 0);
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

<PageTitle is={detail?.word.lemma ?? "Explorar"} />

{#snippet phrase(p: Phrase)}
  <p class="text-lg font-extrabold">
    {p.es} <span class="text-base font-normal text-white/55">{p.glossEn}</span>
  </p>
  {#if p.exampleEs}
    <p class="text-base italic text-white/80">"{p.exampleEs}"</p>
    {#if p.exampleEn}<p class="text-base text-white/55">{p.exampleEn}</p>{/if}
    {#if p.credit}<p class="mt-0.5 text-xs text-white/35">{p.credit}</p>{/if}
  {/if}
{/snippet}

<!-- In one column there is one thing at a time: the search and its list, or a
  word's card. -->
<div class="flex flex-col gap-6 phone:gap-4">
  <header class={detail ? "stacked:hidden" : ""}>
    <div class="flex items-start gap-3">
      <h1 class="min-w-0 flex-1 text-4xl font-extrabold phone:text-3xl">Explorar 🔍<En text="Explore" /></h1>
      <span class="mt-1.5"><EnglishButton /></span>
    </div>
    <p class="mt-1 text-lg text-white/60">
      Busca cualquier palabra y mira todo lo que sabemos de ella.
      <En text="Look up any word, in Spanish or in English, and see all there is about it." />
    </p>
  </header>

  <input
    type="search"
    bind:value={query}
    oninput={onInput}
    onkeydown={(e) => {
      // the results are there already: this is for the keyboard over them
      if (e.key === "Enter" && onTouch()) e.currentTarget.blur();
    }}
    enterkeyhint="search"
    autocapitalize="off"
    autocorrect="off"
    class="w-full rounded-3xl border-2 border-white/15 bg-white/5 px-6 py-4 text-xl font-semibold text-ellipsis outline-none transition-colors focus:border-grape-400 phone:px-5 phone:py-3 phone:text-lg {detail ? 'stacked:hidden' : ''}"
    placeholder={english.shown ? "Look up a word or a form… (hablar, tengo)" : "Buscar palabra o forma… (p. ej. hablar, tengo)"}
    aria-label="Buscar palabras"
  />

  <div class="grid grid-cols-1 gap-6 beside:grid-cols-[1fr_1.2fr]">
    <!-- Results list. Beside a card it stays in sight, and scrolls by itself;
      the room round it is for the card that grows under the mouse. -->
    <div
      bind:this={list}
      class="flex flex-col gap-2 beside:sticky beside:top-6 beside:-mx-2 beside:-mt-2 beside:max-h-[60vh] beside:self-start beside:overflow-y-auto beside:px-2 beside:pt-2 {detail ? 'stacked:hidden' : ''}"
      aria-label="Resultados"
    >
      {#if searching && results.length + phrases.length === 0}
        <p class="p-4 text-lg text-white/50">Buscando…<En text="Looking…" /></p>
      {:else if results.length + phrases.length === 0}
        <div class="card p-8 text-center">
          <p class="text-4xl" aria-hidden="true">🕳️</p>
          <p class="mt-2 text-lg text-white/60">Nada por aquí. ¡Prueba otra palabra!<En text="Nothing here. Try another word!" /></p>
        </div>
      {/if}
      {#each phrases as p (p.id)}
        <div class="card flex items-start gap-3 p-4">
          <div class="min-w-0 flex-1">{@render phrase(p)}</div>
          <button
            class="pressable shrink-0 rounded-full bg-white/10 px-3 py-1 text-sm font-bold hover:bg-white/20 phone:h-11 phone:w-11 touch:h-11 touch:w-11"
            aria-label={`Escuchar «${p.es}»`}
            onclick={() => void api.speak(p.es)}
          >
            🔊
          </button>
        </div>
      {/each}
      {#each results as w (w.wordId)}
        <button
          class="card card-hover pressable flex items-center gap-3 p-4 text-left {detail?.word.wordId === w.wordId ? 'outline-2 -outline-offset-2 outline-grape-400' : ''}"
          aria-current={detail?.word.wordId === w.wordId ? "true" : undefined}
          onclick={() => open(w)}
        >
          <!-- A long lemma would squeeze the gloss to a letter or two: the
               gloss keeps room for a few words, and goes under it instead. -->
          <span class="@container flex min-w-0 flex-1 flex-wrap items-baseline gap-x-3">
            <span class="min-w-0 text-2xl font-extrabold">
              <span class="fit-word" style={fitWord(w.lemma)}>{#if w.article}<span class="text-white/45">{w.article}</span>{" "}{/if}{w.lemma}</span>
            </span>
            <span class="min-w-24 flex-1 truncate text-base text-white/55">{#if w.adult}<span class="font-bold text-coral-500">+18</span>{" · "}{/if}{glossText(w, defLang)}</span>
          </span>
          <span
            class="whitespace-nowrap rounded-full px-2.5 py-0.5 text-sm font-bold
              {w.known ? 'bg-lime-500/20 text-lime-500' : w.inDeck ? 'bg-tubo-500/15 text-tubo-500' : 'bg-white/10 text-white/50'}"
          >
            {w.known ? "✓ conocida" : w.inDeck ? "aprendiendo" : "nueva"}<En text={w.known ? "known" : w.inDeck ? "learning" : "new"} plain small />
          </span>
        </button>
      {/each}
      {#if results.length >= MOST}
        <p class="px-2 py-1 text-sm text-white/45">
          {query.trim() ? `Las ${MOST} mejores coincidencias. Escribe más letras para afinar.` : `Las ${MOST} palabras más comunes. Escribe para buscar entre todas.`}
          <En
            text={query.trim() ? `The ${MOST} best matches. Type more letters to narrow it down.` : `The ${MOST} commonest words. Type to search them all.`}
            small
          />
        </p>
      {/if}
    </div>

    <!-- Detail panel -->
    <div bind:this={detailEl} class="scroll-mt-6 {detail ? '' : 'stacked:hidden'}">
      {#if detail}
        <EnglishPart>
          <button class="pressable mb-3 rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 beside:hidden" onclick={back}>
            ← Volver<En text="Back" plain small />
          </button>
          <div class="card anim-pop p-6 phone:p-5">
            <div class="flex items-start gap-3">
              <div class="@container min-w-0 flex-1">
                <h2 bind:this={detailHeading} tabindex="-1" class="text-4xl font-black phone:text-3xl">
                  <span class="fit-word" style={fitWord(detail.word.lemma)}>
                    {#if detail.word.article}<span class="text-white/45">{detail.word.article}</span>{" "}{/if}{detail.word.lemma}
                  </span>
                </h2>
                <p class="mt-0.5 text-base text-white/50">{meta.es}<En text={meta.en} small /></p>
                {#if note}
                  <p class="mt-0.5 text-base font-semibold"><English text={note} class="text-tubo-500" small /></p>
                {/if}
              </div>
              <EnglishButton />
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

            {#if detail.adultNote}
              <AdultNoteCard note={detail.adultNote} away class="mt-4" />
            {/if}

            <p class="mt-3 inline-block rounded-3xl bg-white/10 px-4 py-1.5 text-base font-bold">{cardLine.es}<En text={cardLine.en} small /></p>
            {#if detail.word.own}
              <a href="/words" class="pressable mt-3 inline-block rounded-full bg-grape-500/25 px-4 py-1.5 text-base font-bold hover:bg-grape-500/40">⭐ en Mis palabras<En text="in My words" plain small /></a>
            {:else}
              <button class="pressable mt-3 rounded-full border border-grape-400/50 px-4 py-1.5 text-base font-bold hover:bg-grape-500/25 phone:py-2.5" onclick={addOwn}>
                ⭐ Añadir a mis palabras<En text="Add to my words" plain small />
              </button>
            {/if}

            {#if detail.synonyms.length > 0}
              <h3 class="mt-5 text-lg font-extrabold">Sinónimos<En text="Words that mean the same" /></h3>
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
              <h3 class="mt-5 text-lg font-extrabold">Ejemplos<En text="Examples" /></h3>
              {#each detail.sentences as s (s.id)}
                <div class="mt-2 rounded-2xl bg-white/5 p-3">
                  <p class="text-lg italic">"{s.es}"</p>
                  {#if s.en}<p class="text-base text-white/55">{s.en}</p>{/if}
                  {#if s.credit}<p class="mt-0.5 text-xs text-white/35">{s.credit}</p>{/if}
                </div>
              {/each}
            {/if}

            {#if detail.phrases.length > 0}
              <h3 class="mt-5 text-lg font-extrabold">Expresiones<En text="Set phrases" /></h3>
              {#each detail.phrases as p (p.id)}
                <div class="mt-2 rounded-2xl bg-white/5 p-3">{@render phrase(p)}</div>
              {/each}
            {/if}

            {#if detail.conjugations && detail.conjugations.length > 0}
              <h3 class="mt-5 text-lg font-extrabold">Conjugación<En text="Verb forms" /></h3>
              <div class="mt-2 flex flex-wrap gap-2">
                {#each tenses as t (t)}
                  <button
                    class="rounded-full px-4 py-1.5 text-base font-bold transition-colors phone:py-2
                      {shownTense === t ? 'bg-grape-500 text-white' : 'bg-white/10 text-white/60 hover:bg-white/20'}"
                    onclick={() => (activeTense = t)}
                  >
                    {t}<En text={tenseEnglish(t)} plain small />
                  </button>
                {/each}
              </div>
              <!-- where it is narrow the persons break, after a slash, and the forms don't -->
              <table class="mt-3 w-full text-lg phone:text-base">
                <tbody>
                  {#each tenseRows as r (r.person + r.tense)}
                    <tr class="border-b border-white/5 last:border-0">
                      <td class="py-1.5 pr-4 text-white/55 phone:pr-2">{personOf(r).replaceAll("/", "/\u200b")}<En text={PERSONS[personOf(r)]} small /></td>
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
                ✓ Marcar como conocida<En text="I know it already: a review in six months" plain small />
              </button>
              <button class="pressable rounded-2xl bg-white/10 px-5 py-3 text-lg font-bold hover:bg-white/20" onclick={resetWord}>
                ↺ Reiniciar<En text="Start over with this word" plain small />
              </button>
            </div>
          </div>
        </EnglishPart>
      {:else}
        <div class="card flex h-full min-h-60 flex-col items-center justify-center p-8 text-center">
          <span class="anim-float text-5xl" aria-hidden="true">📖</span>
          <p class="mt-3 text-lg text-white/50">Toca una palabra para ver su ficha completa.<En text="Tap a word to see all about it." /></p>
        </div>
      {/if}
    </div>
  </div>
</div>
