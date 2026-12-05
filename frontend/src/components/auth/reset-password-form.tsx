"use client"

import * as React from "react"
import Link from "next/link"
import { useRouter, useSearchParams } from "next/navigation"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { TriangleAlertIcon } from "lucide-react"
import { z } from "zod"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { toast } from "@/components/ui/toast"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "./form-error"

const schema = z
  .object({
    password: z.string().min(10, "Use at least 10 characters"),
    confirm: z.string(),
  })
  .refine((v) => v.password === v.confirm, { message: "Passwords don't match", path: ["confirm"] })

type Values = z.infer<typeof schema>

export function ResetPasswordForm() {
  const router = useRouter()
  const token = useSearchParams().get("token") ?? ""
  const [error, setError] = React.useState<unknown>(null)
  const form = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { password: "", confirm: "" } })

  async function onSubmit(values: Values) {
    setError(null)
    try {
      await sdk().ResetPassword({ token, password: values.password })
      toast.add({ title: "Password updated", description: "Sign in with your new password.", type: "success" })
      router.replace("/login")
    } catch (err) {
      setError(err)
    }
  }

  return (
    <Card>
      <CardHeader className="text-center">
        <CardTitle className="text-xl">Choose a new password</CardTitle>
        <CardDescription>Pick something long and unique.</CardDescription>
      </CardHeader>
      <CardContent>
        {!token ? (
          <FieldGroup>
            <Alert variant="destructive">
              <TriangleAlertIcon />
              <AlertTitle>Invalid reset link</AlertTitle>
              <AlertDescription>This link is missing its token. Request a new one.</AlertDescription>
            </Alert>
            <Button render={<Link href="/forgot-password" />} nativeButton={false}>
              Request a new link
            </Button>
          </FieldGroup>
        ) : (
          <form onSubmit={form.handleSubmit(onSubmit)} noValidate>
            <FieldGroup>
              <FormError error={error} />
              <Controller
                control={form.control}
                name="password"
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid || undefined}>
                    <FieldLabel htmlFor="password">New password</FieldLabel>
                    <Input
                      id="password"
                      type="password"
                      autoComplete="new-password"
                      aria-invalid={fieldState.invalid || undefined}
                      {...field}
                    />
                    <FieldDescription>At least 10 characters.</FieldDescription>
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
              <Controller
                control={form.control}
                name="confirm"
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid || undefined}>
                    <FieldLabel htmlFor="confirm">Confirm password</FieldLabel>
                    <Input
                      id="confirm"
                      type="password"
                      autoComplete="new-password"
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
                  Update password
                </Button>
              </Field>
            </FieldGroup>
          </form>
        )}
      </CardContent>
    </Card>
  )
}
