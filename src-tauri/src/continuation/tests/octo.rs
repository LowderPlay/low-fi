use super::*;
use std::sync::Mutex;

const EXTERNAL: &str = "ext-ytmusic-song-night-drive";
type Requests = Arc<Mutex<Vec<(String, String)>>>;
async fn octo(enabled: bool) -> (PathBuf, Media, Server, Requests) {
    let requests = Requests::default();
    let log = requests.clone();
    let request = move |Path(path): Path<String>, Query(q): Query<HashMap<String, String>>| {
        let log = log.clone();
        async move {
            let id = q.get("id").map(String::as_str).unwrap_or_default();
            log.lock().unwrap().push((path.clone(), id.into()));
            let library = json!({"id":"library","title":"Lanterns","duration":180,"isrc":["ZZABC2600001"],"playCount":0});
            let mut external =
                json!({"id":EXTERNAL,"title":"Night Drive","duration":180,"playCount":0});
            if id.starts_with("unknown-") {
                external.as_object_mut().unwrap().remove("playCount");
            }
            let copy = json!({"id":"ext-other-song-copy","title":"Lanterns","duration":181,"isrc":["ZZABC2600001"],"isExternal":true});
            let mut response = match path.as_str() {
                "getOpenSubsonicExtensions.view" => {
                    json!({"openSubsonicExtensions":[{"name":"sonicSimilarity","versions":[1]},{"name":"octoFiesta","versions":[if enabled{1}else{2}]}]})
                }
                "search3.view" => {
                    json!({"searchResult3":{"song":[external,library,copy,{"id":"ext-ytmusic-song-no","title":"Library","isExternal":false},{"id":"ext-ytmusic-song-","title":"Malformed"},{"id":"opaque","title":"Unknown","isExternal":true}]}})
                }
                "getSonicSimilarTracks.view" => {
                    if id == "slow-sonic" || id == "edit" {
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await
                    }
                    let score = match id {
                        "library-seed" => 0.99,
                        "close" => 0.921,
                        "far" => 0.919,
                        "unknown-close" => 0.871,
                        "unknown-far" => 0.869,
                        "previous-close" => 0.826,
                        "both" => 0.2,
                        _ => 0.4,
                    };
                    json!({"sonicMatch":[{"entry":library,"similarity":score}]})
                }
                "getSimilarSongs2.view" => {
                    if id == "slow-radio" || id == "edit" {
                        tokio::time::sleep(std::time::Duration::from_secs(5)).await
                    }
                    let songs = match id {
                        "library-seed" => json!([]),
                        "ext-ytmusic-song-seed" => json!([external]),
                        id if id.starts_with("local-run-") => json!([]),
                        id if id.starts_with("ext-other-song-run-") => json!([{
                            "id":"ext-other-song-weak","title":"Echo","artistId":"a5"
                        }]),
                        "both" => json!([copy, external]),
                        "versions" => json!([copy,
                            {"id":"ext-other-song-live","title":"Lanterns (Live)","duration":180,"isrc":["ZZABC2600001"]},
                            {"id":"ext-other-song-long","title":"Lanterns","duration":240,"isrc":["ZZABC2600001"]},
                            {"id":"ext-other-song-unknown","title":"Lanterns","duration":180},
                            {"id":"ext-other-song-remix","title":"Lanterns (Remix)","duration":180,"isrc":["ZZABC2600001"]}
                        ]),
                        "empty" => json!([]),
                        EXTERNAL => json!([copy]),
                        _ => json!([external]),
                    };
                    json!({"similarSongs2":{"song":songs}})
                }
                "stream.view" => {
                    return axum::response::IntoResponse::into_response((
                        [("content-type", "audio/mpeg")],
                        "ID3mockbytes",
                    ))
                }
                _ => json!({}),
            };
            response["status"] = json!("ok");
            axum::response::IntoResponse::into_response(Json(json!({"subsonic-response":response})))
        }
    };
    let router = Router::new().route("/rest/{path}", get(request));
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = Server::new(
        &format!("http://{}", socket.local_addr().unwrap()),
        "sam",
        "password",
    )
    .unwrap();
    tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
    let root = std::env::temp_dir().join(format!("lowfi-{:032x}", rand::random::<u128>()));
    let media = Media::new(root.clone(), Some(server.clone()))
        .await
        .unwrap();
    (root, media, server, requests)
}
fn seed(id: &str) -> Value {
    let mut q = queue(1);
    q["now"]["song"]["id"] = json!(id);
    q["source"] = json!({"id":format!("instant:{id}"),"kind":"Mix"});
    q
}
async fn first(media: &Media, id: &str) -> Value {
    let run = start(media, seed(id)).await;
    command(media, json!({"action":"tick","event":event(&run,"key0",1)})).await["tracks"][0]
        ["songId"]
        .clone()
}

