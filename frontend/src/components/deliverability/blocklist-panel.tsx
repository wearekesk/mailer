"use client"

import { useAccess } from "@/components/shell/me-context"
import * as React from "react"
import {
  BanIcon,
  DownloadIcon,
  EraserIcon,
  GlobeIcon,
  PlusIcon,
  SearchIcon,
  Trash2Icon,
  UploadIcon,
} from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { columnHelper, DataTable, type DataTableColumn } from "@/components/data-table/data-table"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@/components/ui/empty"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { files } from "@/lib/files"
import { formatDate, formatNumber, formatCount } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"

export type BlocklistKind = "suppression" | "domain"

interface Entry {
  id: string
  value: string
  createdAt: string | null
  blockAttempts: number
}

const COPY = {
  suppression: {
    title: "Suppression list",
    description: "Addresses that will never receive email from this brand, on any list.",
    noun: "address",
    nouns: "addresses",
    placeholder: "jane@example.com\njohn@example.org",
    column: "Email",
    icon: BanIcon,
  },
  domain: {
    title: "Blocked domains",
    description: "Sign-ups and imports from these domains are rejected.",
    noun: "domain",
    nouns: "domains",
    placeholder: "mailinator.com\nexample.org",
    column: "Domain",
    icon: GlobeIcon,
  },
} as const

function useDebounced(value: string, delay = 250) {
  const [debounced, setDebounced] = React.useState(value)
  React.useEffect(() => {
    const id = setTimeout(() => setDebounced(value), delay)
    return () => clearTimeout(id)
  }, [value, delay])
  return debounced
}

function parseLines(text: string): string[] {
  return Array.from(
    new Set(
      text
        .split(/[\s,;]+/)
        .map((l) => l.trim().toLowerCase())
        .filter(Boolean)
    )
  )
}

