<script lang="ts">
  import { page } from "$app/state";
  import { loadNewest } from "$lib/newest";
  import PlaySession from "./PlaySession.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";

  // Every session gets a PlaySession of its own. Another `?kind=` (the nav's
  // bare "Jugar" while a quick session is up) or "Otra" changes the key, and
  // the old instance is torn down whole: there is no state to reset by hand.
  const requested = $derived(page.url.searchParams.get("kind"));
  // the check of a verb tense, from Gramática
  const tense = $derived(page.url.searchParams.get("tense"));
  // the questions of a grammar lesson, from the lesson
  const lesson = $derived(page.url.searchParams.get("lesson"));
  let run = $state(0);

  function again() {
    run += 1;
    // the layout sees to this where the address changes
    void loadNewest();
  }
</script>

<PageTitle is="Sesión" />

{#key `${requested}|${tense}|${lesson}|${run}`}
  <PlaySession {requested} {tense} {lesson} onAgain={again} />
{/key}
