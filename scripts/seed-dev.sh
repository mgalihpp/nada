#!/usr/bin/env bash
# Fills a running Nada backend with dev data through the public API: three users, 24 short
# generated songs (some with embedded cover art, two with LRC lyrics), playlists, likes,
# follows and play events, so Beranda, charts, categories and search have something to show.
#
# Usage: scripts/seed-dev.sh [base-url]        (default http://localhost:3000)
# Needs bash, curl and ffmpeg. psql is optional: when present the weekly chart view is
# refreshed at the end so "Paling sering diputar" fills immediately instead of within the hour.
#
# Idempotent: when the marker user (nada_seed) already has uploads, it does nothing.
# Accounts are read from and appended to data/dev-accounts.txt as "email username password".

set -euo pipefail

BASE="${1:-http://localhost:3000}"
API="$BASE/api/v1"
DB_URL="${DATABASE_URL:-postgres://nada@localhost:5433/nada}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ACCOUNTS="$ROOT/data/dev-accounts.txt"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
PASSWORD="nada-seed-2026"

mkdir -p "$ROOT/data"
touch "$ACCOUNTS"
cd "$WORK"

log() { printf '%s\n' "$*" >&2; }
die() { log "seed-dev: $*"; exit 1; }

# First string value of "key" in a JSON document on stdin.
json_str() { grep -o "\"$1\":\"[^\"]*\"" | head -1 | sed "s/^\"$1\":\"//; s/\"\$//"; }

# curl wrapper: prints the body, fails loudly on HTTP errors.
call() {
  local method="$1" path="$2" token="${3:-}" body="${4:-}"
  local args=(-sS -X "$method" -w '\n%{http_code}' "$API$path")
  [[ -n "$token" ]] && args+=(-H "Authorization: Bearer $token")
  [[ -n "$body" ]] && args+=(-H 'Content-Type: application/json' --data-binary "$body")
  local out code
  out="$(curl "${args[@]}")"
  code="${out##*$'\n'}"
  out="${out%$'\n'*}"
  if [[ "$code" -ge 400 ]]; then
    log "$method $path -> $code $out"
    return 1
  fi
  printf '%s' "$out"
}

# ------------------------------------------------------------------ accounts

# username -> "email display name"
declare -A EMAIL=(
  [nada_seed]="seed@nada.test"
  [raka.wibowo]="raka@nada.test"
  [tiara_ayu]="tiara@nada.test"
)
declare -A DISPLAY=(
  [nada_seed]="Sekar"
  [raka.wibowo]="Raka Wibowo"
  [tiara_ayu]="Tiara Ayu"
)
USERS=(nada_seed raka.wibowo tiara_ayu)
declare -A TOKEN

sign_in() {
  local user="$1" pass
  pass="$(awk -v u="$user" '$2 == u { print $3; exit }' "$ACCOUNTS")"
  if [[ -n "$pass" ]]; then
    local res
    res="$(call POST /auth/login "" "{\"login\":\"$user\",\"password\":\"$pass\"}")" || die "login $user failed; fix data/dev-accounts.txt"
    TOKEN[$user]="$(json_str access_token <<<"$res")"
    return
  fi
  local res
  res="$(call POST /auth/register "" "{\"email\":\"${EMAIL[$user]}\",\"username\":\"$user\",\"password\":\"$PASSWORD\",\"display_name\":\"${DISPLAY[$user]}\"}")" \
    || die "register $user failed (rate limit is 3 per 20 minutes per IP)"
  printf '%s %s %s\n' "${EMAIL[$user]}" "$user" "$PASSWORD" >>"$ACCOUNTS"
  TOKEN[$user]="$(json_str access_token <<<"$res")"
  log "registered $user"
}

for u in "${USERS[@]}"; do
  sign_in "$u"
  # Skips the onboarding screen so signing in lands on Beranda.
  call POST /me/onboarded "${TOKEN[$u]}" >/dev/null
done

if ! call GET '/me/uploads?limit=1' "${TOKEN[nada_seed]}" | grep -q '"items":\[\]'; then
  log "nada_seed already has uploads; nothing to do"
  exit 0
fi

