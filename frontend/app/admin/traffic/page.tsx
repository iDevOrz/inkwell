import { AdminShell } from "@/components/admin-shell";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { adminData } from "@/lib/inkwell";
import { Visits, Trend, type Visit } from "./interactive";
import { sourceName } from "./source";

export const metadata = { title: "全站流量 · Inkwell", robots: { index: false, follow: false } };

type Report = {
  today: string;
  start: string;
  end: string;
  offset: number;
  rows: Visit[];
  page: number;
  more: boolean;
  policy: { enabled: number; geo: number; keep_days: number; exclusions: string };
  geo_available: boolean;
  totals: number[];
  unique: number[];
  trend: [string, number, number, number, number][];
  ranks: [string, string, number][];
};
const path = "/admin/traffic";
const input = "rounded-md border bg-background px-3 h-9 text-sm min-w-0";
const fmt = new Intl.NumberFormat("zh-CN");
const shift = (iso: string, n: number) => new Date(Date.parse(iso) + n * 86400000).toISOString().slice(0, 10);
const tabs = [
  ["overview", "数据概览"],
  ["logs", "访问记录"],
  ["settings", "统计设置"],
];
const dimensions = [
  ["channel", "来源渠道"],
  ["region", "地域分布"],
  ["source", "访问来源"],
  ["path", "热门页面"],
];

function points(d: Report) {
  const hourly = d.start === d.end;
  const currentHour = new Date(Date.now() + d.offset * 60000).getUTCHours();
  const length = hourly
    ? d.end === d.today
      ? currentHour + 1
      : 24
    : 1 + Math.round((Date.parse(d.end) - Date.parse(d.start)) / 86400000);
  return Array.from({ length }, (_, i) => {
    const day = hourly ? d.start : shift(d.start, i);
    const row = d.trend.find(([date, h]) => day === date && (!hourly || h === i));
    const expired = day < shift(d.today, -d.policy.keep_days);
    return {
      label: hourly ? String(i).padStart(2, "0") + ":00" : day.slice(5),
      pv: row?.[2] ?? 0,
      uv: expired || (!row?.[3] && row?.[2]) ? null : (row?.[3] ?? 0),
      ips: expired || (!row?.[4] && row?.[2]) ? null : (row?.[4] ?? 0),
    };
  });
}

