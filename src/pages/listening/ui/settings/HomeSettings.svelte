<script lang="ts">
  import type { Player } from "../../../../widgets/player"
  import { homeMixes } from "../../../../features/browse"
  import type { Item } from "../../../../entities/music"
  let { p, playlists }: { p: Player; playlists: Item[] } = $props()
  const keys = Object.keys(homeMixes) as (keyof typeof homeMixes)[]
  function toggle(id: string) {
    if (!p.session) return
    const hidden = new Set(p.hiddenNaviBeat)
    if (hidden.has(id)) hidden.delete(id)
    else hidden.add(id)
    p.hiddenNaviBeat = [...hidden]
    localStorage.setItem(p.session.key + ":hiddenNaviBeat", JSON.stringify(p.hiddenNaviBeat))
  }
  const sections = [
    ["favoriteRows", "Favorites"],
    ["playlistRows", "Playlists"],
    ["shuffleRows", "Library shuffle"],
  ] as const
</script>

<h3>Made for you · Low-fi</h3>
{#each keys as key}
  <label class="setting">
    <span class="meta">{homeMixes[key].name}<small>{homeMixes[key].notes}</small></span>
    <input type="checkbox" bind:checked={p.settings[key]} />
  </label>
{/each}
<label class="setting">
  <span class="meta">Current track mix<small>Show “Based on” suggestions on Home.</small></span>
  <input type="checkbox" bind:checked={p.settings.basedOn} />
</label>
{#if playlists.length}
  <h3>Made for you · NaviBeat</h3>
  <p>Hidden mixes stay in Playlists.</p>
  {#each playlists as item (item.id)}
    <label class="setting">
      <span class="meta">{item.name}</span>
      <input
        type="checkbox"
        checked={!p.hiddenNaviBeat.includes(item.id)}
        onchange={() => toggle(item.id)}
      />
    </label>
  {/each}
{/if}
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
