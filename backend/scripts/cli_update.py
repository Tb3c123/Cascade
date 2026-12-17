#!/usr/bin/env python3
"""Kho CLI chung cho mọi container. Lệnh: status [--force] | update <cli> | rollback <cli>. In JSON."""
import concurrent.futures as cf, fcntl, json, os, pathlib, re, shutil, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from cli_gate import SEMVER, Failed, gate, run, version_of  # noqa: E402
from cli_versions import CLIS, PKG, installed, latest  # noqa: E402

HOST_BIN = pathlib.Path(os.environ.get("CLI_HUB_DIR") or pathlib.Path.home() / ".local/bin")
SHARED_BIN = "/root/.local/bin"  # đường dẫn của HOST_BIN bên trong mọi container
CACHE = pathlib.Path(os.environ.get("CASCADE_DATA_DIR") or pathlib.Path.home() / ".cascade") / "cli_updates.json"
CACHE_SECS, KEEP_SECS = 6 * 3600, 7 * 86400
ENTRY = {"claude": "node_modules/@anthropic-ai/claude-code/bin/claude.exe", "codex": "node_modules/@openai/codex/bin/codex.js"}
def link_path(cli): return HOST_BIN / cli
def store(cli): return HOST_BIN / ".cli" / cli

def point(cli, target):
    """Đổi symlink một cách nguyên tử; `None` = bỏ, dùng lại bản trong image."""
    link = link_path(cli)
    if target is None:
        link.unlink(missing_ok=True)
        return
    tmp = link.with_name(f".{cli}.new")
    tmp.unlink(missing_ok=True)
    if cli == "claude":  # tắt tự cập nhật: phiên bản chỉ đổi qua nút bấm
        tmp.write_text(f"#!/bin/sh\nDISABLE_AUTOUPDATER=1 exec \"$(dirname \"$0\")/{target}\" \"$@\"\n", encoding="utf-8")
        tmp.chmod(0o755)
    else:
        tmp.symlink_to(target)
    tmp.replace(link)

def status(force):
    try:
        cached = json.loads(CACHE.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        cached = {}
    newest = cached.get("latest", {})
    if force or time.time() - cached.get("at", 0) > CACHE_SECS or set(newest) != set(CLIS):
        with cf.ThreadPoolExecutor(3) as pool:
            newest = dict(zip(CLIS, pool.map(latest, CLIS)))
        CACHE.parent.mkdir(parents=True, exist_ok=True)
        CACHE.write_text(json.dumps({"at": time.time(), "latest": newest}), encoding="utf-8")
    items = []
    for cli in CLIS:
        have = installed(cli)
        want = newest.get(cli)
        items.append({"cli": cli, "installed": have, "latest": want,
                      "update_available": bool(want) and any(v and v != want for v in have.values()),
                      "can_rollback": cli != "agy" and bool(current(cli)) and (store(cli) / "previous").exists()})
    return {"items": items}

def current(cli):
    """Phiên bản đang trỏ tới, đọc từ chính symlink/wrapper; rỗng = không dùng kho."""
    link = link_path(cli)
    try:
        text = os.readlink(link) if link.is_symlink() else link.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return ""
    found = re.search(rf"\.cli/{cli}/(\d+\.\d+\.\d+)/", text)
    return found.group(1) if found else ""

def switch(cli, ver):
    old = current(cli)
    if not old and os.path.lexists(link_path(cli)):
        raise Failed(f"{link_path(cli)} không do Cascade quản lý, không ghi đè")
    (store(cli) / "previous").write_text(old, encoding="utf-8")  # ghi trước khi đổi
    point(cli, f".cli/{cli}/{ver}/{ENTRY[cli]}" if ver else None)
    prune(cli, {ver, old})

def prune(cli, keep):
    """Chỉ dọn thư mục phiên bản đã quá 7 ngày: phiên đang mở có thể còn đọc bản cũ."""
    for d in store(cli).iterdir():
        if d.is_dir() and SEMVER.fullmatch(d.name) and d.name not in keep and time.time() - d.stat().st_mtime > KEEP_SECS:
            shutil.rmtree(d, ignore_errors=True)

def update(cli):
    if cli == "agy":
        # Có container terminal agy (NAS) thì cập nhật ở đó, không thì cập nhật tại chỗ.
        host = run(["docker", "inspect", "antigravity-cli"], 20).returncode == 0
        out = run([*(["docker", "exec", "antigravity-cli"] if host else []), "agy", "update"], 300)
        if out.returncode != 0:
            raise Failed((out.stderr or out.stdout).strip()[-300:])
        return {"ok": True, "version": version_of(["agy", "--version"])}
    want = latest(cli)
    if not want:
        raise Failed("Không đọc được phiên bản mới nhất")
    target = store(cli) / want
    fresh = not target.exists()
    if fresh:
        install(cli, want, target)
    try:
        gate(cli, f"{SHARED_BIN}/.cli/{cli}/{want}/{ENTRY[cli]}", want)
    except Failed:
        if fresh:
            shutil.rmtree(target, ignore_errors=True)
        raise
    if current(cli) != want:
        switch(cli, want)
    return {"ok": True, "version": want}

def install(cli, want, target):
    """Cài vào thư mục tạm rồi đổi tên: thư mục phiên bản tồn tại nghĩa là đã cài trọn."""
    tmp = target.with_name(f"{want}.tmp")
    shutil.rmtree(tmp, ignore_errors=True)
    tmp.mkdir(parents=True)
    try:
        out = run(["npm", "install", "--prefix", str(tmp), "--no-audit", "--no-fund", f"{PKG[cli]}@{want}"], 600)
        if out.returncode != 0:
            raise Failed(out.stderr.strip()[-300:])
        tmp.rename(target)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

def rollback(cli):
    marker = store(cli) / "previous"
    if cli == "agy" or not marker.exists() or not current(cli):
        raise Failed("Không có bản trước để lùi")
    old = marker.read_text(encoding="utf-8").strip()
    if old:
        if not (store(cli) / old).is_dir():
            raise Failed(f"Bản {old} không còn trong kho")
        gate(cli, f"{SHARED_BIN}/.cli/{cli}/{old}/{ENTRY[cli]}", old)
    switch(cli, old)
    now = version_of([cli, "--version"])
    if not now:
        raise Failed("Đã lùi nhưng không chạy được CLI, hãy cập nhật lại")
    return {"ok": True, "version": now}

def main(argv):
    if argv[:1] == ["status"]:
        return status("--force" in argv)
    if len(argv) != 2 or argv[0] not in ("update", "rollback") or argv[1] not in CLIS:
        raise Failed("Lệnh không hợp lệ")
    lock_dir = HOST_BIN / ".cli"
    lock_dir.mkdir(parents=True, exist_ok=True)
    with (lock_dir / ".lock").open("w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as e:
            raise Failed("Đang có một lượt cập nhật khác") from e
        return update(argv[1]) if argv[0] == "update" else rollback(argv[1])

if __name__ == "__main__":
    try:
        print(json.dumps(main(sys.argv[1:]), ensure_ascii=False))
    except (Failed, OSError) as err:
        print(json.dumps({"ok": False, "error": str(err)}, ensure_ascii=False))
        sys.exit(1)
