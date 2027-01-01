<script lang="ts">
  import { api, inBrowser } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import { decodeText } from "$lib/decode";
  import { confettiCenter } from "$lib/confetti";
  import { sfx } from "$lib/sfx";
  import type { ImportReport, MinedSentence } from "$lib/contract";

  // The collection comes a page at a time, newest first; `total` is all of it.
  let sentences = $state<MinedSentence[]>([]);
  let total = $state(0);
  let loadingMore = $state(false);
  let report = $state<ImportReport | null>(null);
  let importing = $state(false);
  let fileInput: HTMLInputElement | undefined = $state();

  // counts the times the list started over (an import does that), so that a
  // page asked for before then is not added to the new list
  let restarts = 0;

  async function loadFirst() {
    const list = ++restarts;
    const page = await api.listSentences();
    if (list !== restarts) return;
    sentences = page.sentences;
    total = page.total;
  }

  async function loadMore() {
    const last = sentences.at(-1);
    if (!last || loadingMore) return;
    const list = restarts;
    loadingMore = true;
    try {
      const page = await api.listSentences(last.id);
      if (list !== restarts) return;
      sentences = [...sentences, ...page.sentences];
      total = page.total;
    } finally {
      loadingMore = false;
    }
  }

  $effect(() => {
    void loadFirst();
  });

  async function onFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    importing = true;
    try {
      const text = decodeText(new Uint8Array(await file.arrayBuffer()));
      report = await api.importSrt(file.name, text);
      await loadFirst();
      // a file that added nothing is not a win: no confetti for it
      if (report.sentencesAdded > 0) {
        confettiCenter(130);
        sfx.fanfare();
      }
    } finally {
      importing = false;
      input.value = "";
    }
  }

  // Adding takes a moment (the sentence is matched against the whole
  // dictionary again), so its button is busy meanwhile and a second click
  // sends nothing.
  let adding = $state<number[]>([]);

  async function addToDeck(id: number) {
    if (adding.includes(id)) return;
    adding = [...adding, id];
    try {
      await api.addSentenceToDeck(id);
      // the sound and the tick come once it is saved, never before
      sfx.pop();
      sentences = sentences.map((s) => (s.id === id ? { ...s, inDeck: true } : s));
    } finally {
      adding = adding.filter((other) => other !== id);
    }
  }
</script>

<PageTitle is="Frases" />

