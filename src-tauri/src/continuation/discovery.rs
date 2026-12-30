use super::{
    engine::{Evidence, Matches},
    Song,
};
use crate::server::Server;
use futures_util::{stream, StreamExt};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tokio::time::{timeout, Duration};

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Source {
    Standard,
    Sonic,
    Radio,
}

#[derive(Default, Clone)]
pub struct Cache(HashMap<(String, Source), Matches>);

impl Cache {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn for_seeds(&self, seeds: &[Song]) -> Self {
        Self(
            self.0
                .iter()
                .filter(|((id, _), _)| seeds.iter().any(|s| s.id == *id))
                .map(|(key, list)| (key.clone(), list.clone()))
                .collect(),
        )
    }
    pub fn merge(&mut self, other: Self) {
        self.0.extend(other.0)
    }
    pub fn retain(&mut self, seeds: &[Song]) {
        self.0
            .retain(|(id, _), _| seeds.iter().any(|seed| seed.id == *id));
    }

    pub async fn lookup(
        &mut self,
        server: &Server,
        seeds: &[Song],
        adaptive: bool,
        urgent: bool,
        blocked: &HashSet<String>,
    ) -> super::Neighbors {
        use tokio::time::{timeout_at, Instant};
        let deadline = Instant::now() + Duration::from_secs(3);
        let features = match timeout_at(deadline, server.features()).await {
            Ok(Ok(features)) => features,
            Ok(Err(err)) => {
                eprintln!("WARN discovery capabilities: {err}");
                return HashMap::new();
            }
            Err(_) => {
                eprintln!("WARN discovery capabilities timed out");
                return HashMap::new();
            }
        };
        let mixed = adaptive && features.octo();
        let mut jobs = vec![];
        let mut keys = vec![];
        for (i, song) in seeds.iter().enumerate() {
            let sources: &[_] = if !mixed {
                &[Source::Standard]
            } else if song.external() || !features.sonic() {
                &[Source::Radio]
            } else if i == 0 || self.0.contains_key(&(song.id.clone(), Source::Radio)) {
                &[Source::Sonic, Source::Radio]
            } else {
                &[Source::Sonic]
            };
            for &source in sources {
                let key = (song.id.clone(), source);
                if !self.0.contains_key(&key) {
                    jobs.push((song.clone(), source))
                }
                keys.push(key);
            }
        }
        let mut pending = stream::iter(jobs.into_iter().map(|(song, source)| async move {
            let artist = song.artist_id.as_deref();
            let result = match source {
                Source::Standard => server.matches(&song.id, artist).await,
                Source::Sonic => server.sonic(&song.id).await,
                Source::Radio => server.radio(&song.id, artist).await,
            };
            ((song.id.clone(), source), result)
        }))
        .buffer_unordered(2);
        let usable = |list: &Matches| list.iter().any(|(s, _)| !blocked.contains(&s.id));
        let mut until = deadline;
        if urgent && mixed && keys.iter().filter_map(|key| self.0.get(key)).any(usable) {
            until = deadline.min(Instant::now() + Duration::from_millis(100))
        }
        loop {
            let (key, result) = match timeout_at(until, pending.next()).await {
                Ok(Some(item)) => item,
                Ok(None) => break,
                Err(_) => {
                    if until == deadline {
                        eprintln!("WARN similar tracks timed out")
                    }
                    break;
                }
            };
            let rows = match result {
                Ok(rows) => rows,
                Err(err) => {
                    eprintln!("WARN similar tracks: {err}");
                    continue;
                }
            };
            let list: Matches = rows
                .into_iter()
                .enumerate()
                .filter_map(|(i, (value, score))| {
                    let song = serde_json::from_value::<Song>(value).ok()?;
                    let evidence = if key.1 == Source::Radio {
                        Evidence::Radio(i)
                    } else {
                        score.map_or(Evidence::Position(i), Evidence::Sonic)
                    };
                    song.valid().then_some((song, evidence))
                })
                .collect();
            if urgent && mixed && usable(&list) {
                until = until.min(Instant::now() + Duration::from_millis(100))
            }
            if mixed || !list.is_empty() {
                self.0.insert(key, list);
            }
        }
        let mut neighbors = super::Neighbors::new();
        for key in keys {
            if let Some(list) = self.0.get(&key) {
                neighbors.entry(key.0).or_default().extend(list.clone());
            }
        }
        neighbors
    }
}
pub async fn random(server: &Server) -> Vec<Song> {
    match timeout(
        Duration::from_secs(2),
        server.api("getRandomSongs", json!({})),
    )
    .await
    {
        Ok(Ok(value)) => value["randomSongs"]["song"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .filter(Song::valid)
            .collect(),
        Ok(Err(err)) => {
            eprintln!("WARN random tracks: {err}");
            vec![]
        }
        Err(_) => {
            eprintln!("WARN random tracks timed out");
            vec![]
        }
    }
}

fn marker<'a>(list: &'a Value, user: &str) -> Option<&'a str> {
    if list["owner"].as_str() != Some(user) {
        return None;
    }
    list["comment"].as_str()?.lines().find(|line| {
        let parts: Vec<_> = line.split(':').collect();
        let ["nb1", kind, slot, date, mode, count] = parts.as_slice() else {
            return false;
        };
        let token = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        };
        let valid_date = matches!(date.split('-').collect::<Vec<_>>().as_slice(),[y,m,d]
            if y.len()==4 && m.len()==2 && d.len()==2 && y.parse::<u16>().is_ok()
            && matches!(m.parse::<u8>(),Ok(1..=12)) && matches!(d.parse::<u8>(),Ok(1..=31)));
        token(kind)
            && token(slot)
            && valid_date
            && token(mode)
            && count.parse::<u32>().is_ok_and(|n| n > 0)
    })
}

pub type Playlists = HashMap<String, HashSet<String>>;
pub async fn playlists(server: Server, lists: Vec<Value>, mut cached: Playlists) -> Playlists {
    let owned = lists
        .iter()
        .filter_map(|list| {
            let marker = marker(list, server.username())?;
            let id = list["id"].as_str()?;
            Some((format!("{id}/{marker}/{}", list["changed"]), id.to_owned()))
        })
        .collect::<Vec<_>>();
    stream::iter(owned.into_iter().map(|(key, id)| {
        let cached = cached.remove(&key);
        let server = server.clone();
        async move {
            if let Some(ids) = cached {
                return Some((key, ids));
            }
            let response = match server.api("getPlaylist", json!({"id":id})).await {
                Ok(value) => value,
                Err(err) => {
                    eprintln!("WARN playlist affinity: {err}");
                    return None;
                }
            };
            let list = &response["playlist"];
            marker(list, server.username())?;
            let ids = list["entry"]
                .as_array()?
                .iter()
                .filter_map(|s| s["id"].as_str().map(String::from))
                .collect();
            Some((key, ids))
        }
    }))
    .buffer_unordered(2)
    .filter_map(std::future::ready)
    .collect()
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_owned_complete_markers_supply_affinity() {
        let mut list = json!({"owner":"me","comment":"Custom title\nnb1:timeofday:morning:2026-07-28:affinity:30"});
        assert!(marker(&list, "me").is_some());
        assert!(marker(&list, "other").is_none());
        for bad in [
            "nb1:bad",
            "nb1:timeofday:morning:2026-77-28:affinity:30",
            "nb1:timeofday:morning:2026-07-28:affinity:",
        ] {
            list["comment"] = json!(bad);
            assert!(marker(&list, "me").is_none());
        }
    }
}
