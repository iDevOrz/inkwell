"""Exercise the public Next.js entrypoint against an isolated Inkwell database."""

import base64
import json
import os
import re
from http.cookiejar import CookieJar
from urllib.error import HTTPError
from urllib.parse import quote, urlencode
from urllib.request import HTTPCookieProcessor, Request, build_opener
from uuid import uuid4


def main():
    base = os.environ["SITE_URL"].rstrip("/")
    client = build_opener(HTTPCookieProcessor(CookieJar()))

    def request(path, data=None, headers=None, status=200):
        if isinstance(data, dict):
            data = urlencode(data).encode()
        req = Request(base + path, data=data, headers=headers or {})
        try:
            response = client.open(req, timeout=15)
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
    request("/admin/posts/" + post[1].decode() + "/publish", {"_csrf": editor_csrf})
    article = request("/archives/" + slug)
    assert b'class="article-body reading-prose"' in article
    assert b"Public deployment smoke body." in article
    canonical = (base + "/archives/" + slug).encode()
    assert b'rel="canonical" href="' + canonical + b'"' in article
    assert canonical in request("/sitemap.xml")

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
    print("Verified SSR, canonical, 404, login, publishing, upload, media, and MCP.")


if __name__ == "__main__":
    main()
