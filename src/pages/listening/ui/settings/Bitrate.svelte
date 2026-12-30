<script lang="ts">
  let {
    label,
    rate = $bindable(),
    allowOff = false,
    change,
  }: {
    label: string
    rate: number
    allowOff?: boolean
    change?: () => void
  } = $props()
</script>

<label class="setting">
  {label}
  <select bind:value={rate} onchange={change}>
    {#if allowOff}<option value={-1}>Off</option>{/if}
    <option value={0}>Server default</option>
    {#each [96, 128, 192, 256, 320] as value}
      <option {value}>{value} kbps</option>
    {/each}
  </select>
</label>
