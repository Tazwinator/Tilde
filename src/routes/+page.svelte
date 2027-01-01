<script lang="ts">
  import { goto } from "$app/navigation";
  import { fade } from "svelte/transition";
  import { ADULTS } from "$lib/adults";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import HeardCard from "$lib/components/HeardCard.svelte";
  import NowCard from "$lib/components/NowCard.svelte";
  import { plural } from "$lib/format";
  import { lessonToPropose } from "$lib/lessons";
  import { canRecord } from "$lib/mic";
  import { motion } from "$lib/motion";
  import { sfx } from "$lib/sfx";
  import { storyToPropose } from "$lib/stories";
  import MissionCard from "$lib/components/MissionCard.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import { TENSE_TEXTS, tenseToPropose } from "$lib/tenses";
  import type { Badge, Bilingual, LessonInfo, Profile, Progress, StoryInfo, TenseInfo } from "$lib/contract";

  let profile = $state<Profile | null>(null);
  let progress = $state<Progress | null>(null);
  let badges = $state<Badge[]>([]);
  // a verb tense the player has the words for by now
  let tense = $state<TenseInfo | null>(null);
  // and a lesson they can read
  let lesson = $state<LessonInfo | null>(null);
  // a story that is an easy read by now
  let story = $state<StoryInfo | null>(null);
  let loaded = $state(false);

  const CARDS = [
    { kind: "quick", emoji: "⚡", title: { es: "Sesión rápida", en: "Quick session" }, desc: { es: "3 min · un café de aprendizaje", en: "3 min · a coffee's worth of learning" }, accent: "from-amber-400 to-orange-500" },
    { kind: "standard", emoji: "🎯", title: { es: "Sesión normal", en: "Normal session" }, desc: { es: "6 min · lo justo", en: "6 min · just right" }, accent: "from-grape-500 to-fuchsia-500" },
    { kind: "deep", emoji: "🌊", title: { es: "Sesión profunda", en: "Deep session" }, desc: { es: "12 min · sumérgete del todo", en: "12 min · dive right in" }, accent: "from-sky-500 to-indigo-500" },
    { kind: "review_only", emoji: "🔁", title: { es: "Solo repaso", en: "Review only" }, desc: { es: "Repasa lo que ya casi sabes", en: "Go over what you almost know" }, accent: "from-emerald-400 to-teal-500" },
    { kind: "articles_phrases", emoji: "🧲", title: { es: "El, la y frases", en: "«El», «la» and phrases" }, desc: { es: "4 min · «la mano», «a veces»…", en: "4 min · «the hand», «sometimes»…" }, accent: "from-rose-400 to-pink-600" },
    { kind: "tricky_words", emoji: "🌶️", title: { es: "Palabras difíciles", en: "Difficult words" }, desc: { es: "4 min · las que se te resisten", en: "4 min · the ones that won't stick" }, accent: "from-red-500 to-amber-500" },
    { kind: "adults", emoji: "🤬", title: ADULTS, desc: { es: "5 min · solo para mayores de 18", en: "5 min · over 18s only" }, accent: "from-zinc-600 to-red-700" },
  ] as const;

  /** What a session of this kind brings, for its card: only what is in that session, and nothing that isn't. */
  function brings(kind: (typeof CARDS)[number]["kind"], profile: Profile) {
    const [tricky, due, fresh] = [kind === "tricky_words" ? profile.trickyWords : 0, profile.reviewsByKind[kind] ?? 0, profile.newWordsByKind[kind] ?? 0];
    return [
      { emoji: "🌶️", n: tricky, es: plural(tricky, "palabra", "palabras"), en: plural(tricky, "word", "words"), colour: "bg-white/10 text-white/70" },
      { emoji: "🔁", n: due, es: plural(due, "repaso", "repasos"), en: plural(due, "review", "reviews"), colour: "bg-white/10 text-white/70" },
      { emoji: "✨", n: fresh, es: plural(fresh, "nueva", "nuevas"), en: `${fresh} new`, colour: "bg-tubo-500/20 text-tubo-500" },
    ].filter(({ n }) => n > 0);
  }

  // there is something to go over again
  const rusty = $derived((profile?.reviewsByKind.review_only ?? 0) > 0);
  const canSpeak = $derived(canRecord && (profile?.ttsAvailable ?? false));

  $effect(() => {
    void load();
  });

  async function load() {
    const [p, now, b, t, l, s] = await Promise.all([
      api.profile(),
      api.progress(),
      api.listBadges(),
      api.listTenses(),
      api.listLessons(),
      api.listStories(),
    ]);
    profile = p;
    progress = now;
    badges = b;
    tense = tenseToPropose(t);
    lesson = lessonToPropose(l);
    story = storyToPropose(s);
    loaded = true;
    if (await api.placementStatus() === null) {
      void goto("/placement", { replaceState: true });
    }
  }

  function play(kind: string) {
    sfx.click();
    void goto(`/play?kind=${kind}`);
  }
