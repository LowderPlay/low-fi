import { test } from "node:test"
import assert from "node:assert/strict"
import { activeLine, advance, move, playable, upcoming, clock, empty, entry } from "../src/domain"
const [first, missing, copy, last] = ["a", "b", "a", "c"].map((id) => entry({ id, title: id }))
test("offline advance preserves skipped songs and duplicate occurrences", () => {
  const q = { ...empty(), now: first, next: [missing, copy, last] }
  const ready = playable(q.next, false, { a: "cached", c: "downloaded" })
  const after = advance(q, ready[0].key)
  assert.equal(after.now, copy)
  assert.deepEqual(after.next, [missing, last])
  assert.deepEqual(after.past, [first])
  assert.deepEqual(playable(after.next, true, {}), [missing, last])
  assert.deepEqual(playable(after.next, false, {}), [])
})
test("reordering does not mutate old snapshot or consume cached prefetch slots", () => {
  const before = [first, missing, copy, last]
  const after = move(before, 3, 0)
  assert.deepEqual(upcoming(after, { a: "cached" }, 2), ["c", "b"])
  assert.equal(before[0], first)
  assert.deepEqual(upcoming(after, {}, 0), [])
})
test("lyrics respect signed offsets and gaps when seeking", () => {
  const l = {
    synced: true,
    offset: 200,
    line: [
      { value: "a", start: 500, end: 900 },
      { value: "b", start: 1200 },
    ],
  }
  assert.equal(activeLine(l, 1), 1)
  assert.equal(activeLine(l, 0.8), -1)
  assert.equal(activeLine(l, 0.3), 0)
  assert.equal(activeLine({ ...l, synced: false }, 1), -1)
  assert.equal(clock(232), "3:52")
})

import { legible } from "../src/theme"
test("manual colors and sampled RGB both produce a usable accent", () => {
  assert.equal(legible("#ff9367"), legible("ff9367"))
  assert.doesNotMatch(legible("#ff9367"), /NaN/)
})
