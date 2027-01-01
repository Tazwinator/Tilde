<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { api } from "$lib/api";
  import En from "$lib/components/En.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import type { Notice } from "$lib/contract";
  import { reportError } from "$lib/errors.svelte";

  // Tilde found the progress damaged, or gone, when it started. Said on
  // whatever page comes up first, and again on every visit until a button
  // says that it has been read. The player's phone is told the same
  // (`progress_replaced` in crates/tilde-server/src/ntfy.rs).
  let notice = $state<Notice | null>(null);
  onMount(async () => (notice = await api.notice()));

  async function read(then?: () => void) {
    notice = null;
    try {
      await api.noticeSeen();
      then?.();
    } catch (e) {
      reportError(e);
    }
  }

  const TITLES = {
    damaged: { es: "Tu progreso estaba dañado", en: "Your progress was damaged" },
    missing: { es: "Tu progreso no estaba en su sitio", en: "Your progress was gone" },
  };

  function when(unixSeconds: number, language: string): string {
    return new Date(unixSeconds * 1000).toLocaleString(language, { dateStyle: "long", timeStyle: "short" });
  }
</script>

{#if notice}
  <Modal open title={TITLES[notice.what]} onclose={() => (notice = null)}>
    <p class="text-lg text-white/70">
      {#if notice.recovered !== null}
        Hemos recuperado tu copia de seguridad del {when(notice.recovered, "es-ES")}. Lo que jugaste después no está en la copia.
        <En text={`Tilde has put back your backup from ${when(notice.recovered, "en-GB")}. What you played after that isn't in it.`} />
      {:else if notice.others}
        Empiezas con un progreso nuevo. Para recuperar el anterior, restaura una copia en Ajustes → Copias de seguridad.
        <En text="You have a fresh one. To get the old one back, restore a backup in Ajustes (Settings) → Copias de seguridad (Backups)." />
      {:else}
        Empiezas con un progreso nuevo, porque no hay ninguna copia de seguridad.
        <En text="You have a fresh one, because there is no backup." />
      {/if}
    </p>
    {#if notice.aside}
      <p class="mt-3 text-base text-white/60">
        No hemos borrado nada. El archivo dañado está aquí:<En text="Nothing was deleted. The damaged file is here:" />
        <span class="mt-1 block break-all font-mono text-sm">{notice.aside}</span>
      </p>
    {/if}
    <div class="mt-6 flex gap-3">
      <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20" onclick={() => void read()}>
        Entendido<En text="Got it" plain small />
      </button>
      {#if notice.recovered === null && notice.others}
        <button
          class="pressable flex-1 rounded-2xl bg-lime-500 py-3 text-lg font-extrabold text-night-900 hover:brightness-110"
          onclick={() => void read(() => void goto("/settings"))}
        >
          Ir a Ajustes<En text="To the settings" plain small />
        </button>
      {/if}
    </div>
  </Modal>
{/if}
