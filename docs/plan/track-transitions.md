# CPU use during Android track changes

## Question and method

The [initial emulator comparison](android-power.md) showed 3.55 → 3.81 CPU-seconds during a minute with 20-second tracks. This follow-up separates the three transitions from the rest of the minute. It uses the indexed baseline APK and the updated APK with Media3 events, local progress interpolation and lightweight checkpoints. Both are x86-64 debug builds.

Each run starts with a fresh app profile in the same disposable Android API 37 emulator using software rendering. Sign into the [fixture](../../tests/README.md), leave Home visible, start Slow Motion from Favorites and begin measuring about four seconds later. Each run advances through All That Remains, Neon Hours and Second Nature. No manual skips are involved.

Once per second, sum user and system ticks for the Android app and WebView renderer from their process stat files, at 100 ticks per second. Take thread snapshots at the start and end. Count requests in the fixture log. The three five-second windows cover seconds 14–19, 34–39 and 54–59 from the first CPU sample. Each contains one transition based on the fixture timestamps. They include normal playback and any concurrent work. The remaining 45 seconds provide a comparison within each run.

The second baseline run had a 4.34 CPU-second spike during one five-second window. A sample returned 717 ms late, and the codec, Rust workers, JIT and graphics threads all recorded unusually high CPU use. The cause of that stall is unknown. All samples are retained. The median across individual transition windows reduces the influence of this one spike.

## Diagnostic builds

Two disposable copies of the Android project were built with the same x86-64 native library and bundled frontend as the updated APK. The production files were unchanged.

- The refill experiment notified the WebView of a changed queue revision only when the response had no further refill pending. Media3 still received every update. Controller events remained immediate.
- The delay experiment kept every source of events and waited for 240 ms of quiet before dispatching the pending state notification. This also delays visible control feedback and can starve updates during an extended burst.

## Results

Runs are in execution order. A is the indexed baseline, B is the current event-driven build, C batches refill notifications and D delays all state notifications. All columns except the request count are CPU-seconds. Window values sum app and renderer time, so multi-threaded work can exceed wall time. Each normal build has three runs, each diagnostic build one.

Run | Window 1 | Window 2 | Window 3 | Other 45 s | Full minute | Cover requests
--- | ---: | ---: | ---: | ---: | ---: | ---:
A1 | 0.62 | 0.58 | 0.48 | 1.35 | 3.03 | 2
B1 | 0.85 | 0.70 | 0.94 | 1.29 | 3.78 | 7
B2 | 0.82 | 0.74 | 0.99 | 1.44 | 3.99 | 7
A2 | 0.78 | 4.34 | 0.66 | 1.54 | 7.32 | 4
C1 | 0.75 | 0.67 | 0.71 | 1.32 | 3.45 | 4
D1 | 0.68 | 0.55 | 0.62 | 1.18 | 3.03 | 2
A3 | 0.70 | 0.52 | 0.57 | 1.27 | 3.06 | 4
B3 | 0.79 | 0.70 | 0.69 | 1.23 | 3.41 | 7

The median five-second transition window increased from 0.62 to 0.79 CPU-seconds across nine transitions per build. Median CPU time over the remaining 45 seconds fell from 1.35 to 1.29 seconds. Full-minute medians were 3.06 and 3.78 seconds. These small samples support a transition-specific effect, with considerable noise in the size of the change. The original 7% figure is not a reliable estimate.

The median combined CPU time of the Chrome in-process graphics thread and RenderThread rose from 1.02 to 1.56 seconds per minute. ExoPlayer playback rose from 0.44 to 0.46 seconds and the codec loop stayed at 0.22 seconds. These thread estimates only include threads present at both endpoints. In the last pair, Android graphics statistics counted 106 versus 142 frames over seconds 1–59. The two diagnostic versions still rendered 141 and 138 frames, respectively. Their median transition windows fell to 0.71 and 0.62 seconds with the same 500 ms progress timer. This points to the cost of the content updates during transitions beyond the increased frame count.

