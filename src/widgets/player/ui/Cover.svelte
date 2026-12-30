<script lang="ts">
  import { Disc3 } from "@lucide/svelte"
  import type { Item, Song } from "../../../entities/music"
  import type { Player } from "../model/player.svelte"
  let { p, item, large = false }: { p: Player; item: Song | Item; large?: boolean } = $props()
  const sources = $derived.by(() => {
    void p.online
    const avatar = p.portrait(item)
    return [item.coverArt, avatar !== item.coverArt ? avatar : undefined].filter(
      (id): id is string => !!id,
    )
  })
  let id: string | undefined = $derived(sources[0])
  function advance(request: string) {
    if (request === id) id = request === sources[0] ? sources[1] : undefined
  }
  async function load(request: string) {
    try {
      return { request, url: await p.cover(request) }
    } catch {
      console.warn("Cover unavailable")
      advance(request)
    }
  }
  const src = $derived(id && load(id))
</script>

<span class={["cover", { large }]}>
  {#if src}
    {#await src then image}
      {#if image}
        <img alt="" loading="lazy" src={image.url} onerror={() => advance(image.request)} />
      {/if}
    {/await}
  {:else}
    <Disc3 />
  {/if}
</span>
