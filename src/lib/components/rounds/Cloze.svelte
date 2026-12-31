<script lang="ts">
  import En from "$lib/components/En.svelte";
  import type { Round } from "$lib/contract";
  import { fitWord } from "$lib/defs";
  import { optionFromKey } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "cloze" }>;

  let {
    round,
    onAnswered,
  }: {
    round: RoundT;
    onAnswered: OnAnswered;
  } = $props();

  let chosen = $state<number | null>(null);

  function pick(i: number) {
    if (chosen !== null) return;
    chosen = i;
    const correct = i === round.answerIndex;
    if (correct) sfx.correct(0);
    else sfx.wrong();
    onAnswered(correct, { given: round.options[i] });
  }

  function onKey(e: KeyboardEvent) {
    if (chosen !== null) return;
    const option = optionFromKey(e.key, round.options.length);
    if (option !== null) pick(option);
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-2xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold phone:mb-4 phone:text-2xl">Completa la frase 📝<En text="Complete the sentence" /></h1>
  <div class="card mb-6 p-6 text-center phone:mb-4 phone:p-4">
    <p class="text-2xl font-bold leading-relaxed [overflow-wrap:anywhere] phone:text-xl">{round.sentenceEs}</p>
    <!-- There from the start, as in Build: without it "No ___ sorprende"
      takes me, te or le alike, and the translation is what settles it. -->
    <p class="mt-3 text-lg text-white/55">💡 {round.sentenceEn}</p>
  </div>
  <!-- In a question about grammar the options are short forms of a verb, and
    what a miss says needs the room, so they stay two in a row on a phone. -->
  <div class="grid grid-cols-2 gap-4 phone:gap-3 {round.grammar ? '' : 'max-sm:grid-cols-1'}">
    {#each round.options as opt, i (i)}
      <button
        class="@container min-h-16 rounded-3xl border-2 px-5 py-3 text-2xl font-bold transition-all phone:min-h-15
          {chosen === null
          ? 'border-white/10 bg-white/5 hover:border-grape-400/60 hover:bg-white/10'
          : i === round.answerIndex
            ? 'border-lime-500 bg-lime-500/25'
            : i === chosen
              ? 'anim-shake border-coral-500 bg-coral-500/25'
              : 'border-white/5 bg-white/[0.02] opacity-40'}"
        disabled={chosen !== null}
        onclick={() => pick(i)}
      >
        <span class="fit-word" style={fitWord(opt)}>
          <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{i + 1}</span>{opt}
        </span>
      </button>
    {/each}
  </div>
</div>
