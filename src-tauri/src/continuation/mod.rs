mod discovery;
mod engine;
mod model;
mod recordings;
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
    skip_seconds: Option<u8>,
    mobile: usize,
    wifi_rate: u64,
    cellular_rate: u64,
}

impl Options {
    fn skip_seconds(&self) -> u8 {
        self.skip_seconds.unwrap_or(15)
    }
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
    sources: discovery::Cache,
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

fn refresh_origins<'a>(
    songs: impl Iterator<Item = &'a mut Song>,
    catalog: &HashMap<String, Song>,
) -> bool {
    let mut changed = false;
    for song in songs {
        if let Some(origin) = catalog.get(&song.id).and_then(|s| s.origin.as_ref()) {
            if song.origin.as_ref() != Some(origin) {
                song.origin = Some(origin.clone());
                changed = true;
            }
        }
    }
    changed
}

impl Queue {
    fn songs_mut(&mut self) -> impl Iterator<Item = &mut Song> {
        self.past
            .iter_mut()
            .chain([&mut self.now])
            .chain(&mut self.next)
            .map(|e| &mut e.song)
    }
}

impl Plan {
    fn new(
        queue: Queue,
        revision: u64,
        removed: HashSet<String>,
        seconds: f64,
        engine: String,
    ) -> Self {
        Self {
            anchor: Some(queue.now.song.clone()),
            queue,
            revision,
            removed,
            seconds,
            engine,
            enjoyed: vec![],
            skipped: HashSet::new(),
            failed: HashSet::new(),
            listens: 0,
            pages: vec![],
        }
    }
}
impl Playback {
    pub async fn preview(
        &self,
        server: &Server,
        params: Value,
    ) -> Result<Value, crate::server::ServerError> {
        let id = params["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("Select an item first.")?;
        let state = self.state.lock().await;
        let adaptive = engine(&state.options.engine).adaptive;
        let seed = state.catalog.get(id).cloned().or_else(|| {
            state
                .plan
                .as_ref()
                .map(|p| &p.queue.now.song)
                .filter(|s| s.id == id)
                .cloned()
        });
        drop(state);
        if !adaptive
            || !tokio::time::timeout(std::time::Duration::from_secs(3), server.features())
                .await
                .map_err(|_| "Try loading the mix again.")??
                .octo()
        {
            return server.api("mix", params).await;
        }
        let seed = match seed {
            Some(song) => song,
            None => serde_json::from_value(
                json!({"id":id,"title":id,"artistId":params["artistId"],"origin":params["origin"]}),
            )?,
        };
        let seeds = [seed.clone()];
        let mut cache = self.state.lock().await.sources.for_seeds(&seeds);
        let neighbors = cache
            .lookup(server, &seeds, true, false, &HashSet::new())
            .await;
        let queue = Queue {
            past: vec![],
            now: Entry::suggestion(seed, true),
            next: vec![],
            name: String::new(),
            source: None,
        };
        let plan = Plan::new(queue, 0, HashSet::new(), 0., "personalized".into());
        let mut state = self.state.lock().await;
        if state.sources.len() < 200 {
            state.sources.merge(cache);
        }
        let fallback: Vec<_> = state
            .catalog
            .values()
            .filter(|s| s.library())
            .cloned()
            .collect();
        let ctx = engine::Context {
            plan: &plan,
            ahead: vec![],
            local: None,
            neighbors: &neighbors,
            taste: &state.taste,
            fallback: &fallback,
        };
        Ok(json!({"songs":engine::ranked(&ctx,engine::Selection::Preview)}))
    }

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
                refresh_origins(queue.songs_mut(), &state.catalog);
                return Ok(
                    json!({"queue":queue,"revision":plan.revision,"seconds":plan.seconds,"removed":plan.removed}),
                );
            }
            Command::Configure { mut options } => {
                options.engine = engine(&options.engine).id.into();
                if !(1..=120).contains(&options.skip_seconds())
                    || options.mobile > 2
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
                if state.options.engine != options.engine {
                    state.neighbors.clear();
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
                mut queue,
                seconds,
                reset,
                removed,
                heard,
                skip,
            } => {
                if !queue.validate() || seconds < 0. {
                    return Err(INVALID.into());
                }
                refresh_origins(queue.songs_mut(), &state.catalog);
                state.catalog.extend(
                    queue
                        .next
                        .iter()
                        .chain([&queue.now])
                        .map(|e| (e.song.id.clone(), e.song.clone())),
                );
                let old = state.plan.as_ref();
                let revision = old.map_or(1, |p| p.revision + 1);
                let mut plan = Plan::new(
                    queue,
                    revision,
                    removed,
                    seconds,
                    engine(&state.options.engine).id.into(),
                );
                if let Some(previous) = old.filter(|_| !reset) {
                    let mut old = previous.clone();
                    let changed = plan.queue.now.key != old.queue.now.key;
                    if changed {
                        old.feedback(heard, skip, state.options.skip_seconds());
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
                refresh_origins(queue.songs_mut(), &state.catalog);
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
        let State { plan, catalog, .. } = &mut *state;
        if let Some(plan) = plan {
            if refresh_origins(
                plan.queue
                    .songs_mut()
                    .chain(&mut plan.anchor)
                    .chain(&mut plan.enjoyed),
                catalog,
            ) {
                plan.revision += 1;
                self.cancel.send_replace(());
                self.save(plan).await?;
            }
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
