<script lang="ts">
  import { page } from "$app/state";
  import StoryList from "./StoryList.svelte";
  import StoryReader from "./StoryReader.svelte";

  // The list, or with `?id=` the story itself. One page for both, so that the
  // nav shows where the player is, and Back leads from a story to the list.
  const id = $derived(page.url.searchParams.get("id"));
  let run = $state(0);
</script>

{#if id}
  <!-- every reading gets a StoryReader of its own, as every session does -->
  {#key `${id}|${run}`}
    <StoryReader
      {id}
      onAgain={() => {
        run += 1;
        window.scrollTo(0, 0);
      }}
    />
  {/key}
{:else}
  <StoryList />
{/if}
