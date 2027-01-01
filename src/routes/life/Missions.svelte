<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { api } from "$lib/api";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import { celebrate } from "$lib/celebrate.svelte";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import GiftCard from "$lib/components/GiftCard.svelte";
  import SayAloud from "$lib/components/SayAloud.svelte";
  import { confettiCenter } from "$lib/confetti";
  import type { Bilingual, How, LifeDone, MissionInfo, Missions, Place } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { reportError } from "$lib/errors.svelte";
  import { HOWS, missionNow, missionsByLevel, placeOf, PLACES, togglePlace } from "$lib/life";
  import { canRecord } from "$lib/mic";
  import { sfx } from "$lib/sfx";
  import Diary from "./Diary.svelte";

  let all = $state<Missions | null>(null);
  const now = $derived(all ? missionNow(all) : null);

  ownEnglish();
  /** what the card is showing: the mission, the recorder, "how did it go?", or what it earned */
  let step = $state<"mission" | "practise" | "tell" | "done">("mission");
  let done = $state<{ mission: MissionInfo; how: How; earned: LifeDone } | null>(null);
  let note = $state("");
  let busy = $state(false);
  let card = $state<HTMLElement>();
  let heading = $state<HTMLElement>();

  const NO_RUSH: Bilingual = { es: "Sin prisa: no caduca, y puedes cambiarla o dejarla.", en: "No rush: it doesn't run out, and you can change it or leave it." };
  const HOW_WAS_IT: Bilingual = { es: "¿Qué tal ha ido?", en: "How did it go?" };
  const ALL_THE_SAME: Bilingual = { es: "No hay respuesta mala. Lo importante es que lo has dicho.", en: "There is no wrong answer. What matters is that you said it." };
  const NOTE: Bilingual = { es: "¿Quieres apuntar algo? Por ejemplo, qué te han dicho.", en: "Do you want to write anything down? What they said to you, for example." };
  const HEAR: Bilingual = { es: "Puedes oír:", en: "You may hear:" };
  const THEN: Bilingual = { es: "Y puedes decir:", en: "And you can say:" };
  const NONE_LEFT: Bilingual = {
    es: "¡Ya las has dicho todas! Puedes elegir una de la lista y decirla otra vez.",
    en: "You've said them all! You can pick one from the list and say it again.",
  };
  const NO_PLACE: Bilingual = {
    es: "Ahora no quieres misiones de ningún sitio, y está bien. Toca un sitio cuando te apetezca.",
    en: "You don't want missions for anywhere at the moment, and that's fine. Tap a place whenever you feel like it.",
  };
  const WHERE: Bilingual = { es: "¿Dónde quieres hablar español? Toca para quitar o poner.", en: "Where do you want to speak Spanish? Tap to take a place away or put it back." };

  async function reload() {
    all = await api.missions();
  }
  $effect(() => {
    void reload();
  });
  onDestroy(stopAudio);

  // What the card shows next starts at its top, which on a phone is off the
  // screen by the time its buttons are reached.
  let shown = "mission";
  $effect(() => {
    if (step === shown) return;
    shown = step;
    if (card && card.getBoundingClientRect().top < 0) card.scrollIntoView({ block: "start" });
  });

  async function pick(id?: string) {
    sfx.click();
    stopAudio();
    all = await api.pickMission(id);
    done = null;
    step = "mission";
    // from its own button on the card, or from the list far below it
    await tick();
    if (id !== undefined || (card && card.getBoundingClientRect().top < 0)) card?.scrollIntoView({ block: "start" });
    heading?.focus({ preventScroll: true });
  }

  async function toggle(place: Place) {
    if (!all) return;
    sfx.click();
    all = await api.setMissionPlacesOff(togglePlace(all.placesOff, place));
    if (step !== "done") step = "mission";
  }

  async function tell(how: How) {
    if (!now || busy) return;
    busy = true;
    try {
      const mission = now;
      const earned = await api.finishMission(mission.id, how);
      done = { mission, how, earned };
      note = "";
      step = "done";
      if (earned.levelUp) sfx.levelUp();
      else sfx.fanfare();
      confettiCenter(earned.levelUp ? 160 : 80);
      celebrate(earned.newBadges);
      await reload();
      heading?.focus({ preventScroll: true });
    } catch (e) {
      reportError(e);
    } finally {
      busy = false;
    }
  }

  async function goOn() {
    const newest = all?.said[0];
    if (note.trim() !== "" && newest) await api.noteSaid(newest.id, note);
    await reload();
    done = null;
    step = "mission";
  }
</script>

