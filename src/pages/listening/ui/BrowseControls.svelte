<script lang="ts">
  import { List, Grid2x2, Grid3x3, ArrowDownWideNarrow, ChevronDown } from "@lucide/svelte"
  import { sorting, type Category, type Preference } from "../../../features/browse"
  let { category, preference = $bindable() }: { category: Category; preference: Preference } =
    $props()
  const layouts = { List: List, "Two columns": Grid2x2, "Three columns": Grid3x3 }
</script>

<div class="tools">
  <label>
    <ArrowDownWideNarrow />
    <span>{preference.sort}</span>
    <ChevronDown />
    <select aria-label={"Sort " + category} bind:value={preference.sort}>
      {#each sorting[category] as sort}<option>{sort}</option>{/each}
    </select>
  </label>
  <div role="group" aria-label={category + " layout"}>
    {#each Object.entries(layouts) as [name, Icon]}
      <button
        title={name}
        aria-label={name}
        aria-pressed={preference.layout === name}
        onclick={() => (preference.layout = name as Preference["layout"])}
      >
        <Icon />
      </button>
    {/each}
  </div>
</div>

<style>
  .tools,
  label,
  [role="group"],
  button {
    display: flex;
    align-items: center;
  }
  .tools {
    justify-content: space-between;
    margin: 0 0 12px;
    gap: 4px;
  }
  label {
    font-size: 13px;
    font-weight: 650;
    gap: 7px;
    position: relative;
    min-width: 0;
    height: 44px;
  }
  label span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  select {
    position: absolute;
    inset: 0;
    opacity: 0;
    width: 100%;
    min-height: 0;
    cursor: pointer;
  }
  label:focus-within {
    outline: 2px solid var(--accent);
    border-radius: 8px;
  }
  button {
    width: 44px;
    height: 44px;
    justify-content: center;
    color: var(--dim);
    border-radius: 10px;
  }
  button[aria-pressed="true"] {
    color: var(--accent);
    background: var(--panel);
  }
  .tools :global(svg) {
    width: 19px;
    height: 19px;
  }
  label :global(svg:last-of-type) {
    width: 14px;
  }
  @media (max-width: 360px) {
    label :global(svg:first-child) {
      display: none;
    }
  }
</style>
