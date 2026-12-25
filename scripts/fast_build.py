"""Build incremental cho Cascade trên NAS: giảm thời gian build từ ~10 phút xuống ~30-60 giây."""
import hashlib
import os
import pathlib
import shutil
import subprocess
import time

RUST_IMG = "cascade-rust-dev:git"
BASE_IMG = "cascade-app:latest"
FAST_DOCKERFILE = """FROM cascade-app:latest
COPY cascade-server /usr/local/bin/cascade-server
COPY static /app/static
COPY scripts /app/scripts
RUN ln -sf /app/scripts/cascade-login /usr/local/bin/cascade-login \\
 && ln -sf /app/scripts/cascade-login-menu /usr/local/bin/cascade-login-menu
COPY seed /app/seed
"""


def _sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _has_image(name: str) -> bool:
    return subprocess.run(["docker", "image", "inspect", name], capture_output=True, check=False).returncode == 0


def save_dockerfile_hash(root: pathlib.Path) -> None:
    p = root / ".cache/deploy-stage/dockerfile.sha256"
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(_sha256(root / "Dockerfile"), encoding="utf-8")


def _run(cmd: list[str], cwd: pathlib.Path | None = None, env: dict[str, str] | None = None) -> tuple[bool, str]:
    out = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, check=False)
    if out.returncode != 0:
        return False, (out.stdout + out.stderr).strip()[-300:]
    return True, ""


def _build_frontend(root: pathlib.Path, stage: pathlib.Path) -> tuple[bool, str]:
    fe = root / "frontend"
    lock_hash = _sha256(fe / "package-lock.json")
    stamp = root / ".cache/deploy-stage/npm-lock.sha256"
    if not (fe / "node_modules").is_dir() or not stamp.is_file() or stamp.read_text().strip() != lock_hash:
        ok, err = _run(["npm", "ci", "--no-audit", "--no-fund"], cwd=fe)
        if not ok:
            return False, f"npm ci lỗi: {err}"
        stamp.write_text(lock_hash, encoding="utf-8")
    static_dir = stage / "static"
    if static_dir.exists():
        shutil.rmtree(static_dir)
    env = {**os.environ, "CASCADE_DIST_DIR": str(static_dir)}
    return _run(["npm", "run", "build"], cwd=fe, env=env)


def _build_backend(root: pathlib.Path, stage: pathlib.Path) -> tuple[bool, str]:
    src = stage / "src-backend"
    lock_bak = stage / "Cargo.lock"
    if src.exists():
        shutil.rmtree(src)
    shutil.copytree(root / "backend", src, ignore=shutil.ignore_patterns("target", "tests"))
    if lock_bak.is_file() and not (src / "Cargo.lock").is_file():
        shutil.copy2(lock_bak, src / "Cargo.lock")
    target = root / ".cache/release-target"
    reg = root / ".cache/cargo-registry"
    target.mkdir(parents=True, exist_ok=True)
    reg.mkdir(parents=True, exist_ok=True)
    ok, err = _run([
        "docker", "run", "--rm",
        "-v", f"{src}:/src/backend",
        "-v", f"{target}:/tmp/cargo-target",
        "-v", f"{reg}:/usr/local/cargo/registry",
        "-w", "/src/backend",
        "-e", "CARGO_TARGET_DIR=/tmp/cargo-target",
        RUST_IMG, "cargo", "build", "--release", "--bin", "cascade-server",
    ])
    if not ok:
        return False, f"cargo build lỗi: {err}"
    if (src / "Cargo.lock").is_file():
        shutil.copy2(src / "Cargo.lock", lock_bak)
    shutil.copy2(target / "release/cascade-server", stage / "cascade-server")
    return True, ""


def try_fast_build(root: pathlib.Path) -> tuple[bool, str]:
    """Trả về (True, 'Xs') nếu build nhanh thành công, ngược lại (False, lý do)."""
    if not (_has_image(RUST_IMG) and _has_image(BASE_IMG)):
        return False, "thiếu image nền hoặc cascade-rust-dev:git"
    stage = root / ".cache/deploy-stage"
    stage.mkdir(parents=True, exist_ok=True)
    hash_file = stage / "dockerfile.sha256"
    cur_hash = _sha256(root / "Dockerfile")
    if not hash_file.is_file() or hash_file.read_text().strip() != cur_hash:
        return False, "Dockerfile thay đổi"
    t0 = time.monotonic()
    ok, err = _build_frontend(root, stage)
    if not ok:
        return False, err
    ok, err = _build_backend(root, stage)
    if not ok:
        return False, err
    ctx = stage / "ctx"
    if ctx.exists():
        shutil.rmtree(ctx)
    ctx.mkdir(parents=True, exist_ok=True)
    shutil.copy2(stage / "cascade-server", ctx / "cascade-server")
    shutil.copytree(stage / "static", ctx / "static")
    shutil.copytree(root / "backend/scripts", ctx / "scripts")
    shutil.copytree(root / "seed", ctx / "seed")
    (ctx / "Dockerfile").write_text(FAST_DOCKERFILE, encoding="utf-8")
    ok, err = _run(["docker", "build", "-t", BASE_IMG, str(ctx)])
    if not ok:
        return False, f"đóng gói image lỗi: {err}"
    return True, f"{int(time.monotonic() - t0)}s"
