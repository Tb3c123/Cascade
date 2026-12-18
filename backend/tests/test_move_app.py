"""Script dời mã Cascade: chạy thật trên cây giả trong /tmp rồi lùi lại, không đụng dữ liệu thật."""

import importlib.util
import json
import os
import pathlib
import sqlite3
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
SPEC = importlib.util.spec_from_file_location("move_app", pathlib.Path(__file__).resolve().parents[2] / "scripts/move_app.py")
move_app = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(move_app)


class MoveAppTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = pathlib.Path(self.tmp.name)
        ws = root / "ws"
        (ws / "Cascade" / ".git").mkdir(parents=True)
        (ws / "Cascade" / "project.yaml").write_text("project:\n  id: cascade\n", encoding="utf-8")
        (ws / "cascade").mkdir()
        os.symlink("../HomeNas/shared", ws / "cascade" / "kit")
        self.p = move_app.Paths(ws, root / "claude", root / "agy", root / "c.db", root / "state")
        self.p.old.mkdir(parents=True)
        (self.p.old / "sess.jsonl").write_text("{}", encoding="utf-8")
        self.p.agy.mkdir()
        self.agy = self.p.agy / "proj.json"
        uri = f"file://{self.p.src}"
        self.agy.write_text(json.dumps({"projectResources": {"resources": [{"folderUri": uri}, {"folderUri": uri + "/sub"}]}, "other": uri + "x"}), encoding="utf-8")
        (self.p.agy / "khac.json").write_text('{"folderUri": "file:///khac"}', encoding="utf-8")
        with sqlite3.connect(self.p.db) as db:
            db.execute("CREATE TABLE threads (id TEXT, workspace_path TEXT)")
            db.executemany("INSERT INTO threads VALUES (?, ?)", [("a", str(self.p.src)), ("b", str(self.p.src) + "Other"), ("c", None)])

    def tearDown(self):
        self.tmp.cleanup()

    def paths(self):
        with sqlite3.connect(self.p.db) as db:
            return dict(db.execute("SELECT id, workspace_path FROM threads"))

    def test_plan_changes_nothing(self):
        errs, steps = move_app.plan(self.p)
        self.assertEqual(errs, [])
        self.assertEqual(len(steps), 4)
        self.assertTrue(self.p.src.is_dir() and not self.p.src.is_symlink() and not self.p.dst.exists())

    def test_apply_then_rollback(self):
        before = self.agy.read_text(encoding="utf-8")
        self.assertEqual(move_app.apply(self.p), ["dir", "claude", "agy", "db"])
        self.assertTrue(self.p.src.is_symlink() and (self.p.dst / "project.yaml").is_file())
        self.assertEqual(self.p.src.resolve(), self.p.dst.resolve())
        self.assertTrue(self.p.old.is_symlink() and (self.p.new / "sess.jsonl").is_file())
        self.assertTrue((self.p.old / "sess.jsonl").is_file(), "tên cũ vẫn mở được phiên")
        res = json.loads(self.agy.read_text(encoding="utf-8"))["projectResources"]["resources"]
        self.assertEqual([r["folderUri"] for r in res], [f"file://{self.p.dst}", f"file://{self.p.dst}/sub"])
        self.assertEqual(json.loads(self.agy.read_text(encoding="utf-8"))["other"], f"file://{self.p.src}x", "chỉ đổi đúng thư mục")
        self.assertEqual(self.paths(), {"a": str(self.p.dst), "b": str(self.p.src) + "Other", "c": None})
        self.assertTrue((self.p.state / "cascade.db").is_file() and (self.p.state / "agy" / "proj.json").is_file())
        errs, _ = move_app.plan(self.p)
        self.assertTrue(errs, "chạy lần hai phải bị chặn")
        with self.assertRaises(SystemExit):
            move_app.apply(self.p)

        self.assertEqual(move_app.rollback(self.p), ["dir", "claude", "agy", "db"])
        self.assertTrue(self.p.src.is_dir() and not self.p.src.is_symlink() and not self.p.dst.exists())
        self.assertTrue(self.p.old.is_dir() and not self.p.old.is_symlink() and not self.p.new.exists())
        self.assertEqual(self.agy.read_text(encoding="utf-8"), before)
        self.assertEqual(self.paths()["a"], str(self.p.src))
        self.assertEqual(move_app.plan(self.p)[0], [], "lùi xong thì dời lại được")

    def test_blocks_when_target_exists(self):
        self.p.dst.mkdir()
        with self.assertRaises(SystemExit):
            move_app.apply(self.p)
        self.assertTrue(self.p.src.is_dir() and not self.p.src.is_symlink())
        self.assertFalse(self.p.old.is_symlink())


if __name__ == "__main__":
    unittest.main()
