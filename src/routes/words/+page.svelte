<script lang="ts">
  import { tick, untrack } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { ONLY_THERE } from "$lib/adults";
  import { api } from "$lib/api";
  import { celebrate } from "$lib/celebrate.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import Letters from "$lib/components/Letters.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import type { Bilingual, OwnAdded, OwnLookup, OwnWord, TopicInfo } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { spanishOf, waiting } from "$lib/own";
  import { onTouch } from "$lib/screen";
  import { sfx } from "$lib/sfx";
  import { whatIsOn } from "$lib/topics";
  import Found from "./Found.svelte";
  import OwnRow from "./OwnRow.svelte";

  // What the player hears away from Tilde goes in here, as it sounds to them,
  // and comes up in their sessions.

  let list = $state<OwnWord[] | null>(null);
  let topics = $state<TopicInfo[] | null>(null);
  let query = $state("");
  let found = $state<OwnLookup | null>(null);
  let looking = $state(false);
  const english = ownEnglish();
  let definitionLang = $state("en");
  let input = $state<HTMLInputElement>();
  /** the entry of the list that is open */
  let openId = $state<number | null>(null);
  /** what was done last, and the way back from it */
  let done = $state<(Bilingual & { undo: (() => Promise<unknown>) | null }) | null>(null);

  const NO_TOPICS: Bilingual = {
    es: "Elige qué palabras salen antes: casa, comida, cotilleo…",
    en: "Pick which words come first: home, food, gossip…",
  };
  const ABOUT: Bilingual = {
    es: "¿Has oído algo por ahí? Apúntalo como te suene. Sale en tus próximas sesiones.",
    en: "Heard something out there? Jot it down the way it sounds to you. It comes up in your next sessions.",
  };
  // misspelt on purpose: that is what the box is for
  const TRY = ["aora", "me apetece", "murselago", "fridge"];

  const waits = $derived(waiting(list ?? []));

  async function load() {
    list = await api.ownWords();
  }

  // Answers can come back out of order; only the latest one counts.
  let asked = 0;
  let debounce: ReturnType<typeof setTimeout> | undefined;

  function onInput() {
    clearTimeout(debounce);
    done = null;
    // so that nothing stays up that belongs to what was there before
    if (query.trim() === "") void lookUp();
    else debounce = setTimeout(() => void lookUp(), 250);
  }

  async function lookUp() {
    const mine = ++asked;
    const text = query.trim();
    if (text === "") {
      found = null;
      looking = false;
      return;
    }
    looking = true;
    try {
      const answer = await api.lookUpOwn(text);
      if (mine === asked) found = answer;
    } finally {
      if (mine === asked) looking = false;
    }
  }

  function look(text: string) {
    query = text;
    done = null;
    clearTimeout(debounce);
    void lookUp();
  }

  function clear() {
    look("");
    // a phone would put its keyboard over the answer
    if (!onTouch()) input?.focus();
  }

  /** Something is on the list now. `stay`: there may be more to add of what was typed. */
  async function added({ word, newBadges }: OwnAdded, stay: boolean) {
    const isNew = !list?.some((own) => own.id === word.id);
    const name = `«${spanishOf(word)}»`;
    sfx.correct(0);
    celebrate(newBadges);
    if (stay) await lookUp();
    else clear();
    done = {
      ...(word.state === "no_meaning"
        ? { es: `${name}, apuntado. Cuando sepas qué significa, dímelo y saldrá en tus sesiones.`, en: "Noted. Once you know what it means, tell me and it will come up in your sessions." }
        : word.adult
          ? { es: `${name} ya es tuya. ${ONLY_THERE.es}`, en: `It's yours now. ${ONLY_THERE.en}` }
          : { es: `${name} ya es tuya. Sale en tus próximas sesiones.`, en: "It's yours now. It comes up in your next sessions." }),
      undo: isNew ? () => api.removeOwn(word.id) : null,
    };
    await load();
  }

  async function removed(own: OwnWord) {
    openId = null;
    done = {
      es: `«${spanishOf(own)}» ya no está en tu lista. Lo que has aprendido se queda.`,
      en: "It's off your list. What you've learned stays.",
      undo: () => (own.word ? api.addOwnWord(own.word.wordId, own.es) : api.addOwnText(own.es, own.en)),
    };
    await load();
  }

  async function undo() {
    const back = done?.undo;
    done = null;
    sfx.click();
    await back?.();
    await Promise.all([load(), lookUp()]);
  }

  function play() {
    sfx.click();
    void goto("/play?kind=quick");
  }

  $effect(() => {
    void load();
    void api.listTopics().then((all) => (topics = all.topics));
    void api.getSettings().then((s) => (definitionLang = s.definitionLang));
  });

  // `/words?add=` opens the page ready to type, and `/words?add=nevera` with
  // that looked up.
  const toAdd = $derived(page.url.searchParams.get("add"));
  $effect(() => {
    if (toAdd === null) return;
    untrack(() => {
      if (toAdd) look(toAdd);
      void tick().then(() => input?.focus());
    });
  });
</script>

<PageTitle is="Mis palabras" />

