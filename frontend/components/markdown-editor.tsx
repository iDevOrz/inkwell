"use client";

import { useState } from "react";
import Script from "next/script";
import { Mermaid } from "@/components/mermaid";
import { Textarea } from "@/components/ui/textarea";

export function MarkdownEditor({ initial }: { initial: string }) {
  const [loaded, setLoaded] = useState(false);
  return (
    <>
      <link rel="stylesheet" href="/static/vditor/dist/index.css?v=1" />
      <Mermaid />
      <div id="vditor" />
      <Textarea id="body-input" name="body" aria-label="正文" rows={16} hidden={loaded}
        className="font-mono" defaultValue={initial} />
      <Script src="/static/vditor/dist/index.min.js?v=1" onReady={() => setLoaded(true)} />
      {loaded && <Script src="/static/vditor-editor.js?v=5" />}
    </>
  );
}
