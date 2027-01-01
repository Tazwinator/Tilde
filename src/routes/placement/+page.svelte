<script lang="ts">
  import { onDestroy } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { api } from "$lib/api";
  import LeaveQuestion from "$lib/components/LeaveQuestion.svelte";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import { confettiCenter } from "$lib/confetti";
  import { ownEnglish } from "$lib/english.svelte";
  import { reportError } from "$lib/errors.svelte";
  import { fitWord } from "$lib/defs";
  import { plural } from "$lib/format";
  import { choiceFromKey } from "$lib/keys";
  import { answerFor, DONT_KNOW, DONT_KNOW_CHOICE, DONT_KNOW_KEY, isOver, startFromScratch } from "$lib/placement";
  import { sfx } from "$lib/sfx";
  import type { PlacementAnswer, PlacementQuiz, PlacementResult } from "$lib/contract";

  // One "EN" for the page, which stays as it is from question to question:
  // nobody has learned to read any of this yet.
  ownEnglish();

  // how long an answered question shows which option was right
  const REVEAL_MS = 750;

  // from Ajustes: the player has done this before, and wants to again
  const again = $derived(page.url.searchParams.has("again"));

  let quiz = $state<PlacementQuiz | null>(null);
  const items = $derived(quiz?.items ?? []);
  let idx = $state(0);
  // the option picked, or DONT_KNOW; null while the question is open
  let chosen = $state<number | null>(null);
  // never shown, only sent: plain data
  let answers: PlacementAnswer[] = [];
  // how each answered question went, for its progress dot
  let marks = $state<("right" | "wrong" | "dontKnow")[]>([]);
  let result = $state<PlacementResult | null>(null);
  let phase = $state<"intro" | "quiz" | "done">("intro");
  // the last answer is given, and all of them are on their way: nothing is lost by leaving
  let sent = $state(false);
  // one of the intro's two buttons has been pressed and its call is out
  let starting = $state(false);

  $effect(() => {
    // If placement was already done, send the user home. Not one that
    // "Empiezo de cero" is saving this moment: that one shows its result.
    if (again) return;
    void api.placementStatus().then((r) => {
      if (r !== null && phase === "intro" && quiz === null && !starting) void goto("/", { replaceState: true });
    });
  });

  let revealTimer: ReturnType<typeof setTimeout> | undefined;
  let left = false;

  onDestroy(() => {
    left = true;
    clearTimeout(revealTimer);
  });

  async function begin() {
    if (starting) return;
    starting = true;
    sfx.click();
    try {
      quiz = await api.placementStart();
      idx = 0;
      answers = [];
      marks = [];
      phase = "quiz";
    } finally {
      starting = false;
    }
  }

  // "Empiezo de cero" (see startFromScratch). No confetti: nothing has been
  // won yet.
  async function skip() {
    if (starting) return;
    starting = true;
    sfx.click();
    try {
      const res = await startFromScratch(api);
      if (left) return;
      result = res;
      phase = "done";
    } finally {
      starting = false;
    }
  }

  function pick(choice: number) {
    if (chosen !== null || !quiz) return;
    chosen = choice;
    const answer = answerFor(items[idx], choice);
    // saying so is not a mistake, and doesn't sound like one
    if (choice === DONT_KNOW) sfx.click();
    else if (answer.correct) sfx.correct(0);
    else sfx.wrong();
    const given = [...answers, answer];
    marks = [...marks, choice === DONT_KNOW ? "dontKnow" : answer.correct ? "right" : "wrong"];
    const reveal = new Promise<void>((resolve) => {
      revealTimer = setTimeout(resolve, REVEAL_MS);
    });
    if (!isOver(quiz, given)) {
      answers = given;
      void reveal.then(() => {
        chosen = null;
        idx += 1;
      });
      return;
    }
    sent = true;
    // The last answer goes out at once, alongside the reveal: the result is
    // saved even if the player leaves before the reveal is over.
    void Promise.all([api.placementSubmit(given, again), reveal]).then(
      ([res]) => {
        if (left) return;
        answers = given;
        result = res;
        phase = "done";
        confettiCenter(120);
        sfx.fanfare();
      },
      (e) => {
        // said even after leaving (the error toast outlives the page): the
        // player must know that the placement was not saved
        reportError(e);
        if (left) return;
        sent = false;
        // back to the last question, unanswered, so it can be given again
        chosen = null;
        marks = marks.slice(0, idx);
      },
    );
  }

  function onKey(e: KeyboardEvent) {
    if (phase !== "quiz" || chosen !== null || !items[idx]) return;
    const choice = choiceFromKey(e, items[idx].options.length, DONT_KNOW_CHOICE);
    if (choice !== null) pick(choice);
  }
