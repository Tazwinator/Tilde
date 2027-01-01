<script lang="ts">
  import type { Snippet } from "svelte";
  import { beforeNavigate } from "$app/navigation";
  import { hold, stays, strays } from "$lib/back";
  import En from "$lib/components/En.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import type { Bilingual } from "$lib/contract";

  // Asks before Back, or a link, throws out what the player has begun. For a
  // page that keeps it nowhere else; a session has an exit of its own.
  let {
    midway,
    title,
    children,
  }: {
    /** there is something to lose */
    midway: boolean;
    title: Bilingual;
    /** what is lost */
    children: Snippet;
  } = $props();

  let go = $state<(() => void) | null>(null);
  let sure = false;

  beforeNavigate((nav) => {
    if (stays(nav) || !midway || sure || !strays(nav)) return;
    go = hold(nav);
  });
  function leave() {
    const on = go;
    sure = true;
    // closed first: Back closes what is open, and this may be one
    go = null;
    on?.();
  }
</script>

<Modal open={go !== null && midway} {title} onclose={() => (go = null)}>
  <p class="text-lg text-white/70">{@render children()}</p>
  <div class="mt-6 flex gap-3">
    <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (go = null)}>
      Seguir aquí<En text="Stay here" plain small />
    </button>
    <button
      class="pressable flex-1 rounded-2xl bg-coral-500 py-3 text-lg font-extrabold text-white hover:brightness-110"
      onclick={leave}
    >
      Salir<En text="Leave" plain small />
    </button>
  </div>
</Modal>
