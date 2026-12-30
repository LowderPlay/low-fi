use super::*;
use axum::{
    extract::{Path, Query},
    routing::get,
    Json, Router,
};
use tokio::{fs, net::TcpListener};

fn song(n: usize) -> Value {
    json!({"id":format!("s{n}"),"title":format!("Track {n}"),"artistId":format!("a{n}")})
}
fn entry(n: usize) -> Value {
    json!({"key":format!("key{n}"),"song":song(n%15)})
}
fn queue(n: usize) -> Value {
    json!({"now":entry(0),"past":[],"next":(1..n).map(entry).collect::<Vec<_>>(),"name":"Playlist","source":{"id":"p","kind":"Playlist"}})
}
async fn fixture() -> (PathBuf, Media) {
    let (root, media, _) = reporting_fixture().await;
    (root, media)
}
async fn reporting_fixture() -> (
    PathBuf,
    Media,
    tokio::sync::mpsc::UnboundedReceiver<HashMap<String, String>>,
) {
    let (reports, received) = tokio::sync::mpsc::unbounded_channel();
    async fn request(
        Path(path): Path<String>,
        Query(q): Query<HashMap<String, String>>,
    ) -> Json<Value> {
        let mut response = match path.as_str() {
            "getOpenSubsonicExtensions.view" => json!({
                "openSubsonicExtensions":[{"name":"sonicSimilarity","versions":[1]}]
            }),
            "getSonicSimilarTracks.view" if q["id"] == "slow" => {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                json!({})
            }
            "getSonicSimilarTracks.view" if q["id"] == "empty" => json!({}),
            "getSimilarSongs2.view" => json!({"similarSongs2":{"song":[]}}),
            "getSonicSimilarTracks.view" => {
                let matches: Vec<_> = (0..26)
                    .filter(|n| format!("s{n}") != q["id"])
                    .map(|n| json!({"similarity":0.95 - n as f64 * 0.02,"entry":song(n)}))
                    .collect();
                json!({"sonicMatch":matches})
            }
            "getPlaylist.view" => json!({
                "playlist":{"owner":"sam","comment":"nb1:timeofday:morning:2026-07-28:affinity:1","entry":[song(2)]}
            }),
            "getRandomSongs.view" => json!({"randomSongs":{"song":[song(27)]}}),
            _ => panic!("Unexpected request {path}"),
        };
        response["status"] = json!("ok");
        Json(json!({"subsonic-response":response}))
    }
    let route = Router::new()
        .route(
            "/rest/scrobble.view",
            get(
                move |Query(params): Query<HashMap<String, String>>| async move {
                    let rejected = params["id"] == "s1";
                    reports.send(params).unwrap();
                    Json(if rejected {
                        json!({"subsonic-response":{"status":"failed","error":{"code":70}}})
                    } else {
                        json!({"subsonic-response":{"status":"ok"}})
                    })
                },
            ),
        )
        .route(
            "/rest/stream.view",
            get(|| async { ([("content-type", "audio/mpeg")], "ID3mockbytes") }),
        )
        .route("/rest/{path}", get(request));
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = Server::new(
        &format!("http://{}", socket.local_addr().unwrap()),
        "sam",
        "password",
    )
    .unwrap();
    tokio::spawn(async move { axum::serve(socket, route).await.unwrap() });
    let root = std::env::temp_dir().join(format!("lowfi-{:032x}", rand::random::<u128>()));
    let media = Media::new(root.clone(), Some(server)).await.unwrap();
    (root, media, received)
}

async fn command(media: &Media, value: Value) -> Value {
    media
        .playback()
        .command(media, serde_json::from_value(value).unwrap())
        .await
        .unwrap()
}
async fn configure(media: &Media, id: &str) -> Value {
    command(media,json!({"action":"configure","options":{"engine":id,"nowPlaying":false,"mobile":0,"wifiRate":0,"cellularRate":128}})).await
}
async fn start(media: &Media, queue: Value) -> Value {
    command(media,json!({"action":"start","queue":queue,"removed":[],"reset":true,"heard":0,"skip":false,"seconds":0})).await
}
fn event(run: &Value, key: &str, n: usize) -> Value {
    json!({"run":run,"key":key,"sequence":n,"online":true,"playing":true,"audible":true,"cellular":true,"seconds":1.5,"heard":90,"skip":false,"failed":false})
}
async fn read(media: &Media) -> Value {
    command(media, json!({"action":"read"})).await
}

