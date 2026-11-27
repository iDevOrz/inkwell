"use client";

import { useEffect, useState } from "react";
import { List } from "lucide-react";
import type { Heading } from "@/lib/inkwell";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from "@/components/ui/sheet";

export function ArticleToc({ headings }: { headings: Heading[] }) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState("");
  useEffect(() => {
    const elements = headings.flatMap(({ id }) => {
      const node = document.getElementById(id);
      return node ? [node] : [];
    });
    function update() {
      const current = elements.findLast((node) => node.getBoundingClientRect().top <= 112);
      setActive(current?.id ?? "");
    }
    update();
    window.addEventListener("scroll", update, { passive: true });
    return () => window.removeEventListener("scroll", update);
  }, [headings]);

  if (!headings.length) return null;
  const links = (close?: () => void) => (
    <nav aria-label="本文目录" className="grid gap-1 text-sm">
      {headings.map(({ id, label, level }) => (
        <a key={id} href={"#" + id} onClick={close} aria-current={active === id ? "location" : undefined}
          className="rounded-md px-2 py-1.5 text-muted-foreground hover:bg-accent hover:text-foreground aria-[current=location]:bg-accent aria-[current=location]:text-foreground"
          style={{ marginInlineStart: Math.max(0, level - 2) * 10 }}>{label}</a>
      ))}
    </nav>
  );
  return (
    <>
      <aside className="hidden lg:block">
        <div className="sticky top-24 max-h-[calc(100vh-7rem)] overflow-auto">
          <h2 className="mb-3 px-2 text-sm font-semibold">本文目录</h2>
          {links()}
        </div>
      </aside>
      <div className="fixed top-16 right-4 z-20 lg:hidden">
        <Sheet open={open} onOpenChange={setOpen}>
          <SheetTrigger asChild>
            <Button variant="outline" size="icon" aria-label="打开本文目录"><List /></Button>
          </SheetTrigger>
          <SheetContent aria-describedby={undefined}>
            <SheetHeader><SheetTitle>本文目录</SheetTitle></SheetHeader>
            <div className="overflow-y-auto px-4 pb-4">{links(() => setOpen(false))}</div>
          </SheetContent>
        </Sheet>
      </div>
    </>
  );
}
