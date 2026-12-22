"""Dọn phiên bản cũ của kho CLI và tệp sao lưu agy để tránh đầy SSD."""
import shutil
import time

from cli_gate import SEMVER

KEEP_SECS, KEEP_VERSIONS = 7 * 86400, 2


def prune(store_dir, keep):
    """Giữ bản trong keep (tối đa KEEP_VERSIONS); bản thừa quá 7 ngày hoặc vượt giới hạn thì dọn cũ nhất trước."""
    vers = sorted((d for d in store_dir.iterdir() if d.is_dir() and SEMVER.fullmatch(d.name)),
                  key=lambda d: d.stat().st_mtime, reverse=True)
    kept = {d.name for d in vers if d.name in keep}
    for d in vers:
        if d.name in kept:
            continue
        if len(kept) < KEEP_VERSIONS and time.time() - d.stat().st_mtime <= KEEP_SECS:
            kept.add(d.name)
        else:
            shutil.rmtree(d, ignore_errors=True)


def prune_agy(host_bin):
    """Dọn tệp sao lưu agy.*.bak / agy.*.old còn sót sau khi agy update thành công."""
    for pat in ("agy.*.bak", "agy.*.old"):
        for p in host_bin.glob(pat):
            if p.is_file():
                p.unlink(missing_ok=True)
