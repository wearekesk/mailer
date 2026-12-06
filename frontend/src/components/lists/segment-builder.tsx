"use client"

import { useAccess } from "@/components/shell/me-context"
import * as React from "react"
import { DownloadIcon, PlusIcon, Trash2Icon, XIcon } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Separator } from "@/components/ui/separator"
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import type { SchemaConditionComparison, SchemaSegmentFieldKind, SegmentsDetailQuery } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatCount } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"

export const COMPARISON_LABEL: Record<SchemaConditionComparison, string> = {
  IS: "is",
  IS_NOT: "is not",
  CONTAINS: "contains",
  NOT_CONTAINS: "doesn't contain",
  STARTS_WITH: "starts with",
  ENDS_WITH: "ends with",
  IS_EMPTY: "is empty",
  IS_NOT_EMPTY: "is not empty",
  GREATER_THAN: "is greater than",
  LESS_THAN: "is less than",
}

const DATE_LABEL: Partial<Record<SchemaConditionComparison, string>> = {
  IS: "is on",
  GREATER_THAN: "is after",
  LESS_THAN: "is before",
}

const BY_KIND: Record<SchemaSegmentFieldKind, SchemaConditionComparison[]> = {
  TEXT: ["IS", "IS_NOT", "CONTAINS", "NOT_CONTAINS", "STARTS_WITH", "ENDS_WITH", "IS_EMPTY", "IS_NOT_EMPTY"],
  NUMBER: ["IS", "IS_NOT", "GREATER_THAN", "LESS_THAN", "IS_EMPTY", "IS_NOT_EMPTY"],
  DATE: ["IS", "GREATER_THAN", "LESS_THAN", "IS_EMPTY", "IS_NOT_EMPTY"],
}

const NO_VALUE = new Set<SchemaConditionComparison>(["IS_EMPTY", "IS_NOT_EMPTY"])

interface DraftCondition {
  key: string
  field: string | null
  comparison: SchemaConditionComparison
  value: string
}
interface DraftGroup {
  key: string
  conditions: DraftCondition[]
}

let seq = 0
const nextKey = () => `k${++seq}`
const emptyCondition = (): DraftCondition => ({ key: nextKey(), field: null, comparison: "IS", value: "" })

type SegmentDetail = NonNullable<SegmentsDetailQuery["segment"]>

function toDraft(segment: SegmentDetail): DraftGroup[] {
  const groups = new Map<number, DraftCondition[]>()
  for (const c of segment.conditions.nodes) {
    const list = groups.get(c.groupIndex) ?? []
    list.push({ key: nextKey(), field: c.field, comparison: c.comparison, value: c.value ?? "" })
    groups.set(c.groupIndex, list)
  }
  const result = [...groups.entries()].sort(([a], [b]) => a - b).map(([, conditions]) => ({ key: nextKey(), conditions }))
  return result.length ? result : [{ key: nextKey(), conditions: [emptyCondition()] }]
}

