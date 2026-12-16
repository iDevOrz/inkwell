import ContentAnalysis from "./content-analysis";
import { DashboardTabs } from "./dashboard-tabs";
import { AdminShell } from "@/components/admin-shell";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { adminData } from "@/lib/inkwell";
import { Visits } from "./traffic/interactive";
import { TrafficOverview, shift, type Report } from "./traffic/overview";

export const metadata = { title: "仪表盘 · Inkwell", robots: { index: false, follow: false } };

const path = "/admin";
const input = "rounded-md border bg-background px-3 h-9 text-sm min-w-0";
export default async function TrafficPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[]>>;
}) {
  const params = await searchParams;
  if (params.tab === "content") return <ContentAnalysis params={params} />;
  const query = new URLSearchParams();
  for (const field of ["q", "visitor", "region", "channel", "traffic", "start", "end", "page"]) {
    const v = params[field];
    if (typeof v === "string" && v.length <= 200 && v && (field !== "page" || /^[1-9][0-9]{0,5}$/.test(v)))
      query.set(field, v);
  }
  const tab = params.tab === "settings" || params.tab === "logs" ? params.tab : "overview";
  const apiQuery = new URLSearchParams(query);
  if (tab !== "logs") apiQuery.set("summary", "true");
  const d = await adminData<Report>(
    "traffic?" + apiQuery,
    path + "?" + new URLSearchParams({ ...Object.fromEntries(query), tab }),
    "/admin?tab=content",
  );
  const traffic = query.get("traffic") || "readers";
  const range = new URLSearchParams({ start: d.start, end: d.end, traffic }).toString();
  const url = (extra: Record<string, string>) =>
    path + "?" + new URLSearchParams({ start: d.start, end: d.end, traffic, tab, ...extra });
  const shortcuts = [
    ["今天", d.today, d.today],
    ["昨天", shift(d.today, -1), shift(d.today, -1)],
    ["近 7 天", shift(d.today, -6), d.today],
    ["近 30 天", shift(d.today, -29), d.today],
    ["本月", d.today.slice(0, 8) + "01", d.today],
  ];
  const filter = Object.fromEntries(query);
  return (
    <AdminShell title="全站流量" site={d.site_title} user={d.user} csrf={d.csrf} sidebarOpen={d.sidebarOpen}>
      <div className="mx-auto w-full min-w-0 max-w-7xl space-y-5 px-4 py-6 sm:px-7">
        <DashboardTabs tab={tab} traffic={traffic} start={d.start} end={d.end} today={d.today} />
        {d.policy.enabled === 0 && (
          <p role="status" className="text-sm text-amber-600">
            统计采集已暂停，已有数据仍可查询。
          </p>
        )}
        {tab !== "settings" && (
          <form className="flex flex-wrap items-center gap-2" action={path}>
            <input type="hidden" name="tab" value={tab} />
            {shortcuts.map(([name, start, end]) => (
              <a
                key={name}
                href={url({ ...filter, page: "1", start, end })}
                className={
                  "rounded-md px-2 py-2 text-sm " +
                  (d.start === start && d.end === end ? "bg-muted font-medium" : "text-muted-foreground")
                }
              >
                {name}
              </a>
            ))}
            <input
              className={input}
              type="date"
              aria-label="开始日期"
              name="start"
              max={d.today}
              defaultValue={d.start}
            />
            <span className="text-muted-foreground">至</span>
            <input
              className={input}
              type="date"
              aria-label="结束日期"
              name="end"
              max={d.today}
              defaultValue={d.end}
            />
            <select className={input} name="traffic" defaultValue={traffic} aria-label="流量类型">
              <option value="readers">排除疑似机器人</option>
              <option value="all">全部流量</option>
              <option value="bots">仅疑似机器人</option>
            </select>
            {tab === "logs" && (
              <>
                <div className="basis-full" />
                <input
                  className={input + " grow"}
                  name="q"
                  defaultValue={filter.q}
                  aria-label="检索日志"
                  placeholder="IP、标题、路径、入口、搜索词、判定或 UA"
                />
                <input
                  className={input}
                  name="region"
                  aria-label="地域"
                  placeholder="国家、省份或城市"
                  defaultValue={filter.region}
                />
                <select className={input} name="channel" aria-label="渠道" defaultValue={filter.channel}>
                  <option value="">全部渠道</option>
                  {["站内", "无来源", "AI 助手", "搜索引擎", "社交媒体", "UTM", "外部网站"].map((x) => (
                    <option key={x}>{x}</option>
                  ))}
                </select>
                {filter.visitor && (
                  <>
                    <input name="visitor" type="hidden" value={filter.visitor} />
                    <span className="text-sm">已限定同一访客</span>
                  </>
                )}
                <a className="px-2 text-sm underline" href={url({})}>
                  清除条件
                </a>
              </>
            )}
            <Button type="submit">应用筛选</Button>
          </form>
        )}
        {tab === "overview" && <TrafficOverview d={d} traffic={traffic} />}
        {tab === "logs" && (
          <Card className="min-w-0">
            <CardHeader className="flex flex-wrap items-center justify-between gap-3">
              <CardTitle>访问记录</CardTitle>
              <a
                className="text-sm underline"
                href={"/api/admin/traffic?" + new URLSearchParams({ ...filter, export: "csv" })}
              >
                导出 CSV（最新 5,000 条）
              </a>
            </CardHeader>
            <CardContent>
              <p className="mb-4 text-xs text-muted-foreground">
                每页 50 条 · 明细保留 {d.policy.keep_days} 天 · 原始 IP 最多保留 7 天 · 点击客户端查看 UA
              </p>
              {filter.visitor && d.rows.length > 0 && (
                <div className="mb-4 flex flex-wrap gap-4 rounded-lg bg-muted p-3 text-sm">
                  <strong>本页轨迹</strong>
                  <span>{new Set(d.rows.map(r => r.session_key).filter(Boolean)).size} 个已识别会话</span>
                  <span>{d.rows.length} 条请求</span>
                  <span>{d.rows.filter(r => r.counted && !r.bot).length} 次有效阅读</span>
                  <span>访问跨度 {Math.max(...d.rows.map(r => r.visited_at)) - Math.min(...d.rows.map(r => r.visited_at))} 秒</span>
                </div>
              )}
              <Visits rows={d.rows} offset={d.offset} csrf={d.csrf} range={range} />
              <nav className="mt-4 flex justify-end gap-5 text-sm" aria-label="日志分页">
                {d.page > 1 && <a href={url({ ...filter, page: String(d.page - 1) })}>上一页</a>}第 {d.page}{" "}
                页{d.more && <a href={url({ ...filter, page: String(d.page + 1) })}>下一页</a>}
              </nav>
            </CardContent>
          </Card>
        )}
        {tab === "settings" && (
          <Card className="max-w-2xl">
            <CardHeader>
              <CardTitle>采集与保留</CardTitle>
            </CardHeader>
            <CardContent>
              <form action="/admin/traffic" method="post" className="space-y-5 text-sm">
                <input type="hidden" name="csrf" value={d.csrf} />
                <input type="hidden" name="action" value="settings" />
                <label className="block">
                  <input type="checkbox" name="enabled" defaultChecked={!!d.policy.enabled} />{" "}
                  采集公开页面与文章访问
                </label>
                <label className="block">
                  <input type="checkbox" name="geo" defaultChecked={!!d.policy.geo} /> 启用地域解析（优先使用本地 MMDB）
                </label>
                <p className="text-muted-foreground">
                  {d.geo_available
                    ? "地域库已加载"
                    : "未加载本地库。将 GeoLite2-City.mmdb 或 dbip-city-lite.mmdb 放入数据目录并重启后端。"}
                </p>
                <label className="block">
                  <input type="checkbox" name="geo_online" defaultChecked={!!d.policy.geo_online} /> 允许使用 IPWho.is 补充地域
                </label>
                <p className="text-muted-foreground">
                  需启用地域解析。本地库和缓存均未命中时，后台会将访客公网 IP 发送至 IPWho.is。没有本地库时也会发送。
                  每天最多请求 900 次，结果按加盐 IP 摘要缓存 30 天。关闭在线补充并保存可清空缓存。
                </p>
                <label className="block">
                  访问明细保留天数{" "}
                  <input
                    type="number"
                    className={input + " w-24"}
                    required
                    min={1}
                    max={90}
                    name="keep_days"
                    defaultValue={d.policy.keep_days}
                  />
                </label>
                <p className="text-muted-foreground">
                  缩短保留期会立即清理过期明细，无法恢复。原始 IP 最多保留 7 天，匿名浏览量持续保留。
                </p>
                <label className="block">
                  排除 IP 或网段
                  <textarea
                    name="exclusions"
                    rows={5}
                    maxLength={4096}
                    className="mt-2 block w-full rounded-md border bg-background p-3 font-mono"
                    placeholder="192.0.2.1&#10;2001:db8::/32"
                    defaultValue={d.policy.exclusions}
                  />
                </label>
                <p className="text-muted-foreground">
                  每行一个 IP 或 CIDR，可用 # 添加注释。排除规则仅影响新记录。已登录的内容管理人员始终排除。
                </p>
                <Button type="submit">保存设置</Button>
              </form>
            </CardContent>
          </Card>
        )}
        <p className="text-xs text-muted-foreground">
          地域数据来源依配置而定 · <a className="underline" href="https://db-ip.com/" rel="noreferrer">IP Geolocation by DB-IP</a> · MaxMind · IPWho.is
        </p>
      </div>
    </AdminShell>
  );
}
