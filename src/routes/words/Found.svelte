<script lang="ts">
  import { api } from "$lib/api";
  import type { OwnAdded, OwnLookup, OwnWord, Phrase, WordHit } from "$lib/contract";
  import { fitWord, glossText, posLabel } from "$lib/defs";
  import { ownForm, textOnList } from "$lib/own";
  import { sfx } from "$lib/sfx";

  // What Tilde makes of what was typed: the words and phrases it may be, each
  // with its "+", and a form to keep it just as it is.
  let {
    found,
    list,
    definitionLang,
    english,
    onAdded,
  }: {
    found: OwnLookup;
    list: OwnWord[];
    definitionLang: string;
    english: boolean;
    /** `stay`: there may be more to add of what was typed */
    onAdded: (added: OwnAdded, stay: boolean) => Promise<void>;
  } = $props();

  // svelte-ignore state_referenced_locally -- the page makes a new one for each text
  let meaning = $state(found.meaning ?? "");
  let unfolded = $state(false);
  let busy = $state(false);

  const form = $derived(ownForm(found));
  const nothing = $derived(found.words.length + found.phrases.length + found.parts.length === 0);
  const there = $derived(textOnList(list, found.text));

  async function add(call: () => Promise<OwnAdded>, stay = false) {
    if (busy) return;
    busy = true;
    try {
      await onAdded(await call(), stay);
    } finally {
      busy = false;
    }
  }
</script>

{#snippet inEnglish(text: string)}
  {#if english}<span class="block text-base font-normal text-tubo-500/90" lang="en">{text}</span>{/if}
{/snippet}

{#snippet row(es: string, article: string | null, gloss: string, kind: string, mine: boolean, onAdd: () => void)}
  <li class="card flex items-center gap-3 p-4 phone:p-3">
    <button
      class="pressable flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-white/10 text-lg hover:bg-white/20"
      aria-label={`Escuchar «${es}»`}
      onclick={() => void api.speak(es)}
    >
      🔊
    </button>
    <div class="@container min-w-0 flex-1">
      <p class="text-xl font-extrabold">
        <span class="fit-word" style={fitWord(es)}>{#if article}<span class="text-white/45">{article}</span>{" "}{/if}{es}</span>
      </p>
      <p class="text-base text-white/65">{gloss} <span class="text-sm text-white/40">· {kind}</span></p>
    </div>
    {#if mine}
      <span class="shrink-0 rounded-full bg-lime-500/20 px-3 py-1 text-sm font-bold text-lime-500">⭐ tuya</span>
    {:else}
      <button
        class="pressable flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-lime-500 text-2xl font-black text-night-900 hover:brightness-110 disabled:opacity-40"
        aria-label={`Añadir «${es}» a mis palabras`}
        title="Añadir a mis palabras"
        disabled={busy}
        onclick={onAdd}
      >
        +
      </button>
    {/if}
  </li>
{/snippet}

{#snippet word(w: WordHit, stay: boolean)}
  {@render row(
    w.lemma,
    w.article,
    glossText(w, definitionLang),
    w.known ? "ya la conoces" : w.inDeck ? "la estás aprendiendo" : w.pos ? posLabel(w.pos) : "palabra",
    w.own,
    () => void add(() => api.addOwnWord(w.wordId, stay ? null : found.text), stay),
  )}
{/snippet}

{#snippet phrase(p: Phrase)}
  {@render row(p.es, null, p.glossEn, "frase hecha", textOnList(list, p.es) !== null, () => void add(() => api.addOwnText(p.es, p.glossEn)))}
{/snippet}

{#if found.phrases.length + found.words.length > 0}
  {#if !found.exact && found.phrases.length === 0}
    <h2 class="px-1 text-lg font-bold text-white/70">
      ¿Es una de estas?
      {@render inEnglish("Is it one of these?")}
    </h2>
  {/if}
  <ul class="flex flex-col gap-2">
    {#each found.phrases as p (p.id)}{@render phrase(p)}{/each}
    {#each found.words as w (w.wordId)}{@render word(w, false)}{/each}
  </ul>
{/if}

{#if form && there}
  <p class="px-1 text-lg text-white/60">«{there.es}» ya está en tu lista. {@render inEnglish("It's on your list already.")}</p>
{:else if form === "folded" && !unfolded}
  <button
    class="pressable self-start rounded-2xl px-1 py-2 text-left text-base font-bold text-white/60 underline decoration-white/25 underline-offset-4 hover:text-white"
    onclick={() => {
      sfx.click();
      unfolded = true;
    }}
  >
    ¿Para ti significa otra cosa? Guárdala a tu manera
    {@render inEnglish("Does it mean something else to you? Keep it your way")}
  </button>
{:else if form}
  <form
    class="card flex flex-col gap-3 p-4"
    onsubmit={(e) => {
      e.preventDefault();
      void add(() => api.addOwnText(found.text, meaning.trim() || null));
    }}
  >
    <h2 class="text-lg font-bold [overflow-wrap:anywhere]">
      {#if nothing}
        No está en el diccionario, pero puede ser tuya igual: «{found.text}»
        {@render inEnglish("It isn't in the dictionary, but it can be yours all the same")}
      {:else}
        O guárdalo tal cual: «{found.text}»
        {@render inEnglish("Or keep it just as it is")}
      {/if}
    </h2>
    <label class="flex flex-col gap-1.5">
      <span class="text-base text-white/65">
        ¿Qué significa? En inglés. Si no lo sabes todavía, déjalo vacío.
        {@render inEnglish("What does it mean? In English. If you don't know yet, leave it empty.")}
      </span>
      <input
        type="text"
        bind:value={meaning}
        maxlength="120"
        lang="en"
        autocomplete="off"
        autocapitalize="off"
        enterkeyhint="done"
        class="w-full rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-3 text-lg font-semibold outline-none transition-colors focus:border-grape-400"
      />
    </label>
    <button class="pressable rounded-2xl bg-lime-500 px-5 py-3 text-lg font-extrabold text-night-900 hover:brightness-110 disabled:opacity-40" disabled={busy}>
      + Guardar
    </button>
  </form>
{/if}

{#if found.parts.length > 0}
  <h2 class="px-1 text-lg font-bold text-white/70">
    Sus palabras, una a una
    {@render inEnglish("Its words, one by one")}
  </h2>
  <ul class="flex flex-col gap-2">
    {#each found.parts as w (w.wordId)}{@render word(w, true)}{/each}
  </ul>
{/if}