#[tokio::test]
async fn native_service_rolls_past_40_and_restarts_from_checkpoint_without_ui() {
    for engine in ["personalized", "classic"] {
        let (root, media) = fixture().await;
        configure(&media, engine).await;
        let run = start(&media, queue(45)).await;
        let client = reqwest::Client::new();
        let mut url = media.url("s0");
        let mut key = "key0".to_owned();
        let mut keys = HashSet::new();
        for n in 1..=201 {
            assert!(keys.insert(key.clone()));
            let response = client
                .post(format!("{url}/queue"))
                .header("X-Lowfi-Player", "1")
                .json(&event(&run, &key, n))
                .send()
                .await
                .unwrap();
            assert!(response.status().is_success());
            let batch = response.json::<Value>().await.unwrap();
            let tracks = batch["tracks"].as_array().unwrap();
            assert!(!tracks.is_empty() && tracks.len() <= 40);
            key = tracks[0]["id"].as_str().unwrap().into();
            if n < 45 {
                assert_eq!(key, format!("key{n}"))
            }
            url = tracks[0]["url"].as_str().unwrap().into();
        }
        let snapshot = read(&media).await;
        assert_eq!(snapshot["queue"]["past"].as_array().unwrap().len(), 200);
        assert_eq!(snapshot["queue"]["name"], "Autoplay");
        drop(media);
        let reopened = Media::new(root.clone(), None).await.unwrap();
        assert_eq!(read(&reopened).await, snapshot);
        fs::remove_dir_all(root).await.unwrap();
    }
}

