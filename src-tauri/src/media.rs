//! An account-local playback endpoint. WebViews and Media3 get opaque loopback
//! URLs. Only this process holds the credentials for the upstream request.
use crate::server::Server;
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use futures_util::stream;
use std::{
    collections::HashMap,
    io::{self, SeekFrom},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex as StdMutex,
    },
    time::SystemTime,
};
use tokio::{
    fs::{self, File},
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    net::TcpListener,
    sync::{watch, Mutex},
    task::JoinHandle,
};

const DISK: &str = "Check your available storage and try again.";
const NETWORK: &str = "Reconnect to the music server and try again.";
const INVALID: &str = "The server did not return playable media.";
const MIME_BYTES: usize = 96;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone)]
pub struct Media(Arc<Endpoint>);

struct Endpoint {
    base: String,
    store: Arc<Store>,
    listener: JoinHandle<()>,
    prefetch: StdMutex<Option<JoinHandle<()>>>,
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.listener.abort();
        self.store.closed.send_replace(true);
        if let Some(task) = self.prefetch.lock().unwrap().take() {
            task.abort();
        }
    }
}

struct Store {
    server: Option<Server>,
    cache: PathBuf,
    downloads: PathBuf,
    limit: AtomicU64,
    bitrate: AtomicU64,
    used: AtomicU64,
    upcoming: StdMutex<Vec<String>>,
    opening: StdMutex<HashMap<String, std::sync::Weak<()>>>,
    closed: watch::Sender<bool>,
    // This lock serializes short filesystem transitions, never network I/O.
    jobs: Mutex<HashMap<String, Job>>,
    tokens: StdMutex<HashMap<String, Resource>>,
}

#[derive(Clone)]
struct Resource {
    id: String,
    cover: bool,
}

impl Resource {
    fn key(&self) -> String {
        if self.cover {
            format!("cover-{:x}", md5::compute(&self.id))
        } else {
            audio_key(&self.id)
        }
    }
}

fn audio_key(id: &str) -> String {
    format!("mp3-{:x}", md5::compute(id))
}

struct Job {
    tmp: PathBuf,
    progress: watch::Sender<Progress>,
    cancel: watch::Sender<bool>,
    playing: bool,
}

#[derive(Clone, Default)]
struct Progress {
    written: u64,
    total: Option<u64>,
    finished: bool,
    error: Option<String>,
}

struct Source {
    file: File,
    mime: String,
    progress: watch::Receiver<Progress>,
}

