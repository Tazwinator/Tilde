<script lang="ts">
  import { onMount, tick } from "svelte";
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import { closesOnBack } from "$lib/back";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import LeaveQuestion from "$lib/components/LeaveQuestion.svelte";
  import PaceButton from "$lib/components/PaceButton.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import type { Bilingual, Pace, Story, StoryDone, WordHit } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { reportError } from "$lib/errors.svelte";
  import { createReadAloud } from "$lib/readAloud";
  import { onTouch } from "$lib/screen";
  import { sfx } from "$lib/sfx";
  import { startClip } from "$lib/speaker";
  import { createStopwatch, marksNewWords, numbered, spoken, type NumberedPiece } from "$lib/stories";
  import StoryQuestions from "./StoryQuestions.svelte";
  import StorySummary from "./StorySummary.svelte";
  import WordPanel from "./WordPanel.svelte";

  let { id, onAgain }: { id: string; onAgain: () => void } = $props();

  let story = $state<Story | null>(null);
  let definitionLang = $state("en");
  let pace = $state<Pace>("normal");
  let done = $state<StoryDone | null>(null);

  // of the title, the instructions and the bar above them
  ownEnglish();
  /** the sentences whose English is showing, by number */
  let english = $state<Record<number, boolean>>({});
  /** the word on the panel */
  let picked = $state<NumberedPiece | null>(null);
  let panelHeight = $state(0);
  /** the word that Tab leads to; the arrow keys move on from there */
  let tabStop = $state(0);
  /** the sentence being read aloud */
  let heard = $state<number | null>(null);

  let wordEls: HTMLElement[] = $state([]);
  let sentenceEls: HTMLElement[] = $state([]);
  let englishEls: HTMLElement[] = $state([]);

  const HELP: Bilingual = {
    es: "Toca una palabra para ver qué significa. Toca EN para ver la frase en inglés.",
    en: "Tap a word to see what it means. Tap EN to see the sentence in English.",
  };

  const text = $derived(story ? numbered(story.paragraphs) : []);
  const words = $derived(new Map(story?.words.map((w) => [w.wordId, w])));
  const pickedWord = $derived(picked?.wordId == null ? undefined : words.get(picked.wordId));
  /** how much of the screen's foot the panel takes, and a little air */
  const coveredBelow = $derived((picked ? panelHeight : 0) + 24);
  // as it was on opening: a story where one adds words must not change its looks
  const marking = $derived(story !== null && marksNewWords(story.info));

  const watch = createStopwatch(() => performance.now());
  let reader: ReturnType<typeof createReadAloud> | null = null;

  onMount(() => {
    void load();
    const onVisibility = () => (document.hidden ? watch.pause() : watch.run());
    onVisibility();
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      hush();
    };
  });

  async function load() {
    try {
      const [s, settings] = await Promise.all([api.story(id), api.getSettings()]);
      definitionLang = settings.definitionLang;
      pace = settings.speechPace;
      story = s;
      reader = createReadAloud(
        s.paragraphs.flat().map((sentence) => spoken(sentence.es)),
        {
          tts: (t) => api.ttsAudio(t),
          start: startClip,
          pause: () => new Promise((resolve) => setTimeout(resolve, 350)),
          onChange: follow,
        },
      );
    } catch (e) {
      // a link to a story that isn't there any more
      reportError(e);
      void goto("/stories", { replaceState: true });
    }
  }

  /** No sound of this page goes on, or is still to come. */
  function hush() {
    reader?.stop();
    stopAudio();
  }

  function follow(sentence: number | null) {
    heard = sentence;
    if (sentence === null) return;
    const el = sentenceEls[sentence];
    if (!el) return;
    const { top, bottom } = el.getBoundingClientRect();
    // the bar with the button covers the top, and on a phone the nav the foot
    if (top < 80 || bottom > window.innerHeight - 80 - coveredBelow) el.scrollIntoView({ block: "center", behavior: "smooth" });
  }

  function listen() {
    sfx.click();
    if (heard !== null) return hush();
    stopAudio();
    void reader?.play();
  }

  function hearSentence(n: number) {
    stopAudio();
    void reader?.one(n);
  }

  function hearWord(word: WordHit) {
    hush();
    playRoundAudio(null, word.lemma);
  }

  function pick(piece: NumberedPiece) {
    if (piece.n === null) return;
    sfx.click();
    // who looks a word up has stopped listening; "Escuchar" goes on from here
    hush();
    tabStop = piece.n;
    picked = picked?.n === piece.n ? null : piece;
  }

  // With a finger, Back closes the panel: there is no Esc.
  $effect(() => {
    if (picked && onTouch()) return closesOnBack(() => (picked = null));
  });

  // The word stays in sight above its panel, once it is known how tall that is.
  $effect(() => {
    if (picked?.n == null || panelHeight === 0) return;
    const word = wordEls[picked.n];
    // after its scroll margin, which leaves the room for the panel, is set too
    void tick().then(() => word?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
  });

  async function showEnglish(sentence: number, shown: boolean) {
    english[sentence] = shown;
    if (!shown) return;
    await tick();
    englishEls[sentence]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }

  function onWordKey(e: KeyboardEvent, piece: NumberedPiece) {
    // Alt and the left arrow are the browser's Back
    if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      // held down, the panel would open and close in turn
      if (!e.repeat) pick(piece);
      return;
    }
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    const next = step && piece.n !== null ? wordEls[piece.n + step] : undefined;
    if (!next) return;
    e.preventDefault();
    tabStop = piece.n! + step!;
    next.focus();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape" && picked) picked = null;
  }

  /** What the panel's buttons did to a word shows on the panel, and on its marks in the text. */
  function onWordChange(wordId: number, change: Pick<WordHit, "known" | "inDeck">) {
    const word = story?.words.find((w) => w.wordId === wordId);
    if (word) Object.assign(word, change);
  }

  /** the questions at the end have been begun, and nothing of that is saved yet */
  let answering = $state(false);

  function onAnswer() {
    answering = true;
    picked = null;
  }

  // What the first try told. Told again word for word, Tilde knows that it is
  // the same reading, if it had heard it already (http.ts).
  let reading: { correct: number; ms: number } | null = null;

  async function finish(correct: number) {
    hush();
    picked = null;
    watch.pause();
    if (reading?.correct !== correct) reading = { correct, ms: watch.ms() };
    try {
      done = await api.finishStory(id, correct, reading.ms);
      window.scrollTo(0, 0);
    } catch (e) {
      watch.run();
      throw e;
    }
  }
