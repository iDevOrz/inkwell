"use client";

import { sourceName } from "./source";
import { useId, useState } from "react";
import { Area, Bar, CartesianGrid, ComposedChart, XAxis, YAxis } from "recharts";
import { ChartContainer, ChartTooltip, ChartTooltipContent } from "@/components/ui/chart";
import { ChartSpline, ChartColumn } from "lucide-react";
import { Button } from "@/components/ui/button";

const series = {
  pv: { label: "浏览量 PV", theme: { light: "#008770", dark: "#43dfbc" } },
  uv: { label: "访客 UV", theme: { light: "#5856ce", dark: "#9896ff" } },
  ips: { label: "独立 IP", theme: { light: "#b85a10", dark: "#ffad69" } },
};
type Metric = keyof typeof series;
type Values = Partial<Record<Metric, number | null>>;
type Point = { label: string } & Values;
export function Trend({ data, values }: { data: Point[]; values: Values }) {
  const metrics = Object.keys(values) as Metric[];
  const [visible, setVisible] = useState(metrics);
  const [bars, setBars] = useState(false);
  const id = useId().replace(/[^a-zA-Z0-9]/g, "");
  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-1 sm:gap-3">
          {metrics.map((key, i) => {
            const on = visible.includes(key);
            return (
              <button
                key={key}
                type="button"
                aria-pressed={on}
                disabled={metrics.length === 1}
                title={metrics.length > 1 ? "切换指标显示" : undefined}
                onClick={() =>
                  setVisible((current) =>
                    current.includes(key)
                      ? current.length === 1
                        ? metrics
                        : current.filter((k) => k !== key)
                      : [...current, key],
                  )
                }
                className="rounded-xl border border-transparent px-2 py-2 text-left transition-colors hover:bg-muted aria-pressed:border-foreground/10 aria-pressed:bg-foreground/[.025] aria-[pressed=false]:opacity-50 sm:min-w-32 sm:px-4"
              >
                <span className="flex items-center gap-2 text-xs text-muted-foreground">
                  <span
                    className={
                      "size-2 rounded-full " +
                      [
                        "bg-[#008770] dark:bg-[#43dfbc]",
                        "bg-[#5856ce] dark:bg-[#9896ff]",
                        "bg-[#b85a10] dark:bg-[#ffad69]",
                      ][i]
                    }
                  />
                  {series[key].label}
                </span>
                <strong className="mt-1 block text-xl font-semibold tracking-tight tabular-nums sm:text-2xl">
                  {values[key]?.toLocaleString("zh-CN") ?? "—"}
                </strong>
              </button>
            );
          })}
        </div>
        <div className="flex rounded-lg bg-muted p-1">
          {[ChartSpline, ChartColumn].map((Icon, i) => (
            <button
              type="button"
              key={i}
              aria-label={i ? "柱状图" : "面积图"}
              aria-pressed={bars === !!i}
              onClick={() => setBars(!!i)}
              className="rounded-md px-3 py-1.5 text-muted-foreground aria-pressed:bg-background aria-pressed:text-foreground aria-pressed:shadow-sm"
            >
              <Icon size={16} />
            </button>
          ))}
        </div>
      </div>
      <ChartContainer config={series} className="aspect-auto h-64 w-full sm:h-72">
        <ComposedChart data={data} accessibilityLayer margin={{ top: 12, right: 18, left: 0, bottom: 0 }}>
          <defs>
            {metrics.map((key) => (
              <linearGradient key={key} id={id + key} x1="0" y1="0" x2="0" y2="1">
                <stop
                  offset="0%"
                  stopColor={"var(--color-" + key + ")"}
                  stopOpacity={key === "pv" ? 0.32 : 0.2}
                />
                <stop offset="100%" stopColor={"var(--color-" + key + ")"} stopOpacity={0.01} />
              </linearGradient>
            ))}
          </defs>
          <CartesianGrid vertical={false} strokeDasharray="3 5" strokeOpacity={0.5} />
          <XAxis
            dataKey="label"
            minTickGap={22}
            tickMargin={10}
            tickLine={false}
            axisLine={false}
            padding={{ left: 10, right: 10 }}
          />
          <YAxis width={40} tickMargin={8} allowDecimals={false} tickLine={false} axisLine={false} />
          <ChartTooltip
            cursor={
              bars
                ? { fill: "currentColor", fillOpacity: 0.05 }
                : { stroke: "currentColor", strokeDasharray: "4 4", strokeOpacity: 0.4 }
            }
            content={
              <ChartTooltipContent
                className="min-w-44 rounded-xl border-foreground/10 bg-popover/95 p-3 shadow-xl backdrop-blur"
                indicator="dot"
              />
            }
          />
          {metrics
            .filter((key) => visible.includes(key))
            .map((key) => {
              const color = "var(--color-" + key + ")";
              return bars ? (
                <Bar
                  key={key}
                  dataKey={key}
                  fill={color}
                  radius={[4, 4, 0, 0]}
                  maxBarSize={26}
                  isAnimationActive={false}
                />
              ) : (
                <Area
                  key={key}
                  dataKey={key}
                  type="monotone"
                  stroke={color}
                  strokeWidth={2.5}
                  fill={"url(#" + id + key + ")"}
                  dot={data.length === 1 ? { r: 4, fill: color } : false}
                  activeDot={{ r: 5, fill: color, stroke: "var(--card)", strokeWidth: 2 }}
                  isAnimationActive={false}
                />
              );
            })}
        </ComposedChart>
      </ChartContainer>
    </div>
  );
}