#[tokio::test]
async fn extensions_gate_origin_and_mixed_discovery() {
    for enabled in [false, true] {
        let (root, media, server, requests) = octo(enabled).await;
        let result = server
            .api("search3", json!({"query":"night"}))
            .await
            .unwrap();
        let songs = &result["searchResult3"]["song"];
        assert_eq!(songs[0]["id"], EXTERNAL);
        if enabled {
            assert_eq!(songs[0]["origin"]["provider"], "YouTube Music");
            for i in [1, 3, 4] {
                assert_eq!(songs[i]["origin"]["kind"], "library")
            }
            for i in [2, 5] {
                assert_eq!(songs[i]["origin"]["kind"], "external");
                assert!(songs[i]["origin"]["provider"].is_null())
            }
        } else {
            assert!(songs[0].get("origin").is_none())
        }
        assert_eq!(
            first(&media, "far").await,
            if enabled { EXTERNAL } else { "library" }
        );
        configure(&media, "classic").await;
        assert_eq!(first(&media, "classic").await, "library");
        assert_eq!(
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(path, _)| path == "getSimilarSongs2.view")
                .count(),
            usize::from(enabled)
        );
        fs::remove_dir_all(root).await.unwrap();
    }
}

#[tokio::test]
async fn preview_and_instant_mix_share_evidence_and_margin_without_moving_the_cursor() {
    let (root, media, server, requests) = octo(true).await;
    for (id, expected) in [
        ("both", "library"),
        ("close", "library"),
        ("far", EXTERNAL),
        ("unknown-close", "library"),
        ("unknown-far", EXTERNAL),
        ("previous-close", EXTERNAL),
        ("empty", "library"),
    ] {
        let before = read(&media).await;
        let preview = media
            .playback()
            .preview(&server, json!({"id":id}))
            .await
            .unwrap();
        assert_eq!(read(&media).await, before);
        assert_eq!(preview["songs"][0]["id"], expected);
        if id == "both" {
            assert_eq!(preview["songs"].as_array().unwrap().len(), 2)
        }
        assert_eq!(first(&media, id).await, expected);
        assert_eq!(
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, seed)| seed == id)
                .count(),
            2
        );
    }
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn urgent_refills_keep_the_fast_source_and_retry_only_the_stalled_one() {
    let (root, media, _, requests) = octo(true).await;
    for (id, expected, slow) in [
        ("slow-radio", "library", "getSimilarSongs2.view"),
        ("slow-sonic", EXTERNAL, "getSonicSimilarTracks.view"),
    ] {
        for _ in 0..2 {
            assert_eq!(
                tokio::time::timeout(std::time::Duration::from_secs(1), first(&media, id))
                    .await
                    .unwrap(),
                expected
            );
        }
        let log = requests.lock().unwrap();
        assert_eq!(
            log.iter()
                .filter(|(path, seed)| seed == id && path == slow)
                .count(),
            2
        );
        assert_eq!(
            log.iter()
                .filter(|(path, seed)| seed == id && path != slow)
                .count(),
            1
        );
    }
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn restored_occurrences_refresh_from_search_and_advance_offline() {
    let (root, media, server, _) = octo(true).await;
    let mut old = queue(2);
    old["next"][0]["song"]["id"] = json!(EXTERNAL);
    start(&media, old).await;
    drop(media);
    let reopened = Media::new(root.clone(), Some(server.clone()))
        .await
        .unwrap();
    let before = read(&reopened).await;
    assert!(before["queue"]["next"][0]["song"].get("origin").is_none());
    let result = server
        .api("search3", json!({"query":"night"}))
        .await
        .unwrap();
    let track = &result["searchResult3"]["song"][0];
    command(&reopened, json!({"action":"remember","songs":[track]})).await;
    let after = read(&reopened).await;
    assert_eq!(after["queue"]["next"][0]["key"], "key1");
    assert_eq!(after["queue"]["next"][0]["song"]["origin"], track["origin"]);
    reopened.download(EXTERNAL, 0).await.unwrap();
    let mut q = after["queue"].clone();
    q["next"] = json!([entry(3),{"key":"play-next","song":track},q["next"][0]]);
    let run = start(&reopened, q).await;
    let mut tick = event(&run, "key0", 1);
    tick["online"] = json!(false);
    let batch = command(&reopened, json!({"action":"tick","event":tick})).await;
    assert_eq!(batch["tracks"][0]["id"], "play-next");
    assert_eq!(batch["tracks"][1]["id"], "key1");
    tick["key"] = json!("play-next");
    tick["sequence"] = json!(2);
    command(&reopened, json!({"action":"tick","event":tick})).await;
    drop(reopened);
    let offline = Media::new(root.clone(), None).await.unwrap();
    let q = &read(&offline).await["queue"];
    assert_eq!(q["now"]["song"]["origin"]["provider"], "YouTube Music");
    assert_eq!(q["next"][0]["key"], "key3");
    assert_eq!(q["next"][1]["key"], "key1");
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn external_radio_returns_to_a_known_library_copy_on_both_playback_paths() {
    for native in [true, false] {
        let (root, media, server, requests) = octo(true).await;
        let result = server
            .api("search3", json!({"query":"night"}))
            .await
            .unwrap();
        let songs = &result["searchResult3"]["song"];
        command(&media,json!({"action":"library","catalog":[songs[1],song(9)],"favorites":[],"playlists":[{"id":"daily","owner":"sam","comment":"nb1:timeofday:morning:2026-07-28:affinity:1"}]})).await;
        let mut q = queue(1);
        q["source"] = json!({"id":"daily","kind":"Playlist"});
        q["now"]["song"]["id"] = json!("far");
        let run = start(&media, q).await;
        let mut key = "key0".to_owned();
        let mut id = "far";
        for (i, expected) in [EXTERNAL, "library"].into_iter().enumerate() {
            let tick = event(&run, &key, i + 1);
            let batch = if native {
                reqwest::Client::new()
                    .post(format!("{}/queue", media.url(id)))
                    .header("X-Lowfi-Player", "1")
                    .json(&tick)
                    .send()
                    .await
                    .unwrap()
                    .json::<Value>()
                    .await
                    .unwrap()
            } else {
                command(&media, json!({"action":"tick","event":tick})).await
            };
            assert_eq!(batch["tracks"][0]["songId"], expected);
            key = batch["tracks"][0]["id"].as_str().unwrap().into();
            id = expected;
        }
        let snapshot = read(&media).await;
        assert_eq!(
            snapshot["queue"]["now"]["song"]["origin"]["provider"],
            "YouTube Music"
        );
        assert_eq!(
            snapshot["queue"]["next"][0]["song"]["origin"]["kind"],
            "library"
        );
        let calls: Vec<_> = requests
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, seed)| seed == EXTERNAL)
            .map(|(path, _)| path.clone())
            .collect();
        assert_eq!(calls, ["getSimilarSongs2.view"]);
        fs::remove_dir_all(root).await.unwrap();
    }
}

