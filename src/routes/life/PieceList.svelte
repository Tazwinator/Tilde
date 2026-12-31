<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import type { Bilingual, Piece } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { plural } from "$lib/format";
  import { pieceMarks } from "$lib/life";
  import { sfx } from "$lib/sfx";

  let pieces = $state<Piece[] | null>(null);
  ownEnglish();

  const INTRO: Bilingual = {
    es: "Algo corto para aprender de memoria y hacer delante de otros. Practica una frase cada vez.",
    en: "Something short to learn by heart and perform in front of others. Practise one line at a time.",
  };
  const YOUR_OWN: Bilingual = {
    es: "Un brindis, un chiste, una historia… Puedes escribirlo con ayuda de alguien.",
    en: "A toast, a joke, a story… You can write it with somebody's help.",
  };

  $effect(() => {
    void api.listPieces().then((p) => (pieces = p));
  });

  function open(href: string) {
    sfx.click();
    void goto(href);
  }
</script>

{#if pieces}
  <section aria-labelledby="pieces" class="flex flex-col gap-4">
    <div class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h2 id="pieces" class="text-2xl font-extrabold">
          Para lucirte 🎤
          <En text="To show off" />
        </h2>
        <p class="mt-1"><English text={INTRO} class="text-lg text-white/70" /></p>
      </div>
      <EnglishButton />
    </div>

    <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      {#each pieces as piece (piece.id)}
        <li>
          <button
            class="card card-hover pressable flex h-full w-full flex-col items-start gap-1 p-5 text-left"
            onclick={() => open(`/life?piece=${encodeURIComponent(piece.id)}`)}
          >
            <span class="block w-full [overflow-wrap:anywhere]"><English text={piece.title} class="text-xl font-extrabold" /></span>
            {#if piece.about}
              <span class="block"><English text={piece.about} class="text-base text-white/70" /></span>
            {:else}
              <span class="block text-base text-white/70">✏️ {piece.lines[0]?.say.es}</span>
            {/if}
            <span class="mt-1 flex flex-wrap gap-2 text-sm font-semibold">
              <span class="whitespace-nowrap rounded-full bg-white/10 px-2.5 py-0.5 text-white/60">
                {plural(piece.lines.length, "frase", "frases")}<En text={plural(piece.lines.length, "line", "lines")} plain small />
              </span>
              {#each pieceMarks(piece) as mark (mark.emoji)}
                <span class="rounded-full bg-lime-500/20 px-2.5 py-0.5 text-lime-500">{mark.emoji} {mark.text.es}<En text={mark.text.en} plain small /></span>
              {/each}
            </span>
          </button>
        </li>
      {/each}
      <li>
        <button
          class="pressable flex h-full w-full flex-col items-start gap-1 rounded-3xl border-2 border-dashed border-white/20 p-5 text-left hover:bg-white/5"
          onclick={() => open("/life?edit=new")}
        >
          <span class="block text-xl font-extrabold">✏️ Escribe el tuyo<En text="Write your own" /></span>
          <span class="block"><English text={YOUR_OWN} class="text-base text-white/70" /></span>
        </button>
      </li>
    </ul>
  </section>
{/if}
