<script lang="ts">
  import { onMount, tick } from "svelte"
  import {
    House,
    Search,
    LibraryBig,
    Heart,
    Settings2,
    ChevronRight,
    ChevronDown,
    ArrowLeft,
    Play,
    Pause,
    Shuffle,
    SkipBack,
    SkipForward,
    MicVocal,
    ListMusic,
    WifiOff,
    CircleArrowDown,
    Clock3,
    Ellipsis,
    Download,
    RefreshCw,
    Plus,
    Trash2,
    Radio,
    Palette,
    ListPlus,
    X,
    Disc3,
  } from "@lucide/svelte"
  import { gesture, reveal, reduced } from "./gestures"
  import BrowseControls from "./BrowseControls.svelte"
  import { preferences, sorted, albumCatalog, type Layout } from "./browse"
  import DownloadQueue from "./DownloadQueue.svelte"
  import Description from "./Description.svelte"
  import TrackTitle from "./TrackTitle.svelte"
  import Artists from "./Artists.svelte"
  import DesktopControls from "./DesktopControls.svelte"
  import {
    downloads,
    availability,
    artistCatalog,
    localArtist,
    albumInfo,
    newestFirst,
    albumYear,
    generated,
    personalMixes,
  } from "./library"
  import { Player } from "./player.svelte"
  import { api } from "./api"
  import { activeLine, clock, unique, type Song, type Item, type List } from "./domain"
  import Cover from "./Cover.svelte"
  import Queue from "./Queue.svelte"
  import { legible, accent } from "./theme"
  const p = new Player()
  type Page =
    | "Home"
    | "Search"
    | "Library"
    | "Favorites"
    | "Settings"
    | "Appearance"
    | "Playback cache"
    | "Album"
    | "Playlist"
    | "Mix"
    | "Downloads"
    | "Download queue"
    | "Download settings"
    | "Artist"
    | "Artists"
    | "Albums"
    | "Playlists"
  type Panel = "Player" | "Queue" | "Lyrics"
  const tabs = ["Home", "Favorites", "Library"] as const
  const icons = { Home: House, Favorites: Heart, Library: LibraryBig }
  let page = $state<Page>("Home"),
    panel = $state<Panel>("Player"),
    expanded = $state(false),
    width = $state(0)
  let login = $state(true),
    restoring = $state(false),
    connecting = $state(false),
    password = $state(""),
    error = $state("")
  const history: { page: Page; list?: List; top: number }[] = []
  let selected = $state.raw<List>(),
    fetching = $state(false),
    menuSong = $state.raw<Song>(),
    queueKey = $state<string>(),
    dialog = $state<HTMLDialogElement>(null!)
  let filter = $state("All"),
    query = $state(""),
    remote = $state.raw<{ song?: Song[]; album?: Item[]; artist?: Item[] }>({}),
    searching = $state(false)
  let recent = $state<string[]>([]),
    recommend = $state.raw<List>(),
    seed = $state(""),
    tone = $state("")
  let searchInput = $state<HTMLInputElement>(null!),
    main = $state<HTMLElement>(null!),
    lines = $state<HTMLElement>(null!),
    following = $state(true)
  let wide = $derived(width >= 900),
    now = $derived(p.song),
    line = $derived(activeLine(p.lyrics, p.seconds))
  let playlists = $derived(p.home.playlists)
  const previews = $derived(unique([...p.home.albums, ...p.home.recent]))
  const albums = $derived(p.home.libraryAlbums ?? previews)
  const prefs = $state(preferences(JSON.parse(localStorage.getItem("library-views") || "{}")))
  $effect(() => {
    localStorage.setItem("library-views", JSON.stringify(prefs))
  })
  const categories = ["Playlists", "Albums", "Artists"] as const
  const categoryIcons = { Playlists: ListMusic, Albums: Disc3, Artists: MicVocal }
  const kinds = { Playlists: "Playlist", Albums: "Album", Artists: "Artist" } as const
  const limits = $state({ Playlists: 60, Albums: 60, Artists: 60 })
  const browsingAlbums = $derived(page === "Library" || page === "Albums")
  const snapshot = $derived(p.home.albums)
  let loadedFor: Item[] | undefined
  let loadingAlbums = $state(false)
  let incomplete = $state(false)
  $effect(() => {
    const current = snapshot
    if (!browsingAlbums || !p.online || current === loadedFor) return
    const controller = new AbortController()
    loadingAlbums = true
    incomplete = false
    void albumCatalog((offset) => api<Item[]>("libraryAlbums", { offset }), controller.signal)
      .then((result) => {
        if (controller.signal.aborted) return
        loadedFor = current
        p.home = { ...p.home, libraryAlbums: result }
        void p.saveCatalog()
      })
      .catch(() => {
        if (!controller.signal.aborted) incomplete = true
      })
      .finally(() => {
        if (!controller.signal.aborted) loadingAlbums = false
      })
    return () => {
      controller.abort()
      loadingAlbums = false
    }
  })
  let matches = $derived(query.trim().toLowerCase())
  let found = $derived(
    unique([
      ...p.catalog.filter((s) =>
        [s.title, s.album, s.artist].join(" ").toLowerCase().includes(matches),
      ),
      ...(remote.song || []),
    ]),
  )
  let foundAlbums = $derived(
    unique([
      ...albums.filter((a) => (a.name + " " + a.artist).toLowerCase().includes(matches)),
      ...(remote.album || []),
    ]),
  )
  let foundLists = $derived(
    playlists.filter((a) =>
      (a.name + " " + (generated(a) ? "NaviBeat" : "")).toLowerCase().includes(matches),
    ),
  )
  const savedTracks = $derived(downloads(p.catalog, p.status))
  const artists = $derived(artistCatalog(p.catalog, albums, p.home.artists || []))
  const groups = $derived({ Albums: albums, Artists: artists, Playlists: playlists })
  const foundArtists = $derived(
    unique([
      ...artists.filter((a) => a.name.toLowerCase().includes(matches)),
      ...(remote.artist || []),
    ]),
  )
  const visible = $derived(
    page === "Favorites"
      ? sorted(p.home.favorites, prefs.Favorites.sort)
      : page === "Downloads"
        ? sorted(savedTracks, prefs.Downloads.sort)
        : selected?.tracks || [],
  )
  const source = $derived(
    isDetail() && selected ? { id: selected.id, kind: selected.kind } : undefined,
  )
  const playingFrom = $derived(
    p.queue.source ? p.lists[p.queue.source.kind + ":" + p.queue.source.id] : undefined,
  )
  let canPlay = $derived(visible.filter((s) => p.online || p.status[s.id]))
  let accountKey = $derived(p.session?.key || "")
  function rememberSearch() {
    if (!query.trim()) return
    recent = [query.trim(), ...recent.filter((t) => t !== query.trim())].slice(0, 5)
    localStorage.setItem("recent:" + accountKey, JSON.stringify(recent))
  }
  async function signIn(auto = false) {
    connecting = true
    error = ""
    try {
      await p.login(auto ? undefined : password)
      password = ""
      login = false
      recent = JSON.parse(localStorage.getItem("recent:" + p.session?.key) || "[]")
    } catch (e) {
      error = typeof e === "string" ? e : "Could not open the library. Launch Low-fi through Tauri."
    } finally {
      connecting = false
      restoring = false
    }
  }
  function back() {
    if (dialog?.open) {
      closeMenu()
      return
    }
    if (expanded && !wide) {
      dismiss(playerSheet, () => (expanded = false))
      return
    }
    const previous = history.pop()
    request++
    fetching = false
    selected = previous?.list
    page = previous?.page || "Home"
    void tick().then(() => {
      if (main) main.scrollTop = previous?.top || 0
    })
  }
  function isDetail() {
    return page === "Artist" || page === "Album" || page === "Playlist" || page === "Mix"
  }
  async function go(to: Page, list?: List) {
    dialog?.close()
    if (to === "Home") history.length = 0
    else if (page !== to || selected?.id !== list?.id)
      history.push({ page, list: selected, top: main?.scrollTop || 0 })
    expanded = false
    selected = list
    page = to
    await tick()
    if (main) main.scrollTop = 0
    if (to === "Search") searchInput?.focus()
  }
  function artist(c: Item) {
    const target =
      artists.find((a) => (c.id ? a.id === c.id : a.name.toLowerCase() === c.name.toLowerCase())) ||
      c
    if (target.id) void detail(target, "Artist")
    else searchName(c.name)
  }
  function searchName(name: string) {
    filter = "All"
    query = name
    void go("Search")
  }
  function albumOf(s: Song) {
    if (!s.albumId) return searchName(s.album || "")
    void detail(
      {
        id: s.albumId,
        name: s.album || "Album",
        artistId: s.artistId,
        artist: s.artist,
        coverArt: s.coverArt,
      },
      "Album",
    )
  }
  function show(to: Panel) {
    panel = to
    expanded = true
    following = true
  }
  function menu(song: Song, key?: string) {
    menuSong = song
    queueKey = key
    if (!dialog.open) dialog.showModal()
  }
  let request = 0
  async function detail(item: Item, kind: List["kind"], play = false) {
    const key = kind + ":" + item.id
    const fallback = kind === "Artist" ? localArtist(item, p.catalog, albums) : undefined
    const cached = p.lists[key] || fallback
    const seq = ++request
    if (page === "Search") rememberSearch()
    if (!play) void go(kind, cached || { ...item, kind, tracks: [] })
    let list = cached
    fetching = false
    if (p.online) {
      fetching = true
      try {
        const r = await api<{
          album?: Item & { song?: Song[] }
          artist?: Item
          biography?: string
          playlist?: Item & { entry?: Song[] }
          songs?: Song[]
        }>(kind === "Artist" ? "artist" : kind === "Mix" ? "mix" : "get" + kind, {
          id: item.id,
          name: item.name,
          artistId: item.artistId,
        })
        const tracks = r.album?.song || r.playlist?.entry || r.songs || []
        const metadata = r.album || r.artist || r.playlist
        list = { ...item, ...metadata, kind, tracks, biography: r.biography }
        if (kind === "Artist" && !tracks.length && fallback)
          list = { ...list, tracks: fallback.tracks, localTracks: true }
        p.lists = { ...p.lists, [key]: list }
        p.remember(tracks)
        void p.check()
      } catch (e) {
        p.tell(e)
      } finally {
        if (seq === request) fetching = false
      }
    }
    if (seq !== request) return
    if (list) {
      if (play) p.start(list.tracks, list.name, false, { id: item.id, kind })
      else if (page === kind && selected?.id === item.id) selected = list
    } else p.tell("Open this collection when connected to save its track list.")
  }
  async function discover() {
    if (!p.online) return
    const s = p.song || p.home.favorites[0] || p.home.songs[0]
    if (!s || seed === s.id) return
    seed = s.id
    try {
      const r = await api<{ songs: Song[] }>("mix", { id: s.id, artistId: s.artistId })
      if (r.songs.length && seed === s.id) {
        recommend = {
          id: s.id,
          name: "Based on " + s.title,
          artist: s.artist,
          coverArt: r.songs[0].coverArt || s.coverArt,
          kind: "Mix",
          tracks: r.songs,
        }
        p.lists = { ...p.lists, ["Mix:" + s.id]: recommend }
        p.remember(r.songs)
      }
    } catch {
      // Optional similarity is unavailable on some servers.
    }
  }
  $effect(() => {
    if (!login && p.online && (p.home.songs.length || p.home.favorites.length || p.song))
      void discover()
  })
  $effect(() => {
    const q = query.trim()
    remote = {}
    searching = false
    if (!q || !p.online || page !== "Search") return
    let cancelled = false
    const timer = setTimeout(async () => {
      searching = true
      try {
        const result = await api<{ searchResult3?: typeof remote }>("search3", { query: q })
        if (!cancelled) {
          remote = result.searchResult3 || {}
          p.remember(remote.song || [])
          void p.check()
        }
      } catch (e) {
        if (!cancelled) p.tell(e)
      } finally {
        if (!cancelled) searching = false
      }
    }, 250)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  })
  $effect(() => {
    const id = now?.coverArt
    const fallback = legible(p.settings.accent)
    tone = fallback
    let stale = false
    if (p.settings.adaptive && id)
      p.cover(id)
        .then(accent)
        .then((c) => {
          if (!stale) tone = c
        })
        .catch(() => {})
    return () => {
      stale = true
    }
  })
  $effect(() => {
    localStorage.setItem("settings", JSON.stringify(p.settings))
  })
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
  let playerSheet = $state<HTMLElement>(null!)
  const skipGesture = { right: () => p.skip(true), left: () => p.skip() }
  function dismiss(node: HTMLElement, close: () => void) {
    if (reduced()) return close()
    const out = node.animate(
      [
        { translate: getComputedStyle(node).translate, opacity: 1 },
        { translate: "0 135px", opacity: 0 },
      ],
      { duration: 145, easing: "ease-in" },
    )
    out.onfinish = close
  }
  function closeMenu() {
    if (dialog.open) dismiss(dialog, () => dialog.close())
  }
  function backdrop(node: HTMLDialogElement) {
    function outside(e: PointerEvent) {
      const r = node.getBoundingClientRect()
      if (
        e.target === node &&
        (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
      )
        closeMenu()
    }
    node.addEventListener("pointerdown", outside)
    return () => node.removeEventListener("pointerdown", outside)
  }
  const queue = $derived(p.downloads)
  $effect(() => {
    if (p.session?.android) void p.syncFavorites()
  })
  $effect(() => queue?.persist())
  $effect(() => queue?.sync())
  onMount(() => {
    if (localStorage.getItem("account")) {
      restoring = true
      void signIn(true)
    }
    const poll = setInterval(() => {
      if (!login) void p.poll()
    }, 650)
    const sync = setInterval(() => {
      if (!login) {
        void p.check()
        void p.saveQueue()
      }
    }, 4000)
    const ping = setInterval(async () => {
      if (!login && p.session?.online && navigator.onLine) {
        try {
          await api("ping")
          if (!p.online) void p.refresh()
          p.network(true)
        } catch {
          p.network(false)
        }
      }
    }, 15000)
    function online() {
      void p.refresh()
    }
    function offline() {
      p.network(false)
    }
    function save() {
      void p.saveQueue()
    }
    function deviceBack(event: Event) {
      if (login && p.session) {
        login = false
        password = ""
        event.preventDefault()
      } else if (dialog?.open || (expanded && !wide) || page !== "Home") {
        event.preventDefault()
        back()
      }
    }
    window.addEventListener("lowfi-back", deviceBack)
    window.addEventListener("offline", offline)
    window.addEventListener("online", online)
    document.addEventListener("visibilitychange", save)
    return () => {
      clearInterval(poll)
      clearInterval(sync)
      clearInterval(ping)
      window.removeEventListener("lowfi-back", deviceBack)
      window.removeEventListener("offline", offline)
      window.removeEventListener("online", online)
      document.removeEventListener("visibilitychange", save)
    }
  })
  function shortcuts(e: KeyboardEvent) {
    if (
      login ||
      dialog?.open ||
      e.target instanceof HTMLInputElement ||
      e.target instanceof HTMLSelectElement
    )
      return
    if (e.key === "Escape") back()
    if (e.key === " " && now && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault()
      void p.toggle()
    }
    if ((e.ctrlKey || e.metaKey) && e.key === "k") {
      e.preventDefault()
      void go("Search")
    }
  }
</script>

<svelte:window bind:innerWidth={width} onkeydown={shortcuts} />
{#snippet brand()}
  <span class="brand">
    <i><b></b><b></b><b></b><b></b></i>Low-fi
  </span>
{/snippet}
{#snippet state(s: Song)}
  {#if queue?.active === s.id}
    <RefreshCw class="spin" />
  {:else if queue?.ids.has(s.id)}
    <Clock3 />
  {:else if p.status[s.id] === "downloaded"}
    <CircleArrowDown />
  {:else if !p.online && !p.status[s.id]}
    <WifiOff />
  {:else}
    <Ellipsis />
  {/if}
{/snippet}
{#snippet byline(s: Song, withAlbum = false)}
  <small>
    <Artists item={s} open={artist} />{#if s.album && (withAlbum || !s.artist)}
      {#if s.artist}{" · "}{/if}<a
        class="entity"
        href={"#album/" + encodeURIComponent(s.albumId || s.album)}
        onclick={(e) => {
          e.preventDefault()
          albumOf(s)
        }}
      >
        {s.album}
      </a>
    {/if}
  </small>
{/snippet}
{#snippet track(s: Song, tracks: Song[], name: string, i: number, album = false)}
  <div
    class={[
      "track",
      "swipe-track",
      { highlight: now?.id === s.id, unavailable: !p.online && !p.status[s.id] },
    ]}
  >
    <span class="next-hint" aria-hidden="true"><ListPlus /></span>
    <div
      class="rowmain"
      role="group"
      {@attach gesture({ right: () => p.add(s, true), hold: () => menu(s) })}
    >
      {#if album}<span class="number">{i + 1}</span>{:else}<Cover {p} id={s.coverArt} />{/if}
      <span class="meta">
        <button
          class="hit"
          onclick={() => {
            if (page === "Search") rememberSearch()
            if (!p.online && !p.status[s.id]) menu(s)
            else p.start(tracks.slice(i), name, false, source)
          }}
          oncontextmenu={(ev) => {
            ev.preventDefault()
            menu(s)
          }}
        >
          <TrackTitle {p} song={s} />
        </button>
        {#if !album || s.artist !== selected?.artist}
          {@render byline(s, page === "Artist" || (wide && !album))}
        {/if}
      </span>
      {#if page !== "Home"}<span class="time">{clock(s.duration)}</span>{/if}
    </div>
    <button
      class="status"
      aria-label={"Options for " + s.title + ", " + availability(p.status[s.id], p.online)}
      onclick={() => menu(s)}
    >
      {@render state(s)}
    </button>
  </div>
{/snippet}
{#snippet collection(c: Item, kind: "Playlist" | "Artist" | "Album")}
  <div class="track">
    <div class={["rowmain", { portrait: kind === "Artist" }]}>
      <Cover {p} id={c.coverArt} /><span class="meta">
        <a
          class="hit"
          href={"#" + kind + "/" + encodeURIComponent(c.id)}
          onclick={(e) => {
            e.preventDefault()
            void detail(c, kind)
          }}
        >
          <strong>{c.name}</strong>
        </a>
        <small>
          {#if kind === "Album" && albumYear(c)}{albumYear(c)} ·{/if}{#if c.artist}
            <Artists item={c} open={artist} />
          {:else}
            {generated(c) ? "NaviBeat" : kind}
          {/if}{c.songCount ? " · " + c.songCount + " tracks" : ""}{c.albumCount
            ? " · " + c.albumCount + (c.albumCount === 1 ? " album" : " albums")
            : ""}
        </small>
      </span>
    </div>
    {#if kind !== "Artist"}
      <button class="icon" aria-label={"Play " + c.name} onclick={() => detail(c, kind, true)}>
        <Play fill="currentColor" />
      </button>
    {/if}
  </div>
{/snippet}
{#snippet quickPlay(name: string, start: () => void)}
  <button class="quick-play" aria-label={"Play " + name} onclick={start}>
    <Play fill="currentColor" />
  </button>
{/snippet}
{#snippet collectionGrid(
  items: Item[],
  kind: "Album" | "Artist" | "Playlist" = "Album",
  layout?: Layout,
)}
  <div
    class={[
      "album-grid",
      {
        two: layout === "Two columns",
        three: layout === "Three columns",
        portrait: kind === "Artist",
      },
    ]}
  >
    {#each items as item (item.id)}
      <div class="tile">
        <a
          href={"#" + kind + "/" + encodeURIComponent(item.id)}
          onclick={(e) => {
            e.preventDefault()
            void detail(item, kind)
          }}
        >
          <Cover {p} id={item.coverArt} large />
          <strong title={item.name}>{item.name}</strong>
        </a>
        <small>
          {#if kind === "Artist"}
            {item.albumCount
              ? item.albumCount + (item.albumCount === 1 ? " album" : " albums")
              : "Artist"}
          {:else if kind === "Playlist"}
            {item.songCount
              ? item.songCount + " tracks"
              : generated(item)
                ? "NaviBeat"
                : "Playlist"}
          {:else if albumYear(item)}
            {albumYear(item)}
          {/if}
          {#if kind === "Album" && page !== "Artist" && (item.artist || item.artists?.length)}
            {#if albumYear(item)}{" · "}{/if}<Artists {item} open={artist} />
          {/if}
        </small>
        {#if kind !== "Artist"}{@render quickPlay(item.name, () => detail(item, kind, true))}{/if}
      </div>
    {/each}
  </div>
{/snippet}
{#snippet shelf(items: Item[], kind: "Album" | "Playlist", includeMix = false)}
  <div class="shelf">
    {#if includeMix && recommend}
      {const mix = $derived(recommend)}
      <div class="tile">
        <button onclick={() => go("Mix", mix)}>
          <Cover {p} id={mix.coverArt} /><strong>{mix.name}</strong>
        </button>
        <small>
          {#each mix.tracks.slice(0, 3) as t, i}
            {#if i}{", "}{/if}<Artists item={t} open={artist} />
          {/each}
        </small>
        {@render quickPlay(mix.name, () =>
          p.start(mix.tracks, mix.name, false, { id: mix.id, kind: mix.kind }),
        )}
      </div>
    {/if}
    {#each items as item}
      <div class="tile">
        <a
          href={"#" + kind + "/" + encodeURIComponent(item.id)}
          onclick={(e) => {
            e.preventDefault()
            void detail(item, kind)
          }}
        >
          <Cover {p} id={item.coverArt} /><strong>{item.name}</strong>
        </a>
        <small>
          {#if item.artist}
            <Artists {item} open={artist} />
          {:else}
            {generated(item) ? "NaviBeat" : kind}
          {/if}
        </small>
        {@render quickPlay(item.name, () => detail(item, kind, true))}
      </div>
    {/each}
  </div>
{/snippet}
{#snippet queueLink()}
  <button class="setting" onclick={() => go("Download queue")}>
    <ListPlus />Download queue<span class="space"></span>
    {#if queue?.pending.length}{queue.pending.length}{/if}<ChevronRight />
  </button>
{/snippet}
{#snippet downloadSettingsLink()}
  <button class="setting" onclick={() => go("Download settings")}>
    <Settings2 />Download settings<span class="space"></span><ChevronRight />
  </button>
{/snippet}
{#snippet downloadsLink()}
  <button class="setting" onclick={() => go("Downloads")}>
    <Download />Downloads<span class="space"></span>{savedTracks.length}<ChevronRight />
  </button>
{/snippet}
{#snippet heading(label: string, to: Page)}
  <button class="heading" onclick={() => go(to)}>
    <h2>{label}</h2>
    <ChevronRight />
  </button>
{/snippet}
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
{#snippet navigation()}
  {#each tabs as t}
    {const Icon = $derived(icons[t])}
    <button
      class={{
        active:
          page === t ||
          (!wide &&
            t === "Library" &&
            (page === "Albums" ||
              page === "Artists" ||
              page === "Playlists" ||
              page === "Downloads")),
      }}
      onclick={() => go(t)}
    >
      <Icon />{t}
    </button>
  {/each}
{/snippet}
<div class="shell" style:--accent={tone}>
  {#if login}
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
            <button type="button" class="link" onclick={() => (login = false)}>
              Back to library
            </button>
          {/if}
        {/if}
      </form>
    </div>
  {:else}
    {#if wide}
      <aside>
        {@render brand()}<button onclick={() => go("Search")}>
          <Search />Search
        </button>{@render navigation()}
        {#each categories as category}
          {const Icon = $derived(categoryIcons[category])}
          <button class={{ active: page === category }} onclick={() => go(category)}>
            <Icon />{category}
          </button>
        {/each}
        <button class={{ active: page === "Downloads" }} onclick={() => go("Downloads")}>
          <Download />Downloads
        </button><button onclick={() => go("Settings")}><Settings2 />Settings</button>
      </aside>
    {/if}
    <div class="browse">
      <header>
        {#if page === "Home"}
          {#if wide}<h1>Home</h1>{:else}{@render brand()}{/if}
        {:else}
          <button class="icon" aria-label="Back" onclick={back}><ArrowLeft /></button>
          <h2>{page}</h2>
        {/if}
        <span class="space"></span>
        {#if !p.online}
          <span class="offline"><WifiOff />Offline</span>
        {/if}
        {#if page !== "Search"}
          <button class="icon" aria-label="Search" onclick={() => go("Search")}><Search /></button>
        {/if}
        {#if !wide && page !== "Settings"}
          <button class="icon" aria-label="Settings" onclick={() => go("Settings")}>
            <Settings2 />
          </button>
        {/if}
      </header>
      <main class="scroll" bind:this={main} {@attach reveal(page + (selected?.id || ""))}>
        {#if !p.session?.online}
          <button class="link" onclick={() => (login = true)}>Sign in to stream and refresh</button>
        {/if}
        {#if page === "Home"}
          {const mixes = $derived(personalMixes(playlists, p.account.user))}
          {#if recommend || mixes.length}
            <h2>Made for you</h2>
            {@render shelf(mixes, "Playlist", true)}
          {:else if previews.length}
            <h2>Recently added</h2>
            {@render shelf(previews, "Album")}
          {/if}
          {#if p.home.favorites.length}
            {@render heading("Favorites", "Favorites")}
            {#each p.home.favorites.slice(0, wide ? 4 : 2) as s, i}
              {@render track(s, p.home.favorites, "Favorites", i)}
            {/each}
          {/if}
          {#if playlists.length}
            {@render heading("Playlists", "Library")}
            {#each playlists.slice(0, 4) as item}{@render collection(item, "Playlist")}{/each}
          {/if}
          {#if p.home.recent.length}
            <h2>Recently played</h2>
            {@render shelf(p.home.recent, "Album")}
          {/if}
          {#if p.home.songs.length}
            <button class="heading" onclick={() => p.start(p.home.songs, "Library shuffle", true)}>
              <h2>Library shuffle</h2>
              <Shuffle />
            </button>
            {#each p.home.songs.slice(0, 8) as s, i}
              {@render track(s, p.home.songs, "Library shuffle", i)}
            {/each}
          {:else if !albums.length && !playlists.length && !p.home.favorites.length}
            <div class="empty">
              <Disc3 />
              <p>
                {p.online ? "Your library is empty or still loading." : "Open your saved music."}
              </p>
              <button class="link" onclick={() => (p.online ? p.refresh() : go("Downloads"))}>
                {p.online ? "Refresh" : "Downloads"}
              </button>
            </div>
          {/if}
        {:else if page === "Search"}
          <div class="search">
            <Search /><input
              bind:this={searchInput}
              type="search"
              aria-label="Search library"
              bind:value={query}
              placeholder="Songs, artists, albums, playlists"
            />
          </div>
          <div class="filters">
            {#each ["All", "Songs", "Artists", "Albums", "Playlists"] as label}
              <button class={{ active: filter === label }} onclick={() => (filter = label)}>
                {label}
              </button>
            {/each}
          </div>
          {#if !matches && filter === "All"}
            {#if recent.length}
              <h3>Recent searches</h3>
              {#each recent as term}
                <button class="setting" onclick={() => (query = term)}><Clock3 />{term}</button>
              {/each}
            {/if}
            {#if p.home.albums.length}
              <h3>Recently added</h3>
              {@render collectionGrid(p.home.albums.slice(0, 6))}
            {/if}
          {:else}
            {#if searching}<small>Searching server…</small>{/if}
            {#if (filter === "All" || filter === "Artists") && foundArtists.length}
              <h3>Artists</h3>
              {#each foundArtists.slice(0, filter === "All" ? 3 : undefined) as a}
                {@render collection(a, "Artist")}
              {/each}
            {/if}
            {#if (filter === "All" || filter === "Albums") && foundAlbums.length}
              <h3>Albums</h3>
              {@render collectionGrid(
                newestFirst(foundAlbums).slice(0, filter === "All" ? (wide ? 3 : 2) : 100),
              )}
            {/if}
            {#if (filter === "All" || filter === "Playlists") && foundLists.length}
              <h3>Playlists</h3>
              {#each foundLists.slice(0, filter === "All" ? 3 : 100) as a}
                {@render collection(a, "Playlist")}
              {/each}
            {/if}
            {#if (filter === "All" || filter === "Songs") && found.length}
              <h3>Songs</h3>
              {#each found.slice(0, 150) as s}{@render track(s, [s], "Search", 0)}{/each}
            {/if}
            {#if
              !searching &&
              !(filter === "Artists"
                ? foundArtists.length
                : filter === "Albums"
                  ? foundAlbums.length
                  : filter === "Playlists"
                    ? foundLists.length
                    : filter === "Songs"
                      ? found.length
                      : found.length + foundAlbums.length + foundLists.length + foundArtists.length)
            }
              <p>No matches. Try another name or filter.</p>
            {/if}
          {/if}
        {:else if page === "Artists" || page === "Albums" || page === "Playlists"}
          {const category = $derived(page as keyof typeof kinds)}
          {const items = $derived(sorted(groups[category], prefs[category].sort))}
          {const shown = $derived(items.slice(0, limits[category]))}
          <BrowseControls {category} bind:preference={prefs[category]} />
          {#if category === "Albums" && loadingAlbums}
            <p>Loading albums…</p>
          {:else if category === "Albums" && incomplete}
            <p>Couldn’t refresh albums. Reopen Albums to retry.</p>
          {:else if !items.length}
            <p>No {category.toLowerCase()} yet.</p>
          {/if}
          {#if prefs[category].layout === "List"}
            {#each shown as item (item.id)}{@render collection(item, kinds[category])}{/each}
          {:else}
            {@render collectionGrid(shown, kinds[category], prefs[category].layout)}
          {/if}
          {#if shown.length < items.length}
            <button class="setting link" onclick={() => (limits[category] += 60)}>
              Show more ({items.length - shown.length} remaining)
            </button>
          {/if}
        {:else if page === "Library"}
          {#each categories as category}
            {const Icon = $derived(categoryIcons[category])}
            <button class="setting" onclick={() => go(category)}>
              <Icon />{category}<span class="space"></span
              >{category === "Albums" && loadingAlbums
                ? "…"
                : groups[category].length}<ChevronRight />
            </button>
          {/each}
          {@render downloadsLink()}
          {#if queue?.pending.length}{@render queueLink()}{/if}
          {#if albums.length}
            {@render heading("Albums", "Albums")}
            {@render collectionGrid(newestFirst(albums).slice(0, wide ? 6 : 4))}
          {/if}
          {#each ["Artists", "Playlists"] as label}
            {const category = $derived(label as "Artists" | "Playlists")}
            {#if groups[category].length}
              {@render heading(category, category)}
              {#each groups[category].slice(0, 4) as item}
                {@render collection(item, kinds[category])}
              {/each}
            {/if}
          {/each}
        {:else if page === "Settings"}
          <h3>{p.account.user}</h3>
          <small>{p.account.base}</small>
          <button
            class="setting"
            onclick={() => (p.session?.online ? p.refresh() : (login = true))}
          >
            <RefreshCw />{p.session?.online ? "Refresh library" : "Sign in"}
          </button>
          <button class="setting" onclick={() => go("Appearance")}>
            <Palette />Appearance<span class="space"></span><ChevronRight />
          </button>
          <h3>Data & storage</h3>
          {@render downloadSettingsLink()}
          <button class="setting" onclick={() => go("Playback cache")}>
            <Clock3 />Playback cache<span class="space"></span><ChevronRight />
          </button>
          <button class="setting" onclick={() => p.logout().catch((e) => p.tell(e))}>
            Sign out
          </button>
        {:else if page === "Download queue" && queue}
          <DownloadQueue {p} {queue} {artist} />
          {@render downloadSettingsLink()}
        {:else if page === "Download settings" && queue}
          <label class="setting">
            Auto-download favorites<span class="space"></span
            ><input type="checkbox" bind:checked={queue.plan.automatic} />
          </label>
          <p>Save existing and new favorites. Removing a favorite keeps its completed download.</p>
          <h3>Download quality</h3>
          <label class="setting">
            {p.session?.android ? "Wi-Fi" : "Wi-Fi & wired"}<span class="space"></span>
            <select bind:value={queue.plan.wifi}>
              <option value={0}>Server default</option>
              {#each [96, 128, 192, 256, 320] as rate}
                <option value={rate}>{rate} kbps</option>
              {/each}
            </select>
          </label>
          {#if p.session?.android}
            <label class="setting">
              Mobile data<span class="space"></span>
              <select bind:value={queue.plan.mobile}>
                <option value={-1}>Off</option>
                <option value={0}>Server default</option>
                {#each [96, 128, 192, 256, 320] as rate}
                  <option value={rate}>{rate} kbps</option>
                {/each}
              </select>
            </label>
            <p>With mobile data off, downloads wait for Wi-Fi.</p>
          {/if}
          <p>
            Bitrate limits apply to new downloads when supported by your server. To change a saved
            track’s quality, remove it and download it again.
          </p>
          {@render queueLink()}
        {:else if page === "Playback cache"}
          <label class="setting">
            Size limit<span class="space"></span>
            <select
              bind:value={p.settings.limit}
              onchange={() =>
                void tick()
                  .then(() => p.applyLimit())
                  .catch((e) => p.tell(e))
              }
            >
              {#each [128, 256, 512, 1024, 2048, 4096, 8192] as size}
                <option value={size}>{size >= 1024 ? size / 1024 + " GB" : size + " MB"}</option>
              {/each}
            </select>
          </label>
          <p>Older temporary files are removed automatically. Downloads are kept separately.</p>
          <h3>Audio quality</h3>
          {#each ["wifiRate", "cellularRate"] as key}
            {#if key === "wifiRate" || p.session?.android}
              <label class="setting">
                {key === "cellularRate"
                  ? "Mobile data"
                  : p.session?.android
                    ? "Wi-Fi"
                    : "Wi-Fi & wired"}<span class="space"></span>
                <select
                  bind:value={p.settings[key as "wifiRate" | "cellularRate"]}
                  onchange={() =>
                    void tick()
                      .then(() => p.applyQuality())
                      .catch((e) => p.tell(e))
                  }
                >
                  <option value={0}>Server default</option>
                  {#each [96, 128, 192, 256, 320] as rate}
                    <option value={rate}>{rate} kbps</option>
                  {/each}
                </select>
              </label>
            {/if}
          {/each}
          <p>
            Applies to new streams and prefetched tracks. Your server may use a lower bitrate or
            ignore the limit.
          </p>
          {#if p.session?.android}
            <label class="setting">
              Cellular prefetch<span class="space"></span
              ><select
                bind:value={p.settings.mobile}
                onchange={() => void tick().then(() => p.prefetch())}
              >
                {#each [0, 1, 2] as n}<option value={n}>{n ? n + " ahead" : "Off"}</option>{/each}
              </select>
            </label>
            <p>Fetching the next tracks uses mobile data.</p>
          {/if}
        {:else if page === "Appearance"}
          <label class="setting">
            Match album art<span class="space"></span
            ><input type="checkbox" bind:checked={p.settings.adaptive} />
          </label>
          <h3>Accent color</h3>
          {#each ["#ff9367", "#f6a8cb", "#c1abff", "#8ebdff", "#83e1bd"] as c}
            <button
              class="swatch"
              aria-label={c}
              style:background={c}
              onclick={() => {
                p.settings.accent = c
                p.settings.adaptive = false
              }}
            ></button>
          {/each}
          <label class="setting">
            Custom color<input
              type="color"
              bind:value={p.settings.accent}
              onchange={() => (p.settings.adaptive = false)}
            />
          </label>
        {:else}
          {#if page === "Downloads"}
            {@render queueLink()}
            {@render downloadSettingsLink()}
            <p>Kept on this device until you remove them.</p>
          {/if}
          {#if isDetail() && selected}
            {const item = $derived(selected)}
            <div class={["detail", { portrait: page === "Artist" }]}>
              <Cover {p} id={item.coverArt} large />
              <h1>{item.name}</h1>
              {#if page === "Artist"}
                {const count = $derived(item.albumCount ?? item.album?.length ?? 0)}
                <p>
                  {count} {count === 1 ? "album" : "albums"}{item.genre ? " · " + item.genre : ""}
                </p>
              {:else}
                <p>
                  {#if item.artist}
                    <Artists {item} open={artist} />
                  {:else}
                    {generated(item) ? "NaviBeat" : page}
                  {/if}
                  · {item.year ? item.year + " · " : ""}{p.online
                    ? visible.length +
                      " tracks · " +
                      clock(visible.reduce((a, t) => a + (t.duration || 0), 0) || item.duration)
                    : canPlay.length + " of " + visible.length + " playable"}
                </p>
                {#if page === "Album" && albumInfo(item)}
                  <small class="facts">{albumInfo(item)}</small>
                {/if}
              {/if}
            </div>
            {const description = $derived(page === "Artist" ? item.biography : item.notes)}
            {#if description}
              {#key item.kind + item.id}<Description text={description} />{/key}
            {/if}
          {/if}
          {const name = $derived(isDetail() ? selected?.name || page : page)}
          {#if visible.length}
            <div class="actions">
              <button
                class="primary"
                disabled={!canPlay.length}
                onclick={() => p.start(visible, name, false, source)}
              >
                <Play fill="currentColor" />Play
              </button>
              <button
                disabled={!canPlay.length}
                onclick={() => p.start(visible, name, true, source)}
              >
                <Shuffle />Shuffle
              </button>
              {#if page !== "Downloads" && queue}
                <button
                  class="icon"
                  aria-label="Download all"
                  onclick={() => queue?.enqueue(visible)}
                >
                  <Download />
                </button>
              {/if}
            </div>
            {#if page === "Artist"}
              <h2>{selected?.localTracks ? "In your library" : "Popular tracks"}</h2>
            {/if}
            {const layout = $derived(
              page === "Downloads" || page === "Favorites" ? prefs[page].layout : "List",
            )}
            {#if page === "Downloads" || page === "Favorites"}
              {const category = $derived(page as "Downloads" | "Favorites")}
              <BrowseControls {category} bind:preference={prefs[category]} />
            {/if}
            <div
              class={{
                "album-grid": layout !== "List",
                "song-grid": layout !== "List",
                two: layout === "Two columns",
                three: layout === "Three columns",
              }}
            >
              {#each visible as s, i}{@render track(s, visible, name, i, page === "Album")}{/each}
            </div>
          {:else}
            <p>
              {fetching
                ? "Loading tracks…"
                : page === "Downloads"
                  ? "No downloads yet."
                  : page === "Artist"
                    ? "No popular tracks available."
                    : "No tracks here yet."}
            </p>
          {/if}
        {/if}
        {#if page === "Artist" && selected?.album?.length}
          <h2>Albums</h2>
          {@render collectionGrid(newestFirst(selected.album))}
        {/if}
      </main>
    </div>
    {#if now}
      <div
        class="mini"
        role="group"
        {@attach gesture({ ...skipGesture, up: () => show("Player") })}
        style:--position={(100 * p.seconds) / (p.duration || 1) + "%"}
      >
        <div class="rowmain">
          <Cover {p} id={now.coverArt} /><span class="meta">
            <button class="hit" onclick={() => show("Player")}>
              <TrackTitle {p} song={now} />
            </button>{@render byline(now, wide)}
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
          <button
            class="icon"
            aria-label={p.playing ? "Pause" : "Resume"}
            onclick={() => p.toggle()}
          >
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
                  void go(list.kind, list)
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
          <div class="playing scroll" {@attach reveal(panel)}>
            {#if panel === "Player"}
              <button
                class="artwork"
                aria-label="Track options"
                onclick={() => menu(now!)}
                {@attach gesture({ ...skipGesture, down: wide ? undefined : back })}
              >
                <Cover {p} id={now.coverArt} large />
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
            <div class="times">
              <small>{clock(p.seconds)}</small><small>{clock(p.duration)}</small>
            </div>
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
    <dialog
      bind:this={dialog}
      aria-label="Track options"
      {@attach backdrop}
      {@attach gesture({ down: closeMenu })}
      oncancel={(e) => {
        e.preventDefault()
        closeMenu()
      }}
    >
      <div class="handle" aria-hidden="true"></div>
      {#if menuSong}
        {const s = $derived(menuSong)}
        <div class="track sheet-heading">
          <Cover {p} id={s.coverArt} /><span class="meta">
            <TrackTitle {p} song={s} />{@render byline(s, true)}
          </span><button class="icon" aria-label="Close" onclick={closeMenu}>
            <X />
          </button>
        </div>
        <button
          class="setting"
          onclick={() => {
            closeMenu()
            p.add(s, true)
          }}
        >
          <ListPlus />Play next
        </button>
        <button
          class="setting"
          onclick={() => {
            closeMenu()
            p.add(s)
          }}
        >
          <Plus />Add to queue
        </button>
        {#if queueKey}
          <button
            class="setting"
            onclick={() => {
              closeMenu()
              p.remove(queueKey!)
            }}
          >
            <Trash2 />Remove from queue
          </button>
        {/if}
        <button
          class="setting"
          onclick={() => {
            closeMenu()
            void p.favorite(s)
          }}
        >
          <Heart fill={p.liked(s) ? "currentColor" : "none"} />{p.liked(s)
            ? "Remove from favorites"
            : "Favorite"}
        </button>
        <button
          class="setting"
          onclick={() => {
            closeMenu()
            if (p.status[s.id] === "downloaded") void queue?.remove(s)
            else if (queue?.ids.has(s.id)) queue.cancel(s.id)
            else if (!p.online && p.status[s.id] === "cached") void queue?.keepLocal(s)
            else queue?.enqueue([s])
          }}
        >
          <Download />{p.status[s.id] === "downloaded"
            ? "Remove download"
            : queue?.ids.has(s.id)
              ? "Cancel download"
              : "Download"}
        </button>
        {#if p.online}
          <button
            class="setting"
            onclick={() => {
              closeMenu()
              p.instantMix(s)
            }}
          >
            <Radio />Start instant mix
          </button>
        {/if}
        {#if s.albumId}
          <button
            class="setting"
            onclick={() => {
              closeMenu()
              albumOf(s)
            }}
          >
            <Disc3 />Go to album
          </button>
        {/if}
      {/if}
    </dialog>
  {/if}
  {#if p.notice}
    {#if p.undo}
      <div class="toast removal" role="status">
        <span>{p.notice}</span><button onclick={() => p.undo?.()}>Undo</button>
      </div>
    {:else}
      <button class="toast" aria-live="polite" onclick={() => (p.notice = "")}>{p.notice}</button>
    {/if}
  {/if}
</div>
