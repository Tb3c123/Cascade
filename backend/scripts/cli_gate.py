"""Chạy lệnh và cổng kiểm tra bản CLI mới (không gọi model)."""
import re, subprocess

CONTAINERS = ("claude-cli", "codex-cli")
SEMVER = re.compile(r"\d+\.\d+\.\d+")
CLAUDE_FLAGS = ("--print", "--output-format", "--verbose", "--include-partial-messages", "--permission-mode", "--permission-prompts",
                "--disallowedTools", "--model", "--effort", "--add-dir", "--no-session-persistence", "--resume", "--mcp-config", "--name")
CODEX_PARSE = (["exec", "--sandbox", "read-only", "resume", "--json", "--skip-git-repo-check", "--help"],
               ["exec", "--sandbox", "workspace-write", "--approve-for-me", "--add-dir", "/tmp", "--json", "--skip-git-repo-check",
                "--ephemeral", "-m", "x", "-c", "k=\"v\"", "--help"],
               ["exec", "--dangerously-bypass-approvals-and-sandbox", "resume", "--json", "--help"], ["app-server", "--help"])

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
        if run([path, *args]).returncode != 0:
            raise Failed(f"Bản mới không nhận: {' '.join(args)}")
    if "--force" not in run([path, "delete", "--help"]).stdout:
        raise Failed("Bản mới không còn `delete --force`")
