"""Ba tool lịch chạy gọi đúng /internal/schedules/*, đổi giờ Việt Nam và báo lỗi dễ hiểu."""
import json
import os
import pathlib
import sys
import unittest
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
import cascade_context_mcp as mcp
import cascade_schedule_mcp as sched

# 1798160400 = 08:00 25/12/2026 giờ Việt Nam.
ITEM = {"id": "sch_1", "title": "Dung lượng", "enabled": True, "cron_expr": "0 8 * * *", "prompt": "dài",
        "next_run_at": 1798160400, "last_run_at": None, "last_error": None, "fail_streak": 0}


class ScheduleMcpTest(unittest.TestCase):
    def call(self, name, args, reply, thread="t1"):
        with mock.patch.dict(os.environ, {"CASCADE_THREAD_ID": thread}), \
                mock.patch.object(sched, "post_internal", return_value=reply) as post:
            return mcp.call(name, args), post

    def test_tools_are_registered(self):
        names = [t["name"] for t in mcp.handle({"method": "tools/list"})["tools"]]
        self.assertTrue({"schedule_create", "schedule_list", "schedule_manage"} <= set(names))

    def test_create_cron_sends_caller_and_returns_vietnam_time(self):
        args = {"title": "Dung lượng", "prompt": "Kiểm tra ổ đĩa", "cron_expr": "0 8 * * *", "caller_thread_id": "khac"}
        text, post = self.call("schedule_create", args, ({"item": ITEM}, None))
        post.assert_called_once_with("schedules/create", {
            "title": "Dung lượng", "prompt": "Kiểm tra ổ đĩa", "cron_expr": "0 8 * * *", "caller_thread_id": "t1"}, 15)
        out = json.loads(text)
        self.assertEqual((out["id"], out["next_run"], out["last_run"]), ("sch_1", "2026-12-25 08:00", None))
        self.assertNotIn("prompt", out)

    def test_create_once_converts_time(self):
        base = {"title": "Nhắc", "prompt": "x"}
        _, post = self.call("schedule_create", {**base, "run_at": "2026-12-25 08:00"}, ({"item": ITEM}, None))
        self.assertEqual(post.call_args.args[1]["run_once_at"], 1798160400)
        with mock.patch.object(sched.time, "time", return_value=1000.9):
            _, post = self.call("schedule_create", {**base, "delay_minutes": 30}, ({"item": ITEM}, None))
        self.assertEqual(post.call_args.args[1]["run_once_at"], 2800)

    def test_create_rejects_bad_input_before_calling_server(self):
        base = {"title": "Nhắc", "prompt": "x"}
        for extra, word in [({}, "đúng một"), ({"cron_expr": "0 8 * * *", "delay_minutes": 5}, "đúng một"),
                            ({"run_at": "8h sáng mai"}, "YYYY-MM-DD")]:
            text, post = self.call("schedule_create", {**base, **extra}, (None, None))
            self.assertIn(word, text)
            post.assert_not_called()
        text, post = self.call("schedule_create", {**base, "delay_minutes": 5}, (None, None), thread="")
        self.assertIn("CASCADE_THREAD_ID", text)
        post.assert_not_called()

    def test_list_and_manage(self):
        text, _ = self.call("schedule_list", {}, ({"items": [ITEM]}, None))
        self.assertEqual(json.loads(text)[0]["title"], "Dung lượng")
        self.assertIn("Chưa có", self.call("schedule_list", {}, ({"items": []}, None))[0])
        self.assertEqual(self.call("schedule_list", {}, (None, "Lỗi HTTP 401"))[0], "Lỗi HTTP 401")
        text, post = self.call("schedule_manage", {"id": "sch_1", "action": "disable"}, ({"item": {**ITEM, "enabled": False}}, None))
        post.assert_called_once_with("schedules/manage", {"id": "sch_1", "action": "disable"}, 15)
        self.assertFalse(json.loads(text)["enabled"])
        self.assertIn("Đã xóa", self.call("schedule_manage", {"id": "sch_1", "action": "delete"}, ({"ok": True}, None))[0])


if __name__ == "__main__":
    unittest.main()
