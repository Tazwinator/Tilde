<script lang="ts">
  import { onDestroy } from "svelte";
  import En from "$lib/components/En.svelte";
  import type { Round } from "$lib/contract";
  import { dealUnaligned, shuffle } from "$lib/deal";
  import { fitWord, textSize } from "$lib/defs";
  import { tileFromKey, tileKey } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "match" }>;

  let {
    round,
    onAnswered,
  }: {
    round: RoundT;
    onAnswered: OnAnswered;
  } = $props();

  interface Tile {
    wordId: number;
    text: string;
  }

  const left: Tile[] = $derived(shuffle(round.pairs.map((p) => ({ wordId: p.wordId, text: p.es }))));
  // never row for row with the left column: that deal is solved by reading across
  const right: Tile[] = $derived(dealUnaligned(left, shuffle(round.pairs.map((p) => ({ wordId: p.wordId, text: p.en })))));

  let selectedEs = $state<number | null>(null);
  let matched = $state<number[]>([]);
  let wrongShake = $state<number | null>(null);
  let wrongAttempts = $state(0);
  // Spanish words the player tried to pair wrongly; only these are graded as missed.
  let missed = new Set<number>();
  // what they were paired with, "ahí = here"
  let slips: string[] = [];
  let done = $state(false);
  let shakeTimer: ReturnType<typeof setTimeout> | undefined;

  onDestroy(() => clearTimeout(shakeTimer));

  function clickEs(t: Tile) {
    if (done || matched.includes(t.wordId)) return;
    selectedEs = t.wordId;
    sfx.pop();
  }

  function clickEn(t: Tile) {
    if (done || matched.includes(t.wordId) || selectedEs === null) return;
    if (selectedEs === t.wordId) {
      matched = [...matched, t.wordId];
      selectedEs = null;
      sfx.correct(matched.length);
      if (matched.length === round.pairs.length) {
        done = true;
        onAnswered(wrongAttempts <= 1, { missedWordIds: [...missed], given: slips.join("; ") || undefined });
      }
    } else {
      wrongAttempts += 1;
      missed.add(selectedEs);
      slips.push(`${left.find((l) => l.wordId === selectedEs)?.text} = ${t.text}`);
      wrongShake = t.wordId;
      sfx.wrong();
      // a second slip within the shake must not be cut short by the first one's timer
      clearTimeout(shakeTimer);
      shakeTimer = setTimeout(() => (wrongShake = null), 450);
      selectedEs = null;
    }
  }

  // One run of keys over both columns, the left one first. With the same
  // digits in each, a second thought about the Spanish word would pick a
  // meaning instead.
  function onKey(e: KeyboardEvent) {
    const picked = tileFromKey(e, left.length + right.length);
    if (picked === null) return;
    if (picked < left.length) clickEs(left[picked]);
    else clickEn(right[picked - left.length]);
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-2xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold phone:mb-4 phone:text-2xl">Empareja cada palabra<En text="Match each word with its meaning" /></h1>
  <!-- one grid, column by column: the two tiles of a row are as tall as each
    other, however long a text is -->
  <div class="grid auto-cols-fr grid-flow-col gap-x-5 gap-y-3 phone:gap-x-2" style="grid-template-rows: repeat({left.length}, auto)">
    {#each left as t, i (t.wordId)}
      <button
        class="@container min-h-16 rounded-2xl border-2 px-4 py-3 phone:px-2.5 {textSize(t.text, 'text-xl')} font-bold transition-all
          {matched.includes(t.wordId)
          ? 'border-lime-500/60 bg-lime-500/20 text-lime-500'
          : selectedEs === t.wordId
            ? 'border-grape-400 bg-grape-500/30'
            : 'border-white/10 bg-white/5 hover:bg-white/10'}"
        disabled={matched.includes(t.wordId)}
        onclick={() => clickEs(t)}
      >
        <span class="fit-word" style={fitWord(t.text)}>
          <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{tileKey(i)}</span>{t.text}
        </span>
      </button>
    {/each}
    {#each right as t, i (t.wordId)}
      <button
        class="@container min-h-16 rounded-2xl border-2 px-4 py-3 phone:px-2.5 {textSize(t.text, 'text-xl')} font-bold transition-all
          {matched.includes(t.wordId)
          ? 'border-lime-500/60 bg-lime-500/20 text-lime-500'
          : wrongShake === t.wordId
            ? 'anim-shake border-coral-500 bg-coral-500/25'
            : 'border-white/10 bg-white/5 hover:bg-white/10'}"
        disabled={matched.includes(t.wordId)}
        onclick={() => clickEn(t)}
      >
        <span class="fit-word" style={fitWord(t.text)}>
          <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{tileKey(left.length + i)}</span>{t.text}
        </span>
      </button>
    {/each}
  </div>
  {#if selectedEs !== null}
    <!-- "significado", not "traducción": in "Español primero" the right
      column holds Spanish definitions -->
    <p class="mt-4 text-center text-lg text-white/60">Ahora toca su significado →<En text="Now tap its meaning" /></p>
  {:else if done && missed.size > 0}
    <!-- every pair is green by now: this is what to look at again -->
    <p class="mt-4 text-center text-lg text-white/70">
      Ojo con:<En text="Look at these again:" />
      {#each round.pairs.filter((p) => missed.has(p.wordId)) as p (p.wordId)}
        <span class="mx-1.5 inline-block"><strong class="text-lime-500">{p.es}</strong> = {p.en}</span>
      {/each}
    </p>
  {/if}
</div>
