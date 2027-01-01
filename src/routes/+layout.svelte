<script lang="ts">
  import "../app.css";
  import { fly } from "svelte/transition";
  import type { Snippet } from "svelte";
  import { afterNavigate, beforeNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import { closesOnBack, stays } from "$lib/back";
  import { forgetLegacySoundFlag, setSfxEnabled, sfx } from "$lib/sfx";
  import { unlockSpeaker } from "$lib/speaker";
  import { motion } from "$lib/motion";
  import { loadNewest } from "$lib/newest";
  import { failure, reportError } from "$lib/errors.svelte";
  import { dismissToast, toasts } from "$lib/celebrate.svelte";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import RecoveryNotice from "$lib/components/RecoveryNotice.svelte";
  import Unsent from "$lib/components/Unsent.svelte";
  import { errorInEnglish, LOST_ANSWERS } from "$lib/errors";
  import { outbox, unsent } from "$lib/unsent.svelte";

  let { children }: { children: Snippet } = $props();

  // "enter" is the page being loaded: that one is the newest there is
  afterNavigate(({ type }) => {
    if (type !== "enter") void loadNewest();
  });

  // a failed call nobody caught still gets said out loud, with a way out
  onMount(() => {
    const onRejection = (e: PromiseRejectionEvent) => reportError(e.reason);
    window.addEventListener("unhandledrejection", onRejection);
    return () => window.removeEventListener("unhandledrejection", onRejection);
  });

  // what was answered last time and never arrived
  onMount(async () => {
    if (await outbox.sendLeftovers()) reportError(LOST_ANSWERS);
  });

  // Sound follows the saved setting and nothing else. Every start comes
  // through here, and so do a reset and a restore, which end in a reload.
  onMount(() => {
    forgetLegacySoundFlag();
    void api.getSettings().then((s) => setSfxEnabled(s.soundEnabled));
  });
  // an iPhone wants a tap before Tilde may speak by itself: any will do
  onMount(() => {
    window.addEventListener("click", unlockSpeaker, { capture: true, once: true });
    return () => window.removeEventListener("click", unlockSpeaker, { capture: true });
  });

  interface NavItem {
    href: string;
    emoji: string;
    label: string;
    en: string;
    /** in the bar of a phone, which has room for one word */
    inBar?: string;
  }

  const NAV: NavItem[] = [
    { href: "/", emoji: "🏠", label: "Inicio", en: "Home" },
    { href: "/play", emoji: "🎮", label: "Jugar", en: "Play" },
    { href: "/explore", emoji: "🔍", label: "Explorar", en: "Explore" },
    { href: "/words", emoji: "⭐", label: "Mis palabras", en: "My words", inBar: "Palabras" },
    { href: "/grammar", emoji: "🧩", label: "Gramática", en: "Grammar" },
    { href: "/stories", emoji: "📖", label: "Historias", en: "Stories" },
    { href: "/life", emoji: "🗣️", label: "Vida real", en: "Real life" },
    { href: "/stats", emoji: "📈", label: "Estadísticas", en: "Statistics" },
    { href: "/settings", emoji: "⚙️", label: "Ajustes", en: "Settings" },
  ];

  // On a phone the nav is a bar at the bottom, with room for five: the first
  // four, and "Más", which opens the rest.
  const IN_BAR = 4;
  const inBar = NAV.slice(0, IN_BAR);
  const underMore = NAV.slice(IN_BAR);

  const isShellRoute = $derived(page.route?.id !== "/sidecar");
  // No bar in a session, nor in the placement quiz: it would take a tenth of
  // the screen, and a thumb that lands on it is on its way out.
  const inSession = $derived(page.route?.id === "/play" || page.route?.id === "/placement");
  const activeIdx = $derived.by(() => {
    const p = page.url.pathname;
    if (p.startsWith("/play")) return 1;
    // the sentences from subtitles are reached from there
    if (p.startsWith("/sentences")) return NAV.findIndex((n) => n.href === "/words");
    const idx = NAV.findIndex((n) => p === n.href || p.startsWith(`${n.href}/`));
    return idx === -1 ? 0 : idx;
  });

  const TAB =
    "flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 lying:flex-row lying:gap-1";

  /** of the nav, which is on every page and goes by itself */
  let navEnglish = $state(false);
  /** of the error on screen */
  let errorEnglish = $state(false);
  $effect(() => {
    if (failure.message === null) errorEnglish = false;
  });
  // Without a connection a round's voice fails too, and the next one's. The
  // strip about the answers says so already, and isn't in anybody's way.
  $effect(() => {
    if (unsent.answers > 0 && failure.message === unsent.trouble) failure.message = null;
  });

  let moreOpen = $state(false);
  let moreButton = $state<HTMLButtonElement>();
  afterNavigate(() => (moreOpen = false));
  $effect(() => {
    if (moreOpen) return closesOnBack(() => (moreOpen = false));
  });
  beforeNavigate((nav) => void stays(nav));

  function onKey(e: KeyboardEvent) {
    if (!moreOpen || e.key !== "Escape") return;
    e.preventDefault();
    moreOpen = false;
    moreButton?.focus();
  }

  // The bar beside the active link is one element that slides between them.
  // Its place is measured from the link itself, not worked out from an
  // assumed row height.
  let links: HTMLAnchorElement[] = $state([]);
  let barY = $state(0);
  let barSlides = $state(false);

  function placeBar() {
    const el = links[activeIdx];
    if (el) barY = el.offsetTop;
  }
  $effect(placeBar);

  // The slide is switched on only after the bar has been painted where it
  // belongs: the app can open on any page, and the bar must just be there,
  // not arrive from "Inicio". Two frames, because a transition switched on
  // before that first paint still runs from the bar's starting place.
  onMount(() => {
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => (barSlides = true));
    });
    return () => cancelAnimationFrame(frame);
  });
