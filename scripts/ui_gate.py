#!/usr/bin/env python3
"""Cổng ảnh UI cứng: chặn deploy nếu sửa frontend UI mà REPORT-*.html thiếu ảnh Desktop/Mobile thật."""
import base64
import glob
import os
import re
import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UI_EXTS = (".tsx", ".css", ".woff", ".woff2", ".ttf", ".otf")
WARN_EXTS = (".ts",)
MIN_IMG_BYTES = 5000
MAGICS = (b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff", b"RIFF")


def is_valid_image(data: bytes) -> bool:
    return len(data) > MIN_IMG_BYTES and any(data.startswith(m) for m in MAGICS)


class ImgParser(HTMLParser):
    def __init__(self):
        super().__init__()
        self.imgs = []

    def handle_starttag(self, tag, attrs):
        if tag.lower() == "img":
            d = dict(attrs)
            self.imgs.append((d.get("src", ""), d.get("alt", "")))


def changed_files(base_sha: str) -> list[str]:
    files = set()
    cmds = [["git", "diff", "--name-only", base_sha]] if base_sha else []
    cmds += [["git", "diff", "--name-only"], ["git", "diff", "--cached", "--name-only"], ["git", "ls-files", "--others", "--exclude-standard"]]
    for cmd in cmds:
        out = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True).stdout
        files.update(line.strip() for line in out.splitlines() if line.strip())
    return sorted(files)


def inspect_ui_changes(files: list[str]) -> tuple[list[str], list[str]]:
    block, warn = [], []
    for f in files:
        if not f.startswith("frontend/src/") or f.startswith("frontend/src/api/") or ".test." in f or "/tests/" in f:
            continue
        if f.endswith(UI_EXTS):
            block.append(f)
        elif f.endswith(WARN_EXTS):
            warn.append(f)
    return block, warn


def report_has_shots(paths: list[Path]) -> tuple[bool, bool]:
    has_desk = has_mob = False
    for p in paths:
        parser = ImgParser()
        parser.feed(p.read_text(encoding="utf-8", errors="ignore"))
        for src, alt in parser.imgs:
            raw = None
            if src.startswith("data:image/"):
                b64 = src.split(",", 1)[1] if "," in src else ""
                try:
                    raw = base64.b64decode(b64)
                except Exception:
                    raw = None
            elif src and not src.startswith(("http://", "https://")):
                img_path = (p.parent / src.split("?", 1)[0]).resolve()
                if img_path.is_file():
                    raw = img_path.read_bytes()
            if raw and is_valid_image(raw):
                tag = f"{src} {alt}".lower()
                if "desktop" in tag:
                    has_desk = True
                if "mobile" in tag:
                    has_mob = True
    return has_desk, has_mob


def check(version: str, skip_reason: str = "") -> int:
    if skip_reason:
        print(f"UI gate bỏ qua (--skip-ui-gate): {skip_reason}")
        return 0
    sha_file = ROOT / ".ai" / "deployed.sha"
    if not sha_file.is_file():
        print("UI gate cảnh báo: chưa có .ai/deployed.sha, bỏ qua chặn cứng lần đầu.")
        return 0
    base_sha = sha_file.read_text(encoding="utf-8").strip()
    block, warn = inspect_ui_changes(changed_files(base_sha))
    if warn:
        print("UI gate cảnh báo (tệp .ts ngoài api/):", ", ".join(warn[:5]))
    if not block:
        return 0
    pat = str(ROOT / ".ai" / f"REPORT-*{re.escape(version)}*.html")
    reports = [Path(p) for p in sorted(glob.glob(pat))]
    if not reports:
        print(f"UI gate CHẶN: có sửa UI ({len(block)} tệp) nhưng thiếu .ai/REPORT-*{version}*.html.")
        return 1
    desk, mob = report_has_shots(reports)
    if not (desk and mob):
        missing = [n for n, ok in (("desktop", desk), ("mobile", mob)) if not ok]
        print(f"UI gate CHẶN: thiếu ảnh {', '.join(missing)} (>5KB, magic bytes hợp lệ) trong {', '.join(r.name for r in reports)}.")
        return 1
    print(f"UI gate ĐẠT: tìm thấy ảnh desktop & mobile cho bản {version}.")
    return 0


if __name__ == "__main__":
    ver = sys.argv[1] if len(sys.argv) > 1 else ""
    reason = sys.argv[2] if len(sys.argv) > 2 else os.environ.get("SKIP_UI_GATE", "")
    sys.exit(check(ver, reason))
