<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import type { Bilingual, LessonInfo, TenseInfo, TenseList } from "$lib/contract";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import { isReadable, lessonState, lessonWaitingFor, type LessonState } from "$lib/lessons";
  import { sfx } from "$lib/sfx";
  import { TENSE_TEXTS, tenseState, waitingFor, type TenseState } from "$lib/tenses";

  let list = $state<TenseList | null>(null);
  let lessons = $state<LessonInfo[]>([]);
  /** whose English is showing: a lesson's id, a tense's key, or the id of a section */
  let english = $state<Record<string, boolean>>({});
  let busy = $state(false);

  const LESSONS: Bilingual = {
    es: "Una lección es corta: se lee en un minuto o dos y tiene diez preguntas. Después vuelve en tus sesiones, para no olvidarla.",
    en: "A lesson is short: you can read it in a minute or two, and it has ten questions. After that it comes back in your sessions, so that it isn't forgotten.",
  };
  const TENSES: Bilingual = {
    es: "Los verbos cambian con el tiempo: hoy hablo, ayer hablé. Aquí se abren uno a uno. Las frases y los juegos solo usan los que tienes abiertos.",
    en: "Verbs change with time: today I speak, yesterday I spoke. Here they open one at a time. The sentences and the games only use the ones you have open.",
  };

  const STATE: Record<TenseState, { label: string; chip: string; emoji: string }> = {
    open: { label: "Abierto", chip: "bg-lime-500/20 text-lime-500", emoji: "🔓" },
    next: { label: "El siguiente", chip: "bg-grape-500/25 text-grape-400", emoji: "👉" },
    later: { label: "Más tarde", chip: "bg-white/10 text-white/60", emoji: "🔒" },
  };

  const LESSON_STATE: Record<LessonState, { label: string; chip: string; emoji: string }> = {
    done: { label: "Hecha", chip: "bg-lime-500/20 text-lime-500", emoji: "✅" },
    next: { label: "La siguiente", chip: "bg-grape-500/25 text-grape-400", emoji: "👉" },
    later: { label: "Más tarde", chip: "bg-white/10 text-white/60", emoji: "🔒" },
  };

  $effect(() => {
    void Promise.all([api.listTenses(), api.listLessons()]).then(([t, l]) => ([list, lessons] = [t, l]));
  });

  function read(lesson: LessonInfo) {
    sfx.click();
    void goto(`/grammar/lesson?id=${encodeURIComponent(lesson.id)}`);
  }

  async function setOpen(tense: TenseInfo, open: boolean) {
    if (busy) return;
    busy = true;
    sfx.click();
    try {
      list = await api.openTense(tense.key, open);
    } finally {
      busy = false;
    }
  }

  function check(tense: TenseInfo) {
    sfx.click();
    void goto(`/play?tense=${encodeURIComponent(tense.key)}`);
  }
</script>

