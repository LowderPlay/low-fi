<script lang="ts">
  import type { Player } from "../../../widgets/player"
  import { tick } from "svelte"
  let { p }: { p: Player } = $props()
</script>

<label class="setting">
  Size limit<span class="space"></span>
  <select
    bind:value={p.settings.limit}
    onchange={() =>
      void tick()
        .then(() => p.applyLimit())
        .catch((e) => p.tell(e))
    }
  >
    {#each [128, 256, 512, 1024, 2048, 4096, 8192] as size}
      <option value={size}>{size >= 1024 ? size / 1024 + " GB" : size + " MB"}</option>
    {/each}
  </select>
</label>
<p>Older temporary files are removed automatically. Downloads are kept separately.</p>
<h3>Audio quality</h3>
{#each ["wifiRate", "cellularRate"] as key}
  {#if key === "wifiRate" || p.session?.android}
    <label class="setting">
      {key === "cellularRate" ? "Mobile data" : p.session?.android ? "Wi-Fi" : "Wi-Fi & wired"}<span
        class="space"
      ></span>
      <select
        bind:value={p.settings[key as "wifiRate" | "cellularRate"]}
        onchange={() =>
          void tick()
            .then(() => p.applyQuality())
            .catch((e) => p.tell(e))
        }
      >
        <option value={0}>Server default</option>
        {#each [96, 128, 192, 256, 320] as rate}
          <option value={rate}>{rate} kbps</option>
        {/each}
      </select>
    </label>
  {/if}
{/each}
<p>
  Applies to new streams and prefetched tracks. Your server may use a lower bitrate or ignore the
  limit.
</p>
{#if p.session?.android}
  <label class="setting">
    Cellular prefetch<span class="space"></span
    ><select bind:value={p.settings.mobile} onchange={() => void tick().then(() => p.prefetch())}>
      {#each [0, 1, 2] as n}<option value={n}>{n ? n + " ahead" : "Off"}</option>{/each}
    </select>
  </label>
  <p>Fetching the next tracks uses mobile data.</p>
{/if}