function ConditionRow({
  condition,
  fields,
  onChange,
  onRemove,
  canRemove,
}: {
  condition: DraftCondition
  fields: SegmentDetail["availableFields"]
  onChange: (c: DraftCondition) => void
  onRemove: () => void
  canRemove: boolean
}) {
  const field = fields.find((f) => f.key === condition.field)
  const kind: SchemaSegmentFieldKind = field?.kind ?? "TEXT"
  const fieldItems = [
    { label: "Choose field", value: null as string | null },
    ...fields.map((f) => ({ label: f.custom ? `${f.label} (custom)` : f.label, value: f.key as string | null })),
  ]
  const comparisonItems = BY_KIND[kind].map((c) => ({
    label: (kind === "DATE" && DATE_LABEL[c]) || COMPARISON_LABEL[c],
    value: c,
  }))

  return (
    <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
      <Select
        items={fieldItems}
        value={condition.field}
        onValueChange={(v) => {
          const nextKind = fields.find((f) => f.key === v)?.kind ?? "TEXT"
          const comparison = BY_KIND[nextKind].includes(condition.comparison) ? condition.comparison : "IS"
          onChange({ ...condition, field: v as string | null, comparison, value: "" })
        }}
      >
        <SelectTrigger className="w-full sm:w-44" aria-label="Field">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {fieldItems.map((item) => (
              <SelectItem key={item.value ?? "none"} value={item.value}>
                {item.label}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
      <Select
        items={comparisonItems}
        value={condition.comparison}
        onValueChange={(v) => v && onChange({ ...condition, comparison: v as SchemaConditionComparison })}
      >
        <SelectTrigger className="w-full sm:w-40" aria-label="Comparison">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {comparisonItems.map((item) => (
              <SelectItem key={item.value} value={item.value}>
                {item.label}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
      {!NO_VALUE.has(condition.comparison) && (
        <Input
          aria-label="Value"
          className="sm:flex-1"
          type={kind === "DATE" ? "date" : kind === "NUMBER" ? "number" : "text"}
          placeholder="Value"
          value={condition.value}
          onChange={(e) => onChange({ ...condition, value: e.target.value })}
        />
      )}
      <Button
        type="button"
        variant="ghost"
        size="icon-sm"
        className="self-end sm:ml-auto sm:self-center"
        aria-label="Remove condition"
        disabled={!canRemove}
        onClick={onRemove}
      >
        <XIcon />
      </Button>
    </div>
  )
}

function Builder({ segment, onDone }: { segment: SegmentDetail; onDone: () => void }) {
  const access = useAccess()
  const [name, setName] = React.useState(segment.name)
  const [groups, setGroups] = React.useState<DraftGroup[]>(() => toDraft(segment))
  const update = useSdkMutation("SegmentsUpdate", {
    invalidate: ["SegmentsForList", "SegmentsDetail"],
    successMessage: "Segment saved",
    onSuccess: onDone,
  })

  const setCondition = (gi: number, ci: number, c: DraftCondition) =>
    setGroups((gs) => gs.map((g, i) => (i === gi ? { ...g, conditions: g.conditions.map((x, j) => (j === ci ? c : x)) } : g)))
  const removeCondition = (gi: number, ci: number) =>
    setGroups((gs) =>
      gs
        .map((g, i) => (i === gi ? { ...g, conditions: g.conditions.filter((_, j) => j !== ci) } : g))
        .filter((g) => g.conditions.length > 0)
    )
  const addCondition = (gi: number) =>
    setGroups((gs) => gs.map((g, i) => (i === gi ? { ...g, conditions: [...g.conditions, emptyCondition()] } : g)))
  const addGroup = () => setGroups((gs) => [...gs, { key: nextKey(), conditions: [emptyCondition()] }])

  const complete = groups.every((g) =>
    g.conditions.every((c) => c.field && (NO_VALUE.has(c.comparison) || c.value.trim() !== ""))
  )
  const total = groups.reduce((n, g) => n + g.conditions.length, 0)

  function save() {
    update.mutate({
      id: segment.id,
      input: {
        name: name.trim() || segment.name,
        groups: groups.map((g) => ({
          conditions: g.conditions.map((c) => ({
            field: c.field!,
            comparison: c.comparison,
            value: NO_VALUE.has(c.comparison) ? null : c.value.trim(),
          })),
        })),
      },
    })
  }

  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-4">
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="segment-name">Segment name</FieldLabel>
            <Input id="segment-name" value={name} onChange={(e) => setName(e.target.value)} />
          </Field>
        </FieldGroup>
        <p className="text-sm text-muted-foreground">
          Subscribers match when they meet <span className="font-medium text-foreground">all</span> conditions in{" "}
          <span className="font-medium text-foreground">any</span> group.
        </p>
        {groups.map((group, gi) => (
          <React.Fragment key={group.key}>
            {gi > 0 && (
              <div className="flex items-center gap-3">
                <Separator className="flex-1" />
                <Badge variant="secondary">OR</Badge>
                <Separator className="flex-1" />
              </div>
            )}
            <Card size="sm">
              <CardHeader>
                <CardTitle>Group {gi + 1}</CardTitle>
                <CardAction>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label="Remove group"
                    disabled={groups.length === 1}
                    onClick={() => setGroups((gs) => gs.filter((_, i) => i !== gi))}
                  >
                    <Trash2Icon />
                  </Button>
                </CardAction>
              </CardHeader>
              <CardContent className="flex flex-col gap-3">
                {group.conditions.map((condition, ci) => (
                  <React.Fragment key={condition.key}>
                    {ci > 0 && <Badge variant="outline">AND</Badge>}
                    <ConditionRow
                      condition={condition}
                      fields={segment.availableFields}
                      onChange={(c) => setCondition(gi, ci, c)}
                      onRemove={() => removeCondition(gi, ci)}
                      canRemove={total > 1}
                    />
                  </React.Fragment>
                ))}
                <Button variant="outline" size="sm" className="self-start" onClick={() => addCondition(gi)}>
                  <PlusIcon data-icon="inline-start" />
                  And condition
                </Button>
              </CardContent>
            </Card>
          </React.Fragment>
        ))}
        <Button variant="outline" className="self-start" onClick={addGroup}>
          <PlusIcon data-icon="inline-start" />
          Or group
        </Button>
      </div>
      <SheetFooter className="flex-row items-center justify-between">
        {access.can("SUBSCRIBERS_READ") ? (
          <Button
            variant="ghost"
            render={<a href={files.segmentMembersCsv(segment.id)} download />}
            nativeButton={false}
          >
            <DownloadIcon data-icon="inline-start" />
            {formatCount(segment.subscriberCount, "member", "members")}
          </Button>
        ) : (
          <span className="text-sm text-muted-foreground">
            {formatCount(segment.subscriberCount, "member", "members")}
          </span>
        )}
        <Button onClick={save} disabled={!complete || update.isPending}>
          {update.isPending && <Spinner data-icon="inline-start" />}
          Save segment
        </Button>
      </SheetFooter>
    </>
  )
}

export function SegmentBuilderSheet({
  segmentId,
  onOpenChange,
}: {
  segmentId: string | null
  onOpenChange: (open: boolean) => void
}) {
  const { data, isPending } = useSdkQuery("SegmentsDetail", { id: segmentId ?? "" }, { enabled: !!segmentId })
  const segment = data?.segment
  return (
    <Sheet open={!!segmentId} onOpenChange={onOpenChange}>
      <SheetContent className="w-full gap-0 sm:max-w-2xl">
        <SheetHeader>
          <SheetTitle>Edit segment</SheetTitle>
          <SheetDescription>Build conditions on subscriber fields and custom fields.</SheetDescription>
        </SheetHeader>
        {isPending && segmentId ? (
          <div className="flex flex-col gap-3 px-4">
            <Skeleton className="h-9 w-full" />
            <Skeleton className="h-40 w-full" />
          </div>
        ) : segment ? (
          <Builder key={segment.id} segment={segment} onDone={() => onOpenChange(false)} />
        ) : (
          <Empty>
            <EmptyHeader>
              <EmptyTitle>Segment not found</EmptyTitle>
              <EmptyDescription>It may have been deleted.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        )}
      </SheetContent>
    </Sheet>
  )
}
