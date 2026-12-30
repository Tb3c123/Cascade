"""MCP tool Software Factory: factory_propose/milestone/step/gate/status gọi `/internal/factory/*`."""
import json
import os

from cascade_delegate_mcp import _depth, post_internal

_STR, _INT = {"type": "string"}, {"type": "integer"}
STAGES = ["plan", "dev", "qc", "deliver"]
STATUSES = ["pending", "running", "done", "failed", "interrupted", "cancelled"]
FACTORY_TOOLS = [
    {"name": "factory_propose", "description": (
        "Đề xuất dây chuyền Plan → Dev ↔ QC → Deliver với mục tiêu và mốc cố định để PO duyệt trên Dock. "
        "Gọi xong thì kết thúc lượt chờ duyệt."),
     "inputSchema": {"type": "object", "required": ["title", "goal", "milestones"], "properties": {
         "title": _STR, "reason": _STR, "goal": {"type": "string", "description": "Mục tiêu đích, từ 10 ký tự."},
         "plan_path": {"type": "string", "description": "Đường dẫn .ai/PLAN-<việc>.html."},
         "milestones": {"type": "array", "minItems": 2, "maxItems": 10, "description": "Theo đúng thứ tự làm.",
                        "items": {"type": "object", "required": ["id", "title", "stage", "acceptance"], "properties": {
                            "id": _STR, "title": _STR, "stage": {"type": "string", "enum": STAGES},
                            "acceptance": _STR}}}}}},
    {"name": "factory_milestone", "description": (
        "Đánh dấu mốc của kế hoạch đã khóa. Xong mốc trước mới được sang mốc sau; done cần summary đối chiếu acceptance."),
     "inputSchema": {"type": "object", "required": ["milestone_id", "status"], "properties": {
         "milestone_id": _STR, "status": {"type": "string", "enum": ["in_progress", "done"]}, "summary": _STR}}},
    {"name": "factory_step", "description": (
        "Ghi/cập nhật một bước. Bước của delegate_to_cli được ghi tự động; QC xong BẮT BUỘC gọi với step_id, "
        "status, defects (số lỗi còn lại) và summary. Bước mới cần stage và role."),
     "inputSchema": {"type": "object", "required": ["status"], "properties": {
         "status": {"type": "string", "enum": STATUSES}, "step_id": _STR,
         "stage": {"type": "string", "enum": STAGES}, "role": _STR, "defects": _INT, "summary": _STR,
         "evidence": {"type": "string", "description": "Lệnh đã chạy và kết quả."}}}},
    {"name": "factory_gate", "description": (
        "pre_commit: dừng chờ PO bấm Chốt & Deliver (cần đủ mốc và worker QC đạt 0 lỗi). "
        "done: chốt sau khi PO đã cho Deliver và đã giao deploy. cancel: hủy dây chuyền."),
     "inputSchema": {"type": "object", "required": ["action"], "properties": {
         "action": {"type": "string", "enum": ["pre_commit", "done", "cancel"]}}}},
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
    out.update({k: snap[k] for k in ("plan", "deliver_approved_at", "crew_roles") if snap.get(k)})
    if out.get("crew_roles"):
        out["crew_roles"] = [{k: r.get(k) for k in ("id", "stage", "permission")} for r in out["crew_roles"]]
    keys = ("id", "round_no", "stage", "role", "status", "defects")
    out["steps"] = [{k: s.get(k) for k in keys} for s in snap.get("steps", [])]
    return json.dumps(out, ensure_ascii=False)


def _send(what, args, keys):
    data, err = _post(what, {k: args[k] for k in keys if args.get(k) is not None})
    return err if err else _brief(data)


def factory_propose(args):
    out = _send("propose", args, ("title", "reason", "goal", "milestones", "plan_path"))
    if out.startswith("Lỗi"):
        return out
    return f"{out}\nĐã đề xuất. Hãy kết thúc lượt ngay để chờ PO duyệt, chưa giao việc."


def factory_step(args):
    return _send("step", args, ("status", "step_id", "stage", "role", "defects", "summary", "evidence"))


def factory_milestone(args):
    return _send("milestone", args, ("milestone_id", "status", "summary"))


def factory_gate(args):
    body = {"pre_commit": {"gate": "pre_commit"}, "done": {"status": "done"},
            "cancel": {"status": "cancelled"}}.get(args.get("action"))
    if body is None:
        return "Lỗi: action phải là pre_commit, done hoặc cancel."
    return _send("gate", body, ("gate", "status"))


def factory_status(_args):
    return _send("status", {}, ())


FACTORY_CALLS = {"factory_propose": factory_propose, "factory_milestone": factory_milestone, "factory_step": factory_step,
                 "factory_gate": factory_gate, "factory_status": factory_status}