# ------------------------------------------------------------------ songs
# title|artist|album|category|visibility|seconds|base Hz|cover source (or -)|lyrics (or -)|uploader
SONGS=(
  "Hujan Kedua|Kala Biru|Senja di Braga|galau|public|14|220|color=c=0x5B3FD0|-|raka.wibowo"
  "Senja di Braga|Kala Biru|Senja di Braga|santai|public|12|247|testsrc2|lrc1|raka.wibowo"
  "Kopi Dingin|Rintik Sendu|Malam Panjang|galau|public|10|196|-|-|raka.wibowo"
  "Malam Panjang|Rintik Sendu|Malam Panjang|galau|public|16|185|mandelbrot|-|raka.wibowo"
  "Langit Jingga|Dimas Arka|Jingga Senja|senang|public|11|330|color=c=0xE0861A|-|raka.wibowo"
  "Di Persimpangan|Dimas Arka|Jingga Senja|indie-lokal|public|13|294|-|-|raka.wibowo"
  "Lari ke Pantai|Orkes Lintas Malam|Pesta Pinggir Kota|olahraga|public|9|392|smptehdbars|-|raka.wibowo"
  "Kota Tanpa Lampu|Pelangi Neon|Neon Selatan|80-an|public|15|262|rgbtestsrc|-|raka.wibowo"
  "Rindu Dalam Saku|Nadia Prameswari|Surat Pendek|galau|public|12|208|color=c=0x2B1B4F|lrc2|tiara_ayu"
  "Pulang Pelan-Pelan|Laut Teduh|Ombak Kecil|santai|public|18|174|-|-|tiara_ayu"
  "Sabtu Tanpa Rencana|Sora dan Senandika|Akhir Pekan|senang|public|10|349|testsrc|-|tiara_ayu"
  "Piringan Nenek|Orkes Melati|Kenangan 1974|70-an|public|17|233|color=c=0xB24A2E|-|tiara_ayu"
  "Dansa di Teras|Orkes Melati|Kenangan 1974|70-an|public|14|277|-|-|tiara_ayu"
  "Kaset Ayah|Pelangi Neon|Neon Selatan|80-an|public|13|311|cellauto=s=640x640|-|tiara_ayu"
  "Tidur Siang|Laut Teduh|Ombak Kecil|tidur|public|20|146|-|-|tiara_ayu"
  "Petikan Pagi|Gitar Serambi|Teras Rumah|akustik|public|11|196|color=c=0x7A5C2E|-|tiara_ayu"
  "Fokus Ngoding|Sinyal Tenang|Mode Kerja|fokus|public|19|165|-|-|nada_seed"
  "Hitung Mundur|Sinyal Tenang|Mode Kerja|fokus|public|12|220|mandelbrot|-|nada_seed"
  "Lari Pagi|Orkes Lintas Malam|Pesta Pinggir Kota|olahraga|public|8|415|color=c=0xC0392B|-|nada_seed"
  "Panggung Kecil|Rumah Kaca|Dari Kamar|indie-lokal|public|13|262|testsrc2|-|nada_seed"
  "Senar Kayu|Gitar Serambi|Teras Rumah|akustik|public|15|185|-|-|nada_seed"
  "Lelap|Laut Teduh|Ombak Kecil|tidur|public|16|130|color=c=0x3B3A6E|-|nada_seed"
  "Draf Pertama|Sekar|Rekaman Kamar|indie-lokal|private|10|294|-|-|nada_seed"
  "Demo Malam|Sekar|Rekaman Kamar|galau|private|9|247|-|-|nada_seed"
)

LRC1='[00:00.50]Senja turun di Braga\n[00:03.00]Lampu kota mulai menyala\n[00:06.00]Kita jalan pelan-pelan\n[00:09.00]Sampai malam datang'
LRC2='[00:00.50]Ada rindu di saku kiri\n[00:03.50]Kubawa ke mana pergi\n[00:07.00]Tak pernah sempat kukirim\n[00:10.00]Tinggal jadi puisi'

make_song() {
  local file="$1" seconds="$2" hz="$3" cover="$4" title="$5" artist="$6"
  local tone="0.25*sin(2*PI*$hz*t)+0.15*sin(2*PI*$hz*1.5*t)*(0.5+0.5*sin(2*PI*1.5*t))+0.08*sin(2*PI*$hz*2*t)"
  local meta=(-metadata "title=$title" -metadata "artist=$artist" -id3v2_version 3)
  if [[ "$cover" == "-" ]]; then
    ffmpeg -loglevel error -y -f lavfi -i "aevalsrc=$tone:s=44100:d=$seconds" -c:a libmp3lame -b:a 128k "${meta[@]}" "$file"
  else
    ffmpeg -loglevel error -y -f lavfi -i "$cover" -frames:v 1 -s 640x640 cover.jpg
    ffmpeg -loglevel error -y -f lavfi -i "aevalsrc=$tone:s=44100:d=$seconds" -i cover.jpg \
      -map 0:a -map 1:v -c:a libmp3lame -b:a 128k -c:v mjpeg -disposition:v attached_pic "${meta[@]}" "$file"
  fi
}

