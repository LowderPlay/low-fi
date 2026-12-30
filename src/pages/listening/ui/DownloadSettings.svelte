<script lang="ts">
  import type { Player } from "../../../widgets/player"
  import type { Downloads } from "../../../features/downloads"
  let { p, queue }: { p: Player; queue: Downloads } = $props()
</script>

<label class="setting">
  Auto-download favorites<span class="space"></span
  ><input type="checkbox" bind:checked={queue.plan.automatic} />
</label>
<p>Save existing and new favorites. Removing a favorite keeps its completed download.</p>
<h3>Download quality</h3>
<label class="setting">
  {p.session?.android ? "Wi-Fi" : "Wi-Fi & wired"}<span class="space"></span>
  <select bind:value={queue.plan.wifi}>
    <option value={0}>Server default</option>
    {#each [96, 128, 192, 256, 320] as rate}
      <option value={rate}>{rate} kbps</option>
    {/each}
  </select>
</label>
{#if p.session?.android}
  <label class="setting">
    Mobile data<span class="space"></span>
    <select bind:value={queue.plan.mobile}>
      <option value={-1}>Off</option>
      <option value={0}>Server default</option>
      {#each [96, 128, 192, 256, 320] as rate}
        <option value={rate}>{rate} kbps</option>
      {/each}
    </select>
  </label>
  <p>With mobile data off, downloads wait for Wi-Fi.</p>
{/if}
<p>
  Bitrate limits apply to new downloads when supported by your server. To change a saved track’s
  quality, remove it and download it again.
</p>
