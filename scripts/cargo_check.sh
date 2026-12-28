#!/bin/sh
# Shared cargo target + flock bên trong container Rust (chống đụng target & test xanh giả).
# Dùng: scripts/cargo_check.sh <src_backend_dir> [cargo args...]
set -eu

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC_DIR="$(cd "${1:-$REPO_ROOT/backend}" && pwd)"
shift || true
[ "$#" -gt 0 ] || set -- test --no-fail-fast --quiet

CACHE_ROOT="$REPO_ROOT/.cache/cargo-check"
mkdir -p "$CACHE_ROOT/work" "$REPO_ROOT/.cache/cargo-registry"

# Giữ flock BÊN TRONG container Rust (--init) để Stop bên ngoài không nhả khóa sớm.
exec docker run --rm --init \
  -v "$CACHE_ROOT:/cc" \
  -v "$SRC_DIR:/src:ro" \
  -v "$REPO_ROOT/.cache/cargo-registry:/usr/local/cargo/registry" \
  -w /cc/work \
  cascade-rust-dev:git flock -w 240 -E 75 /cc/lock sh -eu -c '
    find /src -type f ! -path "/src/target/*" | while IFS= read -r f; do
      rel="${f#/src/}"
      dst="/cc/work/$rel"
      if [ ! -f "$dst" ] || ! cmp -s "$f" "$dst"; then
        mkdir -p "$(dirname "$dst")"
        cp "$f" "$dst"
      fi
    done
    find /cc/work -type f ! -path "/cc/work/target/*" | while IFS= read -r dst; do
      rel="${dst#/cc/work/}"
      [ -f "/src/$rel" ] || rm -f "$dst"
    done
    timeout 330 cargo "$@"
  ' sh "$@"
