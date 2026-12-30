//! An account-local playback endpoint. WebViews and Media3 get opaque loopback
//! URLs. Only this process holds the credentials for the upstream request.

mod index;
mod proxy;
use crate::server::Server;
use axum::{
    http::{header, StatusCode},
    routing::get,
    Router,
};
use index::Index;
use std::{
    collections::HashMap,
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex as StdMutex,
    },
    time::SystemTime,
};
use tokio::{
    fs::{self, File},
    io::{AsyncReadExt, AsyncWriteExt},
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
    playback: Arc<crate::continuation::Playback>,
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
    index: watch::Sender<Index>,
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
            index: watch::channel(Index::default()).0,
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
        let app = Router::new().route(&format!("/{token}/{{key}}"), get(proxy::serve));
        #[cfg(any(target_os = "android", test))]
        let app = app.route(
            &format!("/{token}/{{key}}/favorite"),
            axum::routing::put(proxy::favorite).delete(proxy::favorite),
        );
        let playback = crate::continuation::Playback::open(root, store.server.clone()).await;
        let endpoint = Arc::new_cyclic(move |weak| {
            #[cfg(not(any(target_os = "android", test)))]
            let _ = weak;
            #[cfg(any(target_os = "android", test))]
            let app = app
                .route(
                    &format!("/{token}/{{key}}/queue"),
                    axum::routing::post(proxy::queue),
                )
                .layer(axum::Extension(weak.clone()));
            let app = app.with_state(store.clone());
            let listener = tokio::spawn(async move {
                let _ = axum::serve(listener, app).await;
            });
            Endpoint {
                playback,
                base: format!("http://{addr}/{token}"),
                store,
                listener,
                prefetch: StdMutex::default(),
            }
        });
        let media = Self(endpoint);
        media.reconcile().await?;
        Ok(media)
    }

    pub fn playback(&self) -> &Arc<crate::continuation::Playback> {
        &self.0.playback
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
            store.index.send_modify(|index| {
                let digest = md5::compute(id).0;
                index.cached.remove(&digest);
                index.downloaded.insert(digest);
            });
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
        let _jobs = store.jobs.lock().await;
        if let Err(error) = fs::remove_file(store.downloads.join(key)).await {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(DISK.into());
            }
        }
        store
            .index
            .send_if_modified(|index| index.downloaded.remove(&md5::compute(id).0));
        Ok(())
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
            if result.is_ok() && !item.cover {
                store.index.send_if_modified(|index| {
                    if pin {
                        index.downloaded.insert(md5::compute(&item.id).0)
                    } else {
                        index.cached.insert(md5::compute(&item.id).0)
                    }
                });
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
        let index = self.index.clone();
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
            let mut removed = Vec::new();
            let mut result = Ok(());
            for (_, _, size, path) in files {
                if total <= limit {
                    break;
                }
                if let Err(error) = std::fs::remove_file(&path) {
                    result = Err(error);
                    break;
                }
                if let Some(key) = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .and_then(Index::digest)
                {
                    removed.push(key);
                }
                total -= size;
            }
            if !removed.is_empty() {
                index.send_if_modified(|index| {
                    let before = index.cached.len();
                    for key in removed {
                        index.cached.remove(&key);
                    }
                    before != index.cached.len()
                });
            }
            result?;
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

#[cfg(test)]
mod tests;
