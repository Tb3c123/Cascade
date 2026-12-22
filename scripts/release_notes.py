"""Ràng buộc phát hành: bản nào deploy cũng phải có CHANGELOG và thẻ Kanboard."""
import re
import subprocess

PROJECT_ID = "6"
KANBOARD = ["docker", "exec", "homenas-watchdog", "python3", "-m", "shared.tools.kanboard_client.cli", "--project-id", PROJECT_ID]

def section(root, version):
    """Nội dung mục "## [version]" trong CHANGELOG.md; None nếu chưa viết."""
    text = (root / "CHANGELOG.md").read_text(encoding="utf-8") if (root / "CHANGELOG.md").exists() else ""
    m = re.search(rf"^## \[{re.escape(version)}\][^\n]*\n(.*?)(?=^## |\Z)", text, re.MULTILINE | re.DOTALL)
    return (m.group(1).strip() or None) if m else None

def post_kanboard(version, body, column="Done"):
    # Không truyền --author: project 6 không có thành viên, gán người thì Kanboard từ chối.
    out = subprocess.run([*KANBOARD, "create", "--title", f"Phát hành v{version}", "--desc", body,
                          "--col", column, "--dedup-key", f"cascade-v{version}"],
                         capture_output=True, text=True, timeout=60, check=False)
    result = (out.stdout or out.stderr).strip()
    ok = out.returncode == 0 and re.match(r"(CREATED #\d|DEDUP_UPDATED|QUEUED_OFFLINE)", result)
    return result[:200] if ok else f"LỖI ghi Kanboard: {result[-200:]}"

def report_for(root, version):
    """Tệp .ai/**/REPORT*.html cho bản này (kế hoạch không tính); None nếu chưa có.
    Ưu tiên tệp mang số bản trong tên, rồi tệp mới sửa nhất: báo cáo bản trước hay nhắc bản sau ở mục "Tiếp theo"."""
    ai = root / ".ai"
    pat = re.compile(rf"(?<![\d.]){re.escape(version)}(?![\d])")
    found = sorted(ai.rglob("REPORT*.html")) if ai.is_dir() else []
    for p in sorted(found, key=lambda p: (not pat.search(p.name), -p.stat().st_mtime)):
        try:
            if pat.search(p.read_text(encoding="utf-8", errors="replace")):
                return p.relative_to(root)
        except OSError:
            continue
    return None

def report_line(root, version):
    p = report_for(root, version)
    return f"Báo cáo: {p}" if p else f"⚠ Thiếu báo cáo HTML cho bản {version}"

def warn_missing_report(root, version, memory_cli):
    """Chỉ cảnh báo, không chặn deploy (PO 18/12); ghi vào memory để agent nhớ lần sau."""
    msg = (f"CẢNH BÁO: chưa có .ai/REPORT*.html nhắc bản {version}. "
           "Viết báo cáo HTML theo skill html-report rồi nhắc đường dẫn trong chat; deploy vẫn chạy.")
    if memory_cli.is_file():
        fact = f"Bản {version} được deploy khi chưa có báo cáo HTML; xong việc phải viết .ai/REPORT-<việc>.html trước khi deploy."
        subprocess.run(["python3", str(memory_cli), "add", "--dept", "cascade", "--fact", fact],
                       capture_output=True, text=True, timeout=60, check=False)
    return msg
