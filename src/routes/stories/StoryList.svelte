<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Bilingual, StoryInfo } from "$lib/contract";
  import { sfx } from "$lib/sfx";
  import { byLevel, knownPercent, storyState, storyWaitsFor, type StoryState } from "$lib/stories";

  let stories = $state<StoryInfo[] | null>(null);
  /** whose English is showing, by id; "" is the text at the top */
  let english = $state<Record<string, boolean>>({});

  const INTRO: Bilingual = {
    es: "Historias cortas para leer y escuchar. Aquí ves cuántas de sus palabras conoces ya.",
    en: "Short stories to read and to listen to. Here you see how many of their words you know already.",
  };

  const STATE: Record<StoryState, { label: string; chip: string; emoji: string }> = {
    finished: { label: "Leída", chip: "bg-lime-500/20 text-lime-500", emoji: "✓" },
    ready: { label: "Lista para ti", chip: "bg-grape-500/25 text-grape-400", emoji: "👉" },
    later: { label: "Más tarde", chip: "bg-white/10 text-white/60", emoji: "🌱" },
  };

  $effect(() => {
    void api.listStories().then((s) => (stories = s));
  });

  function open(story: StoryInfo) {
    sfx.click();
    void goto(`/stories?id=${encodeURIComponent(story.id)}`);
  }
</script>

{#snippet text(t: Bilingual, key: string, look: string)}
  <p class={look}>{t.es}</p>
  {#if english[key]}
    <p class="mt-0.5 text-base text-tubo-500/90" lang="en">{t.en}</p>
  {/if}
{/snippet}

{#if stories}
  <div class="flex flex-col gap-6">
    <header class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h1 class="text-3xl font-extrabold">Historias 📖</h1>
        <div class="mt-2">{@render text(INTRO, "", "text-lg text-white/70")}</div>
      </div>
      <EnglishButton bind:shown={() => english[""] ?? false, (v) => (english[""] = v)} />
    </header>

    {#each byLevel(stories) as group (group.level)}
      <section aria-labelledby="level-{group.level}">
        <h2 id="level-{group.level}" class="mb-3 text-xl font-extrabold">Para tus primeras {group.level} palabras</h2>
        <ul class="flex flex-col gap-4">
          {#each group.stories as story (story.id)}
            {@const state = storyState(story)}
            {@const look = STATE[state]}
            {@const waits = storyWaitsFor(story)}
            {@const percent = knownPercent(story)}
            <li class="card p-5" aria-label={story.title.es}>
              <div class="flex items-start gap-3">
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <h3 class="text-xl font-extrabold">{story.title.es}</h3>
                    <span class="whitespace-nowrap rounded-full px-3 py-0.5 text-sm font-bold {look.chip}">
                      <span aria-hidden="true">{look.emoji}</span>
                      {look.label}
                    </span>
                  </div>
                  {#if english[story.id]}
                    <p class="text-base text-tubo-500/90" lang="en">{story.title.en}</p>
                  {/if}
                </div>
                <EnglishButton bind:shown={() => english[story.id] ?? false, (v) => (english[story.id] = v)} />
              </div>

              <div class="mt-2">{@render text(story.about, story.id, "text-lg text-white/80")}</div>

              <div class="mt-4 h-2.5 overflow-hidden rounded-full bg-white/10" aria-hidden="true">
                <div
                  class="h-full rounded-full {story.ready ? 'bg-lime-500' : 'bg-gradient-to-r from-grape-400 to-tubo-500'}"
                  style="width: {percent}%"
                ></div>
              </div>
              <div class="mt-1.5">
                {@render text(
                  {
                    es: `Tiene ${story.words} palabras y conoces el ${percent}\u00a0%.`,
                    en: `It has ${story.words} words and you know ${percent}% of them.`,
                  },
                  story.id,
                  "text-base font-semibold text-white/70",
                )}
              </div>

              <!-- one that has been read needs no advice on when to read it -->
              {#if waits && state === "later"}
                <div class="mt-1">{@render text(waits, story.id, "text-base text-white/60")}</div>
              {/if}

              <button
                class="pressable mt-4 w-full rounded-2xl px-5 py-2.5 text-lg font-extrabold
                  {state === 'ready' ? 'bg-gradient-to-r from-grape-500 to-fuchsia-500 hover:brightness-110' : 'bg-white/10 hover:bg-white/20'}"
                onclick={() => open(story)}
              >
                {state === "finished" ? "Leer otra vez" : state === "ready" ? "Leer" : "Abrir de todos modos"}
                {#if english[story.id]}
                  <span class="block text-sm font-semibold text-white/70" lang="en">
                    {state === "finished" ? "Read it again" : state === "ready" ? "Read" : "Open it anyway"}
                  </span>
                {/if}
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
{/if}
