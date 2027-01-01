<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import type { Bilingual, StoryInfo } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { sfx } from "$lib/sfx";
  import { byLevel, knownPercent, storyState, storyWaitsFor, type StoryState } from "$lib/stories";

  let stories = $state<StoryInfo[] | null>(null);

  // the page's; every story has its own
  ownEnglish();

  const INTRO: Bilingual = {
    es: "Historias cortas para leer y escuchar. Aquí ves cuántas de sus palabras conoces ya.",
    en: "Short stories to read and to listen to. Here you see how many of their words you know already.",
  };

  const STATE: Record<StoryState, { label: Bilingual; chip: string; emoji: string }> = {
    finished: { label: { es: "Leída", en: "Read" }, chip: "bg-lime-500/20 text-lime-500", emoji: "✓" },
    ready: { label: { es: "Lista para ti", en: "Ready for you" }, chip: "bg-grape-500/25 text-grape-400", emoji: "👉" },
    later: { label: { es: "Más tarde", en: "Later" }, chip: "bg-white/10 text-white/60", emoji: "🌱" },
  };

  $effect(() => {
    void api.listStories().then((s) => (stories = s));
  });

  function open(story: StoryInfo) {
    sfx.click();
    void goto(`/stories?id=${encodeURIComponent(story.id)}`);
  }
</script>

<PageTitle is="Historias" />

{#if stories}
  <div class="flex flex-col gap-6">
    <header class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h1 class="text-4xl font-extrabold phone:text-3xl">Historias 📖<En text="Stories" /></h1>
        <p class="mt-2 text-lg text-white/70"><English text={INTRO} /></p>
      </div>
      <EnglishButton />
    </header>

    {#each byLevel(stories) as group (group.level)}
      <section aria-labelledby="level-{group.level}">
        <h2 id="level-{group.level}" class="mb-3 text-xl font-extrabold">Para tus primeras {group.level} palabras<En text={`For your first ${group.level} words`} /></h2>
        <ul class="flex flex-col gap-4">
          {#each group.stories as story (story.id)}
            {@const state = storyState(story)}
            {@const look = STATE[state]}
            {@const waits = storyWaitsFor(story)}
            {@const percent = knownPercent(story)}
            <li class="card p-5" aria-label={story.title.es}>
              <EnglishPart>
                <div class="flex items-start gap-3">
                  <div class="min-w-0 flex-1">
                    <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                      <h3 class="text-xl font-extrabold">{story.title.es}<En text={story.title.en} /></h3>
                      <span class="whitespace-nowrap rounded-full px-3 py-0.5 text-sm font-bold {look.chip}">
                        <span aria-hidden="true">{look.emoji}</span>
                        {look.label.es}<En text={look.label.en} plain small />
                      </span>
                    </div>
                  </div>
                  <EnglishButton />
                </div>

                <p class="mt-2 text-lg text-white/80"><English text={story.about} /></p>

                <div class="mt-4 h-2.5 overflow-hidden rounded-full bg-white/10" aria-hidden="true">
                  <div
                    class="h-full rounded-full {story.ready ? 'bg-lime-500' : 'bg-gradient-to-r from-grape-400 to-tubo-500'}"
                    style="width: {percent}%"
                  ></div>
                </div>
                <div class="mt-1.5">
                  <p class="text-base font-semibold text-white/70">
                    <English
                      text={{
                        es: `Tiene ${story.words} palabras y conoces el ${percent}\u00a0%.`,
                        en: `It has ${story.words} words and you know ${percent}% of them.`,
                      }}
                    />
                  </p>
                </div>

                <!-- one that has been read needs no advice on when to read it -->
                {#if waits && state === "later"}
                  <p class="mt-1 text-base text-white/60"><English text={waits} /></p>
                {/if}

                <button
                  class="pressable mt-4 w-full rounded-2xl px-5 py-2.5 text-lg font-extrabold
                    {state === 'ready' ? 'bg-gradient-to-r from-grape-500 to-fuchsia-500 hover:brightness-110' : 'bg-white/10 hover:bg-white/20'}"
                  onclick={() => open(story)}
                >
                  {state === "finished" ? "Leer otra vez" : state === "ready" ? "Leer" : "Abrir de todos modos"}
                  <En text={state === "finished" ? "Read it again" : state === "ready" ? "Read" : "Open it anyway"} plain small />
                </button>
              </EnglishPart>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
{/if}
