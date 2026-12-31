<script lang="ts">
  import { playRoundAudio } from "$lib/audio";
  import English from "$lib/components/English.svelte";
  import type { SaidWord } from "$lib/contract";
  import { bare, caught, CAUGHT, inItsPlace, LISTENING } from "$lib/said";

  // Which words Tilde understood of a sentence said aloud. It is no mark:
  // nothing here is red, wrong or counted, and what wasn't understood says
  // more only if the player taps it.
  let {
    words,
  }: {
    /** null while Tilde is still listening */
    words: SaidWord[] | null;
  } = $props();

  let asked = $state<number | null>(null);
  $effect(() => {
    void words;
    asked = null;
  });

  function ask(i: number) {
    asked = i;
    playRoundAudio(null, bare(words?.[i].text ?? ""));
  }
</script>

<div class="rounded-2xl border-2 border-white/10 bg-white/5 px-4 py-3 text-center text-balance" role="status">
  {#if words === null}
    <p class="animate-pulse"><English text={LISTENING} class="text-base text-white/60" /></p>
  {:else}
    {@const all = caught(words)}
    {#if all === "most"}
      <p class="text-xl font-bold leading-relaxed [overflow-wrap:anywhere] phone:text-lg" lang="es">
        {#each words as word, i (i)}
          {#if word.understood}
            <span class="text-lime-500">{word.text}</span>
          {:else}
            <button
              type="button"
              class="relative rounded-md underline decoration-dotted decoration-2 underline-offset-4 after:absolute after:-inset-1.5 hover:bg-white/10
                {asked === i ? 'text-white decoration-mango-500' : 'text-white/70 decoration-white/40'}"
              onclick={() => ask(i)}>{word.text}</button
            >
          {/if}{" "}
        {/each}
      </p>
    {/if}
    <p class={all === "most" ? "mt-1.5" : ""}>
      {#if asked !== null && words[asked]}
        <English text={inItsPlace(words[asked])} class="text-base text-white/85" />
      {:else}
        <English text={CAUGHT[all]} class={all === "all" ? "text-lg font-bold text-lime-500" : "text-base text-white/70"} />
      {/if}
    </p>
  {/if}
</div>
