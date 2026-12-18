"""Kit mẫu đi kèm repo công khai: không email, IP, đường dẫn của một máy cụ thể."""

import pathlib
import re
import unittest

SEED = pathlib.Path(__file__).resolve().parents[2] / "seed"
PATTERNS = {
    "email": re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.[A-Za-z0-9.-]*[a-z]{2,}"),
    "IP": re.compile(r"\b(?!127\.0\.0\.1\b|0\.0\.0\.0\b)(?:\d{1,3}\.){3}\d{1,3}\b"),
    "đường dẫn máy": re.compile(r"/mnt/|/DATA/|/home/[a-z]|/Users/[A-Za-z]|[A-Z]:\\\\Users"),
}


class SeedCleanTest(unittest.TestCase):
    def test_seed_has_no_machine_data(self):
        hits = []
        for path in sorted(SEED.rglob("*")):
            if not path.is_file():
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for name, pattern in PATTERNS.items():
                hits += [f"{path.relative_to(SEED)}: {name} {m.group(0)}" for m in pattern.finditer(text)]
        self.assertEqual(hits, [])

    def test_seed_kit_has_what_backend_reads(self):
        for rel in ("templates/DEV_TEAM_RULES.md", "dev_skills/CATALOG.md", "memory/USER.md"):
            self.assertTrue((SEED / "shared" / rel).is_file(), rel)


if __name__ == "__main__":
    unittest.main()
