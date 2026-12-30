<script lang="ts">
  import { skipThresholds } from "../../../../shared/api"
  import type { Player } from "../../../../widgets/player"
  let { p }: { p: Player } = $props()
</script>

{#if !p.session?.android}
  <h3>Volume</h3>
  <label class="setting">
    <span class="meta">
      Mouse wheel step<small>How much each scroll changes the volume over the slider.</small>
    </span>
    <select bind:value={p.settings.volumeStep}>
      {#each [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 25] as step}
        <option value={step}>{step}%</option>
      {/each}
    </select>
  </label>
{/if}
<h3>Recommendations</h3>
<label class="setting">
  <span class="meta">
    Mix engine<small>Picks tracks for instant mixes and after your queue ends.</small>
  </span>
  <select
    value={p.engine}
    onchange={(event) => p.configure({ engine: event.currentTarget.value }).catch((e) => p.tell(e))}
  >
    {#each p.engines as engine}
      <option value={engine.id}>{engine.label}</option>
    {/each}
  </select>
</label>
{#if p.engine === "personalized"}
  <label class="setting">
    <span class="meta">
      Skip threshold<small>
        After this much listening, even a skipped track can inspire recommendations.
      </small>
    </span>
    <select
      value={p.skipSeconds}
      onchange={(event) => {
        const select = event.currentTarget
        p.configure({ skipSeconds: Number(select.value) }).catch((error) => {
          select.value = String(p.skipSeconds)
          p.tell(error)
        })
      }}
    >
      {#each skipThresholds as seconds}
        <option value={seconds}>{seconds} s</option>
      {/each}
    </select>
  </label>
{/if}
<h3>Server sharing</h3>
<label class="setting">
  <span class="meta">
    Now playing<small>Show the current track on your server while you listen.</small>
  </span>
  <input
    type="checkbox"
    checked={p.nowPlaying}
    onchange={(event) =>
      p.configure({ nowPlaying: event.currentTarget.checked }).catch((error) => p.tell(error))
    }
  />
</label>
<label class="setting">
  <span class="meta">
    Scrobble plays<small>
      Send plays to your server. Offline plays sync when you reconnect. Turning this off clears
      unsent plays.
    </small>
  </span>
  <input
    type="checkbox"
    checked={p.scrobbling}
    onchange={(event) =>
      p.setScrobbling(event.currentTarget.checked).catch((error) => p.tell(error))
    }
  />
</label>
