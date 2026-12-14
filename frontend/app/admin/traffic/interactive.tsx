"use client";

import { sourceName } from "./source";
import { useState } from "react";
import { CartesianGrid, Line, LineChart, XAxis, YAxis } from "recharts";
import { ChartContainer, ChartTooltip, ChartTooltipContent } from "@/components/ui/chart";
import { Button } from "@/components/ui/button";

const series = {
  pv: { label: "浏览量", color: "var(--chart)" },
  uv: { label: "访客", color: "#0891b2" },
  ips: { label: "独立 IP", color: "#d97706" },
};
export function Trend({
  data,
}: {
  data: { label: string; pv: number; uv: number | null; ips: number | null }[];
}) {
  return (
    <>
      <div className="flex flex-wrap gap-4 text-xs text-muted-foreground">
        {Object.entries(series).map(([key, item]) => (
          <span key={key} className="flex items-center gap-2">
            <span className="size-2 rounded-full" style={{ background: item.color }} />
            {item.label}
          </span>
        ))}
      </div>
      <ChartContainer config={series} className="aspect-auto h-64 w-full">
        <LineChart data={data} accessibilityLayer margin={{ top: 12, right: 18 }}>
          <CartesianGrid vertical={false} />
          <XAxis dataKey="label" minTickGap={24} tickLine={false} axisLine={false} />
          <YAxis width={36} allowDecimals={false} tickLine={false} axisLine={false} />
          <ChartTooltip content={<ChartTooltipContent />} />
          {Object.keys(series).map((key, index) => (
            <Line
              key={key}
              dataKey={key}
              type="linear"
              stroke={"var(--color-" + key + ")"}
              strokeWidth={2}
              strokeDasharray={index === 2 ? "4 4" : undefined}
              dot={{ r: 2 }}
              isAnimationActive={false}
            />
          ))}
        </LineChart>
      </ChartContainer>
    </>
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
                    {r.visitor && (
                      <a
                        className="text-xs underline underline-offset-2"
                        href={"/admin/traffic?" + range + "&tab=logs&visitor=" + r.visitor}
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
