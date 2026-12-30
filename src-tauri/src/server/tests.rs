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
        "scrobble.view"
            if q["id"] == "s&1"
                && q["time"] == "1700000000123"
                && q["submission"] == "true"
                && !q.contains_key("account") =>
        {
            json!({})
        }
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
    assert_eq!(server.ping().await.unwrap_err().to_string(), AUTH);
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

#[tokio::test]
async fn scrobble_preserves_offline_play_time_and_reports_rejections() {
    let server = local().await;
    let play = json!({"id":"s&1","time":1700000000123_i64,"account":"local"});
    server.api("scrobble", play).await.unwrap();
    assert!(matches!(
        server
            .api("scrobble", json!({"id":"missing","time":1}))
            .await,
        Err(ServerError::MissingTrack)
    ));
    for invalid in [json!({"id":"s&1","time":-1}), json!({"time":1})] {
        assert!(server.api("scrobble", invalid).await.is_err());
    }
}
