#!/usr/bin/env bash
# Builds Nada and ships it to the VPS: the backend binary, the web frontend, or both.
#
# Usage: scripts/deploy.sh [all|server|web|rollback]     (default all)
#   server    build the Linux binary in Docker (rust:1-bullseye, glibc 2.31 like the VPS),
#             upload it, restart the nada service
#   web       dx bundle --release, upload the public folder, swap it in (no restart needed)
#   all       both
#   rollback  put back the previous binary and frontend, restart
#
# Needs bash, ssh, scp, tar, curl, Docker Desktop running (server) and dx (web).
# Every deploy keeps the previous version as /opt/nada/server.prev and /opt/nada/public.prev.
# Override the target with VPS_HOST, VPS_PORT, VPS_USER and PUBLIC_URL.

set -euo pipefail

VPS_HOST="${VPS_HOST:-109.111.53.58}"
VPS_PORT="${VPS_PORT:-12323}"
VPS_USER="${VPS_USER:-root}"
PUBLIC_URL="${PUBLIC_URL:-http://109.111.53.58:53522}"
APP_DIR=/opt/nada
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WEB_PUBLIC="$ROOT/crates/web/target-web/dx/web/release/web/public"
SERVER_BIN="$ROOT/target/linux/server"
SSH_OPTS=(-o BatchMode=yes -o ConnectTimeout=30 -o ServerAliveInterval=15)

log() { printf '\n==> %s\n' "$*"; }

# The VPS sometimes times out on connect, so every remote step gets three tries.
retry() {
  local i
  for i in 1 2 3; do
    "$@" && return 0
    echo "gagal (percobaan $i), coba lagi..." >&2
    sleep 5
  done
  return 1
}

remote() { ssh "${SSH_OPTS[@]}" -p "$VPS_PORT" "$VPS_USER@$VPS_HOST" "$@"; }

build_server() {
  log "Build backend di Docker"
  docker info >/dev/null 2>&1 || { echo "Docker belum jalan. Nyalakan Docker Desktop dulu." >&2; exit 1; }
  # MSYS_NO_PATHCONV stops Git Bash from rewriting the container paths.
  MSYS_NO_PATHCONV=1 docker run --rm \
    -v "$ROOT:/src" \
    -v nada-cargo-reg:/usr/local/cargo/registry \
    -v nada-target:/target \
    -e CARGO_TARGET_DIR=/target \
    -w /src rust:1-bullseye \
    bash -c "cargo build -p server --release && mkdir -p /src/target/linux && cp /target/release/server /src/target/linux/server"
}

upload_server() {
  log "Upload backend"
  retry scp "${SSH_OPTS[@]}" -P "$VPS_PORT" "$SERVER_BIN" "$VPS_USER@$VPS_HOST:$APP_DIR/server.new"
  retry remote "set -e; cd $APP_DIR
    chmod 755 server.new; chown nada:nada server.new
    [ -f server ] && mv server server.prev
    mv server.new server
    systemctl restart nada"
}

build_web() {
  log "Build frontend (dx bundle --release)"
  (cd "$ROOT" && CARGO_TARGET_DIR=crates/web/target-web dx bundle -p web --release)
  [ -f "$WEB_PUBLIC/index.html" ] || { echo "Hasil bundle tidak ditemukan di $WEB_PUBLIC" >&2; exit 1; }
}

upload_web() {
  log "Upload frontend"
  upload_web_once() {
    tar czf - -C "$WEB_PUBLIC" . | remote "set -e; cd $APP_DIR
      rm -rf public.new; mkdir public.new
      tar xzf - -C public.new
      chown -R nada:nada public.new"
  }
  retry upload_web_once
  # Swap in one step so visitors never see a half-copied folder.
  retry remote "set -e; cd $APP_DIR
    rm -rf public.prev
    [ -d public ] && mv public public.prev
    mv public.new public"
}

rollback() {
  log "Rollback ke versi sebelumnya"
  retry remote "set -e; cd $APP_DIR
    if [ -f server.prev ]; then mv server server.bad; mv server.prev server; mv server.bad server.prev; fi
    if [ -d public.prev ]; then mv public public.bad; mv public.prev public; mv public.bad public.prev; fi
    systemctl restart nada"
}

check() {
  log "Cek server"
  local i
  for i in $(seq 1 10); do
    if remote "systemctl is-active --quiet nada" 2>/dev/null &&
       curl -fsS -m 10 "$PUBLIC_URL/" 2>/dev/null | grep -q "<title>Nada"; then
      echo "OK: $PUBLIC_URL"
      return 0
    fi
    sleep 3
  done
  echo "Server tidak merespons. Log terakhir:" >&2
  remote "journalctl -u nada -n 30 --no-pager" >&2 || true
  echo "Kembalikan versi lama dengan: scripts/deploy.sh rollback" >&2
  return 1
}

case "${1:-all}" in
  server)   build_server; upload_server; check ;;
  web)      build_web; upload_web; check ;;
  all)      build_server; build_web; upload_server; upload_web; check ;;
  rollback) rollback; check ;;
  *) echo "Pakai: scripts/deploy.sh [all|server|web|rollback]" >&2; exit 2 ;;
esac
