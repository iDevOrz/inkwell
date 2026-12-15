const tabs = [
  ["overview", "数据概览"],
  ["content", "内容分析"],
  ["logs", "访问记录"],
  ["settings", "统计设置"],
];

export function DashboardTabs({ tab, traffic, start, end, today, admin = true }: {
  tab: string; traffic: string; start?: string; end?: string; today?: string; admin?: boolean;
}) {
  function url(key: string) {
    const query = new URLSearchParams({ tab: key, traffic });
    if (key === "content" && start && end && end === today) {
      const days = (Date.parse(end) - Date.parse(start)) / 86400000 + 1;
      if ([7, 30, 90].includes(days)) query.set("days", String(days));
    }
    if (key !== "content" && start && end) {
      query.set("start", start);
      query.set("end", end);
    }
    return "/admin?" + query;
  }
  return (
    <nav aria-label="流量分析" className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b text-sm">
      {tabs.filter(([key]) => admin || key === "content").map(([key, title]) => (
        <a
          key={key}
          href={url(key)}
          aria-current={tab === key ? "page" : undefined}
          className="border-b-2 border-transparent pb-3 text-muted-foreground aria-[current=page]:border-foreground aria-[current=page]:font-medium aria-[current=page]:text-foreground"
        >
          {title}
        </a>
      ))}
    </nav>
  );
}
