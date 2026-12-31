<script lang="ts">
  import { goto } from "$app/navigation";
  import { fade } from "svelte/transition";
  import { api } from "$lib/api";
  import HeardCard from "$lib/components/HeardCard.svelte";
  import { plural } from "$lib/format";
  import { lessonToPropose } from "$lib/lessons";
  import { canRecord } from "$lib/mic";
  import { motion } from "$lib/motion";
  import { sfx } from "$lib/sfx";
  import { storyToPropose } from "$lib/stories";
  import MissionCard from "$lib/components/MissionCard.svelte";
  import { TENSE_TEXTS, tenseToPropose } from "$lib/tenses";
  import type { Badge, LessonInfo, Profile, StoryInfo, TenseInfo } from "$lib/contract";

  let profile = $state<Profile | null>(null);
  let badges = $state<Badge[]>([]);
  // a verb tense the player has the words for by now
  let tense = $state<TenseInfo | null>(null);
  // and a lesson they can read
  let lesson = $state<LessonInfo | null>(null);
  // a story that is an easy read by now
  let story = $state<StoryInfo | null>(null);
  let loaded = $state(false);

  const CARDS = [
    { kind: "quick", emoji: "⚡", title: "Sesión rápida", desc: "3 min · un café de aprendizaje", mins: 3, accent: "from-amber-400 to-orange-500" },
    { kind: "standard", emoji: "🎯", title: "Sesión normal", desc: "6 min · el dulce punto", mins: 6, accent: "from-grape-500 to-fuchsia-500" },
    { kind: "deep", emoji: "🌊", title: "Sesión profunda", desc: "12 min · sumérgete del todo", mins: 12, accent: "from-sky-500 to-indigo-500" },
    { kind: "review_only", emoji: "🔁", title: "Solo repaso", desc: "Repasa lo que ya casi sabes", mins: 4, accent: "from-emerald-400 to-teal-500" },
    { kind: "articles_phrases", emoji: "🧲", title: "El, la y frases", desc: "4 min · «la mano», «a veces»…", mins: 4, accent: "from-rose-400 to-pink-600" },
    { kind: "tricky_words", emoji: "🌶️", title: "Palabras difíciles", desc: "4 min · las que se te resisten", mins: 4, accent: "from-red-500 to-amber-500" },
  ] as const;

  const canSpeak = $derived(canRecord && (profile?.ttsAvailable ?? false));

  $effect(() => {
    void load();
  });

  async function load() {
    const [p, b, t, l, s] = await Promise.all([
      api.profile(),
      api.listBadges(),
      api.listTenses(),
      api.listLessons(),
      api.listStories(),
    ]);
    profile = p;
    badges = b;
    tense = tenseToPropose(t);
    lesson = lessonToPropose(l);
    story = storyToPropose(s);
    loaded = true;
    if (await api.placementStatus() === null) {
      goto("/placement");
    }
  }

  function play(kind: string) {
    sfx.click();
    void goto(`/play?kind=${kind}`);
  }
</script>

