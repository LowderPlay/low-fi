# Local storage load test

2026-12-30, production code at `678f9b2`. Fedora Linux, Ryzen 5 7600, Btrfs on NVMe, optimized Rust test binary. Run alone from the repository root with a disk-backed temporary directory.

```sh
TMPDIR="$HOME" cargo test --release --locked --manifest-path src-tauri/Cargo.toml --lib storage_load -- --ignored --nocapture
```

The test creates a random temporary account per size. Half the entries are downloads, a quarter cached audio and a quarter covers. Files contain tiny synthetic payloads. The full request has as many distinct song IDs as files, with 75% audio hits and 25% misses. It checks status counts and sample values, builds the same JSON value as the Rust command and verifies that clearing the cache preserves downloads. Setup and final fixture removal are outside the timings.

## Original baseline with warm filesystem metadata

Times in milliseconds. Each single-request measurement uses 30 runs. CPU is mean process time across threads including ID cloning, assertions and JSON construction. Elapsed percentiles use nearest ranks. The four-request column measures median elapsed time to finish a burst of four overlapping full requests across ten runs.

| Files | 100 IDs median | Full median | Full p95 | Full CPU | Four requests |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.119 | 0.120 | 0.137 | 0.124 | 0.308 |
| 1,000 | 0.698 | 1.254 | 1.471 | 1.193 | 3.063 |
| 10,000 | 5.796 | 12.241 | 13.109 | 11.759 | 34.316 |
| 50,000 | 28.080 | 66.550 | 75.666 | 65.178 | 200.847 |

| Files | Open and set limit once | Reapply limit median of ten | Clear cache once |
| ---: | ---: | ---: | ---: |
| 100 | 0.436 | 0.112 | 2.064 |
| 1,000 | 2.174 | 0.939 | 18.067 |
| 10,000 | 18.396 | 7.759 | 210.700 |
| 50,000 | 89.291 | 41.991 | 1,020.442 |

The 512 MB limit exceeds the fixture size. Reapplying it measures a scan and sort without eviction. Clear deletes half the files. Each open and clear timing is a single observation after fixture creation or use, with warm metadata.

## Original polling cost

[ListeningPage](../../src/pages/listening/ui/ListeningPage.svelte) originally scheduled [player.check](../../src/widgets/player/model/player.svelte.ts) every four seconds while signed in. It collects the catalog, manual requests, upcoming songs and current song, deduplicated by ID. The benchmark models only the Rust status work at this cadence. WebView timers may be suspended or throttled.

With 50,000 files, the process used 0.556 ms CPU over 32 seconds with eight timer waits alone and 505.013 ms with eight full checks at four-second intervals. The difference averages 1.58% of one logical CPU, equivalent to 56.8 CPU-seconds per hour if sustained. This is a short paired observation. It excludes WebView work, IPC, queue saves, playback, network and decoding.

No battery was present on this desktop and ADB listed no connected device. CPU time cannot establish battery drain. A phone comparison would need matched playback, network, screen and thermal conditions with and without polling, measuring charge consumed over repeated runs.

## Baseline interpretation

With the request held at 100 IDs, median time rose from 0.119 ms to 28.080 ms as the file count increased. [Media::status](../../src-tauri/src/media/mod.rs) enumerates both directories on every call. At 50,000 files the full request took another 38 ms over the small one. Indexing files alone would still leave work proportional to the requested IDs and returned statuses.

This test did not compare SQLite or measure IndexedDB. It does not establish that a database migration is needed.

## Indexed storage and event notifications

The command above now runs the indexed implementation. For a paired comparison, reran the old implementation from an archive of `678f9b2` and the new implementation sequentially. Both runs used four scoped OS threads for each burst, including thread startup. Each old worker drove the async call on the Tokio runtime. The original baseline used four futures on one task, which would serialize synchronous index reads. Compare the four-thread results within this table only.

All values are milliseconds, shown as old → indexed. Single and burst times are medians, CPU is the mean for one full request.

| Files | 100 IDs | Full request | Full p95 | Full CPU | Four full requests |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.118 → 0.025 | 0.122 → 0.025 | 0.140 → 0.052 | 0.121 → 0.026 | 0.243 → 0.093 |
| 1,000 | 0.612 → 0.025 | 1.182 → 0.269 | 1.368 → 0.295 | 1.150 → 0.271 | 1.519 → 0.432 |
| 10,000 | 5.819 → 0.024 | 13.150 → 3.530 | 14.091 → 3.644 | 12.787 → 3.422 | 15.121 → 4.203 |
| 50,000 | 29.665 → 0.025 | 74.035 → 20.142 | 79.287 → 21.391 | 71.862 → 19.615 | 87.857 → 25.288 |

At 50,000 files, full-request CPU fell 72.7%. A fixed 100-ID request stayed near 0.025 ms across library sizes. Full requests still hash each requested ID and build a JSON response. Opening and applying the limit increased from 89.403 to 105.463 ms in one observation. Reapplying the limit took 43.359 → 42.794 ms. Eviction still examines disk metadata.

One clear of 25,000 cache entries took 1,160.070 → 1,058.136 ms. All 25,000 permanent downloads remained available.

In the indexed run the Rust process used 0.088 ms CPU waiting for changes over 32 seconds with no mutations. No events arrived. Forcing eight indexed full checks at the former cadence consumed 152.770 ms CPU in a second 32-second window. The original polling measurement was 505.013 ms. The listener measurement isolates idle availability work and excludes the running app, including its queue-save timer, playback continuation and any real transfers. These are CPU measurements only. Phone power and battery impact remain unmeasured.

## Index memory

An isolated optimized Linux x86-64 harness compiled the current Index and scan implementation with rustc 1.101.0. A counting System allocator tracked live requested Rust heap bytes after both scans and peak bytes while rebuilding both sets with the old index still live. The inline index adds 96 bytes. The harness excluded allocator overhead, the watch channel, OS buffers, player state and status responses. These figures measure fresh sets. Removal can retain capacity until reconciliation.

| Files | Cached audio | Downloads | Live heap bytes | Rescan peak bytes |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 25 | 50 | 1,664 | 4,024 |
| 1,000 | 250 | 500 | 26,144 | 61,144 |
| 10,000 | 2,500 | 5,000 | 208,928 | 487,640 |
| 50,000 | 12,500 | 25,000 | 835,616 | 1,949,912 |
| 50,000 | 0 | 50,000 | 1,114,128 | 2,785,464 |

Artwork contributes no index entries. Each set stores 16-byte digests. A track with both copies occupies one entry in each set.
