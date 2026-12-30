"""Loopback Subsonic fixture for Low-fi. Run with Python 3.10+ and FFmpeg."""

import base64
import hashlib
import hmac
import json
import re
import subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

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
    album = index if index < 8 else 0
    tracks = [8, 0, 9, 10, 11, 12] if album == 0 else [index]
    return dict(
        id=f"s{index}", title=title, artist=artist, artistId=f"r{album}",
        album=CATALOG[album][0], albumId=f"a{album}", track=tracks.index(index) + 1,
        coverArt=str(cover), duration=20, year=2025, suffix="mp3", contentType="audio/mpeg",
        bitRate=96, type="music", isDir=False, isVideo=False,
        **({"starred": STAR_TIME} if f"s{index}" in STARRED else {}),
    )


def metadata(method, key, query):
    songs = [song(i) for i in range(len(CATALOG))]
    albums, artists, playlists = [], [], []
    for i, (name, artist, cover) in enumerate(CATALOG[:8]):
        count = 6 if i == 0 else 1
        albums.append(dict(id=f"a{i}", name=name, artist=artist, artistId=f"r{i}",
                           songCount=count, duration=count * 20, coverArt=str(cover), year=2025))
        artists.append(dict(id=f"r{i}", name=artist, albumCount=1, coverArt=str(cover)))
    for i, (name, cover, ids) in enumerate(MIXES):
        playlists.append(dict(
            id=f"p{i}", name=name, owner="demo", coverArt=str(cover),
            duration=len(ids) * 20, songCount=len(ids),
            comment=f"nb1:timeofday:morning:2026-07-28:affinity:{len(ids)}" if i else "",
        ))
    tracks = [s for s in songs if s["id"] != key]
    if method == "ping":
        return {}
    if method == "getOpenSubsonicExtensions":
        return {"openSubsonicExtensions": [{"name": n, "versions": [1]}
                                           for n in ("sonicSimilarity", "songLyrics")]}
    if method == "getStarred2":
        return {"starred2": {"song": [s for s in songs if s["id"] in STARRED]}}
    if method == "getPlaylists":
        return {"playlists": {"playlist": playlists}}
    if method == "getAlbumList2":
        return {"albumList2": {"album": albums[:4] if query.get("type") == "recent" else albums}}
    if method == "getArtists":
        return {"artists": {"index": [{"name": "All", "artist": artists}]}}
    if method == "getRandomSongs":
        return {"randomSongs": {"song": songs}}
    if method == "getSimilarSongs2":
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
            print(method, key if re.fullmatch(r"s[0-9]{1,2}", key) else "", flush=True)
            try:
                if method in ("stream", "download") and key in self.server.ids:
                    return self.send_body("audio/mpeg", self.server.tone)
                if method == "getCoverArt":
                    return self.send_body("image/jpeg", self.server.art[key])
                data.update(metadata(method, key, q))
            except (KeyError, StopIteration):
                data.update(status="failed", error={"code": 70})
        self.send_body("application/json", json.dumps({"subsonic-response": data}).encode())

    do_HEAD = do_GET


if __name__ == "__main__":
    mockup = Path(__file__).resolve().parents[1] / "docs/design/mockups.html"
    art = re.findall(r"\.p(\d+)\{background-image:url\(data:image/jpeg;base64,([A-Za-z0-9+/=]+)", mockup.read_text())
    with ThreadingHTTPServer(("127.0.0.1", 4853), Fixture) as server:
        server.art = {key: base64.b64decode(raw) for key, raw in art}
        server.ids = {f"s{i}" for i in range(len(CATALOG))}
        server.tone = subprocess.check_output([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=20",
            "-af", "volume=0.1", "-codec:a", "libmp3lame", "-b:a", "96k", "-f", "mp3", "-",
        ])
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
