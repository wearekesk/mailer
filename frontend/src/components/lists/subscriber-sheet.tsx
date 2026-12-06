"use client"

import * as React from "react"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { z } from "zod"
import { BanIcon, RotateCcwIcon, Trash2Icon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { SubscriberStatusBadge } from "@/components/status-badge"
import { Button } from "@/components/ui/button"
import { Field, FieldError, FieldGroup, FieldLabel, FieldSeparator } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Item, ItemContent, ItemDescription, ItemGroup, ItemTitle } from "@/components/ui/item"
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
import { Textarea } from "@/components/ui/textarea"
import type { SubscriberDetailFieldsFragment } from "@/gql/sdk"
import { formatDateTime } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { CustomFieldInput } from "./custom-field-input"
import { SOURCE_LABEL } from "./subscriber-labels"

const schema = z.object({
  email: z.email("Enter a valid email address."),
  name: z.string().trim().max(200),
  notes: z.string().max(2000),
  customFields: z.record(z.string(), z.string()),
})
type Values = z.infer<typeof schema>

const INVALIDATE = ["SubscribersPage", "SubscribersDetail", "ListDetail", "ListsIndex"] as const

function toValues(s: SubscriberDetailFieldsFragment): Values {
  return {
    email: s.email,
    name: s.name ?? "",
    notes: s.notes ?? "",
    customFields: Object.fromEntries(s.customFields.map((cf) => [cf.name, cf.value ?? ""])),
  }
}

