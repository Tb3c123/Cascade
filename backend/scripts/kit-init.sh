#!/bin/sh
# Chuẩn bị thư mục kit cho bản cài mới. Kit đã có thì không đụng tới.
# Có CASCADE_KIT_REPO thì clone repo đó; không đặt, hoặc clone lỗi, thì chép kit mẫu thành repo git cục bộ.
# CASCADE_KIT_SUBDIR: kit nằm trong thư mục con của repo (vd `shared`); repo được clone vào .cascade-kit cạnh kit.
set -eu
KIT="${CASCADE_SHARED_DIR:-${CASCADE_WORKSPACE_ROOT:-/workspace}/shared}"
SEED="${CASCADE_SEED_KIT:-/app/seed/shared}"
REPO="${CASCADE_KIT_REPO:-}"
SUB="${CASCADE_KIT_SUBDIR:-}"
SUB="${SUB#/}"
SUB="${SUB%/}"
{ [ -e "$KIT" ] || [ -L "$KIT" ]; } && exit 0
PARENT=$(dirname "$KIT")
mkdir -p "$PARENT"

clone() {
  dest="$KIT"
  [ -n "$SUB" ] && dest="$PARENT/.cascade-kit"
  [ -e "$dest" ] && { echo "Kit: $dest đã tồn tại, không clone đè." >&2; return 1; }
  GIT_TERMINAL_PROMPT=0 timeout 300 git clone --quiet -- "$REPO" "$dest" || { rm -rf "$dest"; return 1; }
  [ -z "$SUB" ] && return 0
  [ -d "$dest/$SUB" ] || { echo "Kit: repo không có thư mục $SUB." >&2; rm -rf "$dest"; return 1; }
  ln -s ".cascade-kit/$SUB" "$KIT"
}

if [ -n "$REPO" ]; then
  if clone; then
    echo "Kit: đã clone từ CASCADE_KIT_REPO."
    exit 0
  fi
  echo "Kit: không clone được CASCADE_KIT_REPO, dùng kit mẫu đi kèm Cascade." >&2
fi
cp -R "$SEED" "$KIT"
git -C "$KIT" init --quiet -b main
git -C "$KIT" add -A
git -C "$KIT" -c user.name=Cascade -c user.email=cascade@localhost commit --quiet -m "Kit mẫu của Cascade"
echo "Kit: đã chép kit mẫu đi kèm Cascade."