#[tokio::test]
async fn an_edit_cancels_both_pending_sources() {
    let (root, media, _, requests) = octo(true).await;
    let mut q = seed("edit");
    let run = start(&media, q.clone()).await;
    let pending = media.clone();
    let tick = tokio::spawn(async move {
        command(
            &pending,
            json!({"action":"tick","event":event(&run,"key0",1)}),
        )
        .await
    });
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        while requests.lock().unwrap().len() < 3 {
            tokio::task::yield_now().await
        }
    })
    .await
    .unwrap();
    q["next"] = json!([entry(4)]);
    command(&media,json!({"action":"edit","queue":q,"revision":read(&media).await["revision"],"removed":[],"before":[]})).await;
    let batch = tokio::time::timeout(std::time::Duration::from_secs(1), tick)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(batch["tracks"][0]["id"], "key4");
    assert_eq!(read(&media).await["queue"]["next"], q["next"]);
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn skipping_a_copy_suppresses_the_recording_but_keeps_distinct_versions() {
    let (root, media, server, _) = octo(true).await;
    let result = server
        .api("search3", json!({"query":"lanterns"}))
        .await
        .unwrap();
    let mut q = queue(2);
    q["now"]["song"] = result["searchResult3"]["song"][2].clone();
    q["next"][0]["song"]["id"] = json!("both");
    let run = start(&media, q).await;
    let mut tick = event(&run, "key1", 1);
    tick["skip"] = json!(true);
    tick["heard"] = json!(1);
    let batch = command(&media, json!({"action":"tick","event":tick})).await;
    assert_eq!(batch["tracks"][0]["songId"], EXTERNAL);
    let preview = media
        .playback()
        .preview(&server, json!({"id":"versions"}))
        .await
        .unwrap();
    let ids: Vec<_> = preview["songs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "library",
            "ext-other-song-live",
            "ext-other-song-long",
            "ext-other-song-unknown",
            "ext-other-song-remix"
        ]
    );
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn enjoyed_tracks_keep_cached_matches_across_a_run_from_the_other_source() {
    for (run_origin, prefix, seed_id, seed_origin, expected, without_seed) in [
        (
            "library",
            "local-run-",
            "ext-ytmusic-song-seed",
            "external",
            EXTERNAL,
            "library",
        ),
        (
            "external",
            "ext-other-song-run-",
            "library-seed",
            "library",
            "library",
            "ext-other-song-weak",
        ),
    ] {
        let (root, media, server, requests) = octo(true).await;
        let mut q = queue(6);
        for i in 0..6 {
            let track = if i == 0 {
                &mut q["now"]["song"]
            } else {
                &mut q["next"][i - 1]["song"]
            };
            track["id"] = json!(format!("{prefix}{i}"));
            track["origin"] = json!({"kind":run_origin});
        }
        let other = &mut q["next"][0]["song"];
        other["id"] = json!(seed_id);
        other["origin"] = json!({"kind":seed_origin});
        media
            .playback()
            .preview(&server, other.clone())
            .await
            .unwrap();
        let calls = || {
            requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, id)| id == seed_id)
                .count()
        };
        let warmed = calls();
        assert_eq!(warmed, if seed_origin == "library" { 2 } else { 1 });
        for (scenario, want) in [
            ("skip", without_seed),
            ("replace", without_seed),
            ("enjoy", expected),
        ] {
            let mut playlist = q.clone();
            if scenario == "replace" {
                let newer = &mut playlist["next"][1]["song"];
                newer["id"] = json!(if seed_origin == "library" {
                    "local-run-newer"
                } else {
                    "ext-other-song-run-newer"
                });
                newer["origin"] = json!({"kind":seed_origin});
            }
            let run = start(&media, playlist).await;
            for i in 1..=5 {
                let mut tick = event(&run, &format!("key{i}"), i);
                tick["playing"] = json!(false);
                if scenario == "skip" && i == 2 {
                    tick["skip"] = json!(true);
                    tick["heard"] = json!(1);
                }
                command(&media, json!({"action":"tick","event":tick})).await;
            }
            let batch = command(
                &media,
                json!({"action":"tick","event":event(&run,"key5",6)}),
            )
            .await;
            assert_eq!(
                batch["tracks"][0]["songId"], want,
                "{scenario} {seed_origin}"
            );
            assert_eq!(calls(), warmed);
        }
        let mut resume = read(&media).await["queue"].clone();
        resume["next"] = json!([]);
        drop(media);
        let reopened = Media::new(root.clone(), Some(server)).await.unwrap();
        let run=command(&reopened,json!({"action":"start","queue":resume,"removed":[],"reset":false,"heard":0,"skip":false,"seconds":0})).await;
        let batch = command(
            &reopened,
            json!({"action":"tick","event":event(&run,"key5",1)}),
        )
        .await;
        assert_eq!(batch["tracks"][0]["songId"], expected);
        fs::remove_dir_all(root).await.unwrap();
    }
}