impl Media {
    pub async fn new(root: PathBuf, server: Option<Server>) -> Result<Self> {
        let store = Arc::new(Store {
            cache: root.join("cache"),
            downloads: root.join("downloads"),
            server,
            bitrate: AtomicU64::new(0),
            limit: AtomicU64::new(512 << 20),
            used: AtomicU64::new(0),
            upcoming: StdMutex::default(),
            opening: StdMutex::default(),
            closed: watch::channel(false).0,
            jobs: Mutex::default(),
            tokens: StdMutex::default(),
        });
        for dir in [&store.cache, &store.downloads] {
            fs::create_dir_all(dir).await.map_err(|_| DISK)?;
        }
        // Account settings may raise the default limit. Index first, evict on set_limit.
        store.trim(u64::MAX).await?;
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| "Could not start playback.")?;
        let addr = listener
            .local_addr()
            .map_err(|_| "Could not start playback.")?;
        let token = format!("{:032x}", rand::random::<u128>());
        let app = Router::new().route(&format!("/{token}/{{key}}"), get(serve));
        #[cfg(any(target_os = "android", test))]
        let app = app.route(
            &format!("/{token}/{{key}}/favorite"),
            axum::routing::put(favorite).delete(favorite),
        );
        let app = app.with_state(store.clone());
        let listener = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Ok(Self(Arc::new(Endpoint {
            base: format!("http://{addr}/{token}"),
            store,
            listener,
            prefetch: StdMutex::default(),
        })))
    }

    fn register(&self, id: &str, cover: bool) -> String {
        let item = Resource {
            id: id.to_owned(),
            cover,
        };
        let key = item.key();
        self.0
            .store
            .tokens
            .lock()
            .unwrap()
            .insert(key.clone(), item);
        format!("{}/{key}", self.0.base)
    }

    pub fn url(&self, id: &str) -> String {
        self.register(id, false)
    }
    pub fn cover_url(&self, id: &str) -> String {
        self.register(id, true)
    }

    pub async fn status(&self, ids: Vec<String>) -> HashMap<String, String> {
        let store = &self.0.store;
        let mut result = HashMap::new();
        let wanted = ids
            .into_iter()
            .map(|id| (audio_key(&id), id))
            .collect::<HashMap<_, _>>();
        for (dir, state) in [(&store.cache, "cached"), (&store.downloads, "downloaded")] {
            let Ok(mut files) = fs::read_dir(dir).await else {
                continue;
            };
            while let Ok(Some(entry)) = files.next_entry().await {
                if let Some(id) = entry.file_name().to_str().and_then(|key| wanted.get(key)) {
                    result.insert(id.clone(), state.into());
                }
            }
        }
        result
    }

    pub async fn download(&self, id: &str, bitrate: u64) -> Result<()> {
        self.0.store.save(id, Some(bitrate)).await
    }

    pub async fn keep_local(&self, id: &str) -> Result<()> {
        let store = &self.0.store;
        let key = audio_key(id);
        let _guard = store.jobs.lock().await;
        let saved = store.downloads.join(&key);
        if !fs::try_exists(&saved).await.map_err(|_| DISK)? {
            fs::rename(store.cache.join(key), saved)
                .await
                .map_err(|_| DISK)?;
        }
        Ok(())
    }

    pub async fn cancel_download(&self, id: &str) {
        if let Some(job) = self
            .0
            .store
            .jobs
            .lock()
            .await
            .get(&format!("download-{}", audio_key(id)))
        {
            job.cancel.send_replace(true);
        }
    }

    pub async fn remove(&self, id: &str) -> Result<()> {
        let store = &self.0.store;
        let key = audio_key(id);
        self.cancel_download(id).await;
        match fs::remove_file(store.downloads.join(key)).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(DISK.into()),
        }
    }

    pub fn prefetch(&self, ids: Vec<String>) {
        let store = self.0.store.clone();
        let mut task = self.0.prefetch.lock().unwrap();
        let upcoming = ids.iter().map(|id| audio_key(id)).collect::<Vec<_>>();
        let mut current = store.upcoming.lock().unwrap();
        if *current == upcoming && task.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        *current = upcoming;
        drop(current);
        if let Some(old) = task.take() {
            old.abort()
        }
        if !ids.is_empty() && store.limit.load(Ordering::Relaxed) > 0 {
            *task = Some(tokio::spawn(async move {
                for id in ids {
                    let _ = store.save(&id, None).await;
                }
            }));
        }
    }

    pub fn set_bitrate(&self, kbps: u64) {
        self.0.store.bitrate.store(kbps, Ordering::Relaxed);
    }

    pub async fn set_limit(&self, bytes: u64) {
        let store = &self.0.store;
        if bytes == 0 {
            self.prefetch(Vec::new());
        }
        store.limit.store(bytes, Ordering::Relaxed);
        let _ = store.trim(bytes).await;
    }

    pub async fn clear_cache(&self) -> Result<()> {
        self.prefetch(vec![]);
        self.0.store.trim(0).await
    }
}

impl Store {
    async fn save(self: &Arc<Self>, id: &str, rate: Option<u64>) -> Result<()> {
        let item = Resource {
            id: id.into(),
            cover: false,
        };
        let mut progress = self.request(item, rate, false).await?;
        wait_for(&mut progress, true).await?;
        Ok(())
    }

    async fn request(
        self: &Arc<Self>,
        item: Resource,
        rate: Option<u64>,
        playing: bool,
    ) -> Result<watch::Receiver<Progress>> {
        let key = item.key();
        // Keep permanent transfers independent of concurrent lower-quality playback.
        let pin = rate.is_some();
        let job_key = if pin {
            format!("download-{key}")
        } else {
            key.clone()
        };
        let mut jobs = self.jobs.lock().await;
        if let Some(job) = jobs.get_mut(&job_key) {
            job.playing |= playing;
            return Ok(job.progress.subscribe());
        }
        let saved = self.downloads.join(&key);
        let cached = self.cache.join(&key);
        for path in [&saved, &cached] {
            if pin && path == &cached {
                continue;
            }
            if let Ok(meta) = fs::metadata(path).await {
                let size = meta.len().saturating_sub(MIME_BYTES as u64);
                if size == 0 {
                    continue;
                }
                if playing && path == &cached {
                    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) {
                        let _ = file.set_modified(SystemTime::now());
                    }
                }
                return Ok(watch::channel(Progress {
                    written: size,
                    total: Some(size),
                    finished: true,
                    error: None,
                })
                .1);
            }
        }

