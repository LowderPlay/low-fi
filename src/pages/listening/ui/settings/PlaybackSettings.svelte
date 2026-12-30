<script lang="ts">
  import type { Player } from "../../../../widgets/player"
  let { p }: { p: Player } = $props()
</script>

<h3>Recommendations</h3>
<label class="setting">
  <span class="meta">
    Mix engine<small>Picks tracks for instant mixes and after your queue ends.</small>
  </span>
  <select
    value={p.engine}
    onchange={(event) => p.configure(event.currentTarget.value).catch((e) => p.tell(e))}
  >
    {#each p.engines as engine}
      <option value={engine.id}>{engine.label}</option>
    {/each}
  </select>
</label>
<h3>Server sharing</h3>
<label class="setting">
  <span class="meta">
    Now playing<small>Show the current track on your server while you listen.</small>
  </span>
  <input
    type="checkbox"
    checked={p.nowPlaying}
    onchange={(event) =>
      p.configure(p.engine, event.currentTarget.checked).catch((error) => p.tell(error))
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