#[tokio::test]
async fn skip_threshold_applies_to_native_advance_and_player_loads() {
    let (root, media, _, _) = octo(true).await;
    let settings = |seconds: Option<u8>| {
        json!({"action":"configure","options":{
            "engine":"personalized","skipSeconds":seconds,"nowPlaying":false,
            "mobile":0,"wifiRate":0,"cellularRate":128
        }})
    };
    for native in [true, false] {
        for (limit, heard, skip, expected) in [
            (None, 14.9, true, "ext-other-song-weak"),
            (None, 15., true, "library"),
            (Some(5), 5., true, "library"),
            (Some(30), 15., true, "ext-other-song-weak"),
            (Some(30), 30., true, "library"),
            (Some(30), 1., false, "library"),
        ] {
            let mut q = queue(2);
            q["now"]["song"]["id"] = json!("library-seed");
            q["next"][0]["song"] = json!({"id":"ext-other-song-run-1","title":"Drift","artistId":"a5","origin":{"kind":"external"}});
            let run = start(&media, q.clone()).await;
            let before = read(&media).await;
            command(&media, settings(limit)).await;
            assert_eq!(read(&media).await, before);
            let mut tick = event(&run, "key1", 1);
            if native {
                tick["skip"] = json!(skip);
                tick["heard"] = json!(heard);
            } else {
                q["past"] = json!([q["now"]]);
                q["now"] = q["next"][0].take();
                q["next"] = json!([]);
                tick["run"] = command(
                    &media,
                    json!({"action":"start","queue":q,"reset":false,
                    "seconds":0,"removed":[],"heard":heard,"skip":skip}),
                )
                .await;
            }
            let batch = command(&media, json!({"action":"tick","event":tick})).await;
            assert_eq!(
                batch["tracks"][0]["songId"], expected,
                "native={native}, limit={limit:?}, heard={heard}, skip={skip}"
            );
        }
    }
    for invalid in [0, 121] {
        let request = serde_json::from_value(settings(Some(invalid))).unwrap();
        assert!(media.playback().command(&media, request).await.is_err());
    }
    fs::remove_dir_all(root).await.unwrap();
}
