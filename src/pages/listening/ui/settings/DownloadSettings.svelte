<script lang="ts">
  import type { Player } from "../../../../widgets/player"
  import type { Downloads } from "../../../../features/downloads"
  import Bitrate from "./Bitrate.svelte"
  let { p, queue }: { p: Player; queue: Downloads } = $props()
</script>

<h3>Automatic downloads</h3>
<label class="setting">
  <span class="meta">
    Save favorites<small>
      Download existing and new favorites. Removing a favorite keeps its download.
    </small>
  </span>
  <input type="checkbox" bind:checked={queue.plan.automatic} />
</label>
<h3>Download quality</h3>
<Bitrate label={p.session?.android ? "Wi-Fi" : "Wi-Fi & wired"} bind:rate={queue.plan.wifi} />
{#if p.session?.android}
  <Bitrate label="Mobile data" bind:rate={queue.plan.mobile} allowOff />
  <small class="facts">Choose Off to wait for Wi-Fi.</small>
{/if}
<p>
  Bitrate limits apply to new downloads if supported by your server. Download a track again to
  change its quality.
</p>
