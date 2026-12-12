#!/usr/bin/env python3
"""Imports a batch of Creative Commons songs from the Internet Archive into a running Nada server.

Usage (on the VPS, next to the backend):
    NADA_LOGIN=katalog NADA_PASSWORD=... python3 import-catalog.py batch-01.tsv

For every row of the TSV it downloads the MP3 and cover from archive.org, uploads them through
the public API (create upload, send file, send cover, complete), waits for the worker to finish
and then sets the artist picture. Songs already listed in the state file are skipped, so a run
that died halfway can simply be started again.

Environment:
    NADA_API       API base, default http://127.0.0.1:3100/api/v1
    NADA_LOGIN     username or email of the uploading account
    NADA_PASSWORD  its password
    NADA_STATE     state file, default imported.txt in the current folder

Needs Python 3.9+ and ffmpeg (to read cover art embedded in an MP3). Standard library only.
"""

import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

API = os.environ.get("NADA_API", "http://127.0.0.1:3100/api/v1").rstrip("/")
STATE = os.environ.get("NADA_STATE", "imported.txt")
USER_AGENT = "nada-catalog-import/1.0"
COLUMNS = ["title", "artist", "album", "category", "ia_item", "audio_file", "cover_file", "artist_photo", "license"]


def log(msg):
    print(msg, flush=True)


def fetch(url, tries=4):
    """GET a remote file with retries; archive.org is slow now and then."""
    for attempt in range(1, tries + 1):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=180) as res:
                return res.read()
        except (urllib.error.URLError, TimeoutError) as e:
            if attempt == tries:
                raise
            log(f"   unduh gagal ({e}), coba lagi")
            time.sleep(5 * attempt)


def ia_url(item, name):
    return f"https://archive.org/download/{item}/{urllib.parse.quote(name)}"


def api(method, path, token=None, body=None, raw=None, content_type=None):
    headers = {}
    data = None
    if token:
        headers["Authorization"] = f"Bearer {token}"
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    elif raw is not None:
        data = raw
        headers["Content-Type"] = content_type or "application/octet-stream"
    req = urllib.request.Request(API + path, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=600) as res:
            text = res.read().decode()
            return json.loads(text) if text else {}
    except urllib.error.HTTPError as e:
        raise SystemExit(f"{method} {path} -> {e.code} {e.read().decode()[:300]}")


def image_type(data):
    return "image/png" if data[:8] == b"\x89PNG\r\n\x1a\n" else "image/jpeg"


def embedded_cover(mp3_path):
    """Cover art stored inside the MP3, or None."""
    out = mp3_path + ".cover.jpg"
    result = subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-y", "-i", mp3_path, "-an", "-frames:v", "1", out],
        capture_output=True,
    )
    if result.returncode != 0 or not os.path.exists(out) or os.path.getsize(out) == 0:
        return None
    with open(out, "rb") as f:
        return f.read()


def read_batch(path):
    rows = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            cells = line.split("\t")
            if len(cells) != len(COLUMNS):
                raise SystemExit(f"baris salah ({len(cells)} kolom): {line}")
            rows.append(dict(zip(COLUMNS, cells)))
    return rows


def wait_ready(token, upload_id, title):
    for _ in range(900):
        status = api("GET", f"/uploads/{upload_id}", token)
        if status["status"] == "ready":
            return status
        if status["status"] == "failed":
            raise SystemExit(f"{title} gagal diproses: {status.get('fail_reason')}")
        time.sleep(2)
    raise SystemExit(f"{title} belum selesai diproses setelah 30 menit")


def main():
    if len(sys.argv) != 2:
        raise SystemExit("pakai: import-catalog.py <batch.tsv>")
    login, password = os.environ.get("NADA_LOGIN"), os.environ.get("NADA_PASSWORD")
    if not login or not password:
        raise SystemExit("isi NADA_LOGIN dan NADA_PASSWORD")

    rows = read_batch(sys.argv[1])
    done = set()
    if os.path.exists(STATE):
        with open(STATE, encoding="utf-8") as f:
            done = {line.rstrip("\n") for line in f}

    token = api("POST", "/auth/login", body={"login": login, "password": password})["access_token"]
    artists_done = set()
    work = tempfile.mkdtemp(prefix="nada-import-")

    for i, row in enumerate(rows, 1):
        key = f"{row['artist']} - {row['title']}"
        if key in done:
            log(f"[{i}/{len(rows)}] lewati, sudah ada: {key}")
            continue
        log(f"[{i}/{len(rows)}] {key}")

        audio = fetch(ia_url(row["ia_item"], row["audio_file"]))
        mp3_path = os.path.join(work, f"{i}.mp3")
        with open(mp3_path, "wb") as f:
            f.write(audio)

        photo = fetch(row["artist_photo"]) if row["artist_photo"] != "-" else None
        if row["cover_file"] != "-":
            cover = fetch(ia_url(row["ia_item"], row["cover_file"]))
        else:
            cover = embedded_cover(mp3_path) or photo

        # The access token lives 15 minutes; a fresh one per song keeps long runs alive.
        token = api("POST", "/auth/login", body={"login": login, "password": password})["access_token"]
        session = api("POST", "/uploads", token, {"filename": row["audio_file"], "size_bytes": len(audio), "mime": "audio/mpeg"})
        upload_id = session["id"]
        api("PUT", f"/uploads/{upload_id}/file", token, raw=audio, content_type="audio/mpeg")
        if cover:
            api("PUT", f"/uploads/{upload_id}/cover", token, raw=cover, content_type=image_type(cover))
        api("POST", f"/uploads/{upload_id}/complete", token, {
            "title": row["title"],
            "artist": row["artist"],
            "album": row["album"],
            "category": row["category"],
            "visibility": "public",
            "rights_confirmed": True,
        })
        status = wait_ready(token, upload_id, row["title"])
        track = status["track"]
        log(f"   siap: {track['duration_ms'] // 1000} detik, sampul {'ada' if track.get('cover') else 'TIDAK ADA'}")

        artist_id = track["artist"]["id"]
        picture = photo or cover
        if artist_id not in artists_done and picture:
            api("PUT", f"/artists/{artist_id}/image", token, raw=picture, content_type=image_type(picture))
            artists_done.add(artist_id)
            log(f"   foto artis {row['artist']} dipasang ({'foto' if photo else 'sampul'})")

        with open(STATE, "a", encoding="utf-8") as f:
            f.write(key + "\n")
        os.remove(mp3_path)

    log("selesai")


if __name__ == "__main__":
    main()
