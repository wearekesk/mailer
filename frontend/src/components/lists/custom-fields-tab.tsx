"use client"

import * as React from "react"
import { CalendarIcon, PlusIcon, TextIcon, Trash2Icon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { SchemaCustomFieldType } from "@/gql/sdk"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"

export function CustomFieldsTab({
  listId,
  customFields,
  loading,
}: {
  listId: string
  customFields: { name: string; type: SchemaCustomFieldType }[]
  loading?: boolean
}) {
  const [name, setName] = React.useState("")
  // The backend owns the Liquid token for each field (List.personalization).
  const personalization = useSdkQuery("ListPersonalization", { listId }, { staleTime: 60_000 })
  const tagFor = (field: string) =>
    personalization.data?.list?.personalization.mergeTags.find((t) => t.label.toLowerCase() === field.toLowerCase())
      ?.value
  const [type, setType] = React.useState<SchemaCustomFieldType>("TEXT")
  const [toDelete, setToDelete] = React.useState<string | null>(null)
  const invalidate = ["ListDetail", "ListPersonalization", "SegmentsDetail", "AutorespondersForList"] as const

  const add = useSdkMutation("ListsAddCustomField", {
    invalidate: [...invalidate],
    successMessage: "Field added",
    onSuccess: () => setName(""),
  })
  const remove = useSdkMutation("ListsDeleteCustomField", { invalidate: [...invalidate], successMessage: "Field deleted" })
  const duplicate = customFields.some((f) => f.name.toLowerCase() === name.trim().toLowerCase())

  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
      <Card>
        <CardHeader>
          <CardTitle>Custom fields</CardTitle>
          <CardDescription>
            Extra data per subscriber. Use them in emails through the Personalize menu (Liquid tags) and in segments.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {loading ? (
            <Skeleton className="h-32 w-full" />
          ) : customFields.length === 0 ? (
            <Empty>
              <EmptyHeader>
                <EmptyMedia variant="icon">
                  <TextIcon />
                </EmptyMedia>
                <EmptyTitle>No custom fields</EmptyTitle>
                <EmptyDescription>Add fields like “Company” or “Birthday” to store more about each contact.</EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : (
            <div className="overflow-hidden rounded-xl border">
              <Table>
                <TableHeader className="bg-muted/50">
                  <TableRow>
                    <TableHead>Name</TableHead>
                    <TableHead>Type</TableHead>
                    <TableHead>Merge tag</TableHead>
                    <TableHead>
                      <span className="sr-only">Actions</span>
                    </TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {customFields.map((field) => (
                    <TableRow key={field.name}>
                      <TableCell className="font-medium">{field.name}</TableCell>
                      <TableCell>
                        <Badge variant="outline">
                          {field.type === "DATE" ? <CalendarIcon /> : <TextIcon />}
                          {field.type === "DATE" ? "Date" : "Text"}
                        </Badge>
                      </TableCell>
                      <TableCell>
                        {personalization.isPending ? (
                          <Skeleton className="h-4 w-32" />
                        ) : (
                          <code className="text-muted-foreground">{tagFor(field.name) ?? "—"}</code>
                        )}
                      </TableCell>
                      <TableCell className="text-right">
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-label={`Delete ${field.name}`}
                          onClick={() => setToDelete(field.name)}
                        >
                          <Trash2Icon />
                        </Button>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
          )}
        </CardContent>
      </Card>
      <Card className="h-fit">
        <CardHeader>
          <CardTitle>Add a field</CardTitle>
          <CardDescription>Field names must be unique within the list.</CardDescription>
        </CardHeader>
        <CardContent>
          <form
            onSubmit={(e) => {
              e.preventDefault()
              if (name.trim() && !duplicate) add.mutate({ listId, name: name.trim(), type })
            }}
          >
            <FieldGroup>
              <Field data-invalid={duplicate || undefined}>
                <FieldLabel htmlFor="cf-name">Name</FieldLabel>
                <Input
                  id="cf-name"
                  placeholder="Company"
                  value={name}
                  aria-invalid={duplicate}
                  onChange={(e) => setName(e.target.value)}
                />
                {duplicate && <FieldDescription>A field with this name already exists.</FieldDescription>}
              </Field>
              <Field>
                <FieldLabel id="cf-type-label">Type</FieldLabel>
                <ToggleGroup
                  aria-labelledby="cf-type-label"
                  variant="outline"
                  value={[type]}
                  onValueChange={(v) => v[0] && setType(v[0] as SchemaCustomFieldType)}
                >
                  <ToggleGroupItem value="TEXT">
                    <TextIcon />
                    Text
                  </ToggleGroupItem>
                  <ToggleGroupItem value="DATE">
                    <CalendarIcon />
                    Date
                  </ToggleGroupItem>
                </ToggleGroup>
                <FieldDescription>Date fields power anniversary autoresponders.</FieldDescription>
              </Field>
              <Field orientation="horizontal">
                <Button type="submit" disabled={!name.trim() || duplicate || add.isPending}>
                  {add.isPending ? <Spinner data-icon="inline-start" /> : <PlusIcon data-icon="inline-start" />}
                  Add field
                </Button>
              </Field>
            </FieldGroup>
          </form>
        </CardContent>
      </Card>
      <ConfirmDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={`Delete “${toDelete ?? ""}”?`}
        description="The value of this field is removed from every subscriber. Segments and emails that use it stop matching."
        confirmLabel="Delete field"
        onConfirm={() => toDelete && remove.mutateAsync({ listId, name: toDelete })}
      />
    </div>
  )
}
