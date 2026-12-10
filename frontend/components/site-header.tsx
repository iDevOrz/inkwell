import { Search } from "lucide-react";
import { ThemeToggle } from "@/components/theme";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

export function SiteHeader({ title, avatar, home }: { title: string; avatar?: string; home?: boolean }) {
  return (
    <header className="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-3 px-5 py-4">
      <a href="/" aria-current={home ? "page" : undefined} className="inline-flex items-center gap-3 font-semibold tracking-tight">
        {avatar && <img src={avatar} width={44} height={44} alt="" referrerPolicy="no-referrer" className="rounded-lg" />}
        {title}
      </a>
      <div className="flex items-center gap-2">
        <form className="flex min-w-0 items-center gap-1" method="get" action="/search" role="search">
          <Input type="search" name="q" placeholder="搜索…" aria-label="搜索文章" className="max-w-36" />
          <Button type="submit" variant="ghost" size="icon" aria-label="搜索"><Search /></Button>
        </form>
        <ThemeToggle />
      </div>
    </header>
  );
}
