<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { beforeNavigate, goto } from "$app/navigation";
  import { api } from "$lib/api";
  import { stays } from "$lib/back";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import { badgeSound, celebrate } from "$lib/celebrate.svelte";
  import { sfx } from "$lib/sfx";
  import { grade, wroteWord, type Verdict } from "$lib/grading";
  import { fitWord, textSize } from "$lib/defs";
  import { plural } from "$lib/format";
  import { onControl, optionFromKey, replaysDictation, typingInto } from "$lib/keys";
  import { reportError } from "$lib/errors.svelte";
  import { createFlow, initialView, mergeBadges, SIDECAR_REVEAL_MS, type FlowView } from "$lib/sessionFlow";
  import type { Round } from "$lib/contract";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import { ownEnglish } from "$lib/english.svelte";
  import Held from "$lib/components/Held.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import TypedAnswer from "$lib/components/TypedAnswer.svelte";
  import Unsent from "$lib/components/Unsent.svelte";
  import { outbox } from "$lib/unsent.svelte";

  // The same session flow as the play page (sessionFlow.ts), with a screen
  // made for the corner of the eye. `view` is written by the flow: always
  // read it as `view.x`, never destructure it.
  const view = $state<FlowView>(initialView());
  const flow = createFlow(
    view,
    {
      // no getSettings: the kind is fixed and nothing here shows a definition
      api: { startSession: (kind) => api.startSession(kind), finishSession: (sessionId) => api.finishSession(sessionId) },
      outbox,
      clock: {
        setTimeout: (fn, ms) => setTimeout(fn, ms),
        clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
        now: () => performance.now(),
      },
      celebrate,
      reportError,
      // the done screen lists them, so no toast: just the sound
      onDone: (summary) => {
        if (summary.newBadges.length > 0) badgeSound();
      },
      revealMs: () => SIDECAR_REVEAL_MS,
    },
    { requested: null, fixedKind: "sidecar" },
  );

  onMount(() => void flow.start());

  // any way out of here ends the session; nothing may sound afterwards
  function leave() {
    flow.leave();
    stopAudio();
  }
  beforeNavigate((nav) => {
    if (!stays(nav)) leave();
  });
  // in the place of this page: on the way Back from there nothing starts
  function leavePage() {
    void goto("/", { replaceState: true });
  }
  onDestroy(leave);

  // As on the play page: put away for every new round, so that the Spanish
  // is read first.
  const english = ownEnglish();
  $effect.pre(() => {
    void [view.idx, view.phase];
    english.shown = false;
  });

  // the answer given to the round on screen
  let chosen = $state<number | null>(null);
  let typed = $state("");
  let verdict = $state<Verdict | null>(null);
  let dictation = $state<TypedAnswer>();

  const round = $derived(view.phase === "playing" ? (view.session?.rounds[view.idx] ?? null) : null);
  const prompt = $derived.by(() => {
    if (!round) return "";
    if (round.type === "choice") return round.prompt;
    // written out once it is answered: only then is a miss any use
    if (round.type === "listen") return chosen === null ? "🎧 escucha" : round.es;
    return "";
  });
  const promptEn = $derived.by(() => {
    if (round?.type !== "listen") return null;
    return chosen === null ? "listen" : round.en;
  });
  const options = $derived.by(() => {
    if (!round) return [] as string[];
    if (round.type === "choice" || round.type === "listen") return round.options;
    return [];
  });
  // a miss that was taken back is neither
  const DOT = { right: "bg-lime-500/60", miss: "bg-coral-500/60", undone: "bg-white/35", skipped: "bg-white/35" };
  const badges = $derived(mergeBadges(view.roundBadges, view.summary?.newBadges ?? []));

  function playCurrent(r: Round | null = round) {
    if (!r) return;
    if (r.type === "listen") playRoundAudio(r.audioBase64, r.es);
    else if (r.type === "listen_type") playRoundAudio(r.audioBase64, r.sentenceEs);
    else if (r.type === "choice" && r.promptLang === "es") playRoundAudio(null, r.prompt);
  }

  // A round has come on screen (the flow decides when): a clean slate, and
  // its audio. Depends on the round alone.
  $effect(() => {
    const r = round;
    untrack(() => {
      chosen = null;
      typed = "";
      verdict = null;
      playCurrent(r);
    });
  });

  function answer(i: number) {
    if (!round || (round.type !== "choice" && round.type !== "listen") || chosen !== null) return;
    chosen = i;
    const correct = i === round.answerIndex;
    if (correct) sfx.correct(0);
    else sfx.wrong();
    void flow.answer(correct, { given: round.options[i] });
  }

  function answerTyped() {
    if (!round || round.type !== "listen_type" || verdict !== null) return;
    // hearing a sentence doesn't tell you its accents: count them, but show the spelling
    verdict = grade(typed, round.answer);
    const ok = verdict !== "wrong";
    if (ok) sfx.correct(0);
    else sfx.wrong();
    // Only an exact answer moves on by itself: a missing accent shows the
    // sentence, and that takes longer to read than the reveal lasts.
    void flow.answer(ok, {
      given: typed.trim(),
      wordCorrect: ok || wroteWord(typed, round.form, round.answer),
      hold: verdict === "slip",
    });
  }

  function dontKnow() {
    if (verdict !== null) return;
    verdict = "wrong";
    sfx.click();
    void flow.answer(false, { dontKnow: true, wordCorrect: false });
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      // not history.back(): that goes nowhere when this was the first page
      leavePage();
      return;
    }
    if (!round) return;
    if (replaysDictation(e)) {
      e.preventDefault();
      playCurrent();
      return;
    }
    // a box that has been answered keeps the focus, and nothing is typed into it
    const inBox = typingInto(e);
    // what is being typed, and the buttons and links, which click themselves
    if (inBox ? verdict === null : onControl(e)) return;
    if (e.code === "Space") {
      e.preventDefault();
      // held down it would stammer
      if (!e.repeat) playCurrent();
      return;
    }
    if (e.key === "Enter" && view.held) {
      e.preventDefault();
      // an Enter held down must not answer the round and then wave the
      // answer through unread
      if (!e.repeat) flow.continue();
      return;
    }
    if (round.type === "listen_type") return;
    const option = optionFromKey(e, options.length);
    if (option !== null) answer(option);
  }
