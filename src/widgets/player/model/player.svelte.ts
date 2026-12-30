import { DesktopPlays, Scrobbler } from "../../../features/scrobbling"
import { Downloads } from "../../../features/downloads"
import { get, set } from "idb-keyval"
import {
  api,
  apiNotice,
  connect,
  disconnect,
  setQuality,
  files,
  playback,
  type Engine,
  native,
  historyCommand,
  scrobble,
  type Account,
  type Session,
} from "../../../shared/api"
import {
  empty,
  enqueue,
  entry,
  advance,
  selectEntry,
  removeEntry,
  move,
  playable,
  shuffle,
  type Entry,
  type Queue,
} from "../../../features/queue"
import {
  instantMix,
  unique,
  type Home,
  type List,
  type Song,
  type Lyric,
  type Status,
} from "../../../entities/music"

const defaults = {
  accent: "#ff9367",
  adaptive: true,
  artistFallback: true,
  basedOn: true,
  favoriteRows: 0,
  playlistRows: 4,
  shuffleRows: 8,
  limit: 512,
  mobile: 2,
  cellularRate: 128,
  wifiRate: 0,
}
const blank = (): Home => ({ songs: [], favorites: [], albums: [], recent: [], playlists: [] })
export class Player {
  session = $state.raw<Session>()
  account = $state<Account>(
    JSON.parse(localStorage.getItem("account") || "null") || { user: "", base: "", remember: true },
  )
  settings = $state({
    ...defaults,
    ...JSON.parse(localStorage.getItem("settings") || "{}"),
  }) as typeof defaults
  home = $state.raw<Home>(blank())
  catalog = $state.raw<Song[]>([])
  lists = $state.raw<Record<string, List>>({})
  status = $state.raw<Status>({})
  downloads = $state.raw<Downloads>()
  online = $state(false)
  cellular = $state(true)
  notice = $state("")
  undo = $state<() => void>()
  timer = 0
  queue = $state.raw<Queue>(empty())
  song = $derived(this.queue.now?.song)
  playing = $state(false)
  seconds = $state(0)
  duration = $state(0)
  lyrics = $state.raw<Lyric>()
  audio = new Audio()
  loaded = ""
  generation = 0
  pending = false
  engines = $state.raw<Engine[]>([])
  engine = $state("")
  private revision = 0
  private run = 0
  private sequence = 0
  private nextTick = 0
  private edits = Promise.resolve()
  private syncing = 0
  waiting = $state<"ended" | "failed">()
  private heard = 0
  private polling = false
  private refreshing = false
  private failed = new Set<string>()
  private covers = new Map<string, Promise<string>>()
  nowPlaying = $state(false)
  scrobbling = $state(true)
  private desktopPlays?: DesktopPlays
  private scrobbler?: Scrobbler

  async setScrobbling(enabled: boolean) {
    const session = this.session
    if (!session) return
    const account = session.key
    this.scrobbler?.close()
    this.scrobbler = undefined
    this.scrobbling = enabled
    localStorage.setItem(account + ":scrobbling", String(enabled))
    const desktop = session.android ? undefined : new DesktopPlays(account, localStorage)
    this.desktopPlays = undefined
    if (!enabled) desktop?.clear()
    if (session.android) await historyCommand({ account, enabled })
    if (!enabled || this.session !== session || !this.scrobbling) return
    this.desktopPlays = desktop
    this.scrobbler = new Scrobbler(
      ({ id, time }) => scrobble(account, id, time),
      async (key) => {
        if (desktop) desktop.acknowledge(key)
        else await historyCommand({ account, ack: key })
      },
    )
  }

