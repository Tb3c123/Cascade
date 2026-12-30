"""Công cụ delegate_to_cli / wait_delegate: không đụng hard timeout 3 phút của MCP client, và giao song song."""
import json
import os
import urllib.error
import urllib.request

E = lambda k, d=None: os.environ.get(k) or d
WAIT_SECS = float(E("CASCADE_DELEGATE_WAIT_SECS", "140"))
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


def _depth():
    return int(E("CASCADE_DISPATCH_DEPTH", "0") or 0)


def _result(data):
    """Kết quả của một job: xong thì trả đúng nội dung; bị dừng hay lỗi thì nói rõ, không để lẫn với câu trả lời thường."""
    status, text = data.get("status"), data.get("text") or ""
    if status == "running":
        return _running(data.get("job_id"))
    ok, cancelled = data.get("ok", status in (None, "done")), bool(data.get("cancelled"))
    if data.get("step_id"):
        text += (f"\n\n[Factory] Bước QC còn mở: BẮT BUỘC gọi factory_step(step_id='{data['step_id']}', "
                 "status, defects, summary).")
    if ok:
        return text
    status = status or ("cancelled" if cancelled else "error")
    flags = f"ok=false cancelled={str(cancelled).lower()} status={status}"
    return f"DELEGATE_FAILED {flags} worker_id={data.get('worker_id') or '?'}\n[{status}] {text}"


def start_delegate(payload, wait_secs=None):
    """Máy chủ tự trả `running` kèm job_id khi quá `wait_secs`, trước khi HTTP hết giờ, nên không có lỗi giả."""
    secs = int(WAIT_SECS if wait_secs is None else wait_secs)
    data, err = post_internal("", {**payload, "dispatch_depth": _depth(), "wait_secs": secs}, secs + 30)
    return err if err else _result(data)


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
    body = {**payload, "async": True, "dispatch_depth": _depth()}
    data, err = post_internal("", body, 60)
    if err or not data.get("job_id"):
        return err or _result(data)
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


def wait_delegate(job_id="", wait_secs=None, job_ids=None):
    """Chờ các job `job_...` trên máy chủ (cả giao song song lẫn lời gọi đồng bộ đã trả DELEGATE_RUNNING)."""
    ids = list(dict.fromkeys([*(job_ids or []), *([job_id] if job_id else [])]))
    if not ids:
        return "Thiếu job_id hoặc job_ids."
    texts = {i: f"Không tìm thấy job_id={i}." for i in ids}
    remote = [i for i in ids if i.startswith("job_")]
    if remote:
        secs = WAIT_SECS if wait_secs is None else wait_secs
        body = {"job_ids": remote, "thread_id": E("CASCADE_THREAD_ID", ""), "wait_secs": int(min(secs, 140))}
        data, err = post_internal("delegate/wait", body, secs + 20)
        texts.update({i: err for i in remote} if err else {j.get("job_id"): _result(j) for j in data.get("jobs", [])})
    return texts[ids[0]] if len(ids) == 1 else "\n\n".join(f"## {i}\n{texts[i]}" for i in ids)
