<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import GiftCard from "$lib/components/GiftCard.svelte";
  import { confettiCenter } from "$lib/confetti";
  import type { StoryDone, StoryInfo } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { sfx } from "$lib/sfx";

  let { done, info, onAgain }: { done: StoryDone; info: StoryInfo; onAgain: () => void } = $props();

  let heading = $state<HTMLElement>();
  ownEnglish();

  onMount(() => {
    if (done.levelUp) sfx.levelUp();
    else sfx.fanfare();
    confettiCenter(done.levelUp ? 160 : 100);
    // "Terminar" is gone, and the focus with it
    heading?.focus({ preventScroll: true });
  });
</script>

<div class="mx-auto flex max-w-2xl flex-col items-center gap-6">
  <h1 bind:this={heading} tabindex="-1" class="anim-pop text-center text-3xl font-extrabold outline-none sm:text-4xl">
    ¡Historia leída! 📖<En text="Story read!" />
  </h1>
  <EnglishButton />
  <div class="card flex w-full flex-col items-center gap-5 p-6">
    <p class="text-center text-xl font-bold">{info.title.es}<En text={info.title.en} /></p>
    <div class="grid w-full grid-cols-2 gap-3 text-center">
      <div class="rounded-2xl bg-white/5 px-2 py-4">
        <p class="whitespace-nowrap text-2xl font-black sm:text-3xl text-grape-400">⚡ {done.xp}</p>
        <p class="text-sm text-white/50">XP ganada<En text="XP earned" small /></p>
      </div>
      <div class="rounded-2xl bg-white/5 px-2 py-4">
        <p class="whitespace-nowrap text-2xl font-black sm:text-3xl text-tubo-500">📖 {info.words}</p>
        <p class="text-sm text-white/50">palabras leídas<En text="words read" small /></p>
      </div>
    </div>
    {#if done.levelUp}
      <div class="anim-pop rounded-3xl bg-gradient-to-r from-mango-500 to-amber-500 px-8 py-4 text-center text-night-900 shadow-xl shadow-mango-500/30">
        <p class="text-2xl font-black">🎉 ¡Nivel {done.levelUp.level}!</p>
        <p class="text-lg font-bold">{done.levelUp.name.es}<En text={`Level ${done.levelUp.level}: ${done.levelUp.name.en}`} plain /></p>
      </div>
      {#if done.levelUp.gift}
        <GiftCard gift={done.levelUp.gift} compact />
      {/if}
    {/if}
  </div>
  <div class="flex w-full gap-3">
    <button
      class="pressable flex-1 rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-2 py-4 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110"
      onclick={() => {
        sfx.click();
        void goto("/stories");
      }}
    >
      📖 Historias<En text="Stories" plain small />
    </button>
    <button
      class="pressable flex-1 rounded-3xl bg-white/10 px-2 py-4 text-xl font-extrabold hover:bg-white/20"
      onclick={() => {
        sfx.click();
        onAgain();
      }}
    >
      Leer otra vez<En text="Read it again" plain small />
    </button>
  </div>
</div>
