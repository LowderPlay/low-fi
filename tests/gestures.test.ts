import { test } from "node:test"
import assert from "node:assert/strict"
import { direction } from "../src/shared/lib/gestures"

test("direction ignores tap jitter and ambiguous diagonal motion", () => {
  assert.equal(direction(6, -2), undefined)
  assert.equal(direction(28, 27), undefined)
  assert.equal(direction(30, 4), "right")
  assert.equal(direction(-30, 4), "left")
  assert.equal(direction(6, -40), "up")
  assert.equal(direction(6, 40), "down")
})
