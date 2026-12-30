<script lang="ts">
  import { GripHorizontal, Trash2, Play, Pause, WifiOff, CircleArrowDown } from "@lucide/svelte"
  import type { Player } from "../model/player.svelte"
  import type { Entry } from "../../../features/queue"
  import { clock, availability, type Song, type Credit } from "../../../entities/music"
  import { gesture } from "../../../shared/lib/gestures"
  import TrackTitle from "./TrackTitle.svelte"
  import Artists from "./Artists.svelte"
  import Cover from "./Cover.svelte"
  import { tick } from "svelte"
  let {
    p,
    menu,
    artist,
  }: {
    artist: (c: Credit) => void
    p: Player
    menu: (s: Song, key?: string) => void
  } = $props()
  let list: HTMLDivElement
  let scroller: HTMLDivElement
  export function alignCurrent() {
    const current = list.previousElementSibling
    if (current)
      scroller.scrollTop +=
        current.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 4
  }
  const currentKey = $derived(p.queue.now?.key)
  $effect(() => {
    if (currentKey) alignCurrent()
  })
  function drag(e: PointerEvent, index: number) {
    if (!e.isPrimary || e.button !== 0) return
    const target = e.currentTarget as HTMLElement
    const order = p.queue.next
    const rows = Array.from(list.children) as HTMLElement[]
    const row = rows[index],
      h = row.offsetHeight
    const y = e.clientY,
      top = scroller.scrollTop
    let to = index,
      py = y,
      frame = 0
    target.setPointerCapture(e.pointerId)
    row.classList.add("lift")
    function update() {
      const bounds = scroller.getBoundingClientRect()
      if (py < bounds.top + 28) scroller.scrollTop -= 6
      if (py > bounds.bottom - 28) scroller.scrollTop += 6
      const dy = Math.max(
        -h * index,
        Math.min((rows.length - index - 1) * h, py - y + scroller.scrollTop - top),
      )
      to = index + Math.round(dy / h)
      rows.forEach(
        (r, j) =>
          (r.style.transform =
            "translateY(" +
            (j === index ? dy : j > index && j <= to ? -h : j < index && j >= to ? h : 0) +
            "px)"),
      )
      frame = requestAnimationFrame(update)
    }
    target.onpointermove = (ev) => (py = ev.clientY)
    function finish(commit: boolean) {
      cancelAnimationFrame(frame)
      target.onpointermove = target.onpointerup = target.onlostpointercapture = null
      rows.forEach((r) => (r.style.transform = ""))
      row.classList.remove("lift")
      if (commit && order === p.queue.next && index !== to) p.reorder(index, to)
    }
    target.onpointerup = () => finish(true)
    target.onlostpointercapture = () => finish(false)
    update()
  }
  async function key(e: KeyboardEvent, i: number) {
    if (!["ArrowUp", "ArrowDown"].includes(e.key)) return
    e.preventDefault()
    const to = i + (e.key === "ArrowDown" ? 1 : -1)
    p.reorder(i, to)
    await tick()
    list.querySelectorAll<HTMLButtonElement>(".grip")[to]?.focus()
  }
</script>

{#snippet item(e: Entry, i = -1)}
  {const s = $derived(e.song)}
  {const current = $derived(e.key === p.queue.now?.key)}
  <div
    class={["track", "queue-row", { current, past: !current && i < 0 }]}
    {@attach gesture({ left: current ? undefined : () => p.remove(e.key) })}
  >
    {#if !current}
      <span class="remove-hint" aria-hidden="true"><Trash2 /></span>
    {/if}
    <div
      class="rowmain"
      {@attach gesture({
        hold: () => menu(s, current ? undefined : e.key),
      })}
    >
      <Cover {p} item={s} /><span class="meta">
        <button
          class="hit"
          onclick={() =>
            current
              ? p.toggle()
              : p.online || p.status[s.id]
                ? p.select(e)
                : menu(s, current ? undefined : e.key)
          }
          oncontextmenu={(ev) => {
            ev.preventDefault()
            menu(s, current ? undefined : e.key)
          }}
        >
          <TrackTitle {p} song={s} />
        </button>
        <small><Artists item={s} open={artist} /></small>
      </span><span class="time">{clock(s.duration)}</span>
    </div>
    <button
      class="status"
      onclick={() => menu(s, current ? undefined : e.key)}
      aria-label={"Track options, " + availability(p.status[s.id], p.online)}
    >
      {#if p.status[s.id] === "downloaded"}
        <CircleArrowDown />
      {:else if !p.online && !p.status[s.id]}
        <WifiOff />
      {:else}
        ···
      {/if}
    </button>
    {#if i >= 0}
      <button
        aria-label={"Move " + s.title}
        class="grip"
        onpointerdown={(e) => drag(e, i)}
        onkeydown={(e) => key(e, i)}
      >
        <GripHorizontal />
      </button>
    {:else if current}
      <button class="icon" aria-label="Toggle playback" onclick={() => p.toggle()}>
        {#if p.playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
      </button>
    {:else}
      <span class="icon"></span>
    {/if}
  </div>
{/snippet}
<div class="scroll queue-list" bind:this={scroller}>
  {#each p.queue.past as e (e.key)}{@render item(e)}{/each}
  {#if p.queue.now}{@render item(p.queue.now)}{/if}
  <div bind:this={list}>{#each p.queue.next as e, i (e.key)}{@render item(e, i)}{/each}</div>
</div>
