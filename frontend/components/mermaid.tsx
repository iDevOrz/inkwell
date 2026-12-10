"use client";

import { useState } from "react";
import Script from "next/script";
import { useTheme } from "next-themes";
import { useEffect } from "react";

type MermaidWindow = Window & { mermaid?: { startOnLoad: boolean } };

export function Mermaid() {
  const [ready, setReady] = useState(false);
  const { resolvedTheme } = useTheme();
  useEffect(() => {
    if (resolvedTheme) {
      document.dispatchEvent(new CustomEvent("themechange", { detail: { resolved: resolvedTheme } }));
    }
  }, [resolvedTheme]);
  return <>
    <Script src="/static/vendor/mermaid.min.js?v=1" onReady={() => {
      // The themed initializer owns rendering and needs the original source.
      const mermaid = (window as MermaidWindow).mermaid;
      if (mermaid) mermaid.startOnLoad = false;
      setReady(true);
    }} />
    {ready && <Script src="/static/mermaid-init.js?v=8" />}
  </>;
}
