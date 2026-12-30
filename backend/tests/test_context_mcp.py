import json
import os
import pathlib
import sqlite3
import subprocess
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer

SCRIPT = os.path.join(os.path.dirname(__file__), "..", "scripts", "cascade_context_mcp.py")


class ContextMcpTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = self.tmp.name
        self.ws = os.path.join(t, "ws")
        os.makedirs(os.path.join(self.ws, "memory"))
        pathlib.Path(self.ws, "AGENTS.md").write_text("luat-goc", encoding="utf-8")
        db = sqlite3.connect(os.path.join(t, "o.db"))
        db.execute("CREATE TABLE messages(thread_id, seq, role, content)")
        for i in range(10):
            db.execute("INSERT INTO messages VALUES('t1',?,?,?)", (i, "user", f"msg{i}"))
        db.commit()
        db.close()
        base = {k: v for k, v in os.environ.items() if not k.startswith("CASCADE_")}
        self.env = dict(base, CASCADE_DB_PATH=os.path.join(t, "o.db"), CASCADE_DATA_DIR=t,
                        CASCADE_WORKSPACE_ID="w1", CASCADE_WORKSPACE_DIR=self.ws, CASCADE_THREAD_ID="t1")

    def tearDown(self):
        self.tmp.cleanup()

    def rpc(self, *reqs):
        inp = "\n".join(json.dumps({"jsonrpc": "2.0", "id": i, **r}) for i, r in enumerate(reqs, 1))
        out = subprocess.run([sys.executable, SCRIPT], input=inp, capture_output=True, text=True, env=self.env, check=False)
        return [json.loads(x) for x in out.stdout.splitlines()]

    def call(self, name, **args):
        r = self.rpc({"method": "tools/call", "params": {"name": name, "arguments": args}})
        return r[0]["result"]["content"][0]["text"]

    def test_initialize_and_list(self):
        r = self.rpc({"method": "initialize"}, {"method": "tools/list"})
        self.assertEqual(r[0]["result"]["protocolVersion"], "2024-11-05")
        names = [t["name"] for t in r[1]["result"]["tools"]]
        self.assertEqual(names, ["get_workspace_context", "get_thread_handoff", "save_handoff_note",
                                 "save_workspace_context", "get_cli_budget", "delegate_to_cli", "wait_delegate", "cascade_ask_question",
                                 "search_chat_history", "read_chat_history", "schedule_create", "schedule_list", "schedule_manage",
                                 "factory_propose", "factory_milestone", "factory_step", "factory_gate",
                                 "factory_status"])

    def test_delegate_schema_supports_target_dispatch(self):
        tools = self.rpc({"method": "tools/list"})[0]["result"]["tools"]
        schema = next(t for t in tools if t["name"] == "delegate_to_cli")["inputSchema"]["properties"]
        self.assertEqual(schema["cli"]["enum"], ["auto", "agy", "claude", "codex"])
        self.assertEqual(schema["workspace_id"], {"type": "string"})

    def test_workspace_context(self):
        self.assertIn("luat-goc", self.call("get_workspace_context"))

    def test_handoff_last_eight_and_note(self):
        text = self.call("get_thread_handoff")
        self.assertIn("msg9", text)
        self.assertIn("msg2", text)
        self.assertNotIn("msg1", text)
        self.call("save_handoff_note", summary="xong A", next_steps="làm B")
        note = os.path.join(self.tmp.name, "runs", "t1", "handoff_note.md")
        self.assertIn("làm B", pathlib.Path(note).read_text(encoding="utf-8"))

    def test_save_workspace_context(self):
        self.call("save_workspace_context", summary="tien do X", decisions="chon Y")
        ctx = os.path.join(self.tmp.name, "workspaces", "w1", "context.md")
        self.assertIn("chon Y", pathlib.Path(ctx).read_text(encoding="utf-8"))
        self.assertIn("tien do X", self.call("get_workspace_context"))

    def test_delegate_and_question_need_internal_url(self):
        msg = self.call("delegate_to_cli", cli="claude", role="dev", prompt="x")
        self.assertIn("CASCADE_INTERNAL_URL", msg)
        self.assertIn("job_id", self.call("wait_delegate", job_id="nope"))
        self.assertIn("Thiếu", self.call("cascade_ask_question", questions=[]))
        self.assertIn("CASCADE_INTERNAL_URL", self.call("cascade_ask_question", questions=[{"question": "Q?"}]))

    def serve(self, reply=None):
        seen = []

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                seen.append((self.path, self.headers["X-Internal-Token"], body))
                self.send_response(200)
                self.end_headers()
                self.wfile.write(json.dumps(reply or {"text": "xong", "quota_rotate_pct": 80}).encode())

            def log_message(self, *_args):
                pass

        srv = HTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.addCleanup(srv.server_close)
        self.addCleanup(srv.shutdown)
        self.env.update(CASCADE_INTERNAL_URL=f"http://127.0.0.1:{srv.server_port}/internal/delegate",
                        CASCADE_INTERNAL_TOKEN="tok", NO_PROXY="127.0.0.1")
        return seen

    def test_get_cli_budget(self):
        seen = self.serve()
        self.env.update(CASCADE_CLI="claude", CASCADE_DISPATCH_DEPTH="1")
        self.assertEqual(json.loads(self.call("get_cli_budget"))["quota_rotate_pct"], 80)
        self.assertEqual(seen, [("/internal/cli_budget", "tok", {"caller_cli": "claude", "dispatch_depth": 1})])

    def test_delegate_forwards_tier_and_task_group(self):
        seen = self.serve()
        self.assertEqual(self.call("delegate_to_cli", cli="auto", role="dev", prompt="x", tier="deep", task_group="review"), "xong")
        path, _, body = seen[0]
        self.assertEqual((path, body["cli"], body["tier"], body["task_group"]), ("/internal/delegate", "auto", "deep", "review"))

    def test_parallel_delegate_sends_async_scope_and_job_ids(self):
        jobs = {"jobs": [{"job_id": "job_a", "status": "done", "text": "be xong"}, {"job_id": "job_b", "status": "running"}]}
        seen = self.serve({"job_id": "job_a", "worker_id": "w-1", **jobs})
        started = self.call("delegate_to_cli", cli="claude", role="dev", prompt="x", wait=False, scope=["backend/"])
        self.assertIn("DELEGATE_STARTED job_id=job_a", started)
        self.assertEqual((seen[0][2]["async"], seen[0][2]["scope"]), (True, ["backend/"]))
        text = self.call("wait_delegate", job_ids=["job_a", "job_b"])
        self.assertIn("be xong", text)
        self.assertIn("DELEGATE_RUNNING job_id=job_b", text)
        self.assertEqual((seen[1][0], seen[1][2]["job_ids"], seen[1][2]["thread_id"]),
                         ("/internal/delegate/wait", ["job_a", "job_b"], "t1"))


if __name__ == "__main__":
    unittest.main()
