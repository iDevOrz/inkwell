import type { Metadata } from "next";
import Link from "next/link";
import { AdminShell } from "@/components/admin-shell";
import { TrafficChart } from "@/components/traffic-chart";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { analytics, type Traffic } from "@/lib/inkwell";

export const metadata: Metadata = {
  title: "访问统计 · Inkwell",
  robots: { index: false, follow: false },
};

const trafficLabels = { readers: "排除疑似机器人", all: "全部流量", bots: "仅疑似机器人" } as const;

function filterUrl(days: number, traffic: Traffic, article?: number | null) {
  return "/admin/analytics?days=" + days + "&traffic=" + traffic + (article ? "&article=" + article : "");
}

export default async function AnalyticsPage({ searchParams }: {
  searchParams: Promise<{ days?: string; article?: string; traffic?: string }>;
}) {
  const params = await searchParams;
  const query = new URLSearchParams();
  if (typeof params.days === "string" && /^\d{1,3}$/.test(params.days)) query.set("days", params.days);
  if (typeof params.article === "string" && /^\d{1,16}$/.test(params.article)) query.set("article", params.article);
  if (params.traffic === "readers" || params.traffic === "bots" || params.traffic === "all") query.set("traffic", params.traffic);
  const { data, site_title, user, sidebarOpen, csrf } = await analytics(query);
  return (
    <AdminShell site={site_title} user={user} sidebarOpen={sidebarOpen} csrf={csrf} title="访问统计">
      <div className="mx-auto w-full min-w-0 max-w-6xl space-y-5 px-4 py-7 sm:px-7">
        <Card>
          <CardHeader>
            <div className="flex flex-wrap items-start justify-between gap-4">
              <div>
                <CardTitle>文章浏览量</CardTitle>
                <p className="mt-2 text-4xl font-semibold tracking-tight tabular-nums">{data.total.toLocaleString("zh-CN")}</p>
                {data.change && <CardDescription>较上一周期 {data.change}</CardDescription>}
              </div>
              <nav className="flex gap-1 rounded-lg border border-border bg-muted p-1" aria-label="统计周期">
                {[7, 30, 90].map((period) => (
                  <Button key={period} size="sm" variant={period === data.days ? "outline" : "ghost"} asChild>
                    <Link href={filterUrl(period, data.traffic, data.article)} aria-current={period === data.days ? "true" : undefined}>近 {period} 天</Link>
                  </Button>
                ))}
              </nav>
            </div>
            <nav aria-label="流量筛选" className="flex flex-wrap gap-1">
              {(Object.keys(trafficLabels) as Traffic[]).map((traffic) => (
                <Button key={traffic} size="sm" variant={traffic === data.traffic ? "secondary" : "ghost"} asChild>
                  <Link href={filterUrl(data.days, traffic, data.article)}
                    aria-current={traffic === data.traffic ? "true" : undefined}>{trafficLabels[traffic]}</Link>
                </Button>
              ))}
            </nav>
            <CardDescription>按 User-Agent 识别疑似机器人。历史浏览量未分类，仍计入常规统计。</CardDescription>
            {data.article && <div className="flex items-center gap-2 text-sm">{data.article_title}
              <Button variant="link" size="sm" asChild><Link href={filterUrl(data.days, data.traffic)}>清除筛选</Link></Button>
            </div>}
          </CardHeader>
          <CardContent>
            {data.total > 0 ? <><TrafficChart data={data.chart} /><details className="mt-3 text-sm">
              <summary className="cursor-pointer text-muted-foreground">查看每日数据</summary>
              <table className="mt-2 text-left tabular-nums">
                <thead><tr><th className="pr-6" scope="col">日期</th><th scope="col">浏览量</th></tr></thead>
                <tbody>{data.chart.map((day) => <tr key={day.label}><td className="pr-6">{day.label}</td><td>{day.views}</td></tr>)}</tbody>
              </table>
            </details></> : <p className="grid h-40 place-items-center text-muted-foreground">这个周期暂无浏览记录。</p>}
          </CardContent>
        </Card>
        <div className="grid gap-5 lg:grid-cols-2">
          <Card>
            <CardHeader><CardTitle>热门文章</CardTitle></CardHeader>
            <CardContent>
              <Ranking rows={data.articles.map((row) => ({ title: row.title, views: row.views, href: filterUrl(data.days, data.traffic, row.id) }))} />
            </CardContent>
          </Card>
          <Card>
            <CardHeader><CardTitle>访问来源</CardTitle></CardHeader>
            <CardContent>
              <Ranking rows={data.sources.map((row) => ({ title: row.source || "直接或站内访问", views: row.views }))} />
            </CardContent>
          </Card>
        </div>
        {data.recent_visits !== null && <Card>
          <CardHeader>
            <CardTitle>近期访问明细</CardTitle>
            <CardDescription>仅管理员可见。保留最近 7 天，最多显示 50 条。没有可信来源时，IP 显示为未知。</CardDescription>
          </CardHeader>
          <CardContent className="overflow-x-auto">
            {data.recent_visits.length === 0 ? <p className="text-sm text-muted-foreground">没有符合筛选条件的新记录。</p> : (
              <table className="w-full min-w-[36rem] text-left text-sm">
                <thead className="text-muted-foreground">
                  <tr>{["时间（站点时区）", "文章", "IP", "类型", "来源"].map((title) =>
                    <th key={title} scope="col" className="pb-2 pr-4 font-medium">{title}</th>)}</tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {data.recent_visits.map((visit) => {
                    const date = new Date((visit.visited_at + data.timezone_offset * 60) * 1000)
                      .toISOString().slice(0, 19).replace("T", " ");
                    return <tr key={visit.id}>
                      <td className="py-2 pr-4 whitespace-nowrap tabular-nums">{date}</td>
                      <td className="pr-4">{visit.title}</td>
                      <td className="pr-4 font-mono">{visit.ip ?? "未知"}</td>
                      <td className="pr-4 whitespace-nowrap">{visit.is_bot ? "疑似机器人" : "常规"}</td>
                      <td className="pr-4 break-all">{visit.source || "直接或站内访问"}</td>
                    </tr>;
                  })}
                </tbody>
              </table>
            )}
          </CardContent>
        </Card>}
      </div>
    </AdminShell>
  );
}

function Ranking({ rows }: { rows: { title: string; views: number; href?: string }[] }) {
  if (!rows.length) return <p className="text-sm text-muted-foreground">暂无记录</p>;
  const top = rows[0].views;
  return (
    <ol className="grid gap-4 text-sm">
      {rows.map(({ title, views, href }) => (
        <li key={href ?? title}>
          <div className="flex justify-between gap-4">
            {href ? <Link className="min-w-0 break-all hover:underline" href={href}>{title}</Link> : <span className="min-w-0 break-all">{title}</span>}
            <span className="tabular-nums">{views}</span>
          </div>
          <div aria-hidden="true" className="mt-1.5 h-1 rounded-full bg-muted">
            <div className="h-full rounded-full bg-chart-1" style={{ width: (views / top * 100) + "%" }} />
          </div>
        </li>
      ))}
    </ol>
  );
}
