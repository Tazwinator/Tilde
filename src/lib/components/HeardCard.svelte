<script lang="ts">
  import En from "$lib/components/En.svelte";
  import { sfx } from "$lib/sfx";

  // On Home: the shortest way from hearing something to having it noted down.
</script>

<a href="/words?add=" class="card card-hover pressable group flex items-center gap-4 px-5 py-3.5 phone:px-4" onclick={() => sfx.click()}>
  <span class="text-3xl" aria-hidden="true">👂</span>
  <span class="min-w-0 flex-1 text-lg font-bold">¿Has oído una palabra nueva? <span class="font-normal text-white/70">Apúntala</span><En text="Heard a new word? Write it down" /></span>
  <span class="text-2xl text-white/30 transition-transform group-hover:translate-x-1" aria-hidden="true">→</span>
</a>