declare -A TRACK_OF   # title -> track id
declare -A ARTIST_OF  # artist name -> artist id
PENDING=()            # "upload id|title|uploader"

# Marker user last, so an interrupted run leaves it without uploads and the next run retries.
for pass in other marker; do
  for i in "${!SONGS[@]}"; do
    IFS='|' read -r title artist album category visibility seconds hz cover lyrics uploader <<<"${SONGS[$i]}"
    if [[ "$pass" == other && "$uploader" == nada_seed ]] || [[ "$pass" == marker && "$uploader" != nada_seed ]]; then
      continue
    fi
    file="song-$i.mp3"
    make_song "$file" "$seconds" "$hz" "$cover" "$title" "$artist"
    size="$(wc -c <"$file" | tr -d ' ')"
    token="${TOKEN[$uploader]}"
    session="$(call POST /uploads "$token" "{\"filename\":\"$file\",\"size_bytes\":$size,\"mime\":\"audio/mpeg\"}")"
    id="$(json_str id <<<"$session")"
    curl -sSf -X PUT -H "Authorization: Bearer $token" -H 'Content-Type: audio/mpeg' --data-binary "@$file" "$API/uploads/$id/file" >/dev/null
    lrc=""
    [[ "$lyrics" == lrc1 ]] && lrc=",\"lyrics_lrc\":\"$LRC1\""
    [[ "$lyrics" == lrc2 ]] && lrc=",\"lyrics_lrc\":\"$LRC2\""
    rights=false
    [[ "$visibility" == public ]] && rights=true
    meta="{\"title\":\"$title\",\"artist\":\"$artist\",\"album\":\"$album\",\"category\":\"$category\",\"visibility\":\"$visibility\",\"rights_confirmed\":$rights$lrc}"
    call POST "/uploads/$id/complete" "$token" "$meta" >/dev/null
    PENDING+=("$id|$title|$uploader")
    log "uploaded $title ($seconds s, $visibility)"
  done
done

log "waiting for the worker"
for entry in "${PENDING[@]}"; do
  IFS='|' read -r id title uploader <<<"$entry"
  for _ in $(seq 1 120); do
    status="$(call GET "/uploads/$id" "${TOKEN[$uploader]}")"
    case "$(json_str status <<<"$status")" in
      ready)
        TRACK_OF[$title]="$(json_str track_id <<<"$status")"
        artist_id="$(grep -o '"artist":{"id":"[^"]*"' <<<"$status" | head -1 | sed 's/.*"id":"//; s/"$//')"
        artist_name="$(grep -o '"artist":{"id":"[^"]*","name":"[^"]*"' <<<"$status" | head -1 | sed 's/.*"name":"//; s/"$//')"
        ARTIST_OF[$artist_name]="$artist_id"
        break
        ;;
      failed) die "$title failed: $(json_str fail_reason <<<"$status")" ;;
    esac
    sleep 1
  done
  [[ -n "${TRACK_OF[$title]:-}" ]] || die "$title not ready after 120 s"
done
log "all ${#PENDING[@]} songs ready"

ids() {
  local out="" t
  for t in "$@"; do out+="\"${TRACK_OF[$t]}\","; done
  printf '[%s]' "${out%,}"
}

# ------------------------------------------------------------------ playlists
playlist() {
  local user="$1" title="$2" visibility="$3" category="$4" desc="$5"
  shift 5
  local cat=""
  [[ "$category" != - ]] && cat=",\"category\":\"$category\""
  call POST /playlists "${TOKEN[$user]}" \
    "{\"title\":\"$title\",\"description\":\"$desc\",\"visibility\":\"$visibility\",\"track_ids\":$(ids "$@")$cat}" >/dev/null
  log "playlist $title"
}

playlist nada_seed "Galau Maksimal" public galau "Buat malam yang kebanyakan mikir." \
  "Hujan Kedua" "Kopi Dingin" "Malam Panjang" "Rindu Dalam Saku" "Demo Malam"
playlist nada_seed "Senja Pulang Kantor" public santai "Teman macet jam enam." \
  "Senja di Braga" "Pulang Pelan-Pelan" "Petikan Pagi" "Senar Kayu" "Langit Jingga"
playlist nada_seed "Lari Pagi" public olahraga "Tempo cepat sebelum matahari naik." \
  "Lari Pagi" "Lari ke Pantai" "Sabtu Tanpa Rencana" "Langit Jingga"
playlist nada_seed "Catatan Pribadi" private - "Belum siap didengar orang." \
  "Draf Pertama" "Demo Malam"