The final pair requested the same missing artwork four versus seven times, all at the first track change. Both submitted three plays and requested five streams, fourteen similarity lookups and three lyrics responses. The diagnostics had those same counts. The current build had no health pings in any measured minute. All three baseline minutes had four. ADB forwarding switched to an identical fixture with artwork ID logging during the last baseline run before the first transition.

This is CPU attribution on a software-rendered emulator. It does not measure phone battery use or physical GPU power. The diagnostic builds each ran once and cannot establish a precise expected saving.

## Likely mechanism

1. [Media3 controller events](../../src-tauri/gen/android/app/src/main/java/dev/lowderplay/lowfi/AudioPlugin.kt) and [queue revision notifications](../../src-tauri/gen/android/app/src/main/java/dev/lowderplay/lowfi/Continuation.kt) can arrive separately. Each discovery pass can add a suggestion. The next pass runs after 150 ms while the window is incomplete. Posting the notification to the main loop combines only events still pending in the same burst.
2. [Player.snapshot](../../src/widgets/player/model/player.svelte.ts) installs a newly deserialized queue for each observed revision. It also persists the queue and can save the catalog again for suggested tracks. A new song object can represent the same occurrence.
3. [ListeningPage](../../src/pages/listening/ui/ListeningPage.svelte) reacts to that object, resets the accent and calls [accent](../../src/shared/lib/theme.ts), which decodes an image and samples a canvas. The [cover component](../../src/widgets/player/ui/Cover.svelte) derives sources and fallback selection from the item. These are plausible sources of repeated paints and failed fetches. The measurements do not isolate the cost of each effect.

The first transition is a stress case. The [fixture](../../tests/fixture.py) supplies the deliberately invalid cover ID `missing` for All That Remains. The final pair logged artwork IDs to distinguish repeated attempts from new covers. This can amplify the cost of duplicate refreshes. The other transitions also showed bursts with no upstream artwork requests.

## Recommendation

Keep native playback, pause, seek and error feedback immediate. First make visual work depend on the effective cover ID and fallback ID, so a queue-only revision does not reset a failed cover or resample the accent. Preserve retries on reconnect or changed metadata. Batch intermediate suggestion updates with a bounded wait and a final refresh, including on failure. Retest notification controls, offline advance and missing covers before shipping. The broad delay was an experiment only.

## Follow-up with the fixes

Repeated the same 60-second test on a fresh emulator session. O1 reran B as a cross-check. F1–F3 used the updated debug APK with shared artwork and failure state, bounded refill notifications and grouped IndexedDB writes. All times are CPU-seconds. Cover requests exclude initial Home loading.

Run | Window 1 | Window 2 | Window 3 | Other 45 s | Full minute | Cover requests
--- | ---: | ---: | ---: | ---: | ---: | ---:
O1 | 0.80 | 0.67 | 0.96 | 1.33 | 3.76 | 7
F1 | 0.76 | 0.62 | 0.58 | 1.30 | 3.26 | 0
F2 | 0.70 | 0.59 | 0.49 | 1.24 | 3.02 | 0
F3 | 0.67 | 0.54 | 0.53 | 1.25 | 2.99 | 0

Against B1–B3, the median across nine transition windows fell from 0.79 to 0.59 CPU-seconds (25%). Median full-minute CPU fell from 3.78 to 3.02 seconds (20%). The other 45 seconds changed little, from 1.29 to 1.25 seconds. Median graphics thread time fell from 1.56 to 1.11 seconds. The earlier regression relative to A is no longer evident in this workload.

Each fixed run requested the missing ID once while loading Home. All three advanced to Second Nature, with three scrobbles, three now-playing reports, five streams, fourteen similarity lookups, three lyrics requests and no health pings during the minute. These runs measure the combined changes. The builds ran in groups, host checks overlapped some runs, and the fixture changes tracks unusually often. Do not extrapolate the percentage to typical listening or battery life.
