import { test } from "node:test"
import assert from "node:assert/strict"
import {
  storage,
  artistCatalog,
  localArtist,
  albumInfo,
  credits,
  personalMixes,
} from "../src/library"
const track = {
  id: "one",
  title: "Small Hours",
  artist: "Nu",
  artistId: "r1",
  albumId: "a1",
  album: "Early",
  genre: "Ambient",
}
test("cache promotion moves a track out of cache without duplicating it", () => {
  const tracks = [track, track, { ...track, id: "two" }]
  assert.deepEqual(storage(tracks, { one: "cached" }), { downloads: [], cache: [track] })
  assert.deepEqual(storage(tracks, { one: "downloaded" }), { downloads: [track], cache: [] })
})
test("artist navigation distinguishes same-name artists and merges multiple credits", () => {
  const other = { ...track, id: "two", artistId: "r2", albumId: "a2" }
  const shared = {
    ...other,
    id: "three",
    artists: [
      { id: "r1", name: "Nu" },
      { id: "r2", name: "Nu" },
    ],
  }
  assert.equal(credits(shared).length, 2)
  const tracks = [track, other, shared]
  const list = artistCatalog(tracks, [], [])
  assert.equal(list.length, 2)
  const local = localArtist(list[0], tracks, [])
  assert.deepEqual(local.tracks, [track, shared])
  assert.equal(local.album?.length, 2)
  assert.equal(local.localTracks, true)
})
test("album details use server fields and fall back to track genre", () => {
  assert.equal(
    albumInfo({ kind: "Album", id: "a", name: "A", tracks: [track], playCount: 5 }),
    "Ambient · 5 plays",
  )
  assert.equal(
    albumInfo({
      kind: "Album",
      id: "a",
      name: "A",
      tracks: [track],
      genres: [{ name: "Jazz" }],
      recordLabels: [{ name: "Tempo" }],
    }),
    "Jazz · Tempo",
  )
})

test("Made for you requires the signed-in owner even with admin visibility", () => {
  const mix = { id: "own", name: "Daily Mix", comment: "nb1:daily", owner: "admin" }
  const visible = [
    mix,
    { ...mix, id: "shared", owner: "other" },
    { ...mix, id: "unknown", owner: undefined },
    { ...mix, id: "manual", comment: "" },
    { ...mix, id: "case", owner: "Admin" },
  ]
  assert.deepEqual(personalMixes(visible, " admin "), [mix])
  assert.deepEqual(personalMixes(visible, ""), [])
  assert.equal(visible.length, 5)
})