#[tokio::test]
async fn default_engine_boosts_favorites_without_overriding_musical_relevance() {
    let (root, media) = fixture().await;
    assert_eq!(
        configure(&media, "unknown").await["selected"],
        "personalized"
    );
    for (favorites, want) in [(vec![], "s1"), (vec![song(2), song(28)], "s2")] {
        command(
            &media,
            json!({"action":"library","catalog":[song(28)],"favorites":favorites,"playlists":[]}),
        )
        .await;
        let run = start(&media, queue(1)).await;
        let result = command(
            &media,
            json!({"action":"tick","event":event(&run,"key0",1)}),
        )
        .await;
        assert_eq!(result["tracks"][0]["songId"], want);
        for n in 2..=6 {
            command(
                &media,
                json!({"action":"tick","event":event(&run,"key0",n)}),
            )
            .await;
        }
        assert_eq!(
            read(&media).await["queue"]["next"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
    }
    configure(&media, "classic").await;
    let mut mix = queue(1);
    mix["source"] = json!({"kind":"Mix","id":"instant:s0"});
    let run = start(&media, mix).await;
    let first = command(
        &media,
        json!({"action":"tick","event":event(&run,"key0",1)}),
    )
    .await;
    assert_eq!(first["tracks"].as_array().unwrap().len(), 25);
    assert_eq!(first["tracks"][0]["songId"], "s1");
    configure(&media, "personalized").await;
    assert_eq!(
        read(&media).await["queue"]["next"]
            .as_array()
            .unwrap()
            .len(),
        25
    );
    fs::remove_dir_all(root).await.unwrap()
}

#[tokio::test]
async fn offline_rotation_preserves_unavailable_requests_and_waits_when_empty() {
    for engine in ["personalized", "classic"] {
        let (root, media) = fixture().await;
        configure(&media, engine).await;
        command(
            &media,
            json!({"action":"library","catalog":[song(2),song(3)],"favorites":[],"playlists":[]}),
        )
        .await;
        let run = start(&media, queue(2)).await;
        let mut tick = event(&run, "key0", 1);
        tick["online"] = json!(false);
        let empty = command(&media, json!({"action":"tick","event":tick})).await;
        assert_eq!(empty["tracks"], json!([]));
        media.download("s0", 0).await.unwrap();
        tick["sequence"] = json!(2);
        let one = command(&media, json!({"action":"tick","event":tick})).await;
        assert_eq!(one["tracks"][0]["songId"], "s0");
        assert_ne!(one["tracks"][0]["id"], "key0");
        media.download("s2", 0).await.unwrap();
        let mut key = one["tracks"][0]["id"].clone();
        for n in 3..=47 {
            tick["key"] = key;
            tick["sequence"] = json!(n);
            let batch = command(&media, json!({"action":"tick","event":tick})).await;
            assert_eq!(
                batch["tracks"][0]["songId"],
                if n % 2 == 1 { "s2" } else { "s0" }
            );
            key = batch["tracks"][0]["id"].clone();
        }
        let restored = command(
            &media,
            json!({"action":"tick","event":event(&run,key.as_str().unwrap(),48)}),
        )
        .await;
        assert_eq!(restored["tracks"][0]["id"], "key1");
        fs::remove_dir_all(root).await.unwrap();
    }
}

#[tokio::test]
async fn stale_edits_keep_advances_and_old_sessions_cannot_replace_the_queue() {
    let (root, media) = fixture().await;
    configure(&media, "personalized").await;
    let run = start(&media, queue(4)).await;
    let revision = read(&media).await["revision"].clone();
    let tick = event(&run, "key1", 1);
    command(&media, json!({"action":"tick","event":tick})).await;
    let mut edit = queue(4);
    edit["next"] = json!([entry(9), entry(1), entry(3)]);
    command(&media,json!({"action":"edit","queue":edit,"before":["key1","key2","key3"],"revision":revision,"removed":["s2"]})).await;
    let snapshot = read(&media).await;
    assert_eq!(snapshot["queue"]["now"]["key"], "key1");
    assert_eq!(snapshot["queue"]["next"][0]["key"], "key9");
    assert_eq!(snapshot["queue"]["next"][1]["key"], "key3");
    let run2 = start(&media, queue(1)).await;
    assert_ne!(run, run2);
    let response = reqwest::Client::new()
        .post(format!("{}/queue", media.url("s1")))
        .header("X-Lowfi-Player", "1")
        .json(&tick)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 409);
    assert_eq!(read(&media).await["queue"]["now"]["key"], "key0");
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn slot_for_an_additional_engine_uses_the_same_selection_and_delivery_path() {
    let (root, media) = fixture().await;
    let options = configure(&media, "test").await;
    assert_eq!(options["selected"], "test");
    command(
        &media,
        json!({"action":"library","favorites":[],"playlists":[],"catalog":[song(7)]}),
    )
    .await;
    let run = start(&media, queue(1)).await;
    let batch = command(
        &media,
        json!({"action":"tick","event":event(&run,"key0",1)}),
    )
    .await;
    assert_eq!(batch["tracks"][0]["songId"], "s7");
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn every_source_reaches_continuation_in_both_modes() {
    for engine in ["classic", "personalized"] {
        let (root, media) = fixture().await;
        configure(&media, engine).await;
        for kind in [
            "Track",
            "Mix",
            "Album",
            "Playlist",
            "Favorites",
            "Downloads",
            "Shuffle",
            "Queue",
        ] {
            let mut initial = queue(if matches!(kind, "Track" | "Mix") {
                1
            } else {
                4
            });
            initial["name"] = json!(kind);
            initial["source"] = match kind {
                "Album" | "Playlist" => json!({"kind":kind,"id":"collection"}),
                "Mix" => json!({"kind":"Mix","id":"instant:s0"}),
                _ => Value::Null,
            };
            if kind == "Shuffle" {
                initial["next"] = json!([entry(3), entry(1), entry(2)])
            }
            let run = start(&media, initial.clone()).await;
            let mut key = "key0".to_string();
            let mut seen = HashSet::new();
            for n in 1..=55 {
                assert!(seen.insert(key.clone()));
                let batch =
                    command(&media, json!({"action":"tick","event":event(&run,&key,n)})).await;
                let next = &batch["tracks"][0];
                if let Some(request) = initial["next"].get(n - 1) {
                    assert_eq!(next["id"], request["key"])
                }
                key = next["id"].as_str().unwrap().into();
            }
            assert_eq!(read(&media).await["queue"]["name"], "Autoplay");
        }
        fs::remove_dir_all(root).await.unwrap();
    }
}

#[tokio::test]
async fn rejected_or_repeated_native_events_do_not_advance() {
    let (root, media) = fixture().await;
    configure(&media, "classic").await;
    let run = start(&media, queue(6)).await;
    let client = reqwest::Client::new();
    let url = format!("{}/queue", media.url("s1"));
    let post = || client.post(&url).json(&event(&run, "key1", 1));
    assert_eq!(post().send().await.unwrap().status(), 403);
    assert_eq!(
        post()
            .header("X-Lowfi-Player", "1")
            .header("Origin", "null")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(read(&media).await["queue"]["now"]["key"], "key0");
    assert_eq!(
        post()
            .header("X-Lowfi-Player", "1")
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        post()
            .header("X-Lowfi-Player", "1")
            .send()
            .await
            .unwrap()
            .status(),
        409
    );
    assert_eq!(
        read(&media).await["queue"]["past"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn classic_empty_mix_uses_server_shuffle_and_removed_tracks_stay_excluded() {
    let (root, media) = fixture().await;
    configure(&media, "classic").await;
    let mut mix = queue(1);
    mix["source"] = json!({"kind":"Mix","id":"instant:empty"});
    mix["now"]["song"]["id"] = json!("empty");
    let run = start(&media, mix).await;
    let batch = command(
        &media,
        json!({"action":"tick","event":event(&run,"key0",1)}),
    )
    .await;
    assert_eq!(batch["tracks"][0]["songId"], "s27");
    let run=command(&media,json!({"action":"start","queue":queue(1),"removed":["s1","s2"],"reset":true,"heard":0,"skip":false,"seconds":0})).await;
    let batch = command(
        &media,
        json!({"action":"tick","event":event(&run,"key0",1)}),
    )
    .await;
    assert_eq!(batch["tracks"].as_array().unwrap().len(), 8);
    assert_eq!(batch["tracks"][0]["songId"], "s3");
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn slow_discovery_uses_downloads_and_engine_changes_cancel_old_results() {
    let (root, media) = fixture().await;
    configure(&media, "personalized").await;
    let mut slow = queue(1);
    slow["now"]["song"]["id"] = json!("slow");
    let run = start(&media, slow).await;
    let tick = json!({"action":"tick","event":event(&run,"key0",1)});
    let (batch, _) = tokio::join!(command(&media, tick), async {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        configure(&media, "classic").await
    });
    assert_eq!(batch["tracks"], json!([]));
    media.download("s9", 0).await.unwrap();
    command(&media, json!({"action":"remember","songs":[song(9)]})).await;
    let local = command(
        &media,
        json!({"action":"tick","event":event(&run,"key0",2)}),
    )
    .await;
    assert_eq!(local["tracks"][0]["songId"], "s9");
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn owned_navibeat_membership_breaks_close_sonic_matches() {
    let (root, media) = fixture().await;
    configure(&media, "personalized").await;
    for (owner, want) in [("other", "s1"), ("sam", "s2")] {
        command(&media,json!({"action":"library","favorites":[],"catalog":[],
            "playlists":[{"id":"mix","owner":owner,"comment":"nb1:timeofday:morning:2026-07-28:affinity:1"}]})).await;
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                let run = start(&media, queue(1)).await;
                let batch = command(
                    &media,
                    json!({"action":"tick","event":event(&run,"key0",1)}),
                )
                .await;
                if batch["tracks"][0]["songId"] == want {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
    }
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn removal_racing_media3_adopts_the_actual_cursor_once() {
    let (root, media) = fixture().await;
    configure(&media, "classic").await;
    let run = start(&media, queue(5)).await;
    let mut edit = queue(5);
    edit["next"].as_array_mut().unwrap().remove(0);
    command(&media,json!({"action":"edit","queue":edit,"before":["key1","key2","key3","key4"],"revision":run,"removed":["s1"]})).await;
    let client = reqwest::Client::new();
    let response = client
        .post(format!("{}/queue", media.url("s1")))
        .header("X-Lowfi-Player", "1")
        .json(&event(&run, "key1", 1))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let restored = read(&media).await;
    assert_eq!(restored["queue"]["now"]["key"], "key1");
    assert_eq!(restored["queue"]["next"][0]["key"], "key2");
    assert_eq!(restored["queue"]["past"].as_array().unwrap().len(), 1);
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn now_playing_only_reports_live_tracks_and_survives_server_rejection() {
    use tokio::time::{timeout, Duration};
    let (root, media, mut received) = reporting_fixture().await;
    let share = |enabled| {
        json!({"action":"configure","options":{
            "engine":"classic","mobile":0,"wifiRate":0,"cellularRate":128,"nowPlaying":enabled
        }})
    };
    command(&media, share(true)).await;
    let run = start(&media, queue(40)).await;
    let tick = |key: &str, n, online, playing, audible| {
        let mut status = event(&run, key, n);
        status["online"] = Value::Bool(online);
        status["playing"] = Value::Bool(playing);
        status["audible"] = Value::Bool(audible);
        json!({"action":"tick","event":status})
    };
    let report = |key, n| tick(key, n, true, true, true);
    command(&media, tick("key0", 1, true, true, false)).await;
    command(&media, tick("key0", 2, false, true, true)).await;
    command(&media, tick("key0", 3, true, false, false)).await;
    assert!(timeout(Duration::from_millis(100), received.recv())
        .await
        .is_err());
    for (n, key, id) in [(4, "key0", "s0"), (6, "key1", "s1"), (8, "key2", "s2")] {
        command(&media, report(key, n)).await;
        let params = timeout(Duration::from_secs(2), received.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(params["id"], id);
        assert_eq!(params["submission"], "false");
        assert!(!params.contains_key("time"));
        command(&media, report(key, n + 1)).await;
    }
    command(&media, share(false)).await;
    command(&media, report("key3", 10)).await;
    assert!(timeout(Duration::from_millis(100), received.recv())
        .await
        .is_err());
    command(&media, share(true)).await;
    command(&media, report("key3", 11)).await;
    assert_eq!(
        timeout(Duration::from_secs(2), received.recv())
            .await
            .unwrap()
            .unwrap()["id"],
        "s3"
    );
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn stable_native_checkpoints_preserve_progress_and_refresh_after_changes() {
    let (root, media) = fixture().await;
    configure(&media, "classic").await;
    let run = start(&media, queue(45)).await;
    let submit = async |value: Value, id: &str| {
        media
            .playback()
            .tick(&media, serde_json::from_value(value).unwrap(), Some(id))
            .await
            .unwrap()
    };
    let first = submit(event(&run, "key0", 1), "s0").await;
    let mut progress = event(&run, "key0", 2);
    progress["checkpoint"] = first["revision"].clone();
    progress["seconds"] = json!(11.5);
    let response = submit(progress.clone(), "s0").await;
    assert_eq!(response, json!({"revision": first["revision"]}));
    assert_eq!(read(&media).await["seconds"], 11.5);
    progress["sequence"] = json!(3);
    progress["checkpoint"] = json!(0);
    assert_eq!(
        submit(progress.clone(), "s0").await["tracks"][0]["id"],
        "key1"
    );
    progress["sequence"] = json!(4);
    progress["checkpoint"] = first["revision"].clone();
    progress["key"] = json!("key1");
    assert_eq!(
        submit(progress.clone(), "s1").await["tracks"][0]["id"],
        "key2"
    );
    progress["sequence"] = json!(5);
    progress["checkpoint"] = read(&media).await["revision"].clone();
    progress["failed"] = json!(true);
    assert!(submit(progress, "s1").await["tracks"].is_array());
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
#[ignore = "release benchmark of native playback control messages"]
async fn continuation_load() {
    let (root, media) = fixture().await;
    configure(&media, "classic").await;
    let run = start(&media, queue(45)).await;
    let mut revision = Value::Null;
    let mut sequence = 0;
    for interval in [1, 3] {
        let start = Instant::now();
        let mut bytes = 0;
        for i in 0..600 {
            sequence += 1;
            let mut tick = event(&run, "key0", sequence);
            if i % interval != 0 {
                tick["checkpoint"] = revision.clone();
            }
            let response = media
                .playback()
                .tick(&media, serde_json::from_value(tick).unwrap(), Some("s0"))
                .await
                .unwrap();
            revision = response["revision"].clone();
            if i % interval == 0 {
                assert_eq!(response["tracks"].as_array().unwrap().len(), 40);
            }
            bytes += serde_json::to_vec(&response).unwrap().len();
        }
        println!(
            "Full refresh every {interval} ticks, {bytes} bytes in {:?}",
            start.elapsed()
        );
    }
    fs::remove_dir_all(root).await.unwrap();
}

mod octo;
