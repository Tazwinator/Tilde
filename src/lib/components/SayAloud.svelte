<script lang="ts">
  import { onDestroy } from "svelte";
  import { api } from "$lib/api";
  import { playInTurn, playRoundAudio, stopAudio } from "$lib/audio";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import Understood from "$lib/components/Understood.svelte";
  import type { Bilingual } from "$lib/contract";
  import { activates, optionFromKey, typingInto } from "$lib/keys";
  import { openMic, readRecording, readVoice, type Clip } from "$lib/mic";
  import { createRecorder, initialRecorderView, type MicProblem, type RecorderView } from "$lib/recorder";
  import type { Listened } from "$lib/said";
  import { bars } from "$lib/voice";

  // Say a text aloud, then hear Tilde and yourself, one after the other, and
  // see which words Tilde understood, if it can listen. The player is the only
  // judge: nothing is marked, and the recording is gone with this component.
  // The text itself is shown by whoever uses this.
  let {
    text,
    audioBase64 = null,
    interrupted = false,
    doneLabel = { es: "Seguir", en: "Continue" },
    leaveLabel,
    onDone,
    onLeave,
  }: {
    text: string;
    /** Tilde's voice, if it is there already */
    audioBase64?: string | null;
    /** a dialog is over it: nothing records or plays under it */
    interrupted?: boolean;
    doneLabel?: Bilingual;
    leaveLabel: Bilingual;
    onDone: () => void;
    /** without having said anything */
    onLeave: () => void;
  } = $props();

  const INTRO: Bilingual = {
    es: "Di la frase en voz alta. Después oyes a Tilde, y luego te oyes a ti.",
    en: "Say the sentence aloud. Then you hear Tilde, and after that yourself.",
  };
  const INTRO_HEARD: Bilingual = {
    es: "Di la frase en voz alta. Después oyes a Tilde, te oyes a ti y ves qué palabras he entendido. La grabación no se guarda.",
    en: "Say the sentence aloud. Then you hear Tilde, hear yourself, and see which words I understood. The recording isn't kept.",
  };
  const NO_MARKS: Bilingual = {
    es: "¿Suena parecido? Aquí no hay notas, y la grabación no se guarda.",
    en: "Does it sound alike? There are no marks here, and the recording isn't kept.",
  };
  const PROBLEMS: Record<MicProblem, Bilingual> = {
    denied: {
      es: "El navegador no me deja usar el micrófono. Puedes cambiarlo junto a la dirección de la página.",
      en: "The browser isn't letting me use the microphone. You can change that next to the page's address.",
    },
    missing: { es: "No encuentro ningún micrófono.", en: "I can't find a microphone." },
    busy: {
      es: "Otro programa está usando el micrófono. Ciérralo y prueba otra vez.",
      en: "Another program is using the microphone. Close it and try again.",
    },
    silent: {
      es: "No he oído nada. ¿Está bien el micrófono? Prueba otra vez.",
      en: "I didn't hear anything. Is the microphone all right? Try again.",
    },
    failed: { es: "La grabación no ha salido bien. Prueba otra vez.", en: "The recording didn't come out well. Try again." },
  };

  let voice = $state.raw<Clip | null>(null);
  let playing = $state<"tilde" | "own" | null>(null);
  let panel = $state<HTMLDivElement>();
  let left = false;

  // Fetched while the player reads. Without it (the voice failed) they still
  // hear themselves.
  const voiceReady = loadVoice();
  async function loadVoice(): Promise<void> {
    try {
      const base64 = audioBase64 ?? (await api.ttsAudio(text));
      if (base64) voice = await readVoice(base64);
    } catch {
      /* nothing to compare with, then */
    }
  }

  // The recogniser takes seconds to start, so it does while the player reads.
  // Without it, the screen is as it would be if there were none.
  let listens = $state(false);
  void api.wakeHearing().then(
    (can) => (listens = can),
    () => {},
  );

  /** what was understood of the latest recording; undefined if Tilde can't listen at all */
  let words = $state.raw<Listened | undefined>(undefined);
  let recordings = 0;

  async function listenTo(own: Clip): Promise<void> {
    const mine = ++recordings;
    words = listens ? "listening" : undefined;
    if (!listens) return;
    const heard = await api.listenTo(text, own.base64).catch(() => null);
    // they may have said it again meanwhile
    if (mine === recordings) words = heard ?? "failed";
  }

  const view = $state<RecorderView<Clip>>(initialRecorderView());
  const recorder = createRecorder<Clip>(view, {
    open: openMic,
    async read(blob) {
      await voiceReady;
      return readRecording(blob, voice);
    },
    onOwn(own) {
      both();
      void listenTo(own);
    },
    clock: {
      setTimeout: (fn, ms) => setTimeout(fn, ms),
      clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
    },
  });

  const comparing = $derived(view.state === "idle" && view.own !== null);

  /** The two voices, drawn to the same scale: the longer one fills the row. */
  const rows = $derived.by(() => {
    if (!view.own) return [];
    const list = [
      ...(voice ? [{ who: "tilde" as const, name: "Tilde", clip: voice }] : []),
      { who: "own" as const, name: "Tú", clip: view.own },
    ];
    const longest = Math.max(...list.map((r) => r.clip.samples.length));
    return list.map((r) => ({ ...r, bars: bars(r.clip.samples, Math.max(1, Math.round((r.clip.samples.length / longest) * BARS))) }));
  });
  const BARS = 48;

  function play(who: ("tilde" | "own")[]) {
    const clips = rows.filter((r) => who.includes(r.who));
    playInTurn(
      clips.map((r) => r.clip.base64),
      (i) => (playing = i === null ? null : clips[i].who),
    );
  }

  const both = () => play(["tilde", "own"]);

  function record() {
    // or the microphone would hear it
    stopAudio();
    void recorder.start();
  }

  function goOn() {
    if (left) return;
    left = true;
    stopAudio();
    onDone();
  }

  function leave() {
    if (left) return;
    left = true;
    recorder.cancel();
    stopAudio();
    onLeave();
  }

  function onKey(e: KeyboardEvent) {
    if (typingInto(e) || e.repeat || e.ctrlKey || e.altKey || e.metaKey) return;
    if (!comparing) {
      if (!activates(e)) return;
      e.preventDefault();
      if (view.state === "recording") void recorder.stop();
      else record();
      return;
    }
    if (activates(e)) {
      e.preventDefault();
      // Space plays it again, as in every round that is heard
      if (e.key === "Enter") goOn();
      else both();
      return;
    }
    const option = optionFromKey(e.key, rows.length + 1);
    if (option === null) return;
    if (option < rows.length) play([rows[option].who]);
    else record();
  }

  // The button that had the focus has made way for others.
  $effect(() => {
    if (comparing) panel?.focus({ preventScroll: true });
  });

  $effect(() => {
    if (!interrupted) return;
    recorder.cancel();
    stopAudio();
  });

  // Another app or tab is in front, or the phone is locked: the microphone
  // isn't left on behind it.
  function onVisibility() {
    if (document.hidden && view.state === "recording") recorder.cancel();
  }

  onDestroy(() => {
    recorder.cancel();
    stopAudio();
  });