{#snippet proposal(emoji: string, href: string, title: string, text: string)}
  <button
    class="card card-hover pressable group flex items-center gap-4 p-5 text-left"
    onclick={() => {
      sfx.click();
      void goto(href);
    }}
  >
    <span class="text-4xl" aria-hidden="true">{emoji}</span>
    <span class="min-w-0 flex-1">
      <span class="block text-xl font-extrabold">{title}</span>
      <span class="block text-lg text-white/80">{text}</span>
    </span>
    <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
  </button>
{/snippet}

{#if loaded && profile}
  <div class="flex flex-col gap-8 phone:gap-6">
    <!-- Header -->
    <header class="card anim-rise p-6 phone:p-5">
      <div class="flex flex-wrap items-center gap-5 phone:gap-4">
        <div
          class="flex h-20 w-20 shrink-0 flex-col items-center justify-center rounded-3xl bg-gradient-to-br from-grape-500 to-fuchsia-500 text-white shadow-lg shadow-grape-500/40 phone:h-18 phone:w-18"
        >
          <span class="text-3xl font-black leading-none">{profile.level}</span>
          <span class="text-[11px] font-semibold uppercase tracking-wider opacity-90">nivel</span>
        </div>
        <!-- a floor on the title column: when there is less room than that
          beside the chips, they take a row of their own instead of squeezing it -->
        <div class="min-w-[15rem] flex-1 max-sm:min-w-0">
          <h1 class="text-3xl font-extrabold tracking-tight max-sm:text-2xl max-sm:leading-snug">
            ¡Hola! <span class="text-grape-400">Nivel {profile.level} · {profile.levelName}</span>
          </h1>
          <div class="mt-2 h-4 overflow-hidden rounded-full bg-white/10" role="progressbar" aria-valuenow={Math.round(profile.levelProgress * 100)} aria-valuemin={0} aria-valuemax={100} aria-label="Progreso de nivel">
            <div
              class="h-full rounded-full bg-gradient-to-r from-grape-400 via-fuchsia-400 to-tubo-500 transition-all duration-700"
              style="width: {Math.round(profile.levelProgress * 100)}%"
            ></div>
          </div>
          <p class="mt-1.5 text-sm text-white/60">{profile.xp} XP · {Math.round(profile.levelProgress * 100)}% hacia el siguiente nivel</p>
        </div>
        <div class="flex flex-wrap gap-2.5 max-sm:w-full max-sm:gap-2">
          <span class="whitespace-nowrap rounded-full bg-tubo-500/20 px-4 py-1.5 text-base font-bold text-tubo-500 max-sm:px-3" title="Estimación CEFR">MCER {profile.cefrEstimate}</span>
          <span class="whitespace-nowrap rounded-full bg-white/10 px-4 py-1.5 text-base font-bold max-sm:px-3" title="Minutos totales">⏱ {profile.minutesTotal} min</span>
          <span class="whitespace-nowrap rounded-full bg-lime-500/20 px-4 py-1.5 text-base font-bold text-lime-500 max-sm:px-3" title="Palabras conocidas">📖 {plural(profile.wordsKnown, "palabra", "palabras")}</span>
        </div>
      </div>
    </header>

    <!-- Welcome back banner -->
    {#if profile.daysSinceLastSession >= 3}
      <section class="card anim-rise flex items-center gap-4 border-grape-400/30 bg-gradient-to-r from-grape-500/20 to-transparent p-6 max-sm:flex-wrap phone:p-5" in:fade={{ duration: motion(300) }}>
        <span class="anim-float text-5xl" aria-hidden="true">👋</span>
        <div class="min-w-0 flex-1">
          <h2 class="text-2xl font-extrabold">¡Qué gusto verte!</h2>
          <p class="text-lg text-white/80">
            {profile.wordsKnown >= 2 ? `Tus ${profile.wordsKnown} palabras siguen aquí, esperándote.` : "Lo que has aprendido sigue aquí, esperándote."}
            {profile.reviewsDue > 0 ? "Un repaso de 4 minutos y a tope." : "Una sesión rápida de 3 minutos y a tope."}
          </p>
        </div>
        <button
          class="pressable rounded-2xl bg-lime-500 px-6 py-3 text-lg font-extrabold text-night-900 shadow-lg shadow-lime-500/30 hover:brightness-110 max-sm:w-full"
          onclick={() => play(profile!.reviewsDue > 0 ? "review_only" : "quick")}
        >
          Empezar →
        </button>
      </section>
    {/if}

    <HeardCard />

    <!-- Play cards -->
    <section aria-label="Sesiones de juego">
      <h2 class="mb-4 text-2xl font-extrabold">Elige tu aventura</h2>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        {#each CARDS as c (c.kind)}
          {@const fresh = profile.newWordsByKind[c.kind] ?? 0}
          {@const due = c.kind === "articles_phrases" ? profile.articlesPhrasesDue : profile.reviewsDue}
          <button
            class="card card-hover pressable group flex items-center gap-4 p-5 text-left phone:p-4"
            onclick={() => play(c.kind)}
          >
            <span class="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br {c.accent} text-3xl shadow-lg" aria-hidden="true">{c.emoji}</span>
            <span class="min-w-0 flex-1">
              <span class="block text-xl font-extrabold">{c.title}</span>
              <span class="block text-base text-white/60">{c.desc}</span>
              <span class="mt-1 flex flex-wrap gap-2 text-sm font-semibold">
                {#if c.kind === "tricky_words"}
                  <span class="whitespace-nowrap rounded-full bg-coral-500/20 px-2.5 py-0.5 text-coral-500">🌶️ {plural(profile.trickyWords, "palabra", "palabras")}</span>
                {:else}
                  <span class="whitespace-nowrap rounded-full bg-coral-500/20 px-2.5 py-0.5 text-coral-500">🔔 {plural(due, "repaso", "repasos")}</span>
                {/if}
                {#if fresh > 0}
                  <span class="whitespace-nowrap rounded-full bg-tubo-500/20 px-2.5 py-0.5 text-tubo-500">✨ {plural(fresh, "nueva", "nuevas")}</span>
                {/if}
              </span>
            </span>
            <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
          </button>
        {/each}

        <!-- only where there is a microphone, and a voice to compare with -->
        {#if canSpeak}
          <button class="card card-hover pressable group flex items-center gap-4 p-5 text-left phone:p-4" onclick={() => play("speaking")}>
            <span class="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br from-tubo-500 to-grape-500 text-3xl shadow-lg" aria-hidden="true">🎙️</span>
            <span class="min-w-0 flex-1">
              <span class="block text-xl font-extrabold">Hablar</span>
              <span class="block text-base text-white/60">Di 8 frases y compara tu voz con la de Tilde</span>
            </span>
            <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
          </button>
        {/if}

        <button
          class="card card-hover pressable group flex items-center gap-4 p-5 text-left phone:p-4 {canSpeak ? '' : 'sm:col-span-2'}"
          onclick={() => {
            sfx.click();
            goto("/sidecar");
          }}
        >
          <span class="flex h-16 w-16 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br from-slate-600 to-slate-800 text-3xl shadow-lg" aria-hidden="true">🍿</span>
          <span class="min-w-0 flex-1">
            <span class="block text-xl font-extrabold">Modo secundario</span>
            <span class="block text-base text-white/60">Juega mientras ves una peli · <span class="key-hint">solo teclado,{" "}</span>cero distracciones</span>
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
        "Una lección nueva",
        `«${lesson.title.es}». Ya conoces sus palabras.`,
      )}
    {:else if tense}
      {@const texts = TENSE_TEXTS[tense.key]}
      {@render proposal(
        "🧩",
        "/grammar",
        `Un tiempo nuevo: ${texts.name.es.toLowerCase()}`,
        `«${texts.example.es}» Ya tienes palabras para usarlo.`,
      )}
    {/if}

    <!-- A story that is an easy read by now, until it has been read -->
    {#if story}
      {@render proposal(
        "📖",
        `/stories?id=${encodeURIComponent(story.id)}`,
        `Una historia para ti: ${story.title.es}`,
        "Ya conoces casi todas sus palabras.",
      )}
    {/if}

    <!-- Something to say in real life, now and then -->
    <MissionCard />

    <!-- Badges strip -->
    <section aria-label="Insignias">
      <h2 class="mb-4 text-2xl font-extrabold">Insignias <span class="text-lg font-semibold text-white/50">({badges.filter((b) => b.earnedAt != null).length}/{badges.length})</span></h2>
      <div class="flex flex-wrap gap-3">
        {#each badges as b (b.id)}
          {@const earned = b.earnedAt != null}
          <div
            class="flex items-center gap-2.5 rounded-2xl border px-4 py-2.5 {earned ? 'border-mango-500/50 bg-mango-500/10' : 'border-white/10 bg-white/[0.03] opacity-50 grayscale'}"
            title="{b.description}{earned ? '' : ' · bloqueada'}"
          >
            <span class="text-2xl {earned ? 'anim-sparkle' : ''}" aria-hidden="true">{earned ? "🏅" : "🔒"}</span>
            <span class="font-bold {earned ? 'text-mango-500' : 'text-white/60'}">{b.name}</span>
          </div>
        {/each}
      </div>
    </section>

    <!-- Footer nudge (positive framing) -->
    <p class="pb-4 text-center text-lg text-white/50">
      Cada palabra cuenta · llevas <strong class="text-white/80">{plural(profile.sessionsTotal, "sesión", "sesiones")}</strong>
      {profile.sessionsTotal === 1 ? "jugada" : "jugadas"} 🎉
    </p>
  </div>
{:else}
  <div class="flex h-[60vh] items-center justify-center">
    <div class="anim-float text-6xl" aria-hidden="true">~</div>
  </div>
{/if}
