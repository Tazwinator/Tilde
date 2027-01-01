<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import { celebrate } from "$lib/celebrate.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import GiftCard from "$lib/components/GiftCard.svelte";
  import SayAloud from "$lib/components/SayAloud.svelte";
  import { confettiCenter } from "$lib/confetti";
  import type { LifeDone, Piece } from "$lib/contract";
  import { reportError } from "$lib/errors.svelte";
  import { activates } from "$lib/keys";
  import { HELPS, lessHelp, shownWith, type Help } from "$lib/life";
  import { canRecord } from "$lib/mic";
  import { sfx } from "$lib/sfx";
  import { createStopwatch } from "$lib/stories";

  // A piece, one line after another, with as much of the text as the player
  // wants. Nobody listens and nobody marks it: they say when they are ready
  // for the next line.
  let {
    piece,
    audio,
    help = $bindable(),
    onLeave,
    onAgain,
  }: {
    piece: Piece;
    /** there is a voice to hear the lines from */
    audio: boolean;
    help: Help;
    onLeave: () => void;
    onAgain: (help: Help) => void;
  } = $props();

  let at = $state(0);
  /** the line's text was looked at, although the help hides it */
  let peeked = $state(false);
  let recording = $state(false);
  let done = $state<LifeDone | null>(null);
  let saving = false;
  let heading = $state<HTMLElement>();

  /** the most help used on the way: that is what this rehearsal was done with */
  let most = $state<Help>(2);
  const line = $derived(piece.lines[at]);
  const last = $derived(at === piece.lines.length - 1);
  const watch = createStopwatch(() => performance.now());

  onMount(() => {
    const onVisibility = () => (document.hidden ? watch.pause() : watch.run());
    onVisibility();
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      stopAudio();
    };
  });

  function to(next: number) {
    stopAudio();
    recording = false;
    peeked = false;
    at = next;
  }

  // What the first try told. Told again word for word, Tilde knows that it is
  // the same rehearsal, if it had heard it already (http.ts).
  let told: { help: Help; ms: number } | null = null;

  async function goOn() {
    if (done || saving) return;
    most = Math.min(most, help) as Help;
    if (!last) return to(at + 1);
    saving = true;
    stopAudio();
    recording = false;
    watch.pause();
    if (told?.help !== most) told = { help: most, ms: watch.ms() };
    try {
      const earned = await api.rehearsedPiece(piece.id, most, told.ms);
      done = earned;
      if (earned.levelUp) sfx.levelUp();
      else sfx.fanfare();
      confettiCenter(earned.levelUp ? 160 : 80);
      celebrate(earned.newBadges);
    } catch (e) {
      watch.run();
      reportError(e);
    } finally {
      saving = false;
    }
  }

  // "Terminar" is gone, and the focus with it
  $effect(() => {
    if (done) heading?.focus({ preventScroll: true });
  });

  function onKey(e: KeyboardEvent) {
    if (done || recording || e.repeat || e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === "ArrowLeft" && at > 0) to(at - 1);
    else if (e.key === "ArrowRight" || activates(e)) {
      e.preventDefault();
      void goOn();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#if done}
  {@const less = lessHelp(most)}
  <div class="mx-auto flex max-w-xl flex-col items-center gap-5 text-center">
    <h1 bind:this={heading} tabindex="-1" class="anim-pop text-3xl font-extrabold outline-none">¡De principio a fin! 👏<En text="From start to finish!" /></h1>
    <EnglishButton />
    <div class="card w-full p-6">
      <p class="text-xl font-bold [overflow-wrap:anywhere]">{piece.title.es}<En text={piece.title.en} /></p>
      <p class="mt-2 text-2xl font-black text-grape-400">⚡ {done.xp} XP</p>
      {#if done.levelUp}
        <p class="mt-2 text-xl font-black text-mango-500">
            🎉 ¡Nivel {done.levelUp.level}! {done.levelUp.name.es}<En text={`Level ${done.levelUp.level}: ${done.levelUp.name.en}`} />
          </p>
        {#if done.levelUp.gift}
          <div class="mt-3"><GiftCard gift={done.levelUp.gift} compact /></div>
        {/if}
      {/if}
    </div>
    {#if less !== null}
      <button
        class="pressable w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-4 py-4 text-xl font-extrabold hover:brightness-110"
        onclick={() => onAgain(less)}
      >
        Otra vez, con menos ayuda
        <span class="block text-base font-semibold text-white/80">{HELPS[less].name.es}</span>
        <En text={`Again, with less help: ${HELPS[less].name.en}`} plain small />
      </button>
    {/if}
    <div class="flex w-full gap-3">
      <button class="pressable flex-1 rounded-3xl bg-white/10 px-3 py-3.5 text-lg font-extrabold hover:bg-white/20" onclick={() => onAgain(most)}>
        Otra vez igual<En text="The same again" plain small />
      </button>
      <button class="pressable flex-1 rounded-3xl bg-white/10 px-3 py-3.5 text-lg font-extrabold hover:bg-white/20" onclick={onLeave}>
        Terminar<En text="Finish" plain small />
      </button>
    </div>
  </div>
{:else}
  <div class="mx-auto flex max-w-xl flex-col gap-4">
    <div class="flex items-center gap-3">
      <button class="pressable rounded-2xl bg-white/10 px-4 py-2 text-base font-bold hover:bg-white/20" aria-label="Dejarlo por ahora" onclick={onLeave}>✕</button>
      <div class="flex min-w-0 flex-1 gap-1" role="progressbar" aria-label="Frases" aria-valuemin={0} aria-valuemax={piece.lines.length} aria-valuenow={at + 1}>
        {#each piece.lines as _, i (i)}
          <span class="h-2 min-w-0 flex-1 rounded-full {i <= at ? 'bg-grape-400' : 'bg-white/10'}"></span>
        {/each}
      </div>
      <EnglishButton />
    </div>

    <div class="grid grid-cols-3 gap-2">
      {#each HELPS as option (option.id)}
        <button
          class="pressable rounded-2xl px-2 py-2 text-center text-sm font-bold leading-tight transition-colors
            {help === option.id ? 'bg-grape-500/40' : 'bg-white/5 text-white/60 hover:bg-white/10'}"
          aria-pressed={help === option.id}
          onclick={() => {
            sfx.click();
            help = option.id;
            peeked = false;
          }}
        >
          <English text={option.name} small />
        </button>
      {/each}
    </div>

    <button
      type="button"
      class="card flex min-h-52 w-full flex-col items-center justify-center gap-3 p-6 text-center phone:min-h-44 phone:p-5"
      aria-label={help === 0 || peeked ? undefined : "Ver la frase"}
      onclick={() => (peeked = !peeked)}
    >
      <span class="block w-full [overflow-wrap:anywhere]" aria-live="polite">
        <span class="block text-3xl font-extrabold leading-snug text-balance phone:text-2xl" lang="es">
          {peeked ? line.say.es : shownWith(help, line.say.es)}
        </span>
        <En text={line.say.en} />
      </span>
      {#if line.act}
        <span class="block"><English text={{ es: `👉 ${line.act.es}`, en: line.act.en }} class="text-lg text-mango-500/90" /></span>
      {/if}
    </button>

    {#if recording}
      <SayAloud text={line.say.es} doneLabel={{ es: "Listo", en: "Done" }} leaveLabel={{ es: "Cerrar", en: "Close" }} onDone={() => (recording = false)} onLeave={() => (recording = false)} />
    {:else}
      <p class="text-center"><English text={HELPS[help].about} class="text-base text-white/60" /></p>
      {#if audio}
        <div class="flex justify-center gap-3">
          <button class="pressable rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 phone:px-4 phone:text-base" onclick={() => playRoundAudio(null, line.say.es)}>
            🔊 Escuchar<En text="Listen" plain small />
          </button>
          {#if canRecord}
            <button
              class="pressable rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 phone:px-4 phone:text-base"
              onclick={() => {
                stopAudio();
                recording = true;
              }}
            >
              🎙️ Grabarme<En text="Record myself" plain small />
            </button>
          {/if}
        </div>
      {/if}
      <div class="flex gap-3">
        <button
          class="pressable rounded-3xl bg-white/10 px-6 py-3.5 text-xl font-extrabold hover:bg-white/20 disabled:opacity-40"
          aria-label="Frase anterior"
          disabled={at === 0}
          onclick={() => to(at - 1)}>←</button
        >
        <button
          class="pressable flex-1 rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold hover:brightness-110"
          onclick={() => void goOn()}
        >
          {last ? "¡Terminar!" : "Siguiente"} <span class="key-hint">(Enter)</span><En text={last ? "Finish!" : "Next"} plain small />
        </button>
      </div>
    {/if}
  </div>
{/if}
