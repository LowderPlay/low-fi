use super::*;
use axum::extract::Path;
use tokio::time::{sleep, timeout, Duration};

const BYTES: &str = "ID3mockbytes";

fn root() -> PathBuf {
    std::env::temp_dir().join(format!("lowfi-media-{:032x}", rand::random::<u128>()))
}

async fn fixture(app: Router) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Server::new(&base, "fixture", "secret").unwrap()
}

fn media_app() -> Router {
    Router::new().route(
        "/rest/stream.view",
        get(|| async { ([(header::CONTENT_TYPE, "audio/mpeg")], BYTES) }),
    )
}

async fn wait_cached(media: &Media, id: &str) {
    timeout(Duration::from_secs(3), async {
        while media.status(vec![id.into()]).is_empty() {
            sleep(Duration::from_millis(10)).await
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn notification_favorites_only_target_registered_songs() {
    use axum::{extract::Query, Json};
    let app = Router::new().route(
        "/rest/{method}",
        get(
            |Path(method): Path<String>, Query(q): Query<HashMap<String, String>>| async move {
                assert_eq!(q["id"], "track");
                assert!(matches!(method.as_str(), "star.view" | "unstar.view"));
                Json(serde_json::json!({"subsonic-response":{"status":"ok","version":"1.16.1"}}))
            },
        ),
    );
    let root = root();
    let media = Media::new(root.clone(), Some(fixture(app).await))
        .await
        .unwrap();
    let client = reqwest::Client::new();
    let url = format!("{}/favorite", media.url("track"));
    assert_eq!(
        client.put(&url).send().await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        client
            .put(&url)
            .header("X-Lowfi-Player", "1")
            .header("Origin", "null")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        client
            .put(format!("{}/favorite", media.cover_url("art")))
            .header("X-Lowfi-Player", "1")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    for request in [client.put(&url), client.delete(&url)] {
        assert_eq!(
            request
                .header("X-Lowfi-Player", "1")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NO_CONTENT
        );
    }
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn bitrate_applies_to_new_streams_and_prefetch_only() {
    use axum::extract::Query;
    let app = Router::new().route(
        "/rest/stream.view",
        get(|Query(q): Query<HashMap<String, String>>| async move {
            let expected = match q["id"].as_str() {
                "playing" => Some("128"),
                "next" => Some("256"),
                "saved" => Some("320"),
                _ => None,
            };
            assert_eq!(q.get("maxBitRate").map(String::as_str), expected);
            ([(header::CONTENT_TYPE, "audio/mpeg")], BYTES)
        }),
    );
    let root = root();
    let media = Media::new(root.clone(), Some(fixture(app).await))
        .await
        .unwrap();
    media.set_bitrate(128);
    assert_eq!(
        reqwest::get(media.url("playing"))
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
        BYTES
    );
    media.set_bitrate(256);
    media.prefetch(vec!["next".into()]);
    wait_cached(&media, "next").await;
    media.download("pinned", 0).await.unwrap();
    media.download("saved", 320).await.unwrap();
    media.set_bitrate(0);
    media.prefetch(vec!["default".into()]);
    wait_cached(&media, "default").await;
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn playback_then_offline_ranges_and_promotion() {
    let root = root();
    let media = Media::new(root.clone(), Some(fixture(media_app()).await))
        .await
        .unwrap();
    let url = media.url("song/1");
    assert!(!url.contains("secret") && !url.contains("song"));
    let client = reqwest::Client::new();
    let res = client.get(&url).send().await.unwrap();
    assert_eq!(res.headers()[header::CONTENT_TYPE], "audio/mpeg");
    assert_eq!(res.text().await.unwrap(), BYTES);
    wait_cached(&media, "song/1").await;
    drop(media);
    let media = Media::new(root.clone(), None).await.unwrap();
    let url = media.url("song/1");
    let range = client
        .get(&url)
        .header(header::RANGE, "bytes=1-3")
        .send()
        .await
        .unwrap();
    assert_eq!(range.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(range.headers()[header::CONTENT_RANGE], "bytes 1-3/12");
    assert_eq!(range.text().await.unwrap(), "D3m");
    let bad = client
        .get(&url)
        .header(header::RANGE, "bytes=13-")
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    let suffix = client
        .get(&url)
        .header(header::RANGE, "bytes=-5")
        .send()
        .await
        .unwrap();
    assert_eq!(suffix.text().await.unwrap(), "bytes");
    media.keep_local("song/1").await.unwrap();
    media.clear_cache().await.unwrap();
    assert_eq!(media.status(vec!["song/1".into()])["song/1"], "downloaded");
    media.remove("song/1").await.unwrap();
    assert!(media.status(vec!["song/1".into()]).is_empty());
    fs::remove_dir_all(&root).await.unwrap();
}

#[tokio::test]
async fn download_quality_is_independent_of_cached_audio() {
    use axum::extract::Query;
    let app = Router::new().route(
        "/rest/stream.view",
        get(|Query(q): Query<HashMap<String, String>>| async move {
            (
                [(header::CONTENT_TYPE, "audio/mpeg")],
                format!("ID3-{}", q["maxBitRate"]),
            )
        }),
    );
    let root = root();
    let media = Media::new(root.clone(), Some(fixture(app).await))
        .await
        .unwrap();
    media.set_bitrate(96);
    media.prefetch(vec!["same".into()]);
    wait_cached(&media, "same").await;
    media.download("same", 320).await.unwrap();
    assert_eq!(
        reqwest::get(media.url("same"))
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
        "ID3-320"
    );
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn cancel_stops_an_active_download_and_allows_retry() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = Server::new(
        &format!("http://{}", listener.local_addr().unwrap()),
        "fixture",
        "secret",
    )
    .unwrap();
    let root = root();
    let media = Media::new(root.clone(), Some(server)).await.unwrap();
    let worker = media.clone();
    let transfer = tokio::spawn(async move { worker.download("cancel", 128).await });
    let (mut socket, _) = timeout(Duration::from_secs(3), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let mut buf = [0; 1024];
    assert!(socket.read(&mut buf).await.unwrap() > 0);
    socket
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 100\r\n\r\nID3")
        .await
        .unwrap();
    media.cancel_download("cancel").await;
    assert_eq!(
        timeout(Duration::from_secs(2), transfer)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err(),
        "Download canceled."
    );
    assert!(media.status(vec!["cancel".into()]).is_empty());
    tokio::spawn(async move { axum::serve(listener, media_app()).await.unwrap() });
    media.download("cancel", 128).await.unwrap();
    assert_eq!(media.status(vec!["cancel".into()])["cancel"], "downloaded");
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn interrupted_download_is_never_available() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = Server::new(&base, "fixture", "secret").unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = [0; 1024];
        let _ = socket.read(&mut request).await.unwrap();
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 100\r\n\r\nID3",
            )
            .await
            .unwrap();
        socket.shutdown().await.unwrap();
    });
    let root = root();
    let media = Media::new(root.clone(), Some(server)).await.unwrap();
    assert!(media.download("cut", 0).await.is_err());
    assert!(media.status(vec!["cut".into()]).is_empty());
    fs::remove_dir_all(&root).await.unwrap();
}

#[tokio::test]
async fn rejects_error_documents_and_preserves_pins_under_pressure() {
    let app = media_app().route(
        "/rest/getCoverArt.view",
        get(|| async { ([(header::CONTENT_TYPE, "application/xml")], "<error/>") }),
    );
    let root = root();
    let media = Media::new(root.clone(), Some(fixture(app).await))
        .await
        .unwrap();
    let failed = reqwest::get(media.cover_url("unavailable")).await.unwrap();
    assert_eq!(failed.status(), StatusCode::BAD_GATEWAY);
    media.download("pinned", 0).await.unwrap();
    media.prefetch(vec!["warm".into()]);
    wait_cached(&media, "warm").await;
    let other = Media::new(root.join("other"), None).await.unwrap();
    assert!(other
        .status(vec!["pinned".into(), "warm".into()])
        .is_empty());
    let changes = media.changes();
    media.set_limit(0).await;
    assert!(changes.has_changed().unwrap());
    let statuses = media.status(vec!["pinned".into(), "warm".into()]);
    assert_eq!(statuses.len(), 1);
    assert_eq!(statuses["pinned"], "downloaded");
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn concurrent_range_and_playback_share_an_unfinished_transfer() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = Server::new(&base, "fixture", "secret").unwrap();
    let (complete, finish) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = [0; 1024];
        let _ = socket.read(&mut request).await.unwrap();
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 12\r\n\r\nID3",
            )
            .await
            .unwrap();
        finish.await.unwrap();
        socket.write_all(b"mockbytes").await.unwrap();
    });
    let root = root();
    let media = Media::new(root.clone(), Some(server)).await.unwrap();
    let url = media.url("partial");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap();
    let changes = media.changes();
    let mut playback = client.get(&url).send().await.unwrap();
    assert_eq!(playback.chunk().await.unwrap().unwrap(), "ID3");
    assert!(media.status(vec!["partial".into()]).is_empty());
    assert!(!changes.has_changed().unwrap());
    let probe = client
        .get(&url)
        .header(header::RANGE, "bytes=1-2")
        .send()
        .await
        .unwrap();
    assert_eq!(probe.text().await.unwrap(), "D3");
    complete.send(()).unwrap();
    assert_eq!(playback.text().await.unwrap(), "mockbytes");
    wait_cached(&media, "partial").await;
    fs::remove_dir_all(root).await.unwrap();
}

#[tokio::test]
async fn playback_with_disabled_cache() {
    let root = root();
    let media = Media::new(root.clone(), Some(fixture(media_app()).await))
        .await
        .unwrap();
    media.set_limit(0).await;
    for i in 0..10 {
        let response = reqwest::get(media.url(&i.to_string())).await.unwrap();
        assert_eq!(response.text().await.unwrap(), BYTES);
    }
    media.clear_cache().await.unwrap();
    assert!(media.status(vec!["0".into()]).is_empty());
    fs::remove_dir_all(root).await.unwrap();
}

#[cfg(target_os = "linux")]
mod load;

#[tokio::test]
async fn availability_changes_follow_complete_copies_and_resume() {
    let root = root();
    let media = Media::new(root.clone(), Some(fixture(media_app()).await))
        .await
        .unwrap();
    let mut changes = media.changes();
    let mut expect = async |state: Option<&str>| {
        timeout(Duration::from_secs(2), changes.changed())
            .await
            .unwrap()
            .unwrap();
        let status = media.status(vec!["track".into()]);
        assert_eq!(status.get("track").copied(), state);
    };
    media.prefetch(vec!["track".into()]);
    expect(Some("cached")).await;
    media.download("track", 0).await.unwrap();
    expect(Some("downloaded")).await;
    media.remove("track").await.unwrap();
    expect(Some("cached")).await;
    media.keep_local("track").await.unwrap();
    expect(Some("downloaded")).await;
    fs::remove_dir_all(root.join("downloads")).await.unwrap();
    assert!(media.reconcile().await.is_err());
    assert_eq!(media.status(vec!["track".into()])["track"], "downloaded");
    fs::create_dir(root.join("downloads")).await.unwrap();
    media.reconcile().await.unwrap();
    expect(None).await;
    media.reconcile().await.unwrap();
    assert!(!changes.has_changed().unwrap());
    fs::remove_dir_all(root).await.unwrap();
}
