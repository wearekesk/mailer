"use client"

import * as React from "react"
import { Area, AreaChart, Bar, BarChart, CartesianGrid, Cell, LabelList, Pie, PieChart, XAxis, YAxis } from "recharts"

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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { SchemaDeviceKind, SchemaTimelineBucket } from "@/gql/sdk"
import { formatNumber, formatPercent } from "@/lib/format"

const timelineConfig = {
  opens: { label: "Opens", color: "var(--chart-1)" },
  clicks: { label: "Clicks", color: "var(--chart-2)" },
} satisfies ChartConfig

const activityConfig = {
  value: { label: "Subscribers", color: "var(--chart-1)" },
} satisfies ChartConfig

const locationConfig = {
  count: { label: "People", color: "var(--chart-5)" },
} satisfies ChartConfig

const clientConfig = {
  count: { label: "People", color: "var(--chart-2)" },
} satisfies ChartConfig

const DEVICE_LABEL: Record<SchemaDeviceKind, string> = {
  DESKTOP: "Desktop",
  MOBILE: "Mobile",
  TABLET: "Tablet",
  UNKNOWN: "Unknown",
}
const DEVICE_COLOR: Record<SchemaDeviceKind, string> = {
  DESKTOP: "var(--chart-1)",
  MOBILE: "var(--chart-2)",
  TABLET: "var(--chart-3)",
  UNKNOWN: "var(--chart-4)",
}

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

export interface ActivityRow {
  label: string
  value: number
  /** Share shown next to the bar (0..1), omitted for the base row. */
  share?: number
}

/** Horizontal bars: recipients, opened, unopened, clicked, unsubscribed, bounced, spam. */
export function ActivityChart({ rows }: { rows: ActivityRow[] }) {
  const data = rows.map((r) => ({
    ...r,
    display: r.share === undefined ? formatNumber(r.value) : `${formatNumber(r.value)} · ${formatPercent(r.share)}`,
  }))
  return (
    <Card>
      <CardHeader>
        <CardTitle>Activity</CardTitle>
        <CardDescription>What recipients did with this email</CardDescription>
      </CardHeader>
      <CardContent>
        <ChartContainer config={activityConfig} className="aspect-auto w-full" style={{ height: data.length * 40 + 16 }}>
          <BarChart data={data} layout="vertical" margin={{ right: 96, left: 8 }}>
            <CartesianGrid horizontal={false} />
            <YAxis dataKey="label" type="category" tickLine={false} axisLine={false} width={110} />
            <XAxis dataKey="value" type="number" hide />
            <ChartTooltip cursor={false} content={<ChartTooltipContent hideLabel />} />
            <Bar dataKey="value" fill="var(--color-value)" radius={4}>
              <LabelList dataKey="display" position="right" className="fill-foreground" fontSize={12} />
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

function LocationBars({ data, empty }: { data: { name: string; count: number }[]; empty: string }) {
  if (data.length === 0) return <NoData text={empty} />
  return (
    <ChartContainer config={locationConfig} className="aspect-auto w-full" style={{ height: Math.max(160, data.length * 34) }}>
      <BarChart data={data} layout="vertical" margin={{ right: 40 }}>
        <CartesianGrid horizontal={false} />
        <YAxis dataKey="name" type="category" tickLine={false} axisLine={false} width={120} />
        <XAxis dataKey="count" type="number" hide />
        <ChartTooltip cursor={false} content={<ChartTooltipContent hideLabel />} />
        <Bar dataKey="count" fill="var(--color-count)" radius={4}>
          <LabelList dataKey="count" position="right" className="fill-foreground" fontSize={12} />
        </Bar>
      </BarChart>
    </ChartContainer>
  )
}

/** Top 10 countries / regions / cities of human openers and clickers. */
export function LocationsCard({
  countries,
  regions,
  cities,
}: {
  countries: { country: string; count: number }[]
  regions: { name: string; count: number }[]
  cities: { name: string; count: number }[]
}) {
  const countryData = countries.map((c) => ({
    name: c.country === "??" ? "Unknown" : (regionNames?.of(c.country) ?? c.country),
    count: c.count,
  }))
  return (
    <Card>
      <CardHeader>
        <CardTitle>Locations</CardTitle>
        <CardDescription>Top 10 places of people who opened or clicked</CardDescription>
      </CardHeader>
      <CardContent>
        <Tabs defaultValue="countries" className="gap-4">
          <TabsList>
            <TabsTrigger value="countries">Countries</TabsTrigger>
            <TabsTrigger value="regions">Regions</TabsTrigger>
            <TabsTrigger value="cities">Cities</TabsTrigger>
          </TabsList>
          <TabsContent value="countries">
            <LocationBars data={countryData} empty="Countries appear once opens are tracked." />
          </TabsContent>
          <TabsContent value="regions">
            <LocationBars data={regions} empty="Regions appear once opens are tracked." />
          </TabsContent>
          <TabsContent value="cities">
            <LocationBars data={cities} empty="Cities appear once opens are tracked." />
          </TabsContent>
        </Tabs>
      </CardContent>
    </Card>
  )
}

/** Device kinds (donut) and top mail clients (bars). */
export function DevicesCard({
  devices,
  clients,
}: {
  devices: { kind: SchemaDeviceKind; count: number }[]
  clients: { name: string; count: number }[]
}) {
  const total = devices.reduce((sum, d) => sum + d.count, 0)
  const deviceConfig = Object.fromEntries(
    devices.map((d) => [d.kind, { label: DEVICE_LABEL[d.kind], color: DEVICE_COLOR[d.kind] }])
  ) satisfies ChartConfig
  const deviceData = devices.map((d) => ({ kind: d.kind, name: DEVICE_LABEL[d.kind], count: d.count }))
  const topClients = clients.slice(0, 8)
  return (
    <Card>
      <CardHeader>
        <CardTitle>Devices &amp; clients</CardTitle>
        <CardDescription>Where people read this email</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-6 @xl/main:grid-cols-2">
        {total === 0 ? (
          <NoData text="Devices appear once opens are tracked." />
        ) : (
          <ChartContainer config={deviceConfig} className="mx-auto aspect-square h-[220px]">
            <PieChart>
              <ChartTooltip content={<ChartTooltipContent nameKey="kind" hideLabel />} />
              <Pie data={deviceData} dataKey="count" nameKey="kind" innerRadius={56} strokeWidth={4}>
                {deviceData.map((d) => (
                  <Cell key={d.kind} fill={`var(--color-${d.kind})`} />
                ))}
              </Pie>
              <ChartLegend content={<ChartLegendContent nameKey="kind" />} />
            </PieChart>
          </ChartContainer>
        )}
        {topClients.length === 0 ? (
          <NoData text="Mail clients appear once opens are tracked." />
        ) : (
          <ChartContainer
            config={clientConfig}
            className="aspect-auto w-full"
            style={{ height: Math.max(160, topClients.length * 32) }}
          >
            <BarChart data={topClients} layout="vertical" margin={{ right: 40 }}>
              <CartesianGrid horizontal={false} />
              <YAxis dataKey="name" type="category" tickLine={false} axisLine={false} width={100} />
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

