//! Subsonic adapter. Only approved endpoint names and resource parameters cross IPC.
//! Request URLs contain authentication tokens and must never be logged.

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
}

struct Features {
    navidrome: bool,
    extensions: Vec<String>,
}

const INVALID: &str = "Check your Subsonic server address.";
const AUTH: &str = "Check your username and password.";
const CONNECTION: &str = "Cannot reach the music server. Check your connection.";
const RESPONSE: &str = "The server returned an invalid Subsonic response.";

impl Server {
    pub fn new(base: &str, username: &str, password: &str) -> Result<Self, String> {
        let mut base = Url::parse(base.trim()).map_err(|_| INVALID)?;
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
            .map_err(|_| "Cannot start the network client.")?;
        Ok(Self {
            base,
            client,
            username: username.trim().to_owned(),
            password: password.into(),
            features: Arc::default(),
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

    pub fn cover(&self, id: &str) -> RequestBuilder {
        self.request("getCoverArt")
            .query(&[("id", id), ("size", "512")])
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let mut response = self
            .request(method)
            .query(&params)
            .timeout(Duration::from_secs(18))
            .send()
            .await
            .map_err(|_| CONNECTION)?;
        match response.status().as_u16() {
            200 => {}
            401 | 403 => return Err(AUTH.into()),
            300..=399 | 404 => return Err(INVALID.into()),
            _ => return Err("The music server is unavailable. Try again later.".into()),
        }

        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| CONNECTION)? {
            if data.len() + chunk.len() > 32 * 1024 * 1024 {
                return Err("This collection is too large to open.".into());
            }
            data.extend_from_slice(&chunk);
        }
        let mut body: Value = serde_json::from_slice(&data).map_err(|_| RESPONSE)?;
        let result = body.get_mut("subsonic-response").ok_or(RESPONSE)?.take();
        match result["status"].as_str() {
            Some("ok") => Ok(result),
            Some("failed") => Err(match result["error"]["code"].as_u64() {
                Some(40) => AUTH,
                Some(41) => "This server does not support token authentication.",
                Some(50) => "Your account cannot access this item.",
                Some(70) => "This item is no longer available.",
                _ => "The server could not complete this request.",
            }
            .into()),
            _ => Err(RESPONSE.into()),
        }
    }

    pub async fn ping(&self) -> Result<Value, String> {
        self.call("ping", json!({})).await
    }

    async fn features(&self) -> Result<&Features, String> {
        self.features
            .get_or_try_init(|| async {
                let response = match self.call("getOpenSubsonicExtensions", json!({})).await {
                    Ok(data) => data,
                    Err(error) if error == CONNECTION => return Err(error),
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

    async fn home(&self) -> Result<Value, String> {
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
        let mut failure = CONNECTION.to_owned();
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
                Err(error) => failure = error,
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
            return Err(failure);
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

    async fn artist(&self, id: &str, name: &str) -> Result<Value, String> {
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

    async fn album(&self, id: &str) -> Result<Value, String> {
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

    async fn mix(&self, id: &str, artist: Option<&str>) -> Result<Value, String> {
        let features = self.features().await?;
        if features
            .extensions
            .iter()
            .any(|name| name == "sonicSimilarity")
        {
            if let Ok(data) = self
                .call("getSonicSimilarTracks", json!({"id":id,"count":25}))
                .await
            {
                let songs: Vec<_> = data["sonicMatch"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| item.get("entry"))
                    .filter(|song| song["id"].as_str().is_some_and(|s| s != id))
                    .collect();
                if !songs.is_empty() {
                    return Ok(json!({"songs":songs}));
                }
            }
        }
        let seed = if features.navidrome {
            id
        } else {
            artist.ok_or("Choose a song with an artist to start radio.")?
        };
        let data = self
            .call("getSimilarSongs2", json!({"id":seed,"count":25}))
            .await?;
        let songs: Vec<_> = data["similarSongs2"]["song"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|song| song["id"].as_str().is_some_and(|s| s != id))
            .collect();
        Ok(json!({"songs":songs}))
    }

    async fn lyrics(&self, id: &str, params: &Value) -> Result<Value, String> {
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

    pub async fn api(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = || {
            params["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("Select an item first.")
        };
        match method {
            "home" => self.home().await,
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
                    .ok_or("Missing album list")?;
                match &mut list["album"] {
                    Value::Null => Ok(json!([])),
                    Value::Array(items)
                        if items
                            .iter()
                            .all(|album| album["id"].is_string() && album["name"].is_string()) =>
                    {
                        Ok(Value::Array(std::mem::take(items)))
                    }
                    _ => Err("Invalid album list".into()),
                }
            }
            "artist" => {
                self.artist(id()?, params["name"].as_str().unwrap_or_default())
                    .await
            }
            "getAlbum" => self.album(id()?).await,
            "mix" => {
                self.mix(id()?, params["artistId"].as_str().filter(|s| !s.is_empty()))
                    .await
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
mod tests {
    use super::*;
    use axum::{
        extract::{Path, Query},
        routing::get,
        Json, Router,
    };
    use std::collections::HashMap;

    async fn fixture(
        Path(path): Path<String>,
        Query(q): Query<HashMap<String, String>>,
    ) -> Json<Value> {
        let expected = format!("{:x}", md5::compute(format!("secret{}", q["s"])));
        if q["u"] != "sam & pat" || q["t"] != expected || q.contains_key("p") {
            return Json(
                json!({"subsonic-response":{"status":"failed","error":{"code":40,"message":"secret"}}}),
            );
        }
        let mut data = match path.as_str() {
            "ping.view" => json!({}),
            "getOpenSubsonicExtensions.view" => json!({"openSubsonicExtensions":[
                {"name":"sonicSimilarity","versions":[1]},
                {"name":"songLyrics","versions":[1,2]}
            ]}),
            "getArtists.view" => json!({"artists":{"index":[
                {"name":"L","artist":[{"id":"r0","name":"Lumi"}]},
                {"name":"N","artist":[{"id":"r1","name":"North Parade"}]}
            ]}}),
            "getArtist.view" => {
                json!({"artist":{"id": q["id"], "name":"Lumi","album":[{"id":"a0","name":"Slow Motion"}]}})
            }
            "getArtistInfo2.view" if q["id"] == "r0" => {
                json!({"artistInfo2":{"biography":"From the coast."}})
            }
            "getTopSongs.view" if q["artist"] == "Lumi" && q["id"] == "r0" => {
                json!({"topSongs":{"song":[{"id":"s0","title":"Slow Motion"}]}})
            }
            "getAlbum.view" => json!({"album":{"id":q["id"],"year":2025,"song":[{"id":"s0"}]}}),
            "getAlbumInfo2.view" if q["id"] == "a0" => json!({"albumInfo":{"notes":"Debut album"}}),
            "getStarred2.view" => json!({"starred2":{"song":[{"id":"s"}]}}),
            "getPlaylists.view" => json!({"playlists":{}}),
            "getAlbumList2.view" if q["type"] == "alphabeticalByName" => {
                json!({"albumList2":{"album":[{"id":q["offset"],"name":q["size"]}]}})
            }
            "getAlbumList2.view" => json!({"albumList2":{"album":[{"id":q["type"]}]}}),
            "getSonicSimilarTracks.view" if q["id"] == "s" => {
                json!({"sonicMatch":[{"entry":{"id":"s"}},{"entry":{"id":"r"}}]})
            }
            "getSimilarSongs2.view" => json!({"similarSongs2":{"song":[{"id":"fallback"}]}}),
            "getLyricsBySongId.view" => {
                json!({"lyricsList":{"structuredLyrics":[{"synced":true,"line":[{"start":1200,"value":"sample"}]}]}})
            }
            "search3.view" => {
                json!({"searchResult3":{"artist":[{"id":"r0","name":"Lumi"}],"song":[{"title":q["query"]}]}})
            }
            _ => return Json(json!({"subsonic-response":{"status":"failed","error":{"code":70}}})),
        };
        data["status"] = json!("ok");
        data["type"] = json!("navidrome");
        Json(json!({"subsonic-response":data}))
    }

    async fn local() -> Server {
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/music/", tcp.local_addr().unwrap());
        let router = Router::new().route("/music/rest/{method}", get(fixture));
        tokio::spawn(async move { axum::serve(tcp, router).await.unwrap() });
        Server::new(&base, "sam & pat", "secret").unwrap()
    }

    #[tokio::test]
    async fn auth_and_resource_urls() {
        let mut server = local().await;
        server.ping().await.unwrap();
        let stream = server.stream("a&b", 0).build().unwrap();
        let cover = server.cover("c").build().unwrap();
        assert_eq!(stream.url().path(), "/music/rest/stream.view");
        assert_eq!(cover.url().path(), "/music/rest/getCoverArt.view");
        assert!(stream
            .url()
            .query_pairs()
            .any(|(k, v)| k == "id" && v == "a&b"));
        assert!(!stream.url().as_str().contains("secret"));
        assert_ne!(
            stream.url().query_pairs().find(|(k, _)| k == "s"),
            cover.url().query_pairs().find(|(k, _)| k == "s")
        );
        server.password = "wrong".into();
        assert_eq!(server.ping().await.unwrap_err(), AUTH);
    }

    #[tokio::test]
    async fn partial_home_and_sonic_fallback() {
        let server = local().await;
        let home = server.api("home", json!({})).await.unwrap();
        assert_eq!(home["favorites"][0]["id"], "s");
        assert_eq!(home["albums"][0]["id"], "newest");
        let page = server
            .api("libraryAlbums", json!({"offset":500}))
            .await
            .unwrap();
        assert_eq!(page, json!([{"id":"500","name":"500"}]));
        assert_eq!(home["recent"][0]["id"], "recent");
        assert_eq!(home["playlists"], json!([]));
        assert!(home.get("songs").is_none());
        for (seed, expected) in [("s", "r"), ("unanalysed", "fallback")] {
            let mix = server.api("mix", json!({"id":seed})).await.unwrap();
            assert_eq!(mix, json!({"songs":[{"id":expected}]}));
        }
    }

    #[tokio::test]
    async fn artists_and_albums_survive_missing_enrichment() {
        let server = local().await;
        let home = server.api("home", json!({})).await.unwrap();
        assert_eq!(home["artists"][0]["name"], "Lumi");
        assert_eq!(home["artists"][1]["name"], "North Parade");
        let search = server
            .api("search3", json!({"query":"Lumi"}))
            .await
            .unwrap();
        assert_eq!(search["searchResult3"]["artist"][0]["id"], "r0");
        let artist = server
            .api("artist", json!({"id":"r0","name":"Lumi"}))
            .await
            .unwrap();
        assert_eq!(artist["artist"]["album"][0]["id"], "a0");
        assert_eq!(artist["biography"], "From the coast.");
        assert_eq!(artist["songs"][0]["id"], "s0");
        let album = server.api("getAlbum", json!({"id":"a0"})).await.unwrap();
        assert_eq!(album["album"]["notes"], "Debut album");
        assert_eq!(album["album"]["year"], 2025);

        let other = server
            .api("artist", json!({"id":"r1","name":"North Parade"}))
            .await
            .unwrap();
        assert_eq!(other["artist"]["id"], "r1");
        assert!(other.get("biography").is_none());
        assert_eq!(other["songs"], json!([]));
        let other = server.api("getAlbum", json!({"id":"a1"})).await.unwrap();
        assert!(other["album"].get("notes").is_none());
        assert_eq!(other["album"]["song"][0]["id"], "s0");
    }

    #[tokio::test]
    async fn searches_encode_reserved_characters_and_preserve_lyric_timing() {
        let server = local().await;
        let query = "Björk / +?&t=ignored";
        let data = server
            .api("search3", json!({"query":query,"u":"other"}))
            .await
            .unwrap();
        assert_eq!(data["searchResult3"]["song"][0]["title"], query);
        let lyrics = server.api("lyrics", json!({"id":"s"})).await.unwrap();
        assert_eq!(lyrics["structuredLyrics"][0]["line"][0]["start"], 1200);
        assert!(server.api("getAlbum", json!({})).await.is_err());
        assert!(server.api("unknown", json!({})).await.is_err());
    }
}
