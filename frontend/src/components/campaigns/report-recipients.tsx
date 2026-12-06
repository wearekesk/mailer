"use client"

import * as React from "react"
import { BotIcon, ExternalLinkIcon, UsersIcon } from "lucide-react"

import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldLabel } from "@/components/ui/field"
import { Progress } from "@/components/ui/progress"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { formatDateTime, formatNumber } from "@/lib/format"
import { useSdkQuery } from "@/lib/graphql/hooks"

const PAGE = 20

interface PageLike {
  totalCount: number
  pageInfo: { hasNextPage: boolean; hasPreviousPage: boolean; startCursor?: string | null; endCursor?: string | null }
}

/** Subscriber email and name. */
function PersonCell({ email, name }: { email: string; name?: string | null }) {
  return (
    <div className="flex min-w-0 flex-col">
      <span className="truncate font-medium">{email}</span>
      {name && <span className="truncate text-xs text-muted-foreground">{name}</span>}
    </div>
  )
}

function TableShell({
  loading,
  empty,
  head,
  children,
  count,
}: {
  loading: boolean
  empty: string
  head: React.ReactNode
  children: React.ReactNode
  count: number
}) {
  if (loading) return <Skeleton className="h-48 w-full" />
  if (count === 0) {
    return (
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <UsersIcon />
          </EmptyMedia>
          <EmptyTitle>Nobody here yet</EmptyTitle>
          <EmptyDescription>{empty}</EmptyDescription>
        </EmptyHeader>
      </Empty>
    )
  }
  return (
    <div className="overflow-x-auto rounded-lg border">
      <Table>
        <TableHeader className="bg-muted/50">
          <TableRow>{head}</TableRow>
        </TableHeader>
        <TableBody>{children}</TableBody>
      </Table>
    </div>
  )
}

function Pager({
  page,
  pagination,
}: {
  page: PageLike | null | undefined
  pagination: ReturnType<typeof useCursorPagination>
}) {
  if (!page || page.totalCount <= PAGE) return null
  return (
    <CursorPagination
      pageInfo={page.pageInfo}
      totalCount={page.totalCount}
      page={pagination.page}
      pageSize={PAGE}
      onNext={() => pagination.next(page.pageInfo)}
      onPrevious={() => pagination.previous(page.pageInfo)}
    />
  )
}

function MachineToggle({ id, value, onChange }: { id: string; value: boolean; onChange: (v: boolean) => void }) {
  return (
    <Field orientation="horizontal" className="w-auto">
      <Switch id={id} checked={value} onCheckedChange={onChange} />
      <FieldLabel htmlFor={id} className="font-normal">
        Include machine events
      </FieldLabel>
    </Field>
  )
}

function OpenedTable({ campaignId }: { campaignId: string }) {
  const [includeMachine, setIncludeMachine] = React.useState(false)
  const pagination = useCursorPagination(PAGE)
  const { reset } = pagination
  React.useEffect(() => reset(), [includeMachine, reset])
  const { data, isPending } = useSdkQuery(
    "ReportOpened",
    { id: campaignId, includeMachine, ...pagination.variables },
    { placeholderData: (p) => p }
  )
  const page = data?.campaign?.report.opened
  return (
    <div className="flex flex-col gap-4">
      <MachineToggle id="opened-machine" value={includeMachine} onChange={setIncludeMachine} />
      <TableShell
        loading={isPending}
        count={page?.nodes.length ?? 0}
        empty="People who open this email appear here."
        head={
          <>
            <TableHead>Subscriber</TableHead>
            <TableHead>First opened</TableHead>
            <TableHead>Last opened</TableHead>
            <TableHead className="text-right">Opens</TableHead>
          </>
        }
      >
        {page?.nodes.map((n) => (
          <TableRow key={n.subscriberId}>
            <TableCell className="max-w-72">
              <PersonCell email={n.email} name={n.name} />
            </TableCell>
            <TableCell className="text-muted-foreground">{formatDateTime(n.firstAt)}</TableCell>
            <TableCell className="text-muted-foreground">{formatDateTime(n.lastAt)}</TableCell>
            <TableCell className="text-right tabular-nums">{formatNumber(n.count)}</TableCell>
          </TableRow>
        ))}
      </TableShell>
      <Pager page={page} pagination={pagination} />
    </div>
  )
}

