<script lang="ts">
  import { onMount, tick } from "svelte"
  import {
    ExternalLink,
    House,
    Search,
    LibraryBig,
    Heart,
    Settings2,
    ChevronRight,
    ArrowLeft,
    Play,
    Shuffle,
    MicVocal,
    ListMusic,
    WifiOff,
    CircleArrowDown,
    Clock3,
    Ellipsis,
    Download,
    RefreshCw,
    Palette,
    Wifi,
    UserRound,
    LogOut,
    ListPlus,
    Disc3,
  } from "@lucide/svelte"
  import { gesture, reveal, reduced } from "../../../shared/lib/gestures"
  import BrowseControls from "./BrowseControls.svelte"
  import {
    extendShuffle,
    discoverDaily,
    libraryMixes,
    preferences,
    sorted,
    albumCatalog,
    type Layout,
  } from "../../../features/browse"
  import DownloadSettings from "./settings/DownloadSettings.svelte"
  import Streaming from "./settings/Streaming.svelte"
  import HomeRows from "./HomeRows.svelte"
  import HomeSettings from "./settings/HomeSettings.svelte"
  import PlaybackSettings from "./settings/PlaybackSettings.svelte"
  import Appearance from "./settings/Appearance.svelte"
  import SignIn from "./SignIn.svelte"
  import Description from "./Description.svelte"
  import {
    credits,
    downloads,
    availability,
    artistCatalog,
    localArtist,
    albumInfo,
    newestFirst,
    albumYear,
    generated,
    personalMixes,
    clock,
    unique,
    searchSongs,
    type Song,
    type Item,
    type List,
  } from "../../../entities/music"
  import {
    Player,
    DownloadQueue,
    TrackTitle,
    Artists,
    Playback,
    Cover,
    TrackActions,
  } from "../../../widgets/player"
  import { api, onMediaChange } from "../../../shared/api"
  import { legible, accent } from "../../../shared/lib/theme"
  const p = new Player()
  const settings = [
    ["Home screen", House, "Made for you and rows per page"],
    ["Appearance", Palette, "Accent color and cover art"],
    ["Playback", Play, "Recommendations and server sharing"],
    ["Streaming", Wifi, "Audio quality and cache"],
    ["Download settings", Download, "Automatic downloads and quality"],
    ["Account", UserRound, "Server, library refresh and sign out"],
  ] as const
  type Page =
    | (typeof settings)[number][0]
    | "Home"
    | "Search"
    | "Library"
    | "Favorites"
    | "Settings"
    | "Album"
    | "Playlist"
    | "Mix"
    | "Downloads"
    | "Download queue"
    | "Artist"
    | "Artists"
    | "Albums"
    | "Playlists"
  const tabs = ["Home", "Favorites", "Library"] as const
  const icons = { Home: House, Favorites: Heart, Library: LibraryBig }
  let page = $state<Page>("Home"),
    expanded = $state(false),
    width = $state(0)
  const inSettings = $derived(page === "Settings" || settings.some(([name]) => name === page))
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
    recommend = $state.raw<List & { engine: string }>(),
    tone = $state("")
  let searchInput = $state<HTMLInputElement>(null!),
    main = $state<HTMLElement>(null!)
  let wide = $derived(width >= 900),
    now = $derived(p.song)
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
  const batch = 60
  const limits = $state({
    Playlists: batch,
    Albums: batch,
    Artists: batch,
    Favorites: batch,
    Downloads: batch,
  })
  let searchLimit = $derived.by(() => {
    void matches
    void filter
    return batch
  })
  function nearEnd(load: () => void) {
    return (node: HTMLElement) => {
      if (typeof IntersectionObserver === "undefined") return
      const observer = new IntersectionObserver(
        ([entry]) => {
          if (entry.isIntersecting && node.isConnected) {
            observer.disconnect()
            load()
          }
        },
        { root: main, rootMargin: "0px 0px 300px" },
      )
      observer.observe(node)
      return () => observer.disconnect()
    }
  }
  const artistDates = $derived(
    page === "Artists" &&
      (prefs.Artists.sort === "Recently added" || prefs.Artists.sort === "First added"),
  )
  const browsingAlbums = $derived(page === "Library" || page === "Albums" || artistDates)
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
    searchSongs([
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
  let pendingShuffle: Song[] | undefined
  async function moreShuffle() {
    const songs = p.home.songs
    if (!p.online || pendingShuffle === songs) return
    pendingShuffle = songs
    try {
      const extended = await extendShuffle(songs, async () => {
        const batch = await api<{ randomSongs?: { song?: Song[] } }>("getRandomSongs")
        return batch.randomSongs?.song || []
      })
      if (songs === p.home.songs && extended !== songs) {
        p.home = { ...p.home, songs: extended }
        p.remember(extended.slice(songs.length))
      }
    } catch {
      console.warn("Could not load more shuffle tracks")
    } finally {
      if (pendingShuffle === songs) pendingShuffle = undefined
    }
  }

  const naviBeat = $derived(personalMixes(playlists, p.account.user))
  const visibleNaviBeat = $derived(naviBeat.filter((item) => !p.hiddenNaviBeat.includes(item.id)))
  const localMixes = $derived(libraryMixes(p.catalog, p.home.favorites, p.settings))
  const daily = $derived(p.lists["Home:daily"])
  const mixes = $derived([
    ...(p.settings.daily && daily ? [daily] : []),
    ...(recommend ? [recommend] : []),
    ...localMixes,
  ])

  const previewsInFlight = new Map<string, Promise<Song[]>>()
  function preview(song: Song) {
    const key = JSON.stringify([accountKey, p.engine, song.id])
    const pending = previewsInFlight.get(key)
    if (pending) return pending
    const result = api<{ songs: Song[] }>("mix", {
      id: song.id,
      artistId: song.artistId,
      origin: song.origin,
    })
      .then(({ songs }) => songs)
      .finally(() => previewsInFlight.delete(key))
    previewsInFlight.set(key, result)
    return result
  }

  let day = $state("")
  $effect(() => {
    if (!foreground || !p.settings.daily) return
    let timer: ReturnType<typeof setTimeout>
    function refreshDay() {
      const now = new Date()
      day = new Date(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()))
        .toISOString()
        .slice(0, 10)
      timer = setTimeout(refreshDay, now.setHours(24, 0, 0, 0) - Date.now())
    }
    refreshDay()
    return () => clearTimeout(timer)
  })
  $effect(() => {
    if (login || !p.online || !p.settings.daily || !day || daily?.created === day) return
    let stale = false
    void discoverDaily(day, p.home.favorites, p.home.songs, preview).then((list) => {
      if (stale || !list) return
      p.lists = { ...p.lists, "Home:daily": list }
      p.remember(list.tracks)
    })
    return () => {
      stale = true
    }
  })

  function mixArtists(mix: List) {
    return [...new Map(mix.tracks.flatMap(credits).map((c) => [c.id || c.name, c])).values()].slice(
      0,
      3,
    )
  }

  function selectMix(mix: List, play = false) {
    p.lists = { ...p.lists, ["Mix:" + mix.id]: mix }
    if (play) p.start(mix.tracks, mix.name, false, { id: mix.id, kind: mix.kind })
    else void go("Mix", mix)
  }

  const seed = $derived(p.song || p.home.favorites[0] || p.home.songs[0])
  $effect(() => {
    if (login || !p.settings.basedOn || !seed) {
      recommend = undefined
      return
    }
    const song = seed
    const engine = p.engine
    if (recommend?.id !== song.id || recommend.engine !== engine) recommend = undefined
    if (!p.online || recommend) return
    let stale = false
    void preview(song)
      .then((songs) => {
        if (stale || !songs.length) return
        recommend = {
          engine,
          id: song.id,
          name: "Based on " + song.title,
          artist: song.artist,
          artistId: song.artistId,
          coverArt: songs[0].coverArt || song.coverArt,
          kind: "Mix",
          tracks: songs,
        }
        p.lists = { ...p.lists, ["Mix:" + song.id]: recommend }
        p.remember(songs)
      })
      .catch((error) => {
        if (!stale) console.warn("Home mix unavailable", error?.kind)
      })
    return () => {
      stale = true
    }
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
  const artwork = $derived(now && p.settings.adaptive && p.cover(now))
  $effect(() => {
    const fallback = legible(p.settings.accent)
    tone = fallback
    let stale = false
    if (artwork)
      artwork
        .then((image) => image && accent(image.url, image.unavailable))
        .then((c) => {
          if (!stale && c) tone = c
        })
        .catch(() => {})
    return () => {
      stale = true
    }
  })
  $effect(() => {
    localStorage.setItem("settings", JSON.stringify(p.settings))
  })
  let playerSheet = $state<HTMLElement>(null!)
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
  let foreground = $state(!document.hidden)
  let connected = $state(navigator.onLine)
  $effect(() => {
    if (login || !p.session) return
    if (p.session.android) {
      if (!foreground || !p.playing) return
      const clock = setInterval(() => p.updateProgress(), 500)
      return () => clearInterval(clock)
    }
    const desktop = setInterval(() => void p.poll(), 650)
    return () => clearInterval(desktop)
  })
  $effect(() => {
    const session = p.session
    if (!session?.online || login || !foreground || !connected || p.online) return
    let delay = 2000
    let stopped = false
    let timer = setTimeout(probe, delay)
    async function probe() {
      try {
        await api("ping")
        if (!stopped && p.session === session) {
          p.network(true)
          void p.refresh()
          if (session?.android) void p.poll()
        }
      } catch (error) {
        if (stopped) return
        if ((error as { kind?: string })?.kind !== "connection") {
          p.tell(error)
          return
        }
        delay = Math.min(delay * 2, 60000)
        timer = setTimeout(probe, delay)
      }
    }
    return () => {
      stopped = true
      clearTimeout(timer)
    }
  })
  onMount(() => {
    if (localStorage.getItem("account")) {
      restoring = true
      void signIn(true)
    }
    const stopMedia = onMediaChange((account) => {
      if (account === p.session?.key) p.scheduleCheck()
    }).catch((error) => console.warn("Could not listen for media changes", error))
    function stateChanged() {
      if (p.session?.android) void p.poll()
    }
    function online() {
      connected = true
      if (!document.hidden) void p.refresh()
    }
    function disconnected() {
      p.network(false)
    }
    function offline() {
      connected = false
      disconnected()
    }
    function save() {
      foreground = !document.hidden
      if (!p.session) return
      if (!foreground) {
        void p.saveQueue()
        return
      }
      connected = navigator.onLine
      stateChanged()
      void p.check(true).catch((error) => p.tell(error))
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
    window.addEventListener("lowfi-state", stateChanged)
    window.addEventListener("lowfi-disconnected", disconnected)
    window.addEventListener("lowfi-back", deviceBack)
    window.addEventListener("offline", offline)
    window.addEventListener("online", online)
    document.addEventListener("visibilitychange", save)
    return () => {
      void stopMedia.then((stop) => stop?.())
      window.removeEventListener("lowfi-state", stateChanged)
      window.removeEventListener("lowfi-disconnected", disconnected)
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
      {@attach gesture({
        right: page === "Home" ? undefined : () => p.add(s, true),
        hold: () => menu(s),
      })}
    >
      {#if album}<span class="number">{i + 1}</span>{:else}<Cover {p} item={s} />{/if}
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
      <Cover {p} item={c} /><span class="meta">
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
          <Cover {p} {item} large />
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
    {#each includeMix ? mixes : [] as mix (mix.id)}
      <div class="tile">
        <button onclick={() => selectMix(mix)}>
          <Cover {p} item={mix} /><strong>{mix.name}</strong>
        </button>
        <small>
          {const mixCredits = $derived(mixArtists(mix))}
          {#if mixCredits.length}
            <Artists item={{ artists: mixCredits }} open={artist} />
          {:else}
            Low-fi
          {/if}
        </small>
        {@render quickPlay(mix.name, () => selectMix(mix, true))}
      </div>
    {/each}
    {#each items as item}
      <div class="tile">
        <a
          href={"#" + kind + "/" + encodeURIComponent(item.id)}
          onclick={(e) => {
            e.preventDefault()
            void detail(item, kind)
          }}
        >
          <Cover {p} {item} /><strong>{item.name}</strong>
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
{#snippet more(total: number, limit: number, load: () => void)}
  {#if total > limit}
    {#key limit}
      <button class="setting link" onclick={load} {@attach nearEnd(load)}>
        Show more ({total - limit} remaining)
      </button>
    {/key}
  {/if}
{/snippet}
{#snippet heading(label: string, to: Page)}
  <button class="heading" onclick={() => go(to)}>
    <h2>{label}</h2>
    <ChevronRight />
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
    <SignIn
      {p}
      {brand}
      {restoring}
      {connecting}
      bind:password
      {error}
      {signIn}
      close={() => (login = false)}
    />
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
        </button><button class={{ active: inSettings }} onclick={() => go("Settings")}>
          <Settings2 />Settings
        </button>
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
        {#if page !== "Search" && !inSettings}
          <button class="icon" aria-label="Search" onclick={() => go("Search")}><Search /></button>
        {/if}
        {#if !wide && !inSettings}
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
          {#if mixes.length || visibleNaviBeat.length}
            <h2>Made for you</h2>
            {@render shelf(visibleNaviBeat, "Playlist", true)}
          {:else if previews.length}
            <h2>Recently added</h2>
            {@render shelf(previews, "Album")}
          {/if}
          {#if p.home.favorites.length}
            <HomeRows
              label="favorites"
              count={p.home.favorites.length}
              size={p.settings.favoriteRows || (wide ? 4 : 2)}
            >
              {#snippet headingContent()}{@render heading("Favorites", "Favorites")}{/snippet}
              {#snippet children(start, end)}
                {#each p.home.favorites.slice(start, end) as s, i}
                  {@render track(s, p.home.favorites, "Favorites", start + i)}
                {/each}
              {/snippet}
            </HomeRows>
          {/if}
          {#if playlists.length}
            <HomeRows label="playlists" count={playlists.length} size={p.settings.playlistRows}>
              {#snippet headingContent()}{@render heading("Playlists", "Library")}{/snippet}
              {#snippet children(start, end)}
                {#each playlists.slice(start, end) as item}
                  {@render collection(item, "Playlist")}
                {/each}
              {/snippet}
            </HomeRows>
          {/if}
          {#if p.home.recent.length}
            <h2>Recently played</h2>
            {@render shelf(p.home.recent, "Album")}
          {/if}
          {#if p.home.songs.length}
            <HomeRows
              label="shuffle tracks"
              count={p.home.songs.length}
              size={p.settings.shuffleRows}
              onlast={moreShuffle}
            >
              {#snippet headingContent()}
                <button
                  class="heading"
                  onclick={() => p.start(p.home.songs, "Library shuffle", true)}
                >
                  <h2>Library shuffle</h2>
                  <Shuffle />
                </button>
              {/snippet}
              {#snippet children(start, end)}
                {#each p.home.songs.slice(start, end) as s, i}
                  {@render track(s, p.home.songs, "Library shuffle", start + i)}
                {/each}
              {/snippet}
            </HomeRows>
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
              {#each foundArtists.slice(0, filter === "All" ? 3 : searchLimit) as a}
                {@render collection(a, "Artist")}
              {/each}
            {/if}
            {#if (filter === "All" || filter === "Albums") && foundAlbums.length}
              <h3>Albums</h3>
              {@render collectionGrid(
                newestFirst(foundAlbums).slice(0, filter === "All" ? (wide ? 3 : 2) : searchLimit),
              )}
            {/if}
            {#if (filter === "All" || filter === "Playlists") && foundLists.length}
              <h3>Playlists</h3>
              {#each foundLists.slice(0, filter === "All" ? 3 : searchLimit) as a}
                {@render collection(a, "Playlist")}
              {/each}
            {/if}
            {#if (filter === "All" || filter === "Songs") && found.length}
              <h3>Songs</h3>
              {#each found.slice(0, searchLimit) as s}{@render track(s, [s], "Search", 0)}{/each}
            {/if}
            {const results = $derived(
              filter === "Artists"
                ? foundArtists.length
                : filter === "Albums"
                  ? foundAlbums.length
                  : filter === "Playlists"
                    ? foundLists.length
                    : found.length,
            )}
            {@render more(results, searchLimit, () => (searchLimit += batch))}
            {#if
              !searching &&
              !results &&
              (filter !== "All" ||
                !(foundAlbums.length || foundLists.length || foundArtists.length))
            }
              <p>No matches. Try another name or filter.</p>
            {/if}
          {/if}
        {:else if page === "Artists" || page === "Albums" || page === "Playlists"}
          {const category = $derived(page as keyof typeof kinds)}
          {const items = $derived(sorted(groups[category], prefs[category].sort))}
          {const shown = $derived(items.slice(0, limits[category]))}
          <BrowseControls {category} bind:preference={prefs[category]} />
          {#if (category === "Albums" || artistDates) && loadingAlbums}
            <p>Loading albums…</p>
          {:else if (category === "Albums" || artistDates) && incomplete}
            <p>Couldn’t refresh albums. Reopen this list to retry.</p>
          {:else if !items.length}
            <p>No {category.toLowerCase()} yet.</p>
          {/if}
          {#if prefs[category].layout === "List"}
            {#each shown as item (item.id)}{@render collection(item, kinds[category])}{/each}
          {:else}
            {@render collectionGrid(shown, kinds[category], prefs[category].layout)}
          {/if}
          {@render more(items.length, limits[category], () => (limits[category] += batch))}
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
          {#each settings as [name, Icon, description]}
            <button class="setting" onclick={() => go(name)}>
              <Icon />
              <span class="meta">
                {name === "Download settings" ? "Downloads" : name}
                <small>{description}</small>
              </span>
              <ChevronRight />
            </button>
          {/each}
          <a
            class="setting entity"
            href="https://github.com/LowderPlay/low-fi"
            target="_blank"
            rel="noopener noreferrer"
          >
            <ExternalLink />
            <span class="meta">
              Low-fi on GitHub<small>Version {import.meta.env.VITE_APP_VERSION}</small>
            </span>
          </a>
        {:else if page === "Account"}
          <h3>{p.account.user}</h3>
          <small class="facts">{p.account.base}</small>
          <button
            class="setting"
            onclick={() => (p.session?.online ? p.refresh() : (login = true))}
          >
            <RefreshCw />{p.session?.online ? "Refresh library" : "Sign in"}
          </button>
          <button class="setting" onclick={() => p.logout().catch((e) => p.tell(e))}>
            <LogOut />Sign out
          </button>
        {:else if page === "Home screen"}
          <HomeSettings {p} playlists={naviBeat} />
        {:else if page === "Playback"}
          <PlaybackSettings {p} />
        {:else if page === "Streaming"}
          <Streaming {p} />
        {:else if page === "Download queue" && queue}
          <DownloadQueue {p} {queue} {artist} />
          {@render downloadSettingsLink()}
        {:else if page === "Download settings" && queue}
          <DownloadSettings {p} {queue} />
          {@render queueLink()}
        {:else if page === "Appearance"}
          <Appearance {p} />
        {:else}
          {#if page === "Downloads"}
            {@render queueLink()}
            {@render downloadSettingsLink()}
            <p>Kept on this device until you remove them.</p>
          {/if}
          {#if isDetail() && selected}
            {const item = $derived(selected)}
            <div class={["detail", { portrait: page === "Artist" }]}>
              <Cover {p} {item} large />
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
              {#each
                page === "Downloads" || page === "Favorites"
                  ? visible.slice(0, limits[page])
                  : visible as s, i
              }
                {@render track(s, visible, name, i, page === "Album")}
              {/each}
            </div>
            {#if page === "Downloads" || page === "Favorites"}
              {const category = $derived(page as "Downloads" | "Favorites")}
              {@render more(visible.length, limits[category], () => (limits[category] += batch))}
            {/if}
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
    <Playback
      {p}
      {wide}
      bind:expanded
      bind:playerSheet
      {navigation}
      {byline}
      {artist}
      {menu}
      {back}
      openList={(list) => go(list.kind, list)}
    />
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
        <TrackActions {p} song={menuSong} {queueKey} {byline} {albumOf} {closeMenu} />
      {/if}
    </dialog>
  {/if}
  {#if p.waiting && !p.notice}
    <button class="toast" onclick={() => p.retry()}>Waiting for playable music · Retry</button>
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
