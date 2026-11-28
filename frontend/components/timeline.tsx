"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import type { Timeline as TimelineData } from "@/lib/inkwell";

export function Timeline({ initial, cursor, showFullTimeline }: { initial: TimelineData["timeline"]; cursor: TimelineData["more"]; showFullTimeline: boolean }) {
  const [entries, setEntries] = useState(initial);
  const [more, setMore] = useState(cursor);
  const [loading, setLoading] = useState(false);
  const [failed, setFailed] = useState(false);
  const busy = useRef(false);
  const marker = useRef<HTMLDivElement>(null);

  const loadMore = useCallback(async () => {
    if (busy.current || !more) return;
    const query = new URLSearchParams({
      before_ts: String(more.before_ts), before_id: String(more.before_id), last_year: more.last_year,
    });
    busy.current = true;
    setLoading(true);
    setFailed(false);
    try {
      const result = await fetch("/api/public/timeline?" + query, { cache: "no-store" });
      if (!result.ok) throw new Error("Timeline request failed");
      const next: TimelineData = await result.json();
      setEntries((current) => [...current, ...next.timeline]);
      setMore(next.more);
    } catch {
      setFailed(true);
    } finally {
      busy.current = false;
      setLoading(false);
    }
  }, [more]);

  useEffect(() => {
    const target = marker.current;
    if (!target || !more || failed || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) void loadMore();
    }, { rootMargin: "200px" });
    observer.observe(target);
    return () => observer.disconnect();
  }, [more, failed, loadMore]);

  return <>
    <ol>
      {entries.map(({ year, url, post }) => (
        <li key={post.id} className={"grid grid-cols-[3rem_1rem_minmax(0,1fr)] gap-2 sm:grid-cols-[4rem_1rem_minmax(0,1fr)]" + (year ? " [--year-gap:1rem]" : "")}>
          <span className="pt-[calc(0.25rem+var(--year-gap,0rem))] text-right text-sm font-medium">{year}</span>
          <span aria-hidden="true" className="relative flex justify-center border-r border-border">
            <span className={"absolute top-[calc(0.625rem+var(--year-gap,0rem))] right-0 translate-x-1/2 rounded-full border border-foreground " + (year ? "size-2.5 bg-foreground" : "size-1.5 bg-background")} />
          </span>
          <div className="grid grid-cols-[3.25rem_minmax(0,1fr)] items-baseline gap-2 pt-[calc(0.25rem+var(--year-gap,0rem))] pb-1 pl-3 sm:pl-4">
            <time dateTime={post.published_label} className="font-mono text-xs text-muted-foreground">{post.published_month_day}</time>
            <a href={url} className="break-words text-sm hover:underline sm:text-base">{post.title}</a>
          </div>
        </li>
      ))}
    </ol>
    {(more || showFullTimeline) && <div ref={marker} className="mt-8 flex flex-wrap items-center gap-2">
      {more && <Button type="button" variant="outline" disabled={loading} onClick={() => void loadMore()}>{loading ? "加载中…" : "加载更早的文章"}</Button>}
      {showFullTimeline && <Button variant="ghost" asChild><a href="/timeline/all">查看完整时间线</a></Button>}
      {failed && <p role="status" className="text-sm text-muted-foreground">加载失败，可以再试一次。</p>}
    </div>}
  </>;
}