<div class="flex flex-col gap-6 phone:gap-5">
  <header class="flex items-start gap-4">
    <div class="min-w-0 flex-1">
      <h1 class="text-4xl font-extrabold phone:text-3xl">Mis palabras ⭐<En text="My words" /></h1>
      <!-- on a phone it makes room for the answers -->
      <div class={query.trim() ? "phone:hidden" : ""}>
        <p class="mt-1 text-lg text-white/70">{ABOUT.es}</p>
        <En text={ABOUT.en} />
      </div>
    </div>
    <EnglishButton />
  </header>

  <section class="flex flex-col gap-3" aria-label="Apuntar algo">
    <div class="relative">
      <input
        bind:this={input}
        type="text"
        bind:value={query}
        oninput={onInput}
        onkeydown={(e) => {
          // the answers are there already: this is for the keyboard over them
          if (e.key === "Enter" && onTouch()) e.currentTarget.blur();
        }}
        maxlength="120"
        enterkeyhint="search"
        autocomplete="off"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        class="w-full rounded-3xl border-2 border-grape-400/50 bg-white/5 py-4 pl-6 pr-16 text-xl font-semibold text-ellipsis outline-none transition-colors focus:border-grape-400 phone:py-3.5 phone:pl-5 phone:text-lg"
        placeholder={english.shown ? "What did you hear?" : "¿Qué has oído?"}
        aria-label="Lo que has oído"
      />
      {#if query}
        <button
          class="pressable absolute right-3 top-1/2 flex h-11 w-11 -translate-y-1/2 items-center justify-center rounded-full bg-white/10 text-lg font-black text-white/70 hover:bg-white/20"
          aria-label="Borrar"
          onclick={() => {
            look("");
            input?.focus();
          }}
        >
          ✕
        </button>
      {/if}
    </div>
    {#if query}<Letters box={input} />{/if}

    <div aria-live="polite" class="flex flex-col gap-3">
      {#if done}
        <div class="anim-pop flex flex-wrap items-center gap-3 rounded-3xl border border-lime-500/40 bg-lime-500/10 px-5 py-4">
          <div class="min-w-0 flex-1 basis-56">
            <p class="text-lg font-bold [overflow-wrap:anywhere]">{done.es}</p>
            <En text={done.en} />
          </div>
          {#if done.undo}
            <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={undo}>↺ Deshacer<En text="Undo" plain small /></button>
          {/if}
        </div>
      {/if}
      {#if found}
        <!-- one per text, so that a meaning typed for one isn't there for the next -->
        {#key found.text}
          <Found {found} list={list ?? []} {definitionLang} onAdded={added} />
        {/key}
      {:else if looking}
        <p class="px-2 text-lg text-white/50">Buscando…<En text="Looking…" /></p>
      {/if}
    </div>
  </section>

  {#if topics && query.trim() === ""}
    <a href="/words/topics" class="card card-hover pressable flex items-center gap-4 p-4" onclick={() => sfx.click()}>
      <span class="text-3xl" aria-hidden="true">🎯</span>
      <span class="min-w-0 flex-1">
        <span class="block text-lg font-extrabold">Temas<En text="Topics" /></span>
        <English text={whatIsOn(topics) ?? NO_TOPICS} class="text-base text-white/60" />
      </span>
      <span class="text-2xl text-white/30" aria-hidden="true">→</span>
    </a>
  {/if}

  {#if list && query.trim() === ""}
    {#if list.length === 0}
      <section class="card p-6 text-center phone:p-5" aria-label="Para probar">
        <p class="text-4xl" aria-hidden="true">👂</p>
        <p class="mt-2 text-lg text-white/80">Todavía no hay nada, y no hay prisa. Si quieres probar:</p>
        <En text="Nothing here yet, and there's no rush. If you'd like to try:" />
        <div class="mt-4 flex flex-wrap justify-center gap-2">
          {#each TRY as text (text)}
            <button
              class="pressable rounded-full bg-white/10 px-4 py-2 text-lg font-bold hover:bg-white/20 phone:py-2.5"
              onclick={() => {
                sfx.click();
                look(text);
              }}
            >
              {text}
            </button>
          {/each}
        </div>
      </section>
    {:else}
      <section class="flex flex-col gap-3" aria-labelledby="mine">
        <h2 id="mine" class="text-2xl font-extrabold">Tu lista <span class="text-lg font-semibold text-white/50">({list.length})</span><En text="Your list" /></h2>
        {#if waits > 0}
          <div class="card flex flex-wrap items-center gap-3 p-4">
            <div class="min-w-0 flex-1 basis-52">
              <p class="text-lg">
                {waits === 1 ? "Hay una que sale pronto." : `Hay ${waits} que salen pronto, unas pocas cada vez.`} ¿Ahora?
              </p>
              <En text={waits === 1 ? "One is coming up soon. Now?" : `${waits} are coming up soon, a few at a time. Now?`} />
            </div>
            <button
              class="pressable rounded-2xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-5 py-3 text-lg font-extrabold hover:brightness-110 max-sm:w-full"
              onclick={play}
            >
              ⚡ Jugar 3 minutos<En text="Play for 3 minutes" plain small />
            </button>
          </div>
        {/if}
        <ul class="flex flex-col gap-2">
          {#each list as own (own.id)}
            <OwnRow
              {own}
              {definitionLang}
              open={openId === own.id}
              onToggle={() => (openId = openId === own.id ? null : own.id)}
              onAdded={(result) => added(result, false)}
              onChanged={load}
              onRemoved={() => removed(own)}
            />
          {/each}
        </ul>
      </section>
    {/if}
  {/if}

  <!-- the sentences mined from subtitles, which had a place in the nav -->
  {#if query.trim() === ""}
    <a href="/sentences" class="card card-hover pressable flex items-center gap-4 p-4" onclick={() => sfx.click()}>
      <span class="text-3xl" aria-hidden="true">💬</span>
      <span class="min-w-0 flex-1">
        <span class="block text-lg font-extrabold">Frases de subtítulos<En text="Sentences from subtitles" /></span>
        <span class="block text-base text-white/60">Las que sacas de tus series y tus textos</span>
        <En text="The ones you take from your series and texts" />
      </span>
      <span class="text-2xl text-white/30" aria-hidden="true">→</span>
    </a>
  {/if}
</div>
