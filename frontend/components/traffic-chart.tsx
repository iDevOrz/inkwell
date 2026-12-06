"use client";

import { Bar, BarChart, CartesianGrid, Cell, XAxis, YAxis } from "recharts";
import { ChartContainer, ChartTooltip, ChartTooltipContent } from "@/components/ui/chart";
import type { Day } from "@/lib/inkwell";

const config = { views: { label: "浏览量", color: "var(--chart)" } };

export function TrafficChart({ data }: { data: Day[] }) {
  const days = data.map((day) => ({ ...day, views: day.covered ? day.views : null }));
  return (
    <ChartContainer config={config} className="aspect-auto h-64 w-full sm:h-72">
      <BarChart accessibilityLayer data={days} margin={{ right: 10, top: 8 }}>
        <CartesianGrid vertical={false} />
        <XAxis dataKey="label" tickFormatter={(date: string) => date.slice(5)}
          minTickGap={16} tickLine={false} axisLine={false} />
        <YAxis allowDecimals={false} width={36} tickLine={false} axisLine={false} />
        <ChartTooltip content={<ChartTooltipContent labelFormatter={(date) =>
          days.find((day) => day.label === date)?.today ? date + "（统计中）" : date
        } />} />
        <Bar dataKey="views" fill="var(--color-views)" radius={[3, 3, 0, 0]} maxBarSize={32} isAnimationActive={false}>
          {days.map((day) => <Cell key={day.label} opacity={day.today ? 0.5 : 1} />)}
        </Bar>
      </BarChart>
    </ChartContainer>
  );
}