export type Visit = {
  id: number;
  visited_at: number;
  path: string;
  title: string;
  visitor: string | null;
  ip: string | null;
  channel: string;
  region: string;
  source: string;
  bot: number;
  agent: string;
  reason: string;
  counted: number;
  keyword: string;
  entry_source: string;
  session_key: string;
  browser: string;
  platform: string;
  device: string;
};

export function Visits({
  rows,
  csrf,
  offset,
  range,
}: {
  rows: Visit[];
  csrf: string;
  offset: number;
  range: string;
}) {
  const [ids, select] = useState<number[]>([]);
  if (!rows.length)
    return <p className="py-10 text-center text-sm text-muted-foreground">没有符合条件的访问记录。</p>;
  return (
    <form
      method="post"
      action="/admin/traffic"
      onSubmit={(event) => {
        if (
          !ids.length ||
          !confirm("删除所选 " + ids.length + " 条明细？去重数和排名会变化，历史 PV 保留。此操作无法撤销。")
        )
          event.preventDefault();
      }}
    >
      <input type="hidden" name="action" value="delete" />
      <input type="hidden" name="csrf" value={csrf} />
      <input type="hidden" name="ids" value={ids.join(",")} />
      <div className="overflow-x-auto">
        <table className="w-full text-left text-sm">
          <thead className="border-b text-xs text-muted-foreground">
            <tr>
              <th className="py-3 pr-3">
                <input
                  type="checkbox"
                  aria-label="选择本页"
                  checked={ids.length === rows.length}
                  onChange={(e) => select(e.target.checked ? rows.map((r) => r.id) : [])}
                />
              </th>
              {["时间 · 站点时区", "页面", "IP 与地域", "来源", "客户端"].map((x) => (
                <th key={x} className="whitespace-nowrap pr-5">
                  {x}
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y">
            {rows.map((r) => {
              const time = new Date((r.visited_at + offset * 60) * 1000).toISOString();
              return (
                <tr key={r.id} className="align-top hover:bg-muted/40">
                  <td className="py-3 pr-3">
                    <input
                      type="checkbox"
                      aria-label={"选择记录 " + r.id}
                      checked={ids.includes(r.id)}
                      onChange={(e) =>
                        select(e.target.checked ? [...ids, r.id] : ids.filter((id) => id !== r.id))
                      }
                    />
                  </td>
                  <td className="whitespace-nowrap py-3 pr-5 tabular-nums">
                    {time.slice(11, 19)}
                    <p className="text-xs text-muted-foreground">{time.slice(0, 10)}</p>
                  </td>
                  <td className="min-w-44 max-w-72 break-all py-3 pr-5">
                    {r.title || (r.path === "/" ? "首页" : r.path)}
                    {r.title && <p className="text-xs text-muted-foreground">{r.path}</p>}
                    {r.reason && <p className={r.counted ? "text-xs text-muted-foreground" : "text-xs text-amber-600"}>
                      {r.reason}{!r.counted && " · 不计 PV"}
                    </p>}
                    {r.session_key && <p className="text-xs text-muted-foreground">会话 {r.session_key.slice(0, 8)}</p>}
                    {r.visitor && (
                      <a
                        className="text-xs underline underline-offset-2"
                        href={"/admin?" + range + "&tab=logs&visitor=" + r.visitor}
                      >
                        访客轨迹
                      </a>
                    )}
                  </td>
                  <td className="min-w-36 max-w-52 break-all py-3 pr-5">
                    <span className="font-mono text-xs">{r.ip || "未保留"}</span>
                    <p className="text-xs text-muted-foreground">{r.region}</p>
                  </td>
                  <td className="min-w-32 max-w-48 break-all py-3 pr-5">
                    {r.channel}
                    {r.keyword && <p className="text-xs">搜索词 · {r.keyword}</p>}
                    {r.entry_source && <p className="text-xs">入口 · {sourceName(r.entry_source)}</p>}
                    <p className="text-xs text-muted-foreground">{sourceName(r.source)}</p>
                  </td>
                  <td className="min-w-44 max-w-64 py-3">
                    <details>
                      <summary className="cursor-pointer">
                        {r.bot === 1 && <span className="mr-2 text-amber-600">疑似机器人</span>}
                        {r.browser} · {r.platform} · {r.device}
                      </summary>
                      <p className="mt-2 break-all text-xs text-muted-foreground">
                        {r.agent || "无浏览器标识"}
                      </p>
                    </details>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <Button
        type="submit"
        variant="outline"
        disabled={!ids.length}
        size="sm"
        className="mt-4 text-destructive"
      >
        删除所选（{ids.length}）
      </Button>
    </form>
  );
}
