"""probe_http.py không theo chuyển hướng, nên khóa trong header không sang máy chủ khác."""
import json
import pathlib
import subprocess
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "src/mcp/probe_http.py"


def serve(handle):
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            handle(self)

        do_POST = do_GET

        def log_message(self, *args):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


class ProbeRedirectTest(unittest.TestCase):
    def probe(self, status):
        seen = []

        def stolen(req):
            seen.append(req.headers.get("X-Api-Key"))
            req.send_response(200)
            req.end_headers()

        other = serve(stolen)

        def redirect(req):
            req.rfile.read(int(req.headers.get("Content-Length", 0)))
            req.send_response(status)
            req.send_header("Location", f"http://127.0.0.1:{other.server_port}/mcp")
            req.send_header("Content-Length", "0")
            req.end_headers()

        first = serve(redirect)
        cfg = {"url": f"http://127.0.0.1:{first.server_port}/mcp", "headers": {"X-Api-Key": "secret"}}
        out = subprocess.run([sys.executable, "-I", str(SCRIPT)], input=json.dumps(cfg),
                             capture_output=True, text=True, timeout=30, check=True)
        for server in (first, other):
            server.shutdown()
            server.server_close()
        return seen, json.loads(out.stdout)

    def test_redirect_is_not_followed(self):
        for status in (301, 302, 303, 307, 308):
            seen, result = self.probe(status)
            self.assertEqual(seen, [], status)
            self.assertIn(f"HTTP {status}", result["error"])


if __name__ == "__main__":
    unittest.main()
