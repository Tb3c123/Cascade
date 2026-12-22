"""Đổi đường dẫn sang tên thư mục phiên Claude và URI trong project agy, dùng cho move_app.py."""
import re


def claude_key(path):
    return re.sub(r"[^A-Za-z0-9]", "-", str(path))

def swap_uri(value, old, new):
    if isinstance(value, dict):
        return {k: swap_uri(v, old, new) for k, v in value.items()}
    if isinstance(value, list):
        return [swap_uri(v, old, new) for v in value]
    if isinstance(value, str) and (value == old or value.startswith(old + "/")):
        return new + value[len(old):]
    return value
