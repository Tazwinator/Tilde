<script lang="ts">
  import { slide } from "svelte/transition";
  import { api } from "$lib/api";
  import type { OwnAdded, OwnWord, WordDetail } from "$lib/contract";
  import { fitWord, glossText } from "$lib/defs";
  import { motion } from "$lib/motion";
  import { heardAs, spanishOf, STATES } from "$lib/own";
  import { sfx } from "$lib/sfx";

  // One thing on the player's list. A tap opens it: how it sounds, a sentence
  // with it, and what can be done with it.
  let {
    own,
    definitionLang,
    english,
    open,
    onToggle,
    onAdded,
    onChanged,
    onRemoved,
  }: {
    own: OwnWord;
    definitionLang: string;
    english: boolean;
    open: boolean;
    onToggle: () => void;
    onAdded: (added: OwnAdded) => Promise<void>;
    onChanged: () => Promise<void>;
    onRemoved: () => Promise<void>;
  } = $props();

  const es = $derived(spanishOf(own));
  const heard = $derived(heardAs(own));
  const look = $derived(STATES[own.state]);
  const gloss = $derived(own.word ? glossText(own.word, definitionLang) : own.en);

  let detail = $state<WordDetail | null>(null);
  let editing = $state(false);
  let newEs = $state("");
  let newEn = $state("");
  let busy = $state(false);

  const example = $derived(detail?.sentences[0]);

  $effect(() => {
    if (!open) editing = false;
    else if (own.word && !detail) void api.wordDetail(own.word.wordId).then((d) => (detail = d));
  });

  function toggle() {
    sfx.click();
    // what is missing is all there is to do with it
    if (!open && own.state === "no_meaning") edit();
    onToggle();
  }

  function edit() {
    newEs = own.es;
    newEn = own.en ?? "";
    editing = true;
  }

  async function run(call: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await call();
    } finally {
      busy = false;
    }
  }

  const save = () =>
    run(async () => {
      await api.editOwnText(own.id, newEs, newEn.trim() || null);
      sfx.pop();
      editing = false;
      await onChanged();
    });

  const again = () => run(async () => onAdded(await (own.word ? api.addOwnWord(own.word.wordId, own.es) : api.addOwnText(own.es, own.en))));

  const remove = () =>
    run(async () => {
      await api.removeOwn(own.id);
      sfx.click();
      await onRemoved();
    });
</script>

{#snippet inEnglish(text: string)}
  {#if english}<span class="block text-sm font-normal text-tubo-500/90" lang="en">{text}</span>{/if}
{/snippet}

<li class="card overflow-hidden">
  <button class="flex w-full items-center gap-3 p-4 text-left hover:bg-white/5" aria-expanded={open} onclick={toggle}>
    <span class="@container min-w-0 flex-1">
      <span class="fit-word text-xl font-extrabold" style={fitWord(es)}>
        {#if own.word?.article}<span class="text-white/45">{own.word.article}</span>{" "}{/if}{es}
      </span>
      {#if gloss}<span class="block text-base text-white/60 {open ? '' : 'truncate'}">{gloss}</span>{/if}
    </span>
    <span class="shrink-0 rounded-full px-2.5 py-0.5 text-right text-sm font-bold {look.style}">
      {look.label}
      {#if english}<span class="block text-xs font-normal" lang="en">{look.en}</span>{/if}
    </span>
  </button>

  {#if open}
    <div class="border-t border-white/10 p-4" transition:slide={{ duration: motion(180) }}>
      {#if editing}
        <form
          class="flex flex-col gap-3"
          onsubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <label class="flex flex-col gap-1">
            <span class="text-base text-white/65">En español {@render inEnglish("In Spanish")}</span>
            <input
              type="text"
              bind:value={newEs}
              maxlength="120"
              autocomplete="off"
              autocapitalize="off"
              enterkeyhint="done"
              class="w-full rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-3 text-lg font-semibold outline-none focus:border-grape-400"
            />
          </label>
          <label class="flex flex-col gap-1">
            <span class="text-base text-white/65">Qué significa, en inglés {@render inEnglish("What it means, in English")}</span>
            <input
              type="text"
              bind:value={newEn}
              maxlength="120"
              lang="en"
              autocomplete="off"
              autocapitalize="off"
              enterkeyhint="done"
              class="w-full rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-3 text-lg font-semibold outline-none focus:border-grape-400"
            />
          </label>
          <div class="flex flex-wrap gap-2">
            <button class="pressable flex-1 rounded-2xl bg-lime-500 px-4 py-2.5 text-lg font-extrabold text-night-900 hover:brightness-110 disabled:opacity-40" disabled={busy || newEs.trim() === ""}>
              Guardar
            </button>
            <button type="button" class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={remove}>
              Quitar de la lista
              {@render inEnglish("Take off the list")}
            </button>
          </div>
        </form>
      {:else}
        {#if heard}
          <p class="mb-2 text-base text-white/60">Escribiste «{heard}». {@render inEnglish(`You typed “${heard}”.`)}</p>
        {/if}
        {#if detail?.word.ipa}<p class="text-base text-white/50">{detail.word.ipa}</p>{/if}
        {#if example}
          <p class="mt-1 text-lg italic text-white/85 [overflow-wrap:anywhere]">"{example.es}"</p>
          {#if example.en}<p class="text-base text-white/55">{example.en}</p>{/if}
        {/if}
        <div class="mt-3 flex flex-wrap gap-2">
          <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={() => void api.speak(es)}>
            🔊 Escuchar
            {@render inEnglish("Listen")}
          </button>
          {#if !own.word}
            <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={edit}>
              ✏️ Cambiar
              {@render inEnglish("Change")}
            </button>
          {/if}
          {#if own.state === "learning" || own.state === "known"}
            <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20 disabled:opacity-40" disabled={busy} onclick={again}>
              ↻ Verla otra vez
              {@render inEnglish("See it again")}
            </button>
          {/if}
          <button class="pressable rounded-2xl bg-white/5 px-4 py-2.5 text-base font-bold text-white/70 hover:bg-white/15 disabled:opacity-40" disabled={busy} onclick={remove}>
            Quitar de la lista
            {@render inEnglish("Take off the list")}
          </button>
        </div>
      {/if}
    </div>
  {/if}
</li>
