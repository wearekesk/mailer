"use client"

import * as React from "react"
import { useRouter } from "next/navigation"
import { zodResolver } from "@hookform/resolvers/zod"
import { Controller, useForm } from "react-hook-form"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"

const schema = z.object({
  name: z.string().trim().min(1, "Give the brand a name"),
  fromName: z.string().trim().min(1, "Required"),
  fromEmail: z.email("Enter a valid email"),
  replyTo: z.union([z.email("Enter a valid email"), z.literal("")]),
})

type Values = z.infer<typeof schema>

export function NewBrandDialog({
  open,
  onOpenChange,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const router = useRouter()
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { name: "", fromName: "", fromEmail: "", replyTo: "" },
  })
  const create = useSdkMutation("BrandsCreate", {
    invalidate: ["ShellBrands", "BrandsOverview"],
    successMessage: (d) => `Brand “${d.createBrand.name}” created`,
    onSuccess: (d) => {
      onOpenChange(false)
      form.reset()
      router.push(brandHref(d.createBrand.id, "settings"))
    },
  })

  const onSubmit = form.handleSubmit((values) =>
    create.mutate({
      input: {
        name: values.name,
        fromName: values.fromName,
        fromEmail: values.fromEmail,
        replyTo: values.replyTo || values.fromEmail,
      },
    })
  )

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={onSubmit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>New brand</DialogTitle>
            <DialogDescription>
              A brand groups lists, campaigns and templates under one sender identity.
            </DialogDescription>
          </DialogHeader>
          <FieldGroup>
            <Controller
              name="name"
              control={form.control}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid}>
                  <FieldLabel htmlFor="brand-name">Brand name</FieldLabel>
                  <Input id="brand-name" autoFocus aria-invalid={fieldState.invalid} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              name="fromName"
              control={form.control}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid}>
                  <FieldLabel htmlFor="brand-from-name">From name</FieldLabel>
                  <Input id="brand-from-name" aria-invalid={fieldState.invalid} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              name="fromEmail"
              control={form.control}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid}>
                  <FieldLabel htmlFor="brand-from-email">From email</FieldLabel>
                  <Input id="brand-from-email" type="email" aria-invalid={fieldState.invalid} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              name="replyTo"
              control={form.control}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid}>
                  <FieldLabel htmlFor="brand-reply-to">Reply-to</FieldLabel>
                  <Input id="brand-reply-to" type="email" aria-invalid={fieldState.invalid} {...field} />
                  <FieldDescription>Defaults to the from email.</FieldDescription>
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
          </FieldGroup>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" type="button" />}>Cancel</DialogClose>
            <Button type="submit" disabled={create.isPending}>
              {create.isPending && <Spinner data-icon="inline-start" />}
              Create brand
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
