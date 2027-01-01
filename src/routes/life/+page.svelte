<script lang="ts">
  import { page } from "$app/state";
  import Missions from "./Missions.svelte";
  import PieceEditor from "./PieceEditor.svelte";
  import PieceList from "./PieceList.svelte";
  import PiecePage from "./PiecePage.svelte";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import type { Bilingual } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";

  // Missions and party pieces, or with `?piece=` one of the pieces, or with
  // `?edit=` a piece being written: "new", or the one to start from. One page
  // for all, so that the nav shows where the player is and Back leads here.
  const piece = $derived(page.url.searchParams.get("piece"));
  const edit = $derived(page.url.searchParams.get("edit"));

  const INTRO: Bilingual = {
    es: "Aquí el español sale de la pantalla. Todo es opcional: haz lo que quieras, cuando quieras.",
    en: "Here Spanish leaves the screen. All of it is optional: do what you like, when you like.",
  };
  ownEnglish();
</script>

{#if piece === null}<PageTitle is="Vida real" />{/if}

{#if edit !== null}
  {#key edit}
    <PieceEditor from={edit === "new" ? null : edit} />
  {/key}
{:else if piece !== null}
  {#key piece}
    <PiecePage id={piece} />
  {/key}
{:else}
  <div class="flex flex-col gap-8">
    <header class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h1 class="text-4xl font-extrabold phone:text-3xl">Vida real 🗣️<En text="Real life" /></h1>
        <p class="mt-2 text-lg text-white/70">{INTRO.es}<En text={INTRO.en} /></p>
      </div>
      <EnglishButton />
    </header>
    <Missions />
    <PieceList />
  </div>
{/if}
