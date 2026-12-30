<script lang="ts">
  import { Volume2, VolumeX, ListMusic } from "@lucide/svelte"
  import type { Player } from "../model/player.svelte"
  import { clock } from "../../../entities/music"
  let { p, queue }: { p: Player; queue: () => void } = $props()
  let volume = $state(Number(localStorage.getItem("volume") ?? 1))
  let previous = 1
  let preview = $state<number>()
  $effect(() => {
    p.audio.volume = volume
    localStorage.setItem("volume", String(volume))
    if (volume > 0) previous = volume
  })
</script>

<div class="volume">
  <button
    class="icon"
    aria-label={volume ? "Mute" : "Unmute"}
    onclick={() => (volume = volume ? 0 : previous)}
  >
    {#if volume}<Volume2 />{:else}<VolumeX />{/if}
  </button>
  <input
    aria-label="Volume"
    aria-valuetext={Math.round(volume * 100) + "%"}
    title={Math.round(volume * 100) + "%"}
    type="range"
    min="0"
    max="1"
    step=".01"
    bind:value={volume}
    onwheel={(event) => {
      if (event.ctrlKey || !event.deltaY) return
      event.preventDefault()
      const slider = event.currentTarget
      if (event.deltaY < 0) slider.stepUp(p.settings.volumeStep)
      else slider.stepDown(p.settings.volumeStep)
      volume = slider.valueAsNumber
    }}
  />
  <button class="icon" aria-label="Open queue" onclick={queue}><ListMusic /></button>
</div>
<label class="scrub">
  <small>{clock(preview ?? p.seconds)}</small>
  <input
    aria-label="Seek in track"
    type="range"
    min="0"
    max={p.duration || 1}
    step=".1"
    disabled={!p.duration}
    value={preview ?? p.seconds}
    aria-valuetext={clock(preview ?? p.seconds)}
    oninput={(e) => (preview = +e.currentTarget.value)}
    onpointercancel={() => (preview = undefined)}
    onchange={(e) => {
      p.seek(+e.currentTarget.value)
      preview = undefined
    }}
  />
  <small>{clock(p.duration)}</small>
</label>

<style>
  .volume,
  .scrub {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .volume input {
    width: clamp(84px, 9vw, 140px);
  }
  .scrub {
    position: absolute;
    bottom: 4px;
    left: 50%;
    transform: translateX(-50%);
    width: 40%;
    max-width: 620px;
    gap: 10px;
  }
  .scrub input {
    flex: 1;
  }
  .scrub small {
    margin: 0;
    min-width: 32px;
    font-variant-numeric: tabular-nums;
  }
  input[type="range"] {
    margin: 0;
    min-height: 26px;
    cursor: pointer;
  }
  @media (max-width: 899px) {
    .scrub {
      left: 12px;
      transform: none;
      width: calc(100% - 24px);
    }
    .volume {
      gap: 0;
    }
  }
  @media (max-width: 539px) {
    .volume {
      position: absolute;
      bottom: 1px;
      right: 6px;
    }
    .volume input {
      width: 62px;
    }
    .scrub {
      width: calc(100% - 175px);
      gap: 3px;
      bottom: 10px;
    }
    .scrub input {
      min-width: 0;
    }
  }
</style>
