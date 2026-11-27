"use client";

import { useState } from "react";
import Script from "next/script";
import { useTheme } from "next-themes";
import { useEffect } from "react";

export function Mermaid() {
  const [ready, setReady] = useState(false);
  const { resolvedTheme } = useTheme();
  useEffect(() => {
    if (resolvedTheme) {
      document.dispatchEvent(new CustomEvent("themechange", { detail: { resolved: resolvedTheme } }));
    }
  }, [resolvedTheme]);
  return <>
    <Script src="/static/vendor/mermaid.min.js?v=1" onReady={() => setReady(true)} />
    {ready && <Script src="/static/mermaid-init.js?v=8" />}
  </>;
}
