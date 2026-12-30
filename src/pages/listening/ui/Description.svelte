<script lang="ts">
  let { text }: { text: string } = $props()
  let expanded = $state(false)
  let height = $state(0)
  const previewHeight = 4 * 22
</script>

<div class="bio">
  <div id="description" style:max-height={expanded ? "none" : previewHeight + "px"}>
    <p bind:clientHeight={height}>{text}</p>
  </div>
  {#if height > previewHeight}
    <button
      aria-controls="description"
      aria-expanded={expanded}
      onclick={() => (expanded = !expanded)}
    >
      {expanded ? "Show less" : "Show more"}
    </button>
  {/if}
</div>

<style>
  .bio {
    margin: 4px 0 14px;
    font-size: 14px;
  }
  #description {
    overflow: hidden;
  }
  p {
    margin: 0;
    line-height: 22px;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  button {
    color: var(--accent);
    min-height: 44px;
    font-weight: 700;
  }
</style>
