"use client"

import * as React from "react"
import { useRouter } from "next/navigation"
import { useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { InfoIcon, Trash2Icon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { useAccess } from "@/components/shell/me-context"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Spinner } from "@/components/ui/spinner"
import type { FormDetailFieldsFragment } from "@/gql/sdk"
import { formatCount } from "@/lib/format"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { applyServerErrors, FormEditor } from "./form-editor"
import { canEditForms, formSchema, toInput, toValues, type FormValues } from "./form-utils"

function SettingsForm({ brandId, form: stored }: { brandId: string; form: FormDetailFieldsFragment }) {
  const form = useForm<FormValues>({ resolver: zodResolver(formSchema), defaultValues: toValues(stored) })
  const update = useSdkMutation("FormsUpdate", {
    invalidate: ["FormDetail", "FormsIndex", "FormOptions"],
    successMessage: "Form saved",
    onSuccess: (d) => form.reset(toValues(d.updateForm)),
    onError: (error) => applyServerErrors(form, error),
  })

  return (
    <form onSubmit={form.handleSubmit((v) => update.mutate({ id: stored.id, input: toInput(v) }))}>
      <Card>
        <CardHeader>
          <CardTitle>Form</CardTitle>
          <CardDescription>Changes apply to new submissions. Stored submissions keep their values.</CardDescription>
        </CardHeader>
        <CardContent>
          <FormEditor form={form} brandId={brandId} idPrefix="form-settings" />
        </CardContent>
        <CardFooter className="justify-end gap-2">
          <Button type="button" variant="outline" disabled={!form.formState.isDirty} onClick={() => form.reset()}>
            Discard
          </Button>
          <Button type="submit" disabled={update.isPending || !form.formState.isDirty}>
            {update.isPending && <Spinner data-icon="inline-start" />}
            Save form
          </Button>
        </CardFooter>
      </Card>
    </form>
  )
}

export function FormSettingsTab({ brandId, form }: { brandId: string; form: FormDetailFieldsFragment }) {
  const access = useAccess()
  const router = useRouter()
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const remove = useSdkMutation("FormsDelete", {
    invalidate: ["FormsIndex", "FormOptions"],
    successMessage: "Form deleted",
    onSuccess: () => router.push(brandHref(brandId, "forms")),
  })

  return (
    <div className="flex flex-col gap-6">
      {canEditForms(access) ? (
        <SettingsForm key={form.id} brandId={brandId} form={form} />
      ) : (
        <Alert>
          <InfoIcon />
          <AlertTitle>Editing needs access to lists and subscribers</AlertTitle>
          <AlertDescription>
            The form&apos;s list is part of its definition and submissions can subscribe people to it, so only people who
            can read lists and add subscribers can change it.
          </AlertDescription>
        </Alert>
      )}
      <Card>
        <CardHeader>
          <CardTitle>Delete form</CardTitle>
          <CardDescription>
            Permanently delete this form and all its submissions. Subscribers it added stay on their list. This can&apos;t
            be undone.
          </CardDescription>
        </CardHeader>
        <CardFooter>
          <Button type="button" variant="destructive" onClick={() => setConfirmDelete(true)}>
            <Trash2Icon data-icon="inline-start" />
            Delete form
          </Button>
        </CardFooter>
      </Card>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={`Delete “${form.name}”?`}
        description={`Its ${formatCount(form.submissionCount, "submission", "submissions")} are deleted too, permanently.`}
        confirmLabel="Delete form"
        onConfirm={() => remove.mutateAsync({ id: form.id })}
      />
    </div>
  )
}