function AddDialog({
  kind,
  open,
  onOpenChange,
  brandId,
}: {
  kind: BlocklistKind
  open: boolean
  onOpenChange: (open: boolean) => void
  brandId: string
}) {
  const copy = COPY[kind]
  const [text, setText] = React.useState("")
  const [file, setFile] = React.useState<File | null>(null)
  const done = (affected: number) => {
    onOpenChange(false)
    setText("")
    setFile(null)
    return `${formatNumber(affected)} ${affected === 1 ? copy.noun : copy.nouns} added`
  }
  const invalidate = kind === "suppression" ? (["DeliverabilitySuppressions"] as const) : (["DeliverabilityBlockedDomains"] as const)
  const addEmails = useSdkMutation("DeliverabilityAddSuppressions", {
    invalidate: [...invalidate],
    successMessage: (d) => done(d.addSuppressions.affected),
  })
  const importEmails = useSdkMutation("DeliverabilityImportSuppressions", {
    invalidate: [...invalidate],
    successMessage: (d) => done(d.importSuppressions.affected),
  })
  const addDomains = useSdkMutation("DeliverabilityAddBlockedDomains", {
    invalidate: [...invalidate],
    successMessage: (d) => done(d.addBlockedDomains.affected),
  })
  const importDomains = useSdkMutation("DeliverabilityImportBlockedDomains", {
    invalidate: [...invalidate],
    successMessage: (d) => done(d.importBlockedDomains.affected),
  })
  const pending = addEmails.isPending || importEmails.isPending || addDomains.isPending || importDomains.isPending
  const lines = parseLines(text)

  function submit(event: React.FormEvent) {
    event.preventDefault()
    if (file) {
      if (kind === "suppression") importEmails.mutate({ brandId, file })
      else importDomains.mutate({ brandId, file })
    } else if (lines.length) {
      if (kind === "suppression") addEmails.mutate({ brandId, emails: lines })
      else addDomains.mutate({ brandId, domains: lines })
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <form onSubmit={submit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>Add to {copy.title.toLowerCase()}</DialogTitle>
            <DialogDescription>Paste one {copy.noun} per line, or import a CSV file.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Field data-disabled={file ? true : undefined}>
              <FieldLabel htmlFor={`${kind}-lines`}>{copy.column}s</FieldLabel>
              <Textarea
                id={`${kind}-lines`}
                rows={6}
                placeholder={copy.placeholder}
                value={text}
                disabled={!!file}
                onChange={(e) => setText(e.target.value)}
              />
              <FieldDescription>
                {lines.length ? `${formatNumber(lines.length)} unique ${lines.length === 1 ? copy.noun : copy.nouns}` : "Separated by new lines, commas or spaces."}
              </FieldDescription>
            </Field>
            <Field>
              <FieldLabel htmlFor={`${kind}-file`}>Or import CSV</FieldLabel>
              <Input
                id={`${kind}-file`}
                type="file"
                accept=".csv,text/csv,text/plain"
                onChange={(e) => setFile(e.target.files?.[0] ?? null)}
              />
              <FieldDescription>One {copy.noun} per row in the first column. Max 5 MB.</FieldDescription>
            </Field>
          </FieldGroup>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" type="button" />}>Cancel</DialogClose>
            <Button type="submit" disabled={pending || (!file && !lines.length)}>
              {pending ? <Spinner data-icon="inline-start" /> : file ? <UploadIcon data-icon="inline-start" /> : <PlusIcon data-icon="inline-start" />}
              {file ? "Import" : "Add"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

export function BlocklistPanel({ kind, brandId }: { kind: BlocklistKind; brandId: string }) {
  const access = useAccess()
  const copy = COPY[kind]
  const [search, setSearch] = React.useState("")
  const debounced = useDebounced(search.trim())
  const pager = useCursorPagination(25)
  const [addOpen, setAddOpen] = React.useState(false)
  const [confirmClear, setConfirmClear] = React.useState(false)
  const [toDelete, setToDelete] = React.useState<Entry | null>(null)

  const vars = { brandId, ...pager.variables, search: debounced || undefined }
  const suppressions = useSdkQuery("DeliverabilitySuppressions", vars, {
    enabled: kind === "suppression",
    placeholderData: (prev) => prev,
  })
  const domains = useSdkQuery("DeliverabilityBlockedDomains", vars, {
    enabled: kind === "domain",
    placeholderData: (prev) => prev,
  })

  const connection =
    kind === "suppression" ? suppressions.data?.brand?.suppressions : domains.data?.brand?.blockedDomains
  const loading = kind === "suppression" ? suppressions.isPending : domains.isPending
  const entries: Entry[] =
    kind === "suppression"
      ? (suppressions.data?.brand?.suppressions.nodes ?? []).map((n) => ({ ...n, value: n.email }))
      : (domains.data?.brand?.blockedDomains.nodes ?? []).map((n) => ({ ...n, value: n.domain }))

  const invalidate = kind === "suppression" ? (["DeliverabilitySuppressions"] as const) : (["DeliverabilityBlockedDomains"] as const)
  const deleteSuppression = useSdkMutation("DeliverabilityDeleteSuppression", {
    invalidate: [...invalidate],
    successMessage: "Removed from the suppression list",
  })
  const deleteDomain = useSdkMutation("DeliverabilityDeleteBlockedDomain", {
    invalidate: [...invalidate],
    successMessage: "Domain unblocked",
  })
  const clearSuppressions = useSdkMutation("DeliverabilityClearSuppressions", {
    invalidate: [...invalidate],
    successMessage: (d) => `${formatCount(d.clearSuppressions.affected, "address", "addresses")} removed`,
  })
  const clearDomains = useSdkMutation("DeliverabilityClearBlockedDomains", {
    invalidate: [...invalidate],
    successMessage: (d) => `${formatNumber(d.clearBlockedDomains.affected)} domains removed`,
  })

  const h = columnHelper<Entry>()
  const columns = h.columns([
    h.accessor("value", {
      header: copy.column,
      cell: ({ row }) => <span className="font-medium">{row.original.value}</span>,
    }),
    h.accessor("createdAt", {
      header: "Added",
      cell: ({ row }) => <span className="text-muted-foreground">{formatDate(row.original.createdAt)}</span>,
    }),
    h.accessor("blockAttempts", {
      header: "Blocked attempts",
      cell: ({ row }) => <span className="tabular-nums">{formatNumber(row.original.blockAttempts)}</span>,
    }),
    h.display({
      id: "actions",
      header: () => <span className="sr-only">Actions</span>,
      cell: ({ row }) => (
        <div className="flex justify-end">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Remove ${row.original.value}`}
            onClick={() => setToDelete(row.original)}
          >
            <Trash2Icon />
          </Button>
        </div>
      ),
    }),
  ]) as DataTableColumn<Entry>[]

  const total = connection?.totalCount ?? 0
  const Icon = copy.icon

  return (
    <Card>
      <CardHeader>
        <CardTitle>{copy.title}</CardTitle>
        <CardDescription>{copy.description}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
          <InputGroup className="sm:max-w-xs">
            <InputGroupAddon>
              <SearchIcon />
            </InputGroupAddon>
            <InputGroupInput
              placeholder={`Search ${copy.nouns}…`}
              value={search}
              onChange={(e) => {
                setSearch(e.target.value)
                pager.reset()
              }}
              aria-label={`Search ${copy.nouns}`}
            />
          </InputGroup>
          <div className="flex flex-wrap gap-2">
            <Button
              variant="outline"
              size="sm"
              render={<a href={kind === "suppression" ? files.suppressionCsv(brandId) : files.blockedDomainsCsv(brandId)} download />}
              nativeButton={false}
            >
              <DownloadIcon data-icon="inline-start" />
              Export CSV
            </Button>
            {access.writeDeliverability && (
              <Button variant="outline" size="sm" onClick={() => setConfirmClear(true)} disabled={!total}>
                <EraserIcon data-icon="inline-start" />
                Clear all
              </Button>
            )}
            <Button size="sm" onClick={() => setAddOpen(true)} disabled={!access.writeDeliverability}>
              <PlusIcon data-icon="inline-start" />
              Add {copy.nouns}
            </Button>
          </div>
        </div>
        <DataTable
          columns={columns}
          data={entries}
          getRowId={(e) => e.id}
          loading={loading}
          empty={
            <Empty>
              <EmptyHeader>
                <EmptyMedia variant="icon">
                  <Icon />
                </EmptyMedia>
                <EmptyTitle>{debounced ? "No matches" : `No ${copy.nouns} yet`}</EmptyTitle>
                <EmptyDescription>
                  {debounced ? "Try a different search." : `Add ${copy.nouns} to stop sending to them.`}
                </EmptyDescription>
              </EmptyHeader>
            </Empty>
          }
        />
      </CardContent>
      {connection && (
        <CardFooter>
          <CursorPagination
            pageInfo={connection.pageInfo}
            totalCount={total}
            page={pager.page}
            pageSize={pager.pageSize}
            onNext={() => pager.next(connection.pageInfo)}
            onPrevious={() => pager.previous(connection.pageInfo)}
          />
        </CardFooter>
      )}
      <AddDialog kind={kind} brandId={brandId} open={addOpen} onOpenChange={setAddOpen} />
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`Remove ${toDelete?.value ?? ""}?`}
        description={kind === "suppression" ? "This address will be able to receive email again." : "Sign-ups from this domain will be accepted again."}
        confirmLabel="Remove"
        onConfirm={async () => {
          if (!toDelete) return
          if (kind === "suppression") await deleteSuppression.mutateAsync({ id: toDelete.id })
          else await deleteDomain.mutateAsync({ id: toDelete.id })
        }}
      />
      <ConfirmDialog
        open={confirmClear}
        onOpenChange={setConfirmClear}
        title={`Clear the ${copy.title.toLowerCase()}?`}
        description={`All ${formatNumber(total)} ${copy.nouns} will be removed. Export a CSV first if you may need them.`}
        confirmLabel="Clear all"
        onConfirm={async () => {
          if (kind === "suppression") await clearSuppressions.mutateAsync({ brandId })
          else await clearDomains.mutateAsync({ brandId })
        }}
      />
    </Card>
  )
}
