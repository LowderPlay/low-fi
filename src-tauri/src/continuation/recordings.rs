use super::Song;
use serde_json::Value;
use std::collections::HashMap;

impl Song {
    fn mbid(&self) -> Option<&str> {
        self.extra
            .get("musicBrainzId")?
            .as_str()
            .map(str::trim)
            .filter(|id| !id.is_empty())
    }
    fn identifiers(&self) -> impl Iterator<Item = String> + '_ {
        let codes = self
            .extra
            .get("isrc")
            .into_iter()
            .flat_map(|value| match value {
                Value::Array(values) => values.as_slice(),
                _ => std::slice::from_ref(value),
            })
            .filter_map(Value::as_str)
            .map(|code| code.trim().replace('-', "").to_ascii_uppercase())
            .filter(|code| {
                code.len() == 12
                    && code.bytes().all(|c| c.is_ascii_alphanumeric())
                    && code[5..].bytes().all(|c| c.is_ascii_digit())
            })
            .map(|code| format!("isrc:{code}"));
        self.mbid()
            .map(|id| format!("mbid:{}", id.to_ascii_lowercase()))
            .into_iter()
            .chain(codes)
    }
    fn compatible(&self, other: &Song) -> bool {
        if self
            .mbid()
            .zip(other.mbid())
            .is_some_and(|(a, b)| !a.eq_ignore_ascii_case(b))
        {
            return false;
        }
        let duration = |song: &Song| song.extra.get("duration")?.as_f64().filter(|n| *n > 0.);
        if !duration(self)
            .zip(duration(other))
            .is_some_and(|(a, b)| (a - b).abs() <= 2.)
        {
            return false;
        }
        let version = |song: &Song| {
            let title = song.title.to_lowercase();
            [
                "live",
                "remix",
                "mix",
                "acoustic",
                "edit",
                "instrumental",
                "demo",
                "remaster",
                "remastered",
                "studio",
                "rework",
                "version",
            ]
            .iter()
            .any(|tag| {
                title
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == *tag)
            })
            .then_some(title)
        };
        version(self) == version(other)
    }
}

// Compare every member to avoid joining conflicting versions through a sparse result.
#[derive(Default)]
pub struct Recordings<'a> {
    groups: Vec<Vec<&'a Song>>,
    index: HashMap<String, Vec<usize>>,
    ids: HashMap<&'a str, usize>,
}

impl<'a> Recordings<'a> {
    pub fn add(&mut self, song: &'a Song) {
        if song.origin.is_none() || self.ids.contains_key(song.id.as_str()) {
            return;
        }
        let keys: Vec<_> = song.identifiers().collect();
        if keys.is_empty() {
            return;
        }
        let mut matches = keys
            .iter()
            .filter_map(|key| self.index.get(key))
            .flatten()
            .copied()
            .filter(|&i| self.groups[i].iter().all(|other| song.compatible(other)));
        let group = match matches.next() {
            Some(i) if matches.all(|j| j == i) => i,
            _ => {
                self.groups.push(vec![]);
                self.groups.len() - 1
            }
        };
        self.groups[group].push(song);
        self.ids.insert(&song.id, group);
        for key in keys {
            let ids = self.index.entry(key).or_default();
            if !ids.contains(&group) {
                ids.push(group)
            }
        }
    }

    pub fn key<'b>(&'b self, id: &'b str) -> &'b str {
        self.ids
            .get(id)
            .map_or(id, |&i| self.groups[i][0].id.as_str())
    }
}
