import { Downloads } from "../../../features/downloads"
import { get, set } from "idb-keyval"
import {
  api,
  apiNotice,
  connect,
  disconnect,
  setQuality,
  files,
  native,
  type Account,
  type Session,
} from "../../../shared/api"
import {
  empty,
  continuation,
  followNative,
  enqueue,
  entry,
  advance,
  selectEntry,
  removeEntry,
  move,
  playable,
  upcoming,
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
  private serial = 0
  private polling = false
  private refreshing = false
  private failed = new Set<string>()
  private covers = new Map<string, Promise<string>>()
  constructor() {
    this.audio.onended = () => this.end()
    this.audio.ontimeupdate = () => {
      if (!this.pending) this.seconds = this.audio.currentTime
    }
    this.audio.ondurationchange = () => {
      const duration = this.audio.duration
      if (Number.isFinite(duration) && duration > 0) this.duration = duration
    }
    this.audio.onerror = () => {
      if (this.loaded) this.failedTrack()
    }
    this.audio.onplaying = () => {
      this.playing = true
    }
    this.audio.onpause = () => {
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
    const saved = await get<{ queue: Queue; seconds: number }>(session.key + ":queue")
    if (saved) {
      this.queue = saved.queue
      this.seconds = saved.seconds
      this.duration = this.song?.duration || 0
    }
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
    if (this.session?.android) await native("stop")
    this.audio.pause()
    await this.saveQueue()
    await disconnect(this.session?.saved || false)
    localStorage.removeItem("account")
    location.reload()
  }
  saveQueue() {
    if (this.session)
      return set(this.session.key + ":queue", { queue: this.queue, seconds: this.seconds })
  }
  saveCatalog() {
    if (this.session)
      return set(this.session.key, { home: this.home, catalog: this.catalog, lists: this.lists })
  }
  remember(tracks: Song[]) {
    this.catalog = unique([...this.catalog, ...tracks])
    void this.saveCatalog()
  }
  async refresh() {
    if (this.refreshing || !this.session?.online) return
    this.refreshing = true
    try {
      const h = await api<Partial<Home>>("home")
      this.home = { ...this.home, ...h }
      this.remember([...this.home.favorites, ...this.home.songs])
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
    this.lastSeed = ""
    this.updateUpcoming()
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
      if (!this.online) this.updateUpcoming()
    }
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
      this.remember([song])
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
  private filling = false
  private lastSeed = ""
  private nativeOrder: string[] = []

  private append(songs: Song[]) {
    const next = songs.map((song) => ({ ...entry(song), autoplay: true as const }))
    this.queue = { ...this.queue, next: [...this.queue.next, ...next] }
    this.remember(songs)
  }

  private async fill() {
    const session = this.session
    const queue = this.queue
    const online = this.online
    if (!session || !this.loaded || !this.playing || this.filling || this.failed.size) return
    const ready = this.ready
    if (ready.length > 2) return
    const seed = ready.at(-1) || queue.now
    if (!seed || this.lastSeed === seed.key) return
    this.filling = true
    this.lastSeed = seed.key
    const stale = () =>
      this.session !== session ||
      this.online !== online ||
      this.ready.length > 2 ||
      (this.ready.at(-1) || this.queue.now)?.key !== seed.key
    let committed = false
    try {
      let mix: Song[] = []
      if (online) {
        const { id, artistId } = seed.song
        const response = await api<{ songs: Song[] }>("mix", { id, artistId }).catch(
          () => undefined,
        )
        mix = response?.songs || []
        const blocked = new Set([
          this.song?.id,
          ...this.queue.next.map((e) => e.song.id),
          ...this.removed,
        ])
        if (!stale() && this.loaded && !mix.some((s) => !blocked.has(s.id))) {
          const random = await api<{ randomSongs?: { song?: Song[] } }>("getRandomSongs").catch(
            () => undefined,
          )
          mix = random?.randomSongs?.song || []
        }
      }
      if (stale() || this.failed.size || !this.loaded || !this.playing) {
        this.lastSeed = ""
        return
      }
      // A reorder or insertion during discovery belongs to the listener.
      // Select against the latest snapshot and append behind those edits.
      const songs = continuation(
        this.queue,
        [...mix, ...shuffle(this.catalog)],
        online,
        this.status,
        this.removed,
      )
      if (!songs.length) return
      committed = true
      const source = this.queue.source
      if (
        source?.kind === "Mix" &&
        source.id === "instant:" + seed.song.id &&
        !seed.autoplay &&
        !this.queue.next.length
      ) {
        const list = instantMix(seed.song, mix.length ? mix : songs)
        const tail = list.tracks.slice(1).filter((song) => !this.removed.has(song.id))
        if (tail.length) {
          this.lists = {
            ...this.lists,
            ["Mix:" + list.id]: { ...list, tracks: [seed.song, ...tail] },
          }
          this.queue = { ...this.queue, next: tail.map(entry) }
          this.remember(tail)
        } else this.append(songs)
      } else this.append(songs)
      this.updateUpcoming()
    } finally {
      this.filling = false
      if (!committed && stale()) void this.fill()
    }
  }
  get ready() {
    return playable(this.queue.next, this.online, this.status)
  }
  async applyQuality() {
    const bitrate = this.cellular ? this.settings.cellularRate : this.settings.wifiRate
    await setQuality(bitrate)
  }
  async applyLimit() {
    await files("limit", [], this.settings.limit)
    await this.check()
  }
  prefetch() {
    const count = this.session?.android && this.cellular ? this.settings.mobile : 2
    void files(
      "prefetch",
      this.online && this.playing ? upcoming(this.queue.next, this.status, count) : [],
    )
  }
  async sources(entries: Entry[]) {
    const urls = await files<string[]>(
      "urls",
      entries.map((e) => e.song.id),
    )
    return entries.map(({ song, key }, i) => ({
      id: key,
      songId: song.id,
      title: song.title,
      artist: song.artist || "",
      url: urls[i],
    }))
  }
  updateUpcoming() {
    void this.saveQueue()
    if (!this.loaded) return
    this.prefetch()
    void this.fill()
    if (this.session?.android) {
      const serial = ++this.serial
      void this.sources(this.ready.slice(0, 40))
        .then((items) => {
          if (serial === this.serial && !this.pending) {
            this.nativeOrder = items.map((i) => i.id)
            return native("upcoming", items)
          }
        })
        .catch((e) => this.tell(e))
    }
  }
  reorder(from: number, to: number) {
    this.queue = { ...this.queue, next: move(this.queue.next, from, to) }
    this.updateUpcoming()
  }
  remove(key: string) {
    const change = removeEntry(this.queue, key)
    if (!change) return
    const id = change.removed.song.id
    const wasRemoved = this.removed.has(id)
    this.removed.add(id)
    this.queue = change.queue
    this.updateUpcoming()
    this.tell("Removed from queue", () => {
      this.undo = undefined
      this.notice = ""
      if (!wasRemoved) this.removed.delete(id)
      this.queue = change.restore(this.queue)
      this.updateUpcoming()
    })
  }
  add(song: Song, first = false) {
    if (!this.song) return this.start([song], "Queue")
    const e = entry(song),
      list = this.queue.next
    this.removed.delete(song.id)
    this.queue = { ...this.queue, next: enqueue(list, e, first) }
    this.remember([song])
    this.updateUpcoming()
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
    this.remember(tracks)
    this.failed.clear()
    void this.load(0)
  }
  select(e: Entry) {
    const queue = selectEntry(this.queue, e.key)
    if (queue === this.queue) return
    this.queue = queue
    this.failed.clear()
    void this.load(0)
  }
  private jump(e: Entry) {
    if (e.key === this.queue.now?.key) return this.toggle()
    this.queue = advance(this.queue, e.key)
    void this.load(0)
  }
  skip(back = false) {
    const list = back
      ? playable([...this.queue.past].reverse(), this.online, this.status)
      : this.ready
    const target = list.find((e) => !this.failed.has(e.song.id))
    if (target) return this.jump(target)
    if (!back && this.continueLocally()) return
    this.tell("No more playable tracks")
  }
  private continueLocally() {
    const songs = continuation(
      this.queue,
      shuffle(this.catalog),
      this.online && !this.failed.size,
      this.status,
      new Set([...this.failed, ...this.removed]),
    )
    if (!songs.length) return false
    this.append(songs)
    this.jump(this.queue.next[this.queue.next.length - songs.length])
    return true
  }
  end() {
    if (!this.loaded) return
    if (!this.seconds && !this.duration) return this.failedTrack()
    this.failed.clear()
    if (this.ready.length) this.skip()
    else if (!this.continueLocally()) {
      this.playing = false
      this.loaded = ""
      this.seconds = 0
      void this.saveQueue()
    }
  }
  async toggle() {
    if (!this.song) return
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
      this.prefetch()
      void this.fill()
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
  async load(position: number) {
    const item = this.queue.now
    if (!item) return
    const serial = ++this.generation
    const initial = this.queue
    this.pending = true
    this.loaded = ""
    this.serial++
    this.seconds = position
    this.duration = item.song.duration || 0
    this.lyrics = undefined
    void this.loadLyrics(item.song)
    void this.saveQueue()
    try {
      const tracks = await this.sources([
        item,
        ...(this.session?.android ? this.ready.slice(0, 40) : []),
      ])
      if (serial !== this.generation) return
      if (this.session?.android) {
        this.nativeOrder = tracks.slice(1).map((t) => t.id)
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
        if (this.seconds > 0) this.audio.currentTime = this.seconds
      }
      if (serial !== this.generation) return
      this.loaded = item.key
      this.playing = true
      if (this.session?.android && initial !== this.queue) this.updateUpcoming()
      else {
        this.prefetch()
        void this.fill()
      }
    } catch {
      if (serial === this.generation) this.failedTrack()
    } finally {
      if (serial === this.generation) this.pending = false
    }
  }
  failedTrack() {
    if (!this.queue.now) return
    this.failed.add(this.queue.now.song.id)
    this.loaded = ""
    this.playing = false
    const next = this.ready.find((e) => this.status[e.song.id] && !this.failed.has(e.song.id))
    if (this.failed.size < 3) {
      if (next) return this.jump(next)
      if (this.continueLocally()) return
    }
    this.tell("Playback interrupted. Check your connection or try another track.")
  }
  async poll() {
    if (!this.session?.android || this.polling || this.pending) return
    this.polling = true
    const generation = this.generation
    try {
      const state = await native("state")
      if (this.pending || generation !== this.generation) return
      if (this.cellular !== state.cellular) {
        this.cellular = state.cellular
        await this.applyQuality()
        if (this.loaded) this.prefetch()
      }
      if (!state.connected) this.network(false)
      if (state.favoriteRevision !== this.favoriteRevision && this.online && !this.refreshing) {
        this.favoriteRevision = state.favoriteRevision
        void this.refresh()
      }
      if (!state.id || !this.loaded) return
      const resumed = !this.playing && state.playing
      this.playing = state.playing
      if (state.id !== this.loaded) {
        const all = [...this.queue.next, ...this.queue.past]
        const item = all.find((e) => e.key === state.id)
        if (!item) return
        this.loaded = item.key
        this.failed.clear()
        this.queue = followNative(this.queue, this.nativeOrder, item.key)
        this.lyrics = undefined
        void this.loadLyrics(item.song)
        this.updateUpcoming()
      }
      this.seconds = state.position
      this.duration = state.duration || this.song?.duration || 0
      if (resumed) void this.fill()
      if (state.error) this.failedTrack()
      else if (state.ended) this.end()
    } catch (e) {
      this.tell(e)
    } finally {
      this.polling = false
    }
  }
}
