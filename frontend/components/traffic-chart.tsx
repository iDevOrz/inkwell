"use client";

import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from "recharts";
import { ChartContainer, ChartTooltip, ChartTooltipContent } from "@/components/ui/chart";
import type { Day } from "@/lib/inkwell";

const config = { views: { label: "浏览量", color: "var(--chart)" } };

export function TrafficChart({ data }: { data: Day[] }) {
  return (
    <ChartContainer config={config} className="aspect-auto h-64 w-full">
      <AreaChart accessibilityLayer data={data} margin={{ left: 4, right: 12, top: 8 }}>
        <defs>
          <linearGradient id="traffic-area" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--color-views)" stopOpacity={.28} />
            <stop offset="100%" stopColor="var(--color-views)" stopOpacity={.02} />
          </linearGradient>
        </defs>
        <CartesianGrid vertical={false} />
        <XAxis dataKey="label" tickFormatter={(date: string) => date.slice(5)} minTickGap={24} tickLine={false} axisLine={false} />
        <YAxis allowDecimals={false} width={36} tickLine={false} axisLine={false} />
        <ChartTooltip content={<ChartTooltipContent />} />
        <Area type="monotone" dataKey="views" stroke="var(--color-views)" strokeWidth={2} fill="url(#traffic-area)" />
      </AreaChart>
    </ChartContainer>
  );
}
