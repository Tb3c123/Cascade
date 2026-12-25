#!/usr/bin/env python3
"""Cascade 1:1 context MCP server (stdio JSON-RPC 2.0, protocol 2024-11-05)."""
import json
import os
import sqlite3
import sys

from cascade_crew_mcp import CREW_CALLS, CREW_TOOLS
from cascade_delegate_mcp import post_internal, start_delegate, wait_delegate
from cascade_schedule_mcp import SCHEDULE_CALLS, SCHEDULE_TOOLS

E = lambda k, d=None: os.environ.get(k) or d
CAP, WS_MAX_BYTES, NOTE_MAX_BYTES = 4000, 8192, 4096
TOOLS = [
    {"name": "get_workspace_context", "description": "Đọc AGENTS.md, memory và context.md (rolling) của workspace hiện tại.",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "get_thread_handoff", "description": "Đọc checkpoint, handoff_note, tóm tắt và 8 tin nhắn gần nhất của chat hiện tại.",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "save_handoff_note", "description": "Ghi ghi chú bàn giao (rolling <= 4KB) cho chat kế tiếp.",
     "inputSchema": {"type": "object", "properties": {"summary": {"type": "string"}, "next_steps": {"type": "string"}}, "required": ["summary"]}},
    {"name": "save_workspace_context", "description": "Ghi tiến độ/quyết định vào context.md dùng chung của Project (rolling <= 8KB).",
     "inputSchema": {"type": "object", "properties": {"summary": {"type": "string"}, "decisions": {"type": "string"}}, "required": ["summary"]}},
    {"name": "get_cli_budget", "description": "Xem gói, % quota, usage 24h của từng CLI và task_routes trước khi giao việc.",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "delegate_to_cli", "description": "Giao việc cho thread đúng role trong workspace (nếu có) hoặc worker claude/codex ngầm; stream thinking + kết quả lên UI.",
     "inputSchema": {"type": "object", "properties": {
         "cli": {"type": "string", "enum": ["auto", "agy", "claude", "codex"]}, "workspace_id": {"type": "string"},
         "role": {"type": "string"}, "prompt": {"type": "string"}, "model": {"type": "string"}, "tier": {"type": "string", "enum": ["light", "balanced", "deep", "orchestrator"]},
         "task_group": {"type": "string", "enum": ["architecture", "backend", "frontend", "qa", "review", "docs"]}},
         "required": ["cli", "role", "prompt"]}},
    {"name": "wait_delegate", "description": "Chờ tiếp một lượt delegate_to_cli đang chạy (trả DELEGATE_RUNNING) trong cùng lượt, không tạo tin nhắn chờ.",
     "inputSchema": {"type": "object", "properties": {"job_id": {"type": "string"}}, "required": ["job_id"]}},
    {"name": "cascade_ask_question", "description": "Hiển thị QuestionCard trắc nghiệm trên UI Cascade cho cả agy/claude/codex rồi kết thúc lượt chờ người dùng chọn.",
     "inputSchema": {"type": "object", "required": ["questions"], "properties": {"questions": {"type": "array", "minItems": 1, "items": {"type": "object", "required": ["question", "options"], "properties": {"question": {"type": "string"}, "header": {"type": "string"}, "multiSelect": {"type": "boolean"},
             "options": {"type": "array", "items": {"type": "object", "required": ["label"], "properties": {"label": {"type": "string"}, "description": {"type": "string"}}}}}}}}}}, *SCHEDULE_TOOLS, *CREW_TOOLS]

def read_file(path, limit=CAP, tail=False):
    try:
        with open(path, encoding="utf-8") as f: txt = f.read() if tail else f.read(limit)
        return txt[-limit:] if tail and len(txt) > limit else txt
    except OSError: return ""
def append_rolling(path, block, max_bytes):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    prev = read_file(path, max_bytes, tail=True)
    merged = (prev.rstrip() + "\n\n" + block.strip() + "\n").lstrip()
    raw = merged.encode("utf-8")
    if len(raw) > max_bytes:
        cut = raw[-max_bytes:].decode("utf-8", errors="ignore")
        idx = cut.find("\n")
        merged = cut[idx + 1:] if idx >= 0 else cut
    with open(path, "w", encoding="utf-8") as f: f.write(merged)
def section(title, body):
    return f"## {title}\n{body.strip()}\n" if body.strip() else ""

def workspace_context():
    ws_dir, ws_id, data = E("CASCADE_WORKSPACE_DIR", ""), E("CASCADE_WORKSPACE_ID", ""), E("CASCADE_DATA_DIR", "")
    mem = os.path.join(ws_dir, "shared/memory/USER.md" if ws_id == "__root__" else "memory/MEMORY.md")
    parts = [section("AGENTS.md", read_file(os.path.join(ws_dir, "AGENTS.md"))),
             section("Memory", read_file(mem)),
             section("Ngữ cảnh workspace (context.md)", read_file(os.path.join(data, "workspaces", ws_id, "context.md"), tail=True))]
    return "\n".join(p for p in parts if p) or "(Chưa có ngữ cảnh workspace)"

