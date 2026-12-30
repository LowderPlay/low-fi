<script lang="ts">
  import { Heart, Globe } from "@lucide/svelte"
  import { sourceLabel, type Song } from "../../../entities/music"
  import type { Player } from "../model/player.svelte"
  let { p, song, expanded = false }: { p: Player; song: Song; expanded?: boolean } = $props()
  const label = $derived(sourceLabel(p.origins.get(song.id) ?? song.origin))
</script>

<span class="track-title">
  <strong class={{ title: expanded }}>{song.title}</strong>
  {#if label}
    <span class="source" role="img" aria-label={label} title={label}><Globe size={13} /></span>
  {/if}
  {#if !expanded && p.liked(song)}
    <span class="liked" role="img" aria-label="Favorite">
      <Heart fill="currentColor" size={13} />
    </span>
  {/if}
</span>

<style>
  .track-title {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .source {
    color: var(--dim);
    display: inline-flex;
    flex: none;
  }
  .liked {
    color: var(--accent);
    display: inline-flex;
    flex: none;
  }
  .source :global(svg),
  .liked :global(svg) {
    width: 13px;
    height: 13px;
  }
</style>
