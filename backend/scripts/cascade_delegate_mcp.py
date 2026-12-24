"""Hỗ trợ chạy delegate_to_cli và wait_delegate không đụng hard timeout 3 phút của MCP client."""
import json
import os
import threading
import urllib.error
import urllib.request
import uuid

E = lambda k, d=None: os.environ.get(k) or d
WAIT_SECS = float(E("CASCADE_DELEGATE_WAIT_SECS", "140"))
_JOBS = {}
_LOCK = threading.Lock()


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


def wait_delegate(job_id, wait_secs=None):
    with _LOCK:
        box = _JOBS.get(job_id)
    if not box:
        return f"Không tìm thấy job_id={job_id}."
    secs = WAIT_SECS if wait_secs is None else wait_secs
    if box["ev"].wait(timeout=secs):
        with _LOCK:
            _JOBS.pop(job_id, None)
        return box["result"] or ""
    return (
        f"DELEGATE_RUNNING job_id={job_id} (worker vẫn đang chạy và stream lên SubAgentCard). "
        f"Gọi MCP tool wait_delegate(job_id='{job_id}') để chờ tiếp trong cùng lượt, KHÔNG dùng schedule."
    )
