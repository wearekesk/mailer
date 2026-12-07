"use client"

import * as React from "react"
import Link from "next/link"
import {
  ArrowRightIcon,
  FileTextIcon,
  ListPlusIcon,
  SendIcon,
  UploadIcon,
  UsersIcon,
} from "lucide-react"

import { KpiCard, KpiGrid } from "@/components/kpi-card"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { useAccess } from "@/components/shell/me-context"
import { CampaignStatusBadge } from "@/components/status-badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty"
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemMedia,
  ItemTitle,
} from "@/components/ui/item"
import { Progress } from "@/components/ui/progress"
import { Skeleton } from "@/components/ui/skeleton"
import type { SchemaCampaignStatus } from "@/gql/sdk"
import { formatDateTime, formatNumber, formatPercent, formatRelative, ratio, formatCount } from "@/lib/format"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { ActivityChart } from "./activity-chart"

export function BrandDashboard({ brandId }: { brandId: string }) {
  const access = useAccess()
  const [days, setDays] = React.useState(30)
  const { data, isPending } = useSdkQuery(
    "DashboardOverview",
    { id: brandId, days },
    { placeholderData: (prev) => prev }
  )
  const brand = data?.brand
  const dash = brand?.dashboard
  const delta = dash?.subscriberDelta ?? 0

  const quickActions = [
    access.writeCampaigns && { label: "New campaign", icon: SendIcon, href: brandHref(brandId, "campaigns/new") },
    access.writeLists && { label: "New list", icon: ListPlusIcon, href: brandHref(brandId, "lists?new=1") },
    access.writeSubscribers && { label: "Import subscribers", icon: UploadIcon, href: brandHref(brandId, "lists") },
    access.writeTemplates && { label: "New template", icon: FileTextIcon, href: brandHref(brandId, "templates/new") },
  ].filter(Boolean) as { label: string; icon: typeof SendIcon; href: string }[]

  return (
    <PageBody>
      <SetBreadcrumbs brandId={brandId} items={[{ label: "Overview" }]} />
      <PageHeader
        title={brand?.name ?? <Skeleton className="h-8 w-48" />}
        description="How your audience and campaigns are doing."
        actions={
          access.writeCampaigns && (
            <Button render={<Link href={brandHref(brandId, "campaigns/new")} />} nativeButton={false}>
              <SendIcon data-icon="inline-start" />
              New campaign
            </Button>
          )
        }
      />

      <KpiGrid>
        <KpiCard
          loading={isPending}
          label="Active subscribers"
          value={formatNumber(dash?.totalSubscribers)}
          delta={{ value: `${delta >= 0 ? "+" : ""}${formatNumber(delta)}`, positive: delta >= 0 }}
          hint={`Net change, last ${days} days`}
        />
        <KpiCard
          loading={isPending}
          label="Campaigns sent"
          value={formatNumber(dash?.campaignsSent)}
          hint={`${formatCount(dash?.recipients, "recipient", "recipients")}`}
        />
        <KpiCard
          loading={isPending}
          label="Avg. open rate"
          value={formatPercent(dash?.avgOpenRate)}
          hint="Unique opens per recipient (text-only campaigns excluded)"
        />
        <KpiCard
          loading={isPending}
          label="Avg. click rate"
          value={formatPercent(dash?.avgClickRate)}
          hint="Unique clicks per recipient"
        />
      </KpiGrid>

      <ActivityChart data={dash?.series ?? []} days={days} onDaysChange={setDays} loading={isPending} />

      <div className="grid gap-4 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>Recent campaigns</CardTitle>
            <CardDescription>Latest drafts, schedules and sends</CardDescription>
            {access.campaigns && (
              <CardAction>
                <Button
                  variant="ghost"
                  size="sm"
                  render={<Link href={brandHref(brandId, "campaigns")} />}
                  nativeButton={false}
                >
                  View all
                  <ArrowRightIcon data-icon="inline-end" />
                </Button>
              </CardAction>
            )}
          </CardHeader>
          <CardContent>
            {isPending ? (
              <div className="flex flex-col gap-2">
                {Array.from({ length: 4 }).map((_, i) => (
                  <Skeleton key={i} className="h-14" />
                ))}
              </div>
            ) : brand?.campaigns.nodes.length ? (
              <ItemGroup>
                {brand.campaigns.nodes.map((c) => (
                  <Item
                    key={c.id}
                    variant="outline"
                    size="sm"
                    render={<Link href={brandHref(brandId, `campaigns/${encodeURIComponent(c.id)}`)} />}
                  >
                    <ItemContent>
                      <ItemTitle className="truncate">{c.title}</ItemTitle>
                      <ItemDescription className="truncate">
                        {c.status === "SENT"
                          ? `Sent ${formatRelative(c.sentAt)} · ${c.stats.opensTracked ? `${formatPercent(c.stats.openRate)} opens · ` : ""}${formatPercent(c.stats.clickRate)} clicks`
                          : c.status === "SCHEDULED"
                            ? `Scheduled for ${formatDateTime(c.scheduledAt)}`
                            : c.subject}
                      </ItemDescription>
                    </ItemContent>
                    <ItemActions>
                      <CampaignStatusBadge status={c.status as SchemaCampaignStatus} />
                    </ItemActions>
                  </Item>
                ))}
              </ItemGroup>
            ) : (
              <Empty>
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <SendIcon />
                  </EmptyMedia>
                  <EmptyTitle>No campaigns yet</EmptyTitle>
                  <EmptyDescription>Write your first email and send it to a list.</EmptyDescription>
                </EmptyHeader>
                {access.writeCampaigns && (
                  <EmptyContent>
                    <Button render={<Link href={brandHref(brandId, "campaigns/new")} />} nativeButton={false}>
                      New campaign
                    </Button>
                  </EmptyContent>
                )}
              </Empty>
            )}
          </CardContent>
        </Card>

        <div className="flex flex-col gap-4">
          {quickActions.length > 0 && (
            <Card>
              <CardHeader>
                <CardTitle>Quick actions</CardTitle>
              </CardHeader>
              <CardContent className="grid grid-cols-2 gap-2">
                {quickActions.map((a) => (
                  <Button
                    key={a.label}
                    variant="outline"
                    className="h-auto flex-col gap-2 py-3"
                    render={<Link href={a.href} />}
                    nativeButton={false}
                  >
                    <a.icon />
                    {a.label}
                  </Button>
                ))}
              </CardContent>
            </Card>
          )}
          {access.lists && (
            <Card>
              <CardHeader>
                <CardTitle>Lists</CardTitle>
                <CardDescription>
                  {formatCount(brand?.lists.totalCount, "list", "lists")} ·{" "}
                  {formatCount(brand?.stats.subscriberCount, "subscriber", "subscribers")}
                </CardDescription>
              </CardHeader>
              <CardContent className="flex flex-col gap-4">
                {isPending ? (
                  <Skeleton className="h-24" />
                ) : brand?.lists.nodes.length ? (
                  brand.lists.nodes.map((list) => (
                    <Link
                      key={list.id}
                      href={brandHref(brandId, `lists/${encodeURIComponent(list.id)}`)}
                      className="flex flex-col gap-1.5 rounded-md text-sm hover:underline"
                    >
                      <span className="flex items-center justify-between gap-2">
                        <span className="truncate font-medium">{list.name}</span>
                        <span className="text-muted-foreground tabular-nums">
                          {formatNumber(list.counts.active)}
                        </span>
                      </span>
                      <Progress value={ratio(list.counts.active, list.counts.total) * 100} />
                    </Link>
                  ))
                ) : (
                  <Item variant="muted" size="sm">
                    <ItemMedia variant="icon">
                      <UsersIcon />
                    </ItemMedia>
                    <ItemContent>
                      <ItemTitle>No lists yet</ItemTitle>
                      <ItemDescription>Create a list to collect subscribers.</ItemDescription>
                    </ItemContent>
                  </Item>
                )}
              </CardContent>
            </Card>
          )}
        </div>
      </div>
    </PageBody>
  )
}
