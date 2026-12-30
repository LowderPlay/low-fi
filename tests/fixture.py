"""Loopback Subsonic fixture for Low-fi. Run with Python 3.10+ and FFmpeg."""

import base64
import hashlib
import hmac
import json
import re
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

OCTO = "--octo" in sys.argv
DURATION = 1 if "--fast" in sys.argv else 20
CATALOG = [
    ("Slow Motion", "Lumi", 15),
    ("All That Remains", "North Parade", 6),
    ("Neon Hours", "Yori", 12),
    ("Second Nature", "June Wilder", 14),
    ("In Transit", "Mesa", 5),
    ("Falling Up", "Tala", 4),
    ("Morning Tide", "Caspian Blue", 11),
    ("Last Light", "Common Room", 1),
    *[(name, "Lumi", 15) for name in (
        "Window Seat", "Sunday Light", "Almost Home", "Everything We Left Behind", "Out of Frame"
    )],
    ("High Water", "Lumi", 11),
    ("Shoreline", "Lumi", 11),
]
# Album name, artist index, cover, year, genre and ordered track indices.
ALBUMS = [
    ("Slow Motion", 0, 15, 2025, "Dream pop", [8, 0, 9, 10, 11, 12]),
    *[(CATALOG[i][0], i, CATALOG[i][2], 2025, "Indie", [i]) for i in range(1, 8)],
    ("High Water", 0, 11, 2023, "Ambient", [13, 14]),
]
MIXES = [
    ("Roadside", 5, [4, 1, 6, 2, 3, 7, 0, 5]),
    ("Rediscover", 1, [7, 3, 5, 0, 2, 1]),
    ("Daily Mix", 11, [7, 0, 1, 3, 2, 4, 6]),
    ("Soft Focus", 15, [3, 5, 0, 6]),
    ("After Dark", 4, [1, 2, 5, 4]),
]
LINES = [
    "We caught the blue between the trees",
    "Each window held a different sky",
    "The road went quiet for a while",
    "You drew a sun across the glass",
    "We let the morning pass us by",
]
STARRED = {"s0", "s1", "s2", "s3"}
STAR_TIME = "2026-07-28T08:30:00Z"


def song(index):
    title, artist, cover = CATALOG[index]
    album = next(i for i, record in enumerate(ALBUMS) if index in record[-1])
    name, artist_index, _, year, genre, tracks = ALBUMS[album]
    return dict(
        id=f"s{index}", title=title, artist=artist, artistId=f"r{artist_index}",
        album=name, albumId=f"a{album}", track=tracks.index(index) + 1,
        **({} if index == 0 else {"coverArt": "missing" if index == 1 else str(cover)}),
        duration=DURATION, year=year, genre=genre, suffix="mp3", contentType="audio/mpeg",
        bitRate=96, type="music", isDir=False, isVideo=False,
        **({"starred": STAR_TIME} if f"s{index}" in STARRED else {}),
    )


