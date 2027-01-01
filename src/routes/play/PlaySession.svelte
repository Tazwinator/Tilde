<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { beforeNavigate, goto } from "$app/navigation";
  import { page } from "$app/state";
  import { api } from "$lib/api";
  import { hold, stays, strays } from "$lib/back";
  import { stopAudio } from "$lib/audio";
  import { badgeSound, celebrate } from "$lib/celebrate.svelte";
  import { confetti } from "$lib/confetti";
  import { pillShape } from "$lib/defs";
  import { ownEnglish } from "$lib/english.svelte";
  import { errorInEnglish } from "$lib/errors";
  import { reportError } from "$lib/errors.svelte";
  import { accuracyRing, plural, sessionMinutes } from "$lib/format";
  import { micWelcome } from "$lib/mic";
  import { needsPacking, watchOverflow, type Overflow } from "$lib/overflow";
  import { comboMilestone, createFlow, initialView, mergeBadges, playRevealMs, type FlowView } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";
  import { lessonResult } from "$lib/lessons";
  import { checkResult, TENSE_TEXTS } from "$lib/tenses";
  import { outbox, unsent } from "$lib/unsent.svelte";
  import type { Bilingual, RoundFeedback, SessionKind, SessionSummary } from "$lib/contract";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import GiftCard from "$lib/components/GiftCard.svelte";
  import Held from "$lib/components/Held.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import NewWord from "$lib/components/rounds/NewWord.svelte";
  import NewPhrase from "$lib/components/rounds/NewPhrase.svelte";
  import Article from "$lib/components/rounds/Article.svelte";
  import TrickyWord from "$lib/components/rounds/TrickyWord.svelte";
  import Choice from "$lib/components/rounds/Choice.svelte";
  import Match from "$lib/components/rounds/Match.svelte";
  import Listen from "$lib/components/rounds/Listen.svelte";
  import ListenType from "$lib/components/rounds/ListenType.svelte";
  import Build from "$lib/components/rounds/Build.svelte";
  import Cloze from "$lib/components/rounds/Cloze.svelte";
  import Write from "$lib/components/rounds/Write.svelte";
  import Conjugation from "$lib/components/rounds/Conjugation.svelte";
  import Speak from "$lib/components/rounds/Speak.svelte";
  import ReviewCard from "$lib/components/rounds/ReviewCard.svelte";

  // One session, from "Preparando la mesa…" to the summary. The play page
  // makes a new instance for every session (see +page.svelte), so nothing
  // here is ever reset by hand: a new session can't inherit an old one's
  // state. What happens when lives in sessionFlow.ts; this is the screen.
  let {
    requested,
    tense,
    lesson,
    onAgain,
  }: {
    /** `?kind=` from the URL, unchecked */
    requested: string | null;
    /** `?tense=`, unchecked too: the session is the check of this verb tense */
    tense: string | null;
    /** `?lesson=`, unchecked as well: it is the questions of this grammar lesson */
    lesson: string | null;
    /** start another session like this one */
    onAgain: () => void;
  } = $props();

  // What it says when there is nothing to ask, for the kinds that have more
  // to it than nothing being due.
  const EMPTY: Partial<Record<SessionKind, { title: Bilingual; text: Bilingual }>> = {
    articles_phrases: {
      title: { es: "Aquí todavía no hay nada", en: "Nothing here yet" },
      text: {
        es: "«El», «la» y las frases hechas salen de las palabras que ya conoces. Juega una sesión normal y vuelve.",
        en: "«El», «la» and the set phrases come from the words you already know. Play a normal session and come back.",
      },
    },
    tricky_words: {
      title: { es: "¡Ninguna palabra difícil!", en: "No difficult words!" },
      text: {
        es: "Aquí vuelven las palabras que fallas dos veces o más. Ahora mismo no tienes ninguna.",
        en: "Words you miss twice or more come back here. Right now you have none.",
      },
    },
    speaking: {
      title: { es: "Todavía no hay frases", en: "No sentences yet" },
      text: {
        es: "Primero conoce algunas palabras. Después las dices en voz alta. Juega una sesión normal y vuelve.",
        en: "Get to know some words first. Then you say them aloud. Play a normal session and come back.",
      },
    },
    adults: {
      title: { es: "Aquí no hay nada que repetir", en: "Nothing here that bears repeating" },
      text: {
        es: "Tu diccionario no tiene palabrotas. ¡Qué fino!",
        en: "Your dictionary has no swear words. How very proper!",
      },
    },
  };
  const NOTHING_DUE = { es: "Nada que repasar ahora mismo", en: "Nothing to review right now" };
  const TRY_NORMAL = {
    es: "Tus palabras están frescas. ¿Una sesión normal con alguna nueva?",
    en: "Your words are fresh. A normal session with a few new ones?",
  };
  const COME_BACK = { es: "Tus palabras están frescas. Vuelve dentro de un rato.", en: "Your words are fresh. Come back in a while." };

  const PRAISE = ["¡Bien!", "¡Perfecto!", "¡Excelente!", "¡Genial!", "¡Muy bien!", "¡Brutal!"];

  // The flow writes to this from outside the component. It stays reactive
  // because it is one `$state` object, always read as `view.x`: never
  // destructure it.
  const view = $state<FlowView>(initialView());

  // svelte-ignore state_referenced_locally -- these are fixed for this instance's lifetime (the page keys on them)
  const [checked, taken, asked] = [tense, lesson, requested];
  // Both are played like any other session, and only start otherwise.
  const start = checked ? () => api.startTenseCheck(checked) : taken ? () => api.startLesson(taken) : null;
  const flow = createFlow(
    view,
    {
      outbox,
      api: { ...api, startSession: start ?? (async (kind) => api.startSession(kind, await micWelcome())) },
      clock: {
        setTimeout: (fn, ms) => setTimeout(fn, ms),
        clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
        now: () => performance.now(),
      },
      celebrate,
      reportError,
      flashText,
      onFeedback,
      onDone,
      revealMs: (round) => playRevealMs(round, view.pace),
    },
    { requested: asked, fixedKind: start ? "quick" : undefined },
  );
  /** where the session was started from, and where leaving it goes */
  const home = start ? { href: "/grammar", label: "🧩 Gramática", en: "Grammar" } : { href: "/", label: "🏠 Inicio", en: "Home" };

  function flashText(fb: RoundFeedback): string {
    if (fb.levelUp) return `¡NIVEL ${fb.levelUp.level}! ${fb.levelUp.name.es}`;
    // nobody but the player knows how it sounded
    if (round?.type === "speak") return "¡Dicho!";
    return PRAISE[(Math.random() * PRAISE.length) | 0];
  }

  function onFeedback(fb: RoundFeedback, comboBefore: number) {
    if (fb.levelUp) {
      sfx.levelUp();
      confetti(window.innerWidth / 2, window.innerHeight * 0.3, 140);
    } else if (comboMilestone(comboBefore, fb.combo)) {
      confetti(window.innerWidth / 2, window.innerHeight * 0.35, 90);
    }
  }

  function onDone(summary: SessionSummary) {
    // a check that wasn't passed is no party, however it went
    if (summary.tenseCheck ? summary.tenseCheck.passed : onlySpoken(summary) || summary.accuracy >= 0.8) {
      confetti(window.innerWidth / 2, window.innerHeight * 0.3, 160);
      sfx.fanfare();
    }
    // the summary lists them, so no toast: just the sound
    if (summary.newBadges.length > 0) badgeSound();
  }

  /** A session of sentences said aloud has no answers, so no accuracy either. */
  function onlySpoken(summary: SessionSummary): boolean {
    return summary.rounds === 0 && summary.spoken > 0;
  }

  onMount(() => void flow.start());

  // Leaving goes quiet here, before the layout's page transition: onDestroy
  // only runs once the old page has faded out. A click on the link to the
  // page we are already on is not leaving.
  beforeNavigate((nav) => {
    if (stays(nav)) return;
    const { to } = nav;
    if (to && to.url.pathname === page.url.pathname && to.url.search === page.url.search) return;
    // Back, or the side nav of a tablet: a thumb does that without meaning to,
    // and the session would be over. So it is asked, like the ✕ asks.
    if (strays(nav) && view.phase === "playing" && view.results.length > 0 && !leaving) {
      goingTo = hold(nav);
      openExit();
      return;
    }
    flow.leave();
    stopAudio();
  });

  onDestroy(() => {
    flow.leave();
    stopAudio();
  });

  // a miss that was taken back is neither, and nor is a round that was skipped
  const DOT = { right: "bg-lime-500/70", miss: "bg-coral-500/70", undone: "bg-white/40", skipped: "bg-white/40" };

  const round = $derived(view.session?.rounds[view.idx] ?? null);
  const nothing = $derived(view.kind ? EMPTY[view.kind] : undefined);
  const badges = $derived(mergeBadges(view.roundBadges, view.summary?.newBadges ?? []));

  // One "EN" for the screen, in the bar above the rounds. It is put away for
  // every new round, so that its Spanish is read first.
  const english = ownEnglish();
  $effect.pre(() => {
    void [view.idx, view.phase];
    english.shown = false;
  });

  // A round starts at its top, wherever the one before was scrolled to: on a
  // phone a miss can take the page down to "Seguir".
  $effect(() => {
    void view.idx;
    if (window.scrollY > 0) window.scrollTo(0, 0);
  });

  let showExit = $state(false);
  /** where "Salir" goes, when the question came from Back or a link */
  let goingTo: (() => void) | null = null;
  let roundBox = $state<HTMLDivElement>();

  // How the summary's card fits (see the summary). A summary that doesn't
  // fit as it is laid out packs itself tight, and only what is then still
  // too much scrolls inside the card.
  let summaryCard = $state<HTMLDivElement>();
  let summaryTight = $state(false);
  let summaryFit = $state<Overflow>({ scrolls: false, moreBelow: false });
  $effect(() => {
    const card = summaryCard;
    // read here, so that this runs again once the other layout is on the
    // page, and measures that one
    const tight = summaryTight;
    if (!card) return;
    return watchOverflow(card, (fit) => {
      if (needsPacking(fit, tight)) summaryTight = true;
      else summaryFit = fit;
    });
  });

  // A measure never unpacks the summary (it would then not fit, pack again,
  // and so on); a window of another size is a reason to try once more.
  function onWindowResize() {
    summaryTight = false;
  }

  function openExit() {
    sfx.click();
    showExit = true;
    // the next round must not appear, or the session end, under the dialog
    flow.setPaused(true);
  }

  function closeExit() {
    showExit = false;
    goingTo = null;
    flow.setPaused(false);
  }

  // In the place of the session: on the way Back from there nothing starts.
  function go(href: string) {
    void goto(href, { replaceState: true });
  }

  /** "Salir" was pressed: the round is over, and the last of it is being saved. */
  let leaving = $state(false);

  async function exitSession() {
    showExit = false;
    leaving = true;
    await flow.exit();
    if (goingTo) goingTo();
    else go(home.href);
  }

  // "Ahora no puedo hablar": the session goes on without speaking. A session
  // that is all speaking ends here, with its summary if something was said.
  function skipSpeaking() {
    const said = view.results.includes("right");
    if (!said && view.session?.rounds.every((r) => r.type === "speak")) void exitSession();
    else flow.skip();
  }

  function accuracyColor(a: number): string {
    if (a >= 0.8) return "#34d399";
    if (a >= 0.6) return "#fbbf24";
    return "#fb7185";
  }
