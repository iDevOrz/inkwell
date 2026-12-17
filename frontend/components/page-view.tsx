"use client";

import { usePathname } from "next/navigation";
import { useEffect, useRef } from "react";

export function PageView() {
  const path = usePathname();
  const last = useRef<string | null>(null);
  useEffect(() => {
    if (path.startsWith("/admin")) {
      last.current = path;
      return;
    }
    function confirm() {
      if (document.visibilityState !== "visible" || last.current === path) return;
      const initial = last.current === null;
      last.current = path;
      const navigation = performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined;
      const id = initial && navigation?.serverTiming?.find(t => t.name === "iw")?.description;
      const headers: Record<string, string> = { "x-iw-confirm": id || crypto.randomUUID() };
      if (initial) headers["x-iw-origin"] = document.referrer;
      void fetch(location.pathname + location.search, {
        method: "POST", headers, keepalive: true, redirect: "error",
      }).catch(() => {});
    }
    confirm();
    document.addEventListener("visibilitychange", confirm);
    return () => document.removeEventListener("visibilitychange", confirm);
  }, [path]);
  return null;
}
