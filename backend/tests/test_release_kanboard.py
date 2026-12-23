"""Mỗi nhánh minor chỉ một thẻ phát hành: bản sau comment vào thẻ cũ, kể cả thẻ đã ở Done."""
import pathlib
import subprocess
import sys
import unittest
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "scripts"))
import release_notes

CARD = "#9 [Done] Phát hành Cascade 0.20.x [DEDUP:cascade-release-0.20]"
BODY = "- a\n- b\n- c\n- d\n- e\n\nBáo cáo: .ai/REPORT-x.html\nQuyền ổn"


class ReleaseCardTest(unittest.TestCase):
    def post(self, replies, version="0.20.2", column="Done"):
        outs = [subprocess.CompletedProcess([], code, stdout=text, stderr="") for code, text in replies]
        with mock.patch.object(release_notes.subprocess, "run", side_effect=outs) as run:
            result = release_notes.post_kanboard(version, BODY, column)
        return result, [c.args[0][len(release_notes.KANBOARD):] for c in run.call_args_list]

    def test_comments_on_the_minor_card_even_when_done(self):
        result, calls = self.post([(0, f"#8 [Done] Việc khác\n{CARD}"), (0, "COMMENTED #9 (5 lines)")])
        self.assertIn("COMMENTED #9", result)
        self.assertEqual([c[0] for c in calls], ["list", "comment"])
        self.assertEqual(calls[1][1], "9")
        self.assertEqual(calls[1][3].splitlines()[:2], ["Bản v0.20.2", "Báo cáo: .ai/REPORT-x.html"])

    def test_moves_card_when_column_differs(self):
        _, calls = self.post([(0, CARD), (0, "COMMENTED #9"), (0, "MOVED #9")], column="Ready")
        self.assertEqual(calls[2], ["move", "9", "--col", "Ready"])

    def test_new_minor_creates_one_card(self):
        result, calls = self.post([(0, CARD), (0, "CREATED #12 x")], version="0.21.0")
        self.assertTrue(result.startswith("CREATED #12"))
        self.assertIn("Phát hành Cascade 0.21.x", calls[1])
        self.assertEqual(calls[1][-1], "cascade-release-0.21")

    def test_list_failure_never_creates(self):
        result, calls = self.post([(1, "mất kết nối")])
        self.assertTrue(result.startswith("LỖI"))
        self.assertEqual(len(calls), 1)


if __name__ == "__main__":
    unittest.main()
