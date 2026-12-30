<script lang="ts">
  import type { Player } from "../../../../widgets/player"
  import { tick } from "svelte"
  import Bitrate from "./Bitrate.svelte"
  let { p }: { p: Player } = $props()

  function apply(update: () => Promise<void>) {
    void tick()
      .then(update)
      .catch((e) => p.tell(e))
  }
  function quality() {
    apply(() => p.applyQuality())
  }
</script>

<h3>Streaming quality</h3>
<Bitrate
  label={p.session?.android ? "Wi-Fi" : "Wi-Fi & wired"}
  bind:rate={p.settings.wifiRate}
  change={quality}
/>
{#if p.session?.android}
  <Bitrate label="Mobile data" bind:rate={p.settings.cellularRate} change={quality} />
{/if}
<p>Bitrate limits apply to new streams and preloaded tracks if supported by your server.</p>
{#if p.session?.android}
  <h3>Mobile data</h3>
  <label class="setting">
    <span class="meta">Preload tracks<small>Use mobile data to load upcoming tracks.</small></span>
    <select bind:value={p.settings.mobile} onchange={() => apply(() => p.configure())}>
      <option value={0}>Off</option>
      <option value={1}>1 track</option>
      <option value={2}>2 tracks</option>
    </select>
  </label>
{/if}
<h3>Playback cache</h3>
<label class="setting">
  <span class="meta">
    Cache limit<small>Older tracks are cleared first. Downloads are kept.</small>
  </span>
  <select bind:value={p.settings.limit} onchange={() => apply(() => p.applyLimit())}>
    {#each [128, 256, 512, 1024, 2048, 4096, 8192] as size}
      <option value={size}>{size >= 1024 ? size / 1024 + " GB" : size + " MB"}</option>
    {/each}
  </select>
</label>
