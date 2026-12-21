"use client"

import * as React from "react"
import { useRouter } from "next/navigation"
import { useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"

import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import type { FormDetailFieldsFragment } from "@/gql/sdk"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { applyServerErrors, FormEditor } from "./form-editor"
import { emptyForm, formSchema, toInput, toValues, type FormValues } from "./form-utils"

const INVALIDATE = ["FormsIndex", "FormDetail", "FormOptions"] as const

/** Create a form, or edit `form` when given. */
export function FormDialog({
  brandId,
  form: existing,
  open,
  onOpenChange,
}: {
  brandId: string
  form?: FormDetailFieldsFragment | null
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const router = useRouter()
  const form = useForm<FormValues>({
    resolver: zodResolver(formSchema),
    defaultValues: existing ? toValues(existing) : emptyForm(),
  })
  const { reset } = form
  React.useEffect(() => {
    if (open) reset(existing ? toValues(existing) : emptyForm())
  }, [open, existing, reset])

  const create = useSdkMutation("FormsCreate", {
    invalidate: [...INVALIDATE],
    successMessage: "Form created",
    onSuccess: (data) => {
      onOpenChange(false)
      router.push(brandHref(brandId, `forms/${encodeURIComponent(data.createForm.id)}`))
    },
    onError: (error) => applyServerErrors(form, error),
  })
  const update = useSdkMutation("FormsUpdate", {
    invalidate: [...INVALIDATE],
    successMessage: "Form saved",
    onSuccess: () => onOpenChange(false),
    onError: (error) => applyServerErrors(form, error),
  })
  const pending = create.isPending || update.isPending

  const onSubmit = form.handleSubmit((values) => {
    const input = toInput(values)
    if (existing) update.mutate({ id: existing.id, input })
    else create.mutate({ brandId, input })
  })

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-3xl">
        <form onSubmit={onSubmit} className="flex flex-col gap-6">
          <DialogHeader>
            <DialogTitle>{existing ? "Edit form" : "New form"}</DialogTitle>
            <DialogDescription>
              Your server submits to the form with an API key. Every submission is stored, and the mode decides who is
              subscribed.
            </DialogDescription>
          </DialogHeader>
          <FormEditor form={form} brandId={brandId} idPrefix="form-dialog" />
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={pending}>
              {pending && <Spinner data-icon="inline-start" />}
              {existing ? "Save form" : "Create form"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
