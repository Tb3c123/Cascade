#!/usr/bin/env python3
"""Deploy Cascade từ container phụ, chỉ khi không còn lượt chat nào đang chạy.

Không tham số: mở container phụ (tự docker build image rồi chờ rảnh) và thoát ngay (gọi được từ trong chat).
--check: in số lượt đang chạy và phiên bản, không deploy. --worker: dùng nội bộ.
"""
import json
import pathlib, re, sqlite3, subprocess, sys, time, urllib.request
from datetime import datetime, timedelta, timezone

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "backend/scripts"))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import cli_gate, fast_build, release_notes, ui_gate
ROOT = pathlib.Path(__file__).resolve().parents[1]
# Mã Cascade ở <Workspace>/cascade/app (hoặc <Workspace>/Cascade trước khi dời); kit tìm theo thứ tự.
WS = ROOT.parents[1] if ROOT.parent.name == "cascade" else ROOT.parent
DATA = "/DATA/AppData/cascade"
APPLY = next((str(p) for k in ("cascade/kit", "shared") if (p := WS / k / "tools/project_loader/casaos_apply.py").is_file()), "")
LOG = ROOT / ".ai/deploy.log"
IDLE_WAIT_SECS, HEALTH_WAIT_SECS = 1800, 150
KEEP_BUILD_CACHE, KEEP_ROLLBACKS = "20GB", 2
VN = timezone(timedelta(hours=7))
# Chỉ khớp lệnh chạy việc (claude/agy -p, codex exec), không khớp MCP server hay tiến trình nền khác.
WORKER_PATTERN = r"(claude(\.exe)?|agy) (.* )?-p( |$)|codex(\.js)? (.* )?exec( |$)"

def log(msg):
    line = f"{datetime.now(VN):%F %T} +07 {msg}"
    print(line, flush=True)
    LOG.parent.mkdir(exist_ok=True)
    with LOG.open("a", encoding="utf-8") as f: f.write(line + "\n")

def workers_running():
    """Số tiến trình CLI làm việc còn sống trong container (worker có thể chạy tiếp sau khi tin nhắn đã chốt)."""
    try:
        out = subprocess.run(["docker", "exec", "cascade", "pgrep", "-f", WORKER_PATTERN], capture_output=True, text=True, check=False, timeout=15)
    except (OSError, subprocess.TimeoutExpired):
        return 0
    return len(out.stdout.split()) if out.returncode == 0 else 0

def busy():
    db = sqlite3.connect(f"file:{DATA}/cascade.db?mode=ro", uri=True)
    try:
        turns = db.execute("SELECT COUNT(*) FROM messages WHERE role='assistant' AND status IN ('pending','streaming')").fetchone()[0]
        try: turns += db.execute("SELECT COUNT(*) FROM thread_worktrees WHERE state = 'preparing'").fetchone()[0]
        except sqlite3.OperationalError: pass  # DB cũ chưa có cột state
    finally: db.close()
    return turns + workers_running()

def wanted():
    return re.search(r'^version = "([^"]+)"', (ROOT / "backend/Cargo.toml").read_text(), re.MULTILINE).group(1)

def running():
    try:
        with urllib.request.urlopen("http://127.0.0.1:8098/api/health", timeout=3) as r:
            return json.load(r).get("version")
    except Exception:  # noqa: BLE001 - máy chủ đang khởi động lại
        return None

def check_access():
    try:
        cli_gate.probe_access(["docker", "exec", "cascade"], "codex")
    except cli_gate.Failed as e:
        return f"LỖI quyền CLI: {e}"
    return "Quyền codex (Auto): gọi được Docker và mạng."

def cleanup_docker():
    """Chỉ dọn dangling image và build cache cũ hơn 48h (tránh xóa cache legacy builder của lần build kế)."""
    for cmd in (["docker", "image", "prune", "-f", "--filter", "until=48h"],
                ["docker", "builder", "prune", "-f", "--keep-storage", KEEP_BUILD_CACHE, "--filter", "until=48h"]):
        subprocess.run(cmd, capture_output=True, text=True, check=False)
    listed = subprocess.run(["docker", "images", "cascade-app", "--format", "{{.CreatedAt}}\t{{.Tag}}"],
                            capture_output=True, text=True, check=False)
    if listed.returncode == 0:
        tags = sorted((line.split("\t", 1) for line in listed.stdout.splitlines() if "\trollback" in line), reverse=True)
        for _, tag in tags[KEEP_ROLLBACKS:]:
            subprocess.run(["docker", "rmi", f"cascade-app:{tag}"], capture_output=True, text=True, check=False)
    log(f"dọn Docker xong (giữ cache {KEEP_BUILD_CACHE}, {KEEP_ROLLBACKS} tag rollback)")

