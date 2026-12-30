"""MCP tool Software Factory: factory_propose/step/gate/status gọi `/internal/factory/*`."""
import json
import os

from cascade_delegate_mcp import _depth, post_internal

_STR, _INT = {"type": "string"}, {"type": "integer"}
STAGES = ["plan", "dev", "qc", "deliver"]
STATUSES = ["pending", "running", "done", "failed", "interrupted", "cancelled"]
FACTORY_TOOLS = [
    {"name": "factory_propose", "description": (
        "Đề xuất dây chuyền Plan → Dev ↔ QC → Deliver để PO duyệt trên Dock. Gọi xong thì kết thúc lượt chờ duyệt."),
     "inputSchema": {"type": "object", "required": ["title"], "properties": {"title": _STR, "reason": _STR}}},
    {"name": "factory_step", "description": (
        "Ghi/cập nhật một bước. Bước của delegate_to_cli được ghi tự động; QC xong BẮT BUỘC gọi với step_id, "
        "status, defects (số lỗi còn lại) và summary. Bước mới cần stage và role."),
     "inputSchema": {"type": "object", "required": ["status"], "properties": {
         "status": {"type": "string", "enum": STATUSES}, "step_id": _STR,
         "stage": {"type": "string", "enum": STAGES}, "role": _STR, "defects": _INT, "summary": _STR,
         "evidence": {"type": "string", "description": "Lệnh đã chạy và kết quả."}}}},
    {"name": "factory_gate", "description": (
        "pre_commit: dừng chờ PO duyệt trước khi commit (không tự commit). cancel: hủy dây chuyền."),
     "inputSchema": {"type": "object", "required": ["action"], "properties": {
         "action": {"type": "string", "enum": ["pre_commit", "cancel"]}}}},
    {"name": "factory_status", "description": "Xem dây chuyền mới nhất của chat: trạng thái, cổng, vòng và các bước.",
     "inputSchema": {"type": "object", "properties": {}}},
]


def _post(what, payload):
    if _depth() >= 1:
        return None, "Lỗi: worker con không được mở hay sửa dây chuyền; chỉ Lead dùng công cụ factory_*."
    thread_id = os.environ.get("CASCADE_THREAD_ID", "")
    if not thread_id:
        return None, "Lỗi: Thiếu CASCADE_THREAD_ID."
    return post_internal(f"factory/{what}", {**payload, "thread_id": thread_id}, 15)


def _brief(snap):
    """Chỉ trả phần cần đọc, tránh nạp thừa vào ngữ cảnh."""
    if not snap:
        return "Chat này chưa có dây chuyền Factory."
    out = {k: snap.get(k) for k in ("session_id", "title", "status", "gate", "round", "max_rounds", "stop_reason")}
    keys = ("id", "round_no", "stage", "role", "status", "defects")
    out["steps"] = [{k: s.get(k) for k in keys} for s in snap.get("steps", [])]
    return json.dumps(out, ensure_ascii=False)


def _send(what, args, keys):
    data, err = _post(what, {k: args[k] for k in keys if args.get(k) is not None})
    return err if err else _brief(data)


def factory_propose(args):
    out = _send("propose", args, ("title", "reason"))
    if out.startswith("Lỗi"):
        return out
    return f"{out}\nĐã đề xuất. Hãy kết thúc lượt ngay để chờ PO duyệt, chưa giao việc."


def factory_step(args):
    return _send("step", args, ("status", "step_id", "stage", "role", "defects", "summary", "evidence"))


def factory_gate(args):
    body = {"pre_commit": {"gate": "pre_commit"}, "cancel": {"status": "cancelled"}}.get(args.get("action"))
    if body is None:
        return "Lỗi: action phải là pre_commit hoặc cancel."
    return _send("gate", body, ("gate", "status"))


def factory_status(_args):
    return _send("status", {}, ())


FACTORY_CALLS = {"factory_propose": factory_propose, "factory_step": factory_step,
                 "factory_gate": factory_gate, "factory_status": factory_status}
