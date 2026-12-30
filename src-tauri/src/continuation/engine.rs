use super::model::{Entry, Plan, Song};
use super::recordings::Recordings;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub enum Evidence {
    Sonic(f64),
    Position(usize),
    Radio(usize),
}
impl Evidence {
    pub fn strength(&self) -> f64 {
        match *self {
            Self::Sonic(score) => score,
            Self::Position(i) => 1. - i.min(24) as f64 / 25.,
            Self::Radio(i) => 0.95 * (1. - i.min(24) as f64 / 25.),
        }
    }
}

pub type Matches = Vec<(Song, Evidence)>;
pub type Neighbors = HashMap<String, Matches>;

#[derive(Default)]
pub struct Taste {
    pub favorites: HashSet<String>,
    pub artists: HashSet<String>,
    pub mixes: HashSet<String>,
}

#[derive(Serialize)]
pub struct Engine {
    pub id: &'static str,
    label: &'static str,
    pub threshold: usize,
    pub adaptive: bool,
    pub target: usize,
    #[serde(skip)]
    pub seeds: fn(&Plan, &Song) -> Vec<Song>,
    #[serde(skip)]
    pub choose: fn(&Context) -> Vec<Song>,
}

pub static ENGINES: &[Engine] = &[
    Engine {
        id: "personalized",
        label: "Personalized",
        threshold: 2,
        target: 5,
        adaptive: true,
        seeds: context_seeds,
        choose: personalized,
    },
    #[cfg(test)]
    Engine {
        id: "test",
        label: "Test",
        threshold: 0,
        adaptive: false,
        target: 1,
        seeds: |_, _| vec![],
        choose: |ctx| {
            ctx.choices(ctx.fallback.iter().cloned(), false)
                .into_iter()
                .take(1)
                .collect()
        },
    },
    Engine {
        id: "classic",
        label: "Classic",
        threshold: 2,
        target: 8,
        adaptive: false,
        seeds: |_, song| vec![song.clone()],
        choose: classic,
    },
];

pub fn engine(id: &str) -> &'static Engine {
    ENGINES.iter().find(|e| e.id == id).unwrap_or(&ENGINES[0])
}

fn context_seeds(plan: &Plan, previous: &Song) -> Vec<Song> {
    let mut ids = HashSet::new();
    std::iter::once(previous)
        .chain(plan.anchor.iter())
        .chain(plan.enjoyed.iter().rev())
        .filter(|s| !plan.skipped.contains(&s.id) && ids.insert(&s.id))
        .cloned()
        .collect()
}

pub struct Context<'a> {
    pub plan: &'a Plan,
    pub ahead: Vec<&'a Entry>,
    pub local: Option<&'a HashSet<String>>,
    pub neighbors: &'a Neighbors,
    pub taste: &'a Taste,
    pub fallback: &'a [Song],
}

impl Context<'_> {
    pub fn previous(&self) -> &Song {
        &self
            .ahead
            .last()
            .copied()
            .unwrap_or(&self.plan.queue.now)
            .song
    }
    fn allowed(&self, song: &Song) -> bool {
        !self.plan.removed.contains(&song.id)
            && !self.plan.failed.contains(&song.id)
            && self.local.is_none_or(|ids| ids.contains(&song.id))
    }
    fn choices(&self, candidates: impl IntoIterator<Item = Song>, initial: bool) -> Vec<Song> {
        let q = &self.plan.queue;
        let mut taken: HashSet<_> = q.next.iter().map(|e| e.song.id.clone()).collect();
        taken.insert(q.now.song.id.clone());
        let recent: HashSet<_> = q.past.iter().rev().take(30).map(|e| &e.song.id).collect();
        let mut songs: Vec<_> = candidates
            .into_iter()
            .filter(|s| self.allowed(s) && taken.insert(s.id.clone()))
            .collect();
        if initial {
            return songs;
        }
        if songs.iter().any(|s| !recent.contains(&s.id)) {
            songs.retain(|s| !recent.contains(&s.id));
        } else if !self.ahead.is_empty() {
            songs.clear()
        } else if songs.is_empty() && self.allowed(&q.now.song) {
            songs.push(q.now.song.clone())
        }
        songs
    }
}