</script>

<PageTitle is="Tu punto de partida" />

<svelte:window onkeydown={onKey} />

<LeaveQuestion midway={phase === "quiz" && marks.length > 0 && !sent} title={{ es: "¿Dejar las preguntas?", en: "Leave the questions?" }}>
  Estas respuestas solo cuentan si llegas al final. La próxima vez empiezas desde el principio.
  <En text="These answers only count if you get to the end. The next time you start from the beginning." />
</LeaveQuestion>

<div class="mx-auto flex min-h-[70vh] max-w-2xl flex-col justify-center gap-8 py-6 phone:min-h-[60dvh] phone:gap-5 phone:py-0">
  {#if phase === "intro"}
    <div class="@container card anim-pop relative p-8 text-center phone:p-5">
      <div class="absolute top-5 right-5 z-10"><EnglishButton /></div>
      <div class="anim-float mb-4 text-7xl" aria-hidden="true">🎯</div>
      {#if again}
        <h1 class="text-4xl font-extrabold">¿Por dónde vas ahora?<En text="Where have you got to?" /></h1>
        <p class="mx-auto mt-3 max-w-md text-lg text-white/70">
          Unas preguntitas rápidas, de fáciles a difíciles. Solo cambian las palabras que dimos por sabidas sin preguntarte nunca por ellas: lo que has aprendido con Tilde no se toca.
          <En text="A few quick questions, from easy to hard. All that can change is the words we took as known without ever asking you about them: what you have learned with Tilde stays as it is." />
        </p>
      {:else}
        <h1 class="text-4xl font-extrabold">Vamos a ver qué sabes ya<En text="Let's see what you know already" /></h1>
        <p class="mx-auto mt-3 max-w-md text-lg text-white/70">
          Unas preguntitas rápidas, de fáciles a difíciles, para encontrar tu punto de partida. Si no sabes una, pulsa «No lo sé»: es mejor que adivinar.
          <En text="A few quick questions, from easy to hard, to find your starting point. If you don't know one, press «No lo sé» (I don't know): that is better than guessing." />
        </p>
      {/if}
      <button
        class="pressable mt-8 rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-10 py-4 text-2xl font-extrabold shadow-xl shadow-grape-500/40 hover:brightness-110"
        disabled={starting}
        onclick={begin}
      >
        <!-- the English of these two is always there: who doesn't know any
          Spanish must find the way in -->
        ¡Vamos! 🎲<En text="Let's go" shown plain />
      </button>
      {#if again}
        <p class="mt-6">
          <button
            class="pressable rounded-2xl bg-white/10 px-6 py-2.5 text-lg font-bold hover:bg-white/20"
            disabled={starting}
            onclick={() => {
              sfx.click();
              void goto("/settings");
            }}
          >
            Lo dejo como está<En text="I'll leave it as it is" plain />
          </button>
        </p>
      {:else}
        <p class="mt-6 text-base text-white/50">¿Nunca has estudiado español?<En text="Never studied Spanish?" shown /></p>
        <button
          class="pressable mt-2 rounded-2xl bg-white/10 px-6 py-2.5 text-lg font-bold hover:bg-white/20"
          disabled={starting}
          onclick={skip}
        >
          Empiezo de cero<En text="I'm starting from zero" shown plain />
        </button>
      {/if}
    </div>
  {:else if phase === "quiz" && items[idx]}
    {@const item = items[idx]}
    <!-- the empty one keeps the dots in the middle -->
    <div class="flex items-center gap-3">
      <span class="w-11 shrink-0"></span>
      <!-- they shrink to fit a phone -->
      <div class="flex min-w-0 flex-1 items-center justify-center gap-2 phone:gap-1" role="img" aria-label="Pregunta {idx + 1}, de {items.length} como mucho">
        {#each items as _, i (i)}
          <span
            class="h-2.5 rounded-full transition-all duration-300
              {i < idx
              ? `max-w-2.5 flex-1 ${marks[i] === 'right' ? 'bg-lime-500' : marks[i] === 'wrong' ? 'bg-coral-500' : 'bg-white/40'}`
              : i === idx
                ? 'max-w-7 flex-[3] bg-grape-400'
                : 'max-w-2.5 flex-1 bg-white/15'}"
          ></span>
        {/each}
      </div>
      <EnglishButton />
    </div>

    {#key idx}
      <div class="@container card anim-pop p-8 text-center phone:p-5">
        <p class="text-lg font-semibold text-white/50">¿Qué significa…?<En text="What does it mean?" /></p>
        <h1 class="anim-pop my-4 text-5xl font-black tracking-tight text-grape-400 phone:my-2">
          <span class="fit-word" style={fitWord(item.lemma)}>{item.lemma}</span>
        </h1>
        <div class="mt-6 grid grid-cols-1 gap-3 sm:grid-cols-2 phone:mt-4 phone:gap-2.5">
          {#each item.options as opt, oi (oi)}
            <button
              class="@container pressable rounded-2xl border-2 px-5 py-4 text-xl font-bold transition-all phone:py-3
                {chosen === null
                ? 'border-white/10 bg-white/5 hover:border-grape-400/60 hover:bg-white/10'
                : oi === item.answerIndex
                  ? 'border-lime-500 bg-lime-500/25'
                  : oi === chosen
                    ? 'border-coral-500 bg-coral-500/25'
                    : 'border-white/5 bg-white/[0.02] opacity-50'}"
              disabled={chosen !== null}
              onclick={() => pick(oi)}
            >
              <span class="fit-word" style={fitWord(opt)}>
                <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{oi + 1}</span>{opt}
              </span>
            </button>
          {/each}
        </div>
        <!-- not one of the options: it sits apart from them, with a key of its own -->
        <button
          class="pressable mt-4 rounded-2xl px-6 py-2.5 text-lg font-bold transition-all
            {chosen === null
            ? 'bg-white/5 text-white/60 hover:bg-white/10 hover:text-white'
            : chosen === DONT_KNOW
              ? 'bg-white/15 text-white'
              : 'opacity-40'}"
          disabled={chosen !== null}
          onclick={() => pick(DONT_KNOW)}
        >
          <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{DONT_KNOW_KEY}</span>No lo sé<En text="I don't know" plain small />
        </button>
      </div>
    {/key}
  {:else if phase === "done" && result}
    <div class="@container card anim-pop relative p-8 text-center phone:p-5">
      <div class="absolute top-5 right-5 z-10"><EnglishButton /></div>
      <div class="anim-sparkle mx-auto mb-4 w-fit text-7xl" aria-hidden="true">🎉</div>
      <h1 class="text-4xl font-extrabold">¡Listo para empezar!<En text="Ready to start!" /></h1>
      <p class="mt-3 text-xl text-white/75">
        {#if result.wordsMarkedKnown === 0}
          Empezamos por las palabras más comunes.
          <En text="We start with the commonest words." />
        {:else}
          Creemos que ya conoces <strong class="text-lime-500">{plural(result.wordsMarkedKnown, "palabra", "palabras")}</strong>.
          Te iremos preguntando por ellas poco a poco, por si acaso.
          <En text={`We think you know ${plural(result.wordsMarkedKnown, "word", "words")} already. We will ask you about them bit by bit, just in case.`} />
        {/if}
      </p>
      {#if result.wordsNewAgain > 0}
        <p class="mt-2 text-lg text-white/75">
          Otras {result.wordsNewAgain} vuelven a ser nuevas, y te las iremos enseñando.
          <En text={`Another ${result.wordsNewAgain} are new again, and we will teach you those as we go.`} />
        </p>
      {/if}
      {#if result.wordsMarkedKnown > 0}
        <p class="mt-2 text-lg text-white/75">
          ¿Ya usas el pasado o el futuro? Ábrelos en <a class="font-bold text-tubo-500 underline underline-offset-4" href="/grammar">Gramática</a> y saldrán en tus sesiones.
          <En text="Do you use the past or the future already? Open them in Grammar, and they will come up in your sessions." />
        </p>
      {/if}
      <p class="mt-2 text-lg text-white/55">A partir de aquí todo lo que aprendas se queda contigo para siempre.<En text="From here on, everything you learn stays with you for good." /></p>
      <button
        class="pressable mt-8 rounded-3xl bg-gradient-to-r from-lime-500 to-emerald-500 px-10 py-4 text-2xl font-extrabold text-night-900 shadow-xl shadow-lime-500/40 hover:brightness-110"
        onclick={() => {
          sfx.click();
          void goto("/", { replaceState: true });
        }}
      >
        ¡Empezamos! →<En text="Let's start" plain />
      </button>
    </div>
  {/if}
</div>
