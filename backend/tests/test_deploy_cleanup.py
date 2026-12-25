import pathlib
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "scripts"))
import deploy_when_idle as deploy


class DeployCleanupTest(unittest.TestCase):
    def test_cleanup_prunes_and_keeps_two_rollbacks(self):
        calls = []

        def fake_run(cmd, capture_output=True, text=True, check=False):
            calls.append(cmd)
            if cmd[:3] == ["docker", "images", "cascade-app"]:
                out = (
                    "2026-12-20 10:00:00 +0700 +07\tlatest\n"
                    "2026-12-19 10:00:00 +0700 +07\trollback-0.4.4\n"
                    "2026-12-18 10:00:00 +0700 +07\trollback-0.3.7\n"
                    "2026-12-17 10:00:00 +0700 +07\trollback-0.3.6"
                )
                return mock.Mock(returncode=0, stdout=out, stderr="")
            return mock.Mock(returncode=0, stdout="", stderr="")

        with mock.patch.object(deploy.subprocess, "run", side_effect=fake_run), \
             mock.patch.object(deploy, "log"):
            deploy.cleanup_docker()

        self.assertIn(["docker", "image", "prune", "-f", "--filter", "until=48h"], calls)
        self.assertIn(["docker", "builder", "prune", "-f", "--keep-storage", "20GB", "--filter", "until=48h"], calls)
        self.assertIn(["docker", "rmi", "cascade-app:rollback-0.3.6"], calls)
        self.assertNotIn(["docker", "rmi", "cascade-app:rollback-0.4.4"], calls)
        self.assertNotIn(["docker", "rmi", "cascade-app:rollback-0.3.7"], calls)
        self.assertNotIn(["docker", "rmi", "cascade-app:latest"], calls)

    def test_workers_running_counts_pgrep_matches(self):
        for code, out, want in ((0, "12\n34\n", 2), (1, "", 0), (127, "lỗi", 0)):
            done = mock.Mock(returncode=code, stdout=out, stderr="")
            with mock.patch.object(deploy.subprocess, "run", return_value=done):
                self.assertEqual(deploy.workers_running(), want)
        with mock.patch.object(deploy.subprocess, "run", side_effect=FileNotFoundError):
            self.assertEqual(deploy.workers_running(), 0)


if __name__ == "__main__":
    unittest.main()