  constructor() {
    this.audio.onended = () => this.end()
    this.audio.ontimeupdate = () => {
      if (!this.pending) this.seconds = this.audio.currentTime
      if (this.loaded && this.desktopPlays) {
        this.desktopPlays.progress(this.audio.duration, this.audio.played)
      }
    }
    this.audio.ondurationchange = () => {
      const duration = this.audio.duration
      if (Number.isFinite(duration) && duration > 0) this.duration = duration
    }
    this.audio.onerror = () => {
      if (this.loaded) this.failedTrack()
    }
    this.audio.onplaying = () => {
      this.nextTick = 0
      this.playing = true
    }
    this.audio.onpause = () => {
      this.nextTick = 0
      this.playing = false
    }
  }
  tell(error: unknown, undo?: () => void) {
    this.undo = undo
    this.notice = typeof error === "string" ? error : (apiNotice(error) ?? "")
    clearTimeout(this.timer)
    this.timer = window.setTimeout(
      () => {
        this.notice = ""
        this.undo = undefined
      },
      undo ? 6000 : 4000,
    )
  }
  async login(password?: string) {
    const a = this.account
    const session = await connect(a, password)
    if (this.session) {
      this.generation++
      this.loaded = ""
      this.audio.pause()
      if (session.android) await native("stop")
      this.playing = false
      this.covers.clear()
    }
    if (this.session && this.session.key !== session.key) {
      this.home = blank()
      this.catalog = []
      this.lists = {}
      this.queue = empty()
      this.seconds = this.duration = 0
      this.status = {}
    }
    this.downloads = undefined
    this.session = session
    this.revision = 0
    this.run = 0
    this.waiting = undefined
    this.failed.clear()
    this.removed.clear()
    const share =
      localStorage.getItem(session.key + ":nowPlaying") ??
      localStorage.getItem(session.key + ":scrobbling")
    await this.configure(localStorage.getItem(session.key + ":engine") || "", share !== "false")
    await this.setScrobbling(localStorage.getItem(session.key + ":scrobbling") !== "false")
    if (password && a.remember && !session.saved)
      this.tell("Could not save your password. Sign in again next time.")
    localStorage.setItem("account", JSON.stringify(a))
    this.online = session.online && navigator.onLine
    const data = await get<{ home: Home; catalog: Song[]; lists: Record<string, List> }>(
      session.key,
    )
    if (data) {
      this.home = data.home
      this.catalog = data.catalog
      this.lists = data.lists
    }
    const saved = await get<{ queue: Queue; seconds: number; revision?: number }>(
      session.key + ":queue",
    )
    if (saved) {
      this.queue = saved.queue
      this.seconds = saved.seconds
      this.duration = this.song?.duration || 0
    }
    await this.snapshot(true)
    if (
      saved?.revision === this.revision &&
      !session.android &&
      saved?.queue.now?.key === this.queue.now?.key
    )
      this.seconds = saved.seconds
    void this.library()
    await files("limit", [], this.settings.limit)
    await this.check()
    this.cellular = session.android
    await this.applyQuality()
    if (session.android) await this.poll()
    this.downloads = await Downloads.open(this, session.key)
    if (this.song) void this.loadLyrics(this.song)
    if (session.online) void this.refresh()
    if (!session.android && "mediaSession" in navigator) {
      navigator.mediaSession.setActionHandler("play", () => {
        if (!this.playing) void this.toggle()
      })
      navigator.mediaSession.setActionHandler("pause", () => {
        if (this.playing) void this.toggle()
      })
      navigator.mediaSession.setActionHandler("nexttrack", () => this.skip())
      navigator.mediaSession.setActionHandler("previoustrack", () => this.skip(true))
    }
  }
  async logout() {
    this.scrobbler?.close()
    if (this.session?.android) await native("stop")
    this.audio.pause()
    await this.saveQueue()
    await disconnect(this.session?.saved || false)
    localStorage.removeItem("account")
    location.reload()
  }
  saveQueue() {
    if (this.session)
      return set(this.session.key + ":queue", {
        queue: this.queue,
        seconds: this.seconds,
        revision: this.revision,
      })
  }
  saveCatalog() {
    if (this.session)
      return set(this.session.key, { home: this.home, catalog: this.catalog, lists: this.lists })
  }
  remember(tracks: Song[], sync = true) {
    if (sync && this.session && tracks.length) {
      void playback(this.session.key, { action: "remember", songs: tracks }).catch((error) =>
        console.warn("Could not update known songs", error),
      )
    }
    this.catalog = unique([...this.catalog, ...tracks])
    void this.saveCatalog()
  }
  async refresh() {
    if (this.refreshing || !this.session?.online) return
    this.refreshing = true
    try {
      const h = await api<Partial<Home>>("home")
      this.home = { ...this.home, ...h }
      this.remember([...this.home.favorites, ...this.home.songs], false)
      void this.library()
      this.network(true)
    } catch (e) {
      this.network(false)
      const notice = apiNotice(e, this.catalog.length > 0)
      if (notice) this.tell(notice)
    } finally {
      this.refreshing = false
    }
  }
  network(on: boolean) {
    const up = on && !!this.session?.online
    if (this.online === up) return
    this.online = up
    this.wake()
    if (up) {
      this.downloads?.retry()
      this.covers.clear()
      if (this.song) void this.loadLyrics(this.song)
    }
  }
  async check() {
    if (!this.session) return
    const ids = unique([
      ...this.catalog,
      ...(this.downloads?.plan.manual || []),
      ...this.queue.next.map((e) => e.song),
      ...(this.song ? [this.song] : []),
    ]).map((s) => s.id)
    const status = await files<Status>("status", ids)
    if (JSON.stringify(status) !== JSON.stringify(this.status)) {
      this.status = status
      if (!this.online) this.wake()
    }
  }
  private portraits = $derived(
    new Map(this.home.artists?.map((artist) => [artist.id, artist.coverArt])),
  )
  portrait(item: Pick<Song, "artistId" | "artists">) {
    if (!this.settings.artistFallback) return
    const id = item.artistId || item.artists?.[0]?.id
    return id ? this.portraits.get(id) : undefined
  }
  cover(id: string) {
    if (!this.covers.has(id))
      this.covers.set(
        id,
        files<string[]>("covers", [id]).then((a) => a[0]),
      )
    return this.covers.get(id)!
  }
  private favoriteIds = $derived(new Set(this.home.favorites.map((s) => s.id)))
  private favoriteRevision = 0
  liked(song: Song) {
    return this.favoriteIds.has(song.id)
  }
  async syncFavorites() {
    try {
      await native(
        "favorites",
        this.home.favorites.map(({ id }) => ({ id })),
      )
    } catch (e) {
      this.tell(e)
    }
  }
  async favorite(song: Song) {
    const old = this.home.favorites
    const liked = this.liked(song)
    try {
      await api(liked ? "unstar" : "star", { id: song.id })
      this.home = {
        ...this.home,
        favorites: liked ? old.filter((s) => s.id !== song.id) : [song, ...old],
      }
      this.remember([song], false)
      void this.library()
      if (liked && this.downloads)
        this.downloads.plan.excluded = this.downloads.plan.excluded.filter((id) => id !== song.id)
    } catch (e) {
      this.tell(e)
    }
  }
  async loadLyrics(song: Song) {
    const key = this.session?.key + ":lyrics:" + song.id
    let data = await get<Lyric>(key)
    if (this.song?.id === song.id) this.lyrics = data
    if (data || !this.online) return
    try {
      const response = await api<{ structuredLyrics: Lyric[] }>("lyrics", {
        id: song.id,
        artist: song.artist,
        title: song.title,
      })
      const list = response.structuredLyrics.filter((l) => l.line?.length)
      data = list.find((l) => l.synced) || list[0]
      if (data) await set(key, data)
      if (this.song?.id === song.id) this.lyrics = data
    } catch {
      /* Lyrics are optional. */
    }
  }
  private removed = new Set<string>()
  async configure(engine = this.engine, nowPlaying = this.nowPlaying) {
    const session = this.session
    if (!session) return
    const { engines, selected } = await playback<{ engines: Engine[]; selected: string }>(
      session.key,
      { action: "configure", options: { ...this.settings, engine, nowPlaying } },
    )
    if (this.session !== session) return
    this.engines = engines
    this.engine = selected
    this.nowPlaying = nowPlaying
    localStorage.setItem(session.key + ":nowPlaying", String(nowPlaying))
    localStorage.setItem(session.key + ":engine", selected)
    this.wake()
  }
  private async library() {
    if (!this.session) return
    try {
      await playback(this.session.key, {
        action: "library",
        catalog: this.catalog,
        favorites: this.home.favorites,
        playlists: this.home.playlists,
      })
    } catch (error) {
      console.warn("Could not update continuation library", error)
    }
  }
  private wake() {
    this.nextTick = 0
    if (this.session?.android && this.loaded) void native("refresh").catch((e) => this.tell(e))
  }
  private async snapshot(restore = false) {
    const session = this.session
    if (!session || this.syncing || this.pending) return
    const queue = this.queue
    const saved = await playback<{
      queue: Queue
      seconds: number
      revision: number
      removed: string[]
    } | null>(session.key, { action: "read", revision: this.revision })
    if (!saved || this.session !== session || this.queue !== queue || this.pending || this.syncing)
      return
    this.revision = saved.revision
    this.removed = new Set(saved.removed)
    this.queue = saved.queue
    if (restore) {
      this.seconds = saved.seconds
      this.duration = this.song?.duration || 0
    }
    const source = this.queue.source
    if (source?.kind === "Mix" && source.id.startsWith("instant:") && this.queue.now) {
      const tracks = [...this.queue.past, this.queue.now, ...this.queue.next]
        .filter((e) => !e.autoplay)
        .map((e) => e.song)
      const list = instantMix(tracks[0], tracks.slice(1))
      this.lists = { ...this.lists, ["Mix:" + list.id]: list }
    }
    const suggested = [
      ...this.queue.past.slice(-30),
      ...(this.queue.now ? [this.queue.now] : []),
      ...this.queue.next,
    ]
      .filter((e) => e.suggested)
      .map((e) => e.song)
    if (suggested.length) this.remember(suggested, false)
    await this.saveQueue()
  }
  private async desktopTick() {
    if (
      !this.session ||
      !this.loaded ||
      this.pending ||
      this.syncing ||
      Date.now() < this.nextTick ||
      (!this.playing && !this.waiting && this.nextTick !== 0)
    )
      return
    const run = this.run
    const playing = this.playing || !!this.waiting
    const result = await playback<{ more: boolean; tracks: { id: string }[]; retry: boolean }>(
      this.session.key,
      {
        action: "tick",
        event: {
          run,
          key: this.loaded,
          sequence: ++this.sequence,
          seconds: this.seconds,
          heard: 0,
          skip: false,
          online: this.online,
          cellular: false,
          playing,
          audible:
            this.playing && !this.waiting && !this.audio.paused && this.audio.readyState >= 3,
          failed: this.waiting === "failed",
        },
      },
    )
    if (run !== this.run || this.pending) return
    if (playing === (this.playing || !!this.waiting))
      this.nextTick = Date.now() + (result.more ? 0 : this.waiting ? 3000 : 10000)
    await this.snapshot()
    if (this.waiting && !this.pending && this.run === run) {
      const next = this.queue.next.find((e) => e.key === result.tracks[0]?.id)
      if (next) this.jump(next, false)
      else if (result.retry) void this.load(this.seconds)
    }
  }
  get ready() {
    return playable(this.queue.next, this.online, this.status)
  }
  async applyQuality() {
    const bitrate = this.cellular ? this.settings.cellularRate : this.settings.wifiRate
    await setQuality(bitrate)
    await this.configure()
  }
  async applyLimit() {
    await files("limit", [], this.settings.limit)
    await this.check()
  }
  async sources(entries: Entry[]) {
    const urls = await files<string[]>(
      "urls",
      entries.map((e) => e.song.id),
    )
    return entries.map(({ song, key }, i) => ({
      id: key,
      songId: song.id,
      account: this.session?.key,
      run: this.run,
      title: song.title,
      artist: song.artist || "",
      url: urls[i],
    }))
  }
  private edit(queue: Queue) {
    const session = this.session
    const before = this.queue.next.map((e) => e.key)
    this.queue = queue
    void this.saveQueue()
    if (!session || !queue.now || (!this.revision && !this.loaded && !this.pending)) return
    const removed = [...this.removed]
    const generation = this.generation
    this.syncing++
    this.edits = this.edits
      .then(async () => {
        if (session !== this.session || generation !== this.generation) return
        await playback(session.key, {
          action: "edit",
          queue,
          removed,
          before,
          revision: this.revision,
        })
        this.wake()
      })
      .catch((e) => this.tell(e))
      .finally(() => {
        this.syncing--
      })
  }
  reorder(from: number, to: number) {
    const next = move(this.queue.next, from, to).map((e) =>
      e.suggested || e.autoplay ? { ...e, suggested: undefined, autoplay: undefined } : e,
    )
    this.edit({ ...this.queue, next })
  }
  remove(key: string) {
    const change = removeEntry(this.queue, key)
    if (!change) return
    const id = change.removed.song.id
    const wasRemoved = this.removed.has(id)
    this.removed.add(id)
    this.edit(change.queue)
    this.tell("Removed from queue", () => {
      this.undo = undefined
      this.notice = ""
      if (!wasRemoved) this.removed.delete(id)
      this.edit(change.restore(this.queue))
    })
  }
  add(song: Song, first = false) {
    if (!this.song) return this.start([song], "Queue")
    const e = entry(song),
      list = this.queue.next
    this.removed.delete(song.id)
    this.edit({ ...this.queue, next: enqueue(list, e, first) })
    this.remember([song])
    this.tell(first ? "Playing next" : "Added to queue")
  }
  instantMix(seed: Song) {
    const list = instantMix(seed)
    this.lists = { ...this.lists, ["Mix:" + list.id]: list }
    this.start(list.tracks, list.name, false, { id: list.id, kind: "Mix" })
  }
  start(tracks: Song[], name: string, random = false, source?: Queue["source"]) {
    const next = (random ? shuffle(tracks) : tracks).map(entry)
    const current = playable(next, this.online, this.status)[0]
    if (!current) return this.tell("No playable tracks. Reconnect or download music first.")
    this.queue = advance({ ...empty(), next, name, source }, current.key)
    if (this.undo) {
      this.undo = undefined
      this.notice = ""
    }
    this.removed.clear()
    this.remember(tracks, false)
    this.failed.clear()
    void this.load(0, true)
  }
  select(e: Entry) {
    const queue = selectEntry(this.queue, e.key)
    if (queue === this.queue) return
    this.queue = queue
    this.failed.clear()
    void this.load(0, false, true)
  }
  private jump(e: Entry, skip = true) {
    if (e.key === this.queue.now?.key) return this.toggle()
    this.queue = advance(this.queue, e.key)
    void this.load(0, false, skip)
  }
  skip(back = false) {
    const list = back
      ? playable([...this.queue.past].reverse(), this.online, this.status)
      : this.ready
    const target = list.find((e) => !this.failed.has(e.song.id))
    if (target) return this.jump(target)
    this.tell("No more playable tracks")
  }
  end() {
    if (!this.loaded) return
    if (!this.seconds && !this.duration) return this.failedTrack()
    this.failed.clear()
    if (this.ready.length) return this.jump(this.ready[0], false)
    this.waiting = "ended"
    this.wake()
  }
  async retry() {
    if (this.session?.android) {
      try {
        await native("play")
      } catch (error) {
        this.tell(error)
      }
    } else {
      this.wake()
      if (this.waiting === "failed") await this.load(this.seconds)
    }
  }
  async toggle() {
    if (!this.song) return
    if (this.waiting) return this.retry()
    if (!this.loaded) {
      if (!this.online && !this.status[this.song.id]) {
        this.tell(
          this.session?.online
            ? "Reconnect to resume this track."
            : "Sign in to resume this track.",
        )
        return
      }
      this.failed.clear()
      return this.load(this.seconds)
    }
    try {
      if (this.session?.android)
        this.playing = (await native(this.playing ? "pause" : "play")).playing
      else if (this.playing) this.audio.pause()
      else await this.audio.play()
      this.wake()
      if (!this.playing && !this.session?.android) void files("prefetch", [])
      void this.saveQueue()
    } catch (e) {
      this.tell(e)
    }
  }
  seek(value: number) {
    this.seconds = Math.max(0, value)
    if (!this.loaded) return
    if (this.session?.android) void native("seek", [], this.seconds)
    else this.audio.currentTime = this.seconds
  }
  async load(position: number, reset = false, skip = false) {
    const item = this.queue.now
    if (!item || !this.session) return
    const session = this.session
    const heard = session.android
      ? this.heard
      : Array.from(
          { length: this.audio.played.length },
          (_, i) => this.audio.played.end(i) - this.audio.played.start(i),
        ).reduce((a, b) => a + b, 0)
    const serial = ++this.generation
    this.waiting = undefined
    this.pending = true
    this.loaded = ""
    this.nextTick = 0
    this.heard = 0
    this.seconds = position
    this.duration = item.song.duration || 0
    this.lyrics = undefined
    void this.loadLyrics(item.song)
    void this.saveQueue()
    try {
      await this.edits
      if (serial !== this.generation) return
      const run = await playback<number>(session.key, {
        action: "start",
        queue: this.queue,
        seconds: position,
        removed: [...this.removed],
        reset,
        skip,
        heard,
      })
      if (serial !== this.generation) return
      this.run = run
      this.revision = 0
      const tracks = await this.sources([
        item,
        ...(this.session?.android ? this.ready.slice(0, 40) : []),
      ])
      if (serial !== this.generation) return
      if (this.session?.android) {
        await native("load", tracks, position)
      } else {
        if ("mediaSession" in navigator && typeof MediaMetadata !== "undefined") {
          navigator.mediaSession.metadata = new MediaMetadata({
            title: item.song.title,
            artist: item.song.artist,
            album: item.song.album,
          })
        }
        this.audio.src = tracks[0].url
        // WebKit can discard a seek made before the new source is playable.
        await this.audio.play()
        if (serial !== this.generation) return
        this.desktopPlays?.begin({ key: item.key, id: item.song.id, time: Date.now() })
        if (this.seconds > 0) this.audio.currentTime = this.seconds
      }
      if (serial !== this.generation) return
      this.loaded = item.key
      this.playing = true
      this.wake()
    } catch (error) {
      if (serial === this.generation) {
        if (!session.android && this.audio.error && this.run) {
          this.loaded = item.key
          this.failedTrack()
        } else {
          this.playing = false
          this.tell(error)
        }
      }
    } finally {
      if (serial === this.generation) this.pending = false
    }
  }
  failedTrack() {
    if (!this.queue.now) return
    this.failed.add(this.queue.now.song.id)
    this.waiting = "failed"
    this.playing = false
    this.wake()
    this.tell("Playback interrupted. Check your connection or try another track.")
  }
  async poll() {
    if (!this.session || this.polling || this.pending) return
    this.polling = true
    const generation = this.generation
    try {
      if (!this.session.android) {
        if (this.online) void this.scrobbler?.send(this.desktopPlays?.next)
        await this.desktopTick()
        return
      }
      const history = this.scrobbler
      const state = await native("state")
      if (this.online && state.connected && history === this.scrobbler)
        void history?.send(state.play)
      if (this.pending || generation !== this.generation) return
      this.cellular = state.cellular
      if (!state.connected) this.network(false)
      if (state.favoriteRevision !== this.favoriteRevision && this.online && !this.refreshing) {
        this.favoriteRevision = state.favoriteRevision
        void this.refresh()
      }
      await this.snapshot()
      if (
        this.pending ||
        generation !== this.generation ||
        !state.id ||
        this.queue.now?.key !== state.id
      )
        return
      this.heard = state.heard ?? 0
      this.waiting = state.error ? "failed" : state.ended ? "ended" : undefined
      this.run = state.run ?? this.run
      this.playing = state.playing
      if (state.id !== this.loaded) {
        this.loaded = state.id
        this.failed.clear()
        this.lyrics = undefined
        void this.loadLyrics(this.queue.now.song)
      }
      this.seconds = state.position
      this.duration = state.duration || this.song?.duration || 0
    } catch (e) {
      if (generation === this.generation) this.tell(e)
    } finally {
      this.polling = false
    }
  }
}
