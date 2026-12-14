#!/usr/bin/env python3
"""OmniChat 1:1 context MCP server (stdio JSON-RPC 2.0, protocol 2024-11-05)."""
import json
import os
import sqlite3
import sys

E = os.environ.get
CAP = 4000
TOOLS = [
    {"name": "get_workspace_context",
     "description": "Đọc AGENTS.md, memory và ghi chú ngữ cảnh của workspace hiện tại.",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "get_thread_handoff",
     "description": "Đọc checkpoint, tóm tắt và 8 tin nhắn gần nhất của chat hiện tại.",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "save_handoff_note",
     "description": "Ghi ghi chú bàn giao cho chat kế tiếp.",
     "inputSchema": {"type": "object", "properties": {
         "summary": {"type": "string"}, "next_steps": {"type": "string"}},
         "required": ["summary"]}},
]


def read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read(CAP)
    except OSError:
        return ""


def section(title, body):
    return f"## {title}\n{body.strip()}\n" if body.strip() else ""


def workspace_context():
    ws_dir, ws_id, data = E("OMNICHAT_WORKSPACE_DIR", ""), E("OMNICHAT_WORKSPACE_ID", ""), E("OMNICHAT_DATA_DIR", "")
    mem = os.path.join(ws_dir, "shared/memory/USER.md" if ws_id == "__root__" else "memory/MEMORY.md")
    parts = [section("AGENTS.md", read(os.path.join(ws_dir, "AGENTS.md"))),
             section("Memory", read(mem)),
             section("Ngữ cảnh workspace", read(os.path.join(data, "workspaces", ws_id, "context.md")))]
    return "\n".join(p for p in parts if p) or "(Chưa có ngữ cảnh workspace)"


def thread_handoff():
    tid, data = E("OMNICHAT_THREAD_ID", ""), E("OMNICHAT_DATA_DIR", "")
    out = [section("Checkpoint", read(os.path.join(data, "runs", tid, "checkpoint.md")))]
    try:
        db = sqlite3.connect(f"file:{E('OMNICHAT_DB_PATH', '')}?mode=ro", uri=True)
        try:
            row = db.execute("SELECT checkpoint_summary FROM threads WHERE id=?", (tid,)).fetchone()
            out.append(section("Tóm tắt", row[0] if row and row[0] else ""))
        except sqlite3.Error:
            pass
        rows = db.execute("SELECT role, content FROM messages WHERE thread_id=? "
                          "ORDER BY seq DESC LIMIT 8", (tid,)).fetchall()
        db.close()
        lines = [f"[{r}] {c[:500]}" for r, c in reversed(rows)]
        out.append(section("Tin nhắn gần nhất", "\n".join(lines)))
    except sqlite3.Error as e:
        out.append(f"(Không đọc được DB: {e})")
    return "\n".join(p for p in out if p) or "(Chưa có dữ liệu bàn giao)"


def save_note(args):
    tid, data = E("OMNICHAT_THREAD_ID", ""), E("OMNICHAT_DATA_DIR", "")
    if not tid or "/" in tid or ".." in tid:
        return "Thiếu thread id hợp lệ"
    d = os.path.join(data, "runs", tid)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "handoff_note.md"), "a", encoding="utf-8") as f:
        f.write(f"## Ghi chú\n{args.get('summary', '')}\n\n### Bước tiếp theo\n{args.get('next_steps', '')}\n\n")
    return "Đã lưu ghi chú bàn giao."


def call(name, args):
    if name == "get_workspace_context":
        return workspace_context()
    if name == "get_thread_handoff":
        return thread_handoff()
    if name == "save_handoff_note":
        return save_note(args)
    raise KeyError(name)


def handle(req):
    m, p = req.get("method"), req.get("params") or {}
    if m == "initialize":
        return {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}},
                "serverInfo": {"name": "omnichat_context", "version": "1.0"}}
    if m == "tools/list":
        return {"tools": TOOLS}
    if m == "tools/call":
        try:
            text = call(p.get("name"), p.get("arguments") or {})
            return {"content": [{"type": "text", "text": text}]}
        except Exception as e:  # noqa: BLE001
            return {"content": [{"type": "text", "text": f"Lỗi: {e}"}], "isError": True}
    if m == "ping":
        return {}
    return None


def main():
    for line in sys.stdin:
        try:
            req = json.loads(line)
        except ValueError:
            continue
        if "id" not in req:
            continue
        res = handle(req)
        msg = {"jsonrpc": "2.0", "id": req["id"]}
        msg.update({"result": res} if res is not None else {"error": {"code": -32601, "message": "Method not found"}})
        sys.stdout.write(json.dumps(msg, ensure_ascii=False) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
