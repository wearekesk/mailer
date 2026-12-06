"use client"

import * as React from "react"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Field, FieldError, FieldGroup, FieldLabel, FieldSeparator } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import type { SchemaCustomFieldType } from "@/gql/sdk"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { CustomFieldInput } from "./custom-field-input"

const schema = z.object({
  email: z.email("Enter a valid email address."),
  name: z.string().trim().max(200),
  notes: z.string().max(2000),
  gdprConsent: z.boolean(),
  customFields: z.record(z.string(), z.string()),
})
type Values = z.infer<typeof schema>

export function AddSubscriberDialog({
  listId,
  customFields,
  open,
  onOpenChange,
}: {
  listId: string
  customFields: { name: string; type: SchemaCustomFieldType }[]
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { email: "", name: "", notes: "", gdprConsent: false, customFields: {} },
  })
  const add = useSdkMutation("SubscribersAdd", {
    invalidate: ["SubscribersPage", "ListDetail", "ListsIndex"],
    successMessage: (d) => `${d.addSubscriber.email} added`,
    onSuccess: () => {
      form.reset()
      onOpenChange(false)
    },
  })

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <form
          className="flex flex-col gap-6"
          onSubmit={form.handleSubmit((v) =>
            add.mutate({
              listId,
              input: {
                email: v.email,
                name: v.name || undefined,
                notes: v.notes || undefined,
                gdprConsent: v.gdprConsent,
                customFields: Object.entries(v.customFields)
                  .filter(([, value]) => value !== "")
                  .map(([name, value]) => ({ name, value })),
              },
            })
          )}
        >
          <DialogHeader>
            <DialogTitle>Add subscriber</DialogTitle>
            <DialogDescription>Adds the contact as subscribed, without a confirmation email.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Controller
              control={form.control}
              name="email"
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <FieldLabel htmlFor="add-sub-email">Email</FieldLabel>
                  <Input id="add-sub-email" type="email" autoFocus aria-invalid={fieldState.invalid} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              control={form.control}
              name="name"
              render={({ field }) => (
                <Field>
                  <FieldLabel htmlFor="add-sub-name">Name</FieldLabel>
                  <Input id="add-sub-name" {...field} />
                </Field>
              )}
            />
            {customFields.length > 0 && (
              <>
                <FieldSeparator>Custom fields</FieldSeparator>
                {customFields.map((cf) => (
                  <Controller
                    key={cf.name}
                    control={form.control}
                    name={`customFields.${cf.name}`}
                    render={({ field }) => (
                      <Field>
                        <FieldLabel htmlFor={`add-sub-cf-${cf.name}`}>{cf.name}</FieldLabel>
                        <CustomFieldInput
                          id={`add-sub-cf-${cf.name}`}
                          type={cf.type}
                          value={field.value ?? ""}
                          onChange={field.onChange}
                        />
                      </Field>
                    )}
                  />
                ))}
              </>
            )}
            <Controller
              control={form.control}
              name="notes"
              render={({ field }) => (
                <Field>
                  <FieldLabel htmlFor="add-sub-notes">Notes</FieldLabel>
                  <Textarea id="add-sub-notes" rows={2} {...field} />
                </Field>
              )}
            />
            <Controller
              control={form.control}
              name="gdprConsent"
              render={({ field }) => (
                <Field orientation="horizontal">
                  <Checkbox id="add-sub-gdpr" checked={field.value} onCheckedChange={(v) => field.onChange(!!v)} />
                  <FieldLabel htmlFor="add-sub-gdpr" className="font-normal">
                    Contact gave GDPR marketing consent
                  </FieldLabel>
                </Field>
              )}
            />
          </FieldGroup>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={add.isPending}>
              {add.isPending && <Spinner data-icon="inline-start" />}
              Add subscriber
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
