<script lang="ts">
  import { onMount, tick } from "svelte";
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import type { Bilingual, Piece, PieceLine } from "$lib/contract";
  import { ownEnglish } from "$lib/english.svelte";
  import { describe } from "$lib/errors";
  import { reportError } from "$lib/errors.svelte";
  import { errorInEnglish } from "$lib/errors";
  import { emptyLine, pastedLines, withPasted } from "$lib/life";
  import { sfx } from "$lib/sfx";

  // Writes a piece of the player's own. One of Tilde's is where theirs
  // starts from: it is copied, and stays as it was.
  let { from }: { from: string | null } = $props();

  let start = $state<Piece | null>(null);
  let ready = $state(false);
  let title = $state("");
  let lines = $state<PieceLine[]>([emptyLine()]);
  const english = ownEnglish();
  let error = $state<string | null>(null);
  let saving = $state(false);
  let asking = $state(false);
  let inputs: HTMLElement[] = $state([]);

  const HELP: Bilingual = {
    es: "Una frase en cada línea. También puedes pegar el texto entero. El inglés es opcional.",
    en: "One sentence on each line. You can also paste the whole text. The English is optional.",
  };
  const NOT_CHECKED: Bilingual = {
    es: "Tilde no corrige este texto. ¿Conoces a alguien que hable español? Pídele ayuda.",
    en: "Tilde doesn't correct this text. Do you know somebody who speaks Spanish? Ask them for help.",
  };

  onMount(async () => {
    if (from !== null) {
      const piece = (await api.listPieces()).find((p) => p.id === from);
      if (!piece) return void goto("/life", { replaceState: true });
      start = piece;
      title = piece.title.es;
      lines = piece.lines.map((l) => ({ say: { ...l.say }, act: l.act }));
    }
    ready = true;
  });

  const back = $derived(start ? `/life?piece=${encodeURIComponent(start.id)}` : "/life");

  async function focusLine(i: number) {
    await tick();
    inputs[i]?.focus();
  }

  function add(at: number) {
    lines.splice(at, 0, emptyLine());
    void focusLine(at);
  }

  function remove(i: number) {
    lines.splice(i, 1);
    if (lines.length === 0) lines.push(emptyLine());
  }

  function onPaste(e: ClipboardEvent, i: number) {
    const text = e.clipboardData?.getData("text") ?? "";
    // a single sentence is pasted as anywhere else
    if (pastedLines(text).length < 2) return;
    e.preventDefault();
    lines = withPasted(lines, i, text);
  }

  function onEnter(e: KeyboardEvent, i: number) {
    if (e.key !== "Enter" || e.isComposing) return;
    e.preventDefault();
    if (i + 1 < lines.length) void focusLine(i + 1);
    else add(i + 1);
  }

  async function save() {
    if (saving) return;
    saving = true;
    error = null;
    try {
      const piece = await api.savePiece(start?.own ? start.id : null, title, $state.snapshot(lines));
      sfx.pop();
      // in place of the editor: Back should not lead into it again
      await goto(`/life?piece=${encodeURIComponent(piece.id)}`, { replaceState: true });
    } catch (e) {
      error = describe(e);
    } finally {
      saving = false;
    }
  }

  async function erase() {
    asking = false;
    if (!start) return;
    try {
      await api.deletePiece(start.id);
      await goto("/life", { replaceState: true });
    } catch (e) {
      reportError(e);
    }
  }

  const INPUT = "w-full min-w-0 rounded-2xl border-2 border-white/15 bg-white/5 px-4 py-2.5 outline-none focus:border-grape-400";
</script>

