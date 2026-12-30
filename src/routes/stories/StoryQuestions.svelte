<script lang="ts">
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { StoryQuestion } from "$lib/contract";
  import { sfx } from "$lib/sfx";
  import { rightAtOnce, type Answering } from "$lib/stories";

  // The questions a story ends with. They are there to be understood, not
  // failed: a wrong pick shows the sentence that answers, and the player picks again.
  let {
    questions,
    onPick,
    onFinish,
  }: {
    questions: StoryQuestion[];
    onPick: () => void;
    onFinish: (correct: number) => Promise<void>;
  } = $props();

  // svelte-ignore state_referenced_locally -- a story's questions don't change
  let answers = $state<Answering[]>(questions.map(() => ({ missed: [], solved: false })));
  let english = $state<Record<number, boolean>>({});
  let saving = $state(false);

  const allSolved = $derived(answers.every((a) => a.solved));

  function pick(q: number, option: number) {
    onPick();
    if (option === questions[q].answerIndex) {
      answers[q].solved = true;
      sfx.correct(0);
    } else {
      answers[q].missed.push(option);
      // no "wrong" sound: nothing is lost
      sfx.pop();
    }
  }

  async function finish() {
    if (saving) return;
    saving = true;
    sfx.click();
    try {
      await onFinish(rightAtOnce(answers));
    } finally {
      // the button is back if it could not be saved
      saving = false;
    }
  }
</script>

<section class="mt-8" aria-labelledby="questions">
  <h2 id="questions" class="text-2xl font-extrabold">¿Qué has entendido? 💬</h2>
  <p class="mt-1 text-base text-white/60">Puedes volver a mirar la historia.</p>
  <ol class="mt-4 flex flex-col gap-4">
    {#each questions as question, q (q)}
      {@const answer = answers[q]}
      <li class="card p-5">
        <div class="flex items-start gap-3">
          <div class="min-w-0 flex-1">
            <h3 class="text-xl font-extrabold">{question.question.es}</h3>
            {#if english[q]}
              <p class="mt-0.5 text-base text-tubo-500/90" lang="en">{question.question.en}</p>
            {/if}
          </div>
          <EnglishButton bind:shown={() => english[q] ?? false, (v) => (english[q] = v)} />
        </div>
        <div class="mt-3 grid grid-cols-1 gap-2.5">
          {#each question.options as option, i (i)}
            {@const right = answer.solved && i === question.answerIndex}
            {@const missed = answer.missed.includes(i)}
            <button
              class="rounded-2xl border-2 px-4 py-2.5 text-left text-lg font-bold transition-colors
                {right
                ? 'anim-reveal border-lime-500 bg-lime-500/25'
                : missed || answer.solved
                  ? 'border-white/5 bg-white/[0.02] opacity-50'
                  : 'border-white/10 bg-white/5 hover:border-grape-400/60 hover:bg-white/10'}"
              disabled={missed || answer.solved}
              onclick={() => pick(q, i)}
            >
              {#if right}<span aria-hidden="true">✓</span>{/if}
              {option.es}
              {#if english[q]}
                <span class="block text-base font-normal text-tubo-500/90" lang="en">{option.en}</span>
              {/if}
            </button>
          {/each}
        </div>
        <div aria-live="polite">
          {#if answer.solved}
            <p class="mt-3 text-lg font-extrabold text-lime-500">¡Eso es!</p>
          {:else if answer.missed.length > 0}
            <p class="mt-3 text-lg text-white/80">
              No es esa. Mira esta frase: <strong>{question.because.es}</strong>
            </p>
            {#if english[q]}
              <p class="mt-0.5 text-base text-tubo-500/90" lang="en">Not that one. Look at this sentence: {question.because.en}</p>
            {/if}
          {/if}
        </div>
      </li>
    {/each}
  </ol>
  {#if allSolved}
    <button
      class="pressable anim-rise mt-5 w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40"
      disabled={saving}
      onclick={finish}
    >
      Terminar
    </button>
  {/if}
</section>
