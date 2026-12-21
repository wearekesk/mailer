"use client"

import * as React from "react"
import { DownloadIcon, InboxIcon, SearchIcon } from "lucide-react"

import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { useDebouncedValue } from "@/components/lists/use-debounced"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import type { FormFieldDefFieldsFragment, FormSubmissionFieldsFragment } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatDateTime } from "@/lib/format"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { OUTCOME_LABEL } from "./form-utils"
import { SubmissionSheet } from "./submission-sheet"

type Row = FormSubmissionFieldsFragment

export function FormSubmissionsTab({
  brandId,
  formId,
  fields,
}: {
  brandId: string
  formId: string
  fields: FormFieldDefFieldsFragment[]
}) {
  // The open row is kept through the sheet's close animation.
  const [selected, setSelected] = React.useState<Row | null>(null)
  const [sheetOpen, setSheetOpen] = React.useState(false)

  const [search, setSearch] = React.useState("")
  const debounced = useDebouncedValue(search.trim())
  const pagination = useCursorPagination(25)
  const { reset } = pagination
  React.useEffect(() => reset(), [debounced, reset])

  const { data, isPending } = useSdkQuery(
    "FormSubmissions",
    { id: formId, ...pagination.variables, search: debounced || undefined },
    { placeholderData: (prev) => prev }
  )
  const connection = data?.form?.submissions
  const rows = connection?.nodes ?? []

  const helper = columnHelper<Row>()
  const columns = [
    helper.accessor("email", {
      header: "Submitter",
      cell: ({ row }) => (
        <div className="flex min-w-0 flex-col">
          <span className="truncate font-medium">{row.original.email}</span>
          {row.original.name && <span className="truncate text-muted-foreground">{row.original.name}</span>}
        </div>
      ),
    }),
    helper.display({
      id: "outcome",
      header: "Subscription",
      cell: ({ row }) =>
        row.original.outcome ? (
          <Badge variant="outline">{OUTCOME_LABEL[row.original.outcome]}</Badge>
        ) : (
          <span className="text-muted-foreground">Not subscribed</span>
        ),
    }),
    helper.display({
      id: "marketing",
      header: "Marketing consent",
      cell: ({ row }) => <span className="text-muted-foreground">{row.original.consent.marketing ? "Yes" : "No"}</span>,
    }),
    helper.display({
      id: "country",
      header: "Country",
      cell: ({ row }) => <span className="text-muted-foreground">{row.original.country || "—"}</span>,
    }),
    helper.display({
      id: "submitted",
      header: "Submitted",
      cell: ({ row }) => (
        <span className="text-muted-foreground tabular-nums">{formatDateTime(row.original.createdAt)}</span>
      ),
    }),
  ] as DataTableColumn<Row>[]

  const empty = (
    <Empty className="border-0">
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <InboxIcon />
        </EmptyMedia>
        <EmptyTitle>{debounced ? "No matching submissions" : "No submissions yet"}</EmptyTitle>
        <EmptyDescription>
          {debounced
            ? "Try a different search term."
            : "Submissions appear here once your server sends them. See the API tab."}
        </EmptyDescription>
      </EmptyHeader>
    </Empty>
  )

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <InputGroup className="w-full sm:w-64">
          <InputGroupAddon>
            <SearchIcon />
          </InputGroupAddon>
          <InputGroupInput
            placeholder="Search email or name…"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            aria-label="Search submissions"
          />
        </InputGroup>
        <Button variant="outline" render={<a href={files.formSubmissionsCsv(formId)} download />} nativeButton={false}>
          <DownloadIcon data-icon="inline-start" />
          Export CSV
        </Button>
      </div>
      <DataTable
        columns={columns}
        data={rows}
        getRowId={(r) => r.id}
        loading={isPending}
        empty={empty}
        onRowClick={(r) => {
          setSelected(r)
          setSheetOpen(true)
        }}
      />
      <CursorPagination
        pageInfo={connection?.pageInfo}
        totalCount={connection?.totalCount}
        page={pagination.page}
        pageSize={pagination.pageSize}
        onNext={() => connection && pagination.next(connection.pageInfo)}
        onPrevious={() => connection && pagination.previous(connection.pageInfo)}
      />
      <SubmissionSheet
        brandId={brandId}
        submission={selected}
        fields={fields}
        open={sheetOpen}
        onOpenChange={setSheetOpen}
      />
    </div>
  )
}
