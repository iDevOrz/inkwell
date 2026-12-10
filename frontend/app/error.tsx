"use client";

import { useEffect } from "react";
import { Button } from "@/components/ui/button";

export default function ErrorPage({ error, reset }: { error: Error; reset: () => void }) {
  useEffect(() => console.error("Inkwell page error", error), [error]);
  return <main className="mx-auto max-w-xl px-5 py-20">
    <h1 className="mb-4 text-3xl font-semibold">页面暂时无法加载</h1>
    <Button type="button" onClick={reset}>重试</Button>
  </main>;
}
