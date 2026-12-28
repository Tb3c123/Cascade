"""Tải skill: URL đầu và mọi lần chuyển hướng phải là https tới GitHub."""
import importlib.util
import pathlib
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "src/skills/fetch_http.py"
spec = importlib.util.spec_from_file_location("fetch_http", SCRIPT)
fetch_http = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetch_http)
HOSTS = ["github.com", "raw.githubusercontent.com"]


class FetchHostTest(unittest.TestCase):
    def test_rejects_redirect_outside_github(self):
        handler = fetch_http.CheckedRedirect(HOSTS)
        for url in ("https://evil.com/x", "http://github.com/x", "https://github.com@evil.com/x", "file:///etc/passwd"):
            with self.assertRaises(ValueError, msg=url):
                handler.redirect_request(None, None, 302, "Found", {}, url)

    def test_allows_only_listed_https_hosts(self):
        self.assertTrue(fetch_http.allowed("https://raw.githubusercontent.com/o/r/main/SKILL.md", HOSTS))
        self.assertFalse(fetch_http.allowed("https://github.com.evil.com/a", HOSTS))
        with self.assertRaises(ValueError):
            fetch_http.fetch({"url": "https://example.com/a", "hosts": HOSTS, "max": 10})


if __name__ == "__main__":
    unittest.main()
