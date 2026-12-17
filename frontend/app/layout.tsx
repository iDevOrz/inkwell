import { PageView } from "@/components/page-view";
import type { Metadata } from "next";
import { SiteTheme } from "@/components/theme";
import "./globals.css";

export const metadata: Metadata = {
  title: "Inkwell",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="zh-CN" suppressHydrationWarning>
      <body className="min-h-screen antialiased"><PageView /><SiteTheme>{children}</SiteTheme></body>
    </html>
  );
}