def build():
    """Ưu tiên build incremental (fast_build), tự lùi về full docker build khi cần."""
    ok, detail = fast_build.try_fast_build(ROOT)
    if ok:
        log(f"fast build image cascade-app:latest xong ({detail})")
        cleanup_docker()
        return True
    log(f"chuyển sang full docker build ({detail})")
    out = subprocess.run(["docker", "build", "-t", "cascade-app:latest", str(ROOT)], capture_output=True, text=True, check=False)
    if out.returncode != 0:
        log(f"LỖI build image (mã {out.returncode}): {(out.stdout + out.stderr).strip()[-300:]}")
        return False
    fast_build.save_dockerfile_hash(ROOT)
    log("build image cascade-app:latest xong")
    cleanup_docker()
    return True

def worker():
    log(f"build rồi chờ rảnh để deploy {wanted()} (đang chạy {running()})")
    if not build():
        return log("BỎ DEPLOY: build lỗi, giữ bản đang chạy")
    deadline, quiet = time.time() + IDLE_WAIT_SECS, 0
    while quiet < 3:
        if time.time() > deadline:
            return log("BỎ DEPLOY: sau 30 phút vẫn còn lượt chat hoặc worker đang chạy")
        time.sleep(5)
        quiet = quiet + 1 if busy() == 0 else 0
    out = subprocess.run([sys.executable, APPLY, "--app", "cascade", "--file", str(ROOT / "casaos-compose.yml"), "--wait", "30"], capture_output=True, text=True, check=False)
    log(f"apply: {(out.stdout or out.stderr).strip()[-300:]}")
    if out.returncode != 0:
        return log(f"LỖI: apply thoát mã {out.returncode}")
    end = time.time() + HEALTH_WAIT_SECS
    while time.time() < end and running() != wanted():
        time.sleep(5)
    if running() != wanted():
        return log(f"LỖI: vẫn là {running()}, cần {wanted()}")
    log(f"XONG: đang chạy {running()}")
    sha = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    if sha: (ROOT / ".ai/deployed.sha").write_text(sha + "\n", encoding="utf-8")
    access = check_access()
    log(access)
    report = release_notes.report_line(ROOT, wanted())
    log(report)
    log(release_notes.post_kanboard(wanted(), f"{release_notes.section(ROOT, wanted())}\n\n{report}\n{access}",
                                   "Ready" if access.startswith("LỖI") else "Done"))  # hỏng quyền thì còn việc phải làm

def helper(*args, detach):
    mode = ["-d", "--name", "cascade-deployer"] if detach else []
    subprocess.run(["docker", "run", "--rm", *mode, "--network", "host", "-v", f"{WS}:{WS}",
                    "-v", f"{DATA}:{DATA}", "-v", "/var/run/docker.sock:/var/run/docker.sock", "--entrypoint", "python3", "cascade-app:latest", str(pathlib.Path(__file__).resolve()), *args], check=True)

if __name__ == "__main__":
    if "--worker" in sys.argv:
        worker()
    elif "--inside-check" in sys.argv:
        print(f"busy={busy()} running={running()} wanted={wanted()}")
    elif "--check" in sys.argv:
        helper("--inside-check", detach=False)
    elif not release_notes.section(ROOT, wanted()):
        sys.exit(f"CHƯA DEPLOY: CHANGELOG.md thiếu mục [{wanted()}].")
    else:
        skip = next((sys.argv[i + 1] for i, a in enumerate(sys.argv[:-1]) if a == "--skip-ui-gate"), "")
        if ui_gate.check(wanted(), skip) != 0:
            sys.exit(1)
        if skip: log(f"SKIP_UI_GATE: {skip}")
        if not release_notes.report_for(ROOT, wanted()):
            print(release_notes.warn_missing_report(ROOT, wanted(), WS / "shared/tools/memory_manager/cli.py"))
        helper("--worker", detach=True)
        print(f"Đã giao deploy cho container cascade-deployer. Kết quả ghi ở {LOG}")
