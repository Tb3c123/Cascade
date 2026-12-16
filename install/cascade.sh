#!/bin/sh
# Cài và điều khiển Cascade trên Linux, macOS. Cần Docker (kèm compose).
set -eu
DIR=$(cd "$(dirname "$0")" && pwd)
dc() { docker compose -f "$DIR/compose.yml" "$@"; }
usage() { echo "Dùng: cascade.sh install|start|stop|update|status|logs|login <agy|claude|codex>"; exit 1; }
up() { dc up -d && echo "Mở http://localhost:${CASCADE_PORT:-8098}"; }
fetch() { dc pull || dc build; }

case "${1:-}" in
  install) command -v docker >/dev/null || { echo "Hãy cài Docker trước."; exit 1; }; fetch; up ;;
  start) up ;;
  stop) dc down ;;
  update) git -C "$DIR/.." pull --ff-only; fetch; up ;;
  logs) dc logs -f --tail 100 ;;
  status)
    dc ps
    dc exec cascade sh -c 'agy login --status; claude auth status; codex login status' || true ;;
  login)
    case "${2:-}" in
      agy) dc exec cascade agy login --no-browser ;;
      claude) dc exec cascade claude auth login ;;
      codex) dc exec cascade codex login --device-auth ;;
      *) usage ;;
    esac ;;
  *) usage ;;
esac
