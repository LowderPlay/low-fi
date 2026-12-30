import { test } from "node:test"
import assert from "node:assert/strict"
import { newPlan, pendingDownloads, downloadPolicy } from "../src/features/downloads"

const [a, b, c, d] = ["a", "b", "c", "d"].map((id) => ({ id, title: id }))

test("automatic downloads are opt-in, respect cancellations and retain explicit requests", () => {
  const plan = newPlan()
  plan.manual = [b, c, b]
  const favorites = [a, b, d]
  assert.deepEqual(pendingDownloads(plan, favorites, {}), [b, c])
  plan.automatic = true
  assert.deepEqual(pendingDownloads(plan, favorites, { b: "cached", c: "downloaded" }), [b, a, d])
  plan.excluded = [a.id]
  assert.deepEqual(pendingDownloads(plan, favorites, {}), [b, c, d])
  assert.deepEqual(pendingDownloads(plan, [], {}), [b, c])
})

test("downloads wait offline, pause on cellular by default and switch quality on reconnect", () => {
  const plan = newPlan()
  assert.equal(downloadPolicy(plan, false, false), "Waiting for connection")
  assert.equal(downloadPolicy(plan, true, true), "Waiting for Wi-Fi")
  assert.equal(downloadPolicy(plan, true, false), 0)
  plan.mobile = 128
  plan.wifi = 320
  assert.equal(downloadPolicy(plan, true, true), 128)
  assert.equal(downloadPolicy(plan, true, false), 320)
  plan.paused = true
  assert.equal(downloadPolicy(plan, true, false), "Paused")
})