</script>

<svelte:window onkeydown={onKey} />
<svelte:document onvisibilitychange={onVisibility} />

<div class="text-center">
  {#if view.problem && view.state === "idle"}
    <div class="mb-5 rounded-2xl border border-mango-500/40 bg-mango-500/10 px-5 py-3" role="status">
      <English text={PROBLEMS[view.problem]} class="text-lg text-white/85" />
    </div>
  {/if}

  {#if comparing}
    <div bind:this={panel} tabindex="-1" class="anim-rise outline-none">
      {#if words !== undefined}
        <div class="mb-3"><Understood {words} /></div>
      {/if}
      <div class="flex flex-col gap-3">
        {#each rows as row, i (row.who)}
          <button
            type="button"
            class="pressable flex w-full items-center gap-3 rounded-2xl border-2 px-4 py-2.5 text-left transition-colors
              {playing === row.who ? 'border-grape-400 bg-grape-500/25' : 'border-white/10 bg-white/5 hover:bg-white/10'}"
            aria-label={row.who === "tilde" ? "Oír a Tilde" : "Oírte a ti"}
            onclick={() => play([row.who])}
          >
            <span class="key-hint text-sm font-black text-white/40" aria-hidden="true">{i + 1}</span>
            <span class="w-12 shrink-0 text-lg font-extrabold">{row.name}</span>
            <svg
              class="h-10 min-w-0 flex-1 {row.who === 'tilde' ? 'text-tubo-500' : 'text-lime-500'} {playing && playing !== row.who ? 'opacity-40' : ''}"
              viewBox="0 0 {BARS} 20"
              preserveAspectRatio="none"
              fill="currentColor"
              aria-hidden="true"
            >
              {#each row.bars as height, x (x)}
                {@const h = Math.max(0.8, height * 20)}
                <rect x={x + 0.15} y={10 - h / 2} width="0.7" height={h} />
              {/each}
            </svg>
          </button>
        {/each}
      </div>

      <div class="mt-3 flex gap-3">
        {#if rows.length > 1}
          <button type="button" class="pressable flex-1 rounded-2xl bg-white/10 px-3 py-2.5 text-lg font-bold hover:bg-white/20" onclick={both}>
            🔁 Los dos <span class="key-hint text-sm text-white/40">(Espacio)</span><En text="Both" plain small />
          </button>
        {/if}
        <button type="button" class="pressable flex-1 rounded-2xl bg-white/10 px-3 py-2.5 text-lg font-bold hover:bg-white/20" onclick={record}>
          🎙️ Otra vez <span class="key-hint text-sm text-white/40">({rows.length + 1})</span><En text="Again" plain small />
        </button>
      </div>

      {#if words === undefined || words === "failed"}
        <div class="mt-4"><English text={NO_MARKS} class="text-base text-white/60" /></div>
      {/if}

      <button
        type="button"
        class="pressable mt-4 w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110"
        onclick={goOn}
      >
        {doneLabel.es} <span class="key-hint">(Enter)</span><En text={doneLabel.en} plain small />
      </button>
    </div>
  {:else}
    <!-- one button all along, so that it keeps the focus from start to stop -->
    <button
      type="button"
      class="pressable mx-auto flex h-24 w-24 items-center justify-center rounded-full text-4xl shadow-xl transition-colors hover:brightness-110 disabled:opacity-60
        {view.state === 'recording'
        ? 'anim-recording bg-coral-500 shadow-coral-500/30'
        : 'bg-gradient-to-br from-tubo-500 to-grape-500 shadow-tubo-500/30'}"
      aria-label={view.state === "recording" ? "Parar" : "Grabar"}
      disabled={view.state === "asking" || view.state === "working"}
      onclick={() => (view.state === "recording" ? void recorder.stop() : record())}
    >
      <span aria-hidden="true">{view.state === "recording" ? "⏹" : "🎙️"}</span>
    </button>
    <p class="mt-3 text-lg font-bold" aria-live="polite">
      {#if view.state === "recording"}
        ¡Habla! Toca para parar <span class="key-hint text-white/40">(Espacio)</span><En text="Speak! Tap to stop" />
      {:else if view.state === "asking"}
        Esperando al micrófono…<En text="Waiting for the microphone…" />
      {:else if view.state === "working"}
        Un momento…<En text="One moment…" />
      {:else}
        Toca y habla <span class="key-hint text-white/40">(Espacio)</span><En text="Tap and speak" />
      {/if}
    </p>

    {#if view.state === "idle"}
      <div class="mt-3"><English text={listens ? INTRO_HEARD : INTRO} class="text-base text-white/60" /></div>
      <div class="mt-6 flex flex-wrap justify-center gap-3 phone:mt-4">
        <button
          type="button"
          class="pressable rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20"
          onclick={() => playRoundAudio(voice?.base64 ?? audioBase64, text)}
        >
          🔊 Oírla antes<En text="Hear it first" plain small />
        </button>
        <button type="button" class="pressable rounded-2xl bg-white/5 px-5 py-2.5 text-lg font-bold text-white/60 hover:bg-white/15 hover:text-white" onclick={leave}>
          {leaveLabel.es}<En text={leaveLabel.en} plain small />
        </button>
      </div>
    {/if}
  {/if}
</div>
