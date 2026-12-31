<script lang="ts">
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Bilingual, Said } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { dayOf, howEmoji } from "$lib/life";
  import { toAdd } from "$lib/own";
  import { sfx } from "$lib/sfx";

  // What the player has said to somebody, with what they wrote down about it.
  let { said, onChange }: { said: Said[]; onChange: () => Promise<void> } = $props();

  const FEW = 4;
  const ABOUT: Bilingual = { es: "Tu diario: frases que has usado en la vida real.", en: "Your diary: things you have said in real life." };

  ownEnglish();
  let showAll = $state(false);
  let editing = $state<number | null>(null);
  let note = $state("");
  const shown = $derived(showAll ? said : said.slice(0, FEW));
  const today = new Date();

  function edit(entry: Said) {
    editing = entry.id;
    note = entry.note ?? "";
  }

  async function save(entry: Said) {
    await api.noteSaid(entry.id, note);
    editing = null;
    await onChange();
  }

  async function remove(entry: Said) {
    await api.removeSaid(entry.id);
    editing = null;
    await onChange();
  }
</script>

<section aria-labelledby="diary" class="card p-5">
  <div class="flex items-start gap-3">
    <div class="min-w-0 flex-1">
      <h3 id="diary" class="text-xl font-extrabold">Lo que has dicho <span class="text-lime-500">({said.length})</span><En text="What you have said" /></h3>
      <p><English text={ABOUT} class="text-base text-white/60" /></p>
    </div>
    <EnglishButton />
  </div>
  <ul class="mt-3 flex flex-col gap-2">
    {#each shown as entry (entry.id)}
      <li class="rounded-2xl bg-white/5 px-4 py-3">
        <div class="flex items-start gap-3">
          <span class="text-xl" aria-hidden="true">{howEmoji(entry.how)}</span>
          <div class="min-w-0 flex-1">
            <p><English text={entry.say} class="text-lg font-bold" /></p>
            <p class="text-sm text-white/50">{dayOf(entry.at, today).es}<En text={dayOf(entry.at, today).en} small /></p>
          </div>
          {#if editing !== entry.id}
            <button class="pressable rounded-xl px-3 py-1.5 font-bold text-grape-400 hover:bg-white/10 phone:py-2.5" onclick={() => edit(entry)}>
              {entry.note ? "Cambiar" : "Apuntar"}<En text={entry.note ? "Change" : "Write a note"} plain small />
            </button>
          {/if}
        </div>
        {#if editing === entry.id}
          <textarea
            bind:value={note}
            rows="2"
            maxlength="500"
            aria-label="Tu nota"
            class="mt-2 w-full rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-2.5 text-lg outline-none focus:border-grape-400"
          ></textarea>
          <div class="mt-2 flex flex-wrap gap-2">
            <button class="pressable rounded-xl bg-grape-500 px-4 py-2 font-bold hover:brightness-110" onclick={() => void save(entry)}>Guardar<En text="Save" plain small /></button>
            <button class="pressable rounded-xl bg-white/10 px-4 py-2 font-bold hover:bg-white/20" onclick={() => (editing = null)}>Cancelar<En text="Cancel" plain small /></button>
            <button class="pressable ml-auto rounded-xl px-4 py-2 font-bold text-white/60 hover:bg-white/10" onclick={() => void remove(entry)}>
              Quitar del diario<En text="Take out of the diary" plain small />
            </button>
          </div>
        {:else if entry.note}
          <p class="mt-1 whitespace-pre-line text-base text-white/80 [overflow-wrap:anywhere]">{entry.note}</p>
          <a href={toAdd(entry.note)} class="pressable mt-1 inline-block rounded-xl py-1.5 text-base font-bold text-white/50 hover:text-white phone:py-2.5" onclick={() => sfx.click()}>
            ⭐ Llevar a mis palabras
            <En text="Take it to my words" small />
          </a>
        {/if}
      </li>
    {/each}
  </ul>
  {#if said.length > FEW}
    <button class="mt-2 text-base font-bold text-white/50 hover:text-white/80 phone:py-2.5" onclick={() => (showAll = !showAll)}>
      {showAll ? "Ver menos" : `Ver todo (${said.length})`}<En text={showAll ? "Show less" : "Show all"} plain small />
    </button>
  {/if}
</section>
