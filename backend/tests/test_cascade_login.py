"""cascade-login với 3 CLI giả trên PATH: bỏ qua CLI đã đăng nhập, gọi đúng lệnh đăng nhập chính chủ."""

import os
import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "scripts/cascade-login"
FAKE = """#!/bin/sh
echo "{name} $*" >> "$LOG"
case "{name} $*" in
  "agy login --status"|"codex login status") [ -f "$DIR/{name}.ok" ] ;;
  "claude auth status --json") [ -f "$DIR/claude.ok" ] && echo '{{"loggedIn": true}}' || echo '{{"loggedIn": false}}' ;;
  "agy login --no-browser"|"claude auth login"|"codex login --device-auth") touch "$DIR/{name}.ok" ;;
esac
"""


class CascadeLoginTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = pathlib.Path(self.tmp.name)
        for name in ("agy", "claude", "codex"):
            p = self.dir / name
            p.write_text(FAKE.format(name=name), encoding="utf-8")
            p.chmod(0o755)
        self.log = self.dir / "log"

    def tearDown(self):
        self.tmp.cleanup()

    def run_login(self, *args):
        env = dict(os.environ, PATH=f"{self.dir}:{os.environ['PATH']}", LOG=str(self.log), DIR=str(self.dir))
        return subprocess.run(["sh", str(SCRIPT), *args], env=env, capture_output=True, text=True, check=False)

    def calls(self):
        return self.log.read_text(encoding="utf-8").splitlines() if self.log.exists() else []

    def test_logs_in_only_missing_clis(self):
        (self.dir / "claude.ok").touch()
        out = self.run_login()
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        logins = [c for c in self.calls() if c in ("agy login --no-browser", "claude auth login", "codex login --device-auth")]
        self.assertEqual(logins, ["agy login --no-browser", "codex login --device-auth"])
        self.assertIn("✓ claude đã đăng nhập.", out.stdout)

    def test_force_one_cli_and_warn_codex(self):
        (self.dir / "codex.ok").touch()
        out = self.run_login("-f", "codex")
        self.assertEqual(out.returncode, 0)
        self.assertIn("codex login --device-auth", self.calls())
        self.assertIn("bị đăng xuất ngay", out.stdout)
        self.assertFalse(any(c.startswith(("agy", "claude")) for c in self.calls()))

    def test_unknown_cli_fails(self):
        out = self.run_login("gemini")
        self.assertEqual(out.returncode, 1)
        self.assertIn("Không biết CLI", out.stdout)

    def test_status_only_never_logs_in(self):
        (self.dir / "agy.ok").touch()
        out = self.run_login("-s")
        self.assertEqual(out.returncode, 1)
        self.assertIn("✓ agy đã đăng nhập.", out.stdout)
        self.assertIn("✗ codex chưa đăng nhập.", out.stdout)
        self.assertFalse(any("login --" in c and "status" not in c for c in self.calls()))

    def test_menu_runs_only_login_flows(self):
        """Menu chế độ "Chỉ đăng nhập": chọn 1 đăng nhập claude, lựa chọn lạ không chạy gì, 0 thoát."""
        menu = SCRIPT.with_name("cascade-login-menu")
        link = self.dir / "cascade-login"
        link.symlink_to(SCRIPT)
        env = dict(os.environ, PATH=f"{self.dir}:{os.environ['PATH']}", LOG=str(self.log), DIR=str(self.dir))
        out = subprocess.run(["sh", str(menu)], input="1\nls /\n0\n", env=env, capture_output=True, text=True, check=False, timeout=20)
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertIn("claude auth login", self.calls())
        self.assertIn("Chỉ chọn 0–4.", out.stdout)
        self.assertNotIn("etc\n", out.stdout, "lựa chọn lạ không được chạy như lệnh")


if __name__ == "__main__":
    unittest.main()