</script>

<PageTitle is={story?.info.title.es ?? "Historias"} />

<svelte:window onkeydown={onKey} />

<!-- No space in here, nor where it is used, that isn't the story's own: a line
  may not break between a word and its comma. -->
{#snippet pieces(all: NumberedPiece[])}{#each all as piece, i (i)}{#if piece.n === null}{piece.text}{:else}<span
        bind:this={wordEls[piece.n]}
        role="button"
        tabindex={piece.n === tabStop ? 0 : -1}
        class="cursor-pointer scroll-mt-24 lying:scroll-mt-16 rounded-md transition-colors hover:bg-white/15
          {picked?.n === piece.n ? 'bg-tubo-500/35' : ''}
          {marking && !words.get(piece.wordId!)?.inDeck ? 'underline decoration-mango-500/70 decoration-dotted decoration-2 underline-offset-4' : ''}"
        style="scroll-margin-bottom: {coveredBelow}px"
        onclick={() => pick(piece)}
        onkeydown={(e) => onWordKey(e, piece)}>{piece.text}</span
      >{/if}{/each}{/snippet}

<LeaveQuestion midway={answering && !done} title={{ es: "¿Salir de la historia?", en: "Leave the story?" }}>
  Ya has empezado a responder. La historia cuenta como leída cuando pulsas «Terminar», al final de las preguntas.
  <En text="You have begun to answer. The story counts as read when you press «Terminar» (Finish), at the end of the questions." />
</LeaveQuestion>

{#if story && done}
  <StorySummary {done} info={story.info} {onAgain} />
{:else if story}
  <div style="padding-bottom: {picked ? coveredBelow : 0}px">
    <!-- Stays in sight, so that the reading can be stopped from anywhere in the text. -->
    <div class="sticky top-0 z-30 -mx-3 flex items-center justify-between gap-3 rounded-b-3xl bg-night-800/90 px-3 pb-2 pt-[calc(0.5rem+env(safe-area-inset-top,0px))] backdrop-blur">
      <a
        href="/stories"
        class="pressable rounded-2xl bg-white/10 px-4 py-2 text-base font-bold hover:bg-white/20 touch:py-2.5"
        onclick={() => sfx.click()}
      >
        ← Historias<En text="Stories" plain small />
      </a>
      {#if story.audioAvailable}
        <div class="flex items-center gap-3">
          <PaceButton {pace} onSwitched={(to) => (pace = to)} onHear={() => void reader?.renew()} />
          <button
            class="pressable rounded-2xl px-5 py-2 text-base font-extrabold
              {heard === null ? 'bg-gradient-to-r from-tubo-500 to-grape-500 hover:brightness-110' : 'bg-white/15 hover:bg-white/25'}"
            onclick={listen}
          >
            {heard === null ? "🔊 Escuchar" : "⏹ Parar"}<En text={heard === null ? "Listen" : "Stop"} plain small />
          </button>
        </div>
      {/if}
    </div>

    <header class="mt-4">
      <h1 class="text-3xl font-extrabold">{story.info.title.es}<En text={story.info.title.en} /></h1>
      <div class="mt-2 flex items-start gap-3">
        <p class="min-w-0 flex-1 text-base"><English text={HELP} class="text-white/60" /></p>
        <EnglishButton />
      </div>
    </header>

    <article class="card mt-5 flex flex-col gap-4 p-5 text-xl leading-9 sm:p-7 sm:text-2xl sm:leading-10" lang="es">
      {#each text as sentences, p (p)}
        <p>
          {#each sentences as sentence (sentence.n)}
            <span
              bind:this={sentenceEls[sentence.n]}
              class="rounded-lg box-decoration-clone transition-colors {heard === sentence.n ? 'bg-grape-500/40' : ''}"
              >{@render pieces(sentence.start)}<span class="whitespace-nowrap"
                >{@render pieces(sentence.end)}&nbsp;<EnglishButton
                  small
                  bind:shown={() => english[sentence.n] ?? false, (v) => void showEnglish(sentence.n, v)}
                /></span
              ></span
            >
            {#if english[sentence.n]}
              <span
                bind:this={englishEls[sentence.n]}
                style="scroll-margin-bottom: {coveredBelow}px"
                class="mb-2 flex items-start gap-2 text-base leading-6 text-tubo-500/90 sm:text-lg sm:leading-7">
                <span class="min-w-0" lang="en">{sentence.en}</span>
                {#if story.audioAvailable}
                  <button
                    class="pressable relative min-h-0 shrink-0 rounded-full bg-white/10 px-3 py-0.5 text-sm after:absolute after:-inset-2.5 hover:bg-white/20"
                    aria-label={`Escuchar «${sentence.es}»`}
                    onclick={() => hearSentence(sentence.n)}
                  >
                    🔊
                  </button>
                {/if}
              </span>
            {/if}
          {/each}
        </p>
      {/each}
    </article>

    <StoryQuestions questions={story.questions} onPick={onAnswer} onFinish={finish} />
  </div>

  {#if picked && pickedWord}
    <WordPanel
      word={pickedWord}
      piece={picked}
      {definitionLang}
      audioAvailable={story.audioAvailable}
      bind:height={panelHeight}
      onHear={() => hearWord(pickedWord)}
      onChange={(change) => onWordChange(pickedWord.wordId, change)}
      onClose={() => (picked = null)}
    />
  {/if}
{/if}
