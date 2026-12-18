"""Kiểm một MCP http: initialize rồi tools/list. Đọc {url, headers} từ stdin để khóa không nằm trong argv."""
import json
import sys
import urllib.request

cfg = json.load(sys.stdin)
session = None


def call(body):
    global session
    headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream", **cfg["headers"]}
    if session:
        headers["Mcp-Session-Id"] = session
    req = urllib.request.Request(cfg["url"], data=json.dumps(body).encode(), headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=30) as resp:
        session = resp.headers.get("Mcp-Session-Id") or session
        raw = resp.read().decode("utf-8", "replace")
    if "id" not in body:
        return None
    for line in [raw] + [ln[5:] for ln in raw.splitlines() if ln.startswith("data:")]:
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if isinstance(msg, dict) and msg.get("id") == body["id"]:
            return msg
    raise RuntimeError("máy chủ không trả lời đúng giao thức MCP")


try:
    init = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "cascade", "version": "1"}}
    call({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": init})
    call({"jsonrpc": "2.0", "method": "notifications/initialized"})
    res = call({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})
    if "error" in res:
        raise RuntimeError(res["error"].get("message", "lỗi"))
    print(json.dumps({"tools": [t.get("name", "") for t in res["result"].get("tools", [])]}))
except urllib.error.HTTPError as e:
    print(json.dumps({"error": f"HTTP {e.code}" + (": cần khóa hoặc khóa sai" if e.code in (401, 403) else "")}))
except Exception as e:  # noqa: BLE001
    print(json.dumps({"error": str(e)[:200]}))
