"use client";

import { useState } from "react";
import { Button } from "@/components/ui/button";

export function CopyLink({ href, label = "复制链接" }: { href: string; label?: string }) {
  const [status, setStatus] = useState("");
  return <Button variant="ghost" size="sm" type="button" onClick={async () => {
    try {
      await navigator.clipboard.writeText(href);
      setStatus("已复制");
    } catch {
      setStatus("复制失败");
    }
  }}>{status || label}</Button>;
}
