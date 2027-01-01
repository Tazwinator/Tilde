<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import { celebrate } from "$lib/celebrate.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import GiftCard from "$lib/components/GiftCard.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import { confettiCenter } from "$lib/confetti";
  import type { Bilingual, LifeDone, Piece } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { reportError } from "$lib/errors.svelte";
  import { HELPS, pieceMarks, type Help } from "$lib/life";
  import { createReadAloud } from "$lib/readAloud";
  import { sfx } from "$lib/sfx";
  import { startClip } from "$lib/speaker";
  import Rehearsal from "./Rehearsal.svelte";

  let { id }: { id: string } = $props();

  let piece = $state<Piece | null>(null);
  let audio = $state(false);
  ownEnglish();
  let help = $state<Help>(0);
  /** the line being read aloud */
  let heard = $state<number | null>(null);
  let rehearsing = $state(false);
  /** counts the rehearsals, each of which starts from the first line */
  let run = $state(0);
  let performed = $state<LifeDone | null>(null);
  let busy = $state(false);

  let reader: ReturnType<typeof createReadAloud> | null = null;

  const MAKE_IT_YOURS: Bilingual = { es: "Primero hazlo tuyo: cambia los nombres y lo que quieras.", en: "Make it yours first: change the names and whatever you like." };
  const HOW_MUCH: Bilingual = { es: "¿Cuánta ayuda quieres?", en: "How much help do you want?" };
  const IN_PUBLIC: Bilingual = { es: "¿Ya lo has hecho delante de alguien?", en: "Have you performed it in front of somebody yet?" };

  onMount(() => {
    void load();
    return hush;
  });

  async function load() {
    try {
      const [all, profile] = await Promise.all([api.listPieces(), api.profile()]);
      const found = all.find((p) => p.id === id);
      if (!found) throw "No existe ese texto.";
      audio = profile.ttsAvailable;
      // as far as they got last time, and one step more
      help = found.leastHelp === null ? 0 : (Math.min(found.leastHelp + 1, 2) as Help);
      piece = found;
      reader = createReadAloud(
        found.lines.map((l) => l.say.es),
        {
          tts: (t) => api.ttsAudio(t),
          start: startClip,
          pause: () => new Promise((resolve) => setTimeout(resolve, 600)),
          onChange: (line) => (heard = line),
        },
      );
    } catch (e) {
      // a link to a piece that isn't there any more
      reportError(e);
      void goto("/life", { replaceState: true });
    }
  }

  function hush() {
    reader?.stop();
    stopAudio();
  }

  function listen() {
    sfx.click();
    if (heard !== null) return hush();
    stopAudio();
    void reader?.play();
  }

  function rehearse(withHelp: Help) {
    sfx.click();
    hush();
    help = withHelp;
    run += 1;
    rehearsing = true;
    window.scrollTo(0, 0);
  }

  async function back() {
    rehearsing = false;
    window.scrollTo(0, 0);
    // how far they got shows on the page
    piece = (await api.listPieces()).find((p) => p.id === id) ?? piece;
  }

  async function onStage() {
    if (busy) return;
    busy = true;
    try {
      performed = await api.performedPiece(id);
      if (performed.levelUp) sfx.levelUp();
      else sfx.fanfare();
      confettiCenter(200);
      celebrate(performed.newBadges);
      piece = (await api.listPieces()).find((p) => p.id === id) ?? piece;
    } catch (e) {
      reportError(e);
    } finally {
      busy = false;
    }
  }
</script>

<PageTitle is={piece?.title.es ?? "Vida real"} />