function SubscriberForm({
  subscriber,
  onClose,
}: {
  subscriber: SubscriberDetailFieldsFragment
  onClose: () => void
}) {
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const form = useForm<Values>({ resolver: zodResolver(schema), defaultValues: toValues(subscriber) })

  const update = useSdkMutation("SubscribersUpdate", {
    invalidate: [...INVALIDATE],
    successMessage: "Subscriber saved",
    onSuccess: (d) => form.reset(toValues(d.updateSubscriber)),
  })
  const unsubscribe = useSdkMutation("SubscribersUnsubscribe", { invalidate: [...INVALIDATE], successMessage: "Unsubscribed" })
  const resubscribe = useSdkMutation("SubscribersResubscribe", { invalidate: [...INVALIDATE], successMessage: "Resubscribed" })
  const remove = useSdkMutation("SubscribersDelete", {
    invalidate: [...INVALIDATE],
    successMessage: "Subscriber deleted",
    onSuccess: onClose,
  })

  const facts: { label: string; value: React.ReactNode }[] = [
    { label: "Joined", value: formatDateTime(subscriber.joinedAt) },
    { label: "Last updated", value: formatDateTime(subscriber.updatedAt) },
    { label: "Source", value: SOURCE_LABEL[subscriber.source] },
    { label: "Country", value: subscriber.country || "—" },
    { label: "IP address", value: subscriber.ip || "—" },
    { label: "Referrer", value: subscriber.referrer || "—" },
    { label: "GDPR consent", value: subscriber.gdprConsent ? "Yes" : "No" },
    { label: "Soft bounces", value: subscriber.softBounceCount },
  ]

  const isActive = subscriber.status === "SUBSCRIBED" || subscriber.status === "UNCONFIRMED"

  return (
    <form
      className="flex min-h-0 flex-1 flex-col"
      onSubmit={form.handleSubmit((v) =>
        update.mutate({
          id: subscriber.id,
          input: {
            email: v.email,
            name: v.name || null,
            notes: v.notes || null,
            customFields: Object.entries(v.customFields).map(([name, value]) => ({ name, value: value || null })),
          },
        })
      )}
    >
      <div className="flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto px-4">
        <div className="flex flex-wrap items-center gap-2">
          <SubscriberStatusBadge status={subscriber.status} />
          {isActive ? (
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={unsubscribe.isPending}
              onClick={() => unsubscribe.mutate({ id: subscriber.id })}
            >
              <BanIcon data-icon="inline-start" />
              Unsubscribe
            </Button>
          ) : (
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={resubscribe.isPending}
              onClick={() => resubscribe.mutate({ id: subscriber.id })}
            >
              <RotateCcwIcon data-icon="inline-start" />
              Resubscribe
            </Button>
          )}
        </div>
        <FieldGroup>
          <Controller
            control={form.control}
            name="email"
            render={({ field, fieldState }) => (
              <Field data-invalid={fieldState.invalid || undefined}>
                <FieldLabel htmlFor="sub-email">Email</FieldLabel>
                <Input id="sub-email" type="email" aria-invalid={fieldState.invalid} {...field} />
                <FieldError errors={[fieldState.error]} />
              </Field>
            )}
          />
          <Controller
            control={form.control}
            name="name"
            render={({ field }) => (
              <Field>
                <FieldLabel htmlFor="sub-name">Name</FieldLabel>
                <Input id="sub-name" {...field} />
              </Field>
            )}
          />
          {subscriber.customFields.length > 0 && <FieldSeparator>Custom fields</FieldSeparator>}
          {subscriber.customFields.map((cf) => (
            <Controller
              key={cf.name}
              control={form.control}
              name={`customFields.${cf.name}`}
              render={({ field }) => (
                <Field>
                  <FieldLabel htmlFor={`sub-cf-${cf.name}`}>{cf.name}</FieldLabel>
                  <CustomFieldInput
                    id={`sub-cf-${cf.name}`}
                    type={cf.type}
                    value={field.value ?? ""}
                    onChange={field.onChange}
                  />
                </Field>
              )}
            />
          ))}
          <Controller
            control={form.control}
            name="notes"
            render={({ field }) => (
              <Field>
                <FieldLabel htmlFor="sub-notes">Notes</FieldLabel>
                <Textarea id="sub-notes" rows={3} {...field} />
              </Field>
            )}
          />
        </FieldGroup>
        <ItemGroup className="grid grid-cols-2 gap-2">
          {facts.map((fact) => (
            <Item key={fact.label} variant="muted" size="sm">
              <ItemContent>
                <ItemDescription>{fact.label}</ItemDescription>
                <ItemTitle className="truncate">{fact.value}</ItemTitle>
              </ItemContent>
            </Item>
          ))}
        </ItemGroup>
      </div>
      <SheetFooter className="flex-row justify-between">
        <Button type="button" variant="ghost" onClick={() => setConfirmDelete(true)}>
          <Trash2Icon data-icon="inline-start" />
          Delete
        </Button>
        <Button type="submit" disabled={update.isPending || !form.formState.isDirty}>
          {update.isPending && <Spinner data-icon="inline-start" />}
          Save changes
        </Button>
      </SheetFooter>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title="Delete this subscriber?"
        description={`${subscriber.email} and their activity history will be permanently removed from this list.`}
        onConfirm={() => remove.mutateAsync({ id: subscriber.id })}
      />
    </form>
  )
}

export function SubscriberSheet({
  subscriberId,
  onOpenChange,
}: {
  subscriberId: string | null
  onOpenChange: (open: boolean) => void
}) {
  const { data, isPending, isError } = useSdkQuery(
    "SubscribersDetail",
    { id: subscriberId ?? "" },
    { enabled: !!subscriberId }
  )
  const subscriber = data?.subscriber

  return (
    <Sheet open={!!subscriberId} onOpenChange={onOpenChange}>
      <SheetContent className="w-full gap-0 sm:max-w-md">
        <SheetHeader>
          <SheetTitle className="truncate">{subscriber?.email ?? "Subscriber"}</SheetTitle>
          <SheetDescription>{subscriber?.name || "View and edit this contact."}</SheetDescription>
        </SheetHeader>
        {isPending && subscriberId ? (
          <div className="flex flex-col gap-4 px-4">
            <Skeleton className="h-6 w-32" />
            <Skeleton className="h-9 w-full" />
            <Skeleton className="h-9 w-full" />
            <Skeleton className="h-24 w-full" />
          </div>
        ) : isError || !subscriber ? (
          <p className="px-4 text-sm text-muted-foreground">This subscriber could not be loaded.</p>
        ) : (
          <SubscriberForm key={subscriber.id} subscriber={subscriber} onClose={() => onOpenChange(false)} />
        )}
      </SheetContent>
    </Sheet>
  )
}
