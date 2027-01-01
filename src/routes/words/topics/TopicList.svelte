<script lang="ts">
  import { slide } from "svelte/transition";
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import type { Bilingual, TopicInfo, Topics, TopicShare } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { motion } from "$lib/motion";
  import { sfx } from "$lib/sfx";
  import { ICONS, SHARES, shareText, switched } from "$lib/topics";

  let list = $state<Topics | null>(null);
  ownEnglish();
  /** what was on before "Apagar todos" */
  let before = $state<string[] | null>(null);

  let making = $state(false);
  let name = $state("");
  let icon = $state(ICONS[0]);
  let busy = $state(false);

  const ABOUT: Bilingual = {
    es: "Enciende los temas que te interesan y sus palabras salen antes. Mézclalos, cámbialos o apágalos cuando quieras: lo que has aprendido se queda.",
    en: "Turn on the topics you like and their words come up sooner. Mix them, change them or turn them off whenever you want: what you've learned stays.",
  };
  const NONE: Bilingual = {
    es: "Ahora no hay ninguno encendido, y así también funciona: salen primero las palabras más usadas.",
    en: "None is on right now, and that works too: the most used words come up first.",
  };

  const on = $derived((list?.topics ?? []).filter((topic) => topic.on));

  $effect(() => {
    void api.listTopics().then((topics) => (list = topics));
  });

  // The page shows a choice at once, and saves them one after another, so
  // that quick taps can't overtake each other on the way.
  let saving: Promise<unknown> = Promise.resolve();
  let chosen = 0;

  function choose(keys: string[], share: TopicShare) {
    if (!list) return;
    const mine = ++chosen;
    list = { share, topics: list.topics.map((topic) => ({ ...topic, on: keys.includes(topic.key) })) };
    saving = saving
      .then(() => api.chooseTopics(keys, share))
      .then((saved) => {
        if (mine === chosen) list = saved;
      })
      .catch(async () => {
        // api.ts has said so: show what is saved
        if (mine === chosen) list = await api.listTopics();
      });
  }

  function toggle(topic: TopicInfo) {
    if (!list) return;
    if (topic.on) sfx.click();
    else sfx.pop();
    before = null;
    choose(switched(list.topics, topic.key), list.share);
  }

  function allOff() {
    if (!list) return;
    sfx.click();
    before = on.map((topic) => topic.key);
    choose([], list.share);
  }

  function undo() {
    if (!list || !before) return;
    sfx.click();
    choose(before, list.share);
    before = null;
  }

  async function make() {
    if (busy || name.trim() === "") return;
    busy = true;
    try {
      const { topic } = await api.createTopic(name, icon);
      sfx.pop();
      await goto(`/words/topics?id=${encodeURIComponent(topic.key)}`);
    } finally {
      busy = false;
    }
  }
</script>

<PageTitle is="Temas" />

