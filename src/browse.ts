import type { Item, Song } from "./domain"
import { dateKey } from "./library"

const names = ["Name A–Z", "Name Z–A"] as const
const tracks = [
  "Title A–Z",
  "Title Z–A",
  "Artist",
  "Album",
  "Longest first",
  "Shortest first",
] as const
export const sorting = {
  Albums: ["Newest first", "Oldest first", ...names, "Artist", "Most tracks"],
  Artists: [...names, "Most albums"],
  Playlists: [...names, "Recently updated", "Most tracks", "Longest first"],
  Downloads: tracks,
  Favorites: ["Recently added", ...tracks],
} as const
export type Category = keyof typeof sorting
export type Layout = "List" | "Two columns" | "Three columns"
export type Preference = { layout: Layout; sort: string }
export function preferences(saved: Partial<Record<Category, Preference>> = {}) {
  const result = {} as Record<Category, Preference>
  for (const key of Object.keys(sorting) as Category[]) {
    const value = saved[key]
    const options: readonly string[] = sorting[key]
    result[key] = {
      layout:
        value && ["List", "Two columns", "Three columns"].includes(value.layout)
          ? value.layout
          : key === "Albums"
            ? "Two columns"
            : "List",
      sort: value && options.includes(value.sort) ? value.sort : options[0],
    }
  }
  return result
}
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" })
function numeric(a: number, b: number, ascending = false) {
  if (!a || !b) return Number(!a) - Number(!b)
  return ascending ? a - b : b - a
}
export function sorted<T extends Item | Song>(items: T[], sort: string): T[] {
  const title = (i: T) => ("name" in i ? i.name : i.title)
  const byName = (a: T, b: T) => collator.compare(title(a), title(b))
  if (sort === "Recently added") return items
  return [...items].sort((a, b) => {
    switch (sort) {
      case "Name Z–A":
      case "Title Z–A":
        return byName(b, a)
      case "Artist":
        return collator.compare(a.artist || "", b.artist || "") || byName(a, b)
      case "Longest first":
      case "Shortest first":
        return numeric(a.duration || 0, b.duration || 0, sort === "Shortest first")
    }
    if ("name" in a && "name" in b) {
      switch (sort) {
        case "Newest first":
        case "Oldest first":
          return numeric(dateKey(a), dateKey(b), sort === "Oldest first")
        case "Most tracks":
          return (b.songCount || 0) - (a.songCount || 0)
        case "Most albums":
          return (b.albumCount || 0) - (a.albumCount || 0)
        case "Recently updated":
          return numeric(
            Date.parse(a.changed || a.created || ""),
            Date.parse(b.changed || b.created || ""),
          )
      }
    } else if ("title" in a && "title" in b && sort === "Album")
      return collator.compare(a.album || "", b.album || "")
    return byName(a, b)
  })
}

export async function albumCatalog(load: (offset: number) => Promise<Item[]>, signal: AbortSignal) {
  const albums = new Map<string, Item>()
  for (let offset = 0; ;) {
    const batch = await load(offset)
    signal.throwIfAborted()
    const before = albums.size
    for (const album of batch) if (album?.id && album.name) albums.set(album.id, album)
    if (batch.length < 500) return [...albums.values()]
    if (before === albums.size) throw new Error("Server repeated the same album page.")
    offset += batch.length
  }
}
