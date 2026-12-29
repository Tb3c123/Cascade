import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(__file__), "..", "scripts", "cascade_context_mcp.py")


class RestrictedMcpTest(unittest.TestCase):
    def test_restricted_mode_exposes_nothing(self):
        with tempfile.TemporaryDirectory() as t:
            pathlib.Path(t, "AGENTS.md").write_text("luat-goc", encoding="utf-8")
            env = dict(os.environ, CASCADE_RESTRICTED="1", CASCADE_DATA_DIR=t, CASCADE_WORKSPACE_ID="w1",
                       CASCADE_WORKSPACE_DIR=t, CASCADE_THREAD_ID="t1",
                       CASCADE_INTERNAL_URL="http://127.0.0.1:9/internal/delegate", CASCADE_INTERNAL_TOKEN="tok")
            names = ["get_workspace_context", "save_workspace_context", "get_thread_handoff",
                     "save_handoff_note", "delegate_to_cli", "schedule_create",
                     "search_chat_history", "read_chat_history"]
            reqs = [{"method": "tools/list"}] + [
                {"method": "tools/call", "params": {"name": n, "arguments": {"summary": "x", "query": "x", "ref": "t1#1"}}} for n in names]
            inp = "\n".join(json.dumps({"jsonrpc": "2.0", "id": i, **r}) for i, r in enumerate(reqs))
            out = subprocess.run([sys.executable, SCRIPT], input=inp, capture_output=True, text=True, env=env, check=False)
            res = [json.loads(x)["result"] for x in out.stdout.splitlines()]
            self.assertEqual(res[0], {"tools": []})
            self.assertEqual(len(res), len(reqs))
            for r in res[1:]:
                self.assertTrue(r["isError"])
                self.assertIn("bị chặn trong chế độ remote bị hạn chế", r["content"][0]["text"])
                self.assertNotIn("luat-goc", r["content"][0]["text"])
            self.assertEqual(os.listdir(t), ["AGENTS.md"])


if __name__ == "__main__":
    unittest.main()
