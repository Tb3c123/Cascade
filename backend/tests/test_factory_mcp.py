"""Năm tool factory_* của MCP gọi đúng /internal/factory/* và chặn worker con."""
import json
import os
import pathlib
import sys
import unittest
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
import cascade_context_mcp as mcp
import cascade_delegate_mcp as delegate
import cascade_factory_mcp as factory

NAMES = ("factory_propose", "factory_milestone", "factory_step", "factory_gate", "factory_status")
SNAP = {"session_id": "crew_1", "title": "API", "status": "proposed", "gate": "plan_approval", "rev": 1,
        "steps": [{"id": "step_1", "stage": "qc", "role": "dev-qa-tester", "status": "running", "summary": "dài"}]}


class FactoryMcpTest(unittest.TestCase):
    def call(self, name, args, reply=(SNAP, None), thread="t1", depth="0"):
        env = {"CASCADE_THREAD_ID": thread, "CASCADE_DISPATCH_DEPTH": depth}
        with mock.patch.dict(os.environ, env), mock.patch.object(factory, "post_internal", return_value=reply) as post:
            return mcp.call(name, args), post

    def test_tools_are_registered_and_crew_is_gone(self):
        names = [t["name"] for t in mcp.handle({"method": "tools/list"})["tools"]]
        self.assertTrue(set(NAMES) <= set(names))
        self.assertFalse([n for n in names if n.startswith("crew_")])

    def test_propose_sends_no_steps_and_asks_to_wait(self):
        text, post = self.call("factory_propose", {"title": "API", "steps": [1], "thread_id": "khac"})
        post.assert_called_once_with("factory/propose", {"title": "API", "thread_id": "t1"}, 15)
        self.assertIn("chờ PO duyệt", text)

    def test_propose_and_milestone_forward_the_locked_plan(self):
        args = {"title": "API", "goal": "Khóa mục tiêu", "milestones": [{"id": "M1"}], "plan_path": ".ai/PLAN-x.html"}
        _, post = self.call("factory_propose", args)
        self.assertEqual(post.call_args.args[1], {**args, "thread_id": "t1"})
        snap = {**SNAP, "plan": {"goal": "Khóa mục tiêu"}, "crew_roles": [{"id": "dev-ba", "stage": "plan", "skills": []}]}
        text, post = self.call("factory_milestone", {"milestone_id": "M1", "status": "done", "summary": "đạt"}, (snap, None))
        self.assertEqual(post.call_args.args[:2], ("factory/milestone",
                         {"milestone_id": "M1", "status": "done", "summary": "đạt", "thread_id": "t1"}))
        self.assertEqual(json.loads(text)["crew_roles"], [{"id": "dev-ba", "stage": "plan", "permission": None}])
        self.assertEqual(json.loads(text)["plan"]["goal"], "Khóa mục tiêu")

    def test_step_drops_server_owned_fields(self):
        args = {"status": "done", "step_id": "step_1", "defects": 0, "round_no": 9, "worker_id": "w", "permission": "write"}
        text, post = self.call("factory_step", args)
        self.assertEqual(post.call_args.args[1], {"status": "done", "step_id": "step_1", "defects": 0, "thread_id": "t1"})
        self.assertNotIn("summary", json.loads(text)["steps"][0])

    def test_gate_maps_actions_and_status_handles_empty(self):
        _, post = self.call("factory_gate", {"action": "pre_commit"})
        self.assertEqual(post.call_args.args[:2], ("factory/gate", {"gate": "pre_commit", "thread_id": "t1"}))
        _, post = self.call("factory_gate", {"action": "cancel"})
        self.assertEqual(post.call_args.args[1], {"status": "cancelled", "thread_id": "t1"})
        _, post = self.call("factory_gate", {"action": "done"})
        self.assertEqual(post.call_args.args[1], {"status": "done", "thread_id": "t1"})
        text, post = self.call("factory_gate", {"action": "approve"})
        self.assertIn("Lỗi", text)
        post.assert_not_called()
        self.assertIn("chưa có", self.call("factory_status", {}, (None, None))[0])

    def test_workers_and_missing_thread_are_blocked(self):
        for name in NAMES:
            for extra in ({"depth": "1"}, {"thread": ""}):
                text, post = self.call(name, {"title": "x", "status": "done", "action": "cancel"}, **extra)
                self.assertIn("Lỗi", text)
                post.assert_not_called()

    def test_qc_result_reminds_lead_of_step_id(self):
        for ok in (True, False):
            out = delegate._result({"ok": ok, "status": "done" if ok else "error", "text": "hết", "step_id": "step_9"})
            self.assertIn("factory_step(step_id='step_9'", out)


if __name__ == "__main__":
    unittest.main()
