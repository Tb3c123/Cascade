"""Đọc phiên bản đã cài và mới nhất của 3 CLI (chỉ đọc)."""
import concurrent.futures as cf
import json
import time
import urllib.request

from cli_gate import CONTAINERS, SEMVER, version_of

CLIS = ("agy", "claude", "codex")
PKG = {"claude": "@anthropic-ai/claude-code", "codex": "@openai/codex"}
AGY_MANIFEST = "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/linux_amd64.json"
CACHE_SECS = 6 * 3600

def latest(cli):
    if cli == "agy":
        try:
            with urllib.request.urlopen(AGY_MANIFEST, timeout=10) as r:
                found = SEMVER.fullmatch(str(json.load(r).get("version", "")))
        except (OSError, ValueError):
            return None
        return found.group(0) if found else None
    return version_of(["npm", "view", PKG[cli], "version"])

def latest_cached(cache, force):
    """Phiên bản mới nhất của mọi CLI, đọc lại từ tệp `cache` nếu còn hạn."""
    try:
        cached = json.loads(cache.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        cached = {}
    newest = cached.get("latest", {})
    if force or time.time() - cached.get("at", 0) > CACHE_SECS or set(newest) != set(CLIS):
        with cf.ThreadPoolExecutor(3) as pool:
            newest = dict(zip(CLIS, pool.map(latest, CLIS)))
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(json.dumps({"at": time.time(), "latest": newest}), encoding="utf-8")
    return newest

def installed(cli):
    """Phiên bản mỗi container thực sự chạy theo PATH."""
    found = {"cascade": version_of([cli, "--version"])}
    for name in CONTAINERS:
        v = version_of(["docker", "exec", name, cli, "--version"])
        if v:
            found[name] = v
    return found