{#snippet text(t: Bilingual, key: string, look: string)}
  <p class={look}>{t.es}</p>
  {#if english[key]}
    <p class="mt-0.5 text-base text-tubo-500/90" lang="en">{t.en}</p>
  {/if}
{/snippet}

<!-- `id` is its heading's -->
{#snippet sectionTop(id: string, title: string, about: Bilingual)}
  <header class="flex items-start gap-4">
    <div class="min-w-0 flex-1">
      <h2 {id} class="text-2xl font-extrabold">{title}</h2>
      <div class="mt-1">{@render text(about, id, "text-lg text-white/70")}</div>
    </div>
    <EnglishButton bind:shown={() => english[id] ?? false, (v) => (english[id] = v)} />
  </header>
{/snippet}

{#if list}
  <div class="flex flex-col gap-6">
    <h1 class="text-3xl font-extrabold">Gramática 🧩</h1>

    <section class="flex flex-col gap-4" aria-labelledby="lessons">
      {@render sectionTop("lessons", "Lecciones", LESSONS)}
      <ol class="flex flex-col gap-4">
        {#each lessons as lesson (lesson.id)}
          {@const state = lessonState(lessons, lesson)}
          {@const look = LESSON_STATE[state]}
          {@const ready = state === "next" && isReadable(lesson)}
          <li class="card p-5" aria-label={lesson.title.es}>
            <div class="flex items-start gap-3">
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                  <h3 class="text-xl font-extrabold {state === 'later' ? 'text-white/70' : ''}">{lesson.title.es}</h3>
                  <span class="whitespace-nowrap rounded-full px-3 py-0.5 text-sm font-bold {look.chip}">
                    <span aria-hidden="true">{look.emoji}</span>
                    {look.label}
                  </span>
                </div>
                {#if english[lesson.id]}
                  <p class="text-base text-tubo-500/90" lang="en">{lesson.title.en}</p>
                {/if}
              </div>
              <EnglishButton bind:shown={() => english[lesson.id] ?? false, (v) => (english[lesson.id] = v)} />
            </div>
            {#if !lesson.finished}
              <div class="mt-2">{@render text(lessonWaitingFor(lessons, lesson), lesson.id, "text-base text-white/60")}</div>
            {/if}
            <button
              class="pressable mt-3 w-full rounded-2xl px-5 py-2.5 text-lg font-extrabold
                {ready ? 'bg-gradient-to-r from-grape-500 to-fuchsia-500 hover:brightness-110' : 'bg-white/10 hover:bg-white/20'}"
              onclick={() => read(lesson)}
            >
              {#if lesson.finished}
                Leer otra vez{english[lesson.id] ? " (read it again)" : ""}
              {:else if ready}
                Empezar{english[lesson.id] ? " (start)" : ""}
              {:else}
                Abrir de todos modos{english[lesson.id] ? " (open it anyway)" : ""}
              {/if}
            </button>
          </li>
        {/each}
      </ol>
    </section>

    <section class="flex flex-col gap-4" aria-labelledby="tenses">
      {@render sectionTop("tenses", "Tiempos verbales", TENSES)}
      <ol class="flex flex-col gap-4">
        {#each list.tenses as tense (tense.key)}
          {@const texts = TENSE_TEXTS[tense.key]}
          {@const state = tenseState(list, tense)}
          {@const look = STATE[state]}
          {@const lesson = lessons.find((l) => l.opens === tense.key)}
          <li class="card p-5" aria-label={texts.name.es}>
            <div class="flex items-start gap-3">
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                  <h3 class="text-xl font-extrabold {state === 'later' ? 'text-white/70' : ''}">{texts.name.es}</h3>
                  <span class="whitespace-nowrap rounded-full px-3 py-0.5 text-sm font-bold {look.chip}">
                    <span aria-hidden="true">{look.emoji}</span>
                    {look.label}
                  </span>
                </div>
                {#if english[tense.key]}
                  <p class="text-base text-tubo-500/90" lang="en">{texts.name.en}</p>
                {/if}
              </div>
              <EnglishButton bind:shown={() => english[tense.key] ?? false, (v) => (english[tense.key] = v)} />
            </div>

            <div class="mt-2">{@render text(texts.use, tense.key, "text-lg text-white/80")}</div>
            <div class="mt-2 border-l-4 border-grape-400/50 pl-3">
              {@render text(texts.example, tense.key, "text-lg font-bold")}
            </div>

            {#if !tense.open}
              <div class="mt-3">{@render text(waitingFor(list, tense), tense.key, "text-base text-white/60")}</div>
              {#if lesson}
                <button
                  class="pressable mt-3 w-full rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-extrabold hover:bg-white/20"
                  onclick={() => read(lesson)}
                >
                  Leer su lección
                  <span class="block text-sm font-semibold text-white/70">
                    {english[tense.key] ? "Read its lesson · it opens at the end" : "se abre al terminar"}
                  </span>
                </button>
              {/if}
              <div class="mt-3 flex flex-wrap gap-3">
                <button
                  class="pressable flex-1 basis-56 rounded-2xl px-5 py-2.5 text-lg font-extrabold
                    {state === 'next'
                    ? 'bg-gradient-to-r from-grape-500 to-fuchsia-500 hover:brightness-110'
                    : 'bg-white/10 hover:bg-white/20'}"
                  onclick={() => check(tense)}
                >
                  Ya me lo sé
                  <span class="block text-sm font-semibold text-white/70">
                    {english[tense.key] ? "I know it already · 5 questions" : "5 preguntas y se abre"}
                  </span>
                </button>
                <button
                  class="pressable flex-1 basis-56 rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 disabled:opacity-40"
                  disabled={busy}
                  onclick={() => void setOpen(tense, true)}
                >
                  Abrir de todos modos
                  <span class="block text-sm font-semibold text-white/50">
                    {english[tense.key] ? "Open it anyway" : "sin preguntas"}
                  </span>
                </button>
              </div>
            {:else if tense.words > 0}
              <button
                class="mt-3 text-base text-white/50 underline underline-offset-4 hover:text-white/80 disabled:opacity-40"
                disabled={busy}
                onclick={() => void setOpen(tense, false)}
              >
                Cerrar otra vez{english[tense.key] ? " (close it again)" : ""}
              </button>
            {/if}
          </li>
        {/each}
      </ol>
    </section>
  </div>
{:else}
  <div class="flex h-[60vh] items-center justify-center">
    <div class="anim-float text-6xl" aria-hidden="true">🧩</div>
  </div>
{/if}
