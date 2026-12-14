import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(__file__), "..", "scripts", "omnichat_context_mcp.py")


class ContextMcpTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = self.tmp.name
        self.ws = os.path.join(t, "ws")
        os.makedirs(os.path.join(self.ws, "memory"))
        open(os.path.join(self.ws, "AGENTS.md"), "w").write("luat-goc")
        db = sqlite3.connect(os.path.join(t, "o.db"))
        db.execute("CREATE TABLE messages(thread_id, seq, role, content)")
        for i in range(10):
            db.execute("INSERT INTO messages VALUES('t1',?,?,?)", (i, "user", f"msg{i}"))
        db.commit()
        db.close()
        self.env = dict(os.environ, OMNICHAT_DB_PATH=os.path.join(t, "o.db"), OMNICHAT_DATA_DIR=t,
                        OMNICHAT_WORKSPACE_ID="w1", OMNICHAT_WORKSPACE_DIR=self.ws, OMNICHAT_THREAD_ID="t1")

    def tearDown(self):
        self.tmp.cleanup()

    def rpc(self, *reqs):
        inp = "\n".join(json.dumps({"jsonrpc": "2.0", "id": i, **r}) for i, r in enumerate(reqs, 1))
        out = subprocess.run([sys.executable, SCRIPT], input=inp, capture_output=True, text=True, env=self.env)
        return [json.loads(x) for x in out.stdout.splitlines()]

    def call(self, name, **args):
        r = self.rpc({"method": "tools/call", "params": {"name": name, "arguments": args}})
        return r[0]["result"]["content"][0]["text"]

    def test_initialize_and_list(self):
        r = self.rpc({"method": "initialize"}, {"method": "tools/list"})
        self.assertEqual(r[0]["result"]["protocolVersion"], "2024-11-05")
        self.assertEqual(len(r[1]["result"]["tools"]), 3)

    def test_workspace_context(self):
        self.assertIn("luat-goc", self.call("get_workspace_context"))

    def test_handoff_last_eight_and_note(self):
        text = self.call("get_thread_handoff")
        self.assertIn("msg9", text)
        self.assertIn("msg2", text)
        self.assertNotIn("msg1", text)
        self.call("save_handoff_note", summary="xong A", next_steps="làm B")
        note = os.path.join(self.tmp.name, "runs", "t1", "handoff_note.md")
        self.assertIn("làm B", open(note, encoding="utf-8").read())


if __name__ == "__main__":
    unittest.main()
