<script lang="ts">
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import { ownEnglish } from "$lib/english.svelte";
  import { errorInEnglish } from "$lib/errors";
  import { plural } from "$lib/format";
  import { outbox, unsent } from "$lib/unsent.svelte";

  // Some of what was answered hasn't reached Tilde, and it isn't about to. It
  // stands above the page, in its way and not over it: whoever plays on needs
  // all of the screen, and it may be there for a while.
  ownEnglish();
  let { class: place = "" }: { class?: string } = $props();
</script>

<div role="status">
  {#if unsent.trouble !== null && unsent.answers > 0}
    <div class="anim-rise {place} flex items-center gap-3 rounded-2xl border border-mango-500/50 bg-mango-500/10 px-4 py-2.5 text-left phone:flex-wrap phone:gap-2" data-unsent>
      <p class="min-w-0 flex-1 break-words text-base text-white/70 phone:basis-full">
        <strong class="text-mango-500">{plural(unsent.answers, "respuesta", "respuestas")} sin guardar.</strong>
        {unsent.trouble} Puedes seguir: Tilde lo intenta otra vez solo.
        <En text={`${plural(unsent.answers, "answer", "answers")} not saved yet. ${errorInEnglish(unsent.trouble) ?? unsent.trouble} You can go on: Tilde tries again by itself.`} />
      </p>
      <!-- the focus stays where it was, as with "EN": someone may be typing -->
      <button
        class="pressable shrink-0 rounded-2xl bg-white/10 px-4 py-2 text-base font-bold hover:bg-white/20"
        onmousedown={(e) => e.preventDefault()}
        onclick={() => outbox.retry()}
      >
        Reintentar<En text="Try again" plain small />
      </button>
      <EnglishButton />
    </div>
  {/if}
</div>
