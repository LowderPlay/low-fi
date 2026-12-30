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
    ChevronUp,
    Ellipsis,
  } from "@lucide/svelte"
  import { gesture, reduced } from "../../../shared/lib/gestures"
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
  let lyrics = $state(false)
  let pages = $state<HTMLElement>(null!)
  let playerPage = $state<HTMLElement>(null!)
  let queuePage = $state<HTMLElement>(null!)
  let queueList = $state<ReturnType<typeof Queue>>()
  let lines = $state<HTMLElement>()
  let following = $state(true)
  const desktopBar = $derived(wide && !p.session?.android)
  const now = $derived(p.song)
  const line = $derived(activeLine(p.lyrics, p.seconds))
  const playingFrom = $derived(
    p.queue.source ? p.lists[p.queue.source.kind + ":" + p.queue.source.id] : undefined,
  )
  const skipGesture = { right: () => p.skip(true), left: () => p.skip() }
  async function show(queue = false) {
    expanded = true
    await tick()
    if (!pages) return
    const target = queue ? queuePage : playerPage
    target.focus({ preventScroll: true })
    pages.scrollTo({
      top: queue ? pages.scrollHeight : 0,
      behavior: reduced() ? "instant" : "smooth",
    })
  }
  $effect(() => {
    const i = line
    if (lyrics && following && i >= 0 && lines) {
      const current = lines.children[i]
      if (current)
        lines.scrollBy({
          top:
            current.getBoundingClientRect().top -
            lines.getBoundingClientRect().top +
            (current.clientHeight - lines.clientHeight) / 2,
          behavior: reduced() ? "instant" : "smooth",
        })
    }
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
{#snippet favorite(song: Song)}
  {const liked = $derived(p.liked(song))}
  <button
    class="icon active"
    aria-label={liked ? "Remove from favorites" : "Favorite"}
    aria-pressed={liked}
    onclick={() => p.favorite(song)}
  >
    <Heart fill={liked ? "currentColor" : "none"} />
  </button>
{/snippet}
{#snippet playerBar(now: Song, inQueue = false)}
  <div
    class="mini"
    role="group"
    {@attach gesture({ ...skipGesture, up: () => show() })}
    style:--position={(100 * p.seconds) / (p.duration || 1) + "%"}
  >
    <div class="rowmain">
      <Cover {p} item={now} /><span class="meta">
        <button class="hit" onclick={() => show()}>
          <TrackTitle {p} song={now} mode={desktopBar ? "desktop" : "mobile"} />
          {#if !desktopBar}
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
          {/if}
        </button>
        {#if desktopBar}{@render byline(now, true)}{/if}
      </span>
      {#if desktopBar}{@render favorite(now)}{/if}
    </div>
    {#if wide}
      <div class="transport">{@render controls()}</div>
    {:else}
      <button class="icon" aria-label={p.playing ? "Pause" : "Resume"} onclick={() => p.toggle()}>
        {#if p.playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
      </button><button class="icon" aria-label="Next" onclick={() => p.skip()}>
        <SkipForward fill="currentColor" />
      </button>
    {/if}
    {#if !p.session?.android && !inQueue}
      <DesktopControls {p} queue={() => show(true)} />
    {:else if wide}
      <button class="icon" aria-label="Open queue" onclick={() => show(true)}>
        <ListMusic />
      </button>
    {/if}
  </div>
{/snippet}
{#if now}{@render playerBar(now)}{/if}
{#if !wide}<nav>{@render navigation()}</nav>{/if}
{#if now && (wide || expanded)}
  <section class="player" bind:this={playerSheet}>
    <div
      class="player-pages scroll"
      bind:this={pages}
      onscroll={() => {
        if (pages.scrollTop === 0) queueList?.alignCurrent()
      }}
    >
      <div
        class="player-page"
        bind:this={playerPage}
        tabindex="-1"
        onwheel={(event) => {
          if (
            event.ctrlKey ||
            event.deltaY <= 0 ||
            pages.scrollTop ||
            (event.target as Element).closest(".lines")
          )
            return
          if (playerPage.scrollTop + playerPage.clientHeight >= playerPage.scrollHeight - 1) {
            event.preventDefault()
            void show(true)
          }
        }}
      >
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
        <div class="playing">
          {#if !lyrics}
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
              <TrackTitle {p} song={now} mode="expanded" />{@render byline(now, true)}
            </span>{@render favorite(now)}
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
          <div class="times">
            <small>{clock(p.seconds)}</small><small>{clock(p.duration)}</small>
          </div>
          <div class="transport">{@render controls()}</div>
          <div class="player-actions">
            <button
              class={{ active: lyrics }}
              aria-pressed={lyrics}
              onclick={() => {
                lyrics = !lyrics
                following = true
              }}
            >
              <MicVocal />Lyrics
            </button>
            <button onclick={() => show(true)}><ListMusic />Queue<ChevronDown /></button>
          </div>
        </div>
      </div>
      <div class="queue-page" bind:this={queuePage} tabindex="-1">
        <div class="queue-heading">
          <h2>Queue</h2>
          <button onclick={() => show()}>Back to player<ChevronUp /></button>
        </div>
        <Queue {p} {menu} {artist} bind:this={queueList} />
        {#if !wide}{@render playerBar(now, true)}{/if}
      </div>
    </div>
  </section>
{:else if wide}
  <section class="empty">
    <Disc3 />
    <p>Pick a track to start listening.</p>
  </section>
{/if}
