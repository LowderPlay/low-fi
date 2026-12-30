use super::{discovery, Announcement, Event};
use super::{
    engine::{engine, Context},
    model::{Entry, Song},
    Playback, State, INVALID,
};
use crate::media::Media;
use rand::seq::SliceRandom;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

impl State {
    fn announce(&mut self, server: Option<&crate::server::Server>, event: &Event) {
        let Some(server) = server
            .filter(|_| self.options.now_playing && event.online && event.playing && !event.failed)
        else {
            self.announcement = None;
            return;
        };
        if self
            .announcement
            .as_ref()
            .is_some_and(|a| a.key == event.key)
        {
            return;
        }
        self.announcement = None;
        if event.audible {
            let server = server.clone();
            let id = self.plan.as_ref().unwrap().queue.now.song.id.clone();
            self.announcement = Some(Announcement {
                key: event.key.clone(),
                task: tokio::spawn(async move {
                    if let Err(error) = server.now_playing(&id).await {
                        eprintln!("WARN announcing current track: {error}");
                    }
                }),
            });
        }
    }

    fn ahead<'a>(&'a self, local: Option<&HashSet<String>>) -> Vec<&'a Entry> {
        let Some(plan) = &self.plan else {
            return vec![];
        };
        plan.queue
            .next
            .iter()
            .filter(|e| {
                !plan.failed.contains(&e.song.id)
                    && local.is_none_or(|ids| ids.contains(&e.song.id))
            })
            .take(40)
            .collect()
    }
    fn context<'a>(
        &'a self,
        local: Option<&'a HashSet<String>>,
        fallback: &'a [Song],
    ) -> Context<'a> {
        Context {
            plan: self.plan.as_ref().unwrap(),
            ahead: self.ahead(local),
            local,
            neighbors: &self.neighbors,
            taste: &self.taste,
            fallback,
        }
    }
}

