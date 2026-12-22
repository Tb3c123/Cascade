"""Chạy lệnh và cổng kiểm tra bản CLI mới (không gọi model)."""
import os
import re
import subprocess

CONTAINERS = ("claude-cli", "codex-cli")
SEMVER = re.compile(r"\d+\.\d+\.\d+")
CLAUDE_FLAGS = ("--print", "--output-format", "--verbose", "--include-partial-messages", "--permission-mode", "--permission-prompts",
                "--disallowedTools", "--model", "--effort", "--add-dir", "--no-session-persistence", "--resume", "--mcp-config", "--name")
# Đúng cờ của 4 chế độ. Không kèm prompt nên không gọi model; cờ đúng thì codex thoát mã 1 (thiếu prompt), khác là hỏng.
CODEX_PARSE = tuple(["exec", *flags, *tail, "--json", "--skip-git-repo-check"]
                    for flags in (["--sandbox", "read-only"], ["--sandbox", "workspace-write", "-c", "approval_policy=\"never\""],
                                  ["--sandbox", "danger-full-access", "-c", "approval_policy=\"never\""],
                                  ["--dangerously-bypass-approvals-and-sandbox"])
                    for tail in ([], ["resume"]))

# Đúng quyền mà chế độ Auto cấp cho codex; phải gọi được Docker và mạng.
ACCESS_PROBE = ["sandbox", "-c", "sandbox_mode=\"danger-full-access\"", "--", "sh", "-c",
                "docker ps -q >/dev/null && python3 -c 'import socket;socket.create_connection((\"127.0.0.1\",8098),3)'"]

class Failed(Exception): pass

def run(argv, timeout=60):
    try:
        return subprocess.run(argv, capture_output=True, text=True, timeout=timeout, stdin=subprocess.DEVNULL, check=False)
    except (OSError, subprocess.TimeoutExpired) as e:
        raise Failed(f"{argv[0]}: {e}") from e

def version_of(argv):
    try:
        out = run(argv, 20)
    except Failed:
        return None
    found = SEMVER.search(out.stdout) if out.returncode == 0 else None
    return found.group(0) if found else None

def present():
    """Container terminal đang chạy; container tồn tại mà đang dừng thì chưa kiểm tra được."""
    names = []
    for name in CONTAINERS:
        out = run(["docker", "inspect", "-f", "{{.State.Running}}", name], 20)
        if out.returncode != 0:
            continue
        if out.stdout.strip() != "true":
            raise Failed(f"Container {name} đang dừng, chưa kiểm tra được bản mới")
        names.append(name)
    return names

def probe_access(prefix, path):
    out = run([*prefix, path, *ACCESS_PROBE])
    if out.returncode != 0:
        raise Failed(f"codex ở Auto bị chặn Docker hoặc mạng: {out.stderr.strip()[-200:]}")

def gate(cli, path, want):
    """Bản mới phải chạy được ở mọi container và còn đủ cờ Cascade dùng (không gọi model)."""
    for prefix in [[], *[["docker", "exec", c] for c in present()]]:
        got = version_of([*prefix, path, "--version"])
        if got != want:
            raise Failed(f"Kiểm tra thất bại ở {prefix[-1] if prefix else 'cascade'}: cần {want}, nhận {got}")
    if cli == "claude":
        text = run([path, "--help"]).stdout
        missing = [f for f in CLAUDE_FLAGS if f not in text]
        if missing:
            raise Failed(f"Bản mới thiếu cờ: {', '.join(missing)}")
        return
    for args in CODEX_PARSE:
        if run([path, *args]).returncode != 1:
            raise Failed(f"Bản mới không nhận: {' '.join(args)}")
    if run([path, "app-server", "--help"]).returncode != 0:
        raise Failed("Bản mới không còn `app-server`")
    if "--force" not in run([path, "delete", "--help"]).stdout:
        raise Failed("Bản mới không còn `delete --force`")
    if os.path.exists("/var/run/docker.sock"):  # bản cài không gắn Docker thì không có gì để kiểm
        probe_access([], path)
