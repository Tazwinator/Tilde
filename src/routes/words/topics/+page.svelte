<script lang="ts">
  import { page } from "$app/state";
  import TopicList from "./TopicList.svelte";
  import TopicWords from "./TopicWords.svelte";

  // The topics to pick from, or with `?id=` the words of one of them.
  const id = $derived(page.url.searchParams.get("id"));
</script>

{#if id}
  {#key id}
    <TopicWords {id} />
  {/key}
{:else}
  <TopicList />
{/if}
