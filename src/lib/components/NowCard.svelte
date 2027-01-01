<script lang="ts">
  import { onDestroy } from "svelte";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Profile, Progress } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { plural } from "$lib/format";
  import { mineFirst, nearest, slides, soFar, tiles, waitingForAnotherDay } from "$lib/progress";
  import { sfx } from "$lib/sfx";

  // What Home starts with: what the player can do with their Spanish today,
  // and what of it has stuck. The level comes last, and small.
  let { profile, progress }: { profile: Profile; progress: Progress } = $props();

  const all = $derived(slides(progress, Date.now() / 1000));
  let at = $state(0);
  const now = $derived(all[at % all.length]);
  /** Home's, for the card and what is right below it */
  const english = englishHere();

  const numbers = $derived(tiles(progress));
  const waiting = $derived(waitingForAnotherDay(progress));
  const mine = $derived(mineFirst(progress.situations));
  // the ones the card names; the rest are a number, and all of them a page
  const named = $derived(mine.slice(0, 2));
  // before the first answer the card already says what comes first
  const next = $derived(progress.right > 0 || mine.length > 0 ? nearest(progress.situations, 1)[0] : undefined);

  onDestroy(stopAudio);

  function another() {
    sfx.click();
    stopAudio();
    at += 1;
    // the new sentence is there to be read first
    english.shown = false;
  }
</script>

<header class="card anim-rise flex flex-col gap-5 p-6 phone:gap-4 phone:p-5">
  <div class="flex items-start gap-4">
    <h1 class="min-w-0 flex-1 text-balance text-3xl font-extrabold tracking-tight max-sm:text-2xl max-sm:leading-snug" aria-live="polite">
      {#if now.lead}
        <span class="block text-lg font-bold tracking-normal text-white/70 max-sm:text-base">{now.lead.es}</span>
      {/if}
      <span class={now.lead ? "text-lime-500" : ""}>{now.title.es}</span>
      {#if now.isNew}
        <span class="anim-pop ml-1 inline-block rounded-full bg-lime-500 px-2.5 py-0.5 align-middle text-sm font-extrabold tracking-normal text-night-900">¡Nuevo!</span>
      {/if}
      <En text={(now.isNew ? "New! " : "") + (now.lead ? `${now.lead.en.replace("…", "")} ${now.title.en}` : now.title.en)} />
    </h1>
    <EnglishButton />
  </div>

  {#if now.sentence}
    {@const sentence = now.sentence}
    <div class="rounded-3xl bg-white/5 p-4">
      <div class="flex items-center gap-4 phone:gap-3">
        <button
          class="pressable flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-white/10 text-xl hover:bg-white/20"
          aria-label="Escuchar «{sentence.es}»"
          onclick={() => playRoundAudio(null, sentence.es)}
        >
          🔊
        </button>
        <p class="min-w-0 flex-1 text-2xl font-bold leading-snug [overflow-wrap:anywhere] max-sm:text-xl">
          «{sentence.es}»
          <En text={sentence.en} />
        </p>
        {#if all.length > 1}
          <button
            class="pressable shrink-0 rounded-full bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20 max-sm:px-3"
            aria-label="Otra frase"
            title="Otra"
            onclick={another}
          >
            ↻<span class="ml-1.5 max-sm:hidden">Otra</span><En text="Another" plain small />
          </button>
        {/if}
      </div>
      {#if now.note}
        <p class="mt-2 text-base text-white/60">
          {now.note.es}
          <En text={now.note.en} small />
        </p>
      {/if}
    </div>
  {:else if now.words.length > 0}
    <ul class="flex flex-wrap gap-2">
      {#each now.words as word (word)}
        <li class="rounded-full bg-lime-500/20 px-4 py-1.5 text-lg font-bold text-lime-500">{word}</li>
      {/each}
    </ul>
  {/if}

  {#if numbers.length > 0}
    <a
      href="/progress#words"
      class="pressable grid gap-3 rounded-3xl phone:gap-2 {numbers.length === 3 ? 'grid-cols-3' : numbers.length === 2 ? 'grid-cols-2' : 'grid-cols-1'}"
      onclick={() => sfx.click()}
    >
      {#each numbers as { count, text } (text.es)}
        <span class="block rounded-2xl bg-white/5 px-4 py-3 hover:bg-white/10 phone:px-3 phone:py-2.5">
          <span class="block text-3xl font-black text-lime-500 max-sm:text-2xl">{count}</span>
          <span class="block text-base leading-snug text-white/70 max-sm:text-sm">{text.es}</span>
          <En text={text.en} small />
        </span>
      {/each}
    </a>
  {:else if waiting}
    <p class="text-lg text-white/70 max-sm:text-base">
      {waiting.es}
      <En text={waiting.en} />
    </p>
  {/if}

  {#if named.length > 0 || next}
    <ul class="flex flex-wrap items-center gap-2 text-base font-bold max-sm:text-sm">
      {#each named as situation (situation.id)}
        <li class="rounded-2xl bg-lime-500/15 px-3 py-1 text-lime-500">
          ✓ {situation.title.es}
          <En text={situation.title.en} small />
        </li>
      {/each}
      {#if next}
        <li class="rounded-2xl bg-white/5 px-3 py-1 text-white/60">
          ○ {next.title.es} · {soFar(next).es}
          <En text={`${next.title.en} · ${soFar(next).en}`} small />
        </li>
      {/if}
      <li>
        <a href="/progress" class="pressable inline-block px-2 py-1 text-grape-400 hover:underline touch:-my-2 touch:py-3" onclick={() => sfx.click()}>
          {mine.length > named.length ? `y ${mine.length - named.length} más →` : "Verlo todo →"}
          <En text={mine.length > named.length ? `and ${mine.length - named.length} more` : "See it all"} small />
        </a>
      </li>
    </ul>
  {/if}

  <div class="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-white/10 pt-4 text-sm font-semibold text-white/60 phone:pt-3">
    <span class="font-extrabold text-grape-400">
      Nivel {profile.level} · {profile.levelName.es}<En text={`Level ${profile.level} · ${profile.levelName.en}`} small />
    </span>
    <div
      class="h-2 min-w-24 flex-1 overflow-hidden rounded-full bg-white/10"
      role="progressbar"
      aria-valuenow={Math.round(profile.levelProgress * 100)}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-label="Progreso de nivel"
    >
      <div
        class="h-full rounded-full bg-gradient-to-r from-grape-400 via-fuchsia-400 to-tubo-500 transition-all duration-700"
        style="width: {Math.round(profile.levelProgress * 100)}%"
      ></div>
    </div>
    <span class="whitespace-nowrap">{profile.xp} XP</span>
    <span class="whitespace-nowrap" title="Minutos totales">⏱ {profile.minutesTotal} min</span>
    {#if progress.gifts > 0}
      <a href="/progress#gifts" class="pressable inline-block whitespace-nowrap font-bold text-mango-500 hover:underline touch:-my-2.5 touch:py-3" onclick={() => sfx.click()}>
        🎁 {plural(progress.gifts, "regalo", "regalos")} →<En text={plural(progress.gifts, "gift", "gifts")} small />
      </a>
    {:else if progress.nextGift !== null}
      <span class="whitespace-nowrap">🎁 En el nivel {progress.nextGift} hay un regalo<En text={`There is a gift at level ${progress.nextGift}`} small /></span>
    {/if}
  </div>
</header>
