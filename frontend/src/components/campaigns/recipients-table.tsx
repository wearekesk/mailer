"use client"

import * as React from "react"
import { BanIcon, OctagonXIcon, ShieldAlertIcon } from "lucide-react"

import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { formatDateTime, formatNumber } from "@/lib/format"
import { useSdkQuery } from "@/lib/graphql/hooks"

type Kind = "unsubscribed" | "bounced" | "complained"

interface Row {
  subscriberId: string | null
  email: string
  name: string | null
  at: string | null
}

const KIND_FIELD = {
  unsubscribed: "unsubscribedSubscribers",
  bounced: "bouncedSubscribers",
  complained: "complainedSubscribers",
} as const

function RecipientPage({ campaignId, kind }: { campaignId: string; kind: Kind }) {
  const pagination = useCursorPagination(20)
  const { data, isPending } = useSdkQuery(
    "CampaignReportRecipients",
    {
      id: campaignId,
      unsubscribed: kind === "unsubscribed",
      bounced: kind === "bounced",
      complained: kind === "complained",
      ...pagination.variables,
    },
    { placeholderData: (p) => p }
  )
  const page = data?.campaign?.report[KIND_FIELD[kind]] ?? null
  const helper = columnHelper<Row>()
  const columns = [
    helper.accessor("email", {
      header: "Email",
      cell: ({ row }) => <span className="font-medium">{row.original.email}</span>,
    }),
    helper.accessor("name", {
      header: "Name",
      cell: ({ row }) => row.original.name ?? <span className="text-muted-foreground">—</span>,
    }),
    helper.accessor("at", {
      header: "When",
      cell: ({ row }) => <span className="text-muted-foreground">{formatDateTime(row.original.at)}</span>,
    }),
  ] as DataTableColumn<Row>[]
  const Icon = kind === "unsubscribed" ? BanIcon : kind === "bounced" ? OctagonXIcon : ShieldAlertIcon

  return (
    <div className="flex flex-col gap-3">
      <DataTable
        columns={columns}
        data={page?.nodes ?? []}
        getRowId={(r) => `${r.email}-${r.at ?? ""}`}
        loading={isPending}
        empty={
          <Empty className="border-0">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <Icon />
              </EmptyMedia>
              <EmptyTitle>Nobody {kind}</EmptyTitle>
              <EmptyDescription>That&apos;s good news.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        }
      />
      {page && page.totalCount > pagination.pageSize && (
        <CursorPagination
          pageInfo={page.pageInfo}
          totalCount={page.totalCount}
          page={pagination.page}
          pageSize={pagination.pageSize}
          onNext={() => pagination.next(page.pageInfo)}
          onPrevious={() => pagination.previous(page.pageInfo)}
        />
      )}
    </div>
  )
}

export function RecipientsCard({
  campaignId,
  counts,
}: {
  campaignId: string
  counts: Record<Kind, number>
}) {
  const [tab, setTab] = React.useState<Kind>("unsubscribed")
  return (
    <Card>
      <CardHeader>
        <CardTitle>Who left</CardTitle>
        <CardDescription>Unsubscribes, bounces and spam complaints from this campaign.</CardDescription>
      </CardHeader>
      <CardContent>
        <Tabs value={tab} onValueChange={(v) => setTab(v as Kind)}>
          <TabsList>
            <TabsTrigger value="unsubscribed">Unsubscribed ({formatNumber(counts.unsubscribed)})</TabsTrigger>
            <TabsTrigger value="bounced">Bounced ({formatNumber(counts.bounced)})</TabsTrigger>
            <TabsTrigger value="complained">Complaints ({formatNumber(counts.complained)})</TabsTrigger>
          </TabsList>
          {(["unsubscribed", "bounced", "complained"] as const).map((k) => (
            <TabsContent key={k} value={k} className="pt-3">
              {tab === k && <RecipientPage campaignId={campaignId} kind={k} />}
            </TabsContent>
          ))}
        </Tabs>
      </CardContent>
    </Card>
  )
}
