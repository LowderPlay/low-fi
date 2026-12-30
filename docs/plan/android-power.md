# Android playback activity, 2026-12-30

## Method

The baseline APK included the in-memory media index and event-driven availability. Both debug builds used the same API 37 x86-64 emulator with software rendering, a fresh fixture login and ADB reverse forwarding to the local Subsonic fixture. The emulator ran with a disposable overlay. Idle means signed in with Home visible and no track loaded. Playback started from the first favorite with the screen on. The short tracks last 20 seconds. A temporary variant of the same fixture used a 180-second tone for steady playback.

Each cell is one 60-second observation. CPU seconds sum user and system ticks from fields 14 and 15 of the Android app and WebView renderer process stat files, divided by 100 ticks per second. The fixture logged server pings. The measurements exclude system services, display, modem and host CPU. Emulator scheduling, cache state, background activity and compilation on the host can affect timings. There is no physical battery or cellular radio measurement.

| Workload | App CPU seconds before → after | Renderer CPU seconds before → after | Combined before → after | Pings before → after |
| --- | ---: | ---: | ---: | ---: |
| Idle | 0.26 → 0.02 | 0.09 → 0.03 | 0.35 → 0.05 | 4 → 0 |
| Short tracks | 2.98 → 3.13 | 0.57 → 0.68 | 3.55 → 3.81 | 4 → 0 |
| Steady playback | 1.44 → 1.26 | 0.36 → 0.37 | 1.80 → 1.63 | 4 → 0 |

The idle run removed repeated bridge calls and the healthy server ping. Short-track playback used 0.26 more CPU-seconds in the updated build. This sample includes multiple transitions and prefetches. One run cannot establish a consistent difference. Measure charge on a physical phone under controlled network, thermal and screen conditions before predicting battery life.

## Release benchmarks

Run the following separately from the project root.

```sh
cargo test --release --locked --manifest-path src-tauri/Cargo.toml --lib continuation_load -- --ignored --nocapture
TMPDIR="$HOME" cargo test --release --locked --manifest-path src-tauri/Cargo.toml --lib storage_load -- --ignored --nocapture
```

The continuation benchmark uses a stable occurrence with 40 upcoming items and 600 simulated ticks. Full responses every tick took 40.96 ms and produced 4,071,000 bytes. Using two revision-only checkpoints per three ticks took 14.51 ms and produced 1,362,600 bytes. That is a 66.5% reduction in serialized local response bytes. The accelerated run excludes HTTP, Media3, and real-time periodic disk writes. These bytes travel over loopback and do not represent cellular data.

The [storage workload](storage-load.md) passed for 100, 1,000, 10,000 and 50,000 files. At 50,000 files the medians were 0.025 ms for 100 IDs, 20.43 ms for all IDs and 27.42 ms for four simultaneous full reads. The idle 32-second availability window used 0.142 ms of process CPU. Eight forced full checks used 180.41 ms. Clearing cache retained every download. The Android emulator was running during this test.

## Transition follow-up

[Repeated measurements and diagnostic builds](track-transitions.md) isolate the additional CPU work around track changes and describe the missing-cover case.