{#if piece && rehearsing}
  {#key run}
    <Rehearsal {piece} {audio} bind:help onLeave={() => void back()} onAgain={rehearse} />
  {/key}
{:else if piece}
  <div class="flex flex-col gap-5">
    <a href="/life" class="pressable w-fit rounded-2xl bg-white/10 px-4 py-2 text-base font-bold hover:bg-white/20" onclick={() => sfx.click()}>← Vida real<En text="Real life" plain small /></a>

    <header class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h1 class="[overflow-wrap:anywhere]"><English text={piece.title} class="text-3xl font-extrabold phone:text-2xl" /></h1>
        {#if piece.about}
          <p class="mt-1"><English text={piece.about} class="text-lg text-white/70" /></p>
        {/if}
        {#if pieceMarks(piece).length > 0}
          <p class="mt-2 flex flex-wrap gap-2 text-sm font-semibold">
            {#each pieceMarks(piece) as mark (mark.emoji)}
              <span class="rounded-full bg-lime-500/20 px-2.5 py-0.5 text-lime-500">{mark.emoji} {mark.text.es}<En text={mark.text.en} plain small /></span>
            {/each}
          </p>
        {/if}
      </div>
      <EnglishButton />
    </header>

    {#if piece.yours}
      <div class="card flex flex-wrap items-center gap-3 border-mango-500/40 p-5">
        <p class="min-w-[12rem] flex-1"><English text={MAKE_IT_YOURS} class="text-lg" /></p>
        <a
          href="/life?edit={encodeURIComponent(piece.id)}"
          class="pressable rounded-2xl bg-mango-500 px-5 py-2.5 text-lg font-extrabold text-night-900 hover:brightness-110"
          onclick={() => sfx.click()}>✏️ Cambiar<En text="Change it" plain small /></a
        >
      </div>
    {/if}

    <article class="card p-5 sm:p-6">
      <ol class="flex flex-col gap-3">
        {#each piece.lines as line, i (i)}
          <li class="flex items-start gap-3 rounded-2xl px-2 py-1 transition-colors {heard === i ? 'bg-grape-500/40' : ''}">
            {#if audio}
              <button
                class="pressable shrink-0 rounded-full bg-white/10 px-3 py-1 text-base hover:bg-white/20 touch:min-w-11"
                aria-label={`Escuchar «${line.say.es}»`}
                onclick={() => {
                  hush();
                  playRoundAudio(null, line.say.es);
                }}
              >
                🔊
              </button>
            {/if}
            <p class="min-w-0 flex-1 [overflow-wrap:anywhere]">
              <English text={line.say} class="text-xl font-bold phone:text-lg" />
              {#if line.act}
                <English text={{ es: `👉 ${line.act.es}`, en: line.act.en }} small class="text-base text-mango-500/90" />
              {/if}
            </p>
          </li>
        {/each}
      </ol>
      {#if audio}
        <button class="pressable mt-4 w-full rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20" onclick={listen}>
          {heard === null ? "🔊 Escuchar todo" : "⏹ Parar"}<En text={heard === null ? "Hear all of it" : "Stop"} plain small />
        </button>
      {/if}
    </article>

    <section class="card p-5" aria-labelledby="rehearse">
      <h2 id="rehearse"><English text={HOW_MUCH} class="text-xl font-extrabold" /></h2>
      <div class="mt-3 grid grid-cols-3 gap-2">
        {#each HELPS as option (option.id)}
          <button
            class="pressable rounded-2xl border-2 px-2 py-2.5 text-center text-base font-bold leading-tight transition-colors
              {help === option.id ? 'border-grape-400 bg-grape-500/25' : 'border-white/10 bg-white/5 text-white/70 hover:bg-white/10'}"
            aria-pressed={help === option.id}
            onclick={() => {
              sfx.click();
              help = option.id;
            }}
          >
            <English text={option.name} small />
          </button>
        {/each}
      </div>
      <p class="mt-2"><English text={HELPS[help].about} class="text-base text-white/60" /></p>
      <button
        class="pressable mt-4 w-full rounded-2xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-5 py-3 text-xl font-extrabold hover:brightness-110"
        onclick={() => rehearse(help)}
      >
        Practicar
        <En text="Practise" plain small />
      </button>
    </section>

    <section class="card p-5 text-center">
      {#if performed}
        <p class="anim-pop text-2xl font-extrabold">¡Bravo! 👏👏👏</p>
        <p class="mt-1 text-xl font-black text-grape-400">⚡ {performed.xp} XP</p>
        {#if performed.levelUp}
          <p class="mt-2 text-xl font-black text-mango-500">
            🎉 ¡Nivel {performed.levelUp.level}! {performed.levelUp.name.es}<En text={`Level ${performed.levelUp.level}: ${performed.levelUp.name.en}`} />
          </p>
          {#if performed.levelUp.gift}
            <div class="mt-3"><GiftCard gift={performed.levelUp.gift} compact /></div>
          {/if}
        {/if}
      {:else}
        <p><English text={IN_PUBLIC} class="text-lg text-white/80" /></p>
        <button class="pressable mt-3 rounded-2xl bg-white/10 px-6 py-2.5 text-lg font-extrabold hover:bg-white/20" disabled={busy} onclick={() => void onStage()}>
          🎤 ¡Sí!<En text="Yes!" plain small />
        </button>
      {/if}
    </section>

    {#if !piece.yours}
      <a
        href="/life?edit={encodeURIComponent(piece.id)}"
        class="pressable mx-auto rounded-2xl px-5 py-2.5 text-lg font-bold text-white/60 hover:bg-white/10 hover:text-white"
        onclick={() => sfx.click()}
      >
        ✏️ {piece.own ? "Cambiar el texto" : "Hacer mi versión"}<En text={piece.own ? "Change the text" : "Make my own version"} plain small />
      </a>
    {/if}
  </div>
{/if}