</script>

<svelte:window onresize={onWindowResize} />

{#if view.phase === "loading"}
  <div class="flex h-[70vh] items-center justify-center">
    <div class="anim-float text-center">
      <div class="text-6xl" aria-hidden="true">🎴</div>
      <p class="mt-3 text-xl font-bold text-white/60">Preparando la mesa…</p>
    </div>
  </div>
{:else if view.phase === "saving"}
  <!-- It turns into the summary by itself. What keeps it is said above the
    page, if answers are missing; here it is said if only the end is. -->
  <div class="card mx-auto flex max-w-xl flex-col items-center gap-4 p-10 text-center phone:p-6">
    <p class="anim-float text-5xl" aria-hidden="true">📮</p>
    <h1 class="text-3xl font-extrabold">Guardando tu sesión…<En text="Saving your session…" /></h1>
    <p class="text-lg text-white/60">
      {#if unsent.trouble !== null && unsent.answers === 0}
        {unsent.trouble}<En text={errorInEnglish(unsent.trouble) ?? unsent.trouble} />
      {/if}
      En cuanto llegue todo, verás aquí cómo te ha ido. Si sales, Tilde lo sigue intentando.
      <En text="As soon as all of it gets there, you will see here how you did. If you leave, Tilde goes on trying." />
    </p>
    <EnglishButton />
    <div class="mt-2 flex w-full gap-3">
      <button
        class="pressable flex-1 rounded-2xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3 text-lg font-extrabold hover:brightness-110"
        onclick={() => {
          sfx.click();
          outbox.retry();
        }}
      >
        🔁 Reintentar<En text="Try again" plain small />
      </button>
      <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-extrabold hover:bg-white/20" onclick={() => go(home.href)}>
        {home.label}<En text={home.en} plain small />
      </button>
    </div>
  </div>
{:else if view.phase === "error"}
  <div class="card mx-auto flex max-w-xl flex-col items-center gap-4 p-10 text-center phone:p-6">
    <p class="text-5xl" aria-hidden="true">😕</p>
    {#if view.session}
      <h1 class="text-3xl font-extrabold">Esta sesión se ha cortado<En text="This session was cut off" /></h1>
      <p class="text-lg text-white/60">
        Tilde se ha reiniciado, o has cambiado de progreso.<En text="Tilde has restarted, or you have changed your progress." />
        {#if view.lost === 0}
          Todo lo que has respondido está guardado.<En text="Everything you answered is saved." />
        {:else if view.lost === 1}
          Tu última respuesta no se ha podido guardar. Las demás sí.<En text="Your last answer could not be saved. The others are." />
        {:else}
          Tus últimas {view.lost} respuestas no se han podido guardar. Las demás sí.
          <En text={`Your last ${view.lost} answers could not be saved. The others are.`} />
        {/if}
      </p>
    {:else}
      <!-- the error toast says what failed; this is the way on -->
      <h1 class="text-3xl font-extrabold">No se ha podido preparar la sesión<En text="The session could not be made" /></h1>
      <p class="text-lg text-white/60">Prueba otra vez. Tu progreso está a salvo.<En text="Try again. Your progress is safe." /></p>
    {/if}
    <EnglishButton />
    <div class="mt-2 flex w-full gap-3">
      <button
        class="pressable flex-1 rounded-2xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3 text-lg font-extrabold hover:brightness-110"
        onclick={() => {
          sfx.click();
          onAgain();
        }}
      >
        {view.session ? "🔁 Otra" : "🔁 Reintentar"}<En text={view.session ? "Another one" : "Try again"} plain small />
      </button>
      <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-extrabold hover:bg-white/20" onclick={() => go(home.href)}>
        {home.label}<En text={home.en} plain small />
      </button>
    </div>
  </div>
{:else if view.phase === "empty"}
  <div class="card mx-auto flex max-w-xl flex-col items-center gap-4 p-10 text-center phone:p-6">
    <p class="text-5xl" aria-hidden="true">🌿</p>
    <h1 class="text-3xl font-extrabold"><English text={nothing?.title ?? NOTHING_DUE} /></h1>
    <p class="text-lg"><English text={nothing?.text ?? (view.kind === "standard" ? COME_BACK : TRY_NORMAL)} class="text-white/60" /></p>
    <EnglishButton />
    <div class="mt-2 flex w-full gap-3">
      <!-- from a normal session this would be a link to the page we are on -->
      {#if view.kind !== "standard"}
        <button
          class="pressable flex-1 rounded-2xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3 text-lg font-extrabold hover:brightness-110"
          onclick={() => go("/play?kind=standard")}
        >
          🎯 Sesión normal<En text="Normal session" plain small />
        </button>
      {/if}
      <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-extrabold hover:bg-white/20" onclick={() => go("/")}>
        🏠 Inicio<En text="Home" plain small />
      </button>
    </div>
  </div>
{:else if leaving}
  <p class="flex h-[70vh] items-center justify-center text-center text-xl font-bold text-white/60">
    Guardando…<En text="Saving…" shown />
  </p>
{:else if view.phase === "playing" && view.session}
  <div class="relative mx-auto max-w-3xl">
    <!-- Top bar. A deep session has some forty rounds, more dots than the
      row has room for: then it is the dots that give way (closer together,
      and narrower), never the ✕ or the score beside them. On a phone they
      close up into one bar, in as many colours, and so they do wherever the
      nav leaves the session as little room. -->
    <div class="@container mb-8 phone:mb-4">
      <div class="flex items-center gap-4 phone:gap-2.5 @max-xl:gap-2.5">
        <button
          class="pressable flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-white/10 text-xl font-black hover:bg-white/20 phone:h-11 phone:w-11 touch:h-11 touch:w-11"
          aria-label="Salir de la sesión"
          onclick={openExit}
        >
          ✕
        </button>
        <div class="flex min-w-0 flex-1 items-center phone:gap-0 phone:overflow-hidden phone:rounded-full @max-xl:gap-0 @max-xl:overflow-hidden @max-xl:rounded-full {view.session.rounds.length > 24 ? 'gap-1' : 'gap-1.5'}" aria-label="Progreso de la sesión">
          {#each view.session.rounds as _, i (i)}
            <span
              class="h-2 rounded-full transition-all duration-300 phone:flex-1 phone:rounded-none @max-xl:flex-1 @max-xl:rounded-none
                {i < view.idx ? `w-2 ${DOT[view.results[i]] ?? ''}` : i === view.idx ? 'w-6 bg-grape-400 phone:flex-[2] @max-xl:flex-[2]' : 'w-2 bg-white/15'}"
            ></span>
          {/each}
        </div>
        {#if view.combo > 1}
          <!-- it starts to glow at three in a row -->
          <span
            class="shrink-0 whitespace-nowrap rounded-full bg-orange-500/20 px-3.5 py-1.5 text-lg font-black text-orange-400 phone:px-2.5 phone:py-1 phone:text-base"
            class:anim-glow={view.combo >= 3}
          >
            🔥 x{view.combo}
          </span>
        {/if}
        <span class="shrink-0 whitespace-nowrap rounded-full bg-grape-500/20 px-3.5 py-1.5 text-lg font-black text-grape-400 phone:px-2.5 phone:py-1 phone:text-base">⚡ {view.xp}<span class="phone:hidden @max-xl:hidden">{" "}XP</span></span>
        <EnglishButton />
      </div>
    </div>

    <!-- Round. The box can take focus (by script only) so that the keys go
      back to the round when the exit dialog closes. -->
    <div class="round-box" tabindex="-1" bind:this={roundBox}>
      {#key view.idx}
        <div class="anim-rise">
          {#if round}
            {#if "phrase" in round && round.phrase && round.type !== "new_phrase"}
              <!-- one of no word: the player typed it in -->
              <p class="mb-2 text-center text-base font-bold uppercase tracking-widest text-tubo-500">
                {round.wordId === 0 ? "⭐ De tus palabras" : "💬 Frase hecha"}<En text={round.wordId === 0 ? "One of your own" : "A set phrase"} />
              </p>
            {/if}
            {#if round.type === "new_word"}
              <NewWord round={round} definitionLang={view.definitionLang} onAnswered={flow.answer} />
            {:else if round.type === "new_phrase"}
              <NewPhrase round={round} onAnswered={flow.answer} />
            {:else if round.type === "tricky_word"}
              <TrickyWord round={round} definitionLang={view.definitionLang} onAnswered={flow.answer} />
            {:else if round.type === "article"}
              <Article round={round} onAnswered={flow.answer} />
            {:else if round.type === "choice"}
              <Choice round={round} definitionLang={view.definitionLang} onAnswered={flow.answer} />
            {:else if round.type === "match"}
              <Match round={round} onAnswered={flow.answer} />
            {:else if round.type === "listen"}
              <Listen round={round} pace={view.pace} onPace={flow.setPace} onAnswered={flow.answer} />
            {:else if round.type === "listen_type"}
              <ListenType round={round} pace={view.pace} onPace={flow.setPace} onAnswered={flow.answer} />
            {:else if round.type === "build"}
              <Build round={round} onAnswered={flow.answer} />
            {:else if round.type === "cloze"}
              <Cloze round={round} onAnswered={flow.answer} />
            {:else if round.type === "write"}
              <Write round={round} definitionLang={view.definitionLang} onAnswered={flow.answer} />
            {:else if round.type === "conjugation"}
              <Conjugation round={round} onAnswered={flow.answer} />
            {:else if round.type === "speak"}
              <Speak round={round} interrupted={showExit} onAnswered={flow.answer} onSkip={skipSpeaking} />
            {:else if round.type === "review_card"}
              <ReviewCard round={round} onAnswered={flow.answer} />
            {/if}
            {#if view.held && round.type === "cloze" && round.phrase}
              <!-- the gap may be only a part of it: "de menos" -->
              <p class="anim-rise mt-5 text-center text-xl">
                <strong class="text-lime-500">{round.phrase.es}</strong> <span class="text-white/60">= {round.phrase.en}</span>
              </p>
            {/if}
            {#if view.held}
              <Held {view} {flow} {round} />
            {/if}
          {/if}
        </div>
      {/key}
    </div>

    <!-- Exit confirm -->
    <Modal
      open={showExit}
      title={{ es: "¿Salir de la sesión?", en: "Leave the session?" }}
      onclose={closeExit}
      returnFocus={() => roundBox?.querySelector<HTMLElement>("textarea:not([disabled])") ?? roundBox}
    >
      <p class="text-lg text-white/70">
        {#if start}
          Las palabras que has practicado quedan guardadas. Pero estas preguntas solo cuentan si las haces todas: la próxima vez
          empiezan otra vez.
          <En text="The words you practised are saved. But these questions only count if you do all of them: the next time they start again." />
        {:else}
          Tu progreso hasta ahora queda guardado. Aquí no se pierde nada: vuelve cuando quieras.
          <En text="Your progress so far is saved. Nothing is lost here: come back whenever you like." />
        {/if}
      </p>
      <div class="mt-6 flex gap-3">
        <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20" onclick={closeExit}>
          Seguir jugando<En text="Keep playing" plain small />
        </button>
        <button class="pressable flex-1 rounded-2xl bg-coral-500 py-3 text-lg font-extrabold text-white hover:brightness-110" onclick={exitSession}>
          Salir<En text="Leave" plain small />
        </button>
      </div>
    </Modal>
  </div>
{:else if view.phase === "done" && view.summary}
  {@const summary = view.summary}
  {@const check = summary.tenseCheck && { ...summary.tenseCheck, ...checkResult(summary.tenseCheck.key, summary.tenseCheck.passed, summary.correct) }}
  {@const opened = summary.lesson?.opened}
  {@const taught = summary.lesson && lessonResult(summary.correct, summary.rounds, (opened && TENSE_TEXTS[opened]?.name) || null)}
  {@const said = check || taught}
  {@const ring = accuracyRing(summary.rounds, summary.accuracy)}
  {@const time = sessionMinutes(summary.minutes)}
  {@const spokenOnly = onlySpoken(summary)}
  {@const aloud = `Has dicho ${plural(summary.spoken, "frase", "frases")} en voz alta`}
  <!-- Session summary. Never taller than the window (less the
    layout's padding above and below), so that "Otra" and "Inicio" are always
    in view. When there is a lot to list, this is what gives way, in order:
    the ring shrinks; then the summary packs itself tight (`data-tight`: the
    spacing of a short window, and the ring beside the three figures); and
    what is still too much scrolls inside the card, whose lower edge fades
    out for as long as something is below it. -->
  <div
    class="@container mx-auto flex max-h-[calc(100dvh-var(--pad-t)-var(--pad-b))] max-w-2xl flex-col items-center gap-6 short:gap-3"
    data-tight={summaryTight ? "" : undefined}
  >
    <!-- the empty one keeps the title in the middle -->
    <div class="flex w-full shrink-0 items-start gap-3">
      <span class="w-11 shrink-0"></span>
      <h1 class="anim-pop min-w-0 flex-1 text-center text-4xl font-extrabold short:text-3xl max-sm:text-2xl">
        {said?.title.es ?? "¡Sesión completada! 🎊"}<En text={said?.title.en ?? "Session complete!"} />
      </h1>
      <EnglishButton />
    </div>

    <!-- A box that scrolls must take the keyboard's focus, or only a mouse
      wheel reaches what is below: the arrow keys scroll what has the focus. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      bind:this={summaryCard}
      class="card flex min-h-0 w-full flex-col items-center gap-6 overflow-y-auto overflow-x-hidden p-8 short:gap-3 short:p-5 phone:p-4"
      class:more-below={summaryFit.moreBelow}
      role={summaryFit.scrolls ? "group" : undefined}
      aria-label={summaryFit.scrolls ? "Resumen de la sesión" : undefined}
      tabindex={summaryFit.scrolls ? 0 : undefined}
    >
      <!-- No box of its own until the summary is packed tight: the ring and
        the figures are the card's own rows, and the ring is the one row
        that shrinks (its drawing stays round and centred in a flatter box).
        A phone is too narrow for the ring beside the figures, and so is a
        small window beside the nav. -->
      <div class="contents @lg:tight:flex @lg:tight:w-full @lg:tight:shrink-0 @lg:tight:items-center @lg:tight:gap-4">
        <svg
          class="h-45 min-h-28 w-45 shrink short:h-30 short:w-30 @lg:tight:shrink-0"
          viewBox="0 0 120 120"
          role="img"
          aria-label={spokenOnly ? aloud : ring.fill === null ? "Precisión: sin respuestas" : `Precisión ${ring.label}`}
        >
          <circle cx="60" cy="60" r="50" fill="none" stroke="rgba(255,255,255,0.08)" stroke-width="12" />
          <!-- no arc at all without an answer: a zero-length one still draws its round cap -->
          {#if spokenOnly || ring.fill !== null}
            <circle
              class="anim-ring"
              cx="60"
              cy="60"
              r="50"
              fill="none"
              stroke={accuracyColor(spokenOnly ? 1 : summary.accuracy)}
              stroke-width="12"
              stroke-linecap="round"
              stroke-dasharray="{((ring.fill ?? 1) * 2 * Math.PI * 50).toFixed(1)} 999"
              transform="rotate(-90 60 60)"
            />
          {/if}
          <text x="60" y="66" text-anchor="middle" font-size="28" font-weight="800" fill="#fff">{spokenOnly ? summary.spoken : ring.label}</text>
          <text x="60" y="84" text-anchor="middle" font-size="10" fill="rgba(255,255,255,0.5)">{spokenOnly ? "en voz alta" : "precisión"}</text>
          {#if english.shown}
            <text class="fill-tubo-500" x="60" y="95" text-anchor="middle" font-size="9" lang="en">{spokenOnly ? "aloud" : "accuracy"}</text>
          {/if}
        </svg>

        <div class="grid w-full shrink-0 grid-cols-3 gap-3 text-center @lg:tight:w-auto @lg:tight:min-w-0 @lg:tight:flex-1 phone:gap-2 @max-lg:gap-2">
          <div class="rounded-2xl bg-white/5 p-4 short:p-2.5 phone:px-1 phone:py-2.5 @max-lg:px-1">
            <p class="whitespace-nowrap text-3xl font-black text-grape-400 phone:text-xl @max-lg:text-xl">⚡ {summary.xp}</p>
            <p class="text-sm text-white/50">XP ganada<En text="XP earned" small /></p>
          </div>
          <div class="rounded-2xl bg-white/5 p-4 short:p-2.5 phone:px-1 phone:py-2.5 @max-lg:px-1">
            <p class="whitespace-nowrap text-3xl font-black text-orange-400 phone:text-xl @max-lg:text-xl">🔥 {summary.bestCombo}</p>
            <p class="text-sm text-white/50">mejor combo<En text="most in a row" small /></p>
          </div>
          <div class="rounded-2xl bg-white/5 p-4 short:p-2.5 phone:px-1 phone:py-2.5 @max-lg:px-1">
            <p class="whitespace-nowrap text-3xl font-black text-tubo-500 phone:text-xl @max-lg:text-xl">⏱ {time.count}</p>
            <p class="text-sm text-white/50">{time.unit.es}<En text={time.unit.en} small /></p>
          </div>
        </div>
      </div>

      {#if said}
        <p class="w-full shrink-0 text-lg"><English text={said.text} class="text-white/80" /></p>
      {/if}

      {#if summary.spoken > 0}
        <p class="shrink-0 text-center text-lg font-bold text-white/70">
          🎙️ {aloud}<En text={`You have said ${plural(summary.spoken, "sentence", "sentences")} aloud`} />
        </p>
      {/if}

      {#if summary.newWords.length > 0}
        <div class="w-full shrink-0">
          <p class="mb-2 text-center text-lg font-bold text-white/70">Nuevas en tu colección ✨<En text="New in your collection" /></p>
          <div class="flex flex-wrap justify-center gap-2">
            {#each summary.newWords as w (w)}
              <span class="anim-pop rounded-full bg-tubo-500/20 px-4 py-1.5 text-lg font-bold text-tubo-500">{w}</span>
            {/each}
          </div>
        </div>
      {/if}

      <!-- what has come back right on a second day, and what that is good for -->
      {#if summary.stuck.length > 0}
        <div class="w-full shrink-0 text-center">
          <p class="mb-2 text-lg font-bold text-white/70">
            {summary.stuck.length === 1 ? "Se te ha quedado" : "Se te han quedado"} 🧠
            <En
              text={summary.stuck.length === 1
                ? "This has stuck: you got it right again on another day."
                : "These have stuck: you got them right again on another day."}
            />
          </p>
          <div class="flex flex-wrap justify-center gap-2">
            {#each summary.stuck as w (w)}
              <span class="anim-pop rounded-full bg-lime-500/20 px-4 py-1.5 text-lg font-bold text-lime-500 short:px-3 short:py-1 short:text-base">{w}</span>
            {/each}
          </div>
          {#if summary.situations.length > 0}
            <p class="mt-4 text-lg font-bold text-white/70 short:mt-2">Ahora tienes las palabras para…<En text="You now have the words to…" /></p>
            <ul class="mt-2 flex flex-wrap justify-center gap-2">
              {#each summary.situations as situation (situation.es)}
                <li class="anim-pop rounded-2xl bg-lime-500/20 px-4 py-1.5 text-lg font-bold text-lime-500 short:px-3 short:py-1 short:text-base">
                  ✓ {situation.es}<En text={situation.en} small />
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/if}

      {#if summary.levelUp}
        <div class="anim-pop shrink-0 rounded-3xl bg-gradient-to-r from-mango-500 to-amber-500 px-8 py-4 text-center text-night-900 shadow-xl shadow-mango-500/30 short:py-2.5">
          <p class="text-2xl font-black">🎉 ¡Nivel {summary.levelUp.level}!</p>
          <p class="text-lg font-bold">{summary.levelUp.name.es}<En text={`Level ${summary.levelUp.level}: ${summary.levelUp.name.en}`} plain /></p>
        </div>
        {#if summary.levelUp.gift}
          <div class="w-full shrink-0">
            <GiftCard gift={summary.levelUp.gift} compact />
          </div>
        {/if}
      {/if}

      <!-- The ones a round gave (already toasted) and the ones the finish
        gave. A line each: a perfect first session earns three at once. -->
      {#if badges.length > 0}
        <ul class="flex w-full shrink-0 flex-col items-center gap-2">
          {#each badges as b (b.id)}
            <li class="anim-pop flex max-w-full items-center gap-2.5 rounded-2xl border border-mango-500/50 bg-mango-500/10 px-5 py-2 leading-6 short:py-1.5">
              <span class="anim-sparkle text-xl leading-6" aria-hidden="true">🏅</span>
              <p class="min-w-0">
                <span class="font-extrabold text-mango-500">{b.name.es}</span>
                <span class="text-sm text-white/60">· {b.description.es}</span>
                <En text={`${b.name.en} · ${b.description.en}`} small />
              </p>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <div class="flex w-full shrink-0 gap-3">
      <!-- a tense that is open needs no other check, nor a lesson that went
        well another round: on to playing with it -->
      <button
        class="pressable flex-1 rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-3 py-4 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 short:py-3"
        onclick={() => {
          sfx.click();
          if (taught?.readAgain) go(`/grammar/lesson?id=${encodeURIComponent(taken ?? "")}`);
          else if (taught || check?.passed) go("/play");
          else onAgain();
        }}
      >
        {taught?.readAgain ? "📖 Leer otra vez" : taught || check?.passed ? "🎮 Jugar" : check ? "🔁 Probar otra vez" : "🔁 Otra"}
        <En text={taught?.readAgain ? "Read it again" : taught || check?.passed ? "Play" : check ? "Try again" : "Another one"} plain small />
      </button>
      <button
        class="pressable flex-1 rounded-3xl bg-white/10 px-3 py-4 text-xl font-extrabold hover:bg-white/20 short:py-3"
        onclick={() => {
          sfx.click();
          go(home.href);
        }}
      >
        {home.label}<En text={home.en} plain small />
      </button>
    </div>
  </div>
{/if}

<!-- Feedback pill: centred on the page column, not the window, and keyed so
  that each one pops in. In a low window, and on a phone, it is at the top:
  the foot of the screen has the buttons of the next round by then. It sits
  outside the phases so the last answer's pill gets its time over the summary. -->
{#if view.flash}
  {#key view.flash.seq}
    <div class="pointer-events-none fixed bottom-[calc(2.5rem+var(--bottom))] left-[var(--nav-w)] right-0 z-50 flex justify-center px-4 short:bottom-auto short:top-[calc(0.5rem+env(safe-area-inset-top,0px))] phone:bottom-auto phone:top-[calc(0.5rem+env(safe-area-inset-top,0px))]">
      <div
        class="anim-pop max-w-xl text-balance break-words px-6 py-3 text-center font-black shadow-2xl
          {pillShape(view.flash.text)} bg-lime-500 text-night-900"
        role="status"
      >
        {view.flash.text}
      </div>
    </div>
  {/key}
{/if}

<style>
  /* a ring round the whole round would say nothing: focus is put here only
     to take it off the ✕ */
  .round-box:focus {
    outline: none;
  }
</style>
