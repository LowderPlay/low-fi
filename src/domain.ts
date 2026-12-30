export type Credit = { id: string; name: string }
type AlbumDate = { year?: number; month?: number; day?: number }
export type Item = {
  created?: string
  changed?: string
  releaseDate?: AlbumDate
  originalReleaseDate?: AlbumDate
  artistId?: string
  artists?: Credit[]
  albumCount?: number
  album?: Item[]
  localTracks?: boolean
  biography?: string
  notes?: string
  genre?: string
  genres?: { name: string }[]
  recordLabels?: { name: string }[]
  releaseTypes?: string[]
  playCount?: number
  id: string
  name: string
  artist?: string
  coverArt?: string
  owner?: string
  comment?: string
  year?: number
  songCount?: number
  duration?: number
}
export type Song = {
  artists?: Credit[]
  genre?: string
  year?: number
  playCount?: number
  id: string
  title: string
  artist?: string
  album?: string
  artistId?: string
  albumId?: string
  coverArt?: string
  duration?: number
  starred?: string
}
export type List = Item & { kind: "Album" | "Playlist" | "Mix" | "Artist"; tracks: Song[] }
export type Home = {
  libraryAlbums?: Item[]
  artists?: Item[]
  albums: Item[]
  recent: Item[]
  playlists: Item[]
  songs: Song[]
  favorites: Song[]
}
export type Lyric = {
  synced: boolean
  offset?: number
  line: { start?: number; end?: number; value: string }[]
}
export type Entry = { key: string; song: Song; autoplay?: true }
export type Queue = {
  past: Entry[]
  now?: Entry
  next: Entry[]
  name: string
  source?: { id: string; kind: List["kind"] }
}
export type Status = Record<string, "cached" | "downloaded">
export const empty = (): Queue => ({ past: [], next: [], name: "" })
export const entry = (song: Song): Entry => ({ key: crypto.randomUUID(), song })
export const unique = <T extends { id: string }>(all: T[]) =>
  Array.from(new Map(all.map((x) => [x.id, x])).values())
export const clock = (n = 0) =>
  Math.floor(n / 60) + ":" + String(Math.floor(n % 60)).padStart(2, "0")
// A deliberate selection moves the cursor across every intervening occurrence.
// Automatic advance can instead leave unplayable entries pending.
export function selectEntry(q: Queue, key: string): Queue {
  if (!q.now || q.now.key === key) return q
  const order = [...q.past, q.now, ...q.next]
  const index = order.findIndex((e) => e.key === key)
  if (index < 0) return q
  const now = order[index]
  return {
    ...q,
    ...(now.autoplay ? { name: "Autoplay", source: undefined } : {}),
    past: order.slice(0, index),
    now,
    next: order.slice(index + 1),
  }
}

export function removeEntry(q: Queue, key: string) {
  if (!q.now || q.now.key === key) return
  const side = q.past.some((e) => e.key === key) ? "past" : "next"
  const list = q[side]
  const index = list.findIndex((e) => e.key === key)
  if (index < 0) return
  const removed = list[index]
  const before = list[index - 1]?.key ?? (side === "next" ? q.now.key : undefined)
  const after = list[index + 1]?.key ?? (side === "past" ? q.now.key : undefined)
  return {
    removed,
    queue: { ...q, [side]: list.filter((e) => e.key !== key) },
    restore(current: Queue): Queue {
      if (!current.now) return current
      const order = [...current.past, current.now, ...current.next]
      if (order.some((e) => e.key === key)) return current
      const right = order.findIndex((e) => e.key === after)
      const left = order.findIndex((e) => e.key === before)
      if (right < 0 && left < 0) return current
      order.splice(right >= 0 ? right : left + 1, 0, removed)
      const cursor = order.indexOf(current.now)
      return { ...current, past: order.slice(0, cursor), next: order.slice(cursor + 1) }
    },
  }
}

export function advance(q: Queue, key: string): Queue {
  const previous = q.past.findIndex((e) => e.key === key)
  const list = previous >= 0 ? q.past : q.next
  const index = list.findIndex((e) => e.key === key)
  if (index < 0) return q
  const rest = list.filter((e) => e.key !== key)
  const current = q.now ? [q.now] : []
  return {
    ...q,
    ...(list[index].autoplay ? { name: "Autoplay", source: undefined } : {}),
    now: list[index],
    past: previous >= 0 ? rest : [...q.past, ...current],
    next: previous >= 0 ? [...current, ...q.next] : rest,
  }
}
export function move<T>(a: T[], from: number, to: number) {
  if (from < 0 || to < 0 || from >= a.length || to >= a.length) return a
  const b = a.slice()
  b.splice(to, 0, ...b.splice(from, 1))
  return b
}
export function playable(entries: Entry[], online: boolean, status: Status) {
  return entries.filter((e) => online || status[e.song.id])
}
export function upcoming(entries: Entry[], status: Status, count: number) {
  return [...new Set(entries.map((e) => e.song.id).filter((id) => !status[id]))].slice(0, count)
}
export function activeLine(l: Lyric | undefined, seconds: number) {
  if (!l?.synced) return -1
  const t = seconds * 1000 + (l.offset || 0)
  for (let i = l.line.length - 1; i >= 0; i--) {
    const line = l.line[i]
    if (line.start !== undefined && line.start <= t)
      return line.end === undefined || line.end > t ? i : -1
  }
  return -1
}
export function shuffle<T>(input: T[]) {
  const a = input.slice()
  for (let n = a.length - 1; n > 0; n--) {
    const j = Math.floor(Math.random() * (n + 1))
    ;[a[n], a[j]] = [a[j], a[n]]
  }
  return a
}

export function instantMix(seed: Song, recommendations: Song[] = []): List {
  return {
    id: "instant:" + seed.id,
    kind: "Mix",
    name: "Based on " + seed.title,
    coverArt: seed.coverArt,
    tracks: [seed, ...unique(recommendations).filter((s) => s.id && s.title && s.id !== seed.id)],
  }
}

// Generated entries stay behind explicit requests, including duplicate occurrences.
export function enqueue(next: Entry[], item: Entry, first: boolean) {
  let index = first ? 0 : next.length
  while (index && next[index - 1].autoplay) index--
  return [...next.slice(0, index), item, ...next.slice(index)]
}

export function continuation(
  queue: Queue,
  candidates: Song[],
  online: boolean,
  status: Status,
  excluded: ReadonlySet<string> = new Set(),
) {
  if (!queue.now) return []
  const current = queue.now.song
  const allowed = (s: Song) => (online || status[s.id]) && !excluded.has(s.id)
  const taken = new Set(queue.next.map((e) => e.song.id))
  taken.add(current.id)
  const recent = new Set(queue.past.slice(-30).map((e) => e.song.id))
  const choices = unique([...candidates, ...queue.past.map((e) => e.song)]).filter(
    (s) => s.id && s.title && allowed(s) && !taken.has(s.id),
  )
  const fresh = choices.filter((s) => !recent.has(s.id))
  if (fresh.length) return fresh.slice(0, 8)
  if (queue.next.some((e) => allowed(e.song))) return []
  if (choices.length) return choices.slice(0, 8)
  return allowed(current) ? [current] : []
}

// Media3 can advance several times while the WebView sleeps. Only entries
// submitted to the native queue can have played during that interval.
export function followNative(queue: Queue, submitted: string[], key: string) {
  const index = submitted.indexOf(key)
  if (index < 0) return advance(queue, key)
  const remaining = new Set(queue.next.map((e) => e.key))
  return submitted
    .slice(0, index + 1)
    .filter((k) => remaining.has(k))
    .reduce(advance, queue)
}
