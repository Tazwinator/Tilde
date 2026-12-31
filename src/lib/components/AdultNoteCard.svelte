<script lang="ts">
  import { ONLY_THERE, strengthOf } from "$lib/adults";
  import En from "$lib/components/En.svelte";
  import English from "$lib/components/English.svelte";
  import type { AdultNote } from "$lib/contract";

  // What to know about a word that is only for adults before saying it: how
  // strong it is, who says it, and of a slur, who it hurts.
  let {
    note,
    away = false,
    class: look = "",
  }: {
    note: AdultNote;
    /** not in a session: it says in which one the word comes up */
    away?: boolean;
    class?: string;
  } = $props();
</script>

<div class="rounded-2xl border p-4 text-left short:px-4 short:py-2.5 phone:p-3 {note.against ? 'border-coral-500/60 bg-coral-500/15' : 'border-white/10 bg-white/5'} {look}">
  <p class="text-lg font-extrabold {note.against ? 'text-coral-500' : ''}"><English text={strengthOf(note)} /></p>
  {#if note.against}
    <p class="text-base font-bold">Apréndelo para entenderlo, no para decirlo.<En text="Learn it to understand it, not to say it." /></p>
  {/if}
  <p class="mt-1 text-base short:mt-0"><English text={note.text} class="text-white/75" /></p>
  {#if away}
    <p class="mt-2 text-base"><English text={ONLY_THERE} class="text-white/50" /></p>
  {/if}
</div>
