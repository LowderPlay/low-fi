<script lang="ts">
  import { tick, type Snippet } from "svelte"
  import {
    Play,
    Pause,
    SkipForward,
    SkipBack,
    ListMusic,
    MicVocal,
    Heart,
    Disc3,
    ChevronDown,
    Ellipsis,
  } from "@lucide/svelte"
  import { gesture, reveal } from "../../../shared/lib/gestures"
  import {
    activeLine,
    clock,
    credits,
    type Song,
    type List,
    type Credit,
  } from "../../../entities/music"
  import type { Player } from "../model/player.svelte"
  import Cover from "./Cover.svelte"
  import TrackTitle from "./TrackTitle.svelte"
  import DesktopControls from "./DesktopControls.svelte"
  import Queue from "./Queue.svelte"

  type Panel = "Player" | "Queue" | "Lyrics"
  let {
    p,
    wide,
    expanded = $bindable(),
    playerSheet = $bindable(),
    navigation,
    byline,
    artist,
    menu,
    back,
    openList,
  }: {
    p: Player
    wide: boolean
    expanded: boolean
    playerSheet: HTMLElement
    navigation: Snippet
    byline: Snippet<[Song, boolean]>
    artist: (credit: Credit) => void
    menu: (song: Song, key?: string) => void
    back: () => void
    openList: (list: List) => void
  } = $props()
  let panel = $state<Panel>("Player")
  let lines = $state<HTMLElement>()
  let following = $state(true)
  const now = $derived(p.song)
  const line = $derived(activeLine(p.lyrics, p.seconds))
  const playingFrom = $derived(
    p.queue.source ? p.lists[p.queue.source.kind + ":" + p.queue.source.id] : undefined,
  )
  const skipGesture = { right: () => p.skip(true), left: () => p.skip() }
  function show(to: Panel) {
    panel = to
    expanded = true
    following = true
  }
  $effect(() => {
    const i = line
    if (panel === "Lyrics" && following && i >= 0 && (expanded || wide))
      void tick().then(() =>
        lines?.children[i]?.scrollIntoView({
          block: "center",
          behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
        }),
      )
  })
</script>

