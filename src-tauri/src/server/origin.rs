use serde_json::{json, Value};

fn provider(id: &str) -> Option<&str> {
    let (name, key) = id.strip_prefix("ext-")?.split_once("-song-")?;
    (!name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !key.trim().is_empty())
    .then_some(name)
}

pub(super) fn normalize(song: &mut Value, octo: bool) {
    let Some(fields) = song.as_object_mut() else {
        return;
    };
    fields.remove("origin");
    if !octo {
        return;
    }
    let source = fields.get("id").and_then(Value::as_str).and_then(provider);
    let external = fields
        .get("isExternal")
        .map_or(source.is_some(), |flag| flag == true);
    let origin = if external {
        let label = match source.unwrap_or_default().to_ascii_lowercase().as_str() {
            "youtube" | "youtubemusic" | "ytmusic" | "yt" => Some("YouTube Music"),
            "deezer" => Some("Deezer"),
            "spotify" => Some("Spotify"),
            "tidal" => Some("TIDAL"),
            "soundcloud" => Some("SoundCloud"),
            "qobuz" => Some("Qobuz"),
            _ => None,
        };
        json!({"kind":"external","provider":label})
    } else {
        json!({"kind":"library"})
    };
    fields.insert("origin".into(), origin);
}

pub(super) fn response(value: &mut Value, octo: bool) {
    for path in [
        "/favorites",
        "/songs",
        "/starred2/song",
        "/album/song",
        "/playlist/entry",
        "/randomSongs/song",
        "/similarSongs2/song",
        "/searchResult3/song",
    ] {
        if let Some(songs) = value.pointer_mut(path).and_then(Value::as_array_mut) {
            for song in songs {
                normalize(song, octo);
            }
        }
    }
    if let Some(song) = value.get_mut("song") {
        normalize(song, octo);
    }
    if let Some(matches) = value.get_mut("sonicMatch").and_then(Value::as_array_mut) {
        for item in matches {
            if let Some(song) = item.get_mut("entry") {
                normalize(song, octo);
            }
        }
    }
}
