<script lang="ts">
  import { Disc3 } from "@lucide/svelte"
  import type { Player } from "../model/player.svelte"
  let { p, id, large = false }: { p: Player; id?: string; large?: boolean } = $props()
  let failed = $state(false)
  let src = $derived.by(() => {
    void p.online
    return id ? p.cover(id) : undefined
  })
  $effect(() => {
    void src
    failed = false
  })
</script>

<span class={["cover", { large }]}>
  {#if src && !failed}
    {#await src then url}
      <img alt="" loading="lazy" src={url} onerror={() => (failed = true)} />
    {:catch}
      <Disc3 />
    {/await}
  {:else}
    <Disc3 />
  {/if}
</span>
