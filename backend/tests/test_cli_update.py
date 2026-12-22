import os
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

TMP = tempfile.mkdtemp(prefix="cli_hub_")
os.environ["CLI_HUB_DIR"], os.environ["CASCADE_DATA_DIR"] = TMP, TMP
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
import cli_update as hub


def fake_install(argv, timeout=60):
    return mock.Mock(returncode=0, stdout="", stderr="")


class SharedStore(unittest.TestCase):
    def install(self, ver, gate_error=None):
        with mock.patch.object(hub, "latest", return_value=ver), mock.patch.object(hub, "run", fake_install), \
             mock.patch.object(hub, "gate", side_effect=gate_error):
            return hub.main(["update", "codex"])

    def test_update_rollback_and_failed_gate(self):
        link = pathlib.Path(TMP) / "codex"
        self.install("1.0.0")
        self.install("1.1.0")
        self.assertIn("1.1.0", os.readlink(link))
        with self.assertRaises(hub.Failed):
            self.install("1.2.0", gate_error=hub.Failed("thiếu cờ"))
        self.assertIn("1.1.0", os.readlink(link), "bản lỗi không được dùng")
        self.assertFalse((hub.store("codex") / "1.2.0").exists())
        with mock.patch.object(hub, "version_of", return_value="1.0.0"), mock.patch.object(hub, "gate"):
            hub.main(["rollback", "codex"])
        self.assertIn("1.0.0", os.readlink(link))

    def test_interrupted_install_and_foreign_file(self):
        stale = hub.store("claude") / "2.0.0.tmp"
        stale.mkdir(parents=True)
        foreign = pathlib.Path(TMP) / "claude"
        foreign.write_text("binary của người dùng")
        with mock.patch.object(hub, "latest", return_value="2.0.0"), mock.patch.object(hub, "run", fake_install), \
             mock.patch.object(hub, "gate"):
            with self.assertRaises(hub.Failed):
                hub.main(["update", "claude"])
            self.assertEqual(foreign.read_text(), "binary của người dùng")
            foreign.unlink()
            hub.main(["update", "claude"])
        self.assertEqual(hub.current("claude"), "2.0.0")
        self.assertFalse(stale.exists())

    def test_prune_keeps_two_and_cleans_agy_backups(self):
        base = hub.store("claude")
        for idx, ver in enumerate(("3.0.1", "3.0.2", "3.0.3", "3.0.4")):
            d = base / ver
            d.mkdir(parents=True, exist_ok=True)
            os.utime(d, (1000 + idx, 1000 + idx))
        hub.prune("claude", {"3.0.4", "3.0.3"})
        left = sorted(p.name for p in base.iterdir() if p.is_dir() and p.name.startswith("3.0."))
        self.assertEqual(left, ["3.0.3", "3.0.4"])
        bak = pathlib.Path(TMP) / "agy.1.5.28.bak"
        old = pathlib.Path(TMP) / "agy.12345.old"
        live = pathlib.Path(TMP) / "agy"
        for p in (bak, old, live):
            p.write_text("x")
        hub.prune_agy()
        self.assertFalse(bak.exists())
        self.assertFalse(old.exists())
        self.assertTrue(live.exists())

    def test_rejects_unknown_commands(self):
        for argv in (["update", "rm"], ["delete", "codex"], ["update"]):
            with self.assertRaises(hub.Failed):
                hub.main(argv)


if __name__ == "__main__":
    unittest.main()
