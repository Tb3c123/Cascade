"""delegate_to_cli / wait_delegate giữ nguyên ok, cancelled, status và không báo lỗi giả khi worker còn chạy."""
import os
import pathlib
import sys
import unittest
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
import cascade_delegate_mcp as mcp

STOPPED = {"ok": False, "cancelled": True, "status": "cancelled", "worker_id": "w-1", "text": "dở dang"}
FAILED = {"ok": False, "cancelled": False, "status": "error", "worker_id": "w-2", "text": "hết quota"}


class DelegateMcpTest(unittest.TestCase):
    def call(self, reply, fn, *args, **kwargs):
        with mock.patch.dict(os.environ, {"CASCADE_THREAD_ID": "t1", "CASCADE_DISPATCH_DEPTH": "0"}), \
                mock.patch.object(mcp, "post_internal", return_value=reply) as post:
            return fn(*args, **kwargs), post

    def delegate(self, reply, **extra):
        return self.call(reply, mcp.delegate_cli, {"cli": "claude", "role": "dev", "prompt": "x", **extra})

    def test_success_returns_plain_text(self):
        text, _ = self.delegate(({"ok": True, "cancelled": False, "status": "done", "text": "xong"}, None))
        self.assertEqual(text, "xong")

    def test_stopped_and_failed_workers_keep_their_flags(self):
        for data, flags in ((STOPPED, "ok=false cancelled=true status=cancelled"), (FAILED, "ok=false cancelled=false status=error")):
            text, _ = self.delegate((data, None))
            self.assertIn(flags, text)
            self.assertIn(f"worker_id={data['worker_id']}", text)
            self.assertIn(data["text"], text)
        old_server = {k: v for k, v in STOPPED.items() if k != "status"}
        self.assertIn("status=cancelled", self.delegate((old_server, None))[0])

    def test_unfinished_sync_call_hands_back_a_job_before_http_times_out(self):
        text, post = self.delegate(({"status": "running", "job_id": "job_a", "worker_id": "w-1"}, None))
        self.assertIn("DELEGATE_RUNNING job_id=job_a", text)
        _, body, timeout = post.call_args.args
        self.assertLess(body["wait_secs"], timeout)
        self.assertLess(timeout, 180)

    def test_wait_reports_each_job(self):
        jobs = {"jobs": [{**STOPPED, "job_id": "job_a"}, {"job_id": "job_b", "status": "done", "ok": True, "text": "be xong"},
                         {"job_id": "job_c", "status": "lost", "ok": False, "text": "job không còn"}]}
        text, post = self.call((jobs, None), mcp.wait_delegate, job_ids=["job_a", "job_b", "job_c", "la"])
        self.assertEqual(post.call_args.args[1]["job_ids"], ["job_a", "job_b", "job_c"])
        self.assertIn("cancelled=true status=cancelled", text)
        self.assertIn("## job_b\nbe xong", text)
        self.assertIn("status=lost", text)
        self.assertIn("Không tìm thấy job_id=la", text)

    def test_http_error_is_passed_through(self):
        self.assertEqual(self.delegate((None, "Lỗi HTTP 409: bận"))[0], "Lỗi HTTP 409: bận")


if __name__ == "__main__":
    unittest.main()
