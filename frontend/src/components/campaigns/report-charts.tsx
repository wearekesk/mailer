"use client"

import * as React from "react"
import { Area, AreaChart, Bar, BarChart, CartesianGrid, LabelList, XAxis, YAxis } from "recharts"

import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import {
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart"
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { SchemaTimelineBucket } from "@/gql/sdk"
import { formatNumber, formatPercent, ratio } from "@/lib/format"

const timelineConfig = {
  opens: { label: "Opens", color: "var(--chart-1)" },
  clicks: { label: "Clicks", color: "var(--chart-2)" },
} satisfies ChartConfig

const funnelConfig = {
  value: { label: "Subscribers", color: "var(--chart-1)" },
} satisfies ChartConfig

const countryConfig = {
  count: { label: "Opens", color: "var(--chart-5)" },
} satisfies ChartConfig

function NoData({ text }: { text: string }) {
  return (
    <Empty className="h-[240px] border-0">
      <EmptyHeader>
        <EmptyTitle>No data yet</EmptyTitle>
        <EmptyDescription>{text}</EmptyDescription>
      </EmptyHeader>
    </Empty>
  )
}

export function TimelineChart({
  points,
  bucket,
  onBucketChange,
}: {
  points: { at: string; opens: number; clicks: number }[]
  bucket: SchemaTimelineBucket
  onBucketChange: (bucket: SchemaTimelineBucket) => void
}) {
  const format = (value: string) =>
    new Date(value).toLocaleString(undefined, bucket === "HOUR"
      ? { month: "short", day: "numeric", hour: "numeric" }
      : { month: "short", day: "numeric" })
  return (
    <Card className="@container/card">
      <CardHeader>
        <CardTitle>Engagement over time</CardTitle>
        <CardDescription>Opens and clicks after sending</CardDescription>
        <CardAction>
          <ToggleGroup
            variant="outline"
            size="sm"
            value={[bucket]}
            onValueChange={(v) => v[0] && onBucketChange(v[0] as SchemaTimelineBucket)}
          >
            <ToggleGroupItem value="HOUR">Hourly</ToggleGroupItem>
            <ToggleGroupItem value="DAY">Daily</ToggleGroupItem>
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent className="px-2 sm:px-6">
        {points.length === 0 ? (
          <NoData text="Opens and clicks appear here as they happen." />
        ) : (
          <ChartContainer config={timelineConfig} className="aspect-auto h-[260px] w-full">
            <AreaChart data={points}>
              <defs>
                <linearGradient id="fillOpens" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="var(--color-opens)" stopOpacity={0.8} />
                  <stop offset="95%" stopColor="var(--color-opens)" stopOpacity={0.05} />
                </linearGradient>
                <linearGradient id="fillClicks" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="var(--color-clicks)" stopOpacity={0.8} />
                  <stop offset="95%" stopColor="var(--color-clicks)" stopOpacity={0.05} />
                </linearGradient>
              </defs>
              <CartesianGrid vertical={false} />
              <XAxis dataKey="at" tickLine={false} axisLine={false} tickMargin={8} minTickGap={32} tickFormatter={format} />
              <ChartTooltip
                cursor={false}
                content={<ChartTooltipContent indicator="dot" labelFormatter={(v) => format(String(v))} />}
              />
              <Area dataKey="opens" type="monotone" fill="url(#fillOpens)" stroke="var(--color-opens)" />
              <Area dataKey="clicks" type="monotone" fill="url(#fillClicks)" stroke="var(--color-clicks)" />
              <ChartLegend content={<ChartLegendContent />} />
            </AreaChart>
          </ChartContainer>
        )}
      </CardContent>
    </Card>
  )
}

export function FunnelChart({ delivered, opened, clicked }: { delivered: number; opened: number; clicked: number }) {
  const data = [
    { stage: "Delivered", value: delivered, label: formatNumber(delivered) },
    { stage: "Opened", value: opened, label: formatPercent(ratio(opened, delivered)) },
    { stage: "Clicked", value: clicked, label: formatPercent(ratio(clicked, delivered)) },
  ]
  return (
    <Card>
      <CardHeader>
        <CardTitle>Funnel</CardTitle>
        <CardDescription>From inbox to click</CardDescription>
      </CardHeader>
      <CardContent>
        <ChartContainer config={funnelConfig} className="aspect-auto h-[220px] w-full">
          <BarChart data={data} margin={{ top: 24 }}>
            <CartesianGrid vertical={false} />
            <XAxis dataKey="stage" tickLine={false} axisLine={false} tickMargin={8} />
            <ChartTooltip cursor={false} content={<ChartTooltipContent hideLabel />} />
            <Bar dataKey="value" fill="var(--color-value)" radius={6}>
              <LabelList dataKey="label" position="top" className="fill-foreground" fontSize={12} />
            </Bar>
          </BarChart>
        </ChartContainer>
      </CardContent>
    </Card>
  )
}

const regionNames = (() => {
  try {
    return new Intl.DisplayNames(undefined, { type: "region" })
  } catch {
    return null
  }
})()

export function CountriesChart({ countries }: { countries: { country: string; count: number }[] }) {
  const data = countries.map((c) => ({
    name: c.country === "??" ? "Unknown" : (regionNames?.of(c.country) ?? c.country),
    count: c.count,
  }))
  return (
    <Card>
      <CardHeader>
        <CardTitle>Top countries</CardTitle>
        <CardDescription>Where your email was opened</CardDescription>
      </CardHeader>
      <CardContent>
        {data.length === 0 ? (
          <NoData text="Countries appear once opens are tracked." />
        ) : (
          <ChartContainer config={countryConfig} className="aspect-auto w-full" style={{ height: Math.max(160, data.length * 36) }}>
            <BarChart data={data} layout="vertical" margin={{ right: 40 }}>
              <CartesianGrid horizontal={false} />
              <YAxis dataKey="name" type="category" tickLine={false} axisLine={false} width={110} />
              <XAxis dataKey="count" type="number" hide />
              <ChartTooltip cursor={false} content={<ChartTooltipContent hideLabel />} />
              <Bar dataKey="count" fill="var(--color-count)" radius={4}>
                <LabelList dataKey="count" position="right" className="fill-foreground" fontSize={12} />
              </Bar>
            </BarChart>
          </ChartContainer>
        )}
      </CardContent>
    </Card>
  )
}