<div class="flex flex-col gap-6">
  <EnglishPart>
    <header>
      <a href="/words" class="pressable mb-3 inline-block rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20">← Mis palabras<En text="My words" plain small /></a>
      <div class="flex items-start gap-3">
        <h1 class="min-w-0 flex-1 text-4xl font-extrabold phone:text-3xl">Frases 💬<En text="Sentences" /></h1>
        <span class="mt-1.5"><EnglishButton /></span>
      </div>
      <p class="mt-1 text-lg text-white/60">
        Saca frases de subtítulos y textos reales. El español de verdad, el que se habla en la calle.
        <En text="Take sentences from subtitles and real texts: Spanish as people really speak it." />
      </p>
    </header>

    <!-- Import zone -->
    <section class="card border-dashed p-8 text-center phone:p-5" aria-label="Importar subtítulos">
      <div class="anim-float text-5xl" aria-hidden="true">📥</div>
      <h2 class="mt-2 text-2xl font-extrabold">Importa un archivo<En text="Import a file" /></h2>
      <p class="mt-1 text-lg text-white/60">
        Subtítulos (.srt, .vtt) o texto (.txt).
        {inBrowser ? "Solo lo lee tu propio servidor de Tilde." : "Tilde lo lee en este ordenador."}
        <En
          text={`Subtitles (.srt, .vtt) or a text (.txt). ${inBrowser ? "Only your own Tilde server reads it." : "Tilde reads it on this computer."} New words in it can join your words.`}
        />
      </p>
      <input
        bind:this={fileInput}
        type="file"
        accept=".srt,.vtt,.txt,application/x-subrip,text/vtt,text/plain"
        class="hidden"
        aria-label="Seleccionar archivo de subtítulos"
        onchange={onFile}
      />
      <button
        class="pressable mt-5 rounded-3xl bg-gradient-to-r from-tubo-500 to-grape-500 px-8 py-3.5 text-xl font-extrabold shadow-lg shadow-tubo-500/30 hover:brightness-110"
        disabled={importing}
        onclick={() => fileInput?.click()}
      >
        {importing ? "Procesando…" : "Elegir archivo 📄"}<En text={importing ? "Reading it…" : "Choose a file"} plain small />
      </button>

      {#if report}
        <div class="anim-pop mx-auto mt-6 max-w-lg rounded-3xl bg-white/5 p-5 text-left phone:p-4">
          {#if report.sentencesAdded > 0}
            <p class="text-xl font-extrabold text-lime-500 [overflow-wrap:anywhere]">¡Importado: {report.fileTitle}!<En text="Imported!" /></p>
          {:else if report.sentencesFound === 0}
            <p class="text-xl font-extrabold text-white/70 [overflow-wrap:anywhere]">No hemos encontrado frases en «{report.fileTitle}»<En text="No sentences were found in it" /></p>
            <p class="mt-1 text-base text-white/60">¿Es un archivo de subtítulos (.srt, .vtt) o de texto?<En text="Is it a file of subtitles (.srt, .vtt), or a text?" /></p>
          {:else if report.sentencesRecognised === 0}
            <!-- sentences, but none in words Tilde knows: some other kind of file, or another language -->
            <p class="text-xl font-extrabold text-white/70 [overflow-wrap:anywhere]">«{report.fileTitle}» no parece español<En text="This doesn't look like Spanish" /></p>
            <p class="mt-1 text-base text-white/60">Tilde lee subtítulos (.srt, .vtt) y textos (.txt) en español.<En text="Tilde reads subtitles (.srt, .vtt) and texts (.txt) in Spanish." /></p>
          {:else}
            <p class="text-xl font-extrabold text-white/70 [overflow-wrap:anywhere]">Nada nuevo en «{report.fileTitle}»<En text="Nothing new in it" /></p>
            <p class="mt-1 text-base text-white/60">Ya tenías todas las frases que reconocimos.<En text="You had all the sentences that Tilde recognised already." /></p>
          {/if}
          {#if report.sentencesRecognised > 0}
            <div class="mt-3 grid grid-cols-3 gap-3 text-center phone:gap-2">
              <div class="rounded-2xl bg-white/5 p-3 phone:px-1">
                <p class="text-2xl font-black phone:text-xl">{report.sentencesFound}</p>
                <p class="text-sm text-white/50">frases vistas<En text="sentences seen" small /></p>
              </div>
              <div class="rounded-2xl bg-white/5 p-3 phone:px-1">
                <p class="text-2xl font-black text-tubo-500 phone:text-xl">{report.sentencesAdded}</p>
                <p class="text-sm text-white/50">añadidas<En text="added" small /></p>
              </div>
              <div class="rounded-2xl bg-white/5 p-3 phone:px-1">
                <p class="text-2xl font-black text-lime-500 phone:text-xl">{report.wordsMatched}</p>
                <p class="text-sm text-white/50">palabras<En text="words recognised" small /></p>
              </div>
            </div>
          {/if}
          {#if report.topWords.length > 0}
            <p class="mt-4 text-base font-bold text-white/60">Las palabras que más aparecen:<En text="The words that come up most:" /></p>
            <div class="mt-2 flex flex-wrap gap-2">
              {#each report.topWords as w (w.wordId)}
                <span class="rounded-full bg-lime-500/15 px-3 py-1 text-base font-bold text-lime-500">{w.lemma}</span>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </section>
  </EnglishPart>

  <EnglishPart>
    <!-- Mined sentences -->
    <section aria-label="Frases minadas">
      <div class="mb-3 flex items-start gap-3">
        <h2 class="min-w-0 flex-1 text-2xl font-extrabold">
          Tu colección <span class="text-lg font-semibold text-white/50">({total})</span><En text="Your collection" />
        </h2>
        <EnglishButton />
      </div>
      {#if sentences.length === 0}
        <div class="card p-8 text-center">
          <p class="text-4xl" aria-hidden="true">💬</p>
          <p class="mt-2 text-lg text-white/60">Aún no hay frases. ¡Importa tus primeros subtítulos arriba!<En text="No sentences yet. Import your first subtitles above!" /></p>
        </div>
      {/if}
      <div class="flex flex-col gap-3">
        {#each sentences as s (s.id)}
          <!-- on a phone the sentence has the row to itself, and its button the next -->
          <div class="card flex items-center gap-3 p-4 max-sm:flex-wrap">
            <button
              class="pressable flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-white/10 text-lg hover:bg-white/20"
              aria-label="Escuchar frase"
              onclick={() => void api.speak(s.es)}
            >
              🔊
            </button>
            <div class="min-w-0 flex-1 max-sm:w-[calc(100%-3.5rem)] max-sm:flex-none">
              <p class="text-lg font-semibold leading-snug [overflow-wrap:anywhere]">{s.es}</p>
              <span class="mt-1 inline-block max-w-full truncate rounded-full bg-white/10 px-2.5 py-0.5 align-top text-xs font-bold text-white/50" title={s.source}>{s.source}</span>
            </div>
            {#if s.inDeck}
              <span class="rounded-full bg-lime-500/20 px-3.5 py-1.5 text-sm font-extrabold text-lime-500 max-sm:ml-14">✓ en tus palabras<En text="in your words" plain small /></span>
            {:else}
              <button
                class="pressable rounded-full bg-grape-500 px-3.5 py-1.5 text-sm font-extrabold hover:brightness-110 disabled:opacity-60 max-sm:ml-14 phone:py-2.5"
                disabled={adding.includes(s.id)}
                onclick={() => addToDeck(s.id)}
              >
                + Añadir a tus palabras<En text="add its words to yours" plain small />
              </button>
            {/if}
          </div>
        {/each}
      </div>
      {#if sentences.length < total}
        <button
          class="pressable mx-auto mt-4 block rounded-full bg-white/10 px-6 py-2.5 text-base font-bold hover:bg-white/20"
          disabled={loadingMore}
          onclick={loadMore}
        >
          Ver más <span class="text-white/50">(quedan {total - sentences.length})</span><En text={`Show more (${total - sentences.length} left)`} plain small />
        </button>
      {/if}
    </section>
  </EnglishPart>
</div>
