use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(rename = "playCount", skip_serializing_if = "Option::is_none")]
    pub plays: Option<u64>,
    #[serde(flatten)]
    pub(super) extra: HashMap<String, Value>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Origin {
    Library,
    External { provider: Option<String> },
}

impl Song {
    pub fn external(&self) -> bool {
        matches!(self.origin, Some(Origin::External { .. }))
    }
    pub fn library(&self) -> bool {
        self.origin == Some(Origin::Library)
    }

    pub fn artist(&self) -> Option<&str> {
        self.extra
            .get("artists")
            .and_then(|artists| artists[0]["musicBrainzId"].as_str())
            .filter(|id| !id.is_empty())
            .or(self.artist_id.as_deref())
            .or(self.artist.as_deref())
    }
    pub fn valid(&self) -> bool {
        !self.id.is_empty() && !self.title.is_empty()
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Entry {
    pub key: String,
    pub song: Song,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub autoplay: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suggested: bool,
}
impl Entry {
    pub fn suggestion(song: Song, mix: bool) -> Self {
        Self {
            key: format!("{:032x}", rand::random::<u128>()),
            song,
            autoplay: !mix,
            suggested: true,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Queue {
    pub past: Vec<Entry>,
    pub now: Entry,
    pub next: Vec<Entry>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Value>,
}
impl Queue {
    pub fn validate(&self) -> bool {
        let mut keys = HashSet::new();
        self.past
            .iter()
            .chain([&self.now])
            .chain(&self.next)
            .all(|e| !e.key.is_empty() && keys.insert(&e.key) && e.song.valid())
    }
    pub fn instant(&self) -> bool {
        self.source
            .as_ref()
            .and_then(|v| v["id"].as_str())
            .is_some_and(|id| id.starts_with("instant:"))
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Plan {
    pub queue: Queue,
    pub pages: Vec<String>,
    pub engine: String,
    pub revision: u64,
    pub seconds: f64,
    pub removed: HashSet<String>,
    pub anchor: Option<Song>,
    pub enjoyed: Vec<Song>,
    pub skipped: HashSet<String>,
    pub listens: u32,
    #[serde(skip)]
    pub failed: HashSet<String>,
}
impl Plan {
    pub const RECENT: usize = 3;

    pub fn initial_mix(&self) -> bool {
        self.queue.instant()
            && self.queue.next.is_empty()
            && self.queue.past.is_empty()
            && !self.queue.now.suggested
    }
    pub fn feedback(&mut self, heard: f64, skipped: bool, skip_seconds: u8) {
        let s = &self.queue.now.song;
        if self.failed.contains(&s.id) {
            return;
        }
        if skipped && heard < f64::from(skip_seconds) {
            if self.skipped.len() >= 30 {
                self.skipped.clear()
            }
            self.skipped.insert(s.id.clone());
            if s.origin.is_some() {
                self.enjoyed.retain(|track| track.id != s.id);
            }
            if self.anchor.as_ref().is_some_and(|a| a.id == s.id) {
                self.anchor = None
            }
        } else if heard > 0. {
            self.skipped.remove(&s.id);
            self.enjoyed.push(s.clone());
            // Beyond the recent window, keep only the latest listen of each confirmed origin.
            for i in (0..self.enjoyed.len().saturating_sub(Self::RECENT)).rev() {
                let older = &self.enjoyed[i];
                if older.origin.is_none()
                    || self.enjoyed[i + 1..]
                        .iter()
                        .any(|newer| newer.origin.is_some() && newer.external() == older.external())
                {
                    self.enjoyed.remove(i);
                }
            }
            self.listens = self.listens.saturating_add(1);
        }
    }
    pub fn advance(&mut self, key: &str, heard: f64, skip: bool, skip_seconds: u8) -> bool {
        if self.queue.now.key == key {
            return true;
        }
        if let Some(i) = self.queue.next.iter().position(|e| e.key == key) {
            self.feedback(heard, skip, skip_seconds);
            let next = self.queue.next.remove(i);
            self.queue
                .past
                .push(std::mem::replace(&mut self.queue.now, next));
        } else if let Some(i) = self.queue.past.iter().position(|e| e.key == key) {
            let back = self.queue.past.remove(i);
            self.queue
                .next
                .insert(0, std::mem::replace(&mut self.queue.now, back));
        } else {
            return false;
        }
        if self.queue.now.autoplay {
            self.queue.name = "Autoplay".into();
            self.queue.source = None;
        }
        if skip && super::engine::engine(&self.engine).adaptive {
            self.trim_suggestions()
        }
        self.seconds = 0.;
        self.revision += 1;
        true
    }
    pub fn trim_suggestions(&mut self) {
        let mut committed = true;
        self.queue.next.retain(|e| {
            let keep = committed || !e.suggested;
            committed = false;
            keep
        })
    }
}