{#if ready}
  <div class="flex flex-col gap-5" oninput={() => (error = null)}>
    <a href={back} class="pressable w-fit rounded-2xl bg-white/10 px-4 py-2 text-base font-bold hover:bg-white/20" onclick={() => sfx.click()}>← Volver<En text="Back" plain small /></a>

    <header class="flex items-start gap-4">
      <div class="min-w-0 flex-1">
        <h1 class="text-3xl font-extrabold phone:text-2xl">
          {start?.own ? "Cambiar tu texto" : "Escribe el tuyo"} ✏️<En text={start?.own ? "Change your text" : "Write your own"} />
        </h1>
        <p class="mt-1"><English text={HELP} class="text-lg text-white/70" /></p>
      </div>
      <EnglishButton />
    </header>

    <label class="block">
      <span class="text-lg font-bold">Título<En text="Title" /></span>
      <input type="text" bind:value={title} maxlength="80" lang="es" class="{INPUT} mt-1 text-xl font-bold" enterkeyhint="next" />
    </label>

    <ol class="flex flex-col gap-3">
      {#each lines as line, i (line)}
        <li class="card flex items-start gap-2 p-3">
          <span class="w-6 shrink-0 pt-3 text-center font-black text-white/40" aria-hidden="true">{i + 1}</span>
          <div class="flex min-w-0 flex-1 flex-col gap-2">
            <!-- Text areas that grow, so that a long line can be read whole on a phone -->
            <textarea
              bind:this={inputs[i]}
              bind:value={line.say.es}
              rows="1"
              maxlength="200"
              lang="es"
              aria-label="Frase {i + 1} en español"
              placeholder={english.shown ? "In Spanish" : "En español"}
              class="{INPUT} field-sizing-content resize-none text-lg font-bold"
              enterkeyhint="next"
              onpaste={(e) => onPaste(e, i)}
              onkeydown={(e) => onEnter(e, i)}
            ></textarea>
            <textarea
              bind:value={line.say.en}
              rows="1"
              maxlength="200"
              lang="en"
              aria-label="Frase {i + 1} en inglés"
              placeholder={english.shown ? "In English (optional)" : "En inglés (opcional)"}
              class="{INPUT} field-sizing-content resize-none text-base text-tubo-500/90"
              enterkeyhint="next"
              onkeydown={(e) => onEnter(e, i)}
            ></textarea>
            {#if line.act}
              <p class="px-1 text-base text-mango-500/90">👉 {line.act.es}<En text={line.act.en} small /></p>
            {/if}
          </div>
          <button class="pressable shrink-0 rounded-xl px-3 py-2.5 font-black text-white/50 hover:bg-white/10 hover:text-white" aria-label="Quitar la frase {i + 1}" onclick={() => remove(i)}>✕</button>
        </li>
      {/each}
    </ol>
    <button class="pressable rounded-2xl border-2 border-dashed border-white/20 px-5 py-3 text-lg font-bold hover:bg-white/5" onclick={() => add(lines.length)}>
      + Otra frase<En text="Another line" plain small />
    </button>

    <p><English text={NOT_CHECKED} class="text-base text-white/60" /></p>

    {#if error}
      <p class="rounded-2xl border border-mango-500/40 bg-mango-500/10 px-5 py-3 text-lg" role="alert">{error}<En text={errorInEnglish(error)} /></p>
    {/if}
    <div class="flex flex-wrap gap-3">
      <button
        class="pressable flex-1 rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-6 py-3.5 text-xl font-extrabold hover:brightness-110"
        disabled={saving}
        onclick={() => void save()}
      >
        Guardar<En text="Save" plain small />
      </button>
      {#if start?.own}
        <button class="pressable rounded-3xl bg-white/10 px-6 py-3.5 text-lg font-bold text-white/70 hover:bg-white/20" onclick={() => (asking = true)}>
          Borrar<En text="Delete" plain small />
        </button>
      {/if}
    </div>
  </div>
{/if}

<Modal open={asking} title={{ es: "¿Borrar este texto?", en: "Delete this text?" }} onclose={() => (asking = false)}>
  <p class="mb-5 text-lg text-white/80">«{title}» desaparece de tu lista. Los XP se quedan.<En text="It goes from your list. The XP stay." /></p>
  <div class="flex gap-3">
    <button class="pressable flex-1 rounded-2xl bg-white/10 px-4 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (asking = false)}>
      Cancelar<En text="Cancel" plain small />
    </button>
    <button class="pressable flex-1 rounded-2xl bg-coral-500 px-4 py-3 text-lg font-extrabold hover:brightness-110" onclick={() => void erase()}>
      Borrar<En text="Delete" plain small />
    </button>
  </div>
</Modal>
