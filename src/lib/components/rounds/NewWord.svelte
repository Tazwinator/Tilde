<script lang="ts">
  import { onMount } from "svelte";
  import AdultNoteCard from "$lib/components/AdultNoteCard.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import type { Round } from "$lib/contract";
  import { articleNote, fitWord, glossText, posLabel } from "$lib/defs";
  import { commonness } from "$lib/format";
  import { playRoundAudio } from "$lib/audio";
  import { activates } from "$lib/keys";
  import { KNOWN_ALREADY, type OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "new_word" }>;

  let {
    round,
    definitionLang,
    onAnswered,
  }: {
    round: RoundT;
    definitionLang: string;
    onAnswered: OnAnswered;
  } = $props();

  const gloss = $derived(glossText(round.word, definitionLang));
  const tag = $derived(
    round.own ? { es: "⭐ Palabra tuya", en: "A word of your own" } : (round.topic ?? { es: "✨ Palabra nueva", en: "A new word" }),
  );
  const note = $derived(articleNote(round.word));
  const howCommon = $derived(commonness(round.word.rank));

  // the round's audio is the word itself; hear it as the card appears
  onMount(() => playRoundAudio(round.audioBase64, round.word.lemma));

  let answered = false;

  function answer(quality?: number) {
    if (answered) return;
    answered = true;
    sfx.pop();
    onAnswered(true, { quality });
  }

  function onKey(e: KeyboardEvent) {
    if (!activates(e)) return;
    e.preventDefault();
    answer();
  }
</script>

<svelte:window onkeydown={onKey} />

<!-- the `short:` spacing makes up for the second button's height: in the
  smallest window the card still ends above the bottom edge -->
<div class="@container card anim-pop mx-auto max-w-xl p-8 text-center short:p-6 phone:p-5">
  <p class="text-lg font-bold uppercase tracking-widest text-tubo-500">{tag.es}<En text={tag.en} /></p>
  <h1 class="anim-pop my-5 text-6xl font-black tracking-tight text-balance short:my-3">
    <span class="fit-word" style={fitWord(round.word.lemma)}>
      {#if round.word.article}<span class="text-white/45">{round.word.article}</span>{" "}{/if}{round.word.lemma}
    </span>
  </h1>
  {#if round.word.ipa}
    <p class="-mt-3 mb-3 text-lg text-white/45 short:-mt-2 short:mb-1">{round.word.ipa}</p>
  {/if}
  {#if round.word.pos}
    <p class="mb-2 text-sm font-semibold uppercase text-white/40">
      {posLabel(round.word.pos, round.word.gender).es} · {howCommon.es}<En text={`${posLabel(round.word.pos, round.word.gender).en} · ${howCommon.en}`} small />
    </p>
  {/if}
  {#if note}
    <p class="mb-2 text-base font-semibold"><English text={note} class="text-tubo-500" /></p>
  {/if}
  <p class="text-2xl font-bold text-grape-400">
    {gloss}
    <!-- with "Español primero" the meaning above is a definition in Spanish -->
    {#if gloss !== round.word.glossEn}<En text={round.word.glossEn} />{/if}
  </p>

  {#if round.adultNote}
    <AdultNoteCard note={round.adultNote} class="mt-5 short:mt-3" />
  {/if}

  {#if round.exampleEs}
    <div class="mt-6 rounded-2xl bg-white/5 p-4 phone:mt-4 phone:p-3 {round.adultNote ? 'short:mt-3 short:p-2.5' : ''}">
      <div class="flex items-center justify-center gap-2">
        <button
          class="pressable rounded-full bg-white/10 px-3 py-1 text-sm font-bold hover:bg-white/20 phone:h-11 phone:w-11 phone:shrink-0"
          aria-label="Escuchar ejemplo"
          onclick={() => playRoundAudio(null, round.exampleEs ?? undefined)}
        >
          🔊
        </button>
        <p class="min-w-0 text-lg italic [overflow-wrap:anywhere]">"{round.exampleEs}"</p>
      </div>
      {#if round.exampleEn}
        <p class="mt-1 text-base text-white/55">{round.exampleEn}</p>
      {/if}
    </div>
  {/if}

  <button
    class="pressable mt-8 w-full rounded-3xl bg-gradient-to-r from-lime-500 to-emerald-500 py-4 text-2xl font-extrabold text-night-900 shadow-xl shadow-lime-500/30 hover:brightness-110 short:mt-5"
    onclick={() => answer()}
  >
    ¡Lo tengo! 💪 <span class="key-hint ml-1 text-base font-bold text-night-900/50" aria-hidden="true">Enter</span><En text="Got it!" plain />
  </button>
  <!-- No key of its own: Enter and Space are the main button's, and a word
    is not marked as known by a slip of the hand. -->
  <button
    class="pressable mt-2.5 rounded-2xl bg-white/5 px-5 py-1.5 text-base font-bold text-white/60 hover:bg-white/15 hover:text-white phone:py-2.5"
    onclick={() => answer(KNOWN_ALREADY)}
  >
    Ya me la sé<En text="I know it already" plain small />
  </button>
</div>
