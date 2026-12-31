<script lang="ts">
  import { onMount } from "svelte";
  import En from "$lib/components/En.svelte";
  import type { Round } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { grade, gradeForm } from "$lib/grading";
  import { typingInto } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";
  import { PERSONS, tenseEnglish } from "$lib/tenses";

  type RoundT = Extract<Round, { type: "conjugation" }>;

  let {
    round,
    onAnswered,
  }: {
    round: RoundT;
    onAnswered: OnAnswered;
  } = $props();

  let typed = $state("");
  let checked = $state<null | boolean>(null);
  let accentSlip = $state(false);
  // right but for an accent, and that makes it another form of the verb
  const otherForm = $derived(checked === false && grade(typed, round.answer) === "accents");
  let input = $state<HTMLInputElement>();
  const english = englishHere();

  // a typing round is ready to be typed into
  onMount(() => input?.focus());

  function submit(e: Event) {
    e.preventDefault();
    if (checked !== null || typed.trim() === "") return;
    // an accent that makes it another form is a miss; any other is only shown
    const verdict = gradeForm(typed, round.answer, round.twins);
    const ok = verdict !== "wrong";
    accentSlip = verdict === "accents";
    checked = ok;
    if (ok) sfx.correct(0);
    else sfx.wrong();
    onAnswered(ok, { given: typed.trim(), hold: accentSlip });
  }

  function onKey(e: KeyboardEvent) {
    // inside the input, the form submits on Enter by itself
    if (e.key === "Enter" && !typingInto(e)) {
      const form = document.getElementById("conj-form") as HTMLFormElement | null;
      form?.requestSubmit();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-xl">
  <h1 class="mb-6 text-center text-3xl font-extrabold phone:mb-4 phone:text-2xl">Conjuga el verbo 🔮<En text="Put the verb in the right form" /></h1>
  <div class="card mb-6 p-6 text-center phone:mb-3 phone:p-4">
    <p class="text-3xl font-black phone:text-2xl phone:text-balance">
      <span class="text-grape-400">{round.person}</span> ___
      <span class="text-xl font-semibold text-white/50 phone:text-lg">({round.verb} · {round.tense})</span>
      <En text={[PERSONS[round.person], round.verbEn, tenseEnglish(round.tense)].filter(Boolean).join(" · ")} />
    </p>
  </div>

  <div class="mb-5 flex justify-center phone:mb-3">
    <span class="min-w-0 rounded-3xl bg-mango-500/15 px-5 py-2 text-center text-2xl font-bold tracking-widest text-mango-500 [overflow-wrap:anywhere] phone:py-1 phone:text-xl" title="Pista">
      {round.hint}
    </span>
  </div>

  <form id="conj-form" onsubmit={submit}>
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
          : 'anim-shake border-coral-500 bg-coral-500/15'}"
      placeholder={english.shown ? "Type the form…" : "Escribe la forma…"}
      aria-label="Forma del verbo"
    />
    {#if accentSlip}
      <p class="mt-3 text-center text-lg text-white/70">
        ¡Bien! Con su tilde: <strong class="text-lime-500">{round.answer}</strong><En text="Good! This is how it is written, with its accent." />
      </p>
    {:else if checked === false}
      <p class="mt-3 text-center text-lg text-white/70">
        Era: <strong class="text-lime-500">{round.answer}</strong><En text="It was this." />
        {#if otherForm}
          <span class="mt-1 block text-base text-white/50">
            La tilde cambia la forma: «{typed.trim()}» también existe, y es otra.
            <En text={`The accent changes the form: «${typed.trim()}» exists too, and it is another one.`} />
          </span>
        {/if}
      </p>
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
