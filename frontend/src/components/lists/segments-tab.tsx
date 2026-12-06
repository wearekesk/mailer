"use client"

import { useAccess } from "@/components/shell/me-context"
import * as React from "react"
import { DownloadIcon, EllipsisIcon, FilterIcon, PencilIcon, PlusIcon, Trash2Icon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import type { SegmentFieldsFragment } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatNumber, formatRelative } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { COMPARISON_LABEL, SegmentBuilderSheet } from "./segment-builder"

function summarize(segment: SegmentFieldsFragment): string {
  const conditions = segment.conditions.nodes
  if (!conditions.length) return "No conditions yet — matches nobody."
  const groups = new Map<number, string[]>()
  for (const c of conditions) {
    const text = `${c.field} ${COMPARISON_LABEL[c.comparison]}${c.value ? ` “${c.value}”` : ""}`
    groups.set(c.groupIndex, [...(groups.get(c.groupIndex) ?? []), text])
  }
  return [...groups.values()].map((g) => g.join(" and ")).join(" — or — ")
}

function CreateSegmentDialog({
  listId,
  open,
  onOpenChange,
  onCreated,
}: {
  listId: string
  open: boolean
  onOpenChange: (open: boolean) => void
  onCreated: (id: string) => void
}) {
  const [name, setName] = React.useState("")
  const create = useSdkMutation("SegmentsCreate", {
    invalidate: ["SegmentsForList"],
    onSuccess: (d) => {
      setName("")
      onOpenChange(false)
      onCreated(d.createSegment.id)
    },
  })
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <form
          className="flex flex-col gap-6"
          onSubmit={(e) => {
            e.preventDefault()
            if (name.trim()) create.mutate({ input: { listId, name: name.trim() } })
          }}
        >
          <DialogHeader>
            <DialogTitle>New segment</DialogTitle>
            <DialogDescription>Name it, then add the conditions subscribers must match.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="new-segment-name">Name</FieldLabel>
              <Input
                id="new-segment-name"
                autoFocus
                placeholder="Engaged in Germany"
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </Field>
          </FieldGroup>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={!name.trim() || create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Create & add conditions
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

export function SegmentsTab({ listId }: { listId: string }) {
  const access = useAccess()
  const [createOpen, setCreateOpen] = React.useState(false)
  const [editing, setEditing] = React.useState<string | null>(null)
  const [toDelete, setToDelete] = React.useState<SegmentFieldsFragment | null>(null)
  const { data, isPending } = useSdkQuery("SegmentsForList", { listId, first: 100 })
  const segments = data?.list?.segments.nodes ?? []
  const remove = useSdkMutation("SegmentsDelete", { invalidate: ["SegmentsForList"], successMessage: "Segment deleted" })

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-2">
        <p className="text-sm text-muted-foreground">
          Segments are saved filters. Target them in campaigns and autoresponders.
        </p>
        <Button onClick={() => setCreateOpen(true)}>
          <PlusIcon data-icon="inline-start" />
          New segment
        </Button>
      </div>
      {isPending ? (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {Array.from({ length: 3 }).map((_, i) => (
            <Skeleton key={i} className="h-40 rounded-xl" />
          ))}
        </div>
      ) : segments.length === 0 ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <FilterIcon />
            </EmptyMedia>
            <EmptyTitle>No segments yet</EmptyTitle>
            <EmptyDescription>Group subscribers by country, signup date, custom fields and more.</EmptyDescription>
          </EmptyHeader>
          <EmptyContent>
            <Button variant="outline" onClick={() => setCreateOpen(true)}>
              <PlusIcon data-icon="inline-start" />
              New segment
            </Button>
          </EmptyContent>
        </Empty>
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {segments.map((segment) => (
            <Card key={segment.id}>
              <CardHeader>
                <CardTitle className="truncate">{segment.name}</CardTitle>
                <CardDescription>Updated {formatRelative(segment.updatedAt)}</CardDescription>
                <CardAction>
                  <DropdownMenu>
                    <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="Segment actions" />}>
                      <EllipsisIcon />
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" className="min-w-44">
                      <DropdownMenuGroup>
                        <DropdownMenuItem onClick={() => setEditing(segment.id)}>
                          <PencilIcon />
                          Edit conditions
                        </DropdownMenuItem>
                        {access.can("SUBSCRIBERS_READ") && (
                          <DropdownMenuItem render={<a href={files.segmentMembersCsv(segment.id)} download />}>
                            <DownloadIcon />
                            Export members
                          </DropdownMenuItem>
                        )}
                      </DropdownMenuGroup>
                      <DropdownMenuSeparator />
                      <DropdownMenuGroup>
                        <DropdownMenuItem variant="destructive" onClick={() => setToDelete(segment)}>
                          <Trash2Icon />
                          Delete
                        </DropdownMenuItem>
                      </DropdownMenuGroup>
                    </DropdownMenuContent>
                  </DropdownMenu>
                </CardAction>
              </CardHeader>
              <CardContent className="flex flex-1 flex-col gap-3">
                <div className="text-2xl font-semibold tabular-nums">
                  {formatNumber(segment.subscriberCount)}
                  <span className="ml-1.5 text-sm font-normal text-muted-foreground">subscribers</span>
                </div>
                <p className="line-clamp-3 text-muted-foreground">{summarize(segment)}</p>
              </CardContent>
              <CardFooter>
                <Badge variant="outline">
                  {segment.conditions.nodes.length} condition{segment.conditions.nodes.length === 1 ? "" : "s"}
                </Badge>
                <Button variant="link" size="sm" className="ml-auto" onClick={() => setEditing(segment.id)}>
                  Edit
                </Button>
              </CardFooter>
            </Card>
          ))}
        </div>
      )}
      <CreateSegmentDialog listId={listId} open={createOpen} onOpenChange={setCreateOpen} onCreated={setEditing} />
      <SegmentBuilderSheet segmentId={editing} onOpenChange={(open) => !open && setEditing(null)} />
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`Delete “${toDelete?.name ?? ""}”?`}
        description="Subscribers are not affected. Campaigns and autoresponders that target this segment will no longer use it."
        confirmLabel="Delete segment"
        onConfirm={() => toDelete && remove.mutateAsync({ id: toDelete.id })}
      />
    </div>
  )
}
