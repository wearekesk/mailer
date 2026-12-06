"use client"

import * as React from "react"
import { useRouter } from "next/navigation"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Field, FieldContent, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"

const schema = z.object({
  name: z.string().trim().min(1, "Give the list a name.").max(120),
  doubleOptIn: z.boolean(),
})

type Values = z.infer<typeof schema>

export function CreateListDialog({
  brandId,
  open,
  onOpenChange,
}: {
  brandId: string
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const router = useRouter()
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { name: "", doubleOptIn: true },
  })
  const create = useSdkMutation("ListsCreate", {
    invalidate: ["ListsIndex", "ShellBrands"],
    successMessage: "List created",
    onSuccess: (data) => {
      onOpenChange(false)
      form.reset()
      router.push(brandHref(brandId, `lists/${encodeURIComponent(data.createList.id)}`))
    },
  })

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <form
          onSubmit={form.handleSubmit((values) => create.mutate({ brandId, input: values }))}
          className="flex flex-col gap-6"
        >
          <DialogHeader>
            <DialogTitle>New list</DialogTitle>
            <DialogDescription>Lists hold subscribers. You can import contacts right after.</DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Controller
              control={form.control}
              name="name"
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <FieldLabel htmlFor="list-name">Name</FieldLabel>
                  <Input id="list-name" autoFocus placeholder="Newsletter" aria-invalid={fieldState.invalid} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              control={form.control}
              name="doubleOptIn"
              render={({ field }) => (
                <Field orientation="horizontal">
                  <FieldContent>
                    <FieldLabel htmlFor="list-double-opt-in">Double opt-in</FieldLabel>
                    <FieldDescription>New subscribers confirm their address by email first.</FieldDescription>
                  </FieldContent>
                  <Switch id="list-double-opt-in" checked={field.value} onCheckedChange={field.onChange} />
                </Field>
              )}
            />
          </FieldGroup>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Create list
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
