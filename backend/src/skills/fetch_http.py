"""Tải một tệp văn bản từ GitHub. Đọc {url, hosts, max} từ stdin; kiểm host ở URL đầu và mỗi lần chuyển hướng."""
import json
import sys
import urllib.error
import urllib.parse
import urllib.request


def allowed(url, hosts):
    u = urllib.parse.urlsplit(url)
    return u.scheme == "https" and u.netloc in hosts


class CheckedRedirect(urllib.request.HTTPRedirectHandler):
    def __init__(self, hosts):
        self.hosts = hosts

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not allowed(newurl, self.hosts):
            raise ValueError("chuyển hướng tới máy chủ ngoài GitHub")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def fetch(cfg):
    if not allowed(cfg["url"], cfg["hosts"]):
        raise ValueError("máy chủ không được phép")
    opener = urllib.request.build_opener(CheckedRedirect(cfg["hosts"]))
    with opener.open(cfg["url"], timeout=15) as resp:
        if "text/html" in resp.headers.get("Content-Type", ""):
            raise ValueError("đây là trang web; hãy dán link tới tệp SKILL.md")
        body = resp.read(cfg["max"] + 1)
    if len(body) > cfg["max"]:
        raise ValueError("tệp vượt 256 KB")
    return body.decode("utf-8")


if __name__ == "__main__":
    try:
        print(json.dumps({"text": fetch(json.load(sys.stdin))}))
    except urllib.error.HTTPError as e:
        print(json.dumps({"error": f"HTTP {e.code}"}))
    except UnicodeDecodeError:
        print(json.dumps({"error": "tệp không phải văn bản UTF-8"}))
    except Exception as e:  # noqa: BLE001
        print(json.dumps({"error": str(e)[:200]}))
