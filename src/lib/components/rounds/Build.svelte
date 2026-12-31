<script lang="ts">
  import En from "$lib/components/En.svelte";
  import type { Round } from "$lib/contract";
  import { englishHere } from "$lib/english.svelte";
  import { norm } from "$lib/grading";
  import { tileFromKey, tileKey } from "$lib/keys";
  import type { OnAnswered } from "$lib/sessionFlow";
  import { sfx } from "$lib/sfx";

  type RoundT = Extract<Round, { type: "build" }>;

  let {
    round,
    onAnswered,
  }: {
    round: RoundT;
    onAnswered: OnAnswered;
  } = $props();

  interface Tile {
    id: number;
    word: string;
  }

  // svelte-ignore state_referenced_locally -- `round` is fixed for this component's lifetime (keyed by round index)
  const pool: Tile[] = $state(round.tiles.map((word, id) => ({ id, word })));
  let row = $state<number[]>([]);
  let checked = $state<null | boolean>(null);

  const answerText = $derived(norm(round.answer));
  const english = englishHere();

  function place(t: Tile) {
    if (checked !== null) return;
    pool.splice(
      pool.findIndex((x) => x.id === t.id),
      1,
    );
    row = [...row, t.id];
    sfx.pop();
  }

  function remove(tileId: number) {
    if (checked !== null) return;
    row = row.filter((id) => id !== tileId);
    pool.push({ id: tileId, word: round.tiles[tileId] });
    sfx.click();
  }

  function check() {
    if (checked !== null || row.length === 0) return;
    const attempt = row.map((id) => round.tiles[id]).join(" ");
    const ok = norm(attempt) === answerText;
    checked = ok;
    if (ok) sfx.correct(0);
    else sfx.wrong();
    onAnswered(ok, { given: attempt });
  }

  function onKey(e: KeyboardEvent) {
    // A tile keeps the key it was dealt with while others come and go, so
    // the keys of a whole sentence can be read off at once. The key of a
    // tile already placed does nothing: Backspace takes tiles back.
    const picked = tileFromKey(e, round.tiles.length);
    if (picked !== null) {
      const tile = pool.find((t) => t.id === picked);
      if (tile) place(tile);
      return;
    }
    if (e.key === "Backspace") {
      const last = row.at(-1);
      if (last !== undefined) remove(last);
      return;
    }
    // Enter on a focused tile places or removes that tile (its own click);
    // only an Enter with no button focused means "Comprobar"
    if (e.key !== "Enter" || e.target instanceof HTMLButtonElement) return;
    check();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto max-w-2xl">
  <h1 class="mb-2 text-center text-3xl font-extrabold phone:text-2xl">Construye la frase 🧩<En text="Build the sentence" /></h1>
  <p class="mb-6 text-center text-lg text-white/55 phone:mb-4">💡 {round.sentenceEn}</p>

  <div
    class="mb-5 flex flex-wrap content-start items-start gap-2.5 rounded-3xl border-2 border-dashed p-4 transition-colors phone:gap-2 phone:p-3
      {checked === null ? 'border-white/15 bg-white/[0.03]' : checked ? 'border-lime-500/70 bg-lime-500/10' : 'anim-shake border-coral-500/70 bg-coral-500/10'}"
    aria-label="Tu frase"
  >
    {#if row.length === 0}
      <!-- as tall as a tile (its padding and line), so the tray below stays
        where it is when the first word lands here -->
      <span class="py-2.5 text-xl text-white/30">{english.shown ? "Tap the words below…" : "Toca las palabras de abajo…"}</span>
    {/if}
    {#each row as tileId (tileId)}
      <button
        class="anim-pop rounded-2xl bg-grape-500/40 px-4 py-2.5 text-xl font-bold ring-1 ring-grape-400/50 hover:bg-coral-500/40 phone:px-3.5"
        title="Quitar palabra"
        disabled={checked !== null}
        onclick={() => remove(tileId)}
      >
        {round.tiles[tileId]}
      </button>
    {/each}
  </div>

  <div class="flex flex-wrap gap-2.5 phone:gap-2">
    {#each pool as t (t.id)}
      <button
        class="rounded-2xl border border-white/10 bg-white/8 px-4 py-2.5 text-xl font-bold hover:bg-white/15 phone:px-3.5"
        disabled={checked !== null}
        onclick={() => place(t)}
      >
        <span class="key-hint mr-2 text-sm font-black text-white/40" aria-hidden="true">{tileKey(t.id)}</span>{t.word}
      </button>
    {/each}
  </div>

  {#if checked === null}
    <button
      class="pressable mt-6 w-full rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110 disabled:opacity-40"
      disabled={row.length === 0}
      onclick={check}
    >
      Comprobar <span class="key-hint">(Enter)</span><En text="Check" plain small />
    </button>
    <p class="key-hint mt-3 text-center text-sm text-white/40" aria-hidden="true">Retroceso quita la última palabra<En text="Backspace takes back the last word" small /></p>
  {:else if !checked}
    <!-- "esperaba", not "era": the order of a Spanish sentence is often free,
      and the player's may be as good. It isn't held against the word. -->
    <p class="mt-4 text-center text-lg text-white/70">
      Tilde esperaba: <strong class="text-lime-500">{round.answer}</strong><En text="This is what Tilde expected." />
    </p>
  {/if}
</div>
