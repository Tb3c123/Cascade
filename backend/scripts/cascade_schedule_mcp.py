"""MCP tool lịch chạy: schedule_create, schedule_list, schedule_manage gọi `/internal/schedules/*`."""
import datetime as dt
import json
import os
import time

from cascade_delegate_mcp import post_internal

VN = dt.timezone(dt.timedelta(hours=7))
_STR = {"type": "string"}
_FIELDS = ("title", "prompt", "cron_expr", "cli", "tier", "execution_mode", "thread_mode", "workspace_id", "max_runs")
SCHEDULE_TOOLS = [
    {"name": "schedule_create", "description": (
        "Đặt lịch chạy bền vững trong Cascade (giờ Việt Nam) khi người dùng yêu cầu định kỳ hoặc hẹn giờ. "
        "Chọn đúng một kiểu: cron_expr (định kỳ), run_at (một lần, giờ cụ thể) hoặc delay_minutes (một lần, sau N phút). "
        "prompt phải tự đủ nghĩa vì lần chạy sau không thấy hội thoại này. Mặc định theo dự án và chế độ của chat hiện tại."),
     "inputSchema": {"type": "object", "required": ["title", "prompt"], "properties": {
         "title": _STR, "prompt": _STR,
         "cron_expr": {"type": "string", "description": "5 trường: phút giờ ngày tháng thứ, vd '0 8 * * *' là 08:00 hằng ngày"},
         "run_at": {"type": "string", "description": "YYYY-MM-DD HH:MM theo giờ Việt Nam"},
         "delay_minutes": {"type": "integer", "minimum": 1},
         "cli": {"type": "string", "enum": ["auto", "agy", "claude", "codex"]},
         "tier": {"type": "string", "enum": ["light", "balanced", "deep", "orchestrator"]},
         "execution_mode": {"type": "string", "enum": ["plan", "edit", "auto", "turbo"],
                            "description": "Không vượt quá chế độ của chat hiện tại"},
         "thread_mode": {"type": "string", "enum": ["new", "reuse"],
                         "description": "new: mỗi lần một chat mới; reuse: chạy tiếp ngay trong chat hiện tại"},
         "workspace_id": _STR, "max_runs": {"type": "integer", "minimum": 1}}}},
    {"name": "schedule_list", "description": "Xem các lịch chạy của Cascade: giờ chạy kế tiếp, trạng thái và lỗi gần nhất.",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "schedule_manage", "description": "Bật, tắt hoặc xóa một lịch theo id lấy từ schedule_list.",
     "inputSchema": {"type": "object", "required": ["id", "action"], "properties": {
         "id": _STR, "action": {"type": "string", "enum": ["enable", "disable", "delete"]}}}},
]


def _vn(ts):
    return dt.datetime.fromtimestamp(ts, VN).strftime("%Y-%m-%d %H:%M") if ts else None


def _brief(item):
    keys = ("id", "title", "enabled", "cron_expr", "cli", "tier", "execution_mode", "thread_mode",
            "workspace_id", "last_status", "last_error", "fail_streak")
    out = {k: item.get(k) for k in keys if item.get(k) is not None}
    return {**out, "next_run": _vn(item.get("next_run_at")), "last_run": _vn(item.get("last_run_at")), "timezone": "UTC+7"}


def _run_once_at(args):
    """Đổi run_at hoặc delay_minutes thành unix giây; không dùng cái nào thì trả None."""
    if args.get("delay_minutes"):
        return int(time.time()) + int(args["delay_minutes"]) * 60
    if args.get("run_at"):
        text = str(args["run_at"]).strip().replace("T", " ")
        return int(dt.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=VN).timestamp())
    return None


def schedule_create(args):
    thread_id = os.environ.get("CASCADE_THREAD_ID", "")
    if not thread_id:
        return "Lỗi: Thiếu CASCADE_THREAD_ID."
    if sum(bool(args.get(k)) for k in ("cron_expr", "run_at", "delay_minutes")) != 1:
        return "Lỗi: Chọn đúng một trong cron_expr, run_at, delay_minutes."
    try:
        once = _run_once_at(args)
    except ValueError:
        return "Lỗi: run_at phải có dạng YYYY-MM-DD HH:MM (giờ Việt Nam)."
    payload = {k: args[k] for k in _FIELDS if args.get(k) is not None}
    if once:
        payload["run_once_at"] = once
    data, err = post_internal("schedules/create", {**payload, "caller_thread_id": thread_id}, 15)
    return err if err else json.dumps(_brief(data["item"]), ensure_ascii=False)


def schedule_list(_args):
    data, err = post_internal("schedules/list", {}, 15)
    if err:
        return err
    return json.dumps([_brief(i) for i in data["items"]], ensure_ascii=False) if data["items"] else "Chưa có lịch chạy nào."


def schedule_manage(args):
    data, err = post_internal("schedules/manage", {"id": args.get("id", ""), "action": args.get("action", "")}, 15)
    if err:
        return err
    return json.dumps(_brief(data["item"]), ensure_ascii=False) if data.get("item") else "Đã xóa lịch."


SCHEDULE_CALLS = {"schedule_create": schedule_create, "schedule_list": schedule_list, "schedule_manage": schedule_manage}
