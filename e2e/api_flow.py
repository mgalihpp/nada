#!/usr/bin/env python3
"""Alur API Nada dari ujung ke ujung, pakai stdlib Python saja.

Butuh backend yang jalan (REGISTRATION=open) dan ffmpeg di PATH. Data contoh dari
scripts/seed-dev.sh dipakai sebagai pengguna kedua untuk cek izin.

    NADA_URL=http://localhost:3000 python3 e2e/api_flow.py
"""
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import uuid

BASE = os.environ.get("NADA_URL", "http://localhost:3000").rstrip("/")
API = BASE + "/api/v1"
OTHER_LOGIN = os.environ.get("NADA_OTHER_LOGIN", "nada_seed")
OTHER_PASSWORD = os.environ.get("NADA_OTHER_PASSWORD", "nada-seed-2026")
FORMATS = {"mp3": "audio/mpeg", "m4a": "audio/mp4", "flac": "audio/flac", "wav": "audio/wav", "ogg": "audio/ogg"}

results = []


def req(method, path, token=None, body=None, raw=None, ctype=None, headers=None, full=False):
    url = path if path.startswith("http") else API + path
    h = {"x-requested-with": "nada"}
    data = None
    if token:
        h["Authorization"] = "Bearer " + token
    if body is not None:
        data = json.dumps(body).encode()
        h["Content-Type"] = "application/json"
    if raw is not None:
        data = raw
        h["Content-Type"] = ctype
    if headers:
        h.update(headers)
    r = urllib.request.Request(url, data=data, method=method, headers=h)
    try:
        with urllib.request.urlopen(r) as resp:
            b, code, hd = resp.read(), resp.status, dict(resp.headers)
    except urllib.error.HTTPError as e:
        b, code, hd = e.read(), e.code, dict(e.headers)
    if full:
        return code, b, hd
    try:
        return code, (json.loads(b) if b else None)
    except ValueError:
        return code, b


def check(name, ok, info=""):
    results.append((name, ok))
    print(("OK   " if ok else "GAGAL ") + name + ("" if ok else "  -> " + str(info)[:300]))


def make_audio(folder):
    for ext in FORMATS:
        subprocess.run(
            ["ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=440:duration=20",
             "-metadata", f"title=Tes {ext}", "-metadata", "artist=Artis E2E", os.path.join(folder, f"tes.{ext}")],
            check=True,
        )
    with open(os.path.join(folder, "palsu.mp3"), "wb") as f:
        f.write(os.urandom(200_000))


def upload(tok, path, mime, title):
    data = open(path, "rb").read()
    c, s = req("POST", "/uploads", tok, body={"filename": os.path.basename(path), "size_bytes": len(data), "mime": mime})
    if c >= 400:
        return {"status": "rejected", "code": c}
    uid = s["id"]
    c, _ = req("PUT", f"/uploads/{uid}/file", tok, raw=data, ctype=mime)
    if c >= 400:
        return {"status": "rejected", "code": c}
    c, _ = req("POST", f"/uploads/{uid}/complete", tok,
               body={"title": title, "artist": "Artis E2E", "album": "Album E2E", "visibility": "private", "rights_confirmed": False})
    if c >= 400:
        return {"status": "rejected", "code": c}
    for _ in range(120):
        c, st = req("GET", f"/uploads/{uid}", tok)
        if st.get("status") in ("ready", "failed"):
            return st
        time.sleep(1)
    return st


