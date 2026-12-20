"""Script deploy chỉ cảnh báo khi thiếu báo cáo HTML của bản đang phát hành, và ghi vào memory."""

import pathlib
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "scripts"))
import release_notes  # noqa: E402


class ReportCheckTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        (self.root / ".ai/artifacts").mkdir(parents=True)

    def tearDown(self):
        self.tmp.cleanup()

    def test_only_reports_naming_the_version_count(self):
        (self.root / ".ai/PLAN-0.7.1.html").write_text("kế hoạch 0.7.1", encoding="utf-8")
        (self.root / ".ai/REPORT-cu.html").write_text("bản 0.7.10 và 10.7.1", encoding="utf-8")
        self.assertIsNone(release_notes.report_for(self.root, "0.7.1"))
        self.assertIn("Thiếu báo cáo", release_notes.report_line(self.root, "0.7.1"))
        (self.root / ".ai/artifacts/REPORT-moi.html").write_text("Phát hành 0.7.1 xong", encoding="utf-8")
        self.assertEqual(str(release_notes.report_for(self.root, "0.7.1")), ".ai/artifacts/REPORT-moi.html")

    def test_prefers_report_named_for_the_version(self):
        (self.root / ".ai/REPORT-0.7.3.html").write_text("bản 0.7.3. Tiếp theo: 0.7.4", encoding="utf-8")
        (self.root / ".ai/REPORT-0.7.4.html").write_text("bản 0.7.4", encoding="utf-8")
        self.assertEqual(str(release_notes.report_for(self.root, "0.7.4")), ".ai/REPORT-0.7.4.html")

    def test_warning_writes_memory_fact(self):
        log = self.root / "mem.log"
        cli = self.root / "cli.py"
        cli.write_text(f"import sys\nopen({str(log)!r}, 'a').write(' '.join(sys.argv[1:]))\n", encoding="utf-8")
        msg = release_notes.warn_missing_report(self.root, "0.7.1", cli)
        self.assertIn("deploy vẫn chạy", msg)
        self.assertIn("--dept cascade --fact Bản 0.7.1", log.read_text(encoding="utf-8"))
        self.assertIn("CẢNH BÁO", release_notes.warn_missing_report(self.root, "0.7.1", self.root / "khong-co.py"))


if __name__ == "__main__":
    unittest.main()
