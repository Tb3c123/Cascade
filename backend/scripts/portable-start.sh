#!/bin/sh
# Khởi động bản cài trên máy bất kỳ: tạo thư mục, chép workspace mẫu một lần, không ghi đè.
set -eu
ROOT="${CASCADE_WORKSPACE_ROOT:-/workspace}"
mkdir -p "$ROOT" "${CASCADE_DATA_DIR:-/data}" /root/.claude /root/.codex /root/.local/bin
[ -e "$ROOT/Main" ] || cp -R /app/seed/Main "$ROOT/Main"
sh /app/scripts/kit-init.sh || echo "Kit: chưa chuẩn bị được, Cascade vẫn chạy." >&2
# codex lưu đăng nhập vào tệp: trong container không có kho mật khẩu hệ điều hành.
[ -e /root/.codex/config.toml ] || echo 'cli_auth_credentials_store = "file"' > /root/.codex/config.toml
exec cascade-server