playlist raka.wibowo "Hujan dan Kamu" public galau "Lagu buat jendela berembun." \
  "Hujan Kedua" "Rindu Dalam Saku" "Malam Panjang"
playlist raka.wibowo "Fokus Ngoding" public fokus "Tanpa lirik, tanpa gangguan." \
  "Fokus Ngoding" "Hitung Mundur" "Tidur Siang"
playlist tiara_ayu "Lagu 80-an Ayah" public 80-an "Dari laci kaset di ruang tamu." \
  "Kota Tanpa Lampu" "Kaset Ayah"
playlist tiara_ayu "Piringan Hitam" public 70-an "Putar pelan di sore Minggu." \
  "Piringan Nenek" "Dansa di Teras"

# ------------------------------------------------------------------ likes and follows
like() {
  local user="$1" t
  shift
  for t in "$@"; do call PUT "/me/likes/${TRACK_OF[$t]}" "${TOKEN[$user]}" >/dev/null; done
}
like nada_seed "Hujan Kedua" "Senja di Braga" "Rindu Dalam Saku" "Langit Jingga" "Kaset Ayah" "Petikan Pagi"
like raka.wibowo "Rindu Dalam Saku" "Piringan Nenek" "Lari Pagi"
like tiara_ayu "Hujan Kedua" "Fokus Ngoding" "Malam Panjang"

for a in "Kala Biru" "Nadia Prameswari" "Laut Teduh"; do
  call PUT "/me/follows/artists/${ARTIST_OF[$a]}" "${TOKEN[nada_seed]}" >/dev/null
done
call PUT /users/raka.wibowo/follow "${TOKEN[nada_seed]}" >/dev/null
call PUT /users/nada_seed/follow "${TOKEN[tiara_ayu]}" >/dev/null
call PUT /users/tiara_ayu/follow "${TOKEN[raka.wibowo]}" >/dev/null

# ------------------------------------------------------------------ plays
# "title:count" pairs; each play is a start plus a complete event.
play() {
  local user="$1" source="$2" events="" n=0 pair title count
  shift 2
  for pair in "$@"; do
    title="${pair%:*}"
    count="${pair##*:}"
    for _ in $(seq 1 "$count"); do
      events+="{\"track_id\":\"${TRACK_OF[$title]}\",\"event\":\"start\",\"position_ms\":0,\"source\":\"$source\"},"
      events+="{\"track_id\":\"${TRACK_OF[$title]}\",\"event\":\"complete\",\"position_ms\":8000,\"source\":\"$source\"},"
      n=$((n + 2))
      if [[ $n -ge 48 ]]; then
        call POST /events "${TOKEN[$user]}" "{\"events\":[${events%,}]}" >/dev/null
        events="" n=0
      fi
    done
  done
  [[ -n "$events" ]] && call POST /events "${TOKEN[$user]}" "{\"events\":[${events%,}]}" >/dev/null
  return 0
}

play raka.wibowo home_shelf "Hujan Kedua:6" "Rindu Dalam Saku:5" "Langit Jingga:4" "Kota Tanpa Lampu:3" "Lari ke Pantai:2"
play tiara_ayu search "Hujan Kedua:4" "Malam Panjang:4" "Sabtu Tanpa Rencana:3" "Piringan Nenek:2" "Fokus Ngoding:2"
play nada_seed quick_pick "Senja di Braga:3" "Rindu Dalam Saku:3" "Kopi Dingin:2" "Petikan Pagi:2" \
  "Pulang Pelan-Pelan:1" "Kaset Ayah:1" "Lari Pagi:1" "Panggung Kecil:1"
log "play events recorded"

if command -v psql >/dev/null 2>&1; then
  # The backend may run against a database other than DATABASE_URL (the dev backend has been
  # seen on nada_test), so refresh whichever candidate actually holds the seeded users.
  refreshed=""
  for url in "$DB_URL" "${DB_URL%/*}/nada" "${DB_URL%/*}/nada_test"; do
    if [[ "$(psql "$url" -Atc "SELECT count(*) FROM users WHERE username = 'nada_seed'" 2>/dev/null)" == 1 ]]; then
      psql "$url" -q -c "REFRESH MATERIALIZED VIEW track_stats_7d" && refreshed="$url"
      break
    fi
  done
  if [[ -n "$refreshed" ]]; then log "weekly chart refreshed in $refreshed"; else log "seeded database not found: the weekly chart fills at the worker's next hourly refresh"; fi
else
  log "psql not found: the weekly chart fills at the worker's next hourly refresh"
fi

log "done: ${#PENDING[@]} songs, 8 playlists. Sign in as nada_seed / $PASSWORD"
