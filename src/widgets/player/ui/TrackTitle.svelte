<script lang="ts">
  import { Heart } from "@lucide/svelte"
  import type { Song } from "../../../entities/music"
  import type { Player } from "../model/player.svelte"
  let { p, song }: { p: Player; song: Song } = $props()
</script>

<span class="track-title">
  <strong>{song.title}</strong>
  {#if p.liked(song)}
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
  .liked {
    color: var(--accent);
    display: inline-flex;
    flex: none;
  }
  .liked :global(svg) {
    width: 13px;
    height: 13px;
  }
</style>