export default async function TrafficPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[]>>;
}) {
  const params = await searchParams;
  const query = new URLSearchParams();
  for (const field of ["q", "visitor", "region", "channel", "traffic", "start", "end", "page"]) {
    const v = params[field];
    if (typeof v === "string" && v.length <= 200 && v && (field !== "page" || /^[1-9][0-9]{0,5}$/.test(v)))
      query.set(field, v);
  }
  const tab = params.tab === "settings" || params.tab === "logs" ? params.tab : "overview";
  const d = await adminData<Report>("traffic?" + query, path);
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
  const [uv, ips, known, identified] = d.unique;
  const partial = known < d.totals[4] || identified < d.totals[4];
  const filter = Object.fromEntries(query);
  return (
    <AdminShell title="全站流量" site={d.site_title} user={d.user} csrf={d.csrf} sidebarOpen={d.sidebarOpen}>
      <div className="mx-auto w-full min-w-0 max-w-7xl space-y-5 px-4 py-6 sm:px-7">
        <nav aria-label="流量分析" className="flex flex-wrap items-center gap-5 border-b text-sm">
          {tabs.map(([key, title]) => (
            <a
              key={key}
              href={url({ tab: key })}
              aria-current={tab === key ? "page" : undefined}
              className="border-b-2 border-transparent pb-3 text-muted-foreground aria-[current=page]:border-foreground aria-[current=page]:font-medium aria-[current=page]:text-foreground"
            >
              {title}
            </a>
          ))}
          <a href="/admin/analytics" className="ml-auto pb-3 text-muted-foreground">
            文章统计 →
          </a>
        </nav>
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
                  placeholder="IP、标题、路径、来源、设备或 UA"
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
        {tab === "overview" && (
          <>
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
              {["今日 PV", "昨日 PV", "本月 PV", "累计 PV"].map((label, i) => (
                <Card key={label} className="py-4">
                  <CardContent>
                    <p className="text-sm text-muted-foreground">{label}</p>
                    <p className="mt-1 text-2xl font-semibold tabular-nums">{fmt.format(d.totals[i])}</p>
                  </CardContent>
                </Card>
              ))}
            </div>
            <Card>
              <CardHeader>
                <CardTitle>{d.start === d.end ? "分时" : "每日"}趋势</CardTitle>
                <p className="text-xs text-muted-foreground">
                  {d.start} 至 {d.end} · 最多 90 天 · 站点时区
                </p>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="flex flex-wrap gap-x-10 gap-y-3">
                  {[
                    ["浏览量 PV", d.totals[4]],
                    ["访客 UV", known ? uv : null],
                    ["独立 IP", identified ? ips : null],
                  ].map(([name, value]) => (
                    <div key={name}>
                      <p className="text-xs text-muted-foreground">{name}</p>
                      <strong className="text-2xl tabular-nums">
                        {typeof value === "number" ? fmt.format(value) : "—"}
                      </strong>
                    </div>
                  ))}
                </div>
                <Trend data={points(d)} />
                <p className="text-xs leading-5 text-muted-foreground">
                  PV 自启用全站采集起累计。UV 优先按匿名标识去重，否则按 IP
                  和浏览器标识估算。排名及去重仅使用最近 {d.policy.keep_days} 天保留的明细。
                  {partial && "所选范围内部分明细缺失或无法识别，去重统计不完整。"}
                </p>
              </CardContent>
            </Card>
            <div className="grid gap-4 lg:grid-cols-2">
              {dimensions.map(([key, title]) => {
                const ranks = d.ranks.filter(([k]) => k === key);
                return (
                  <Card key={key}>
                    <CardHeader>
                      <CardTitle>{title}</CardTitle>
                    </CardHeader>
                    <CardContent className="space-y-3">
                      {!ranks.length && (
                        <p className="text-sm text-muted-foreground">
                          {key === "region" && !d.geo_available
                            ? "未配置离线地域库，请查看统计设置。"
                            : "暂无数据"}
                        </p>
                      )}
                      {ranks.map(([, label, count]) => (
                        <a
                          key={label}
                          className="block text-sm hover:underline"
                          href={url({
                            tab: "logs",
                            [key === "region" || key === "channel" ? key : "q"]: label,
                          })}
                        >
                          <span className="flex justify-between gap-4">
                            <span className="truncate">{sourceName(label)}</span>
                            <span className="tabular-nums">{fmt.format(count)}</span>
                          </span>
                          <span className="mt-1 block h-1 rounded-full bg-muted">
                            <span
                              className="block h-full rounded-full bg-primary/70"
                              style={{ width: (100 * count) / ranks[0][2] + "%" }}
                            />
                          </span>
                        </a>
                      ))}
                    </CardContent>
                  </Card>
                );
              })}
            </div>
          </>
        )}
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
              <form action={path} method="post" className="space-y-5 text-sm">
                <input type="hidden" name="csrf" value={d.csrf} />
                <input type="hidden" name="action" value="settings" />
                <label className="block">
                  <input type="checkbox" name="enabled" defaultChecked={!!d.policy.enabled} />{" "}
                  采集公开页面与文章访问
                </label>
                <label className="block">
                  <input type="checkbox" name="geo" defaultChecked={!!d.policy.geo} /> 启用离线地域解析
                </label>
                <p className="text-muted-foreground">
                  {d.geo_available
                    ? "地域库已加载"
                    : "尚未加载地域库。将 INKWELL_GEOIP_DB 指向本地 City MMDB 文件并重启后端。"}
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
      </div>
    </AdminShell>
  );
}
