<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import type { Bilingual, LessonInfo, TenseInfo, TenseList } from "$lib/contract";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import { isReadable, lessonState, lessonWaitingFor, type LessonState } from "$lib/lessons";
  import { sfx } from "$lib/sfx";
  import { TENSE_TEXTS, tenseState, waitingFor, type TenseState } from "$lib/tenses";

  let list = $state<TenseList | null>(null);
  let lessons = $state<LessonInfo[]>([]);
  let busy = $state(false);

  const LESSONS: Bilingual = {
    es: "Una lección es corta: se lee en un minuto o dos y tiene diez preguntas. Después vuelve en tus sesiones, para no olvidarla.",
    en: "A lesson is short: you can read it in a minute or two, and it has ten questions. After that it comes back in your sessions, so that it isn't forgotten.",
  };
  const TENSES: Bilingual = {
    es: "Los verbos cambian con el tiempo: hoy hablo, ayer hablé. Aquí se abren uno a uno. Las frases y los juegos solo usan los que tienes abiertos.",
    en: "Verbs change with time: today I speak, yesterday I spoke. Here they open one at a time. The sentences and the games only use the ones you have open.",
  };

  const STATE: Record<TenseState, { label: Bilingual; chip: string; emoji: string }> = {
    open: { label: { es: "Abierto", en: "Open" }, chip: "bg-lime-500/20 text-lime-500", emoji: "🔓" },
    next: { label: { es: "El siguiente", en: "Next" }, chip: "bg-grape-500/25 text-grape-400", emoji: "👉" },
    later: { label: { es: "Más tarde", en: "Later" }, chip: "bg-white/10 text-white/60", emoji: "🔒" },
  };

  const LESSON_STATE: Record<LessonState, { label: Bilingual; chip: string; emoji: string }> = {
    done: { label: { es: "Hecha", en: "Done" }, chip: "bg-lime-500/20 text-lime-500", emoji: "✅" },
    next: { label: { es: "La siguiente", en: "Next" }, chip: "bg-grape-500/25 text-grape-400", emoji: "👉" },
    later: { label: { es: "Más tarde", en: "Later" }, chip: "bg-white/10 text-white/60", emoji: "🔒" },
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

<PageTitle is="Gramática" />

<!-- `id` is its heading's -->
{#snippet sectionTop(id: string, title: Bilingual, about: Bilingual)}
  <header class="flex items-start gap-4">
    <div class="min-w-0 flex-1">
      <h2 {id} class="text-2xl font-extrabold">{title.es}<En text={title.en} /></h2>
      <p class="mt-1 text-lg text-white/70"><English text={about} /></p>
    </div>
    <EnglishButton />
  </header>
{/snippet}

{#if list}
  <div class="flex flex-col gap-6">
    <section class="flex flex-col gap-4" aria-labelledby="lessons">
      <EnglishPart>
        <h1 class="mb-2 text-4xl font-extrabold phone:text-3xl">Gramática 🧩<En text="Grammar" /></h1>
        {@render sectionTop("lessons", { es: "Lecciones", en: "Lessons" }, LESSONS)}
      </EnglishPart>
      <ol class="flex flex-col gap-4">
        {#each lessons as lesson (lesson.id)}
          {@const state = lessonState(lessons, lesson)}
          {@const look = LESSON_STATE[state]}
          {@const ready = state === "next" && isReadable(lesson)}
          <li class="card p-5" aria-label={lesson.title.es}>
            <EnglishPart>
              <div class="flex items-start gap-3">
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <h3 class="text-xl font-extrabold {state === 'later' ? 'text-white/70' : ''}">{lesson.title.es}<En text={lesson.title.en} /></h3>
                    <span class="whitespace-nowrap rounded-full px-3 py-0.5 text-sm font-bold {look.chip}">
                      <span aria-hidden="true">{look.emoji}</span>
                      {look.label.es}<En text={look.label.en} plain small />
                    </span>
                  </div>
                </div>
                <EnglishButton />
              </div>
              {#if !lesson.finished}
                <p class="mt-2 text-base text-white/60"><English text={lessonWaitingFor(lessons, lesson)} /></p>
              {/if}
              <button
                class="pressable mt-3 w-full rounded-2xl px-5 py-2.5 text-lg font-extrabold
                  {ready ? 'bg-gradient-to-r from-grape-500 to-fuchsia-500 hover:brightness-110' : 'bg-white/10 hover:bg-white/20'}"
                onclick={() => read(lesson)}
              >
                {#if lesson.finished}
                  Leer otra vez<En text="Read it again" plain small />
                {:else if ready}
                  Empezar<En text="Start" plain small />
                {:else}
                  Abrir de todos modos<En text="Open it anyway" plain small />
                {/if}
              </button>
            </EnglishPart>
          </li>
        {/each}
      </ol>
    </section>

    <section class="flex flex-col gap-4" aria-labelledby="tenses">
      <EnglishPart>{@render sectionTop("tenses", { es: "Tiempos verbales", en: "Verb tenses" }, TENSES)}</EnglishPart>
      <ol class="flex flex-col gap-4">
        {#each list.tenses as tense (tense.key)}
          {@const texts = TENSE_TEXTS[tense.key]}
          {@const state = tenseState(list, tense)}
          {@const look = STATE[state]}
          {@const lesson = lessons.find((l) => l.opens === tense.key)}
          <li class="card p-5" aria-label={texts.name.es}>
            <EnglishPart>
              <div class="flex items-start gap-3">
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <h3 class="text-xl font-extrabold {state === 'later' ? 'text-white/70' : ''}">{texts.name.es}<En text={texts.name.en} /></h3>
                    <span class="whitespace-nowrap rounded-full px-3 py-0.5 text-sm font-bold {look.chip}">
                      <span aria-hidden="true">{look.emoji}</span>
                      {look.label.es}<En text={look.label.en} plain small />
                    </span>
                  </div>
                </div>
                <EnglishButton />
              </div>

              <p class="mt-2 text-lg text-white/80"><English text={texts.use} /></p>
              <div class="mt-2 border-l-4 border-grape-400/50 pl-3">
                <p class="text-lg font-bold"><English text={texts.example} /></p>
              </div>

              {#if !tense.open}
                <p class="mt-3 text-base text-white/60"><English text={waitingFor(list, tense)} /></p>
                {#if lesson}
                  <button
                    class="pressable mt-3 w-full rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-extrabold hover:bg-white/20"
                    onclick={() => read(lesson)}
                  >
                    Leer su lección
                    <span class="block text-sm font-semibold text-white/70">se abre al terminar</span>
                    <En text="Read its lesson · it opens at the end" plain small />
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
                    <span class="block text-sm font-semibold text-white/70">5 preguntas y se abre</span>
                    <En text="I know it already · 5 questions, and it opens" plain small />
                  </button>
                  <button
                    class="pressable flex-1 basis-56 rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 disabled:opacity-40"
                    disabled={busy}
                    onclick={() => void setOpen(tense, true)}
                  >
                    Abrir de todos modos
                    <span class="block text-sm font-semibold text-white/50">sin preguntas</span>
                    <En text="Open it anyway · no questions" plain small />
                  </button>
                </div>
              {:else if tense.words > 0}
                <button
                  class="mt-3 text-base text-white/50 underline underline-offset-4 hover:text-white/80 disabled:opacity-40"
                  disabled={busy}
                  onclick={() => void setOpen(tense, false)}
                >
                  Cerrar otra vez<En text="Close it again" plain small />
                </button>
              {/if}
            </EnglishPart>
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
