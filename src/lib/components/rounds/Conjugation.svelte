<script lang="ts">
  import En from "$lib/components/En.svelte";
  import TypedAnswer from "$lib/components/TypedAnswer.svelte";
  import type { Round } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { gradeForm, otherForm, type Verdict } from "$lib/grading";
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
  let verdict = $state<Verdict | null>(null);
  // right but for an accent, and that makes it another form of the verb
  const other = $derived(verdict === "wrong" ? otherForm(typed, round.answer, round.twins, round.person) : null);
  const english = englishHere();

  function check() {
    // an accent that makes it another form is a miss; any other slip is only shown
    const how = gradeForm(typed, round.answer, round.twins, round.person);
    verdict = how;
    if (how === "wrong") sfx.wrong();
    else sfx.correct(0);
    onAnswered(how !== "wrong", { given: typed.trim(), hold: how === "slip" });
  }

  function dontKnow() {
    verdict = "wrong";
    sfx.click();
    onAnswered(false, { dontKnow: true });
  }
</script>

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

  <TypedAnswer
    bind:typed
    {verdict}
    ariaLabel="Forma del verbo"
    placeholder={english.shown ? "Type the form…" : "Escribe la forma…"}
    onCheck={check}
    onDontKnow={dontKnow}
  >
    <p class="mt-3 text-center text-lg text-white/70">
      {#if verdict === "slip"}
        ¡Bien! Se escribe así: <strong class="text-lime-500">{round.answer}</strong><En text="Good! This is how it is written." />
      {:else if verdict === "wrong"}
        Era: <strong class="text-lime-500">{round.answer}</strong><En text="It was this." />
        {#if other}
          <span class="mt-1 block text-base text-white/50">
            La tilde cambia la forma: «{other}» también existe, y es otra.
            <En text={`The accent changes the form: «${other}» exists too, and it is another one.`} />
          </span>
        {/if}
      {/if}
    </p>
  </TypedAnswer>
</div>
