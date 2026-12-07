"use client"

import * as React from "react"
import { Controller, useForm } from "react-hook-form"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Progress } from "@/components/ui/progress"
import { Spinner } from "@/components/ui/spinner"
import type { AccountMeFieldsFragment } from "@/gql/sdk"
import { formatNumber } from "@/lib/format"
import { useSdkMutation } from "@/lib/graphql/hooks"

interface Values {
  accessKey: string
  secretKey: string
  endpoint: string
}

export function SesCard({ ses }: { ses: AccountMeFieldsFragment["ses"] }) {
  const form = useForm<Values>({
    defaultValues: { accessKey: "", secretKey: "", endpoint: ses?.endpoint ?? "" },
  })
  const update = useSdkMutation("AccountUpdateSesCredentials", {
    invalidate: ["AccountMe"],
    successMessage: "Amazon SES settings saved",
  })
  const quota = ses?.sendQuota

  async function onSubmit(values: Values) {
    await update.mutateAsync({
      input: {
        accessKey: values.accessKey.trim() || undefined,
        secretKey: values.secretKey.trim() || undefined,
        endpoint: values.endpoint.trim() || null,
      },
    })
    form.reset({ accessKey: "", secretKey: "", endpoint: values.endpoint })
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Amazon SES</CardTitle>
        <CardDescription>Brands without their own SMTP server send through SES.</CardDescription>
        <CardAction>
          {ses?.accessKeyConfigured ? <Badge>Connected</Badge> : <Badge variant="outline">Not configured</Badge>}
        </CardAction>
      </CardHeader>
      <form onSubmit={form.handleSubmit(onSubmit)}>
        <CardContent>
          <FieldGroup>
            {quota && (
              <Field>
                <FieldLabel>Sending quota (last 24 hours)</FieldLabel>
                <Progress value={quota.max24HourSend > 0 ? (quota.sentLast24Hours / quota.max24HourSend) * 100 : 0} />
                <FieldDescription>
                  {formatNumber(quota.sentLast24Hours)} of {formatNumber(quota.max24HourSend)} sent · max{" "}
                  {formatNumber(quota.maxSendRate)}/s{ses?.region ? ` · ${ses.region}` : ""}
                </FieldDescription>
              </Field>
            )}
            <div className="grid gap-6 md:grid-cols-2">
              <Controller
                control={form.control}
                name="accessKey"
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="accessKey">Access key ID</FieldLabel>
                    <Input
                      id="accessKey"
                      autoComplete="off"
                      placeholder={ses?.accessKeyConfigured ? "•••••••• (unchanged)" : "AKIA…"}
                      {...field}
                    />
                  </Field>
                )}
              />
              <Controller
                control={form.control}
                name="secretKey"
                rules={{
                  validate: (value, all) =>
                    !all.accessKey.trim() ||
                    !!value.trim() ||
                    "Enter the secret access key that belongs to this access key ID",
                }}
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid || undefined}>
                    <FieldLabel htmlFor="secretKey">Secret access key</FieldLabel>
                    <Input
                      id="secretKey"
                      type="password"
                      autoComplete="off"
                      placeholder={ses?.accessKeyConfigured ? "•••••••• (unchanged)" : ""}
                      aria-invalid={fieldState.invalid || undefined}
                      {...field}
                    />
                    {fieldState.error && <FieldError>{fieldState.error.message}</FieldError>}
                  </Field>
                )}
              />
            </div>
            <Controller
              control={form.control}
              name="endpoint"
              render={({ field }) => (
                <Field>
                  <FieldLabel htmlFor="endpoint">Endpoint</FieldLabel>
                  <Input id="endpoint" placeholder="email.us-east-1.amazonaws.com" {...field} />
                  <FieldDescription>
                    Leave both keys empty to keep the stored credentials. To change keys, enter the access key ID and
                    its secret access key together.
                  </FieldDescription>
                </Field>
              )}
            />
          </FieldGroup>
        </CardContent>
        <CardFooter className="justify-end gap-2 border-t">
          {ses?.accessKeyConfigured && (
            <ConfirmDialog
              trigger={
                <Button type="button" variant="ghost" disabled={update.isPending}>
                  Remove keys
                </Button>
              }
              title="Remove the Amazon SES keys?"
              description="Brands without their own SMTP server can't send until you add keys again."
              confirmLabel="Remove keys"
              onConfirm={async () => {
                await update.mutateAsync({ input: { clearKeys: true, endpoint: form.getValues("endpoint").trim() || null } })
                form.reset({ accessKey: "", secretKey: "", endpoint: form.getValues("endpoint") })
              }}
            />
          )}
          <Button type="submit" disabled={update.isPending}>
            {update.isPending && <Spinner data-icon="inline-start" />}
            Save SES settings
          </Button>
        </CardFooter>
      </form>
    </Card>
  )
}
