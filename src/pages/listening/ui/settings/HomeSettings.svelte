<script lang="ts">
  import type { Player } from "../../../../widgets/player"
  let { p }: { p: Player } = $props()
  const sections = [
    ["favoriteRows", "Favorites"],
    ["playlistRows", "Playlists"],
    ["shuffleRows", "Library shuffle"],
  ] as const
</script>

<h3>Made for you</h3>
<label class="setting">
  <span class="meta">Current track mix<small>Show “Based on” suggestions on Home.</small></span>
  <input type="checkbox" bind:checked={p.settings.basedOn} />
</label>
<h3>Rows per page</h3>
{#each sections as [key, label]}
  <label class="setting">
    {label}
    <select aria-label={label + " rows per page"} bind:value={p.settings[key]}>
      {#if key === "favoriteRows"}<option value={0}>Auto</option>{/if}
      {#each Array(12) as _, i}<option value={i + 1}>{i + 1}</option>{/each}
    </select>
  </label>
{/each}
