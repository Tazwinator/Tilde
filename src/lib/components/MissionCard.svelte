<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Bilingual, MissionInfo } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { missionNow } from "$lib/life";
  import { sfx } from "$lib/sfx";

  // Something small to say in real life, now and then, on Home. "Ahora no"
  // is as good an answer as any, and gets a week of quiet.
  let mission = $state<MissionInfo | null>(null);
  let declined = $state(false);

  const TITLE: Bilingual = { es: "Una misión, si te apetece", en: "A mission, if you feel like it" };
  const FINE: Bilingual = {
    es: "Vale, sin problema. Las misiones están en «Vida real», y en Ajustes puedes quitarlas de aquí.",
    en: "OK, no problem. The missions are in “Real life”, and in Settings you can take them off this page.",
  };

  ownEnglish();

  $effect(() => {
    void api.missions().then((all) => (mission = all.propose ? missionNow(all) : null));
  });

  async function notNow() {
    sfx.click();
    await api.restMissions();
    declined = true;
  }
</script>

{#if mission}
  <section class="card p-5" aria-label={TITLE.es}>
    <div class="flex items-start gap-4 phone:gap-3">
      <span class="text-4xl" aria-hidden="true">🗣️</span>
      <div class="min-w-0 flex-1">
        {#if declined}
          <p role="status"><English text={FINE} class="text-lg text-white/80" /></p>
        {:else}
          <h2><English text={TITLE} class="text-xl font-extrabold" /></h2>
          <p class="mt-1"><English text={mission.when} class="text-lg text-white/70" /></p>
          <p class="mt-1"><English text={{ es: `«${mission.say.es}»`, en: mission.say.en }} class="text-xl font-bold" /></p>
        {/if}
      </div>
      <EnglishButton />
    </div>
    {#if !declined}
      <div class="mt-4 flex gap-3">
        <button
          class="pressable flex-1 rounded-2xl bg-white/15 px-4 py-2.5 text-lg font-extrabold hover:bg-white/25"
          onclick={() => {
            sfx.click();
            void goto("/life");
          }}
        >
          Verla →<En text="See it" plain small />
        </button>
        <button class="pressable flex-1 rounded-2xl px-4 py-2.5 text-lg font-bold text-white/60 hover:bg-white/10 hover:text-white" onclick={() => void notNow()}>
          Ahora no<En text="Not now" plain small />
        </button>
      </div>
    {/if}
  </section>
{/if}
