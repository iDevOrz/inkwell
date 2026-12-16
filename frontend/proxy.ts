import { isIP } from "node:net";
import { NextResponse, type NextRequest, type NextFetchEvent } from "next/server";

const origin = process.env.INKWELL_API_ORIGIN ?? "http://127.0.0.1:38082";

export async function proxy(request: NextRequest, event: NextFetchEvent) {
  const { pathname, search } = request.nextUrl;
  if (!pathname.startsWith("/admin")) {
    const match = /^\/(?:archives|posts)\/([^/]+)$/.exec(pathname);
    const prefetch = request.headers.get("purpose") === "prefetch" || request.headers.has("sec-purpose");
    const confirm = request.method === "POST" && request.headers.get("x-iw-confirm");
    if (confirm && (!/^[a-f0-9-]{36}$/.test(confirm) ||
        request.headers.get("sec-fetch-site") === "cross-site")) return new NextResponse(null, {status: 400});
    const response = confirm ? new NextResponse(null, {status: 204}) : NextResponse.next();
    if (confirm || (request.method === "GET" && !prefetch && !request.headers.has("rsc"))) {
      const view = new URL(match ? "/api/public/articles/" + match[1] + "/view" : "/api/public/site-view", origin);
      if (!match) {
        try { view.searchParams.set("path", decodeURIComponent(pathname)); }
        catch { return response; }
      }
      const utmSource = request.nextUrl.searchParams.get("utm_source");
      if (utmSource && /^[A-Za-z0-9._-]{1,80}$/.test(utmSource)) view.searchParams.set("utm_source", utmSource);
      const headers = new Headers();
      const id = confirm || crypto.randomUUID();
      headers.set("x-iw-event", id);
      if (!confirm) {
        response.headers.append("Server-Timing", `iw;desc="${id}"`);
        response.headers.set("Cache-Control", "private, no-store");
        headers.set("x-iw-pending", "1");
      }
      for (const field of ["cookie", "referer", "user-agent"]) {
        const value = request.headers.get(field);
        if (value) headers.set(field, value);
      }
      if (confirm && request.headers.has("x-iw-origin"))
        headers.set("referer", request.headers.get("x-iw-origin")!);
      if (process.env.INKWELL_VISITOR_COOKIE === "true" && !request.cookies.has("iw_visitor") && request.headers.get("dnt") !== "1") {
        const id = crypto.randomUUID();
        response.cookies.set("iw_visitor", id, { httpOnly: true, sameSite: "lax", secure: request.nextUrl.protocol === "https:", path: "/", maxAge: 30 * 86400 });
        headers.set("cookie", [headers.get("cookie"), "iw_visitor=" + id].filter(Boolean).join("; "));
      }
      // Each enabled header must be overwritten at the trusted ingress.
      const enabled = (value: string | undefined) => /^(?:true|1|yes|on)$/i.test((value ?? "").trim());
      if (enabled(process.env.INKWELL_TRUST_PROXY_HEADERS)) {
        const forwarded = request.headers.get("x-forwarded-for");
        const realIp = request.headers.get("x-real-ip")?.trim() ?? "";
        if (enabled(process.env.INKWELL_TRUST_REAL_IP_HEADER) && isIP(realIp)) {
          headers.set("x-forwarded-for", realIp);
        } else if (forwarded) {
          headers.set("x-forwarded-for", forwarded);
        }
      }
      event.waitUntil(fetch(view, { method: "POST", headers, cache: "no-store" }).catch((error) => {
        console.warn("Could not record article view", error);
      }));
    }
    return response;
  }
  if (request.method !== "GET" && request.method !== "HEAD") {
    const target = new URL(origin);
    target.pathname = pathname;
    target.search = search;
    return NextResponse.rewrite(target);
  }

  if (pathname !== "/admin/login") return NextResponse.next();

  // Rust creates and validates the short-lived, HttpOnly login CSRF cookie.
  const url = new URL("/api/admin/login-form" + search, origin);
  const upstream = await fetch(url, {
    headers: { cookie: request.headers.get("cookie") ?? "" },
    cache: "no-store",
    redirect: "manual",
  });
  if (upstream.status === 303) return NextResponse.redirect(new URL("/admin", request.url), 303);
  if (!upstream.ok) return new NextResponse("登录服务暂不可用。", { status: 503 });
  const login: { title: string; csrf: string; next: string; error: string | null } = await upstream.json();
  const headers = new Headers(request.headers);
  headers.set("x-inkwell-login", encodeURIComponent(JSON.stringify(login)));
  const response = NextResponse.next({ request: { headers } });
  for (const cookie of upstream.headers.getSetCookie()) response.headers.append("set-cookie", cookie);
  response.headers.set("cache-control", "private, no-store");
  return response;
}

export const config = { matcher: ["/admin/:path*", "/archives/:slug", "/posts/:slug", "/", "/search", "/tags/:slug", "/pages/:slug", "/archive/:year/:month", "/timeline/all"] };