impl Playback {
    pub async fn tick(
        &self,
        media: &Media,
        event: Event,
        registered: Option<&str>,
    ) -> Result<Value, String> {
        let mut state = self.state.lock().await;
        if event.run != state.run
            || event.sequence <= state.sequence
            || event.seconds < 0.
            || event.heard < 0.
        {
            return Err(INVALID.into());
        }
        let plan = state.plan.as_ref().ok_or(INVALID)?;
        let current = std::iter::once(&plan.queue.now)
            .chain(&plan.queue.next)
            .chain(plan.queue.past.iter().rev())
            .find(|e| e.key == event.key);
        // Media3 may have started an occurrence just as the UI removed it.
        let crossed = current.is_none();
        let current = current
            .or_else(|| state.submitted.iter().find(|e| e.key == event.key))
            .ok_or(INVALID)?;
        if registered.is_some_and(|id| id != current.song.id) {
            return Err(INVALID.into());
        }
        let changed = plan.queue.now.key != event.key;
        if crossed {
            let item = current.clone();
            state.plan.as_mut().unwrap().queue.next.insert(0, item);
        }
        state.sequence = event.sequence;
        let online = event.online && self.server.is_some();
        let switching = state.network != Some(online);
        state.network = Some(online);
        let retry = state
            .retry
            .is_some_and(|at| Instant::now() >= at || (switching && online));
        if switching || retry {
            state.retry = None;
        }
        let save = changed
            || event.failed
            || !event.playing
            || state
                .saved_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(10));
        let plan = state.plan.as_mut().unwrap();
        if switching || retry {
            plan.failed.clear();
            plan.revision += 1
        }
        if changed && !plan.advance(&event.key, event.heard, event.skip) {
            return Err(INVALID.into());
        }
        plan.seconds = event.seconds;
        if event.failed && !retry && plan.failed.insert(plan.queue.now.song.id.clone()) {
            plan.revision += 1;
            state.retry = Some(Instant::now() + Duration::from_secs(30));
        }
        state.announce(self.server.as_ref(), &event);
        if save {
            if let Err(e) = self.save(state.plan.as_mut().unwrap()).await {
                eprintln!("WARN playback position: {e}")
            }
            state.saved_at = Some(Instant::now());
        }
        let revision = state.plan.as_ref().unwrap().revision;
        if registered.is_some()
            && event.checkpoint == Some(revision)
            && !changed
            && !switching
            && !retry
            && state.retry.is_none()
            && event.playing
            && event.audible
            && !event.failed
        {
            return Ok(json!({"revision":revision}));
        }
        let network = online && state.retry.is_none();
        let options = &state.options;
        media.set_bitrate(if event.cellular {
            options.cellular_rate
        } else {
            options.wifi_rate
        });
        let count = if event.cellular { options.mobile } else { 2 };
        let plan = state.plan.as_ref().unwrap();
        let exhausted = plan.queue.next.is_empty();
        let scan_local = !network || (exhausted && event.playing);
        let ids = if !scan_local {
            plan.queue
                .next
                .iter()
                .take(40)
                .map(|e| e.song.id.clone())
                .collect()
        } else {
            state
                .catalog
                .keys()
                .cloned()
                .chain(
                    plan.queue
                        .past
                        .iter()
                        .chain([&plan.queue.now])
                        .chain(&plan.queue.next)
                        .map(|e| e.song.id.clone()),
                )
                .collect()
        };
        drop(state);
        let available: HashSet<_> = media.status(ids).into_keys().collect();
        let mut local = (!network).then_some(&available);
        if event.playing {
            let discovery = self.refill(revision, local);
            if network && scan_local && !available.is_empty() {
                if tokio::time::timeout(Duration::from_millis(1500), discovery)
                    .await
                    .is_err()
                {
                    eprintln!("WARN discovery timeout, using local playback");
                    local = Some(&available);
                    self.refill(revision, local).await;
                }
            } else {
                discovery.await
            }
        }
        let mut state = self.state.lock().await;
        let plan = state.plan.as_ref().ok_or(INVALID)?;
        if event.run != state.run
            || event.key != plan.queue.now.key
            || event.sequence != state.sequence
        {
            return Err(INVALID.into());
        }
        let ahead = state.ahead(local);
        let mut seen = HashSet::new();
        media.prefetch(if local.is_none() && event.playing {
            ahead
                .iter()
                .map(|e| &e.song.id)
                .filter(|id| !available.contains(*id) && seen.insert(*id))
                .take(count)
                .cloned()
                .collect()
        } else {
            vec![]
        });
        let tracks: Vec<_> = ahead
            .iter()
            .map(|e| {
                json!({
                    "id":e.key,"songId":e.song.id,"title":e.song.title,
                    "artist":e.song.artist.as_deref().unwrap_or_default(),
                    "url":media.url(&e.song.id),"run":state.run
                })
            })
            .collect();
        let more = plan.revision != revision && ahead.len() < engine(&plan.engine).target;
        let revision = plan.revision;
        if registered.is_some() {
            state.submitted = ahead.into_iter().cloned().collect();
        }
        Ok(json!({"tracks":tracks,"revision":revision,"more":more,"retry":retry && online}))
    }

    async fn refill(&self, revision: u64, local: Option<&HashSet<String>>) {
        let Ok(_guard) = self.discovery.try_lock() else {
            return;
        };
        let state = self.state.lock().await;
        let Some(plan) = state.plan.as_ref().filter(|p| p.revision == revision) else {
            return;
        };
        let policy = engine(&plan.engine);
        let ctx = state.context(local, &[]);
        if ctx.ahead.len() > policy.threshold
            && !(policy.adaptive
                && ctx.ahead.len() < policy.target
                && ctx.ahead.last().is_some_and(|e| e.suggested))
        {
            return;
        }
        let seeds = (policy.seeds)(plan, ctx.previous());
        let missing: Vec<_> = seeds
            .iter()
            .filter(|s| !state.neighbors.contains_key(&s.id))
            .cloned()
            .collect();
        let blocked: HashSet<_> = plan
            .queue
            .next
            .iter()
            .chain([&plan.queue.now])
            .map(|e| e.song.id.clone())
            .chain(plan.removed.iter().cloned())
            .collect();
        let existing = seeds
            .iter()
            .filter_map(|s| state.neighbors.get(&s.id))
            .flatten()
            .any(|(s, _)| !blocked.contains(&s.id));
        let mut canceled = self.cancel.subscribe();
        drop(state);
        let mut results = vec![];
        let mut fallback = vec![];
        if let Some(server) = self.server.as_ref().filter(|_| local.is_none()) {
            use futures_util::{stream, StreamExt};
            let lookup = stream::iter(missing.into_iter().map(|song| async move {
                let matches = discovery::neighbors(server, &song).await;
                (song.id, matches)
            }))
            .buffer_unordered(2)
            .collect::<Vec<_>>();
            results = tokio::select! { _=canceled.changed()=>return, found=lookup=>found };
            if !seeds.is_empty()
                && !existing
                && !results
                    .iter()
                    .flat_map(|(_, m)| m)
                    .any(|(s, _)| !blocked.contains(&s.id))
            {
                fallback = tokio::select! { _=canceled.changed()=>return, songs=discovery::random(server)=>songs };
            }
        }
        let mut state = self.state.lock().await;
        if state.plan.as_ref().is_none_or(|p| p.revision != revision) {
            return;
        }
        if state.neighbors.len() + results.len() > 100 {
            state
                .neighbors
                .retain(|id, _| seeds.iter().any(|seed| &seed.id == id));
        }
        state
            .neighbors
            .extend(results.into_iter().filter(|(_, m)| !m.is_empty()));
        let mut known: Vec<_> = state
            .catalog
            .values()
            .filter(|s| local.is_none_or(|ids| ids.contains(&s.id)))
            .cloned()
            .collect();
        known.shuffle(&mut rand::rng());
        fallback.extend(known);
        let ctx = state.context(local, &fallback);
        let mix = ctx.plan.initial_mix()
            || (policy.adaptive
                && ctx.plan.queue.instant()
                && ctx.plan.queue.past.is_empty()
                && ctx.plan.queue.next.iter().all(|e| e.suggested));
        let choices = (policy.choose)(&ctx);
        if choices.is_empty() {
            return;
        }
        state
            .catalog
            .extend(choices.iter().map(|s| (s.id.clone(), s.clone())));
        let plan = state.plan.as_mut().unwrap();
        plan.queue
            .next
            .extend(choices.into_iter().map(|s| Entry::suggestion(s, mix)));
        plan.revision += 1;
        if let Err(e) = self.save(plan).await {
            eprintln!("WARN continuation checkpoint: {e}")
        }
    }
}
