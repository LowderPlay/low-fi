<script lang="ts">
  import type { Snippet } from "svelte"
  import { ChevronRight } from "@lucide/svelte"
  import type { Player } from "../../../widgets/player"
  let {
    p,
    brand,
    restoring,
    connecting,
    password = $bindable(),
    error,
    signIn,
    close,
  }: {
    p: Player
    brand: Snippet
    restoring: boolean
    connecting: boolean
    password: string
    error: string
    signIn: () => void
    close: () => void
  } = $props()
</script>

<div class="login scroll">
  <form
    onsubmit={(e) => {
      e.preventDefault()
      void signIn()
    }}
  >
    {@render brand()}
    {#if restoring}
      <p>Opening your library…</p>
    {:else}
      <h1>Connect your library</h1>
      <p>Sign in to Navidrome or another Subsonic server.</p>
      <label>
        Server address<input
          required
          readonly={!!p.session}
          type="url"
          autocomplete="url"
          placeholder="https://music.example.com"
          bind:value={p.account.base}
        />
      </label>
      {#if p.account.base.startsWith("http:")}
        <small>HTTP is unencrypted. Use only on a trusted network.</small>
      {/if}
      <label>
        Username<input
          required
          readonly={!!p.session}
          autocomplete="username"
          bind:value={p.account.user}
        />
      </label>
      <label>
        Password<input
          required
          type="password"
          autocomplete="current-password"
          bind:value={password}
        />
      </label>
      <label class="inline">
        <input type="checkbox" bind:checked={p.account.remember} />Remember me on this device
      </label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <button class="primary" type="submit" disabled={connecting}>
        {connecting ? "Connecting…" : "Connect"}<ChevronRight />
      </button>
      {#if p.session}
        <button type="button" class="link" onclick={close}>Back to library</button>
      {/if}
    {/if}
  </form>
</div>
