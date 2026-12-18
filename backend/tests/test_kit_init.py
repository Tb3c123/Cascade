"""kit-init.sh trên cây giả trong /tmp: clone từ CASCADE_KIT_REPO, thư mục con, lỗi thì dùng kit mẫu."""

import os
import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "scripts/kit-init.sh"
SEED = pathlib.Path(__file__).resolve().parents[2] / "seed/shared"


def git(cwd, *args):
    return subprocess.run(["git", "-C", str(cwd), *args], check=True, capture_output=True, text=True).stdout.strip()


class KitInitTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        self.kit = self.root / "ws/shared"
        src = self.root / "src"
        (src / "shared/templates").mkdir(parents=True)
        (src / "shared/templates/DEV_TEAM_RULES.md").write_text("luật riêng\n", encoding="utf-8")
        (src / "README.md").write_text("repo\n", encoding="utf-8")
        git(self.root, "init", "-q", "-b", "main", str(src))
        git(src, "add", "-A")
        git(src, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "đầu")
        self.repo = str(src)

    def tearDown(self):
        self.tmp.cleanup()

    def run_init(self, **extra):
        env = {k: v for k, v in os.environ.items() if not k.startswith("CASCADE_")}
        env.update(CASCADE_SHARED_DIR=str(self.kit), CASCADE_SEED_KIT=str(SEED), **extra)
        return subprocess.run(["sh", str(SCRIPT)], env=env, capture_output=True, text=True, check=True)

    def rules(self):
        return (self.kit / "templates/DEV_TEAM_RULES.md").read_text(encoding="utf-8")

    def test_no_repo_copies_seed_as_local_git_repo(self):
        self.run_init()
        self.assertEqual(self.rules(), (SEED / "templates/DEV_TEAM_RULES.md").read_text(encoding="utf-8"))
        self.assertEqual(git(self.kit, "rev-parse", "--show-toplevel"), str(self.kit.resolve()))
        self.assertEqual(git(self.kit, "status", "--porcelain"), "")
        self.assertEqual(git(self.kit, "remote"), "")

    def test_clone_whole_repo(self):
        self.run_init(CASCADE_KIT_REPO=self.repo)
        self.assertTrue((self.kit / "README.md").is_file())
        self.assertEqual(git(self.kit, "remote", "get-url", "origin"), self.repo)

    def test_clone_subdir_links_kit_into_repo(self):
        self.run_init(CASCADE_KIT_REPO=self.repo, CASCADE_KIT_SUBDIR="shared/")
        self.assertTrue(self.kit.is_symlink())
        self.assertEqual(os.readlink(self.kit), ".cascade-kit/shared")
        self.assertEqual(self.rules(), "luật riêng\n")
        self.assertEqual(git(self.kit, "rev-parse", "--show-toplevel"), str((self.root / "ws/.cascade-kit").resolve()))

    def test_bad_repo_falls_back_to_seed(self):
        out = self.run_init(CASCADE_KIT_REPO=str(self.root / "khong-co"))
        self.assertIn("dùng kit mẫu", out.stderr)
        self.assertTrue((self.kit / "dev_skills/CATALOG.md").is_file())
        self.assertFalse((self.root / "ws/.cascade-kit").exists())

    def test_missing_subdir_falls_back_and_cleans_clone(self):
        out = self.run_init(CASCADE_KIT_REPO=self.repo, CASCADE_KIT_SUBDIR="khong-co")
        self.assertIn("không có thư mục khong-co", out.stderr)
        self.assertFalse((self.root / "ws/.cascade-kit").exists())
        self.assertFalse(self.kit.is_symlink())

    def test_existing_kit_is_left_alone(self):
        self.kit.mkdir(parents=True)
        (self.kit / "x.md").write_text("của tôi\n", encoding="utf-8")
        self.run_init(CASCADE_KIT_REPO=self.repo)
        self.assertEqual(sorted(p.name for p in self.kit.iterdir()), ["x.md"])
        self.assertFalse((self.kit / ".git").exists())


if __name__ == "__main__":
    unittest.main()
