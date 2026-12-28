"""Công cụ delegate_to_cli / wait_delegate: không đụng hard timeout 3 phút của MCP client, và giao song song."""
import json
import os
import threading
import time
import urllib.error
import urllib.request
import uuid

E = lambda k, d=None: os.environ.get(k) or d
WAIT_SECS = float(E("CASCADE_DELEGATE_WAIT_SECS", "140"))
_JOBS = {}
_LOCK = threading.Lock()
_STR = {"type": "string"}
DELEGATE_TOOLS = [
    {"name": "delegate_to_cli", "description": "Giao việc cho thread đúng role trong workspace (nếu có) hoặc worker claude/codex ngầm; stream thinking + kết quả lên UI.",
     "inputSchema": {"type": "object", "properties": {
         "cli": {"type": "string", "enum": ["auto", "agy", "claude", "codex"]}, "workspace_id": _STR,
         "role": _STR, "prompt": _STR, "model": _STR, "tier": {"type": "string", "enum": ["light", "balanced", "deep", "orchestrator"]},
         "task_group": {"type": "string", "enum": ["architecture", "backend", "frontend", "qa", "review", "docs"]},
         "wait": {"type": "boolean", "default": True, "description": "false: trả job_id ngay để giao song song; phải wait_delegate đủ job trước khi kết thúc lượt."},
         "scope": {"type": "array", "items": _STR, "description": "Thư mục worker được ghi, vd [\"backend/\"]. [] = chỉ đọc; bỏ trống = cả repo."}},
         "required": ["cli", "role", "prompt"]}},
    {"name": "wait_delegate", "description": "Chờ job delegate_to_cli (DELEGATE_STARTED / DELEGATE_RUNNING) trong cùng lượt; truyền job_id hoặc job_ids.",
     "inputSchema": {"type": "object", "properties": {"job_id": _STR, "job_ids": {"type": "array", "items": _STR}}}},
]


def post_internal(path, payload, timeout):
    url, tok = E("CASCADE_INTERNAL_URL", ""), E("CASCADE_INTERNAL_TOKEN", "")
    if not url or not tok:
        return None, "Lỗi: Chưa cấu hình CASCADE_INTERNAL_URL hoặc CASCADE_INTERNAL_TOKEN."
    target = f"{url.rsplit('/', 1)[0]}/{path}" if path else url
    req = urllib.request.Request(
        target,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json", "X-Internal-Token": tok},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return json.loads(resp.read().decode("utf-8")), None
    except urllib.error.HTTPError as e:
        return None, f"Lỗi HTTP {e.code}: {e.read().decode('utf-8', errors='ignore')}"
    except Exception as e:  # noqa: BLE001
        return None, f"Lỗi gọi {path or 'delegate_to_cli'}: {e}"


def start_delegate(payload, wait_secs=None):
    if not E("CASCADE_INTERNAL_URL", "") or not E("CASCADE_INTERNAL_TOKEN", ""):
        return "Lỗi: Chưa cấu hình CASCADE_INTERNAL_URL hoặc CASCADE_INTERNAL_TOKEN."
    job_id = f"dlg_{uuid.uuid4().hex[:8]}"
    ev = threading.Event()
    box = {"ev": ev, "result": None}
    with _LOCK:
        _JOBS[job_id] = box

    def run():
        body = {**payload, "dispatch_depth": int(E("CASCADE_DISPATCH_DEPTH", "0") or 0)}
        data, err = post_internal("", body, 600)
        box["result"] = err if err else data.get("text", "")
        ev.set()

    threading.Thread(target=run, daemon=True).start()
    return wait_delegate(job_id, WAIT_SECS if wait_secs is None else wait_secs)


def delegate_cli(args):
    payload = {
        "cli": args.get("cli", ""), "role": args.get("role", "worker"), "prompt": args.get("prompt", ""),
        "model": args.get("model"), "tier": args.get("tier"), "task_group": args.get("task_group"),
        "thread_id": E("CASCADE_THREAD_ID", ""), "run_id": E("CASCADE_RUN_ID", ""),
        "message_id": E("CASCADE_ACTIVE_MSG_ID", ""), "execution_mode": E("CASCADE_EXECUTION_MODE", "auto"),
        "cwd": E("CASCADE_WORKSPACE_DIR", ""), "workspace_id": args.get("workspace_id") or E("CASCADE_WORKSPACE_ID", ""),
    }
    if args.get("scope") is not None:
        payload["scope"] = args["scope"]
    if str(args.get("wait", True)).lower() == "false":
        return start_async(payload)
    return start_delegate(payload)


def start_async(payload):
    """Máy chủ trả ngay job_id nên vòng đọc stdin không bị chặn."""
    body = {**payload, "async": True, "dispatch_depth": int(E("CASCADE_DISPATCH_DEPTH", "0") or 0)}
    data, err = post_internal("", body, 60)
    if err or not data.get("job_id"):
        return err or data.get("text", "")
    return (
        f"DELEGATE_STARTED job_id={data['job_id']} worker_id={data.get('worker_id')}. Giao tiếp mảng còn lại (nếu có), "
        "rồi gọi wait_delegate(job_ids=[...]) tới khi đủ mọi job TRƯỚC khi kết thúc lượt (hết lượt sẽ hủy worker). "
        "Worker không tự commit."
    )


def _running(job_id):
    return (
        f"DELEGATE_RUNNING job_id={job_id} (worker vẫn đang chạy và stream lên SubAgentCard). "
        f"Gọi MCP tool wait_delegate(job_id='{job_id}') để chờ tiếp trong cùng lượt, KHÔNG dùng schedule."
    )


def _wait_remote(ids, secs):
    body = {"job_ids": ids, "thread_id": E("CASCADE_THREAD_ID", ""), "wait_secs": int(min(secs, 140))}
    data, err = post_internal("delegate/wait", body, secs + 20)
    if err:
        return {i: err for i in ids}
    out = {}
    for job in data.get("jobs", []):
        job_id, status, text = job.get("job_id"), job.get("status"), job.get("text", "")
        out[job_id] = _running(job_id) if status == "running" else text if status == "done" else f"[{status}] {text}"
    return out


def _wait_local(job_id, secs):
    with _LOCK:
        box = _JOBS.get(job_id)
    if not box:
        return f"Không tìm thấy job_id={job_id}."
    if not box["ev"].wait(timeout=secs):
        return _running(job_id)
    with _LOCK:
        _JOBS.pop(job_id, None)
    return box["result"] or ""


def wait_delegate(job_id="", wait_secs=None, job_ids=None):
    """`job_` là job song song trên máy chủ, `dlg_` là lời gọi đồng bộ đang chờ trong tiến trình này."""
    ids = list(dict.fromkeys([*(job_ids or []), *([job_id] if job_id else [])]))
    if not ids:
        return "Thiếu job_id hoặc job_ids."
    secs = WAIT_SECS if wait_secs is None else wait_secs
    deadline = time.monotonic() + secs
    remote = [i for i in ids if i.startswith("job_")]
    texts = _wait_remote(remote, secs) if remote else {}
    for i in ids:
        if i not in texts:
            texts[i] = _wait_local(i, max(0, deadline - time.monotonic()))
    return texts[ids[0]] if len(ids) == 1 else "\n\n".join(f"## {i}\n{texts[i]}" for i in ids)
