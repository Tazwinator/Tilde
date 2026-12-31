<script lang="ts">
  import { slide } from "svelte/transition";
  import { ONLY_THERE } from "$lib/adults";
  import { api } from "$lib/api";
  import AdultNoteCard from "$lib/components/AdultNoteCard.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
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
    open,
    onToggle,
    onAdded,
    onChanged,
    onRemoved,
  }: {
    own: OwnWord;
    definitionLang: string;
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

<li class="card overflow-hidden">
  <button class="flex w-full items-center gap-3 p-4 text-left hover:bg-white/5" aria-expanded={open} onclick={toggle}>
    <span class="@container min-w-0 flex-1">
      <span class="fit-word text-xl font-extrabold" style={fitWord(es)}>
        {#if own.word?.article}<span class="text-white/45">{own.word.article}</span>{" "}{/if}{es}
      </span>
      {#if gloss || own.adult}
        <span class="block text-base text-white/60 {open ? '' : 'truncate'}">
          {#if own.adult}<span class="font-bold text-coral-500">+18</span>{/if}{#if own.adult && gloss}{" · "}{/if}{gloss}
        </span>
      {/if}
    </span>
    <span class="shrink-0 rounded-full px-2.5 py-0.5 text-right text-sm font-bold {look.style}">
      {look.label}
      <En text={look.en} plain small />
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
            <span class="text-base text-white/65">En español <En text="In Spanish" /></span>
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
            <span class="text-base text-white/65">Qué significa, en inglés <En text="What it means, in English" /></span>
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
              Guardar<En text="Save" plain small />
            </button>
            <button type="button" class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={remove}>
              Quitar de la lista
              <En text="Take off the list" plain small />
            </button>
          </div>
        </form>
      {:else}
        {#if heard}
          <p class="mb-2 text-base text-white/60">Escribiste «{heard}». <En text={`You typed “${heard}”.`} /></p>
        {/if}
        {#if detail?.word.ipa}<p class="text-base text-white/50">{detail.word.ipa}</p>{/if}
        {#if example}
          <p class="mt-1 text-lg italic text-white/85 [overflow-wrap:anywhere]">"{example.es}"</p>
          {#if example.en}<p class="text-base text-white/55">{example.en}</p>{/if}
        {/if}
        {#if detail?.adultNote}
          <AdultNoteCard note={detail.adultNote} away class="mt-3" />
        {:else if own.adult && !own.word}
          <p class="mt-1 text-base"><English text={ONLY_THERE} class="text-white/50" /></p>
        {/if}
        <div class="mt-3 flex flex-wrap gap-2">
          <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={() => void api.speak(es)}>
            🔊 Escuchar
            <En text="Listen" plain small />
          </button>
          {#if !own.word}
            <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={edit}>
              ✏️ Cambiar
              <En text="Change" plain small />
            </button>
          {/if}
          {#if own.state === "learning" || own.state === "known"}
            <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20 disabled:opacity-40" disabled={busy} onclick={again}>
              ↻ Verla otra vez
              <En text="See it again" plain small />
            </button>
          {/if}
          <button class="pressable rounded-2xl bg-white/5 px-4 py-2.5 text-base font-bold text-white/70 hover:bg-white/15 disabled:opacity-40" disabled={busy} onclick={remove}>
            Quitar de la lista
            <En text="Take off the list" plain small />
          </button>
        </div>
      {/if}
    </div>
  {/if}
</li>
