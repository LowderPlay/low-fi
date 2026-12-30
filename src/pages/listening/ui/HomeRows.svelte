<script lang="ts">
  import { ChevronLeft, ChevronRight } from "@lucide/svelte"
  import type { Snippet } from "svelte"
  import { reduced } from "../../../shared/lib/gestures"

  let {
    label,
    count,
    size,
    onlast,
    headingContent,
    children,
  }: {
    label: string
    count: number
    size: number
    onlast?: () => void
    headingContent: Snippet
    children: Snippet<[number, number]>
  } = $props()
  let strip: HTMLDivElement
  let index = $state(0)
  const pages = $derived(Math.ceil(count / size))
  const current = $derived(Math.min(index, pages - 1))
  const first = $derived(Math.max(0, current - 1))

  function scroll() {
    const next = Math.max(0, Math.round(strip.scrollLeft / strip.clientWidth))
    if (next === index) return
    index = next
    if (next === pages - 1) onlast?.()
  }

  function move(page: number) {
    strip.scrollTo({ left: page * strip.clientWidth, behavior: reduced() ? "instant" : "smooth" })
  }
</script>

<div class="title">
  {@render headingContent()}
  {#if pages > 1}
    <button
      class="icon"
      aria-label={"Previous " + label}
      disabled={!current}
      onclick={() => move(current - 1)}
    >
      <ChevronLeft />
    </button>
    <small aria-live="polite">{current + 1} / {pages}</small>
    <button
      class="icon"
      aria-label={"Next " + label}
      disabled={current === pages - 1}
      onclick={() => move(current + 1)}
    >
      <ChevronRight />
    </button>
  {/if}
</div>
<div class="strip" bind:this={strip} onscroll={scroll}>
  {#each
    Array.from({ length: Math.min(pages, current + 2) - first }, (_, i) => first + i) as page (page)
  }
    <div
      class="page"
      style:margin-left={page === first ? first * 100 + "%" : undefined}
      inert={page !== current}
    >
      {@render children(page * size, (page + 1) * size)}
    </div>
  {/each}
</div>

<style>
  .title {
    display: flex;
    align-items: center;
    margin: 14px 0 2px;
    min-height: 48px;
  }
  .title :global(.heading) {
    margin: 0;
    width: auto;
    gap: 6px;
    margin-right: auto;
  }
  small {
    font-variant-numeric: tabular-nums;
  }
  button:disabled {
    opacity: 0.35;
  }
  .strip {
    display: flex;
    overflow-x: auto;
    overscroll-behavior-x: contain;
    scroll-snap-type: x mandatory;
    scrollbar-width: none;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }
  .page {
    flex: none;
    width: 100%;
    scroll-snap-align: start;
    scroll-snap-stop: always;
  }
</style>
