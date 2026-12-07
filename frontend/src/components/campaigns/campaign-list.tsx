"use client"

import * as React from "react"
import Link from "next/link"
import { useAccess } from "@/components/shell/me-context"
import { useRouter } from "next/navigation"
import {
  CopyIcon,
  DownloadIcon,
  EllipsisIcon,
  PencilIcon,
  PlusIcon,
  SearchIcon,
  SendIcon,
  BarChart3Icon,
  Trash2Icon,
} from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { CampaignStatusBadge } from "@/components/status-badge"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import type { CampaignListQuery, SchemaCampaignStatus } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatDateTime, formatNumber, formatPercent } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { useDebouncedValue } from "./use-debounced"

type CampaignRow = NonNullable<CampaignListQuery["brand"]>["campaigns"]["edges"][number]["node"]

const TABS: { value: string; label: string; status?: SchemaCampaignStatus }[] = [
  { value: "all", label: "All" },
  { value: "DRAFT", label: "Drafts", status: "DRAFT" },
  { value: "SCHEDULED", label: "Scheduled", status: "SCHEDULED" },
  { value: "SENDING", label: "Sending", status: "SENDING" },
  { value: "SENT", label: "Sent", status: "SENT" },
]

export function campaignHref(brandId: string, row: { id: string; status: SchemaCampaignStatus }) {
  const id = encodeURIComponent(row.id)
  return row.status === "DRAFT" || row.status === "SCHEDULED"
    ? brandHref(brandId, `campaigns/${id}/edit`)
    : brandHref(brandId, `campaigns/${id}`)
}

