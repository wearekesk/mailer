"use client"

import * as React from "react"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { MailCheckIcon } from "lucide-react"
import { z } from "zod"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "@/components/auth/form-error"

const schema = z.object({ email: z.email("Enter a valid email address") })
type Values = z.infer<typeof schema>

export function DeleteDataForm({ listToken, initialSent = false }: { listToken: string; initialSent?: boolean }) {
  const [sent, setSent] = React.useState(initialSent)
  const [error, setError] = React.useState<unknown>(null)
  const form = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { email: "" } })

  async function onSubmit(values: Values) {
    setError(null)
    try {
      await sdk().PublicRequestDataDeletion({ listToken, email: values.email })
      setSent(true)
    } catch (err) {
      setError(err)
    }
  }

  if (sent) {
    return (
      <Alert>
        <MailCheckIcon />
        <AlertTitle>Check your inbox</AlertTitle>
        <AlertDescription>
          If that address is on this list, we sent a link to confirm the deletion. Your data is removed
          once you click it.
        </AlertDescription>
      </Alert>
    )
  }

  return (
    <form onSubmit={form.handleSubmit(onSubmit)} noValidate>
      <FieldGroup>
        <FormError error={error} />
        <Controller
          control={form.control}
          name="email"
          render={({ field, fieldState }) => (
            <Field data-invalid={fieldState.invalid || undefined}>
              <FieldLabel htmlFor="email">Email</FieldLabel>
              <Input
                id="email"
                type="email"
                autoComplete="email"
                aria-invalid={fieldState.invalid || undefined}
                {...field}
              />
              <FieldDescription>We&apos;ll email you a confirmation link before deleting anything.</FieldDescription>
              <FieldError errors={[fieldState.error]} />
            </Field>
          )}
        />
        <Field>
          <Button type="submit" variant="destructive" disabled={form.formState.isSubmitting}>
            {form.formState.isSubmitting && <Spinner data-icon="inline-start" />}
            Request deletion
          </Button>
        </Field>
      </FieldGroup>
    </form>
  )
}
