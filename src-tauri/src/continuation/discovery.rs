use super::{engine::Matches, Song};
use crate::server::Server;
use futures_util::{stream, StreamExt};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tokio::time::{timeout, Duration};

pub async fn neighbors(server: &Server, song: &Song) -> Matches {
    match timeout(
        Duration::from_secs(3),
        server.matches(&song.id, song.artist_id.as_deref()),
    )
    .await
    {
        Ok(Ok(list)) => list
            .into_iter()
            .enumerate()
            .filter_map(|(i, (value, score))| {
                let track = serde_json::from_value::<Song>(value).ok()?;
                track
                    .valid()
                    .then(|| (track, score.unwrap_or(1. - i.min(24) as f64 / 25.)))
            })
            .collect(),
        Ok(Err(err)) => {
            eprintln!("WARN similar tracks: {err}");
            vec![]
        }
        Err(_) => {
            eprintln!("WARN similar tracks timed out");
            vec![]
        }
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
