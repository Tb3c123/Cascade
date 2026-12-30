"""MCP tool Bàn tròn: crew_propose, crew_send, crew_status gọi `/internal/crew/*`."""
import json
import os

from cascade_delegate_mcp import post_internal

_STR = {"type": "string"}
KINDS = ["assign", "handoff", "bugfix", "escalate", "thinking", "done"]
CREW_TOOLS = [
    {"name": "crew_propose", "description": (
        "Đề xuất Bàn tròn (Lean Crew) để người dùng duyệt, chỉ khi có >=2 mảng độc lập. "
        "QA/docs dùng gói light và chỉ đánh thức sau khi test tự động chạy. Gọi xong thì chờ duyệt."),
     "inputSchema": {"type": "object", "required": ["title", "members"], "properties": {
         "title": _STR, "reason": _STR, "est_rounds": {"type": "integer"},
         "members": {"type": "array", "minItems": 1, "items": {"type": "object", "required": ["role", "cli"], "properties": {
             "role": _STR, "cli": {"type": "string", "enum": ["agy", "claude", "codex"]},
             "name": _STR, "worktree_branch": _STR}}}}}},
    {"name": "crew_send", "description": (
        "Gửi gói ngắn giữa các ghế (tối đa 1500 byte, phần dư bị cắt). bugfix CHỈ dùng để báo lỗi: "
        "quá 2 vòng bugfix giữa một cặp thì tự leo thang Arthur. Trả bản sửa hoặc giao kết quả thì dùng handoff "
        "(không tính vòng). assign/thinking/handoff bị từ chối (409) khi phiên chưa được người dùng duyệt; "
        "phiên đã done/cancelled không nhận tin."),
     "inputSchema": {"type": "object", "required": ["from_name", "to_name", "kind", "content"], "properties": {
         "from_name": _STR, "to_name": _STR, "kind": {"type": "string", "enum": KINDS},
         "content": _STR, "session_id": _STR}}},
    {"name": "crew_status", "description": "Xem phiên Bàn tròn mới nhất của chat: trạng thái, ghế và 6 tin gần nhất.",
     "inputSchema": {"type": "object", "properties": {}}},
]


def _post(what, payload):
    thread_id = os.environ.get("CASCADE_THREAD_ID", "")
    if not thread_id:
        return None, "Lỗi: Thiếu CASCADE_THREAD_ID."
    return post_internal(f"crew/{what}", {**payload, "thread_id": thread_id}, 15)


def _brief(snapshot, messages):
    """Chỉ trả phần cần đọc, để không nạp lại cả lịch sử vào ngữ cảnh."""
    if not snapshot:
        return "Chat này chưa có phiên Bàn tròn."
    session = snapshot["session"]
    out = {k: session.get(k) for k in ("id", "title", "status", "est_rounds")}
    if snapshot.get("cli_quotas"):
        out["cli_quotas"] = snapshot["cli_quotas"]
    out["members"] = [{k: m.get(k) for k in ("name", "role", "cli", "state", "worktree_branch")}
                      for m in snapshot.get("members", [])]
    if messages:
        out["messages"] = [{k: m.get(k) for k in ("from_name", "to_name", "kind", "round_no", "content")}
                           for m in snapshot.get("messages", [])[-messages:]]
    return json.dumps(out, ensure_ascii=False)


def crew_propose(args):
    keys = ("title", "reason", "est_rounds", "members")
    data, err = _post("propose", {k: args[k] for k in keys if args.get(k) is not None})
    return err if err else _brief(data, 0)


def crew_send(args):
    keys = ("from_name", "to_name", "kind", "content", "session_id")
    data, err = _post("send", {k: args[k] for k in keys if args.get(k) is not None})
    if err:
        return err
    out = {k: data.get(k) for k in ("seq", "to_name", "kind", "round_no", "escalated")}
    return json.dumps(out, ensure_ascii=False)


def crew_status(_args):
    data, err = _post("status", {})
    return err if err else _brief(data, 6)


CREW_CALLS = {"crew_propose": crew_propose, "crew_send": crew_send, "crew_status": crew_status}
