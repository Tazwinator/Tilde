<script lang="ts">
  import { onMount } from "svelte";
  import { playRoundAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import type { Bilingual, Round } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { gradeWord } from "$lib/grading";
  import { typingInto } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "write" }>;

  let {
    round,
    definitionLang = "en",
    onAnswered,
  }: {
    round: RoundT;
    definitionLang?: string;
    onAnswered: OnAnswered;
  } = $props();

  let typed = $state("");
  let checked = $state<null | boolean>(null);
  let accentSlip = $state(false);
  let input = $state<HTMLInputElement>();
  const english = englishHere();
  let form = $state<HTMLFormElement>();

  // the meaning is in Spanish if the player asked for that
  const question = $derived<Bilingual>(
    definitionLang === "es" && !round.phrase
      ? { es: `¿Qué palabra significa «${round.meaning}»?`, en: `Which word means «${round.meaning}»?` }
      : { es: `¿Cómo se dice «${round.meaning}»?`, en: `How do you say «${round.meaning}»?` },
  );

  // a typing round is ready to be typed into
  onMount(() => input?.focus());

  function submit(e: Event) {
    e.preventDefault();
    if (checked !== null || typed.trim() === "") return;
    // They came up with the word. An accent it lacks is shown, and no miss.
    const verdict = gradeWord(typed, round.answer);
    const ok = verdict !== "wrong";
    accentSlip = verdict === "accents";
    checked = ok;
    if (ok) sfx.correct(0);
    else sfx.wrong();
    playRoundAudio(round.audioBase64, round.answer);
    onAnswered(ok, { given: typed.trim(), hold: accentSlip });
  }

  function onKey(e: KeyboardEvent) {
    // inside the input, the form submits on Enter by itself
    if (e.key === "Enter" && !typingInto(e)) form?.requestSubmit();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold [overflow-wrap:anywhere] phone:mb-4 phone:text-2xl">{question.es}<En text={question.en} /></h1>
  {#if round.sentenceEs}
    <div class="card mb-6 p-6 text-center phone:mb-3 phone:p-4">
      <p class="text-2xl font-bold leading-relaxed [overflow-wrap:anywhere] phone:text-xl">{round.sentenceEs}</p>
      <p class="mt-3 text-lg text-white/55 phone:mt-2">💡 {round.sentenceEn}</p>
    </div>
  {/if}

  <div class="mb-5 flex justify-center phone:mb-3">
    <span class="min-w-0 rounded-3xl bg-mango-500/15 px-5 py-2 text-center text-2xl font-bold tracking-widest text-mango-500 [overflow-wrap:anywhere] phone:py-1 phone:text-xl" title="Pista">
      {round.hint}
    </span>
  </div>

  <form bind:this={form} onsubmit={submit}>
    <!-- the box shakes, not the input: WebKit moves the text of an animated input down -->
    <div class:anim-shake={checked === false}>
      <input
        bind:this={input}
        type="text"
        bind:value={typed}
        disabled={checked !== null}
        autocomplete="off"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        enterkeyhint="done"
        class="w-full rounded-3xl border-2 px-6 py-5 text-center text-2xl font-bold outline-none transition-colors phone:px-3 phone:py-3.5
          {checked === null
          ? 'border-white/15 bg-white/5 focus:border-grape-400'
          : checked
            ? 'border-lime-500 bg-lime-500/15'
            : 'border-coral-500 bg-coral-500/15'}"
        placeholder={english.shown
          ? round.phrase
            ? "Type it in Spanish…"
            : "Type the word…"
          : round.phrase
            ? "Escríbelo en español…"
            : "Escribe la palabra…"}
        aria-label={round.phrase ? "En español" : "La palabra en español"}
      />
    </div>
    {#if accentSlip}
      <p class="mt-3 text-center text-lg text-white/70">
        ¡Bien! Con su tilde: <strong class="text-lime-500">{round.answer}</strong><En text="Good! This is how it is written, with its accent." />
      </p>
    {:else if checked === false}
      <p class="mt-3 text-center text-lg text-white/70">Era: <strong class="text-lime-500">{round.answer}</strong><En text="It was this." /></p>
    {/if}
    {#if checked === null}
      <button
        type="submit"
        class="pressable mt-5 w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40 phone:mt-3"
        disabled={typed.trim() === ""}
      >
        Comprobar <span class="key-hint">(Enter)</span><En text="Check" plain small />
      </button>
    {/if}
  </form>
</div>