def metadata(method, key, query):
    songs = [song(i) for i in range(len(CATALOG))]
    if OCTO:
        songs[8]["isrc"] = ["ZZABC2600001"]
        songs.extend([
            dict(songs[8], id="ext-ytmusic-song-window-seat", isExternal=True),
            dict(songs[1], id="ext-ytmusic-song-night-drive", title="Night Drive Through the Mountains Under the December Moon", isExternal=True),
            dict(songs[8], id="ext-other-song-window-live", title="Window Seat (Live)"),
        ])
    albums, artists, playlists = [], [], []
    for i, (name, artist_id, cover, year, genre, ids) in enumerate(ALBUMS):
        albums.append(dict(id=f"a{i}", name=name, artist=CATALOG[artist_id][1], artistId=f"r{artist_id}",
                           songCount=len(ids), duration=len(ids) * DURATION, coverArt=str(cover),
                           genre=genre, year=year, created=f"2025-01-{i+1:02}T00:00:00Z"))
    for i, (_, artist, cover) in enumerate(CATALOG[:8]):
        count = sum(a["artistId"] == f"r{i}" for a in albums)
        artists.append(dict(id=f"r{i}", name=artist, albumCount=count, coverArt=str(cover)))
    if "--large" in sys.argv:
        for i in range(1, 126):
            artists.append(dict(id=f"extra{i}", name=f"Test Artist {i:03}", albumCount=1))
            albums.append(dict(id=f"extra-album{i}", name=f"Test Album {i:03}", artistId=f"extra{i}",
                               artist=f"Test Artist {i:03}", songCount=1, year=2020))
    for i, (name, cover, ids) in enumerate(MIXES):
        playlists.append(dict(
            id=f"p{i}", name=name, owner="other" if i == 1 else "demo", coverArt=str(cover),
            duration=len(ids) * DURATION, songCount=len(ids),
            comment=f"nb1:timeofday:morning:2026-07-28:affinity:{len(ids)}" if i else "",
        ))
    tracks = [s for s in songs if s["id"] != key]
    if method == "scrobble" and query.get("submission") == "false" and "time" not in query:
        return {}
    if method == "scrobble" and query.get("submission") == "true" and int(query["time"]) > 0:
        return {}
    if method == "ping":
        return {}
    if method == "getOpenSubsonicExtensions":
        return {"openSubsonicExtensions": [{"name": n, "versions": [1]}
                                           for n in ("sonicSimilarity", "songLyrics", "topSongsByArtistId") + (("octoFiesta",) if OCTO else ())]}
    if method == "getStarred2":
        return {"starred2": {"song": [s for s in songs if s["id"] in STARRED]}}
    if method == "getPlaylists":
        return {"playlists": {"playlist": playlists}}
    if method == "getAlbumList2":
        if query.get("type") == "alphabeticalByName":
            offset = int(query.get("offset",0))
            return {"albumList2":{"album":sorted(albums,key=lambda a:a["name"])[offset:offset+int(query["size"])]}}
        return {"albumList2": {"album": albums[:4] if query.get("type") == "recent" else albums}}
    if method == "getArtists":
        return {"artists": {"index": [{"name": "All", "artist": artists}]}}
    if method == "getRandomSongs":
        return {"randomSongs": {"song": songs}}
    if method == "getSimilarSongs2":
        if OCTO:
            external = [s for s in tracks if s["id"].startswith("ext-")]
            return {"similarSongs2": {"song": external if key.startswith("ext-") else external + tracks[:3]}}
        return {"similarSongs2": {"song": tracks[:6]}}
    if method == "getSonicSimilarTracks":
        return {"sonicMatch": [{"entry": s, "similarity": 0.95 - i * 0.05}
                               for i, s in enumerate(tracks[:6])]}
    if method == "search3":
        term = query.get("query", "").casefold()
        return {"searchResult3": {
            "album": [a for a in albums if term in (a["artist"] + " " + a["name"]).casefold()],
            "artist": [a for a in artists if term in a["name"].casefold()],
            "song": [s for s in songs if term in (s["artist"] + " " + s["title"]).casefold()],
        }}
    if method == "getArtistInfo2":
        if key == "r0":
            return {"artistInfo2": {"biography": (
                "Lumi records dream pop and ambient music in a converted boathouse. "
                "After the instrumental High Water, the songwriter brought close harmonies "
                "and field recordings into the six songs on Slow Motion."
            )}}
        return {"artistInfo2": {}}
    if method == "getTopSongs":
        ranked = [songs[i] for i in [0, 13, 9, 8, 10, 11, 12, 14]] if key == "r0" else songs
        entries = [s for s in ranked if (s["artistId"] == key if key else s["artist"] == query.get("artist"))]
        return {"topSongs": {"song": entries[:int(query.get("count", "50"))]}}
    if method == "getAlbumInfo2":
        notes = {
            "a0": ("A collection of six songs written on train journeys through the coast mountains. "
                   "Lumi recorded the first demos on a pocket recorder and kept the sound of the "
                   "carriage doors closing at the end of Window Seat. The rest of the album was "
                   "recorded at home over the following winter."),
            "a8": "A pair of instrumental sketches with recordings from the shoreline.",
        }
        return {"albumInfo": {"notes": notes[key]} if key in notes else {}}
    if method == "getAlbum":
        album = next(a for a in albums if a["id"] == key)
        entries = sorted((s for s in songs if s["albumId"] == key), key=lambda s: s["track"])
        return {"album": dict(album, song=entries)}
    if method == "getArtist":
        artist = next(a for a in artists if a["id"] == key)
        return {"artist": dict(artist, album=[a for a in albums if a["artistId"] == key])}
    if method == "getPlaylist":
        i = next(i for i, p in enumerate(playlists) if p["id"] == key)
        return {"playlist": dict(playlists[i], entry=[songs[n] for n in MIXES[i][2]])}
    if method == "getSong":
        return {"song": next(s for s in songs if s["id"] == key)}
    if method in ("star", "unstar"):
        (STARRED.add if method == "star" else STARRED.discard)(key)
        return {}
    if method == "getLyricsBySongId":
        timed = key != "s1"
        lines = [dict(value=line, **({"start": i * 4000} if timed else {}))
                 for i, line in enumerate(LINES)]
        return {"lyricsList": {"structuredLyrics": [dict(synced=timed, lang="eng", line=lines)]}}
    if method == "getLyrics":
        return {"lyrics": {"value": "\n".join(LINES)}}
    raise StopIteration


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *_):
        # BaseHTTPRequestHandler normally prints the URL, including authentication.
        pass

    def send_body(self, mime, body):
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def do_GET(self):
        url = urlsplit(self.path)
        match = re.fullmatch(r"/rest/([a-zA-Z0-9]+)(?:\.view)?", url.path)
        if not match:
            return self.send_error(404)
        method = match[1]
        q = {k: v[0] for k, v in parse_qs(url.query).items()}
        key = q.get("id", "")
        salt = q.get("s", "")
        expected = hashlib.md5(("demo" + salt).encode()).hexdigest().encode()
        ok = q.get("u") == "demo" and salt and hmac.compare_digest(expected, q.get("t", "").encode())
        data = dict(status="ok", type="navidrome", openSubsonic=True, version="1.16.1", serverVersion="fixture")
        if not ok:
            data.update(status="failed", error={"code": 40})
        else:
            label = "nowPlaying" if method == "scrobble" and q.get("submission") == "false" else method
            if method == "getCoverArt" and key == "missing":
                print("getCoverArt missing", flush=True)
            else:
                print(label, key if re.fullmatch(r"s[0-9]{1,2}", key) else "", flush=True)
            try:
                if method in ("stream", "download") and key in self.server.ids:
                    print("kbps", int(q.get("maxBitRate", "0")), flush=True)
                    return self.send_body("audio/mpeg", self.server.tone)
                if method == "getCoverArt":
                    return self.send_body("image/jpeg", self.server.art[key])
                data.update(metadata(method, key, q))
            except (KeyError, StopIteration):
                data.update(status="failed", error={"code": 70})
        self.send_body("application/json", json.dumps({"subsonic-response": data}).encode())

    do_HEAD = do_GET


if __name__ == "__main__":
    if "--fast" in sys.argv:
        MIXES[0] = ("Roadside", 5, list(range(len(CATALOG))) * 3)
    mockup = Path(__file__).resolve().parents[1] / "docs/design/mockups.html"
    art = re.findall(r"\.p(\d+)\{background-image:url\(data:image/jpeg;base64,([A-Za-z0-9+/=]+)", mockup.read_text())
    with ThreadingHTTPServer(("127.0.0.1", 4853), Fixture) as server:
        server.art = {key: base64.b64decode(raw) for key, raw in art}
        server.ids = {f"s{i}" for i in range(len(CATALOG))}
        if OCTO:
            server.ids.update(s["id"] for s in metadata("getRandomSongs", "", {})["randomSongs"]["song"])
        server.tone = subprocess.check_output([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"sine=frequency=440:duration={DURATION}",
            "-af", "volume=0.1", "-codec:a", "libmp3lame", "-b:a", "96k", "-f", "mp3", "-",
        ])
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
