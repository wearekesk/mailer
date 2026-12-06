"use client"

import * as React from "react"
import { usePathname, useRouter, useSearchParams } from "next/navigation"
import { BanIcon, DownloadIcon, RotateCcwIcon, SearchIcon, Trash2Icon, UserPlusIcon, UsersIcon } from "lucide-react"
import type { RowSelectionState } from "@tanstack/react-table"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, selectionColumn, type DataTableColumn } from "@/components/data-table/data-table"
import { SubscriberStatusBadge } from "@/components/status-badge"
import { Button } from "@/components/ui/button"
import { ButtonGroup } from "@/components/ui/button-group"
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { ScrollArea, ScrollBar } from "@/components/ui/scroll-area"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type {
  SchemaBulkSubscriberAction,
  SchemaCustomFieldType,
  SchemaSubscriberStatusFilter,
  SubscriberRowFieldsFragment,
} from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatDate, formatNumber, formatCount } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { AddSubscriberDialog } from "./add-subscriber-dialog"
import { SOURCE_LABEL } from "./subscriber-labels"
import { SubscriberSheet } from "./subscriber-sheet"
import { useDebouncedValue } from "./use-debounced"

const FILTERS: { value: SchemaSubscriberStatusFilter; label: string }[] = [
  { value: "ALL", label: "All" },
  { value: "ACTIVE", label: "Active" },
  { value: "UNCONFIRMED", label: "Unconfirmed" },
  { value: "UNSUBSCRIBED", label: "Unsubscribed" },
  { value: "BOUNCED", label: "Bounced" },
  { value: "COMPLAINED", label: "Complained" },
]

const BULK_COPY: Record<SchemaBulkSubscriberAction, { title: string; confirm: string; destructive: boolean }> = {
  UNSUBSCRIBE: { title: "Unsubscribe", confirm: "Unsubscribe", destructive: false },
  RESUBSCRIBE: { title: "Resubscribe", confirm: "Resubscribe", destructive: false },
  DELETE: { title: "Delete", confirm: "Delete", destructive: true },
}

