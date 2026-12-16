"""Ràng buộc phát hành: bản nào deploy cũng phải có CHANGELOG và thẻ Kanboard."""
import re, subprocess

PROJECT_ID = "6"
KANBOARD = ["docker", "exec", "homenas-watchdog", "python3", "-m", "shared.tools.kanboard_client.cli", "--project-id", PROJECT_ID]

def section(root, version):
    """Nội dung mục "## [version]" trong CHANGELOG.md; None nếu chưa viết."""
    text = (root / "CHANGELOG.md").read_text(encoding="utf-8") if (root / "CHANGELOG.md").exists() else ""
    m = re.search(rf"^## \[{re.escape(version)}\][^\n]*\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    return (m.group(1).strip() or None) if m else None

def post_kanboard(version, body, column="Done"):
    # Không truyền --author: project 6 không có thành viên, gán người thì Kanboard từ chối.
    out = subprocess.run([*KANBOARD, "create", "--title", f"Phát hành v{version}", "--desc", body,
                          "--col", column, "--dedup-key", f"cascade-v{version}"],
                         capture_output=True, text=True, timeout=60, check=False)
    result = (out.stdout or out.stderr).strip()
    ok = out.returncode == 0 and re.match(r"(CREATED #\d|DEDUP_UPDATED|QUEUED_OFFLINE)", result)
    return result[:200] if ok else f"LỖI ghi Kanboard: {result[-200:]}"
