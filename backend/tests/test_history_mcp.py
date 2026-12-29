"""MCP lịch sử chat: gọi đúng route nội bộ, không gửi workspace, và mục lục chặng trong get_thread_handoff."""
import json
import os
import pathlib
import sqlite3
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "scripts"))
import cascade_context_mcp as mcp
import cascade_history_mcp as history


def call(name, **args):
    res = mcp.handle({"method": "tools/call", "params": {"name": name, "arguments": args}})
    return res["content"][0]["text"]


class HistoryMcpTest(unittest.TestCase):
    def test_search_and_read_send_only_the_calling_thread(self):
        seen = []

        def post(path, payload, _timeout):
            seen.append((path, payload))
            return {"items": [{"title": "Đường"}]}, None

        env = {"CASCADE_THREAD_ID": "thr_me", "CASCADE_WORKSPACE_ID": "du-an-khac"}
        with mock.patch.object(history, "post_internal", post), mock.patch.dict(os.environ, env):
            text = call("search_chat_history", query="đường", scope="chat", limit="3", workspace_id="lạ")
            call("read_chat_history", ref="thr_a#4", around=1, thread_id="thr_a")
        self.assertEqual(text, '{"items":[{"title":"Đường"}]}')
        self.assertEqual(seen, [
            ("history/search", {"query": "đường", "scope": "chat", "limit": 3, "thread_id": "thr_me"}),
            ("history/read", {"ref": "thr_a#4", "around": 1, "thread_id": "thr_me"})])

    def test_restricted_run_never_reaches_the_server(self):
        with mock.patch.object(history, "post_internal") as post, mock.patch.dict(os.environ, {"CASCADE_RESTRICTED": "1"}):
            for name in ("search_chat_history", "read_chat_history"):
                self.assertIn("bị chặn", call(name, query="x", ref="t#1"))
            post.assert_not_called()

    def test_handoff_lists_latest_segments(self):
        with tempfile.TemporaryDirectory() as t:
            path = pathlib.Path(t, "o.db")
            db = sqlite3.connect(path)
            db.executescript("""CREATE TABLE threads(id, checkpoint_summary); INSERT INTO threads VALUES('t1', 'tom-tat');
                CREATE TABLE messages(thread_id, seq, role, content); INSERT INTO messages VALUES('t1', 1, 'user', 'chao');
                CREATE TABLE thread_segments(thread_id, start_seq, end_seq, title, meta_json);""")
            for i in range(7):
                meta = json.dumps({"files": [f"src/f{i}.rs"], "commits": []}) if i else "hỏng"
                db.execute("INSERT INTO thread_segments VALUES('t1',?,?,?,?)", (i * 10 + 1, None if i == 6 else i * 10 + 10, f"viec-{i}", meta))
            db.commit()
            db.close()
            env = {"CASCADE_THREAD_ID": "t1", "CASCADE_DATA_DIR": t, "CASCADE_DB_PATH": str(path)}
            with mock.patch.dict(os.environ, env):
                text = call("get_thread_handoff")
        self.assertIn("- Chặng 7 (#61–nay): viec-6 · tệp: src/f6.rs", text)
        self.assertIn("- Chặng 3 (#21–#30): viec-2", text)
        self.assertNotIn("viec-1", text)
        self.assertTrue("tom-tat" in text and "chao" in text)


if __name__ == "__main__":
    unittest.main()
