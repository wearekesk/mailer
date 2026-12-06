"use client"

import { useAccess } from "@/components/shell/me-context"
import * as React from "react"
import Link from "next/link"
import { usePathname, useRouter, useSearchParams } from "next/navigation"
import {
  DownloadIcon,
  EllipsisIcon,
  EyeIcon,
  EyeOffIcon,
  PlusIcon,
  SearchIcon,
  Trash2Icon,
  UsersIcon,
} from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import type { ListsIndexQuery } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatNumber, formatCount } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { CreateListDialog } from "./create-list-dialog"
import { useDebouncedValue } from "./use-debounced"

type ListRow = NonNullable<ListsIndexQuery["brand"]>["lists"]["nodes"][number]

function RowActions({ brandId, list }: { brandId: string; list: ListRow }) {
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const setHidden = useSdkMutation("ListsSetHidden", {
    invalidate: ["ListsIndex"],
    successMessage: (d) => (d.setListHidden.hidden ? "List hidden" : "List visible"),
  })
  const remove = useSdkMutation("ListsDelete", { invalidate: ["ListsIndex", "ShellBrands"], successMessage: "List deleted" })

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="List actions" />}>
          <EllipsisIcon />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="min-w-48">
          <DropdownMenuGroup>
            <DropdownMenuItem render={<Link href={brandHref(brandId, `lists/${encodeURIComponent(list.id)}`)} />}>
              <UsersIcon />
              Open
            </DropdownMenuItem>
            <DropdownMenuItem render={<a href={files.listSubscribersCsv(list.id)} download />}>
              <DownloadIcon />
              Export CSV
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => setHidden.mutate({ id: list.id, hidden: !list.hidden })}>
              {list.hidden ? <EyeIcon /> : <EyeOffIcon />}
              {list.hidden ? "Show in preferences" : "Hide from preferences"}
            </DropdownMenuItem>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <DropdownMenuGroup>
            <DropdownMenuItem variant="destructive" onClick={() => setConfirmDelete(true)}>
              <Trash2Icon />
              Delete
            </DropdownMenuItem>
          </DropdownMenuGroup>
        </DropdownMenuContent>
      </DropdownMenu>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={`Delete “${list.name}”?`}
        description={`This permanently deletes the list and its ${formatCount(list.counts.total, "subscriber", "subscribers")}, segments and autoresponders.`}
        confirmLabel="Delete list"
        onConfirm={() => remove.mutateAsync({ id: list.id })}
      />
    </>
  )
}

export function ListsView({ brandId }: { brandId: string }) {
  const access = useAccess()
  const router = useRouter()
  const pathname = usePathname()
  const searchParams = useSearchParams()
  const createOpen = searchParams.get("new") === "1"
  const setCreateOpen = (open: boolean) => {
    const params = new URLSearchParams(searchParams.toString())
    if (open) params.set("new", "1")
    else params.delete("new")
    const qs = params.toString()
    router.replace(qs ? `${pathname}?${qs}` : pathname, { scroll: false })
  }

  const [search, setSearch] = React.useState("")
  const debounced = useDebouncedValue(search.trim())
  const pagination = useCursorPagination(25)
  const { reset } = pagination
  React.useEffect(() => reset(), [debounced, reset])

  const { data, isPending } = useSdkQuery(
    "ListsIndex",
    { brandId, ...pagination.variables, search: debounced || undefined },
    { placeholderData: (prev) => prev }
  )
  const lists = data?.brand?.lists
  const rows = lists?.nodes ?? []

  const helper = columnHelper<ListRow>()
  const columns = [
    helper.accessor("name", {
      header: "List",
      cell: ({ row }) => (
        <div className="flex min-w-0 flex-col gap-0.5">
          <Link
            href={brandHref(brandId, `lists/${encodeURIComponent(row.original.id)}`)}
            className="truncate font-medium hover:underline"
          >
            {row.original.name}
          </Link>
          <div className="flex items-center gap-1.5">
            <Badge variant="outline">{row.original.doubleOptIn ? "Double opt-in" : "Single opt-in"}</Badge>
            {row.original.hidden && <Badge variant="secondary">Hidden</Badge>}
          </div>
        </div>
      ),
    }),
    helper.display({
      id: "active",
      header: "Active",
      cell: ({ row }) => <span className="font-medium tabular-nums">{formatNumber(row.original.counts.active)}</span>,
    }),
    helper.display({
      id: "unconfirmed",
      header: "Unconfirmed",
      cell: ({ row }) => <span className="tabular-nums text-muted-foreground">{formatNumber(row.original.counts.unconfirmed)}</span>,
    }),
    helper.display({
      id: "unsubscribed",
      header: "Unsubscribed",
      cell: ({ row }) => <span className="tabular-nums text-muted-foreground">{formatNumber(row.original.counts.unsubscribed)}</span>,
    }),
    helper.display({
      id: "bounced",
      header: "Bounced",
      cell: ({ row }) => (
        <span className="tabular-nums text-muted-foreground">
          {formatNumber(row.original.counts.bounced + row.original.counts.complained)}
        </span>
      ),
    }),
    helper.display({
      id: "actions",
      header: () => <span className="sr-only">Actions</span>,
      cell: ({ row }) => (
        <div className="flex justify-end">
          <RowActions brandId={brandId} list={row.original} />
        </div>
      ),
    }),
  ] as DataTableColumn<ListRow>[]

  const noLists = !isPending && rows.length === 0 && !debounced

  return (
    <PageBody>
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Lists" },
        ]}
      />
      <PageHeader
        title="Lists"
        description="Audiences you send to. Open a list to manage subscribers, imports, segments and automations."
        actions={
          access.writeLists && (
            <Button onClick={() => setCreateOpen(true)}>
              <PlusIcon data-icon="inline-start" />
              New list
            </Button>
          )
        }
      />
      {noLists ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <UsersIcon />
            </EmptyMedia>
            <EmptyTitle>No lists yet</EmptyTitle>
            <EmptyDescription>Create your first list, then import subscribers or add a signup form.</EmptyDescription>
          </EmptyHeader>
          {access.writeLists && (
            <EmptyContent>
              <Button onClick={() => setCreateOpen(true)}>
                <PlusIcon data-icon="inline-start" />
                New list
              </Button>
            </EmptyContent>
          )}
        </Empty>
      ) : (
        <div className="flex flex-col gap-4">
          <InputGroup className="max-w-sm">
            <InputGroupAddon>
              <SearchIcon />
            </InputGroupAddon>
            <InputGroupInput
              placeholder="Search lists…"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              aria-label="Search lists"
            />
          </InputGroup>
          <DataTable
            columns={columns}
            data={rows}
            getRowId={(r) => r.id}
            loading={isPending}
            onRowClick={(r) => router.push(brandHref(brandId, `lists/${encodeURIComponent(r.id)}`))}
          />
          <CursorPagination
            pageInfo={lists?.pageInfo}
            totalCount={lists?.totalCount}
            page={pagination.page}
            pageSize={pagination.pageSize}
            onNext={() => lists && pagination.next(lists.pageInfo)}
            onPrevious={() => lists && pagination.previous(lists.pageInfo)}
          />
        </div>
      )}
      <CreateListDialog brandId={brandId} open={createOpen} onOpenChange={setCreateOpen} />
    </PageBody>
  )
}
