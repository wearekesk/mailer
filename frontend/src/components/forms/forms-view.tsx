"use client"

import * as React from "react"
import Link from "next/link"
import { usePathname, useRouter, useSearchParams } from "next/navigation"
import { DownloadIcon, EllipsisIcon, FileInputIcon, PencilIcon, PlusIcon, Trash2Icon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { useAccess } from "@/components/shell/me-context"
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
import type { FormDetailFieldsFragment } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatCount, formatDate, formatNumber } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { FormDialog } from "./form-dialog"
import { MODE_LABEL } from "./form-utils"

type FormRow = FormDetailFieldsFragment

const formHref = (brandId: string, id: string) => brandHref(brandId, `forms/${encodeURIComponent(id)}`)

function RowActions({ brandId, form, onEdit }: { brandId: string; form: FormRow; onEdit: () => void }) {
  const access = useAccess()
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const remove = useSdkMutation("FormsDelete", {
    invalidate: ["FormsIndex", "FormOptions"],
    successMessage: "Form deleted",
  })

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="Form actions" />}>
          <EllipsisIcon />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="min-w-48">
          <DropdownMenuGroup>
            <DropdownMenuItem render={<Link href={formHref(brandId, form.id)} />}>
              <FileInputIcon />
              Open
            </DropdownMenuItem>
            {access.writeForms && access.lists && (
              <DropdownMenuItem onClick={onEdit}>
                <PencilIcon />
                Edit
              </DropdownMenuItem>
            )}
            <DropdownMenuItem render={<a href={files.formSubmissionsCsv(form.id)} download />}>
              <DownloadIcon />
              Export CSV
            </DropdownMenuItem>
          </DropdownMenuGroup>
          {access.writeForms && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuGroup>
                <DropdownMenuItem variant="destructive" onClick={() => setConfirmDelete(true)}>
                  <Trash2Icon />
                  Delete
                </DropdownMenuItem>
              </DropdownMenuGroup>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={`Delete “${form.name}”?`}
        description={`This permanently deletes the form and its ${formatCount(form.submissionCount, "submission", "submissions")}. Subscribers it added stay on their list.`}
        confirmLabel="Delete form"
        onConfirm={() => remove.mutateAsync({ id: form.id })}
      />
    </>
  )
}

export function FormsView({ brandId }: { brandId: string }) {
  const access = useAccess()
  const canCreate = access.writeForms && access.lists
  const router = useRouter()
  const pathname = usePathname()
  const searchParams = useSearchParams()
  const createOpen = canCreate && searchParams.get("new") === "1"
  const setCreateOpen = (open: boolean) => {
    const params = new URLSearchParams(searchParams.toString())
    if (open) params.set("new", "1")
    else params.delete("new")
    const qs = params.toString()
    router.replace(qs ? `${pathname}?${qs}` : pathname, { scroll: false })
  }
  const [editing, setEditing] = React.useState<FormRow | null>(null)
  const [editOpen, setEditOpen] = React.useState(false)

  const pagination = useCursorPagination(25)
  const { data, isPending } = useSdkQuery(
    "FormsIndex",
    { brandId, ...pagination.variables },
    { placeholderData: (prev) => prev }
  )
  const forms = data?.brand?.forms
  const rows = forms?.nodes ?? []

  const helper = columnHelper<FormRow>()
  const columns = [
    helper.accessor("name", {
      header: "Form",
      cell: ({ row }) => (
        <Link href={formHref(brandId, row.original.id)} className="truncate font-medium hover:underline">
          {row.original.name}
        </Link>
      ),
    }),
    helper.display({
      id: "list",
      header: "List",
      cell: ({ row }) => <span className="text-muted-foreground">{row.original.list?.name ?? "No list"}</span>,
    }),
    helper.display({
      id: "mode",
      header: "Subscribes",
      cell: ({ row }) => <Badge variant="outline">{MODE_LABEL[row.original.subscribeMode]}</Badge>,
    }),
    helper.display({
      id: "submissions",
      header: "Submissions",
      cell: ({ row }) => <span className="font-medium tabular-nums">{formatNumber(row.original.submissionCount)}</span>,
    }),
    helper.display({
      id: "created",
      header: "Created",
      cell: ({ row }) => <span className="text-muted-foreground tabular-nums">{formatDate(row.original.createdAt)}</span>,
    }),
    helper.display({
      id: "actions",
      header: () => <span className="sr-only">Actions</span>,
      cell: ({ row }) => (
        <div className="flex justify-end">
          <RowActions brandId={brandId} form={row.original} onEdit={() => {
            setEditing(row.original)
            setEditOpen(true)
          }} />
        </div>
      ),
    }),
  ] as DataTableColumn<FormRow>[]

  const noForms = !isPending && rows.length === 0 && pagination.page === 1

  return (
    <PageBody>
      <SetBreadcrumbs brandId={brandId} items={[{ label: "Forms" }]} />
      <PageHeader
        title="Forms"
        description="Collect submissions from your own website through the API, and subscribe people to a list."
        actions={
          canCreate && (
            <Button onClick={() => setCreateOpen(true)}>
              <PlusIcon data-icon="inline-start" />
              New form
            </Button>
          )
        }
      />
      {noForms ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <FileInputIcon />
            </EmptyMedia>
            <EmptyTitle>No forms yet</EmptyTitle>
            <EmptyDescription>
              Create a form, then send its submissions from your server with an API key.
            </EmptyDescription>
          </EmptyHeader>
          {canCreate && (
            <EmptyContent>
              <Button onClick={() => setCreateOpen(true)}>
                <PlusIcon data-icon="inline-start" />
                New form
              </Button>
            </EmptyContent>
          )}
        </Empty>
      ) : (
        <div className="flex flex-col gap-4">
          <DataTable
            columns={columns}
            data={rows}
            getRowId={(r) => r.id}
            loading={isPending}
            onRowClick={(r) => router.push(formHref(brandId, r.id))}
          />
          <CursorPagination
            pageInfo={forms?.pageInfo}
            totalCount={forms?.totalCount}
            page={pagination.page}
            pageSize={pagination.pageSize}
            onNext={() => forms && pagination.next(forms.pageInfo)}
            onPrevious={() => forms && pagination.previous(forms.pageInfo)}
          />
        </div>
      )}
      {canCreate && (
        <>
          <FormDialog brandId={brandId} open={createOpen} onOpenChange={setCreateOpen} />
          <FormDialog
            brandId={brandId}
            form={editing}
            open={editOpen && editing !== null}
            onOpenChange={setEditOpen}
          />
        </>
      )}
    </PageBody>
  )
}