        let server = self.server.as_ref().ok_or(NETWORK)?;
        let request = if item.cover {
            server.cover(&item.id)
        } else {
            server.stream(
                &item.id,
                rate.unwrap_or_else(|| self.bitrate.load(Ordering::Relaxed)),
            )
        };
        let (progress, receiver) = watch::channel(Progress::default());
        let tmp = self
            .cache
            .join(format!(".{key}.{:032x}.partial", rand::random::<u128>()));
        let (cancel, mut canceled) = watch::channel(false);
        jobs.insert(
            job_key.clone(),
            Job {
                tmp: tmp.clone(),
                progress: progress.clone(),
                cancel,
                playing,
            },
        );
        let store = self.clone();
        tokio::spawn(async move {
            let mut closed = store.closed.subscribe();
            let outcome = tokio::select! {
                _=closed.wait_for(|done|*done)=>Err(NETWORK.to_owned()),
                _=canceled.changed()=>Err("Download canceled.".to_owned()),
                result=store.transfer(&job_key, request, item.cover, &tmp, &progress)=>result,
            };
            let mut jobs = store.jobs.lock().await;
            let job = jobs.remove(&job_key).unwrap();
            let outcome = if *job.cancel.borrow() {
                Err("Download canceled.".to_owned())
            } else {
                outcome
            };
            let dest = if pin { &store.downloads } else { &store.cache };
            let result = match outcome {
                Ok(()) => fs::rename(&tmp, dest.join(&key))
                    .await
                    .map_err(|_| DISK.to_owned()),
                Err(err) => Err(err),
            };
            if result.is_err() {
                let _ = fs::remove_file(&tmp).await;
            } else if !pin {
                store.used.fetch_add(
                    progress.borrow().written + MIME_BYTES as u64,
                    Ordering::Relaxed,
                );
            }
            progress.send_modify(|p| {
                p.finished = true;
                p.total = Some(p.written);
                p.error = result.err()
            });
            drop(jobs);
            let limit = store.limit.load(Ordering::Relaxed);
            if store.used.load(Ordering::Relaxed) > limit {
                let _ = store.trim(limit).await;
            }
        });
        Ok(receiver)
    }

    async fn transfer(
        &self,
        key: &str,
        request: reqwest::RequestBuilder,
        cover: bool,
        tmp: &PathBuf,
        progress: &watch::Sender<Progress>,
    ) -> Result<()> {
        let mut response = request.send().await.map_err(|_| NETWORK)?;
        if response.status() != StatusCode::OK {
            return Err(NETWORK.into());
        }
        let mime = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let acceptable = if cover {
            matches!(
                mime.as_str(),
                "image/jpeg" | "image/png" | "image/webp" | "image/gif" | "image/avif"
            )
        } else {
            mime.starts_with("audio/")
                || matches!(
                    mime.as_str(),
                    "application/octet-stream" | "application/ogg"
                )
        };
        if !acceptable || mime.len() > MIME_BYTES {
            return Err(INVALID.into());
        }
        let total = response.content_length();
        let max = if cover { 16 << 20 } else { 2_u64 << 30 };
        if total.is_some_and(|n| n > max) {
            return Err(INVALID.into());
        }
        let mut file = File::create(tmp).await.map_err(|_| DISK)?;
        // A single atomic rename commits both the type and the complete payload.
        let mut prefix = [0u8; MIME_BYTES];
        prefix[..mime.len()].copy_from_slice(mime.as_bytes());
        file.write_all(&prefix).await.map_err(|_| DISK)?;
        let mut written = 0;
        while let Some(chunk) = response.chunk().await.map_err(|_| NETWORK)? {
            if progress.receiver_count() == 0 {
                let jobs = self.jobs.lock().await;
                let job = &jobs[key];
                if !job.playing && progress.receiver_count() == 0 {
                    return Err("Prefetch canceled.".into());
                }
            }
            if written == 0 {
                let start = chunk.iter().copied().find(|b| !b.is_ascii_whitespace());
                if matches!(start, Some(b'<' | b'{')) {
                    return Err(INVALID.into());
                }
            }
            written += chunk.len() as u64;
            if written > max {
                return Err(INVALID.into());
            }
            file.write_all(&chunk).await.map_err(|_| DISK)?;
            file.flush().await.map_err(|_| DISK)?;
            progress.send_modify(|p| {
                p.written = written;
                p.total = total
            });
        }
        if written == 0 || total.is_some_and(|n| n != written) {
            return Err(INVALID.into());
        }
        Ok(())
    }

    async fn source(self: &Arc<Self>, item: Resource, need_size: bool) -> Result<Source> {
        let key = item.key();
        // Do not evict a just-finished transfer between notifying a reader
        // and opening its file, even when the file exceeds the entire budget.
        let lease = {
            let mut opening = self.opening.lock().unwrap();
            let entry = opening.entry(key.clone()).or_default();
            entry.upgrade().unwrap_or_else(|| {
                let lease = Arc::new(());
                *entry = Arc::downgrade(&lease);
                lease
            })
        };
        let mut progress = self.request(item, None, true).await?;
        wait_for(&mut progress, false).await?;
        if need_size && progress.borrow().total.is_none() {
            wait_for(&mut progress, true).await?;
        }
        let jobs = self.jobs.lock().await;
        let mut file = if let Some(job) = jobs.get(&key) {
            File::open(&job.tmp).await
        } else {
            match File::open(self.downloads.join(&key)).await {
                Ok(f) => Ok(f),
                Err(_) => File::open(self.cache.join(&key)).await,
            }
        }
        .map_err(|_| DISK)?;
        drop(jobs);
        drop(lease);
        let limit = self.limit.load(Ordering::Relaxed);
        if self.used.load(Ordering::Relaxed) > limit {
            let _ = self.trim(limit).await;
        }
        let mut prefix = [0u8; MIME_BYTES];
        file.read_exact(&mut prefix).await.map_err(|_| DISK)?;
        let mime = std::str::from_utf8(&prefix)
            .map_err(|_| INVALID)?
            .trim_end_matches('\0')
            .to_owned();
        Ok(Source {
            file,
            mime,
            progress,
        })
    }

    async fn trim(&self, limit: u64) -> Result<()> {
        let _guard = self.jobs.lock().await;
        let cache = self.cache.clone();
        let upcoming = self.upcoming.lock().unwrap().clone();
        let opening = {
            let mut leases = self.opening.lock().unwrap();
            leases.retain(|_, lease| lease.strong_count() > 0);
            leases.clone()
        };
        // Keep the full directory walk on one blocking worker. Media libraries
        // can contain thousands of tiny cover files.
        let used = tokio::task::spawn_blocking(move || -> io::Result<u64> {
            let mut total = 0;
            let mut files = vec![];
            for entry in std::fs::read_dir(cache)? {
                let entry = entry?;
                let Ok(meta) = entry.metadata() else { continue };
                let Ok(modified) = meta.modified() else {
                    continue;
                };
                if entry.path().extension().is_some_and(|s| s == "partial") {
                    if modified.elapsed().is_ok_and(|age| age.as_secs() > 86400) {
                        let _ = std::fs::remove_file(entry.path());
                    }
                    continue;
                }
                let priority = upcoming
                    .iter()
                    .rev()
                    .position(|key| entry.file_name().to_str() == Some(key));
                total += meta.len();
                if entry
                    .file_name()
                    .to_str()
                    .is_some_and(|s| opening.contains_key(s))
                {
                    continue;
                }
                files.push((priority, modified, meta.len(), entry.path()));
            }
            files.sort_unstable();
            for (_, _, size, path) in files {
                if total <= limit {
                    break;
                }
                std::fs::remove_file(path)?;
                total -= size;
            }
            Ok(total)
        })
        .await
        .map_err(|_| DISK)?
        .map_err(|_| DISK)?;
        self.used.store(used, Ordering::Relaxed);
        Ok(())
    }
}

