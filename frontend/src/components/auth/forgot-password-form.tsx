"use client"

import * as React from "react"
import Link from "next/link"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { MailCheckIcon } from "lucide-react"
import { z } from "zod"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "./form-error"

const schema = z.object({ email: z.email("Enter a valid email address") })
type Values = z.infer<typeof schema>

export function ForgotPasswordForm() {
  const [sent, setSent] = React.useState(false)
  const [error, setError] = React.useState<unknown>(null)
  const form = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { email: "" } })

  async function onSubmit(values: Values) {
    setError(null)
    try {
      await sdk().RequestPasswordReset({ email: values.email })
      setSent(true)
    } catch (err) {
      setError(err)
    }
  }

  return (
    <Card>
      <CardHeader className="text-center">
        <CardTitle className="text-xl">Reset your password</CardTitle>
        <CardDescription>We&apos;ll email you a link to choose a new password.</CardDescription>
      </CardHeader>
      <CardContent>
        {sent ? (
          <FieldGroup>
            <Alert>
              <MailCheckIcon />
              <AlertTitle>Check your inbox</AlertTitle>
              <AlertDescription>
                If an account exists for that address, a reset link is on its way.
              </AlertDescription>
            </Alert>
            <Button variant="outline" render={<Link href="/login" />} nativeButton={false}>
              Back to sign in
            </Button>
          </FieldGroup>
        ) : (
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
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
              <Field>
                <Button type="submit" disabled={form.formState.isSubmitting}>
                  {form.formState.isSubmitting && <Spinner data-icon="inline-start" />}
                  Send reset link
                </Button>
                <Button variant="ghost" render={<Link href="/login" />} nativeButton={false}>
                  Back to sign in
                </Button>
              </Field>
            </FieldGroup>
          </form>
        )}
      </CardContent>
    </Card>
  )
}
