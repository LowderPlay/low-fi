export type Item = {
  id: string
  name: string
  artist?: string
  coverArt?: string
  comment?: string
  year?: number
  songCount?: number
  duration?: number
}
export type Song = {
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
export type List = Item & { kind: "Album" | "Playlist" | "Mix"; tracks: Song[] }
export type Home = {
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
export type Entry = { key: string; song: Song }
export type Queue = { past: Entry[]; now?: Entry; next: Entry[]; name: string }
export type Status = Record<string, "cached" | "downloaded">
export const empty = (): Queue => ({ past: [], next: [], name: "" })
export const entry = (song: Song): Entry => ({ key: crypto.randomUUID(), song })
export const unique = <T extends { id: string }>(all: T[]) =>
  Array.from(new Map(all.map((x) => [x.id, x])).values())
export const clock = (n = 0) =>
  Math.floor(n / 60) + ":" + String(Math.floor(n % 60)).padStart(2, "0")
export function advance(q: Queue, key: string): Queue {
  const previous = q.past.findIndex((e) => e.key === key)
  const list = previous >= 0 ? q.past : q.next
  const index = list.findIndex((e) => e.key === key)
  if (index < 0) return q
  const rest = list.filter((e) => e.key !== key)
  const current = q.now ? [q.now] : []
  return {
    ...q,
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
