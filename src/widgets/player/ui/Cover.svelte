<script lang="ts">
  import { Disc3 } from "@lucide/svelte"
  import type { Item, Song } from "../../../entities/music"
  import type { Player } from "../model/player.svelte"
  let { p, item, large = false }: { p: Player; item: Song | Item; large?: boolean } = $props()
  const src = $derived(p.cover(item))
</script>

<span class={["cover", { large }]}>
  {#if src}
    {#await src then image}
      {#if image}
        <img alt="" loading="lazy" src={image.url} onerror={image.unavailable} />
      {/if}
    {/await}
  {:else}
    <Disc3 />
  {/if}
</span>
