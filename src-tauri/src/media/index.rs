use super::*;
use std::collections::HashSet;

#[derive(Default, PartialEq)]
pub(crate) struct Index {
    pub(super) cached: HashSet<[u8; 16]>,
    pub(super) downloaded: HashSet<[u8; 16]>,
}

impl Index {
    pub(super) fn digest(key: &str) -> Option<[u8; 16]> {
        let hex = key.strip_prefix("mp3-")?;
        if hex.len() != 32 {
            return None;
        }
        u128::from_str_radix(hex, 16).ok().map(u128::to_be_bytes)
    }

    fn scan(dir: PathBuf) -> io::Result<HashSet<[u8; 16]>> {
        let mut keys = HashSet::new();
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            if let Some(key) = entry.file_name().to_str().and_then(Self::digest) {
                if entry.file_type()?.is_file() {
                    keys.insert(key);
                }
            }
        }
        Ok(keys)
    }
}

impl Media {
    pub fn changes(&self) -> watch::Receiver<Index> {
        self.0.store.index.subscribe()
    }

    pub async fn reconcile(&self) -> Result<()> {
        let store = &self.0.store;
        let _jobs = store.jobs.lock().await;
        let cache = store.cache.clone();
        let downloads = store.downloads.clone();
        let next = tokio::task::spawn_blocking(move || -> io::Result<Index> {
            Ok(Index {
                cached: Index::scan(cache)?,
                downloaded: Index::scan(downloads)?,
            })
        })
        .await
        .map_err(|error| {
            eprintln!("Media scan worker failed: {error}");
            DISK
        })?
        .map_err(|error| {
            eprintln!("Media scan failed: {error}");
            DISK
        })?;
        store.index.send_if_modified(|index| {
            if *index == next {
                return false;
            }
            *index = next;
            true
        });
        Ok(())
    }

    pub fn status(&self, ids: Vec<String>) -> HashMap<String, &'static str> {
        let index = self.0.store.index.borrow();
        ids.into_iter()
            .filter_map(|id| {
                let key = md5::compute(&id).0;
                let state = if index.downloaded.contains(&key) {
                    "downloaded"
                } else if index.cached.contains(&key) {
                    "cached"
                } else {
                    return None;
                };
                Some((id, state))
            })
            .collect()
    }
}
