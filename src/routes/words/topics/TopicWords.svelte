<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import type { Bilingual, TopicDetail, WordHit } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { fitWord, glossText } from "$lib/defs";
  import { sfx } from "$lib/sfx";
  import { ICONS, switched, toCome } from "$lib/topics";

  // The words of one topic: to see what there is, and to take out or put in
  // whatever the player likes.
  let { id }: { id: string } = $props();

  /** how many words to show before "Ver todas" */
  const FIRST = 30;

  let detail = $state<TopicDetail | null>(null);
  let gone = $state(false);
  const english = ownEnglish();
  let definitionLang = $state("en");
  let all = $state(false);
  let busy = $state(false);
  /** the word taken out last */
  let out = $state<WordHit | null>(null);

  let query = $state("");
  let found = $state<WordHit[] | null>(null);

  let editing = $state(false);
  let deleting = $state(false);
  let name = $state("");
  let icon = $state("");

  const words = $derived(detail ? toCome(detail) : { next: [], met: [] });
  const next = $derived(all ? words.next : words.next.slice(0, FIRST));

  $effect(() => {
    void api
      .getTopic(id)
      .then((d) => (detail = d))
      .catch(() => (gone = true));
    void api.getSettings().then((s) => (definitionLang = s.definitionLang));
  });

  async function run(call: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await call();
    } finally {
      busy = false;
    }
  }

  const setWord = (word: WordHit, belongs: boolean) =>
    run(async () => {
      detail = await api.setTopicWord(id, word.wordId, belongs);
      if (belongs) sfx.pop();
      else sfx.click();
      out = belongs ? null : word;
    });

  const toggle = () =>
    run(async () => {
      const { topics, share } = await api.listTopics();
      const saved = await api.chooseTopics(switched(topics, id), share);
      const topic = saved.topics.find((t) => t.key === id);
      if (detail && topic) detail.topic = topic;
      if (topic?.on) sfx.pop();
      else sfx.click();
    });

  // Answers can come back out of order; only the latest one counts.
  let asked = 0;
  let debounce: ReturnType<typeof setTimeout> | undefined;

  function onInput() {
    clearTimeout(debounce);
    if (query.trim() === "") {
      asked += 1;
      found = null;
    } else {
      debounce = setTimeout(async () => {
        const mine = ++asked;
        const { words, parts } = await api.lookUpOwn(query);
        if (mine === asked) found = words.length > 0 ? words : parts;
      }, 250);
    }
  }

  function edit() {
    if (!detail) return;
    sfx.click();
    name = detail.topic.title.es;
    icon = detail.topic.icon;
    editing = true;
  }

  const rename = () =>
    run(async () => {
      detail = await api.renameTopic(id, name, icon);
      sfx.pop();
      editing = false;
    });

  const remove = () =>
    run(async () => {
      await api.deleteTopic(id);
      sfx.click();
      deleting = false;
      await goto("/words/topics", { replaceState: true });
    });

  const has = (word: WordHit) => detail?.words.some((w) => w.wordId === word.wordId) ?? false;
</script>

<PageTitle is={detail?.topic.title.es ?? "Temas"} />

