"use client";

import { useEffect, useRef, useState } from "react";
import Script from "next/script";
import { Mermaid } from "@/components/mermaid";

declare global {
  interface Window {
    mountInkwellEditor?: (root: HTMLElement, ready: () => void) => () => void;
  }
}

export function MarkdownEditor({ initial }: { initial: string }) {
  const root = useRef<HTMLDivElement>(null);
  const [library, setLibrary] = useState(false);
  const [adapter, setAdapter] = useState(false);
  const [state, setState] = useState<"loading" | "ready" | "fallback">("loading");
  const fallback = state === "fallback";

  useEffect(() => {
    if (state !== "loading") return;
    const timer = window.setTimeout(() => setState("fallback"), 12000);
    return () => window.clearTimeout(timer);
  }, [state]);

  useEffect(() => {
    if (fallback || !adapter || !root.current || !window.mountInkwellEditor) return;
    try {
      return window.mountInkwellEditor(root.current, () => setState("ready"));
    } catch {
      setState("fallback");
    }
  }, [adapter, fallback]);

  return (
    <div className="markdown-workspace" data-state={state}>
      <link rel="stylesheet" href="/static/vditor/dist/index.css?v=1" />
      <Mermaid />
      <div id="vditor" ref={root} data-managed="react" />
      {state === "loading" && <div role="status" className="editor-loading rounded-md border bg-muted/30 text-sm text-muted-foreground">正在加载编辑器…</div>}
      {fallback && <p role="status" className="mb-2 text-sm text-muted-foreground">编辑器加载失败，可继续使用 Markdown 文本框。</p>}
      <textarea id="body-input" name="body" aria-label="正文" rows={16}
        className="w-full min-w-0 rounded-md border p-3 font-mono" defaultValue={initial} />
      <Script src="/static/vditor/dist/index.min.js?v=1" onReady={() => setLibrary(true)} onError={() => setState("fallback")} />
      {library && <Script src="/static/vditor-editor.js?v=6" onReady={() => setAdapter(true)} onError={() => setState("fallback")} />}
    </div>
  );
}
