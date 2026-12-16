"""Đọc phiên bản đã cài và mới nhất của 3 CLI (chỉ đọc)."""
import json, urllib.request

from cli_gate import CONTAINERS, SEMVER, version_of

CLIS = ("agy", "claude", "codex")
PKG = {"claude": "@anthropic-ai/claude-code", "codex": "@openai/codex"}
AGY_MANIFEST = "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/linux_amd64.json"

def latest(cli):
    if cli == "agy":
        try:
            with urllib.request.urlopen(AGY_MANIFEST, timeout=10) as r:
                found = SEMVER.fullmatch(str(json.load(r).get("version", "")))
        except (OSError, ValueError):
            return None
        return found.group(0) if found else None
    return version_of(["npm", "view", PKG[cli], "version"])

def installed(cli):
    """Phiên bản mỗi container thực sự chạy theo PATH."""
    found = {"cascade": version_of([cli, "--version"])}
    for name in CONTAINERS:
        v = version_of(["docker", "exec", name, cli, "--version"])
        if v:
            found[name] = v
    return found