</script>

<PageTitle is="Inicio" />

{#snippet proposal(emoji: string, href: string, title: Bilingual, text: Bilingual)}
  <button
    class="card card-hover pressable group flex items-center gap-4 p-5 text-left"
    onclick={() => {
      sfx.click();
      void goto(href);
    }}
  >
    <span class="text-4xl" aria-hidden="true">{emoji}</span>
    <span class="min-w-0 flex-1">
      <span class="block text-xl font-extrabold">{title.es}<En text={title.en} /></span>
      <span class="block text-lg text-white/80">{text.es}<En text={text.en} /></span>
    </span>
    <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
  </button>
{/snippet}

{#if loaded && profile && progress}
  <div class="flex flex-col gap-8 phone:gap-6">
    <EnglishPart>
      <NowCard {profile} {progress} />

      <!-- Welcome back banner -->
      {#if profile.daysSinceLastSession >= 3}
        <div class="@container">
          <section class="card anim-rise flex items-center gap-4 border-grape-400/30 bg-gradient-to-r from-grape-500/20 to-transparent p-6 @max-xl:flex-wrap phone:p-5" in:fade={{ duration: motion(300) }}>
            <span class="anim-float text-5xl" aria-hidden="true">👋</span>
            <div class="min-w-0 flex-1">
              <h2 class="text-2xl font-extrabold">¡Qué gusto verte!<En text="So good to see you!" /></h2>
              <p class="text-lg text-white/80">
                {profile.wordsKnown >= 2 ? `Tus ${profile.wordsKnown} palabras siguen aquí, esperándote.` : "Lo que has aprendido sigue aquí, esperándote."}
                {rusty ? "Empieza con un repaso cortito: primero salen las palabras que más lo necesitan." : "Una sesión rápida de 3 minutos y a tope."}
                <En
                  text="{profile.wordsKnown >= 2 ? `Your ${profile.wordsKnown} words are still here, waiting for you.` : 'What you have learned is still here, waiting for you.'}
                    {rusty ? 'Start with a short review: the words that need it most come first.' : 'A quick 3-minute session and you are off again.'}"
                />
              </p>
            </div>
            <button
              class="pressable rounded-2xl bg-lime-500 px-6 py-3 text-lg font-extrabold text-night-900 shadow-lg shadow-lime-500/30 hover:brightness-110 @max-xl:w-full"
              onclick={() => play(rusty ? "review_only" : "quick")}
            >
              Empezar →<En text="Start" plain small />
            </button>
          </section>
        </div>
      {/if}

      <HeardCard />
    </EnglishPart>

    <EnglishPart>
      <!-- Play cards -->
      <section aria-label="Sesiones de juego" class="@container">
        <div class="mb-4 flex items-start gap-3">
          <h2 class="min-w-0 flex-1 text-2xl font-extrabold">Elige tu aventura<En text="Choose your adventure" /></h2>
          <EnglishButton />
        </div>
        <!-- side by side where there is room beside the menu, which is not a
          matter of how wide the window is -->
        <div class="grid grid-cols-1 gap-4 @xl:grid-cols-2">
          {#each CARDS as c (c.kind)}
            {@const inIt = brings(c.kind, profile)}
            <button
              class="card card-hover pressable group flex items-center gap-4 p-5 text-left phone:p-4"
              onclick={() => play(c.kind)}
            >
              <span class="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br {c.accent} text-3xl shadow-lg" aria-hidden="true">{c.emoji}</span>
              <span class="min-w-0 flex-1">
                <span class="block text-xl font-extrabold">{c.title.es}<En text={c.title.en} /></span>
                <span class="block text-base text-white/60">{c.desc.es}<En text={c.desc.en} small /></span>
                {#if inIt.length > 0}
                  <span class="mt-1 flex flex-wrap gap-2 text-sm font-semibold">
                    {#each inIt as chip (chip.emoji)}
                      <span class="whitespace-nowrap rounded-full px-2.5 py-0.5 {chip.colour}">{chip.emoji} {chip.es}</span>
                    {/each}
                  </span>
                  <En text={inIt.map((chip) => chip.en).join(" · ")} small />
                {/if}
              </span>
              <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
            </button>
          {/each}

          <!-- only where there is a microphone, and a voice to compare with -->
          {#if canSpeak}
            <button class="card card-hover pressable group flex items-center gap-4 p-5 text-left phone:p-4" onclick={() => play("speaking")}>
              <span class="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br from-tubo-500 to-grape-500 text-3xl shadow-lg" aria-hidden="true">🎙️</span>
              <span class="min-w-0 flex-1">
                <span class="block text-xl font-extrabold">Hablar<En text="Speak" /></span>
                <span class="block text-base text-white/60">Di 8 frases y compara tu voz con la de Tilde<En text="Say 8 sentences and compare your voice with Tilde's" small /></span>
              </span>
              <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
            </button>
          {/if}

          <button
            class="card card-hover pressable group flex items-center gap-4 p-5 text-left phone:p-4 {canSpeak ? '' : '@xl:col-span-2'}"
            onclick={() => {
              sfx.click();
              goto("/sidecar");
            }}
          >
            <span class="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br from-slate-600 to-slate-800 text-3xl shadow-lg" aria-hidden="true">🍿</span>
            <span class="min-w-0 flex-1">
              <span class="block text-xl font-extrabold">Modo secundario<En text="Second-screen mode" /></span>
              <span class="block text-base text-white/60">
                Juega mientras ves una peli · <span class="key-hint">solo teclado,{" "}</span>cero distracciones
                <En text="Play while you watch a film, with nothing to distract you" small />
              </span>
            </span>
            <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
          </button>
        </div>
      </section>

      <!-- A new lesson or a new tense, one at a time: proposed, and nothing
        waits for it -->
      {#if lesson}
        {@render proposal(
          "🧩",
          `/grammar/lesson?id=${encodeURIComponent(lesson.id)}`,
          { es: "Una lección nueva", en: "A new lesson" },
          { es: `«${lesson.title.es}». Ya conoces sus palabras.`, en: `«${lesson.title.en}». You know its words already.` },
        )}
      {:else if tense}
        {@const texts = TENSE_TEXTS[tense.key]}
        {@render proposal(
          "🧩",
          "/grammar",
          { es: `Un tiempo nuevo: ${texts.name.es.toLowerCase()}`, en: `A new tense: ${texts.name.en.toLowerCase()}` },
          { es: `«${texts.example.es}» Ya tienes palabras para usarlo.`, en: `«${texts.example.en}» You have the words to use it by now.` },
        )}
      {/if}

      <!-- A story that is an easy read by now, until it has been read -->
      {#if story}
        {@render proposal(
          "📖",
          `/stories?id=${encodeURIComponent(story.id)}`,
          { es: `Una historia para ti: ${story.title.es}`, en: `A story for you: ${story.title.en}` },
          { es: "Ya conoces casi todas sus palabras.", en: "You know nearly all its words already." },
        )}
      {/if}
    </EnglishPart>

    <!-- Something to say in real life, now and then -->
    <MissionCard />

    <EnglishPart>
      <!-- Badges strip -->
      <section aria-label="Insignias">
        <div class="mb-4 flex items-start gap-3">
          <h2 class="min-w-0 flex-1 text-2xl font-extrabold">
            Insignias <span class="text-lg font-semibold text-white/50">({badges.filter((b) => b.earnedAt != null).length}/{badges.length})</span>
            <En text="Badges" />
          </h2>
          <EnglishButton />
        </div>
        <div class="flex flex-wrap gap-3">
          {#each badges as b (b.id)}
            {@const earned = b.earnedAt != null}
            <div
              class="flex items-center gap-2.5 rounded-2xl border px-4 py-2.5 {earned ? 'border-mango-500/50 bg-mango-500/10' : 'border-white/10 bg-white/[0.03] opacity-50 grayscale'}"
              title="{b.description.es}{earned ? '' : ' · bloqueada'}"
            >
              <span class="text-2xl {earned ? 'anim-sparkle' : ''}" aria-hidden="true">{earned ? "🏅" : "🔒"}</span>
              <span class="min-w-0 font-bold {earned ? 'text-mango-500' : 'text-white/60'}">
                {b.name.es}<En text={`${b.name.en} · ${b.description.en}`} plain small />
              </span>
            </div>
          {/each}
        </div>
      </section>

      <!-- Footer nudge (positive framing) -->
      <p class="pb-4 text-center text-lg text-white/50">
        Cada palabra cuenta · llevas <strong class="text-white/80">{plural(profile.sessionsTotal, "sesión", "sesiones")}</strong>
        {profile.sessionsTotal === 1 ? "jugada" : "jugadas"} 🎉
        <En text={`Every word counts · you have played ${plural(profile.sessionsTotal, "session", "sessions")}`} />
      </p>
    </EnglishPart>
  </div>
{:else}
  <div class="flex h-[60vh] items-center justify-center">
    <div class="anim-float text-6xl" aria-hidden="true">~</div>
  </div>
{/if}
