<script lang="ts">
  import type { Player } from "../../../../widgets/player"
  let { p }: { p: Player } = $props()
  const colors = [
    ["Apricot", "#ff9367"],
    ["Pink", "#f6a8cb"],
    ["Lavender", "#c1abff"],
    ["Blue", "#8ebdff"],
    ["Mint", "#83e1bd"],
  ]
</script>

<h3>Accent color</h3>
<label class="setting">
  <span class="meta">Match cover art<small>Choosing a color turns matching off.</small></span>
  <input type="checkbox" bind:checked={p.settings.adaptive} />
</label>
{#each colors as [name, c]}
  <button
    class="swatch"
    aria-label={name}
    aria-pressed={!p.settings.adaptive && p.settings.accent === c}
    style:background={c}
    onclick={() => {
      p.settings.accent = c
      p.settings.adaptive = false
    }}
  ></button>
{/each}
<label class="setting">
  Custom color<input
    type="color"
    bind:value={p.settings.accent}
    onchange={() => (p.settings.adaptive = false)}
  />
</label>
<h3>Cover art</h3>
<label class="setting">
  <span class="meta">
    Artist photos<small>Use the artist’s photo when a cover is missing.</small>
  </span>
  <input type="checkbox" bind:checked={p.settings.artistFallback} />
</label>

<style>
  .swatch[aria-pressed="true"] {
    box-shadow:
      0 0 0 2px var(--panel),
      0 0 0 4px currentColor;
  }
</style>