fn classic(ctx: &Context) -> Vec<Song> {
    let matches = ctx
        .neighbors
        .get(&ctx.previous().id)
        .into_iter()
        .flatten()
        .map(|(s, _)| s);
    let initial = ctx.plan.initial_mix();
    if initial {
        let songs = ctx.choices(matches.clone().cloned(), true);
        if !songs.is_empty() {
            return songs.into_iter().take(25).collect();
        }
    }
    ctx.choices(
        matches
            .chain(ctx.fallback)
            .chain(ctx.plan.queue.past.iter().map(|e| &e.song))
            .cloned(),
        false,
    )
    .into_iter()
    .take(engine(&ctx.plan.engine).target)
    .collect()
}

fn personalized(ctx: &Context) -> Vec<Song> {
    ranked(ctx, Selection::Next)
}

pub enum Selection {
    Next,
    Preview,
}

pub fn ranked(ctx: &Context, selection: Selection) -> Vec<Song> {
    let p = ctx.plan;
    let seeds = context_seeds(p, ctx.previous());
    let matches = seeds
        .iter()
        .filter_map(|s| ctx.neighbors.get(&s.id))
        .flatten()
        .map(|(s, _)| s);
    let mut recordings = Recordings::default();
    let queue = &p.queue;
    for song in queue
        .next
        .iter()
        .chain([&queue.now])
        .chain(&queue.past)
        .map(|e| &e.song)
        .chain(matches.clone())
        .chain(ctx.fallback)
    {
        recordings.add(song);
    }
    let blocked: HashSet<_> = queue
        .next
        .iter()
        .chain([&queue.now])
        .map(|e| recordings.key(&e.song.id))
        .chain(p.removed.iter().map(|id| recordings.key(id)))
        .collect();
    let skipped: HashSet<_> = p.skipped.iter().map(|id| recordings.key(id)).collect();
    let mut representatives: HashMap<&str, &Song> = HashMap::new();
    for song in matches
        .chain(ctx.fallback)
        .chain(queue.past.iter().map(|e| &e.song))
    {
        let key = recordings.key(&song.id);
        if !ctx.allowed(song) || blocked.contains(key) {
            continue;
        }
        let best = representatives.entry(key).or_insert(song);
        if (song.library() && !best.library())
            || (song.library() == best.library() && song.id < best.id)
        {
            *best = song
        }
    }
    let mut songs: Vec<_> = representatives.into_values().collect();
    for window in [30, 10, 5, 2, 1] {
        let played: HashSet<_> = queue
            .past
            .iter()
            .rev()
            .take(window)
            .map(|e| recordings.key(&e.song.id))
            .collect();
        if songs
            .iter()
            .any(|s| !played.contains(recordings.key(&s.id)))
        {
            songs.retain(|s| !played.contains(recordings.key(&s.id)));
            break;
        }
    }
    if songs.is_empty() && ctx.ahead.is_empty() && ctx.allowed(&queue.now.song) {
        songs.push(&queue.now.song)
    }
    let mut scores = HashMap::new();
    for seed in &seeds {
        for (song, evidence) in ctx.neighbors.get(&seed.id).into_iter().flatten() {
            if ctx.allowed(song) {
                let score = scores
                    .entry((&seed.id, recordings.key(&song.id)))
                    .or_insert(0.0_f64);
                *score = score.max(evidence.strength());
            }
        }
    }
    let score = |seed: &Song, candidate: &Song| {
        scores
            .get(&(&seed.id, recordings.key(&candidate.id)))
            .copied()
    };
    let previous = ctx.previous();
    let (retained, recent_plays) = p
        .enjoyed
        .split_at(p.enjoyed.len().saturating_sub(Plan::RECENT));
    let listening_seeds = recent_plays.iter().chain(retained.iter().filter(|seed| {
        seed.id != previous.id && p.anchor.as_ref().is_none_or(|anchor| anchor.id != seed.id)
    }));
    let history: Vec<_> = ctx
        .ahead
        .iter()
        .rev()
        .copied()
        .chain([&p.queue.now])
        .chain(p.queue.past.iter().rev())
        .take(10)
        .collect();
    let rank = |s: &Song| {
        let direct = score(previous, s);
        let anchor = p.anchor.as_ref().and_then(|seed| score(seed, s));
        let recent: Vec<_> = listening_seeds
            .clone()
            .filter_map(|seed| score(seed, s))
            .collect();
        let related = s.artist().is_some() && s.artist() == previous.artist()
            || s.genre.is_some() && s.genre == previous.genre;
        let tier = if skipped.contains(recordings.key(&s.id)) {
            -1
        } else if direct.is_some() || anchor.is_some() || !recent.is_empty() {
            2
        } else if related {
            1
        } else {
            0
        };
        let weight = 0.15 - 0.01 * f64::from(p.listens.min(10));
        let mut sum = 0.;
        let mut total = 0.;
        let mut add = |value: Option<f64>, w: f64| {
            if let Some(v) = value {
                sum += v * w;
                total += w;
            }
        };
        add(direct, 0.35);
        add(anchor, weight);
        add(
            (!recent.is_empty()).then(|| recent.iter().sum::<f64>() / recent.len() as f64),
            0.40 - weight,
        );
        let affinity = 0.4 * f64::from(ctx.taste.favorites.contains(&s.id))
            + 0.2
                * f64::from(s.artist().is_some_and(|id| {
                    ctx.taste.artists.contains(id)
                        || recent_plays.iter().any(|track| track.artist() == Some(id))
                }))
            + 0.2 * f64::from(ctx.taste.mixes.contains(&s.id))
            + 0.2 * (s.plays.unwrap_or_default() as f64 / 20.).min(1.);
        add(Some(affinity), 0.20);
        let freshness = if s.external() && s.plays.is_none() {
            0.5
        } else {
            1. / (1. + s.plays.unwrap_or_default() as f64)
        };
        add(Some(freshness), 0.05);
        let mut value = sum / total;
        if let Some(artist) = s.artist() {
            if Some(artist) == previous.artist() {
                value -= 0.30
            }
            if history
                .iter()
                .filter(|e| e.song.artist() == Some(artist))
                .count()
                >= 2
            {
                value -= 0.25
            }
        }
        if s.album_id.is_some() && history.iter().any(|e| e.song.album_id == s.album_id) {
            value -= 0.12
        }

        (tier, value)
    };
    let mut ranked: Vec<_> = songs
        .into_iter()
        .map(|s| (rank(s), s))
        .filter(|((tier, _), _)| matches!(selection, Selection::Next) || *tier == 2)
        .collect();
    let mut result = vec![];
    let limit = match selection {
        Selection::Next => 1,
        Selection::Preview => 25,
    };
    for _ in 0..limit {
        let compare = |&i: &usize, &j: &usize| {
            let (a, x) = ranked[i];
            let (b, y) = ranked[j];
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then_with(|| y.id.cmp(&x.id))
        };
        let Some(best) = (0..ranked.len()).max_by(compare) else {
            break;
        };
        let (tier, score) = ranked[best].0;
        let index = (0..ranked.len())
            .filter(|&i| {
                let (rank, song) = ranked[i];
                song.library() && rank.0 == tier && rank.1 + 0.02 >= score
            })
            .max_by(compare)
            .unwrap_or(best);
        result.push(ranked.swap_remove(index).1.clone());
    }
    result
}