def main():
    user = "e2e" + uuid.uuid4().hex[:6]
    password = "rahasia-e2e-" + uuid.uuid4().hex[:8]
    c, r = req("POST", "/auth/register", body={"email": user + "@nada.test", "username": user, "password": password, "display_name": "E2E"})
    check("daftar akun", c in (200, 201), (c, r))
    c, r = req("POST", "/auth/login", body={"login": user, "password": password})
    tok = r.get("access_token") if isinstance(r, dict) else None
    check("masuk", c == 200 and bool(tok), (c, r))
    if not tok:
        return
    c, r = req("GET", "/me", tok)
    check("baca profil sendiri", c == 200, (c, r))
    c, r = req("POST", "/playlists", None, body={"title": "x"})
    check("tulis tanpa login ditolak 401", c == 401, c)

    ids = {}
    with tempfile.TemporaryDirectory() as folder:
        make_audio(folder)
        for ext, mime in FORMATS.items():
            st = upload(tok, os.path.join(folder, f"tes.{ext}"), mime, f"Tes {ext}")
            check(f"upload {ext} sampai siap", st.get("status") == "ready", st)
            if st.get("status") == "ready":
                ids[ext] = st["track_id"]
        st = upload(tok, os.path.join(folder, "palsu.mp3"), "audio/mpeg", "Palsu")
        check("file palsu (bukan audio) ditolak", st.get("status") in ("rejected", "failed"), st)
    if not ids:
        return
    order = list(ids.values())
    t = order[0]

    c, pb = req("GET", f"/tracks/{t}/playback", tok)
    check("ambil URL putar", c == 200 and "url" in pb, (c, pb))
    murl = pb["url"] if pb["url"].startswith("http") else BASE + pb["url"]
    c, b, hd = req("GET", murl, headers={"Range": "bytes=1000-1999"}, full=True)
    check("seek: HTTP Range dapat 206", c == 206 and len(b) == 1000, (c, len(b), hd.get("Content-Range")))
    c, _, _ = req("GET", murl.replace("sig=", "sig=x"), full=True)
    check("URL media yang dirusak ditolak", c in (401, 403), c)
    c, w = req("GET", f"/tracks/{t}/waveform", tok)
    check("waveform tersedia", c == 200, c)

    c, r = req("PUT", f"/me/likes/{t}", tok)
    check("like lagu", c < 300, (c, r))
    c, r = req("GET", "/me/likes", tok)
    check("lagu muncul di Lagu disukai", c == 200 and t in json.dumps(r), (c, r))
    c, r = req("DELETE", f"/me/likes/{t}", tok)
    check("batal like", c < 300, (c, r))

    c, p = req("POST", "/playlists", tok, body={"title": "Playlist E2E", "track_ids": order[:3]})
    check("buat playlist berisi 3 lagu", c in (200, 201), (c, p))
    pid = p["id"]
    c, r = req("POST", f"/playlists/{pid}/tracks", tok, body={"track_ids": order[3:]})
    check("tambah lagu ke playlist", c < 300, (c, r))
    c, r = req("PATCH", f"/playlists/{pid}/tracks/reorder", tok, body={"track_id": order[-1], "after": None})
    check("urutkan lagu di playlist", c < 300, (c, r))
    c, pl = req("GET", f"/playlists/{pid}", tok)
    s = json.dumps(pl)
    check("urutan baru tersimpan", c == 200 and s.find(order[-1]) < s.find(order[0]), c)
    c, r = req("PATCH", f"/playlists/{pid}", tok, body={"title": "Playlist E2E Ganti"})
    check("ubah judul playlist", c < 300, (c, r))

    c, r = req("GET", "/search?q=Tes&type=all", tok)
    check("cari lagu sendiri", c == 200 and "Tes mp3" in json.dumps(r), c)
    c, r = req("GET", "/search?q=artis%20e2&type=all", tok)
    check("cari sebagian kata", c == 200 and "Artis E2E" in json.dumps(r), c)
    c, r = req("GET", "/home", tok)
    check("Beranda", c == 200, c)
    c, r = req("POST", "/events", tok, body={"events": [{"track_id": t, "event": "start", "position_ms": 0, "source": "search"}]})
    check("kirim event putar", c < 300, (c, r))
    c, r = req("GET", "/me/history", tok)
    check("lagu masuk riwayat putar", c == 200 and t in json.dumps(r), c)
    c, r = req("GET", "/me/recommendations?limit=5", tok)
    check("rekomendasi", c == 200, c)

    c, r = req("POST", "/auth/login", body={"login": OTHER_LOGIN, "password": OTHER_PASSWORD})
    tok2 = r.get("access_token") if isinstance(r, dict) else None
    check(f"masuk sebagai {OTHER_LOGIN} (dari seed-dev.sh)", bool(tok2), (c, r))
    if tok2:
        c, _ = req("DELETE", f"/tracks/{t}", tok2)
        check("orang lain nggak bisa hapus lagu kita", c in (403, 404), c)
        c, _ = req("DELETE", f"/playlists/{pid}", tok2)
        check("orang lain nggak bisa hapus playlist kita", c in (403, 404), c)
        c, _ = req("GET", f"/tracks/{t}/playback", tok2)
        check("lagu pribadi nggak bisa diputar orang lain", c in (403, 404), c)

    c, r = req("DELETE", f"/playlists/{pid}", tok)
    check("hapus playlist sendiri", c < 300, (c, r))
    c, r = req("DELETE", f"/tracks/{order[-1]}", tok)
    check("hapus lagu sendiri", c < 300, (c, r))
    c, r = req("POST", "/auth/logout", tok, body={})
    check("keluar", c < 300, (c, r))


if __name__ == "__main__":
    main()
    passed = sum(1 for _, ok in results if ok)
    print(f"\n{passed}/{len(results)} lolos")
    sys.exit(0 if results and passed == len(results) else 1)
