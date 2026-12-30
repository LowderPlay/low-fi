<script lang="ts">
  import { X, RefreshCw, Pause, Play } from "@lucide/svelte"
  import type { Downloads } from "../../../features/downloads"
  import type { Player } from "../model/player.svelte"
  import type { Credit } from "../../../entities/music"
  import Cover from "./Cover.svelte"
  import TrackTitle from "./TrackTitle.svelte"
  import Artists from "./Artists.svelte"
  let { p, queue, artist }: { p: Player; queue: Downloads; artist: (credit: Credit) => void } =
    $props()
</script>

{#if queue.pending.length}
  <div class="setting">
    <span>
      {typeof queue.policy === "string" ? queue.policy : queue.active ? "Downloading" : "Pending"} ·
      {queue.pending.length}
    </span>
    <span class="space"></span>
    <button class="link" onclick={() => (queue.plan.paused = !queue.plan.paused)}>
      {#if queue.plan.paused}<Play />Resume{:else}<Pause />Pause{/if}
    </button>
  </div>
  {#each queue.pending as song (song.id)}
    {const failure = $derived(queue.errors.get(song.id))}
    <div class="track">
      <div class="rowmain">
        <Cover {p} id={song.coverArt} />
        <span class="meta">
          <TrackTitle {p} {song} />
          <small>
            <Artists item={song} open={artist} /> ·
            {failure ? "Failed" : song.id === queue.active ? "Downloading" : "Queued"}
          </small>
        </span>
      </div>
      {#if failure}
        <button
          class="icon"
          aria-label={"Retry " + song.title}
          title={failure}
          onclick={() => queue.retry(song.id)}
        >
          <RefreshCw />
        </button>
      {:else if song.id === queue.active}
        <RefreshCw class="spin" />
      {/if}
      <button
        class="icon"
        aria-label={"Cancel " + song.title}
        onclick={() => queue.cancel(song.id)}
      >
        <X />
      </button>
    </div>
  {/each}
{:else}
  <p>No pending downloads.</p>
  {#if queue.plan.paused}
    <button class="link" onclick={() => (queue.plan.paused = false)}>
      <Play /> Resume downloads
    </button>
  {/if}
{/if}
