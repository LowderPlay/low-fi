//! Subsonic adapter. Only approved endpoint names and resource parameters cross IPC.
//! Request URLs contain authentication tokens and must never be logged.

mod origin;
use reqwest::{Client, RequestBuilder, Url};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio::sync::OnceCell;

#[derive(Clone)]
pub struct Server {
    base: Url,
    username: String,
    password: Arc<str>,
    client: Client,
    features: Arc<OnceCell<Features>>,
    lookups: Arc<tokio::sync::Semaphore>,
}

pub struct Features {
    navidrome: bool,
    extensions: Vec<String>,
}

impl Features {
    pub fn octo(&self) -> bool {
        self.extensions.iter().any(|name| name == "octoFiesta")
    }
    pub fn sonic(&self) -> bool {
        self.extensions.iter().any(|name| name == "sonicSimilarity")
    }
}

const INVALID: &str = "Check your Subsonic server address.";
const AUTH: &str = "Check your username and password.";
const RESPONSE: &str = "Invalid Subsonic response. Check your server address or try again.";

#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("Cannot reach the music server. Check your connection.")]
    Connection(#[source] reqwest::Error),
    #[error("Cannot start the network client. Restart Low-fi.")]
    Client(#[source] reqwest::Error),
    #[error("{INVALID}")]
    Address(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("{RESPONSE}")]
    Decode(#[from] serde_json::Error),
    #[error("This track is no longer available.")]
    MissingTrack,
    #[error("{0}")]
    Message(&'static str),
}

impl From<&'static str> for ServerError {
    fn from(message: &'static str) -> Self {
        Self::Message(message)
    }
}

impl ServerError {
    fn connection(error: reqwest::Error) -> Self {
        Self::Connection(error.without_url())
    }
}

impl Server {
    pub fn new(base: &str, username: &str, password: &str) -> Result<Self, ServerError> {
        let mut base =
            Url::parse(base.trim()).map_err(|error| ServerError::Address(error.into()))?;
        if !matches!(base.scheme(), "http" | "https")
            || !base.has_host()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(INVALID.into());
        }
        if username.trim().is_empty() || password.is_empty() {
            return Err(AUTH.into());
        }
        if base.path().trim_end_matches('/').ends_with("/rest") {
            base.path_segments_mut()
                .map_err(|_| INVALID)?
                .pop_if_empty();
        } else {
            base.path_segments_mut()
                .map_err(|_| INVALID)?
                .pop_if_empty()
                .push("rest");
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .read_timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(ServerError::Client)?;
        Ok(Self {
            base,
            client,
            username: username.trim().to_owned(),
            password: password.into(),
            features: Arc::default(),
            lookups: Arc::new(tokio::sync::Semaphore::new(2)),
        })
    }

    fn request(&self, method: &str) -> RequestBuilder {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("validated HTTP URL")
            .push(&format!("{method}.view"));
        let salt = format!("{:032x}", rand::random::<u128>());
        // Subsonic token authentication requires MD5(password + salt).
        let mut digest = md5::Context::new();
        digest.consume(self.password.as_bytes());
        digest.consume(salt.as_bytes());
        let token = format!("{:x}", digest.finalize());
        self.client.get(url).query(&[
            ("u", self.username.as_str()),
            ("t", &token),
            ("s", &salt),
            ("v", "1.16.1"),
            ("c", "Low-fi"),
            ("f", "json"),
        ])
    }

    pub fn stream(&self, id: &str, bitrate: u64) -> RequestBuilder {
        let request = self
            .request("stream")
            .query(&[("id", id), ("format", "mp3")]);
        if bitrate == 0 {
            request
        } else {
            request.query(&[("maxBitRate", bitrate)])
        }
    }

    pub async fn now_playing(&self, id: &str) -> Result<(), ServerError> {
        self.call("scrobble", json!({"id":id, "submission":false}))
            .await?;
        Ok(())
    }

    pub fn cover(&self, id: &str) -> RequestBuilder {
        self.request("getCoverArt")
            .query(&[("id", id), ("size", "512")])
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value, ServerError> {
        let mut response = self
            .request(method)
            .query(&params)
            .timeout(Duration::from_secs(18))
            .send()
            .await
            .map_err(ServerError::connection)?;
        match response.status().as_u16() {
            200 => {}
            401 | 403 => return Err(AUTH.into()),
            300..=399 | 404 => return Err(INVALID.into()),
            _ => return Err("The music server is unavailable. Try again later.".into()),
        }

        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(ServerError::connection)? {
            if data.len() + chunk.len() > 32 * 1024 * 1024 {
                return Err("This collection is too large to open.".into());
            }
            data.extend_from_slice(&chunk);
        }
        let mut body: Value = serde_json::from_slice(&data)?;
        let result = body.get_mut("subsonic-response").ok_or(RESPONSE)?.take();
        match result["status"].as_str() {
            Some("ok") => Ok(result),
            Some("failed") => Err(match result["error"]["code"].as_u64() {
                Some(40) => AUTH,
                Some(41) => "This server does not support token authentication.",
                Some(50) => "Your account cannot access this item.",
                Some(70) if method == "scrobble" => return Err(ServerError::MissingTrack),
                Some(70) => "This item is no longer available.",
                _ => "The server could not complete this request.",
            }
            .into()),
            _ => Err(RESPONSE.into()),
        }
    }

    pub async fn ping(&self) -> Result<Value, ServerError> {
        self.call("ping", json!({})).await
    }

    pub async fn features(&self) -> Result<&Features, ServerError> {
        self.features
            .get_or_try_init(|| async {
                let response = match self.call("getOpenSubsonicExtensions", json!({})).await {
                    Ok(data) => data,
                    Err(error @ ServerError::Connection(_)) => return Err(error),
                    Err(_) => self.ping().await?,
                };
                let extensions = response["openSubsonicExtensions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|item| {
                        item["versions"]
                            .as_array()
                            .is_some_and(|v| v.contains(&json!(1)))
                    })
                    .filter_map(|item| item["name"].as_str().map(str::to_owned))
                    .collect();
                Ok(Features {
                    navidrome: response["type"]
                        .as_str()
                        .is_some_and(|name| name.eq_ignore_ascii_case("navidrome")),
                    extensions,
                })
            })
            .await
    }

    async fn home(&self) -> Result<Value, ServerError> {
        let (stars, lists, newest, recent, songs, artists, features) = tokio::join!(
            self.call("getStarred2", json!({})),
            self.call("getPlaylists", json!({})),
            self.call("getAlbumList2", json!({"type":"newest","size":30})),
            self.call("getAlbumList2", json!({"type":"recent","size":15})),
            self.call("getRandomSongs", json!({"size":30})),
            self.call("getArtists", json!({})),
            self.features()
        );
        let mut home = json!({});
        let mut failure = None;
        // An omitted key leaves the previous local snapshot intact on partial failure.
        for (key, result, path) in [
            ("favorites", stars, "/starred2/song"),
            ("playlists", lists, "/playlists/playlist"),
            ("albums", newest, "/albumList2/album"),
            ("recent", recent, "/albumList2/album"),
            ("songs", songs, "/randomSongs/song"),
        ] {
            match result {
                Ok(mut data) => {
                    home[key] = data
                        .pointer_mut(path)
                        .filter(|v| v.is_array())
                        .map(Value::take)
                        .unwrap_or_else(|| json!([]))
                }
                Err(error) => failure = Some(error),
            }
        }
        if let Ok(mut data) = artists {
            let mut index = vec![];
            if let Some(groups) = data
                .pointer_mut("/artists/index")
                .and_then(Value::as_array_mut)
            {
                for group in groups {
                    if let Some(artists) = group.get_mut("artist").and_then(Value::as_array_mut) {
                        index.append(artists);
                    }
                }
            }
            index.retain(|a| a["id"].is_string() && a["name"].is_string());
            home["artists"] = Value::Array(index);
        }
        if home == json!({}) {
            return Err(failure.expect("each successful request adds a home key"));
        }
        if let Ok(features) = features {
            home["extensions"] = json!(features.extensions);
            home["navidrome"] = json!(features.navidrome);
        }
        Ok(home)
    }

    // Artist and album enrichment can depend on third-party lookups. Keep the
    // main collection usable when those lookups stall or are unsupported.
    async fn optional(&self, method: &str, params: Value) -> Option<Value> {
        tokio::time::timeout(Duration::from_secs(3), self.call(method, params))
            .await
            .ok()?
            .ok()
    }

    async fn artist(&self, id: &str, name: &str) -> Result<Value, ServerError> {
        // Older servers use the artist name, topSongsByArtistId servers prefer id.
        let (detail, info, top) = tokio::join!(
            self.call("getArtist", json!({"id": id})),
            self.optional("getArtistInfo2", json!({"id": id, "count": 0})),
            self.optional(
                "getTopSongs",
                json!({"id": id, "artist": name, "count": 10})
            ),
        );
        let mut detail = detail?;
        let mut artist = detail
            .get_mut("artist")
            .filter(|a| a["id"] == id && a["name"].is_string())
            .ok_or(RESPONSE)?
            .take();
        if !artist["album"].is_array() {
            artist["album"] = json!([]);
        }
        let mut result = json!({});
        result["artist"] = artist;
        let mut top = top.unwrap_or_default();
        result["songs"] = top
            .pointer_mut("/topSongs/song")
            .filter(|s| s.is_array())
            .map(Value::take)
            .unwrap_or_else(|| json!([]));
        if let Some(bio) = info
            .as_ref()
            .and_then(|v| v["artistInfo2"]["biography"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            result["biography"] = json!(bio);
        }
        Ok(result)
    }

    async fn album(&self, id: &str) -> Result<Value, ServerError> {
        let (detail, info) = tokio::join!(
            self.call("getAlbum", json!({"id": id})),
            self.optional("getAlbumInfo2", json!({"id": id})),
        );
        let mut detail = detail?;
        let album = detail
            .get_mut("album")
            .filter(|a| a["id"] == id)
            .ok_or(RESPONSE)?;
        if let Some(info) = info {
            for field in ["notes", "musicBrainzId"] {
                if let Some(value) = info["albumInfo"][field]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && album[field].as_str().is_none_or(str::is_empty))
                {
                    album[field] = json!(value);
                }
            }
        }
        Ok(detail)
    }

    pub async fn matches(
        &self,
        id: &str,
        artist: Option<&str>,
    ) -> Result<Vec<(Value, Option<f64>)>, ServerError> {
        let features = self.features().await?;
        if features.sonic() {
            match self.sonic(id).await {
                Ok(songs) if !songs.is_empty() => return Ok(songs),
                Err(err) => eprintln!("WARN sonic matches: {err}"),
                _ => {}
            }
        }
        self.radio(id, artist).await
    }

    pub async fn sonic(&self, id: &str) -> Result<Vec<(Value, Option<f64>)>, ServerError> {
        let _permit = self.lookups.acquire().await.expect("open semaphore");
        let mut data = self
            .call("getSonicSimilarTracks", json!({"id":id,"count":25}))
            .await?;
        origin::response(&mut data, self.features().await?.octo());
        Ok(data["sonicMatch"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let song = item.get("entry")?;
                (song["id"].as_str()? != id).then(|| {
                    (
                        song.clone(),
                        item["similarity"]
                            .as_f64()
                            .filter(|n| (0.0..=1.0).contains(n)),
                    )
                })
            })
            .collect())
    }

    pub async fn radio(
        &self,
        id: &str,
        artist: Option<&str>,
    ) -> Result<Vec<(Value, Option<f64>)>, ServerError> {
        let features = self.features().await?;
        let seed = if features.navidrome || features.octo() {
            id
        } else {
            artist.ok_or("Choose a song with an artist to start radio.")?
        };
        let _permit = self.lookups.acquire().await.expect("open semaphore");
        let mut data = self
            .call("getSimilarSongs2", json!({"id":seed,"count":25}))
            .await?;
        origin::response(&mut data, features.octo());
        Ok(data["similarSongs2"]["song"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|song| song["id"].as_str().is_some_and(|s| s != id))
            .map(|s| (s.clone(), None))
            .collect())
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    async fn lyrics(&self, id: &str, params: &Value) -> Result<Value, ServerError> {
        let features = self.features().await?;
        if features.extensions.iter().any(|name| name == "songLyrics") {
            let data = self.call("getLyricsBySongId", json!({"id":id})).await?;
            if data["lyricsList"]["structuredLyrics"].is_array() {
                return Ok(data["lyricsList"].clone());
            }
        }
        if let (Some(artist), Some(title)) = (params["artist"].as_str(), params["title"].as_str()) {
            let data = self
                .call("getLyrics", json!({"artist":artist,"title":title}))
                .await?;
            let lyrics = &data["lyrics"];
            if [("title", title), ("artist", artist)]
                .iter()
                .any(|(field, expected)| {
                    lyrics[*field].as_str().is_some_and(|actual| {
                        !actual.trim().is_empty()
                            && !actual.trim().eq_ignore_ascii_case(expected.trim())
                    })
                })
            {
                return Ok(json!({"structuredLyrics":[]}));
            }
            if let Some(text) = lyrics["value"].as_str().filter(|s| !s.trim().is_empty()) {
                let lines: Vec<_> = text.lines().map(|line| json!({"value":line})).collect();
                return Ok(
                    json!({"structuredLyrics":[{"synced":false,"lang":"und","line":lines}]}),
                );
            }
        }
        Ok(json!({"structuredLyrics":[]}))
    }

    pub async fn api(&self, method: &str, params: Value) -> Result<Value, ServerError> {
        let mut result = self.request_api(method, params).await?;
        if matches!(
            method,
            "home"
                | "getStarred2"
                | "getAlbum"
                | "getPlaylist"
                | "artist"
                | "getSong"
                | "getRandomSongs"
                | "search3"
                | "getSimilarSongs2"
                | "getSonicSimilarTracks"
        ) {
            let octo = match self.features().await {
                Ok(features) => features.octo(),
                Err(err) => {
                    eprintln!("WARN track origin: {err}");
                    false
                }
            };
            origin::response(&mut result, octo);
        }
        Ok(result)
    }

    async fn request_api(&self, method: &str, params: Value) -> Result<Value, ServerError> {
        let id = || {
            params["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("Select an item first.")
        };
        match method {
            "home" => self.home().await,
            "scrobble" => {
                let time = params["time"]
                    .as_i64()
                    .filter(|t| *t > 0)
                    .ok_or("Invalid play time.")?;
                self.call(
                    "scrobble",
                    json!({"id":id()?, "time":time, "submission":true}),
                )
                .await
            }
            "libraryAlbums" => {
                let offset = params["offset"].as_u64().unwrap_or_default();
                let mut data = self
                    .call(
                        "getAlbumList2",
                        json!({"type":"alphabeticalByName","size":500,"offset":offset}),
                    )
                    .await?;
                let list = data
                    .get_mut("albumList2")
                    .filter(|list| list.is_object())
                    .ok_or(RESPONSE)?;
                match &mut list["album"] {
                    Value::Null => Ok(json!([])),
                    Value::Array(items)
                        if items
                            .iter()
                            .all(|album| album["id"].is_string() && album["name"].is_string()) =>
                    {
                        Ok(Value::Array(std::mem::take(items)))
                    }
                    _ => Err(RESPONSE.into()),
                }
            }
            "artist" => {
                self.artist(id()?, params["name"].as_str().unwrap_or_default())
                    .await
            }
            "getAlbum" => self.album(id()?).await,
            "mix" => {
                let songs: Vec<_> = self
                    .matches(id()?, params["artistId"].as_str().filter(|s| !s.is_empty()))
                    .await?
                    .into_iter()
                    .map(|(song, _)| song)
                    .collect();
                Ok(json!({"songs":songs}))
            }
            "lyrics" => self.lyrics(id()?, &params).await,
            "ping"
            | "getStarred2"
            | "getPlaylists"
            | "getOpenSubsonicExtensions"
            | "getArtists" => self.call(method, json!({})).await,
            "getPlaylist" | "getSong" | "getArtist" | "star" | "unstar" | "getLyricsBySongId" => {
                self.call(method, json!({"id":id()?})).await
            }
            "getSimilarSongs2" | "getSonicSimilarTracks" => {
                self.call(method, json!({"id":id()?,"count":25})).await
            }
            "getRandomSongs" => self.call(method, json!({"size":30})).await,
            "search3" => {
                let query = params["query"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or("Enter a search term.")?;
                self.call(
                    method,
                    json!({"query":query,"songCount":50,"albumCount":30,"artistCount":15}),
                )
                .await
            }
            _ => Err("Unknown music request.".into()),
        }
    }
}

#[cfg(test)]
mod tests;
