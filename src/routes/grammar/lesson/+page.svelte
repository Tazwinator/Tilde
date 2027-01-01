<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { api } from "$lib/api";
  import type { LessonText } from "$lib/contract";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import Marked from "$lib/components/Marked.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import { ownEnglish } from "$lib/english.svelte";
  import { sfx } from "$lib/sfx";

  // A lesson to read, and the way to its questions. The "EN" at the top is for
  // the title and the buttons; each paragraph has its own.
  const english = ownEnglish();
  const id = $derived(page.url.searchParams.get("id") ?? "");
  let lesson = $state<LessonText | null>(null);
  let missing = $state(false);

  $effect(() => {
    const asked = id;
    lesson = null;
    missing = false;
    english.shown = false;
    api.lesson(asked).then(
      (l) => {
        if (asked === id) lesson = l;
      },
      () => (missing = true),
    );
  });

  function practise() {
    sfx.click();
    void goto(`/play?lesson=${encodeURIComponent(id)}`);
  }
</script>

<PageTitle is={lesson?.title.es ?? "Gramática"} />

{#snippet way_back()}
  <a href="/grammar" class="inline-block text-lg text-white/60 underline-offset-4 hover:text-white hover:underline touch:-my-2 touch:py-2.5" onclick={() => sfx.click()}>← Gramática<En text="Grammar" small /></a>
{/snippet}

{#if lesson}
  <article class="mx-auto flex max-w-2xl flex-col gap-4">
    <div>{@render way_back()}</div>
    <header class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h1 class="text-3xl font-extrabold">{lesson.title.es}<En text={lesson.title.en} /></h1>
      </div>
      <EnglishButton />
    </header>

    <div class="card flex flex-col gap-4 p-5">
      {#each lesson.parts as part, i (i)}
        <!-- the text runs round the button: on a phone a column of its own
          would take a fifth of the width -->
        <section class="flow-root">
          <EnglishPart>
            {#snippet children(english)}
              <div class="float-right ml-3">
                <EnglishButton />
              </div>
              <p class="text-lg"><Marked text={part.text.es} /></p>
              {#if english.shown}
                <p class="text-base text-tubo-500/90" lang="en"><Marked text={part.text.en} /></p>
              {/if}
              {#if part.examples.length > 0}
                <ul class="mt-1.5 flex flex-col gap-1 border-l-4 border-grape-400/50 pl-3">
                  {#each part.examples as example, j (j)}
                    <li>
                      <button
                        type="button"
                        class="pressable text-left text-lg font-bold hover:text-white/80"
                        title="Escuchar"
                        onclick={() => void api.speak(example.es.replaceAll("*", ""))}
                      >
                        <!-- a space that doesn't break: 🔊 alone on a line looks lost -->
                        <Marked text={example.es} /><span class="text-base opacity-60" aria-hidden="true">&nbsp;🔊</span>
                      </button>
                      {#if english.shown}
                        <p class="text-base text-tubo-500/90" lang="en"><Marked text={example.en} /></p>
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            {/snippet}
          </EnglishPart>
        </section>
      {/each}
    </div>

    <button
      class="pressable w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-4 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110"
      onclick={practise}
    >
      Practicar
      <span class="block text-base font-semibold text-white/75">{lesson.questions} preguntas</span>
      <En text={`Practise · ${lesson.questions} questions`} plain small />
    </button>

    <p class="pb-2 text-sm text-white/40">
      Las frases de las preguntas son de Tatoeba: {lesson.authors.join(", ")}.
      <En text="The sentences in the questions are from Tatoeba, by these people." small />
    </p>
  </article>
{:else if missing}
  <div class="card mx-auto flex max-w-xl flex-col items-center gap-4 p-10 text-center">
    <p class="text-5xl" aria-hidden="true">😕</p>
    <h1 class="text-3xl font-extrabold">No encuentro esta lección<En text="I can't find this lesson" shown /></h1>
    {@render way_back()}
  </div>
{:else}
  <div class="flex h-[60vh] items-center justify-center">
    <div class="anim-float text-6xl" aria-hidden="true">🧩</div>
  </div>
{/if}