async fn wait_for(progress: &mut watch::Receiver<Progress>, complete: bool) -> Result<()> {
    let state = progress
        .wait_for(|p| p.finished || (!complete && p.written > 0))
        .await
        .map_err(|_| NETWORK)?;
    match &state.error {
        Some(e) => Err(e.clone()),
        None => Ok(()),
    }
}

impl Source {
    fn body(self, start: u64, end: Option<u64>) -> Body {
        let chunks = stream::try_unfold((self, start), move |(mut src, offset)| async move {
            if end.is_some_and(|n| offset >= n) {
                return Ok(None);
            }
            let available = {
                let state = src
                    .progress
                    .wait_for(|p| p.written > offset || p.finished)
                    .await
                    .map_err(|_| io::Error::other(NETWORK))?;
                if state.error.is_some() && state.written <= offset {
                    return Err(io::Error::other(NETWORK));
                }
                end.unwrap_or(u64::MAX)
                    .min(state.written)
                    .saturating_sub(offset)
            };
            if available == 0 {
                return Ok(None);
            }
            let mut buf = vec![0; available.min(65536) as usize];
            src.file.read_exact(&mut buf).await?;
            Ok::<_, io::Error>(Some((buf, (src, offset + available.min(65536)))))
        });
        Body::from_stream(chunks)
    }
}

