<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import type { StoryQuestion } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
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
  // for what is said about them; every question has its own
  ownEnglish();
  let saving = $state(false);

  const allSolved = $derived(answers.every((a) => a.solved));

  // It comes below the last question, which is where the screen ends.
  let last = $state<HTMLButtonElement>();
  $effect(() => {
    last?.focus({ preventScroll: true });
    last?.scrollIntoView({ block: "nearest", behavior: prefersReducedMotion.current ? "auto" : "smooth" });
  });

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
  <div class="flex items-start gap-3">
    <h2 id="questions" class="min-w-0 flex-1 text-2xl font-extrabold">¿Qué has entendido? 💬<En text="What have you understood?" /></h2>
    <EnglishButton />
  </div>
  <p class="mt-1 text-base text-white/60">Puedes volver a mirar la historia.<En text="You can go back and look at the story." /></p>
  <ol class="mt-4 flex flex-col gap-4">
    {#each questions as question, q (q)}
      {@const answer = answers[q]}
      <li class="card p-5">
        <EnglishPart>
          <div class="flex items-start gap-3">
            <div class="min-w-0 flex-1">
              <h3 class="text-xl font-extrabold"><English text={question.question} /></h3>
            </div>
            <EnglishButton />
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
                <En text={option.en} />
              </button>
            {/each}
          </div>
          <div aria-live="polite">
            {#if answer.solved}
              <p class="mt-3 text-lg font-extrabold text-lime-500">¡Eso es!<En text="That's it!" /></p>
            {:else if answer.missed.length > 0}
              <p class="mt-3 text-lg text-white/80">
                No es esa. Mira esta frase: <strong>{question.because.es}</strong>
                <En text={`Not that one. Look at this sentence: ${question.because.en}`} />
              </p>
            {/if}
          </div>
        </EnglishPart>
      </li>
    {/each}
  </ol>
  {#if allSolved}
    <button
      bind:this={last}
      class="pressable anim-rise mt-5 w-full scroll-mb-6 rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40"
      disabled={saving}
      onclick={finish}
    >
      Terminar<En text="Finish" plain small />
    </button>
  {/if}
</section>
