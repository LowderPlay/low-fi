<script lang="ts">
  import { credits } from "../../../entities/music"
  import type { Song, Credit } from "../../../entities/music"
  let {
    item,
    open,
  }: { item: Pick<Song, "artist" | "artists" | "artistId">; open: (c: Credit) => void } = $props()
</script>

{#each credits(item) as credit, i}
  {#if i}{", "}{/if}<a
    class="entity"
    href={"#artist/" + encodeURIComponent(credit.id || credit.name)}
    onclick={(e) => {
      e.preventDefault()
      open(credit)
    }}
  >
    {credit.name}
  </a>
{/each}