{#snippet row(word: WordHit, belongs: boolean)}
  <li class="card flex items-center gap-2 py-2 pl-4 pr-2">
    <button class="@container min-w-0 flex-1 py-1 text-left" aria-label={`Escuchar «${word.lemma}»`} onclick={() => void api.speak(word.lemma)}>
      <span class="fit-word text-lg font-extrabold" style={fitWord(word.lemma)}>
        {#if word.article}<span class="text-white/45">{word.article}</span>{" "}{/if}{word.lemma}
      </span>
      <span class="block truncate text-base text-white/60">{#if word.adult}<span class="font-bold text-coral-500">+18</span>{" · "}{/if}{glossText(word, definitionLang)}</span>
    </button>
    {#if belongs}
      <button
        class="pressable flex h-11 w-11 shrink-0 items-center justify-center rounded-full text-base font-black text-white/45 hover:bg-white/15 hover:text-white disabled:opacity-40"
        aria-label={`Quitar «${word.lemma}» de este tema`}
        title="Quitar de este tema"
        disabled={busy}
        onclick={() => setWord(word, false)}
      >
        ✕
      </button>
    {:else}
      <button
        class="pressable flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-lime-500 text-2xl font-black text-night-900 hover:brightness-110 disabled:opacity-40"
        aria-label={`Añadir «${word.lemma}» a este tema`}
        title="Añadir a este tema"
        disabled={busy}
        onclick={() => setWord(word, true)}
      >
        +
      </button>
    {/if}
  </li>
{/snippet}

{#snippet section(title: Bilingual, count: number, list: WordHit[], belongs: boolean)}
  <section class="flex flex-col gap-3" aria-label={title.es}>
    <h2 class="text-xl font-extrabold">
      {title.es} <span class="text-base font-semibold text-white/50">({count})</span>
      <En text={title.en} />
    </h2>
    <ul class="grid gap-2 side:grid-cols-2">
      {#each list as word (word.wordId)}{@render row(word, belongs)}{/each}
    </ul>
  </section>
{/snippet}

<div class="flex flex-col gap-6 phone:gap-5">
  <a href="/words/topics" class="pressable self-start rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20">← Temas<En text="Topics" plain small /></a>

  {#if gone}
    <p class="text-lg text-white/70">Ese tema ya no existe.<En text="That topic is gone." shown /></p>
  {:else if detail}
    <header class="flex flex-col gap-3">
      <div class="flex items-start gap-4">
        <h1 class="min-w-0 flex-1 text-3xl font-extrabold [overflow-wrap:anywhere] phone:text-2xl">
          {detail.topic.icon}
          {detail.topic.title.es}
          {#if !detail.topic.own}<En text={detail.topic.title.en} />{/if}
        </h1>
        <EnglishButton />
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          class="pressable flex items-center gap-3 rounded-2xl px-4 py-2.5 text-lg font-bold {detail.topic.on ? 'bg-lime-500/20 text-lime-500' : 'bg-white/10 hover:bg-white/20'}"
          role="switch"
          aria-checked={detail.topic.on}
          aria-label={detail.topic.title.es}
          disabled={busy}
          onclick={toggle}
        >
          <span class="flex h-6 w-10 items-center rounded-full p-0.5 transition-colors {detail.topic.on ? 'bg-lime-500' : 'bg-white/15'}" aria-hidden="true">
            <span class="h-5 w-5 rounded-full bg-white shadow transition-transform {detail.topic.on ? 'translate-x-4' : ''}"></span>
          </span>
          {detail.topic.on ? "Encendido" : "Apagado"}
          <En text={detail.topic.on ? "On" : "Off"} plain />
        </button>
        {#if detail.topic.own}
          <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={edit}>✏️ Cambiar<En text="Change" plain small /></button>
          <button class="pressable rounded-2xl bg-white/5 px-4 py-2.5 text-base font-bold text-white/70 hover:bg-white/15" onclick={() => (deleting = true)}>Borrar<En text="Delete" plain small /></button>
        {/if}
      </div>
    </header>

    {#if editing}
      <form
        class="card flex flex-col gap-3 p-5"
        onsubmit={(e) => {
          e.preventDefault();
          void rename();
        }}
      >
        <input
          type="text"
          bind:value={name}
          maxlength="30"
          autocomplete="off"
          enterkeyhint="done"
          aria-label="Nombre del tema"
          class="w-full rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-3 text-lg font-semibold outline-none focus:border-grape-400"
        />
        <div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label="Dibujo del tema">
          {#each ICONS as option (option)}
            <button
              type="button"
              role="radio"
              aria-checked={icon === option}
              class="pressable h-11 w-11 rounded-2xl text-2xl {icon === option ? 'bg-grape-500/50 ring-2 ring-grape-400' : 'bg-white/5 hover:bg-white/15'}"
              onclick={() => (icon = option)}
            >
              {option}
            </button>
          {/each}
        </div>
        <div class="flex gap-2">
          <button class="pressable flex-1 rounded-2xl bg-lime-500 px-5 py-3 text-lg font-extrabold text-night-900 hover:brightness-110 disabled:opacity-40" disabled={busy || name.trim() === ""}>
            Guardar<En text="Save" plain small />
          </button>
          <button type="button" class="pressable rounded-2xl bg-white/10 px-5 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (editing = false)}>
            Cancelar<En text="Cancel" plain small />
          </button>
        </div>
      </form>
    {/if}

    <section class="flex flex-col gap-3" aria-label="Añadir una palabra">
      <label class="flex flex-col gap-1.5">
        <span class="px-1 text-base text-white/65">
          Añade las palabras que quieras, en español o en inglés.
          <En text="Add any words you like, in Spanish or in English." />
        </span>
        <input
          type="text"
          bind:value={query}
          oninput={onInput}
          maxlength="120"
          enterkeyhint="search"
          autocomplete="off"
          autocapitalize="off"
          autocorrect="off"
          spellcheck="false"
          placeholder={english.shown ? "Look for a word" : "Buscar una palabra"}
          class="w-full rounded-3xl border-2 border-grape-400/50 bg-white/5 px-5 py-3.5 text-lg font-semibold outline-none transition-colors focus:border-grape-400"
        />
      </label>
      {#if found && query.trim()}
        {#if found.length === 0}
          <p class="px-1 text-lg text-white/60">
            No la encuentro. Si la has oído por ahí, apúntala en <a class="font-bold underline underline-offset-4" href="/words?add={encodeURIComponent(query.trim())}">Mis palabras</a>.
            <En text="I can't find it. If you've heard it out there, note it down in your own words." />
          </p>
        {:else}
          <ul class="grid gap-2 side:grid-cols-2">
            {#each found as word (word.wordId)}{@render row(word, has(word))}{/each}
          </ul>
        {/if}
      {/if}
    </section>

    {#if out}
      <div class="anim-pop flex flex-wrap items-center gap-3 rounded-3xl border border-white/15 bg-white/5 px-5 py-3" aria-live="polite">
        <p class="min-w-0 flex-1 basis-48 text-lg [overflow-wrap:anywhere]">
          «{out.lemma}» ya no está en este tema.
          <En text="It's no longer in this topic." />
        </p>
        <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={() => out && setWord(out, true)}>↺ Deshacer<En text="Undo" plain small /></button>
      </div>
    {/if}

    {#if words.next.length > 0}
      {@render section({ es: "Por venir", en: "Still to come" }, words.next.length, next, true)}
      {#if next.length < words.next.length}
        <button
          class="pressable rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20"
          onclick={() => {
            sfx.click();
            all = true;
          }}
        >
          Ver todas
          <En text="Show them all" />
        </button>
      {/if}
    {/if}
    {#if words.met.length > 0}
      {@render section({ es: "Ya las has visto", en: "You've met these" }, words.met.length, words.met, true)}
    {/if}
    {#if detail.leftOut.length > 0}
      {@render section({ es: "Las que has quitado", en: "The ones you took out" }, detail.leftOut.length, detail.leftOut, false)}
    {/if}
  {/if}
</div>

<Modal open={deleting} title={{ es: "¿Borrar este tema?", en: "Delete this topic?" }} onclose={() => (deleting = false)}>
  <p class="text-lg text-white/70">Solo se borra la lista. Las palabras que has aprendido se quedan contigo.<En text="Only the list is deleted. The words you have learned stay with you." /></p>
  <div class="mt-6 flex gap-3">
    <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (deleting = false)}>
      Cancelar<En text="Cancel" plain small />
    </button>
    <button class="pressable flex-1 rounded-2xl bg-coral-500 py-3 text-lg font-extrabold text-white hover:brightness-110" onclick={remove}>
      Borrar<En text="Delete" plain small />
    </button>
  </div>
</Modal>