def thread_handoff():
    tid, data = E("CASCADE_THREAD_ID", ""), E("CASCADE_DATA_DIR", "")
    out = [section("Checkpoint", read_file(os.path.join(data, "runs", tid, "checkpoint.md"))),
           section("Ghi chú bàn giao", read_file(os.path.join(data, "runs", tid, "handoff_note.md"), 2000, tail=True))]
    try:
        db = sqlite3.connect(f"file:{E('CASCADE_DB_PATH', '')}?mode=ro", uri=True)
        try:
            row = db.execute("SELECT checkpoint_summary FROM threads WHERE id=?", (tid,)).fetchone()
            out.append(section("Tóm tắt", row[0] if row and row[0] else ""))
        except sqlite3.Error:
            pass
        rows = db.execute("SELECT role, content FROM messages WHERE thread_id=? ORDER BY seq DESC LIMIT 8", (tid,)).fetchall()
        db.close()
        out.append(section("Tin nhắn gần nhất", "\n".join(f"[{r}] {c[:500]}" for r, c in reversed(rows))))
    except sqlite3.Error as e:
        out.append(f"(Không đọc được DB: {e})")
    return "\n".join(p for p in out if p) or "(Chưa có dữ liệu bàn giao)"

def save_note(args):
    tid, data = E("CASCADE_THREAD_ID", ""), E("CASCADE_DATA_DIR", "")
    if not tid or "/" in tid or ".." in tid: return "Thiếu thread id hợp lệ"
    block = f"## Ghi chú\n{args.get('summary', '')}\n\n### Bước tiếp theo\n{args.get('next_steps', '')}"
    append_rolling(os.path.join(data, "runs", tid, "handoff_note.md"), block, NOTE_MAX_BYTES)
    return "Đã lưu ghi chú bàn giao (rolling <= 4KB)."
def save_ws_ctx(args):
    ws_id, data = E("CASCADE_WORKSPACE_ID", "") or "sandbox", E("CASCADE_DATA_DIR", "")
    if "/" in ws_id or ".." in ws_id: return "Workspace id không hợp lệ"
    dec = args.get("decisions", "").strip()
    block = f"- {args.get('summary', '').strip()}" + (f"\n  - Quyết định: {dec}" if dec else "")
    append_rolling(os.path.join(data, "workspaces", ws_id, "context.md"), block, WS_MAX_BYTES)
    return "Đã cập nhật context.md của workspace (rolling <= 8KB)."

def delegate_cli(args):
    return start_delegate({
        "cli": args.get("cli", ""), "role": args.get("role", "worker"), "prompt": args.get("prompt", ""),
        "model": args.get("model"), "tier": args.get("tier"), "task_group": args.get("task_group"), "thread_id": E("CASCADE_THREAD_ID", ""), "run_id": E("CASCADE_RUN_ID", ""),
        "message_id": E("CASCADE_ACTIVE_MSG_ID", ""), "execution_mode": E("CASCADE_EXECUTION_MODE", "auto"),
        "cwd": E("CASCADE_WORKSPACE_DIR", ""), "workspace_id": args.get("workspace_id") or E("CASCADE_WORKSPACE_ID", ""),
    })

def cli_budget_tool(_args):
    data, err = post_internal("cli_budget", {"caller_cli": E("CASCADE_CLI", ""), "dispatch_depth": int(E("CASCADE_DISPATCH_DEPTH", "0") or 0)}, 15)
    return err if err else json.dumps(data, ensure_ascii=False)

def ask_question_tool(args):
    qs = args.get("questions") or []
    if not qs:
        return "Lỗi: Thiếu danh sách questions."
    _, err = post_internal("question", {
        "thread_id": E("CASCADE_THREAD_ID", ""), "run_id": E("CASCADE_RUN_ID", ""),
        "message_id": E("CASCADE_ACTIVE_MSG_ID", ""), "cli": E("CASCADE_CLI", "agy"),
        "question": {"id": "q-mcp", "questions": qs},
    }, 15)
    return err if err else "Đã hiển thị QuestionCard trên UI. Hãy kết thúc lượt ngay (không lặp lại câu hỏi dạng text) để chờ người dùng chọn đáp án."

def call(name, args):
    fn = {"get_workspace_context": lambda _: workspace_context(), "get_thread_handoff": lambda _: thread_handoff(),
          "save_handoff_note": save_note, "save_workspace_context": save_ws_ctx,
          "get_cli_budget": cli_budget_tool, "delegate_to_cli": delegate_cli, "wait_delegate": lambda a: wait_delegate(a.get("job_id", "")),
          "cascade_ask_question": ask_question_tool, **CREW_CALLS, **SCHEDULE_CALLS}.get(name)
    if not fn: raise KeyError(name)
    return fn(args)
def handle(req):
    m, p = req.get("method"), req.get("params") or {}
    if m == "initialize":
        return {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}, "serverInfo": {"name": "cascade_context", "version": "1.3"}}
    if m == "tools/list":
        return {"tools": TOOLS}
    if m == "tools/call":
        try:
            return {"content": [{"type": "text", "text": call(p.get("name"), p.get("arguments") or {})}]}
        except Exception as e:  # noqa: BLE001
            return {"content": [{"type": "text", "text": f"Lỗi: {e}"}], "isError": True}
    return {} if m == "ping" else None

def main():
    for line in sys.stdin:
        try:
            req = json.loads(line)
        except ValueError:
            continue
        if "id" not in req:
            continue
        res = handle(req)
        msg = {"jsonrpc": "2.0", "id": req["id"], **({"result": res} if res is not None else {"error": {"code": -32601, "message": "Method not found"}})}
        print(json.dumps(msg, ensure_ascii=False), flush=True)
if __name__ == "__main__":
    main()