{#snippet hear(text: Bilingual, look: string)}
  <div class="flex items-start gap-3">
    {#if all?.audioAvailable}
      <button
        type="button"
        class="pressable shrink-0 rounded-full bg-white/10 px-3 py-1 text-base hover:bg-white/20 touch:min-w-11"
        aria-label={`Escuchar «${text.es}»`}
        onclick={() => playRoundAudio(null, text.es)}
      >
        🔊
      </button>
    {/if}
    <p class="min-w-0"><English {text} class={look} /></p>
  </div>
{/snippet}

{#if all}
  <section aria-labelledby="missions" class="flex flex-col gap-4">
    <h2 id="missions" class="text-2xl font-extrabold">Una misión pequeña<En text="A small mission" /></h2>

    <div bind:this={card} class="card scroll-mt-4 p-6 phone:p-5">
      {#if step === "done" && done}
        <h3 bind:this={heading} tabindex="-1" class="anim-pop text-center text-3xl font-extrabold outline-none">
          ¡Dicho! {HOWS.find((h) => h.id === done?.how)?.emoji}<En text="Said!" />
        </h3>
        <p class="mt-2 text-center text-xl font-bold" lang="es">{done.mission.say.es}<En text={done.mission.say.en} /></p>
        <p class="mt-3 text-center text-2xl font-black text-grape-400">⚡ {done.earned.xp} XP</p>
        {#if done.earned.levelUp}
          <p class="anim-pop mx-auto mt-3 w-fit rounded-3xl bg-gradient-to-r from-mango-500 to-amber-500 px-6 py-3 text-center text-xl font-black text-night-900">
            🎉 ¡Nivel {done.earned.levelUp.level}! {done.earned.levelUp.name.es}
            <En text={`Level ${done.earned.levelUp.level}: ${done.earned.levelUp.name.en}`} plain />
          </p>
          {#if done.earned.levelUp.gift}
            <div class="mt-3"><GiftCard gift={done.earned.levelUp.gift} compact /></div>
          {/if}
        {/if}
        <label class="mt-5 block">
          <English text={NOTE} class="text-lg text-white/80" />
          <textarea
            bind:value={note}
            rows="2"
            maxlength="500"
            class="mt-2 w-full rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-3 text-lg outline-none focus:border-grape-400"
          ></textarea>
        </label>
        <div class="mt-4 flex items-center gap-3">
          <button
            class="pressable flex-1 rounded-2xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-5 py-3 text-lg font-extrabold hover:brightness-110"
            onclick={() => void goOn()}
          >
            {note.trim() === "" ? "Seguir" : "Guardar"}<En text={note.trim() === "" ? "Continue" : "Save"} plain small />
          </button>
          <EnglishButton />
        </div>
      {:else if now}
        {@const place = placeOf(now)}
        <div class="flex items-start gap-3">
          <div class="min-w-0 flex-1">
            <p class="text-sm font-bold text-white/60"><span aria-hidden="true">{place.emoji}</span> {place.name.es}<En text={place.name.en} small /></p>
            <p class="mt-1"><English text={now.when} class="text-lg text-white/80" /></p>
          </div>
          <EnglishButton />
        </div>

        <h3 bind:this={heading} tabindex="-1" class="mt-4 outline-none">
          <English text={now.say} class="text-3xl font-extrabold leading-snug text-balance [overflow-wrap:anywhere] phone:text-2xl" />
        </h3>

        {#if step === "practise"}
          <div class="mt-5">
            <SayAloud
              text={now.say.es}
              doneLabel={{ es: "Listo", en: "Done" }}
              leaveLabel={{ es: "Cerrar", en: "Close" }}
              onDone={() => (step = "mission")}
              onLeave={() => (step = "mission")}
            />
          </div>
        {:else if step === "tell"}
          <div class="anim-rise mt-5">
            <p class="text-center"><English text={HOW_WAS_IT} class="text-xl font-extrabold" /></p>
            <div class="mt-3 grid grid-cols-3 gap-3 phone:gap-2">
              {#each HOWS as how (how.id)}
                <button
                  class="pressable rounded-2xl bg-white/10 px-2 py-3 text-center text-base font-bold leading-tight hover:bg-white/20"
                  disabled={busy}
                  onclick={() => void tell(how.id)}
                >
                  <span class="block text-3xl" aria-hidden="true">{how.emoji}</span>
                  <English text={how.name} small />
                </button>
              {/each}
            </div>
            <p class="mt-3 text-center"><English text={ALL_THE_SAME} class="text-base text-white/60" /></p>
            <button class="pressable mx-auto mt-3 block rounded-2xl px-4 py-2 text-base font-bold text-white/60 hover:bg-white/10" onclick={() => (step = "mission")}>
              ← Volver<En text="Back" plain small />
            </button>
          </div>
        {:else}
          {#if all.audioAvailable}
            <div class="mt-4 flex flex-wrap gap-3">
              <button class="pressable rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 phone:px-4 phone:text-base" onclick={() => playRoundAudio(null, now.say.es)}>
                🔊 Escuchar<En text="Listen" plain small />
              </button>
              {#if canRecord}
                <button
                  class="pressable rounded-2xl bg-white/10 px-5 py-2.5 text-lg font-bold hover:bg-white/20 phone:px-4 phone:text-base"
                  onclick={() => {
                    sfx.click();
                    stopAudio();
                    step = "practise";
                  }}
                >
                  🎙️ Practicar<En text="Practise" plain small />
                </button>
              {/if}
            </div>
          {/if}

          {#if now.hear.length > 0}
            <div class="mt-5 flex flex-col gap-2 border-t border-white/10 pt-4">
              <p><English text={HEAR} class="text-base font-bold text-white/60" /></p>
              {#each now.hear as text (text.es)}
                {@render hear(text, "text-lg")}
              {/each}
            </div>
          {/if}
          {#if now.then}
            <div class="mt-4 flex flex-col gap-2">
              <p><English text={THEN} class="text-base font-bold text-white/60" /></p>
              {@render hear(now.then, "text-lg")}
            </div>
          {/if}

          <div class="mt-6 flex gap-3 max-sm:flex-col">
            <button
              class="pressable flex-1 rounded-2xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-5 py-3 text-lg font-extrabold hover:brightness-110"
              onclick={() => {
                sfx.click();
                step = "tell";
              }}
            >
              ¡Ya lo he dicho!
              <En text="I've said it!" plain small />
            </button>
            <button class="pressable flex-1 rounded-2xl bg-white/10 px-5 py-3 text-lg font-bold hover:bg-white/20" onclick={() => void pick()}>
              Otra misión
              <En text="Another mission" plain small />
            </button>
          </div>
          <p class="mt-3 text-center"><English text={NO_RUSH} class="text-base text-white/60" /></p>
        {/if}
      {:else}
        <div class="flex items-start gap-3">
          <p class="min-w-0 flex-1">
            <English text={all.placesOff.length === PLACES.length ? NO_PLACE : NONE_LEFT} class="text-lg" />
          </p>
          <EnglishButton />
        </div>
      {/if}
    </div>

    <EnglishPart>
      <div>
        <div class="flex items-start gap-3">
          <p class="min-w-0 flex-1"><English text={WHERE} class="text-base text-white/70" /></p>
          <EnglishButton />
        </div>
        <div class="mt-2 flex flex-wrap gap-2">
          {#each PLACES as place (place.id)}
            {@const on = !all.placesOff.includes(place.id)}
            <button
              class="pressable rounded-full border-2 px-4 py-1.5 text-base font-bold transition-colors
                {on ? 'border-grape-400 bg-grape-500/25' : 'border-white/10 bg-white/5 text-white/50'}"
              aria-pressed={on}
              onclick={() => void toggle(place.id)}
            >
              <span aria-hidden="true">{place.emoji}</span>
              {place.name.es}<En text={place.name.en} plain small />
            </button>
          {/each}
        </div>
      </div>

      <details class="card p-5">
        <summary class="cursor-pointer text-lg font-bold">Ver todas las misiones ({all.missions.length})<En text="See all the missions" /></summary>
        <EnglishPart>
          <div class="mt-3 flex justify-end"><EnglishButton /></div>
          {#each missionsByLevel(all.missions) as group (group.level)}
            <h3 class="mb-2 mt-4 first-of-type:mt-0"><English text={group.name} class="text-base font-bold text-white/60" /></h3>
            <ul class="flex flex-col gap-2">
              {#each group.missions as mission (mission.id)}
                <li>
                  <button
                    class="pressable flex w-full items-start gap-3 rounded-2xl px-4 py-2.5 text-left hover:bg-white/15 {mission.id === all.now ? 'bg-grape-500/25' : 'bg-white/5'}"
                    onclick={() => void pick(mission.id)}
                  >
                    <span aria-hidden="true">{placeOf(mission).emoji}</span>
                    <span class="min-w-0 flex-1"><English text={mission.say} class="text-lg font-bold" /></span>
                    {#if mission.saidAt !== null}<span class="text-lime-500" title="Ya la has dicho">✓</span>{/if}
                  </button>
                </li>
              {/each}
            </ul>
          {/each}
        </EnglishPart>
      </details>
    </EnglishPart>

    {#if all.said.length > 0}
      <Diary said={all.said} onChange={reload} />
    {/if}
  </section>
{/if}