{#snippet controls()}
  <button class="icon" aria-label="Previous" onclick={() => p.skip(true)}>
    <SkipBack fill="currentColor" />
  </button>
  <button class="big" aria-label={p.playing ? "Pause" : "Play"} onclick={() => p.toggle()}>
    {#if p.playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
  </button>
  <button class="icon" aria-label="Next" onclick={() => p.skip()}>
    <SkipForward fill="currentColor" />
  </button>
{/snippet}
{#if now}
  <div
    class="mini"
    role="group"
    {@attach gesture({ ...skipGesture, up: () => show("Player") })}
    style:--position={(100 * p.seconds) / (p.duration || 1) + "%"}
  >
    <div class="rowmain">
      <Cover {p} item={now} /><span class="meta">
        <button class="hit" onclick={() => show("Player")}>
          <TrackTitle {p} song={now} />
          <small>
            {[
              credits(now)
                .map((artist) => artist.name)
                .join(", "),
              (wide || !now.artist) && now.album,
            ]
              .filter(Boolean)
              .join(" · ")}
          </small>
        </button>
      </span>
    </div>
    {#if wide}
      <div class="transport">{@render controls()}</div>
      {#if !p.session?.android}
        <DesktopControls {p} queue={() => show("Queue")} />
      {:else}
        <button class="icon" aria-label="Open queue" onclick={() => show("Queue")}>
          <ListMusic />
        </button>
      {/if}
    {:else}
      <button class="icon" aria-label={p.playing ? "Pause" : "Resume"} onclick={() => p.toggle()}>
        {#if p.playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
      </button><button class="icon" aria-label="Next" onclick={() => p.skip()}>
        <SkipForward fill="currentColor" />
      </button>
      {#if !p.session?.android}
        <DesktopControls {p} queue={() => show("Queue")} />
      {/if}
    {/if}
  </div>
{/if}
{#if !wide}<nav>{@render navigation()}</nav>{/if}
{#if now && (wide || expanded)}
  <section class="player" bind:this={playerSheet}>
    <header {@attach gesture({ down: wide ? undefined : back })}>
      {#if !wide}
        <button class="icon" aria-label="Collapse" onclick={back}><ChevronDown /></button>
      {/if}<span class="meta">
        <small>Playing from</small>
        {#if playingFrom}
          {const list = $derived(playingFrom)}
          <a
            class="entity"
            href={"#" + list.kind + "/" + encodeURIComponent(list.id)}
            onclick={(e) => {
              e.preventDefault()
              openList(list)
            }}
          >
            <strong>{list.name}</strong>
          </a>
        {:else}
          <strong>{p.queue.name}</strong>
        {/if}
      </span><button class="icon" aria-label="Track options" onclick={() => menu(now!)}>
        <Ellipsis />
      </button>
    </header>
    {#if panel === "Queue"}
      <div class="scroll" {@attach reveal(panel)}><Queue {p} {menu} {artist} /></div>
      <div class="compact">
        <span class="meta">
          <TrackTitle {p} song={now} />{@render byline(now, true)}
        </span>{@render controls()}
      </div>
    {:else}
      <div
        class="playing scroll"
        {@attach reveal(panel)}
        {@attach gesture({ up: !wide && panel === "Player" ? () => show("Queue") : undefined })}
      >
        {#if panel === "Player"}
          <button
            class="artwork"
            aria-label="Track options"
            onclick={() => menu(now!)}
            {@attach gesture({ ...skipGesture, down: wide ? undefined : back })}
          >
            <Cover {p} item={now} large />
          </button>
        {:else}
          <div
            class={["lines", "scroll", { synced: p.lyrics?.synced }]}
            role="group"
            bind:this={lines}
            onwheel={() => (following = false)}
            ontouchmove={() => (following = false)}
          >
            {#each p.lyrics?.line || [] as l, i}
              <button
                disabled={!p.lyrics?.synced || l.start == null}
                aria-current={line === i ? "true" : undefined}
                class={{ active: line === i }}
                onclick={() => {
                  p.seek(((l.start || 0) - (p.lyrics?.offset || 0)) / 1000)
                  following = true
                }}
              >
                {l.value}
              </button>
            {:else}
              <p>Lyrics unavailable for this track.</p>
            {/each}
          </div>
          {#if !following && p.lyrics?.synced}
            <button class="link" onclick={() => (following = true)}>Follow lyrics</button>
          {/if}
        {/if}
        <div class="track">
          <span class="meta">
            <strong class="title">{now.title}</strong>{@render byline(now, true)}
          </span><button
            class="icon active"
            aria-label={p.liked(now) ? "Remove from favorites" : "Favorite"}
            aria-pressed={p.liked(now)}
            onclick={() => p.favorite(now!)}
          >
            <Heart fill={p.liked(now) ? "currentColor" : "none"} />
          </button>
        </div>
        <input
          aria-label="Seek"
          type="range"
          min="0"
          max={p.duration || 1}
          value={p.seconds}
          step=".1"
          onchange={(e) => p.seek(+e.currentTarget.value)}
        />
        <div class="times"><small>{clock(p.seconds)}</small><small>{clock(p.duration)}</small></div>
        <div class="transport">{@render controls()}</div>
      </div>
    {/if}
    <nav>
      {#each ["Player", "Lyrics", "Queue"] as t, i}
        {const Icon = $derived([Play, MicVocal, ListMusic][i])}
        <button class={{ active: panel === t }} onclick={() => show(t as Panel)}>
          <Icon />{t}
        </button>
      {/each}
    </nav>
  </section>
{:else if wide}
  <section class="empty">
    <Disc3 />
    <p>Pick a track to start listening.</p>
  </section>
{/if}