</script>

<PageTitle is="Modo secundario" />

<svelte:window onkeydown={onKey} />

<div
  class="flex min-h-dvh flex-col gap-5 bg-black/95 px-8 lying:gap-2 pt-[calc(1.5rem+env(safe-area-inset-top,0px))] lying:pt-[calc(0.5rem+env(safe-area-inset-top,0px))] pb-[calc(1.5rem+var(--bottom))] text-white/90 phone:gap-4 phone:pl-[max(1rem,env(safe-area-inset-left))] phone:pr-[max(1rem,env(safe-area-inset-right))]"
>
  <Unsent class="mb-4" />
  {#if view.phase === "loading"}
    <p class="m-auto animate-pulse text-2xl text-white/40">cargando…</p>
  {:else if view.phase === "empty" || view.phase === "error" || view.phase === "saving"}
    <div class="m-auto max-w-lg text-center">
      <div class="mb-4"><EnglishButton /></div>
      <p class="text-2xl font-bold">
        {#if view.phase === "empty"}
          Aún no tienes palabras para repasar aquí.<En text="You have no words to review here yet." />
        {:else if view.phase === "saving"}
          Guardando tu sesión… Si sales, Tilde lo sigue intentando.
          <En text="Saving your session… If you leave, Tilde goes on trying." />
        {:else if view.session}
          Esta sesión se ha cortado: Tilde se ha reiniciado o has cambiado de progreso.
          <En text="This session was cut off: Tilde has restarted, or you have changed your progress." />
        {:else}
          No se ha podido preparar la sesión.<En text="The session could not be made." />
        {/if}
      </p>
      {#if view.phase === "error" && view.session}
        <p class="mt-2 text-xl text-white/70">
          {#if view.lost === 0}
            Todo lo que has respondido está guardado.<En text="Everything you answered is saved." />
          {:else}
            Sin guardar: {plural(view.lost, "respuesta", "respuestas")}. Las demás están guardadas.
            <En text={`Not saved: ${plural(view.lost, "answer", "answers")}. The others are.`} />
          {/if}
        </p>
      {/if}
      <!-- this mode only quizzes words the player has met: it introduces none -->
      {#if view.phase === "empty"}
        <p class="mt-2 text-xl text-white/70">Juega una sesión normal y vuelve.<En text="Play a normal session and come back." /></p>
      {/if}
      <p class="key-hint mt-2 text-lg text-white/50">Esc para salir<En text="Esc to leave" /></p>
      <button class="mt-4 rounded-full bg-grape-500 px-6 py-2 text-lg font-bold" onclick={leavePage}>
        volver<En text="go back" plain small />
      </button>
    </div>
  {:else if view.phase === "playing" && round}
    <div class="flex items-center gap-2 phone:gap-1">
      {#each view.session?.rounds ?? [] as _, i (i)}
        <span class="h-1.5 rounded-full {i < view.idx ? `w-1.5 phone:w-1 ${DOT[view.results[i]] ?? ''}` : i === view.idx ? 'w-5 bg-grape-400 phone:w-3' : 'w-1.5 bg-white/15 phone:w-1'}"></span>
      {/each}
      <span class="ml-auto"></span>
      <EnglishButton small />
      <!-- a way out for who has no Esc -->
      <button class="ml-2 shrink-0 rounded-full text-sm text-white/30 hover:text-white/60 phone:-my-2 phone:px-3 phone:py-3 phone:text-white/50 touch:-my-2 touch:px-3 touch:py-3 touch:text-white/50" onclick={leavePage}>
        <span class="max-sm:hidden">modo secundario ·{" "}</span><span class="key-hint">Esc para{" "}</span>salir<En text="leave" plain small />
      </button>
    </div>

    <div class="@container flex flex-1 flex-col items-center justify-center gap-6 text-center phone:gap-4 lying:gap-2">
      {#if round.type === "listen_type"}
        <div class="w-full max-w-lg">
          {#key view.idx}
            <TypedAnswer
              bind:this={dictation}
              bind:typed
              {verdict}
              ariaLabel="Tu respuesta"
              placeholder={english.shown ? "type what you hear…" : "escribe lo que oyes…"}
              onCheck={answerTyped}
              onDontKnow={dontKnow}
              quiet
            >
              <p class="mt-3 text-xl text-white/70">
                {#if verdict === "wrong"}
                  era: <strong class="text-lime-500">{round.answer}</strong><En text={round.sentenceEn ?? "it was this"} />
                {:else if verdict === "slip"}
                  se escribe así: <strong class="text-lime-500">{round.answer}</strong><En text="this is how it is written" />
                  {#if round.sentenceEn}<En text={`it means: ${round.sentenceEn}`} />{/if}
                {/if}
              </p>
            </TypedAnswer>
          {/key}
        </div>
      {:else}
        <p class="w-full text-5xl font-black tracking-tight lying:text-4xl"><span class="fit-word" style={fitWord(prompt)}>{prompt}</span><En text={promptEn} /></p>
      {/if}
      <button
        class="rounded-full bg-white/10 px-5 py-2 text-lg hover:bg-white/20"
        onmousedown={(e) => e.preventDefault()}
        onclick={(e) => {
          playCurrent();
          // pressed with a key: back to the box. A click has left it there.
          if (e.detail === 0) dictation?.focus();
        }}
        aria-label="Reproducir audio de nuevo"
      >
        🔊 otra vez <span class="key-hint text-white/40">({round.type === "listen_type" ? "Ctrl+Espacio" : "Espacio"})</span><En text="again" plain small />
      </button>
    </div>

    {#if options.length > 0}
      <div class="grid grid-cols-2 gap-3 max-sm:grid-cols-1 phone:gap-2">
        <!-- new buttons for every round: one that kept the focus would answer the next question to an Enter -->
        {#each options as opt, i (`${view.idx}|${i}`)}
          <button
            class="@container rounded-2xl px-5 py-6 {textSize(opt, "text-2xl lying:text-xl")} font-bold transition-all phone:py-3.5 lying:py-2.5
              {chosen === null
              ? 'bg-white/5 hover:bg-white/12'
              : i === (round.type === 'choice' || round.type === 'listen' ? round.answerIndex : -1)
                ? 'bg-lime-500/30 text-lime-500'
                : i === chosen
                  ? 'bg-coral-500/30'
                  : 'opacity-30'}"
            disabled={chosen !== null}
            onclick={() => answer(i)}
          >
            <span class="fit-word" style={fitWord(opt)}>
              <span class="key-hint mr-2 text-base font-black text-white/35" aria-hidden="true">{i + 1}</span>{opt}
            </span>
          </button>
        {/each}
      </div>
    {/if}
    {#if view.held}
      <!-- under the answers: above them, it pushed the right one off a low screen -->
      {#key view.idx}<Held {view} {flow} {round} quiet />{/key}
    {/if}
  {:else if view.phase === "done" && view.summary}
    <div class="m-auto text-center">
      <div class="mb-4"><EnglishButton /></div>
      <p class="text-4xl font-black">¡Hecho! ⚡ {view.summary.xp} XP<En text="Done!" /></p>
      <!-- the button is part of the sentence, which must not break before it -->
      <p class="mt-2 whitespace-nowrap text-lg text-white/50">
        {view.summary.correct}/{view.summary.rounds} aciertos · <span class="key-hint">pulsa Esc o</span>
        <button class="rounded-full bg-grape-500 px-4 py-1 font-bold text-white/90" onclick={leavePage}>volver</button>
      </p>
      <En text={`${view.summary.correct} out of ${view.summary.rounds} right · go back`} />
      {#each badges as b (b.id)}
        <p class="mt-3 text-lg">
          <span aria-hidden="true">🏅</span>
          <span class="font-extrabold text-mango-500">{b.name.es}</span>
          <span class="text-white/50">· {b.description.es}</span>
          <En text={`${b.name.en} · ${b.description.en}`} small />
        </p>
      {/each}
    </div>
  {/if}
</div>