function RowActions({
  brandId,
  row,
  onDelete,
}: {
  brandId: string
  row: CampaignRow
  onDelete: (row: CampaignRow) => void
}) {
  const router = useRouter()
  const duplicate = useSdkMutation("CampaignDuplicate", {
    invalidate: ["CampaignList"],
    successMessage: "Campaign duplicated",
    onSuccess: (data) =>
      router.push(brandHref(brandId, `campaigns/${encodeURIComponent(data.duplicateCampaign.id)}/edit`)),
  })
  const editable = row.status === "DRAFT" || row.status === "SCHEDULED"
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="Campaign actions" />}>
        <EllipsisIcon />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-44">
        <DropdownMenuGroup>
          <DropdownMenuItem render={<Link href={campaignHref(brandId, row)} />}>
            {editable ? <PencilIcon /> : <BarChart3Icon />}
            {editable ? "Edit" : "View report"}
          </DropdownMenuItem>
          <DropdownMenuItem onClick={() => duplicate.mutate({ id: row.id })}>
            <CopyIcon />
            Duplicate
          </DropdownMenuItem>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuItem variant="destructive" onClick={() => onDelete(row)} disabled={row.status === "SENDING"}>
            <Trash2Icon />
            Delete
          </DropdownMenuItem>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function CampaignList({ brandId }: { brandId: string }) {
  const access = useAccess()
  const router = useRouter()
  const [tab, setTab] = React.useState("all")
  const [search, setSearch] = React.useState("")
  const debounced = useDebouncedValue(search.trim())
  const pagination = useCursorPagination(20)
  const { reset } = pagination
  const [toDelete, setToDelete] = React.useState<CampaignRow | null>(null)

  React.useEffect(() => {
    reset()
  }, [tab, debounced, reset])

  const status = TABS.find((t) => t.value === tab)?.status
  const { data, isPending } = useSdkQuery(
    "CampaignList",
    { brandId, status, search: debounced || undefined, ...pagination.variables },
    { placeholderData: (prev) => prev }
  )
  const remove = useSdkMutation("CampaignDelete", {
    invalidate: ["CampaignList"],
    successMessage: "Campaign deleted",
  })

  const connection = data?.brand?.campaigns
  const rows = connection?.edges.map((e) => e.node) ?? []
  const helper = columnHelper<CampaignRow>()

  const columns = [
    helper.accessor("title", {
      header: "Campaign",
      cell: ({ row }) => (
        <div className="flex min-w-48 flex-col gap-0.5">
          <Link href={campaignHref(brandId, row.original)} className="truncate font-medium hover:underline">
            {row.original.title}
          </Link>
          <span className="truncate text-xs text-muted-foreground">{row.original.subject}</span>
        </div>
      ),
    }),
    helper.accessor("status", {
      header: "Status",
      cell: ({ row }) => <CampaignStatusBadge status={row.original.status} />,
    }),
    helper.accessor("recipients", {
      header: "Recipients",
      cell: ({ row }) => <span className="tabular-nums">{formatNumber(row.original.stats.recipients)}</span>,
    }),
    helper.display({
      id: "openRate",
      header: "Opens",
      cell: ({ row }) =>
        row.original.status === "DRAFT" ? (
          <span className="text-muted-foreground">—</span>
        ) : (
          <span className="tabular-nums">
            {row.original.stats.opensTracked ? (
              formatPercent(row.original.stats.openRate)
            ) : (
              <span className="text-muted-foreground" title="Text-only email: opens aren't tracked">
                —
              </span>
            )}
          </span>
        ),
    }),
    helper.display({
      id: "clickRate",
      header: "Clicks",
      cell: ({ row }) =>
        row.original.status === "DRAFT" ? (
          <span className="text-muted-foreground">—</span>
        ) : (
          <span className="tabular-nums">{formatPercent(row.original.stats.clickRate)}</span>
        ),
    }),
    helper.display({
      id: "date",
      header: "Date",
      cell: ({ row }) => {
        const r = row.original
        const label =
          r.status === "SCHEDULED"
            ? `Scheduled ${formatDateTime(r.scheduledAt)}`
            : r.sentAt
              ? formatDateTime(r.sentAt)
              : r.createdAt
                ? `Created ${formatDateTime(r.createdAt)}`
                : "—"
        return <span className="text-sm whitespace-nowrap text-muted-foreground">{label}</span>
      },
    }),
    helper.display({
      id: "actions",
      header: () => <span className="sr-only">Actions</span>,
      cell: ({ row }) => (
        <div className="flex justify-end">
          <RowActions brandId={brandId} row={row.original} onDelete={setToDelete} />
        </div>
      ),
    }),
  ] as DataTableColumn<CampaignRow>[]

  const filtered = tab !== "all" || debounced.length > 0

  return (
    <PageBody>
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Campaigns" },
        ]}
      />
      <PageHeader
        title="Campaigns"
        description="Write, schedule and measure your email campaigns."
        actions={
          <>
            <Button
              variant="outline"
              render={<a href={files.campaignsCsv(brandId)} download />}
              nativeButton={false}
            >
              <DownloadIcon data-icon="inline-start" />
              Export CSV
            </Button>
            {access.writeCampaigns && (
              <Button render={<Link href={brandHref(brandId, "campaigns/new")} />} nativeButton={false}>
                <PlusIcon data-icon="inline-start" />
                New campaign
              </Button>
            )}
          </>
        }
      />
      <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
        <Tabs value={tab} onValueChange={(v) => setTab(String(v))}>
          <TabsList>
            {TABS.map((t) => (
              <TabsTrigger key={t.value} value={t.value}>
                {t.label}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <InputGroup className="md:max-w-xs">
          <InputGroupAddon>
            <SearchIcon />
          </InputGroupAddon>
          <InputGroupInput
            placeholder="Search campaigns…"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            aria-label="Search campaigns"
          />
        </InputGroup>
      </div>
      <DataTable
        columns={columns}
        data={rows}
        getRowId={(r) => r.id}
        loading={isPending}
        onRowClick={(r) => router.push(campaignHref(brandId, r))}
        empty={
          <Empty className="border-0">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <SendIcon />
              </EmptyMedia>
              <EmptyTitle>{filtered ? "No matching campaigns" : "No campaigns yet"}</EmptyTitle>
              <EmptyDescription>
                {filtered
                  ? "Try another tab or search term."
                  : "Create your first campaign to start reaching your subscribers."}
              </EmptyDescription>
            </EmptyHeader>
            {!filtered && (
              <EmptyContent>
                <Button render={<Link href={brandHref(brandId, "campaigns/new")} />} nativeButton={false}>
                  <PlusIcon data-icon="inline-start" />
                  New campaign
                </Button>
              </EmptyContent>
            )}
          </Empty>
        }
      />
      {connection && connection.totalCount > 0 && (
        <CursorPagination
          pageInfo={connection.pageInfo}
          totalCount={connection.totalCount}
          page={pagination.page}
          pageSize={pagination.pageSize}
          onNext={() => pagination.next(connection.pageInfo)}
          onPrevious={() => pagination.previous(connection.pageInfo)}
        />
      )}
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`Delete “${toDelete?.title ?? ""}”?`}
        description="The campaign, its report and tracked links are permanently removed."
        onConfirm={() => (toDelete ? remove.mutateAsync({ id: toDelete.id }) : undefined)}
      />
    </PageBody>
  )
}
