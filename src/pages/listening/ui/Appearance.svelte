<script lang="ts">
  import type { Player } from "../../../widgets/player"

  let { p }: { p: Player } = $props()
</script>

<label class="setting">
  Match album art<span class="space"></span
  ><input type="checkbox" bind:checked={p.settings.adaptive} />
</label>
<h3>Accent color</h3>
{#each ["#ff9367", "#f6a8cb", "#c1abff", "#8ebdff", "#83e1bd"] as c}
  <button
    class="swatch"
    aria-label={c}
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