export function SubscribersTab({
  listId,
  customFields,
}: {
  listId: string
  customFields: { name: string; type: SchemaCustomFieldType }[]
}) {
  const router = useRouter()
  const pathname = usePathname()
  const searchParams = useSearchParams()
  const openSubscriberId = searchParams.get("subscriber")

  const setOpenSubscriber = (id: string | null) => {
    const params = new URLSearchParams(searchParams.toString())
    if (id) params.set("subscriber", id)
    else params.delete("subscriber")
    router.replace(`${pathname}?${params.toString()}`, { scroll: false })
  }

  const [status, setStatus] = React.useState<SchemaSubscriberStatusFilter>("ALL")
  const [search, setSearch] = React.useState("")
  const debounced = useDebouncedValue(search.trim())
  const pagination = useCursorPagination(25)
  const { reset } = pagination
  const [selection, setSelection] = React.useState<RowSelectionState>({})
  const [addOpen, setAddOpen] = React.useState(false)
  const [bulk, setBulk] = React.useState<SchemaBulkSubscriberAction | null>(null)

  React.useEffect(() => reset(), [status, debounced, reset])

  const { data, isPending } = useSdkQuery(
    "SubscribersPage",
    { listId, ...pagination.variables, status, search: debounced || undefined },
    { placeholderData: (prev) => prev }
  )
  const connection = data?.list?.subscribers
  const rows = connection?.nodes ?? []
  const selectedIds = Object.keys(selection).filter((id) => selection[id])

  const bulkMutation = useSdkMutation("SubscribersBulk", {
    invalidate: ["SubscribersPage", "ListDetail", "ListsIndex"],
    successMessage: (d) => `${formatCount(d.bulkSubscribers.affected, "subscriber", "subscribers")} updated`,
    onSuccess: () => setSelection({}),
  })

  const helper = columnHelper<SubscriberRowFieldsFragment>()
  const columns = [
    selectionColumn<SubscriberRowFieldsFragment>(),
    helper.accessor("email", {
      header: "Subscriber",
      cell: ({ row }) => (
        <div className="flex min-w-0 flex-col">
          <span className="truncate font-medium">{row.original.email}</span>
          {row.original.name && <span className="truncate text-muted-foreground">{row.original.name}</span>}
        </div>
      ),
    }),
    helper.display({
      id: "status",
      header: "Status",
      cell: ({ row }) => <SubscriberStatusBadge status={row.original.status} />,
    }),
    helper.display({
      id: "source",
      header: "Source",
      cell: ({ row }) => <span className="text-muted-foreground">{SOURCE_LABEL[row.original.source]}</span>,
    }),
    helper.display({
      id: "country",
      header: "Country",
      cell: ({ row }) => <span className="text-muted-foreground">{row.original.country || "—"}</span>,
    }),
    helper.display({
      id: "joined",
      header: "Joined",
      cell: ({ row }) => <span className="text-muted-foreground tabular-nums">{formatDate(row.original.joinedAt)}</span>,
    }),
  ] as DataTableColumn<SubscriberRowFieldsFragment>[]

  const isFiltered = status !== "ALL" || !!debounced
  const empty = (
    <Empty className="border-0">
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <UsersIcon />
        </EmptyMedia>
        <EmptyTitle>{isFiltered ? "No matching subscribers" : "No subscribers yet"}</EmptyTitle>
        <EmptyDescription>
          {isFiltered
            ? "Try a different status filter or search term."
            : "Import a CSV, embed the signup form, or add contacts one by one."}
        </EmptyDescription>
      </EmptyHeader>
      {!isFiltered && (
        <EmptyContent>
          <Button variant="outline" onClick={() => setAddOpen(true)}>
            <UserPlusIcon data-icon="inline-start" />
            Add subscriber
          </Button>
        </EmptyContent>
      )}
    </Empty>
  )

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
        <ScrollArea className="max-w-full">
          <ToggleGroup
            variant="outline"
            size="sm"
            value={[status]}
            onValueChange={(v) => {
              if (!v[0]) return
              setStatus(v[0] as SchemaSubscriberStatusFilter)
              setSelection({})
            }}
            aria-label="Filter by status"
          >
            {FILTERS.map((f) => (
              <ToggleGroupItem key={f.value} value={f.value}>
                {f.label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <ScrollBar orientation="horizontal" />
        </ScrollArea>
        <div className="flex flex-wrap items-center gap-2">
          <InputGroup className="w-full sm:w-64">
            <InputGroupAddon>
              <SearchIcon />
            </InputGroupAddon>
            <InputGroupInput
              placeholder="Search email or name…"
              value={search}
              onChange={(e) => {
                setSearch(e.target.value)
                setSelection({})
              }}
              aria-label="Search subscribers"
            />
          </InputGroup>
          <Button
            variant="outline"
            render={
              <a href={files.listSubscribersCsv(listId, status === "ALL" ? undefined : status.toLowerCase())} download />
            }
            nativeButton={false}
          >
            <DownloadIcon data-icon="inline-start" />
            Export
          </Button>
          <Button onClick={() => setAddOpen(true)}>
            <UserPlusIcon data-icon="inline-start" />
            Add
          </Button>
        </div>
      </div>

      {selectedIds.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border bg-muted/50 px-3 py-2 text-sm">
          <span className="font-medium">{formatNumber(selectedIds.length)} selected</span>
          <ButtonGroup>
            <Button variant="outline" size="sm" onClick={() => setBulk("UNSUBSCRIBE")}>
              <BanIcon data-icon="inline-start" />
              Unsubscribe
            </Button>
            <Button variant="outline" size="sm" onClick={() => setBulk("RESUBSCRIBE")}>
              <RotateCcwIcon data-icon="inline-start" />
              Resubscribe
            </Button>
            <Button variant="outline" size="sm" onClick={() => setBulk("DELETE")}>
              <Trash2Icon data-icon="inline-start" />
              Delete
            </Button>
          </ButtonGroup>
        </div>
      )}

      <DataTable
        columns={columns}
        data={rows}
        getRowId={(r) => r.id}
        loading={isPending}
        empty={empty}
        rowSelection={selection}
        onRowSelectionChange={setSelection}
        onRowClick={(r) => setOpenSubscriber(r.id)}
      />
      <CursorPagination
        pageInfo={connection?.pageInfo}
        totalCount={connection?.totalCount}
        page={pagination.page}
        pageSize={pagination.pageSize}
        onNext={() => connection && pagination.next(connection.pageInfo)}
        onPrevious={() => connection && pagination.previous(connection.pageInfo)}
      />

      <SubscriberSheet subscriberId={openSubscriberId} onOpenChange={(open) => !open && setOpenSubscriber(null)} />
      <AddSubscriberDialog listId={listId} customFields={customFields} open={addOpen} onOpenChange={setAddOpen} />
      <ConfirmDialog
        open={bulk !== null}
        onOpenChange={(open) => !open && setBulk(null)}
        title={bulk ? `${BULK_COPY[bulk].title} ${formatCount(selectedIds.length, "subscriber", "subscribers")}?` : ""}
        description={
          bulk === "DELETE"
            ? "Deleted subscribers and their history are removed permanently."
            : "This changes the subscription status of every selected contact."
        }
        confirmLabel={bulk ? BULK_COPY[bulk].confirm : "Confirm"}
        destructive={bulk ? BULK_COPY[bulk].destructive : false}
        onConfirm={() => bulk && bulkMutation.mutateAsync({ listId, ids: selectedIds, action: bulk })}
      />
    </div>
  )
}
