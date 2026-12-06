"use client"

import * as React from "react"
import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from "recharts"

import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart"
import { Skeleton } from "@/components/ui/skeleton"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"

export interface ActivityPoint {
  date: string
  sent: number
  opens: number
  clicks: number
}

const chartConfig = {
  sent: { label: "Sent", color: "var(--chart-1)" },
  opens: { label: "Opens", color: "var(--chart-2)" },
  clicks: { label: "Clicks", color: "var(--chart-3)" },
} satisfies ChartConfig

export const RANGES = [
  { value: 7, label: "7 days" },
  { value: 30, label: "30 days" },
  { value: 90, label: "90 days" },
] as const

function shortDate(value: string) {
  return new Date(`${value}T00:00:00`).toLocaleDateString(undefined, { month: "short", day: "numeric" })
}

/** Sends / opens / clicks over time (adapted from the dashboard-01 interactive area chart). */
export function ActivityChart({
  data,
  days,
  onDaysChange,
  loading,
}: {
  data: ActivityPoint[]
  days: number
  onDaysChange: (days: number) => void
  loading?: boolean
}) {
  return (
    <Card className="@container/card">
      <CardHeader>
        <CardTitle>Email activity</CardTitle>
        <CardDescription>Messages sent, opens and clicks over the last {days} days</CardDescription>
        <CardAction>
          <ToggleGroup
            value={[String(days)]}
            onValueChange={(value) => {
              if (value[0]) onDaysChange(Number(value[0]))
            }}
            variant="outline"
            size="sm"
          >
            {RANGES.map((r) => (
              <ToggleGroupItem key={r.value} value={String(r.value)}>
                {r.label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent className="px-2 pt-2 sm:px-6">
        {loading ? (
          <Skeleton className="h-64 w-full" />
        ) : (
          <ChartContainer config={chartConfig} className="aspect-auto h-64 w-full">
            <AreaChart data={data} margin={{ left: 0, right: 8 }}>
              <defs>
                {(["sent", "opens", "clicks"] as const).map((key) => (
                  <linearGradient key={key} id={`fill-${key}`} x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor={`var(--color-${key})`} stopOpacity={0.5} />
                    <stop offset="95%" stopColor={`var(--color-${key})`} stopOpacity={0.05} />
                  </linearGradient>
                ))}
              </defs>
              <CartesianGrid vertical={false} />
              <XAxis
                dataKey="date"
                tickLine={false}
                axisLine={false}
                tickMargin={8}
                minTickGap={32}
                tickFormatter={shortDate}
              />
              <YAxis tickLine={false} axisLine={false} width={40} allowDecimals={false} />
              <ChartTooltip
                cursor={false}
                content={<ChartTooltipContent labelFormatter={(v) => shortDate(String(v))} indicator="dot" />}
              />
              <Area dataKey="sent" type="monotone" fill="url(#fill-sent)" stroke="var(--color-sent)" />
              <Area dataKey="opens" type="monotone" fill="url(#fill-opens)" stroke="var(--color-opens)" />
              <Area dataKey="clicks" type="monotone" fill="url(#fill-clicks)" stroke="var(--color-clicks)" />
              <ChartLegend content={<ChartLegendContent />} />
            </AreaChart>
          </ChartContainer>
        )}
      </CardContent>
    </Card>
  )
}
