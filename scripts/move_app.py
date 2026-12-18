#!/usr/bin/env python3
"""Dời mã Cascade từ <Workspace>/Cascade sang <Workspace>/cascade/app, kèm phiên CLI.
Không tham số: chỉ in kế hoạch. --apply / --rollback: container phụ chờ hết lượt chat rồi dời / dời ngược. --worker*: nội bộ.
Biến môi trường: CASCADE_CLAUDE_PROJECTS, CASCADE_AGY_PROJECTS, CASCADE_MOVE_DATA (mặc định theo bố cục NAS)."""
import json, os, pathlib, re, shutil, sqlite3, subprocess, sys, time
from dataclasses import dataclass
from datetime import datetime

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[1]
WS = ROOT.parents[1] if ROOT.parent.name == "cascade" else ROOT.parent
DATA = pathlib.Path(os.environ.get("CASCADE_MOVE_DATA", "/DATA/AppData/cascade"))  # image đã dùng CASCADE_DATA_DIR
FIND = "workspace_path = ?1 OR workspace_path LIKE ?1 || '/%'"

@dataclass
class Paths:
    ws: pathlib.Path
    claude: pathlib.Path
    agy: pathlib.Path
    db: pathlib.Path
    state: pathlib.Path  # nhật ký các bước đã làm và bản sao lưu

    def __post_init__(self):
        self.src, self.dst = self.ws / "Cascade", self.ws / "cascade" / "app"
        self.old, self.new = self.claude / claude_key(self.src), self.claude / claude_key(self.dst)

def claude_key(path):
    return re.sub(r"[^A-Za-z0-9]", "-", str(path))

def nas_paths():
    env = lambda k, d: pathlib.Path(os.environ.get(k, d))
    return Paths(WS, env("CASCADE_CLAUDE_PROJECTS", "/DATA/AppData/claude-cli/projects"),
                 env("CASCADE_AGY_PROJECTS", "/DATA/AppData/antigravity-cli/gemini/config/projects"), DATA / "cascade.db", DATA / "move_app")

def agy_files(p):
    uri = f"file://{p.src}"
    return [f for f in sorted(p.agy.glob("*.json")) if uri in f.read_text(encoding="utf-8", errors="ignore")]

def plan(p):  # trả (lý do chặn, các bước sẽ làm)
    errs = []
    if p.src.is_symlink() or not p.src.is_dir():
        errs.append(f"{p.src} không phải thư mục thật (đã dời rồi?)")
    if p.dst.exists() or p.dst.is_symlink():
        errs.append(f"{p.dst} đã tồn tại")
    if not p.dst.parent.is_dir():
        errs.append(f"thiếu thư mục {p.dst.parent}")
    elif p.src.is_dir() and os.stat(p.src).st_dev != os.stat(p.dst.parent).st_dev:
        errs.append("nguồn và đích khác ổ đĩa, không dời tức thì được")
    steps = [f"dời {p.src} -> {p.dst}, để liên kết {p.src.name} -> cascade/app"]
    if p.old.is_dir() and not p.old.is_symlink():
        if p.new.exists():
            errs.append(f"{p.new} đã tồn tại")
        steps.append(f"đổi tên phiên Claude {p.old.name} -> {p.new.name}, giữ liên kết tên cũ")
    steps += [f"sửa đường dẫn trong project agy {f.name}" for f in agy_files(p)]
    with sqlite3.connect(f"file:{p.db}?mode=ro", uri=True) as db:
        n = db.execute(f"SELECT COUNT(*) FROM threads WHERE {FIND}", (str(p.src),)).fetchone()[0]
    return errs, steps + [f"sửa đường dẫn {n} hội thoại trong cascade.db"]

def swap_uri(value, old, new):
    if isinstance(value, dict):
        return {k: swap_uri(v, old, new) for k, v in value.items()}
    if isinstance(value, list):
        return [swap_uri(v, old, new) for v in value]
    if isinstance(value, str) and (value == old or value.startswith(old + "/")):
        return new + value[len(old):]
    return value

