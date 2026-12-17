"""Exercise the public Next.js entrypoint against an isolated Inkwell database."""

import base64
import json
import os
import re
from http.cookiejar import CookieJar
from time import sleep
from urllib.error import HTTPError
from urllib.parse import quote, urlencode
from urllib.request import HTTPCookieProcessor, Request, build_opener
from uuid import uuid4


def main():
    base = os.environ["SITE_URL"].rstrip("/")
    client = build_opener(HTTPCookieProcessor(CookieJar()))

    def request(path, data=None, headers=None, status=200, opener=None):
        if isinstance(data, dict):
            data = urlencode(data).encode()
        req = Request(base + path, data=data, headers=headers or {})
        try:
            response = (opener or client).open(req, timeout=15)
        except HTTPError as error:
            response = error
        with response:
            body = response.read()
            assert response.status == status, f"{path}: expected {status}, got {response.status}"
            return body

    def csrf(path):
        result = json.loads(request(path))
        return result["csrf"]

    assert json.loads(request("/healthz"))["status"] == "ok"
    home = request("/")
    assert b"/_next/" in home and b"/archives/hello-inkwell" in home
    request("/archives/nonexistent-deployment-smoke", status=404)
    assert b"/archives/hello-inkwell" in request("/tags/" + quote("开始"))

    login = request("/admin/login")
    token = re.search(rb'name="csrf" value="([^"]+)"', login)
    assert token, "Login must render the CSRF field"
    request("/admin/login", {
        "username": os.environ.get("ADMIN_USER") or "admin",
        "password": os.environ["ADMIN_PASSWORD"],
        "csrf": token[1].decode(),
        "next": "/admin",
    })
    editor_csrf = csrf("/api/admin/content/posts/new")
    slug = "deployment-smoke-" + uuid4().hex[:12]
    editor = request("/admin/posts", {
        "_csrf": editor_csrf,
        "title": slug,
        "slug": slug,
        "body": "Public deployment smoke body.",
        "status": "draft",
        "visibility": "public",
        "review_status": "none",
        "action": "save",
    })
    post = re.search(rb'action="/admin/posts/(\d+)"', editor)
    assert post, "Expected the draft editor after creation"
    assert editor.index(b'name="slug"') < editor.index(b'id="vditor"')
    assert "文章链接".encode() in editor and b'data-state="loading"' in editor
    request("/admin/posts/" + post[1].decode() + "/publish", {"_csrf": editor_csrf})
    article = request("/archives/" + slug)
    assert b'class="article-body reading-prose"' in article
    assert b"Public deployment smoke body." in article
    canonical = (base + "/archives/" + slug).encode()
    assert b'rel="canonical" href="' + canonical + b'"' in article
    assert canonical in request("/sitemap.xml")

    anonymous = build_opener()
    headers = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0) Chrome/131.0.0.0",
        "Referer": "https://analytics.example/article?private=1",
        "X-Forwarded-For": "203.0.113.15",
    }
    def browse(path, client_headers):
        client_headers = {**client_headers, "Cookie": "iw_visitor=" + str(uuid4())}
        with anonymous.open(Request(base + path, headers=client_headers), timeout=15) as response:
            timing = response.headers.get("Server-Timing", "")
            event = re.search(r'iw;desc="([a-f0-9-]{36})"', timing)
            assert event, timing
            response.read()
        for _ in range(2):  # A retried confirmation must not double count.
            request(path, b"", {**client_headers, "X-IW-Confirm": event[1]}, 204, anonymous)

    browse("/archives/" + slug, headers)
    real_ip_headers = {key: value for key, value in headers.items() if key != "X-Forwarded-For"}
    real_ip_headers["X-Real-IP"] = "203.0.113.16"
    check_real_ip = os.environ.get("INKWELL_TRUST_REAL_IP_HEADER", "").strip().lower() in ("1", "true", "yes", "on")
    browse("/archives/" + slug + "?utm_source=newsletter", real_ip_headers if check_real_ip else headers)
    analytics_path = "/api/admin/analytics?article=" + post[1].decode()
    for _ in range(30):
        analytics = json.loads(request(analytics_path))["data"]
        if analytics["total"] >= 2:
            break
        sleep(0.2)
    assert analytics["total"] == 2, analytics["total"]
    assert {row["source"] for row in analytics["sources"]} == {":utm:newsletter", "analytics.example"}
    assert any(row["dimension"] == "browser" and row["label"] == "Chrome" and row["views"] == 2
               for row in analytics["clients"])
    assert analytics["site_share"][0] == 2 and analytics["site_share"][1] >= 2
    posts = json.loads(request("/api/admin/content/posts"))["items"]
    assert next(item for item in posts if item["id"] == int(post[1]))["reader_views_30d"] == 2
    assert b"/admin?tab=content&amp;article=" + post[1] in request("/admin/posts")
    content = request("/admin/analytics?days=7&article=" + post[1].decode())
    assert "浏览器与设备".encode() in content and "内容分析".encode() in content
    assert b'name="days" value="7"' in content and b'name="article" value="' + post[1] in content
    assert "占全站浏览量".encode() in request("/admin?tab=content")
    enabled = ("1", "true", "yes", "on")
    trusted_front = os.environ.get("INKWELL_TRUST_PROXY_HEADERS", "").strip().lower() in enabled
    trusted_back = os.environ.get("TRUST_PROXY_HEADERS", "").strip().lower() in enabled
    expected_ips = {"analytics.example": "203.0.113.15", ":utm:newsletter": "203.0.113.16" if check_real_ip else "203.0.113.15"}
    actual_ips = {visit["source"]: visit["ip"] for visit in analytics["recent_visits"]}
    assert actual_ips == (expected_ips if trusted_front and trusted_back else dict.fromkeys(expected_ips))

    dashboard = request("/admin")
    assert "内容分析".encode() in dashboard and b'href="/admin/analytics"' not in dashboard
    assert "每日趋势".encode() in dashboard.replace(b"<!-- -->", b"")
    assert "来源渠道".encode() in dashboard and "待审核评论".encode() not in dashboard
    traffic = json.loads(request("/api/admin/traffic?traffic=all"))
    paths = {v["path"] for v in traffic["rows"]}
    assert "/" in paths and any(p.startswith("/tags/") for p in paths)
    assert not any(p.startswith("/admin") for p in paths)
    assert "导出 CSV".encode() in request("/admin/traffic?tab=logs")
    assert "导出 CSV".encode() in request("/admin?tab=logs")
    assert "采集与保留".encode() in request("/admin?tab=settings")
    assert slug.encode() in request("/api/admin/traffic?export=csv&traffic=all")
    assert "全站流量".encode() in request("/admin/traffic", {
        "action": "settings", "enabled": "on", "geo": "on", "keep_days": "30",
        "exclusions": "", "csrf": traffic["csrf"],
    })

    boundary = "deployment-smoke-" + uuid4().hex
    filename = slug + ".png"
    # A tiny PNG is enough to verify multipart forwarding and public media reads.
    image = base64.b64decode(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aT1cAAAAASUVORK5CYII="
    )
    parts = (
        f'--{boundary}\r\nContent-Disposition: form-data; name="_csrf"\r\n\r\n'
        f"{csrf('/api/admin/media')}\r\n"
        f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{filename}"\r\n'
        "Content-Type: image/png\r\n\r\n"
    ).encode() + image + f"\r\n--{boundary}--\r\n".encode()
    request("/admin/media", parts, {"Content-Type": "multipart/form-data; boundary=" + boundary})
    media = json.loads(request("/api/admin/media"))["data"]
    uploaded = next(item for item in media if item["original_name"] == filename)
    assert request(uploaded["url"]) == image

    rpc = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}).encode()
    request("/mcp", rpc, {"Content-Type": "application/json"}, status=401)
    result = json.loads(request("/mcp", rpc, {
        "Content-Type": "application/json",
        "Authorization": "Bearer " + os.environ["MCP_TOKEN"],
    }))
    assert any(tool["name"] == "content_get" for tool in result["result"]["tools"])
    print("Verified SSR, canonical, 404, login, publishing, analytics, upload, media, and MCP.")


if __name__ == "__main__":
    main()
