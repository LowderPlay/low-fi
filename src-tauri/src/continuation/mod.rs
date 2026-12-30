mod discovery;
mod engine;
mod model;
mod refill;
mod store;

use crate::{media::Media, server::Server};
use engine::{engine, Neighbors, Taste, ENGINES};
use model::{Entry, Plan, Queue, Song};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};
use store::Checkpoint;
use tokio::sync::Mutex;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    engine: String,
    now_playing: bool,
    mobile: usize,
    wifi_rate: u64,
    cellular_rate: u64,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Remember {
        songs: Vec<Song>,
    },
    Read {
        revision: Option<u64>,
    },
    Configure {
        options: Options,
    },
    Library {
        catalog: Vec<Song>,
        favorites: Vec<Song>,
        playlists: Vec<Value>,
    },
    Start {
        queue: Queue,
        seconds: f64,
        reset: bool,
        removed: HashSet<String>,
        heard: f64,
        skip: bool,
    },
    Edit {
        queue: Queue,
        revision: u64,
        removed: HashSet<String>,
        before: Vec<String>,
    },
    Tick {
        event: Event,
    },
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    checkpoint: Option<u64>,
    key: String,
    sequence: u64,
    run: u64,
    seconds: f64,
    heard: f64,
    skip: bool,
    online: bool,
    cellular: bool,
    playing: bool,
    audible: bool,
    failed: bool,
}
struct Announcement {
    key: String,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Announcement {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
struct State {
    plan: Option<Plan>,
    options: Options,
    announcement: Option<Announcement>,
    catalog: HashMap<String, Song>,
    taste: Taste,
    playlists: discovery::Playlists,
    library_revision: u64,
    neighbors: Neighbors,
    sequence: u64,
    run: u64,
    submitted: Vec<Entry>,
    network: Option<bool>,
    retry: Option<Instant>,
    saved_at: Option<Instant>,
}
pub struct Playback {
    checkpoint: Checkpoint,
    state: Mutex<State>,
    discovery: Mutex<()>,
    cancel: tokio::sync::watch::Sender<()>,
    server: Option<Server>,
}
const INVALID: &str = "Refresh the queue and try again.";
const DISK: &str = "Could not save playback. Check your available storage.";

impl Playback {
    pub async fn open(root: PathBuf, server: Option<Server>) -> Arc<Self> {
        let checkpoint = Checkpoint(root);
        let plan = checkpoint.read().await;
        Arc::new(Self {
            checkpoint,
            server,
            state: Mutex::new(State {
                plan,
                ..State::default()
            }),
            discovery: Mutex::new(()),
            cancel: tokio::sync::watch::channel(()).0,
        })
    }

    async fn save(&self, plan: &mut Plan) -> Result<(), String> {
        self.checkpoint.save(plan).await.map_err(|e| {
            eprintln!("WARN saving playback: {e}");
            DISK.to_owned()
        })
    }

    pub async fn command(
        self: &Arc<Self>,
        media: &Media,
        command: Command,
    ) -> Result<Value, String> {
        if let Command::Tick { event } = command {
            return self.tick(media, event, None).await;
        }
        let mut state = self.state.lock().await;
        match command {
            Command::Read { revision } => {
                let Some(plan) = &state.plan else {
                    return Ok(Value::Null);
                };
                if revision == Some(plan.revision) {
                    return Ok(Value::Null);
                }
                let mut queue = plan.queue.clone();
                queue.past = self.checkpoint.past(plan).await.map_err(|e| {
                    eprintln!("WARN reading queue history: {e}");
                    INVALID
                })?;
                return Ok(
                    json!({"queue":queue,"revision":plan.revision,"seconds":plan.seconds,"removed":plan.removed}),
                );
            }
            Command::Configure { mut options } => {
                options.engine = engine(&options.engine).id.into();
                if options.mobile > 2
                    || ![options.wifi_rate, options.cellular_rate]
                        .iter()
                        .all(|r| matches!(r, 0 | 96 | 128 | 192 | 256 | 320))
                {
                    return Err("Select a supported playback setting.".into());
                }
                if let Some(plan) = state.plan.as_mut() {
                    if plan.engine != options.engine {
                        self.cancel.send_replace(());
                        plan.engine = options.engine.clone();
                        plan.revision += 1;
                        self.save(plan).await?;
                    }
                }
                if !options.now_playing {
                    state.announcement = None;
                }
                state.options = options;
                return Ok(json!({"engines":ENGINES,"selected":state.options.engine}));
            }
            Command::Remember { songs } => {
                state.catalog.extend(
                    songs
                        .into_iter()
                        .filter(Song::valid)
                        .map(|s| (s.id.clone(), s)),
                );
            }
            Command::Library {
                catalog,
                favorites,
                playlists,
            } => {
                state.catalog.extend(
                    catalog
                        .into_iter()
                        .filter(Song::valid)
                        .map(|s| (s.id.clone(), s)),
                );
                state.taste.artists = favorites
                    .iter()
                    .filter_map(|s| s.artist().map(String::from))
                    .collect();
                state.taste.favorites = favorites.into_iter().map(|s| s.id).collect();
                state.library_revision += 1;
                if let Some(server) = self.server.clone() {
                    let revision = state.library_revision;
                    let cached = state.playlists.clone();
                    let weak = Arc::downgrade(self);
                    tokio::spawn(async move {
                        let lists = discovery::playlists(server, playlists, cached).await;
                        if let Some(player) = weak.upgrade() {
                            let mut state = player.state.lock().await;
                            if state.library_revision == revision {
                                state.taste.mixes = lists.values().flatten().cloned().collect();
                                state.playlists = lists;
                            }
                        }
                    });
                }
            }
            Command::Start {
                queue,
                seconds,
                reset,
                removed,
                heard,
                skip,
            } => {
                if !queue.validate() || seconds < 0. {
                    return Err(INVALID.into());
                }
                state.catalog.extend(
                    queue
                        .next
                        .iter()
                        .chain([&queue.now])
                        .map(|e| (e.song.id.clone(), e.song.clone())),
                );
                let old = state.plan.as_ref();
                let revision = old.map_or(1, |p| p.revision + 1);
                let mut plan = Plan {
                    anchor: Some(queue.now.song.clone()),
                    queue,
                    revision,
                    removed,
                    seconds,
                    engine: engine(&state.options.engine).id.into(),
                    enjoyed: vec![],
                    skipped: HashSet::new(),
                    failed: HashSet::new(),
                    listens: 0,
                    pages: vec![],
                };
                if let Some(previous) = old.filter(|_| !reset) {
                    let mut old = previous.clone();
                    let changed = plan.queue.now.key != old.queue.now.key;
                    if changed {
                        old.feedback(heard, skip);
                    }
                    if skip && changed && engine(&plan.engine).adaptive {
                        plan.trim_suggestions()
                    }
                    plan.enjoyed = old.enjoyed;
                    plan.skipped = old.skipped;
                    plan.listens = old.listens;
                    plan.anchor = old.anchor;
                    if changed
                        && !plan.queue.instant()
                        && !plan.queue.now.autoplay
                        && !plan.queue.now.suggested
                    {
                        plan.anchor = Some(plan.queue.now.song.clone());
                    }
                }
                self.save(&mut plan).await?;
                if let Some(old) = old {
                    if let Err(e) = self.checkpoint.prune(&old.pages, &plan).await {
                        eprintln!("WARN cleaning playback history: {e}")
                    }
                }
                self.cancel.send_replace(());
                state.submitted = plan.queue.next.iter().take(40).cloned().collect();
                state.plan = Some(plan);
                state.sequence = 0;
                state.run = revision;
                state.announcement = None;
                state.retry = None;
                state.network = None;
                return Ok(json!(revision));
            }
            Command::Edit {
                mut queue,
                revision,
                removed,
                before,
            } => {
                if !queue.validate() {
                    return Err(INVALID.into());
                }
                let plan = state.plan.as_mut().ok_or(INVALID)?;
                if revision != plan.revision {
                    // Preserve native advances and append suggestions added since this edit began.
                    let past = self.checkpoint.past(plan).await.map_err(|e| {
                        eprintln!("WARN reading queue: {e}");
                        INVALID
                    })?;
                    let played: HashSet<_> = past
                        .iter()
                        .map(|e| &e.key)
                        .chain([&plan.queue.now.key])
                        .collect();
                    queue.next.retain(|e| !played.contains(&e.key));
                    let known: HashSet<_> = before
                        .into_iter()
                        .chain(queue.next.iter().map(|e| e.key.clone()))
                        .collect();
                    queue.next.extend(
                        plan.queue
                            .next
                            .iter()
                            .filter(|e| !known.contains(&e.key))
                            .cloned(),
                    );
                    queue.past = past;
                    queue.now = plan.queue.now.clone();
                    queue.name = plan.queue.name.clone();
                    queue.source = plan.queue.source.clone();
                }
                let previous: HashSet<_> = plan.queue.next.iter().map(|e| &e.key).collect();
                let inserted = queue
                    .next
                    .iter()
                    .any(|e| !e.suggested && !previous.contains(&e.key));
                self.cancel.send_replace(());
                let old = std::mem::take(&mut plan.pages);
                plan.queue = queue;
                if inserted && engine(&plan.engine).adaptive {
                    plan.trim_suggestions()
                }
                plan.removed = removed;
                plan.revision += 1;
                self.save(plan).await?;
                if let Err(e) = self.checkpoint.prune(&old, plan).await {
                    eprintln!("WARN cleaning playback history: {e}")
                }
                return Ok(json!(plan.revision));
            }
            Command::Tick { .. } => unreachable!(),
        }
        Ok(Value::Null)
    }

    #[cfg(any(target_os = "android", test))]
    pub async fn favorite(&self, id: &str, add: bool) {
        let mut state = self.state.lock().await;
        if add {
            state.taste.favorites.insert(id.into());
        } else {
            state.taste.favorites.remove(id);
        }
    }
}

#[cfg(test)]
mod tests;