function ClickedTable({
  campaignId,
  links,
  linkId,
  onLinkChange,
}: {
  campaignId: string
  links: { id: string; url: string }[]
  linkId: string | null
  onLinkChange: (id: string | null) => void
}) {
  const [includeMachine, setIncludeMachine] = React.useState(false)
  const pagination = useCursorPagination(PAGE)
  const { reset } = pagination
  React.useEffect(() => reset(), [includeMachine, linkId, reset])
  const { data, isPending } = useSdkQuery(
    "ReportClicked",
    { id: campaignId, includeMachine, linkId, ...pagination.variables },
    { placeholderData: (p) => p }
  )
  const page = data?.campaign?.report.clicked
  const items = [{ label: "All links", value: null as string | null }, ...links.map((l) => ({ label: l.url, value: l.id }))]
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-4">
        <Select items={items} value={linkId} onValueChange={(v) => onLinkChange((v as string | null) ?? null)}>
          <SelectTrigger className="w-full max-w-md" aria-label="Filter by link">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectGroup>
              {items.map((i) => (
                <SelectItem key={i.value ?? "all"} value={i.value}>
                  <span className="truncate">{i.label}</span>
                </SelectItem>
              ))}
            </SelectGroup>
          </SelectContent>
        </Select>
        <MachineToggle id="clicked-machine" value={includeMachine} onChange={setIncludeMachine} />
      </div>
      <TableShell
        loading={isPending}
        count={page?.nodes.length ?? 0}
        empty="People who click a link appear here."
        head={
          <>
            <TableHead>Subscriber</TableHead>
            <TableHead>First click</TableHead>
            <TableHead>Last click</TableHead>
            <TableHead className="text-right">Clicks</TableHead>
          </>
        }
      >
        {page?.nodes.map((n) => (
          <TableRow key={n.subscriberId}>
            <TableCell className="max-w-72">
              <PersonCell email={n.email} name={n.name} />
            </TableCell>
            <TableCell className="text-muted-foreground">{formatDateTime(n.firstAt)}</TableCell>
            <TableCell className="text-muted-foreground">{formatDateTime(n.lastAt)}</TableCell>
            <TableCell className="text-right tabular-nums">{formatNumber(n.count)}</TableCell>
          </TableRow>
        ))}
      </TableShell>
      <Pager page={page} pagination={pagination} />
    </div>
  )
}

function UnsubscribedTable({ campaignId }: { campaignId: string }) {
  const pagination = useCursorPagination(PAGE)
  const { data, isPending } = useSdkQuery(
    "ReportUnsubscribed",
    { id: campaignId, ...pagination.variables },
    { placeholderData: (p) => p }
  )
  const page = data?.campaign?.report.unsubscribedSubscribers
  return (
    <div className="flex flex-col gap-4">
      <TableShell
        loading={isPending}
        count={page?.nodes.length ?? 0}
        empty="People who unsubscribe from this email appear here."
        head={
          <>
            <TableHead>Subscriber</TableHead>
            <TableHead>When</TableHead>
          </>
        }
      >
        {page?.nodes.map((n, i) => (
          <TableRow key={n.subscriberId ?? `${n.email}-${i}`}>
            <TableCell className="max-w-72">
              <PersonCell email={n.email} name={n.name} />
            </TableCell>
            <TableCell className="text-muted-foreground">{formatDateTime(n.at)}</TableCell>
          </TableRow>
        ))}
      </TableShell>
      <Pager page={page} pagination={pagination} />
    </div>
  )
}

type DeliveryKind = "delivered" | "bounced" | "complained"

function DeliveryTable({ campaignId, kind }: { campaignId: string; kind: DeliveryKind }) {
  const pagination = useCursorPagination(PAGE)
  const { data, isPending } = useSdkQuery(
    "ReportDelivery",
    {
      id: campaignId,
      delivered: kind === "delivered",
      bounced: kind === "bounced",
      complained: kind === "complained",
      ...pagination.variables,
    },
    { placeholderData: (p) => p }
  )
  const report = data?.campaign?.report
  const page =
    kind === "delivered"
      ? report?.deliveredRecipients
      : kind === "bounced"
        ? report?.bouncedRecipients
        : report?.complainedRecipients
  const empty = {
    delivered: "Delivered recipients appear once the provider reports deliveries.",
    bounced: "Bounced addresses appear here.",
    complained: "People who mark this email as spam appear here.",
  }[kind]
  return (
    <div className="flex flex-col gap-4">
      <TableShell
        loading={isPending}
        count={page?.nodes.length ?? 0}
        empty={empty}
        head={
          <>
            <TableHead>Subscriber</TableHead>
            {kind === "bounced" && <TableHead>Type</TableHead>}
            <TableHead>Detail</TableHead>
            <TableHead>When</TableHead>
          </>
        }
      >
        {page?.nodes.map((n) => (
          <TableRow key={n.subscriberId}>
            <TableCell className="max-w-72">
              <PersonCell email={n.email} name={n.name} />
            </TableCell>
            {kind === "bounced" && (
              <TableCell>
                {n.bounceType ? (
                  <Badge variant={n.bounceType === "HARD" ? "destructive" : "outline"}>
                    {n.bounceType === "HARD" ? "Hard" : "Soft"}
                  </Badge>
                ) : (
                  "—"
                )}
              </TableCell>
            )}
            <TableCell className="max-w-80 truncate text-muted-foreground" title={n.detail ?? undefined}>
              {n.detail ?? "—"}
            </TableCell>
            <TableCell className="text-muted-foreground">{formatDateTime(n.at)}</TableCell>
          </TableRow>
        ))}
      </TableShell>
      <Pager page={page} pagination={pagination} />
    </div>
  )
}

