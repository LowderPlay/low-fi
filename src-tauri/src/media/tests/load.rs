use super::*;
use std::time::Instant;

fn cpu_ms() -> f64 {
    // Linux clock() counts process CPU across all threads in microseconds.
    unsafe extern "C" {
        fn clock() -> std::os::raw::c_long;
    }
    let micros = unsafe { clock() };
    assert!(micros >= 0);
    micros as f64 / 1000.
}

async fn measure<F: AsyncFn()>(name: &str, count: usize, runs: usize, run: F) {
    let mut times = Vec::new();
    let cpu = cpu_ms();
    for _ in 0..runs {
        let start = Instant::now();
        run().await;
        times.push(start.elapsed().as_secs_f64() * 1000.);
    }
    let used = cpu_ms() - cpu;
    times.sort_by(f64::total_cmp);
    println!(
        "{count},{name},{runs},{:.3},{:.3},{:.3},{:.3}",
        times[(runs - 1) / 2],
        times[(runs * 95).div_ceil(100) - 1],
        times.iter().sum::<f64>() / runs as f64,
        used / runs as f64
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "release storage benchmark, run alone on a disk-backed TMPDIR"]
async fn storage_load() {
    println!("files,operation,runs,p50_ms,p95_ms,mean_ms,cpu_ms");
    for count in [100, 1000, 10000, 50000] {
        let root = root();
        for folder in ["cache", "downloads"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let ids: Vec<_> = (0..count).map(|i| format!("track-{i}")).collect();
        for (i, id) in ids.iter().enumerate() {
            let resource = Resource {
                id: id.clone(),
                cover: i % 4 == 3,
            };
            let folder = if i % 2 == 0 { "downloads" } else { "cache" };
            std::fs::write(root.join(folder).join(resource.key()), BYTES).unwrap();
        }
        let start = Instant::now();
        let cpu = cpu_ms();
        let media = Media::new(root.clone(), None).await.unwrap();
        media.set_limit(512 << 20).await;
        println!(
            "{count},open+limit,1,-,-,{:.3},{:.3}",
            start.elapsed().as_secs_f64() * 1000.,
            cpu_ms() - cpu
        );
        let check = |size: usize| {
            let status = media.status(ids[..size].to_vec());
            assert_eq!(status.len(), size * 3 / 4);
            assert_eq!(status[&ids[0]], "downloaded");
            assert_eq!(status[&ids[1]], "cached");
            assert!(!status.contains_key(&ids[3]));
            std::hint::black_box(serde_json::json!(status));
        };
        check(count);
        measure("100-ids", count, 30, async || check(100)).await;
        measure("all", count, 30, async || check(count)).await;
        measure("four-all", count, 10, async || {
            std::thread::scope(|scope| {
                for _ in 0..4 {
                    scope.spawn(|| check(count));
                }
            });
        })
        .await;
        measure("limit", count, 10, async || {
            media.set_limit(512 << 20).await
        })
        .await;
        if count == 50000 {
            let mut events = media.changes();
            for active in [false, true] {
                println!("window start active={active}");
                let start = Instant::now();
                let cpu = cpu_ms();
                if !active {
                    assert!(timeout(Duration::from_secs(32), events.changed())
                        .await
                        .is_err());
                } else {
                    for tick in 1..=8 {
                        check(count);
                        tokio::time::sleep_until((start + Duration::from_secs(tick * 4)).into())
                            .await;
                    }
                }
                println!(
                    "window end active={active} wall={:?} cpu_ms={:.3}",
                    start.elapsed(),
                    cpu_ms() - cpu
                );
            }
        }
        measure("clear", count, 1, async || {
            media.clear_cache().await.unwrap()
        })
        .await;
        let remaining = media.status(ids);
        assert_eq!(remaining.len(), count / 2);
        assert!(remaining.values().all(|state| *state == "downloaded"));
        drop(media);
        std::fs::remove_dir_all(root).unwrap();
    }
}
