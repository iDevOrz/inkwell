import Link from "next/link";
import { AdminShell } from "@/components/admin-shell";
import { Trend } from "./traffic/interactive";
import { DashboardTabs } from "./dashboard-tabs";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { analytics, type Traffic } from "@/lib/inkwell";

const trafficLabels = { readers: "排除疑似机器人", all: "全部流量", bots: "仅疑似机器人" } as const;
const clientDimensions = { browser: "浏览器", platform: "操作系统", device: "设备类型" } as const;

function filterUrl(days: number, traffic: Traffic, article?: number | null, tag?: number | null) {
  const query = new URLSearchParams({ days: String(days), traffic });
  if (article) query.set("article", String(article));
  if (tag) query.set("tag", String(tag));
  return "/admin?tab=content&" + query;
}

function sourceLabel(source: string) {
  if (source === "") return "历史来源未区分";
  if (source === ":internal") return "站内跳转";
  if (source === ":unknown") return "无来源信息";
  if (source.startsWith(":utm:")) return "UTM · " + source.slice(5);
  return source;
}

const formatNumber = new Intl.NumberFormat("zh-CN");

export default async function ContentAnalysis({ params }: {
  params: Record<string, string | string[]>;
}) {
  const query = new URLSearchParams();
  if (typeof params.days === "string" && /^\d{1,3}$/.test(params.days)) query.set("days", params.days);
  for (const name of ["article", "tag"] as const) {
    const value = params[name];
    if (typeof value === "string" && /^[1-9]\d{0,15}$/.test(value)) query.set(name, value);
  }
  if (params.traffic === "readers" || params.traffic === "bots" || params.traffic === "all") query.set("traffic", params.traffic);
  const { data, site_title, user, sidebarOpen, csrf } = await analytics(query);
  const clients = data.clients ?? [];
  const firstDay = data.first_day ?? data.chart.find((day) => day.views > 0)?.label;
  const chart = data.chart.map((day, index) => ({
    ...day,
    covered: day.covered ?? (firstDay !== undefined && day.label >= firstDay),
    today: day.today ?? index === data.chart.length - 1,
  }));
  const [matched, site] = data.site_share ?? [0, 0];
  const change = data.complete_change ?? null;
  const clientViews = clients.reduce((total, rank) => total + (rank.dimension === "browser" ? rank.views : 0), 0);

  return (
    <AdminShell site={site_title} user={user} sidebarOpen={sidebarOpen} csrf={csrf} title="内容分析">
      <div className="mx-auto w-full min-w-0 max-w-7xl space-y-5 px-4 py-6 sm:px-7">
        <DashboardTabs tab="content" traffic={data.traffic} admin={user.role === "admin"}
          start={chart[0]?.label} end={chart.at(-1)?.label} />
        <div className="flex flex-wrap items-center justify-between gap-3">
          <nav aria-label="统计周期" className="flex gap-1 rounded-lg border border-border bg-muted p-1">
            {[7, 30, 90].map((period) => (
              <Button key={period} size="sm" variant={period === data.days ? "outline" : "ghost"} asChild>
                <Link href={filterUrl(period, data.traffic, data.article, data.tag)}
                  aria-current={period === data.days ? "true" : undefined}>近 {period} 天</Link>
              </Button>
            ))}
          </nav>
          <form className="flex flex-wrap items-center gap-2" action="/admin" method="get">
            <input type="hidden" name="tab" value="content" />
            <input name="days" type="hidden" value={data.days} />
            {data.article && <input name="article" type="hidden" value={data.article} />}
            <select aria-label="流量类型" name="traffic" defaultValue={data.traffic}
              className="h-9 rounded-md border border-border bg-background px-2 text-sm">
              {(Object.keys(trafficLabels) as Traffic[]).map((traffic) =>
                <option key={traffic} value={traffic}>{trafficLabels[traffic]}</option>)}
            </select>
            <select aria-label="文章标签" name="tag" defaultValue={data.tag ?? 0}
              className="h-9 max-w-52 rounded-md border border-border bg-background px-2 text-sm">
              <option value="0">所有标签</option>
              {(data.tags ?? []).map((tag) => <option key={tag.id} value={tag.id}>{tag.name}</option>)}
            </select>
            <Button type="submit" variant="outline" size="sm">应用筛选</Button>
          </form>
        </div>

        {data.article && <div className="flex flex-wrap items-center gap-2 text-sm">
          <span>文章 · {data.article_title}</span>
          <Button variant="link" size="sm" asChild>
            <Link href={filterUrl(data.days, data.traffic, null, data.tag)}>清除文章筛选</Link>
          </Button>
        </div>}

        <div className={user.role === "admin" ? "grid gap-4 sm:grid-cols-2 xl:grid-cols-4" : "grid gap-4 sm:grid-cols-3"}>
          <Metric title="文章浏览量" value={data.total} caption={
            change === null ? undefined :
              "已完成日期较上周期 " + (change > 0 ? "+" : "") + formatNumber.format(change) + " 次"
          } />
          {user.role === "admin" && <Metric title="占全站浏览量" value={site ? (100 * matched / site).toFixed(1) + "%" : "—"}
            caption={site ? `所选期间留存明细 · ${matched.toLocaleString()} / ${site.toLocaleString()} 次` : "所选期间暂无全站访问明细"} />}
          <Metric title="被浏览的文章" value={data.active_articles} />
          <Metric title="外部引荐与 UTM" value={data.attributed_views} />
        </div>

        <div className="grid gap-5 xl:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
          <Card className="min-w-0">
            <CardHeader>
              <CardTitle>每日浏览趋势</CardTitle>
              {firstDay && <CardDescription>最早记录 {firstDay} · 今天仍在统计</CardDescription>}
            </CardHeader>
            <CardContent>
              {firstDay ? <>
                <Trend values={{ pv: data.total }} data={chart.map(day => ({
                  label: day.label, pv: day.covered ? day.views : null,
                }))} />
                <details className="mt-3 text-sm">
                  <summary className="cursor-pointer text-muted-foreground">查看每日数据</summary>
                  <table className="mt-2 text-left tabular-nums">
                    <thead><tr><th className="pr-6" scope="col">日期</th><th scope="col">浏览量</th></tr></thead>
                    <tbody>{chart.map((day) => <tr key={day.label}>
                      <td className="pr-6">{day.label}{day.today ? "（统计中）" : ""}</td>
                      <td>{day.covered ? formatNumber.format(day.views) : "无可用记录"}</td>
                    </tr>)}</tbody>
                  </table>
                </details>
              </> : <p className="grid min-h-40 place-items-center text-muted-foreground">暂无浏览记录。</p>}
            </CardContent>
          </Card>
          <Card className="min-w-0">
            <CardHeader><CardTitle>访问来源</CardTitle></CardHeader>
            <CardContent>
              <Ranking total={data.total} rows={data.sources.map((row) => ({
                key: row.source, title: sourceLabel(row.source), views: row.views,
              }))} />
            </CardContent>
          </Card>
        </div>

        <Card>
          <CardHeader><CardTitle>热门文章</CardTitle></CardHeader>
          <CardContent>
            <Ranking total={data.total} rows={data.articles.map((row) => ({
              key: row.id, title: row.title, views: row.views,
              href: filterUrl(data.days, data.traffic, row.id, data.tag),
            }))} />
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>浏览器与设备</CardTitle>
            <CardDescription>所选范围内 {formatNumber.format(clientViews)} 次浏览带有浏览器或设备统计，共 {formatNumber.format(data.total)} 次。</CardDescription>
          </CardHeader>
          <CardContent>
            {clientViews > 0 ? <div className="grid gap-6 lg:grid-cols-3">
              {(Object.keys(clientDimensions) as (keyof typeof clientDimensions)[]).map((dimension) =>
                <section key={dimension} className="min-w-0 space-y-3">
                  <h3 className="text-sm font-medium">{clientDimensions[dimension]}</h3>
                  <Ranking total={clientViews} rows={clients.filter((row) => row.dimension === dimension)
                    .map((row) => ({ key: row.label, title: row.label, views: row.views }))} />
                </section>)}
            </div> : <p className="text-sm text-muted-foreground">暂无新版采集记录。</p>}
          </CardContent>
        </Card>

        {data.recent_visits !== null && <details className="rounded-xl border border-border bg-card p-5">
          <summary className="cursor-pointer font-semibold">近期访问明细</summary>
          <p className="mt-2 text-sm text-muted-foreground">仅管理员可见。保留最近 7 天，最多显示 50 条。仅在配置可信代理时记录转发 IP。</p>
          {data.recent_visits.length === 0 ? <p className="mt-3 text-sm text-muted-foreground">没有符合筛选条件的新记录。</p> : (
            <div className="mt-4 overflow-x-auto">
              <table className="w-full min-w-[48rem] text-left text-sm">
                <thead className="text-muted-foreground">
                  <tr>{["时间（站点时区）", "文章", "IP", "类型", "来源", "浏览器与设备"].map((title) =>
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
                      <td className="pr-4 break-all">{sourceLabel(visit.source)}</td>
                      <td>{[visit.browser, visit.platform, visit.device].filter(Boolean).join(" · ") || "无历史记录"}</td>
                    </tr>;
                  })}
                </tbody>
              </table>
            </div>
          )}
        </details>}
      </div>
    </AdminShell>
  );
}