/** Tabbed, cursor-paginated people lists for the report. */
export function ReportRecipients({
  campaignId,
  counts,
  links,
  linkId,
  onLinkChange,
  tab,
  onTabChange,
  deliveryTracked,
}: {
  campaignId: string
  counts: { opened: number; clicked: number; unsubscribed: number; bounced: number; complained: number; delivered: number }
  links: { id: string; url: string }[]
  linkId: string | null
  onLinkChange: (id: string | null) => void
  tab: string
  onTabChange: (tab: string) => void
  deliveryTracked: boolean
}) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>People</CardTitle>
        <CardDescription>Who opened, clicked, left or bounced.</CardDescription>
      </CardHeader>
      <CardContent>
        <Tabs value={tab} onValueChange={(v) => onTabChange(String(v))} className="gap-4">
          <TabsList className="w-full justify-start overflow-x-auto">
            <TabsTrigger value="opened">Opened · {formatNumber(counts.opened)}</TabsTrigger>
            <TabsTrigger value="clicked">Clicked · {formatNumber(counts.clicked)}</TabsTrigger>
            <TabsTrigger value="unsubscribed">Unsubscribed · {formatNumber(counts.unsubscribed)}</TabsTrigger>
            <TabsTrigger value="bounced">Bounced · {formatNumber(counts.bounced)}</TabsTrigger>
            <TabsTrigger value="complained">Spam · {formatNumber(counts.complained)}</TabsTrigger>
            {deliveryTracked && <TabsTrigger value="delivered">Delivered · {formatNumber(counts.delivered)}</TabsTrigger>}
          </TabsList>
          <TabsContent value="opened">
            <OpenedTable campaignId={campaignId} />
          </TabsContent>
          <TabsContent value="clicked">
            <ClickedTable campaignId={campaignId} links={links} linkId={linkId} onLinkChange={onLinkChange} />
          </TabsContent>
          <TabsContent value="unsubscribed">
            <UnsubscribedTable campaignId={campaignId} />
          </TabsContent>
          <TabsContent value="bounced">
            <DeliveryTable campaignId={campaignId} kind="bounced" />
          </TabsContent>
          <TabsContent value="complained">
            <DeliveryTable campaignId={campaignId} kind="complained" />
          </TabsContent>
          {deliveryTracked && (
            <TabsContent value="delivered">
              <DeliveryTable campaignId={campaignId} kind="delivered" />
            </TabsContent>
          )}
        </Tabs>
      </CardContent>
    </Card>
  )
}

/** Every tracked link; "See who clicked" drills into the Clicked tab filtered by that link. */
export function ReportLinks({
  campaignId,
  onShowClickers,
}: {
  campaignId: string
  onShowClickers: (link: { id: string; url: string }) => void
}) {
  const pagination = useCursorPagination(PAGE)
  const { data, isPending } = useSdkQuery(
    "ReportLinks",
    { id: campaignId, ...pagination.variables },
    { placeholderData: (p) => p }
  )
  const page = data?.campaign?.report.links
  const max = Math.max(1, ...(page?.nodes ?? []).map((l) => l.totalClicks))
  return (
    <Card>
      <CardHeader>
        <CardTitle>Links</CardTitle>
        <CardDescription>Every tracked link, most clicked first (people, machines excluded).</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <TableShell
          loading={isPending}
          count={page?.nodes.length ?? 0}
          empty="Clicked links show up here."
          head={
            <>
              <TableHead>Link</TableHead>
              <TableHead className="w-1/4">Share</TableHead>
              <TableHead className="text-right">People</TableHead>
              <TableHead className="text-right">Clicks</TableHead>
              <TableHead>
                <span className="sr-only">Actions</span>
              </TableHead>
            </>
          }
        >
          {page?.nodes.map((link) => (
            <TableRow key={link.id}>
              <TableCell className="max-w-80">
                <a href={link.url} target="_blank" rel="noreferrer" className="flex items-center gap-1 truncate hover:underline">
                  <span className="truncate">{link.url}</span>
                  <ExternalLinkIcon className="size-3 shrink-0 text-muted-foreground" />
                </a>
              </TableCell>
              <TableCell>
                <Progress value={Math.round((link.totalClicks / max) * 100)} aria-label="Share of clicks" />
              </TableCell>
              <TableCell className="text-right tabular-nums">{formatNumber(link.uniqueClicks)}</TableCell>
              <TableCell className="text-right tabular-nums">{formatNumber(link.totalClicks)}</TableCell>
              <TableCell className="text-right">
                <Button variant="ghost" size="sm" onClick={() => onShowClickers(link)} disabled={!link.uniqueClicks}>
                  <UsersIcon data-icon="inline-start" />
                  Who clicked
                </Button>
              </TableCell>
            </TableRow>
          ))}
        </TableShell>
        <Pager page={page} pagination={pagination} />
      </CardContent>
    </Card>
  )
}

/** Explains machine opens/clicks being excluded. */
export function MachineNote({ opens, clicks }: { opens: number; clicks: number }) {
  if (!opens && !clicks) return null
  return (
    <p className="flex items-center gap-2 text-sm text-muted-foreground">
      <BotIcon className="size-4 shrink-0" />
      {formatNumber(opens)} machine opens and {formatNumber(clicks)} machine clicks (Apple Mail Privacy Protection,
      security scanners and bots) are excluded from every number above.
    </p>
  )
}