// HTTP ranges have an inclusive end. File reads use an exclusive end.
fn range(value: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = value.strip_prefix("bytes=")?.split_once('-')?;
    let (start, end) = if a.is_empty() {
        (size.saturating_sub(b.parse().ok()?), size)
    } else {
        (
            a.parse().ok()?,
            if b.is_empty() {
                size
            } else {
                b.parse::<u64>().ok()?.saturating_add(1).min(size)
            },
        )
    };
    (start < end).then_some((start, end))
}

// The Android media service can outlive an active WebView. Only accept native
// requests for registered audio URLs and never expose upstream credentials.
#[cfg(any(target_os = "android", test))]
async fn favorite(
    State(store): State<Arc<Store>>,
    Path(key): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> StatusCode {
    if headers.contains_key(header::ORIGIN) || !headers.contains_key("x-lowfi-player") {
        return StatusCode::FORBIDDEN;
    }
    let item = store.tokens.lock().unwrap().get(&key).cloned();
    let Some(item) = item.filter(|item| !item.cover) else {
        return StatusCode::NOT_FOUND;
    };
    let Some(server) = &store.server else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };
    let action = if method == Method::PUT {
        "star"
    } else {
        "unstar"
    };
    match server.api(action, serde_json::json!({"id":item.id})).await {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(_) => StatusCode::BAD_GATEWAY,
    }
}

async fn serve(
    State(store): State<Arc<Store>>,
    Path(key): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let item = store.tokens.lock().unwrap().get(&key).cloned();
    let Some(item) = item else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let requested = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let need_size = requested.is_some_and(|r| !r.starts_with("bytes=0-"));
    let Ok(mut source) = store.source(item, need_size).await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let total = source.progress.borrow().total;
    let mut builder = Response::builder()
        .header(header::CONTENT_TYPE, &source.mime)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header("X-Content-Type-Options", "nosniff");
    let (start, end) = if let Some(size) = total {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
        if let Some(value) = requested {
            let Some((start, end)) = range(value, size) else {
                return (
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    [(header::CONTENT_RANGE, format!("bytes */{size}"))],
                )
                    .into_response();
            };
            builder = builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{}/{size}", end - 1),
                )
                .header(header::CONTENT_LENGTH, end - start);
            (start, Some(end))
        } else {
            builder = builder.header(header::CONTENT_LENGTH, size);
            (0, Some(size))
        }
    } else {
        (0, None)
    };
    if source
        .file
        .seek(SeekFrom::Start(MIME_BYTES as u64 + start))
        .await
        .is_err()
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    builder
        .body(if method == Method::HEAD {
            Body::empty()
        } else {
            source.body(start, end)
        })
        .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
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
            while media.status(vec![id.into()]).await.is_empty() {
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
                    Json(
                        serde_json::json!({"subsonic-response":{"status":"ok","version":"1.16.1"}}),
                    )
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
        assert_eq!(
            media.status(vec!["song/1".into()]).await["song/1"],
            "downloaded"
        );
        media.remove("song/1").await.unwrap();
        assert!(media.status(vec!["song/1".into()]).await.is_empty());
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
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 100\r\n\r\nID3",
            )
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
        assert!(media.status(vec!["cancel".into()]).await.is_empty());
        tokio::spawn(async move { axum::serve(listener, media_app()).await.unwrap() });
        media.download("cancel", 128).await.unwrap();
        assert_eq!(
            media.status(vec!["cancel".into()]).await["cancel"],
            "downloaded"
        );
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
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 100\r\n\r\nID3").await.unwrap();
            socket.shutdown().await.unwrap();
        });
        let root = root();
        let media = Media::new(root.clone(), Some(server)).await.unwrap();
        assert!(media.download("cut", 0).await.is_err());
        assert!(media.status(vec!["cut".into()]).await.is_empty());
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
            .await
            .is_empty());
        media.set_limit(0).await;
        let statuses = media.status(vec!["pinned".into(), "warm".into()]).await;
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
        let mut playback = client.get(&url).send().await.unwrap();
        assert_eq!(playback.chunk().await.unwrap().unwrap(), "ID3");
        assert!(media.status(vec!["partial".into()]).await.is_empty());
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
        assert!(media.status(vec!["0".into()]).await.is_empty());
        fs::remove_dir_all(root).await.unwrap();
    }
}