function Metric({ title, value, caption }: { title: string; value?: number | string; caption?: string }) {
  return <Card>
    <CardHeader>
      <CardTitle className="text-sm font-medium text-muted-foreground">{title}</CardTitle>
      <p className="text-3xl font-semibold tracking-tight tabular-nums">{typeof value === "number" ? formatNumber.format(value) : value ?? "—"}</p>
      {caption && <CardDescription>{caption}</CardDescription>}
    </CardHeader>
  </Card>;
}

function Ranking({ rows, total }: { rows: { key: number | string; title: string; views: number; href?: string }[]; total: number }) {
  if (!rows.length) return <p className="text-sm text-muted-foreground">暂无记录</p>;
  return <ol className="space-y-3 text-sm">
    {rows.map(({ key, title, views, href }) => {
      const share = total > 0 ? views / total * 100 : 0;
      return <li key={key}>
        <div className="flex justify-between gap-3">
          {href ? <Link className="min-w-0 break-words hover:underline" href={href}>{title}</Link> :
            <span className="min-w-0 break-all">{title}</span>}
          <span className="shrink-0 whitespace-nowrap tabular-nums">
            {formatNumber.format(views)} <span className="text-muted-foreground">· {share.toFixed(0)}%</span>
          </span>
        </div>
        <div aria-hidden="true" className="mt-1.5 h-1 rounded-full bg-muted">
          <div className="h-full rounded-full bg-chart-1" style={{ width: share + "%" }} />
        </div>
      </li>;
    })}
  </ol>;
}