def set_paths(p, old, new):
    with sqlite3.connect(p.db) as db:
        db.execute(f"UPDATE threads SET workspace_path = ?2 || substr(workspace_path, length(?1) + 1) WHERE {FIND}", (str(old), str(new)))

def mark(p, done, step):
    done.append(step)
    (p.state / "done.json").write_text(json.dumps(done), encoding="utf-8")

def apply(p):
    errs, _ = plan(p)
    if errs:
        raise SystemExit("KHÔNG DỜI: " + "; ".join(errs))
    (p.state / "agy").mkdir(parents=True, exist_ok=True)
    with sqlite3.connect(p.db) as src, sqlite3.connect(p.state / "cascade.db") as bak:
        src.backup(bak)
    files, done = agy_files(p), []
    for f in files:
        shutil.copy2(f, p.state / "agy" / f.name)
    os.rename(p.src, p.dst)
    os.symlink("cascade/app", p.src)
    mark(p, done, "dir")
    if p.old.is_dir() and not p.old.is_symlink():
        os.rename(p.old, p.new)
        os.symlink(p.new.name, p.old)
        mark(p, done, "claude")
    for f in files:
        data = swap_uri(json.loads(f.read_text(encoding="utf-8")), f"file://{p.src}", f"file://{p.dst}")
        tmp = f.with_suffix(".tmp")
        tmp.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
        os.replace(tmp, f)
    mark(p, done, "agy")
    set_paths(p, p.src, p.dst)
    mark(p, done, "db")
    return done

def rollback(p):
    done = json.loads((p.state / "done.json").read_text(encoding="utf-8"))
    if "db" in done:
        set_paths(p, p.dst, p.src)
    if "agy" in done:
        for f in (p.state / "agy").glob("*.json"):
            shutil.copy2(f, p.agy / f.name)
    if "claude" in done and p.old.is_symlink() and p.new.is_dir():
        p.old.unlink()
        os.rename(p.new, p.old)
    if "dir" in done and p.src.is_symlink() and p.dst.is_dir():
        p.src.unlink()
        os.rename(p.dst, p.src)
    (p.state / "done.json").write_text("[]", encoding="utf-8")
    return done

def log(msg):
    line = f"{datetime.now():%F %T} {msg}"
    print(line, flush=True)
    with (DATA / "move_app.log").open("a", encoding="utf-8") as f:
        f.write(line + "\n")

def worker(job):
    sys.path.insert(0, str(ROOT / "scripts"))
    import deploy_when_idle as d  # noqa: E402 - dùng chung cách đếm lượt chat
    quiet, deadline = 0, time.time() + 1800
    while quiet < 3:
        if time.time() > deadline:
            return log("BỎ: sau 30 phút vẫn còn lượt chat đang chạy")
        time.sleep(5)
        quiet = quiet + 1 if d.busy() == 0 else 0
    try:
        log(f"{job.__name__} xong: {job(nas_paths())}")
    except BaseException as e:  # noqa: BLE001 - ghi lại mọi lỗi để còn lùi
        log(f"LỖI {job.__name__}: {e}")

if __name__ == "__main__":
    arg = sys.argv[1] if len(sys.argv) > 1 else ""
    if arg in ("--worker", "--worker-rollback"):
        worker(apply if arg == "--worker" else rollback)
    elif arg in ("--apply", "--rollback"):
        subprocess.run(["docker", "run", "--rm", "-d", "--name", "cascade-mover", "--network", "host", "-v", f"{WS}:{WS}",
                        "-v", "/DATA:/DATA", "--entrypoint", "python3", "cascade-app:latest", str(pathlib.Path(__file__).resolve()),
                        "--worker" if arg == "--apply" else "--worker-rollback"], check=True)
        print(f"Đã giao cho container cascade-mover; kết quả ở {DATA / 'move_app.log'}")
    else:
        errs, steps = plan(nas_paths())
        print("\n".join(["Sẽ làm:", *[f"- {s}" for s in steps], *[f"CHẶN: {e}" for e in errs]]))
