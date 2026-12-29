"""Ba tool Bàn tròn của MCP gọi đúng /internal/crew/* kèm token và thread id."""
import json
import os
import pathlib
import sys
import unittest
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
import cascade_context_mcp as mcp
import cascade_crew_mcp as crew

SNAP = {"session": {"id": "crew_1", "title": "API", "status": "proposed", "est_rounds": 4},
        "cli_quotas": [{"cli": "claude", "h5_used_pct": 42.0, "over_threshold": False}],
        "members": [{"name": "Marcus", "role": "backend", "cli": "claude", "state": "standby", "id": "cm"}],
        "messages": [{"from_name": "Arthur", "to_name": "Marcus", "kind": "assign", "content": f"m{i}"} for i in range(9)]}


class CrewMcpTest(unittest.TestCase):
    def call(self, name, args, reply, thread="t1"):
        with mock.patch.dict(os.environ, {"CASCADE_THREAD_ID": thread}), \
                mock.patch.object(crew, "post_internal", return_value=reply) as post:
            return mcp.call(name, args), post

    def test_tools_are_registered(self):
        names = [t["name"] for t in mcp.handle({"method": "tools/list"})["tools"]]
        for name in ("crew_propose", "crew_send", "crew_status"):
            self.assertIn(name, names)

    def test_propose_returns_quota_without_history(self):
        members = [{"role": "backend", "cli": "claude"}]
        text, post = self.call("crew_propose", {"title": "API", "members": members}, (SNAP, None))
        post.assert_called_once_with("crew/propose", {"title": "API", "members": members, "thread_id": "t1"}, 15)
        out = json.loads(text)
        self.assertEqual((out["cli_quotas"], out["members"][0]["name"]), (SNAP["cli_quotas"], "Marcus"))
        self.assertNotIn("est_quota_pct", out)
        self.assertNotIn("messages", out)

    def test_send_forwards_fields_and_reports_escalation(self):
        args = {"from_name": "Devon", "to_name": "Marcus", "kind": "bugfix", "content": "x", "thread_id": "khac"}
        text, post = self.call("crew_send", args, ({"to_name": "Arthur", "escalated": True, "content": "dài"}, None))
        self.assertEqual(post.call_args.args[0], "crew/send")
        self.assertEqual(post.call_args.args[1]["thread_id"], "t1")
        self.assertTrue(json.loads(text)["escalated"])
        self.assertNotIn("content", json.loads(text))

    def test_status_keeps_last_six_and_handles_empty_and_errors(self):
        text, _ = self.call("crew_status", {}, (SNAP, None))
        self.assertEqual([m["content"] for m in json.loads(text)["messages"]], [f"m{i}" for i in range(3, 9)])
        self.assertIn("chưa có", self.call("crew_status", {}, (None, None))[0])
        self.assertEqual(self.call("crew_status", {}, (None, "Lỗi HTTP 401"))[0], "Lỗi HTTP 401")
        old = {k: v for k, v in SNAP.items() if k != "cli_quotas"}
        self.assertNotIn("cli_quotas", json.loads(self.call("crew_status", {}, (old, None))[0]))
        text, post = self.call("crew_status", {}, (SNAP, None), thread="")
        self.assertIn("CASCADE_THREAD_ID", text)
        post.assert_not_called()


if __name__ == "__main__":
    unittest.main()
