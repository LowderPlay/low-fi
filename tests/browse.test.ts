import { test } from "node:test"
import assert from "node:assert/strict"
import { albumCatalog, preferences, sorted } from "../src/features/browse"

test("saved library views are independent and reject sorts from other pages", () => {
  const views = preferences()
  views.Albums.layout = "Three columns"
  views.Albums.sort = "Oldest first"
  views.Playlists.sort = "Most albums"
  const restored = preferences(JSON.parse(JSON.stringify(views)))
  assert.deepEqual(restored.Albums, views.Albums)
  assert.deepEqual(restored.Playlists, { layout: "List", sort: "Name A–Z" })
  assert.equal(restored.Artists.layout, "List")
  assert.equal(restored.Favorites.sort, "Recently added")
  assert.equal(restored.Downloads.sort, "Title A–Z")
})
test("library sorts use release dates, natural names and category metadata", () => {
  const a = {
    id: "a",
    name: "Vol 10",
    year: 2025,
    albumCount: 2,
    songCount: 1,
    changed: "2025-01-02",
  }
  const b = {
    id: "b",
    name: "Vol 2",
    year: 2024,
    albumCount: 1,
    songCount: 4,
    created: "2025-02-01",
  }
  const c = { id: "c", name: "Unknown" }
  const items = [c, a, b]
  assert.deepEqual(sorted(items, "Oldest first"), [b, a, c])
  assert.deepEqual(sorted(items, "Newest first"), [a, b, c])
  assert.deepEqual(sorted(items, "Most albums"), [a, b, c])
  assert.deepEqual(sorted(items, "Most tracks"), [b, a, c])
  assert.deepEqual(sorted(items, "Recently updated"), [b, a, c])
  assert.deepEqual(sorted(items, "Name A–Z"), [c, b, a])
  assert.deepEqual(items, [c, a, b])
})
test("song sorting preserves the original favorites and download order", () => {
  const a = { id: "a", title: "A", duration: 20, artist: "Z" }
  const b = { id: "b", title: "B", duration: 10, artist: "A" }
  const items = [a, b]
  for (const sort of ["Title Z–A", "Shortest first", "Artist"])
    assert.deepEqual(sorted(items, sort), [b, a])
  assert.deepEqual(sorted(items, "Recently added"), [a, b])
})
test("album catalog deduplicates overlaps and rejects partial, repeated or canceled loads", async () => {
  const batch = Array.from({ length: 500 }, (_, i) => ({ id: String(i), name: "Album " + i }))
  const controller = new AbortController()
  const signal = controller.signal
  const albums = await albumCatalog(
    async (offset) => (offset === 500 ? [batch[499], { id: "extra", name: "Extra" }] : batch),
    signal,
  )
  assert.equal(albums.length, 501)
  await assert.rejects(
    albumCatalog(async (offset) => {
      if (offset) throw Error("Offline")
      return batch
    }, signal),
    /Offline/,
  )
  await assert.rejects(
    albumCatalog(async () => batch, signal),
    /repeated/,
  )
  await assert.rejects(
    albumCatalog(async () => {
      controller.abort()
      return batch
    }, signal),
    { name: "AbortError" },
  )
})