</script>

{#snippet name(item: NavItem)}
  <span class="min-w-0 leading-tight">
    {item.label}
    {#if navEnglish}<span class="block text-xs font-semibold text-tubo-500/90" lang="en">{item.en}</span>{/if}
  </span>
{/snippet}

{#snippet tab(emoji: string, label: string, active: boolean)}
  <span
    class="flex h-7 w-14 items-center justify-center rounded-full text-xl leading-none transition-colors lying:w-8 {active ? 'bg-white/15' : ''}"
    aria-hidden="true">{emoji}</span
  >
  <span class="text-xs {active ? 'font-extrabold' : 'font-semibold'}">{label}</span>
{/snippet}

<!-- the links are lower, or further apart, in a window of another size, and
  have no place at all while the nav is at the bottom -->
<svelte:window onresize={placeBar} onkeydown={onKey} />

{#if isShellRoute}
  <div class="flex min-h-dvh">
    <!-- `short:` packs it so that nine links fit the smallest window. With
      letters larger than any window has room for, it scrolls. -->
    <nav
      class="fixed bottom-0 left-0 top-0 z-40 flex w-[var(--nav-w)] flex-col gap-2 border-r border-white/10 bg-white/[0.03] overflow-y-auto px-4 py-5 backdrop-blur phone:hidden"
      aria-label="Navegación principal"
    >
      <a
        href="/"
        class="pressable mb-6 flex items-center gap-2.5 px-2 short:mb-4 touch:-my-0.5 touch:py-0.5"
        onclick={() => sfx.click()}
        aria-label="Tilde · inicio"
      >
        <span
          class="flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br from-grape-500 to-tubo-500 text-2xl font-black text-white shadow-lg shadow-grape-500/40"
          aria-hidden="true"
        >
          ~
        </span>
        <span class="text-2xl font-extrabold tracking-tight">Tilde</span>
      </a>

      <div class="relative flex flex-col gap-2 short:gap-1">
        <div
          class="absolute left-0 top-0 h-14 w-1.5 short:h-12 rounded-full bg-gradient-to-b from-grape-400 to-tubo-500
            {barSlides ? 'transition-transform duration-300 ease-out' : ''}"
          style="transform: translateY({barY}px)"
          aria-hidden="true"
        ></div>
        {#each NAV as item, i (item.href)}
          <a
            bind:this={links[i]}
            href={item.href}
            class="pressable relative flex h-14 items-center gap-3 rounded-2xl px-3 text-lg transition-colors short:h-12
              {i === activeIdx
              ? 'bg-white/10 font-bold text-white'
              : 'text-white/60 hover:bg-white/5 hover:text-white'}"
            aria-current={i === activeIdx ? "page" : undefined}
            onclick={() => sfx.click()}
          >
            <span class="w-6 text-center text-xl" aria-hidden="true">{item.emoji}</span>
            {@render name(item)}
          </a>
        {/each}
      </div>

      <div class="mt-auto flex items-center justify-between gap-2 px-3 pt-2 text-sm text-white/40">
        <p>español · es-ES</p>
        <EnglishButton bind:shown={navEnglish} />
      </div>
    </nav>

    {#if !inSession}
      <!-- The same nav on a phone. Its height is `--bar-h` in app.css, which
        is 0 while this isn't on the page. "Más" opens over the page, and so
        over whatever a page keeps in sight (z-40 and less). -->
      <nav
        class="bottom-bar fixed inset-x-0 z-[45] flex border-t border-white/10 bg-night-800 side:hidden"
        aria-label="Navegación principal"
      >
        {#each inBar as item, i (item.href)}
          <a
            href={item.href}
            class="{TAB} {i === activeIdx ? 'text-white' : 'text-white/60'}"
            aria-current={i === activeIdx ? "page" : undefined}
            onclick={() => sfx.click()}
          >
            {@render tab(item.emoji, item.inBar ?? item.label, i === activeIdx)}
          </a>
        {/each}
        <button
          bind:this={moreButton}
          type="button"
          class="{TAB} {moreOpen || activeIdx >= IN_BAR ? 'text-white' : 'text-white/60'}"
          aria-expanded={moreOpen}
          aria-controls="nav-more"
          onclick={() => {
            sfx.click();
            moreOpen = !moreOpen;
          }}
        >
          {@render tab("☰", "Más", moreOpen || activeIdx >= IN_BAR)}
        </button>
        <!-- after its button, so that Tab goes from one to the other -->
        <div
          id="nav-more"
          class="absolute bottom-full right-2 mb-2 w-60 rounded-3xl border border-white/15 bg-night-700 p-2 shadow-2xl {moreOpen ? 'anim-rise' : 'hidden'}"
        >
          {#each underMore as item, i (item.href)}
            {@const active = IN_BAR + i === activeIdx}
            <a
              href={item.href}
              class="pressable flex h-14 items-center gap-3 rounded-2xl px-4 text-lg lying:h-11 {active ? 'bg-white/10 font-bold text-white' : 'text-white/75'}"
              aria-current={active ? "page" : undefined}
              onclick={() => {
                sfx.click();
                // also when it is the page we are on, which is no navigation
                moreOpen = false;
              }}
            >
              <span class="w-6 text-center text-xl" aria-hidden="true">{item.emoji}</span>
              {@render name(item)}
            </a>
          {/each}
          <!-- the bar's own labels are named here too: down there is no room -->
          <div class="mt-1 flex items-center gap-3 border-t border-white/10 px-4 pb-1 pt-2.5">
            <p class="min-w-0 flex-1 text-xs leading-snug text-tubo-500/90" lang="en">
              {#if navEnglish}{inBar.map((item) => `${item.emoji} ${item.en}`).join(" · ")}{/if}
            </p>
            <EnglishButton bind:shown={navEnglish} />
          </div>
        </div>
      </nav>
      {#if moreOpen}
        <!-- a tap anywhere else closes it, and does nothing more -->
        <button
          type="button"
          tabindex="-1"
          class="fixed inset-0 z-[44] cursor-default bg-black/50 side:hidden"
          aria-label="Cerrar"
          onclick={() => (moreOpen = false)}
        ></button>
      {/if}
    {/if}

    <!-- min-w-0: as a flex item the page would otherwise grow to fit its
      widest row (a long session's progress dots) instead of letting that
      row shrink, and the window would scroll sideways -->
    <main class="ml-[var(--nav-w)] min-w-0 flex-1">
      <div class="mx-auto max-w-4xl px-10 phone:px-4"><Unsent class="mt-[calc(1rem+env(safe-area-inset-top,0px))]" /></div>
      {#key page.url.pathname}
        <!-- No out-transition: it kept the old page in the document, stacked
          on the new one, for as long as it ran. -->
        <div
          class="mx-auto max-w-4xl px-10 pb-[var(--pad-b)] pt-[var(--pad-t)] phone:pl-[max(1rem,env(safe-area-inset-left))] phone:pr-[max(1rem,env(safe-area-inset-right))]"
          in:fly={{ y: 14, duration: motion(220) }}
        >
          {@render children()}
        </div>
      {/key}
    </main>
  </div>
{:else}
  {@render children()}
{/if}

<!-- Badge toasts: above the page and the feedback pill, below dialogs and
  the error toast. The region is always there so a screen reader hears what
  is added to it; only the toasts themselves take clicks. -->
<div
  class="pointer-events-none fixed right-0 top-[calc(1.5rem+env(safe-area-inset-top,0px))] z-[60] flex flex-col items-center gap-2 px-4 {isShellRoute ? 'left-[var(--nav-w)]' : 'left-0'}"
  role="status"
  aria-live="polite"
>
  {#each toasts as t (t.id)}
    <button
      class="anim-pop pointer-events-auto rounded-2xl bg-night-800 text-left shadow-2xl"
      title="Cerrar"
      onclick={() => dismissToast(t.id)}
    >
      <span class="flex items-center gap-3 rounded-2xl border border-mango-500/50 bg-mango-500/10 px-6 py-3">
        <span class="anim-sparkle text-3xl" aria-hidden="true">🏅</span>
        <span>
          <span class="block font-extrabold text-mango-500">{t.badge.name.es}</span>
          <span class="block text-sm text-white/60">{t.badge.description.es}</span>
        </span>
      </span>
    </button>
  {/each}
</div>

<RecoveryNotice />

{#if failure.message}
  <!-- On a phone at the top: the foot of the screen has the buttons, and
    "Seguir" was under it. -->
  <div
    class="pointer-events-none fixed bottom-[calc(1.5rem+var(--bottom))] right-0 z-[9800] flex justify-center px-4 phone:bottom-auto phone:top-[calc(0.5rem+env(safe-area-inset-top,0px))] {isShellRoute ? 'left-[var(--nav-w)]' : 'left-0'}"
  >
    <div
      class="anim-pop pointer-events-auto flex w-full max-w-[40rem] items-start gap-4 rounded-3xl bg-coral-500 px-6 py-4 text-white shadow-2xl phone:flex-wrap phone:gap-2 phone:px-4"
      role="alert"
    >
      <div class="min-w-0 flex-1 phone:basis-full">
        <p class="text-lg font-extrabold">Algo ha fallado 😕<En text="Something went wrong" shown={errorEnglish} plain /></p>
        <p class="mt-0.5 break-words text-base text-white/90">
          {failure.message}
          <En text={errorInEnglish(failure.message)} shown={errorEnglish} plain />
        </p>
      </div>
      <button class="pressable shrink-0 rounded-2xl bg-white/20 px-4 py-2 font-bold hover:bg-white/30" onclick={() => location.reload()}>
        Recargar
        <En text="Reload" shown={errorEnglish} plain small />
      </button>
      <button
        class="shrink-0 rounded-full border border-white/40 px-2.5 py-1 text-sm font-extrabold tracking-wide {errorEnglish ? 'bg-white/30' : 'hover:bg-white/20'}"
        aria-pressed={errorEnglish}
        aria-label="En inglés"
        onclick={() => (errorEnglish = !errorEnglish)}
      >
        EN
      </button>
      <button class="shrink-0 px-1 py-2 text-xl font-black text-white/80 hover:text-white" aria-label="Cerrar" onclick={() => (failure.message = null)}>
        ✕
      </button>
    </div>
  </div>
{/if}
