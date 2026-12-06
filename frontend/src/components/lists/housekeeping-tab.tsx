"use client"

import * as React from "react"
import { BrushCleaningIcon, CopyMinusIcon, MailXIcon, MousePointerClickIcon, UserXIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { CursorPagination, useCursorPagination } from "@/components/data-table/cursor-pagination"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldLabel } from "@/components/ui/field"
import { InputGroup, InputGroupAddon, InputGroupInput, InputGroupText } from "@/components/ui/input-group"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { toast } from "@/components/ui/toast"
import type { SchemaHousekeepingAction } from "@/gql/sdk"
import { formatCount } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"

const ACTIONS: {
  action: SchemaHousekeepingAction
  title: string
  description: string
  icon: React.ComponentType
  days?: number
}[] = [
  {
    action: "PURGE_INACTIVE",
    title: "Remove inactive contacts",
    description: "Delete unsubscribed, bounced and complained contacts with no activity in the period.",
    icon: UserXIcon,
    days: 90,
  },
  {
    action: "PURGE_UNCONFIRMED",
    title: "Remove unconfirmed",
    description: "Delete contacts who never confirmed their double opt-in within the period.",
    icon: MailXIcon,
    days: 30,
  },
  {
    action: "PURGE_NO_OPENS",
    title: "Remove non-openers",
    description: "Delete contacts who opened none of the campaigns sent in the period.",
    icon: BrushCleaningIcon,
    days: 180,
  },
  {
    action: "PURGE_NO_CLICKS",
    title: "Remove non-clickers",
    description: "Delete contacts who clicked none of the campaigns sent in the period.",
    icon: MousePointerClickIcon,
    days: 180,
  },
  {
    action: "DEDUPE",
    title: "Remove duplicates",
    description: "Keep one row per email address on this list.",
    icon: CopyMinusIcon,
  },
]

function ActionCard({ listId, item }: { listId: string; item: (typeof ACTIONS)[number] }) {
  const [days, setDays] = React.useState(String(item.days ?? ""))
  const [open, setOpen] = React.useState(false)
  const run = useSdkMutation("ListsRunHousekeeping", {
    invalidate: ["ListDetail", "SubscribersPage", "ListsIndex", "ListsConflicts"],
    onSuccess: (d) =>
      toast.add({
        title: `${formatCount(d.runHousekeeping.affected, "contact", "contacts")} removed`,
        type: "success",
      }),
  })
  const parsedDays = Number.parseInt(days, 10)
  const validDays = item.days === undefined || (Number.isFinite(parsedDays) && parsedDays > 0)
  const Icon = item.icon

  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <Icon />
          {item.title}
        </CardTitle>
        <CardDescription>{item.description}</CardDescription>
      </CardHeader>
      {item.days !== undefined && (
        <CardContent>
          <Field data-invalid={!validDays || undefined}>
            <FieldLabel htmlFor={`hk-${item.action}`}>Period</FieldLabel>
            <InputGroup className="max-w-40">
              <InputGroupInput
                id={`hk-${item.action}`}
                type="number"
                min={1}
                value={days}
                aria-invalid={!validDays}
                onChange={(e) => setDays(e.target.value)}
              />
              <InputGroupAddon align="inline-end">
                <InputGroupText>days</InputGroupText>
              </InputGroupAddon>
            </InputGroup>
          </Field>
        </CardContent>
      )}
      <CardFooter className="mt-auto">
        <Button variant="outline" disabled={!validDays} onClick={() => setOpen(true)}>
          Run cleanup
        </Button>
      </CardFooter>
      <ConfirmDialog
        open={open}
        onOpenChange={setOpen}
        title={`${item.title}?`}
        description={`${item.description}${item.days !== undefined ? ` Period: ${parsedDays} days.` : ""} This cannot be undone.`}
        confirmLabel="Run cleanup"
        onConfirm={() =>
          run.mutateAsync({ listId, action: item.action, days: item.days !== undefined ? parsedDays : null })
        }
      />
    </Card>
  )
}

function Conflicts({ brandId }: { brandId: string }) {
  const pagination = useCursorPagination(20)
  const { data, isPending } = useSdkQuery(
    "ListsConflicts",
    { brandId, ...pagination.variables },
    { placeholderData: (prev) => prev }
  )
  const conn = data?.brand?.subscriberConflicts
  const rows = conn?.nodes ?? []
  return (
    <Card>
      <CardHeader>
        <CardTitle>Contacts on several lists</CardTitle>
        <CardDescription>Emails subscribed to more than one list in this brand. Useful before merging lists.</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {isPending ? (
          <Skeleton className="h-32 w-full" />
        ) : rows.length === 0 ? (
          <Empty>
            <EmptyHeader>
              <EmptyTitle>No overlaps</EmptyTitle>
              <EmptyDescription>Every contact belongs to a single list.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : (
          <>
            <div className="overflow-hidden rounded-xl border">
              <Table>
                <TableHeader className="bg-muted/50">
                  <TableRow>
                    <TableHead>Email</TableHead>
                    <TableHead>Lists</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {rows.map((row) => (
                    <TableRow key={row.email}>
                      <TableCell className="font-medium">{row.email}</TableCell>
                      <TableCell>
                        <div className="flex flex-wrap gap-1">
                          {row.listNames.map((name) => (
                            <Badge key={name} variant="outline">
                              {name}
                            </Badge>
                          ))}
                        </div>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
            <CursorPagination
              pageInfo={conn?.pageInfo}
              totalCount={conn?.totalCount}
              page={pagination.page}
              pageSize={pagination.pageSize}
              onNext={() => conn && pagination.next(conn.pageInfo)}
              onPrevious={() => conn && pagination.previous(conn.pageInfo)}
            />
          </>
        )}
      </CardContent>
    </Card>
  )
}

export function HousekeepingTab({ brandId, listId }: { brandId: string; listId: string }) {
  return (
    <div className="flex flex-col gap-6">
      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        {ACTIONS.map((item) => (
          <ActionCard key={item.action} listId={listId} item={item} />
        ))}
      </div>
      <Conflicts brandId={brandId} />
    </div>
  )
}
