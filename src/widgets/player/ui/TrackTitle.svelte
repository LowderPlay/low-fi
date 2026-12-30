<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion"
  import { Heart, Globe } from "@lucide/svelte"
  import { sourceLabel, type Song } from "../../../entities/music"
  import type { Player } from "../model/player.svelte"
  let {
    p,
    song,
    mode = "row",
  }: {
    p: Player
    song: Song
    mode?: "row" | "mobile" | "desktop" | "expanded"
  } = $props()
  const label = $derived(sourceLabel(p.origins.get(song.id) ?? song.origin))

  function scrollTitle(text: HTMLElement) {
    const frame = text.parentElement!
    let motion: Animation | undefined
    const resize = new ResizeObserver(() => {
      motion?.cancel()
      const overflow = text.offsetWidth - frame.clientWidth
      if (overflow <= 0) return
      const duration = 2000 + overflow * 35
      const pause = 1000 / duration
      const end = "translateX(-" + overflow + "px)"
      motion = text.animate(
        {
          transform: ["translateX(0)", "translateX(0)", end, end],
          offset: [0, pause, 1 - pause, 1],
        },
        { duration, iterations: Infinity, direction: "alternate" },
      )
    })
    resize.observe(frame)
    resize.observe(text)
    return () => {
      resize.disconnect()
      motion?.cancel()
    }
  }
</script>

<span class="track-title">
  <strong class={{ title: mode === "expanded" }} title={song.title}>
    {#if mode !== "row" && !prefersReducedMotion.current}
      {#key song.id}<span class="moving" {@attach scrollTitle}>{song.title}</span>{/key}
    {:else}
      {song.title}
    {/if}
  </strong>
  {#if label}
    <span class="source" role="img" aria-label={label} title={label}><Globe size={13} /></span>
  {/if}
  {#if (mode === "row" || mode === "mobile") && p.liked(song)}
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
  .moving {
    display: block;
    width: max-content;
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
