<script lang="ts">
  import type { Snippet } from "svelte"
  import { Disc3, Heart, ListPlus, Plus, Trash2, Download, Radio, X } from "@lucide/svelte"
  import type { Song } from "../../../entities/music"
  import type { Player } from "../model/player.svelte"
  import Cover from "./Cover.svelte"
  import TrackTitle from "./TrackTitle.svelte"
  let {
    p,
    song: s,
    queueKey,
    byline,
    albumOf,
    closeMenu,
  }: {
    p: Player
    song: Song
    queueKey?: string
    byline: Snippet<[Song, boolean]>
    albumOf: (song: Song) => void
    closeMenu: () => void
  } = $props()
  const origin = $derived(p.origins.get(s.id) ?? s.origin)
  const queue = $derived(p.downloads)
</script>

<div class="track sheet-heading">
  <Cover {p} item={s} /><span class="meta">
    <TrackTitle {p} song={s} />{@render byline(s, true)}
    {#if origin?.kind === "external"}<small>{origin.provider || "External track"}</small>{/if}
  </span><button class="icon" aria-label="Close" onclick={closeMenu}>
    <X />
  </button>
</div>
<button
  class="setting"
  onclick={() => {
    closeMenu()
    p.add(s, true)
  }}
>
  <ListPlus />Play next
</button>
<button
  class="setting"
  onclick={() => {
    closeMenu()
    p.add(s)
  }}
>
  <Plus />Add to queue
</button>
{#if queueKey}
  <button
    class="setting"
    onclick={() => {
      closeMenu()
      p.remove(queueKey!)
    }}
  >
    <Trash2 />Remove from queue
  </button>
{/if}
<button
  class="setting"
  onclick={() => {
    closeMenu()
    void p.favorite(s)
  }}
>
  <Heart fill={p.liked(s) ? "currentColor" : "none"} />{p.liked(s)
    ? "Remove from favorites"
    : "Favorite"}
</button>
<button
  class="setting"
  onclick={() => {
    closeMenu()
    if (p.status[s.id] === "downloaded") void queue?.remove(s)
    else if (queue?.ids.has(s.id)) queue.cancel(s.id)
    else if (!p.online && p.status[s.id] === "cached") void queue?.keepLocal(s)
    else queue?.enqueue([s])
  }}
>
  <Download />{p.status[s.id] === "downloaded"
    ? "Remove download"
    : queue?.ids.has(s.id)
      ? "Cancel download"
      : "Download"}
</button>
{#if p.online}
  <button
    class="setting"
    onclick={() => {
      closeMenu()
      p.instantMix(s)
    }}
  >
    <Radio />Start instant mix
  </button>
{/if}
{#if s.albumId}
  <button
    class="setting"
    onclick={() => {
      closeMenu()
      albumOf(s)
    }}
  >
    <Disc3 />Go to album
  </button>
{/if}