<div class="flex flex-col gap-6 phone:gap-5">
  <header>
    <a href="/words" class="pressable mb-3 inline-block rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20">← Mis palabras<En text="My words" plain small /></a>
    <div class="flex items-start gap-4">
      <h1 class="min-w-0 flex-1 text-4xl font-extrabold phone:text-3xl">Temas 🎯<En text="Topics" /></h1>
      <EnglishButton />
    </div>
    <p class="mt-1 text-lg text-white/70">{ABOUT.es} <En text={ABOUT.en} /></p>
  </header>

  {#if list}
    <ul class="grid grid-cols-2 gap-3 side:grid-cols-3">
      {#each list.topics as topic (topic.key)}
        <li class="card flex flex-col overflow-hidden transition-colors {topic.on ? '!border-lime-500/60 !bg-lime-500/10' : ''}">
          <button
            class="flex flex-1 flex-col items-start gap-1 p-4 pb-2 text-left hover:bg-white/5 phone:p-3.5 phone:pb-1.5"
            role="switch"
            aria-checked={topic.on}
            aria-label={topic.title.es}
            onclick={() => toggle(topic)}
          >
            <span class="flex w-full items-center justify-between">
              <span class="text-3xl {topic.on ? '' : 'opacity-60 grayscale-[40%]'}" aria-hidden="true">{topic.icon}</span>
              <!-- a switch, as in Ajustes -->
              <span class="flex h-6 w-10 items-center rounded-full p-0.5 transition-colors {topic.on ? 'bg-lime-500' : 'bg-white/15'}" aria-hidden="true">
                <span class="h-5 w-5 rounded-full bg-white shadow transition-transform {topic.on ? 'translate-x-4' : ''}"></span>
              </span>
            </span>
            <span class="text-lg font-extrabold leading-tight [overflow-wrap:anywhere]">{topic.title.es}</span>
            {#if !topic.own}<En text={topic.title.en} />{/if}
          </button>
          <a
            href="/words/topics?id={encodeURIComponent(topic.key)}"
            class="flex min-h-11 items-center justify-between px-4 pb-2 text-base text-white/55 hover:text-white phone:px-3.5"
            aria-label="Las palabras de {topic.title.es}"
            onclick={() => sfx.click()}
          >
            <span>
              {topic.total === 0 ? "vacío" : `${topic.met} de ${topic.total}`}
              <En text={topic.total === 0 ? "empty" : `${topic.met} of ${topic.total} met`} small />
            </span>
            <span aria-hidden="true">→</span>
          </a>
        </li>
      {/each}
      {#if !making}
        <li>
          <button
            class="pressable flex h-full min-h-28 w-full flex-col items-center justify-center gap-1 rounded-3xl border-2 border-dashed border-white/20 p-4 text-lg font-bold text-white/70 hover:border-white/40 hover:text-white"
            onclick={() => {
              sfx.click();
              making = true;
            }}
          >
            <span class="text-2xl" aria-hidden="true">+</span>
            Crear un tema
            <En text="Make a topic" />
          </button>
        </li>
      {/if}
    </ul>

    {#if making}
      <form
        class="card flex flex-col gap-3 p-5"
        transition:slide={{ duration: motion(180) }}
        onsubmit={(e) => {
          e.preventDefault();
          void make();
        }}
      >
        <label class="flex flex-col gap-1.5">
          <span class="text-lg font-bold">¿Cómo se llama tu tema? <En text="What's your topic called?" /></span>
          <!-- svelte-ignore a11y_autofocus -- it is what the button was for -->
          <input
            type="text"
            bind:value={name}
            autofocus
            maxlength="30"
            autocomplete="off"
            enterkeyhint="done"
            class="w-full rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-3 text-lg font-semibold outline-none focus:border-grape-400"
          />
        </label>
        <div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label="Dibujo del tema">
          {#each ICONS as option (option)}
            <button
              type="button"
              role="radio"
              aria-checked={icon === option}
              class="pressable h-11 w-11 rounded-2xl text-2xl {icon === option ? 'bg-grape-500/50 ring-2 ring-grape-400' : 'bg-white/5 hover:bg-white/15'}"
              onclick={() => (icon = option)}
            >
              {option}
            </button>
          {/each}
        </div>
        <div class="flex flex-wrap gap-2">
          <button class="pressable flex-1 rounded-2xl bg-lime-500 px-5 py-3 text-lg font-extrabold text-night-900 hover:brightness-110 disabled:opacity-40" disabled={busy || name.trim() === ""}>
            Crear y añadir palabras
            <En text="Make it and add words" plain />
          </button>
          <button type="button" class="pressable rounded-2xl bg-white/10 px-5 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (making = false)}>
            Cancelar<En text="Cancel" plain small />
          </button>
        </div>
      </form>
    {/if}

    {#if on.length > 0}
      <section class="card flex flex-col gap-3 p-5" aria-labelledby="share">
        <h2 id="share" class="text-xl font-extrabold">¿Cuánto de tus temas? <En text="How much from your topics?" /></h2>
        <div class="grid grid-cols-3 gap-2" role="radiogroup" aria-labelledby="share">
          {#each SHARES as option (option.share)}
            <button
              role="radio"
              aria-checked={list.share === option.share}
              class="pressable rounded-2xl px-2 py-3 text-lg font-bold phone:text-base {list.share === option.share
                ? 'bg-grape-500 text-white'
                : 'bg-white/10 text-white/75 hover:bg-white/20'}"
              onclick={() => {
                sfx.click();
                choose(on.map((topic) => topic.key), option.share);
              }}
            >
              {option.label.es}
              <En text={option.label.en} plain small />
            </button>
          {/each}
        </div>
        <p class="text-base text-white/65">{shareText(list.share).es} <En text={shareText(list.share).en} /></p>
        <button class="pressable self-start rounded-2xl bg-white/5 px-4 py-2.5 text-base font-bold text-white/70 hover:bg-white/15" onclick={allOff}>
          Apagar todos
          <En text="Turn them all off" />
        </button>
      </section>
    {:else}
      <div class="card flex flex-wrap items-center gap-3 p-5">
        <p class="min-w-0 flex-1 basis-56 text-lg text-white/75">{NONE.es} <En text={NONE.en} /></p>
        {#if before}
          <button class="pressable rounded-2xl bg-white/10 px-4 py-2.5 text-base font-bold hover:bg-white/20" onclick={undo}>↺ Deshacer<En text="Undo" plain small /></button>
        {/if}
      </div>
    {/if}
  {/if}
</div>
