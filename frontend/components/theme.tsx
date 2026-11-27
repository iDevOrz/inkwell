"use client";

import { ThemeProvider, useTheme } from "next-themes";
import { SunMoon } from "lucide-react";
import { Button } from "@/components/ui/button";

export function SiteTheme({ children }: { children: React.ReactNode }) {
  return <ThemeProvider attribute="class" storageKey="inkwell-theme">{children}</ThemeProvider>;
}

export function ThemeToggle() {
  const { resolvedTheme, setTheme } = useTheme();
  return (
    <Button type="button" variant="ghost" size="icon" aria-label="切换亮暗主题"
      onClick={() => setTheme(resolvedTheme === "dark" ? "light" : "dark")}>
      <SunMoon />
    </Button>
  );
}
