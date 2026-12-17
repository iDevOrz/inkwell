import { CalendarDays, History, Layers, Activity, ArrowUpRight } from "lucide-react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { sourceName } from "./source";
import { Trend, type Visit } from "./interactive";
export type Report = {
  today: string;
  start: string;
  end: string;
  offset: number;
  rows: Visit[];
  page: number;
  more: boolean;
  policy: { enabled: number; geo: number; geo_online: number; keep_days: number; exclusions: string };
  geo_available: boolean;
  totals: number[];
  unique: number[];
  trend: [string, number, number, number, number][];
  ranks: [string, string, number][];
};
const fmt = new Intl.NumberFormat("zh-CN");
export const shift = (iso: string, n: number) =>
  new Date(Date.parse(iso) + n * 86400000).toISOString().slice(0, 10);
const dimensions = [
  ["channel", "来源渠道"],
  ["region", "地域分布"],
  ["source", "访问来源"],
  ["path", "热门页面"],
  ["entry", "会话入口"],
  ["keyword", "入站搜索词"],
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

export function TrafficOverview({ d, traffic }: { d: Report; traffic: string }) {
  const url = (extra: Record<string, string>) =>
    "/admin?" + new URLSearchParams({ start: d.start, end: d.end, traffic, ...extra });
  const [uv, ips, known, identified] = d.unique;
  const partial = known < d.totals[4] || identified < d.totals[4];
  return (
    <>
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {["今日 PV", "昨日 PV", "本月 PV", "累计 PV"].map((label, i) => {
          const Icon = [Activity, History, CalendarDays, Layers][i];
          return (
            <Card key={label} className="gap-0 rounded-2xl border-foreground/10 p-4 shadow-none sm:p-5">
              <div className="flex items-center justify-between text-sm text-muted-foreground">
                {label}
                <span
                  className={
                    "rounded-xl p-2 " +
                    [
                      "bg-teal-500/10 text-teal-600 dark:text-teal-300",
                      "bg-indigo-500/10 text-indigo-600 dark:text-indigo-300",
                      "bg-sky-500/10 text-sky-600 dark:text-sky-300",
                      "bg-orange-500/10 text-orange-600 dark:text-orange-300",
                    ][i]
                  }
                >
                  <Icon size={17} />
                </span>
              </div>
              <strong className="mt-1 text-2xl font-semibold tracking-tight tabular-nums sm:text-3xl">
                {fmt.format(d.totals[i])}
              </strong>
            </Card>
          );
        })}
      </div>
      <Card className="gap-4 rounded-2xl border-foreground/10 shadow-none">
        <CardHeader className="flex flex-wrap items-center justify-between gap-2">
          <CardTitle>{d.start === d.end ? "分时" : "每日"}趋势</CardTitle>
          <p className="text-xs text-muted-foreground">
            {d.start} 至 {d.end} · 站点时区
          </p>
        </CardHeader>
        <CardContent className="space-y-4">
          <Trend
            data={points(d)}
            values={{ pv: d.totals[4], uv: known ? uv : null, ips: identified ? ips : null }}
          />
          <p className="text-xs leading-5 text-muted-foreground">
            PV 自启用全站采集起累计。UV 优先按匿名标识去重，否则按 IP 和浏览器标识估算。排名及去重仅使用最近{" "}
            {d.policy.keep_days} 天保留的明细。
            {partial && "所选范围内部分明细缺失或无法识别，去重统计不完整。"}
          </p>
        </CardContent>
      </Card>
      <div className="grid gap-4 lg:grid-cols-2">
        {dimensions.map(([key, title]) => {
          const ranks = d.ranks.filter(([k]) => k === key);
          const sum = ranks.reduce((n, r) => n + r[2], 0);
          const palette = [
            "#23b59c",
            "#8783ef",
            "#ee9852",
            "#479ee7",
            "#da7197",
            "#90b74b",
            "#b980dc",
            "#8b9bb1",
          ];
          const ring = key === "channel" && sum > 0;
          return (
            <Card key={key} className="min-w-0 rounded-2xl border-foreground/10 shadow-none">
              <CardHeader className="flex items-center justify-between">
                <CardTitle>{title}</CardTitle>
                <span className="text-xs text-muted-foreground">{key === "entry" ? "会话数" : ring ? "渠道占比" : "浏览量"}</span>
              </CardHeader>
              <CardContent className={ring ? "flex flex-wrap items-center gap-6" : "space-y-2"}>
                {!ranks.length && (
                  <p className="text-sm text-muted-foreground">
                    {key === "region" && !d.geo_available && !d.policy.geo_online ? "未配置离线地域库，请查看统计设置。" : "暂无数据"}
                  </p>
                )}
                {ring && (
                  <div className="relative mx-auto size-36 shrink-0">
                    <svg className="-rotate-90" viewBox="0 0 120 120" aria-hidden="true">
                      {ranks.map(([, name, n], i) => {
                        const share = (100 * n) / sum;
                        const offset = (100 * ranks.slice(0, i).reduce((v, r) => v + r[2], 0)) / sum;
                        return (
                          <circle
                            key={name}
                            cx="60"
                            cy="60"
                            r="51"
                            pathLength="100"
                            stroke={palette[i]}
                            strokeWidth="12"
                            fill="none"
                            strokeDasharray={
                              Math.max(share * 0.9, share - (ranks.length === 1 ? 0 : 0.75)) + " 100"
                            }
                            strokeDashoffset={-offset}
                          />
                        );
                      })}
                    </svg>
                    <div className="absolute inset-0 grid place-content-center text-center">
                      <strong className="text-xl tracking-tight">{fmt.format(sum)}</strong>
                      <span className="text-xs text-muted-foreground">明细总量</span>
                    </div>
                  </div>
                )}
                <div className="min-w-0 flex-1 space-y-1" style={ring ? { flexBasis: 180 } : undefined}>
                  {ranks.map(([, label, count], i) => (
                    <a
                      key={label}
                      className="group relative flex items-center gap-2 overflow-hidden rounded-lg px-2 py-2 text-sm hover:bg-muted"
                      href={url({
                        tab: "logs",
                        [key === "region" || key === "channel" ? key : "q"]: label,
                      })}
                    >
                      {ring ? (
                        <span className="size-2 shrink-0 rounded-full" style={{ background: palette[i] }} />
                      ) : (
                        <>
                          <span
                            className={
                              "absolute inset-y-0 left-0 rounded-lg " +
                              (key === "region"
                                ? "bg-indigo-500/10"
                                : key === "source"
                                  ? "bg-teal-500/10"
                                  : "bg-sky-500/10")
                            }
                            style={{ width: (100 * count) / ranks[0][2] + "%" }}
                          />
                          <span className="relative text-xs tabular-nums text-muted-foreground">
                            {String(i + 1).padStart(2, "0")}
                          </span>
                        </>
                      )}
                      <span className="relative flex-1 truncate">{key === "keyword" ? label : sourceName(label)}</span>
                      <ArrowUpRight size={13} className="hidden group-hover:block" />
                      <span className="relative font-medium tabular-nums">{fmt.format(count)}</span>
                      {ring && (
                        <span className="w-12 text-right text-xs tabular-nums text-muted-foreground">
                          {((100 * count) / sum).toFixed(1)}%
                        </span>
                      )}
                    </a>
                  ))}
                </div>
              </CardContent>
            </Card>
          );
        })}
      </div>
    </>
  );
}
