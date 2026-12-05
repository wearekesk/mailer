"use client"

import { zodResolver } from "@hookform/resolvers/zod"
import { RefreshCwIcon, ShieldCheckIcon } from "lucide-react"
import { Controller, useForm } from "react-hook-form"
import { z } from "zod"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldTitle,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Progress } from "@/components/ui/progress"
import { Spinner } from "@/components/ui/spinner"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { BrandSettingsFieldsFragment, SchemaSesIdentityStatus, SchemaSmtpSecurity } from "@/gql/sdk"
import { formatDate, formatNumber, ratio } from "@/lib/format"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { nullable, toBrandInput } from "./brand-input"

const schema = z.object({
  host: z.string(),
  port: z.string().regex(/^\d*$/, "Port must be a number"),
  security: z.enum(["NONE", "SSL", "TLS"]),
  username: z.string(),
  password: z.string(),
  allocatedQuota: z.string().regex(/^\d*$/, "Enter a whole number or leave blank"),
})

type Values = z.infer<typeof schema>

const SES_LABEL: Record<SchemaSesIdentityStatus, { label: string; variant: "secondary" | "outline" | "destructive" }> = {
  NOT_CONFIGURED: { label: "Not configured", variant: "outline" },
  PENDING: { label: "Pending verification", variant: "outline" },
  SUCCESS: { label: "Verified", variant: "secondary" },
  FAILED: { label: "Failed", variant: "destructive" },
  TEMPORARY_FAILURE: { label: "Temporary failure", variant: "destructive" },
}

export function SendingTab({ brand }: { brand: BrandSettingsFieldsFragment }) {
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    values: {
      host: brand.smtp.host ?? "",
      port: brand.smtp.port ? String(brand.smtp.port) : "",
      security: brand.smtp.security as SchemaSmtpSecurity,
      username: brand.smtp.username ?? "",
      password: "",
      allocatedQuota: brand.quota.allocated != null ? String(brand.quota.allocated) : "",
    },
  })
  const update = useSdkMutation("BrandSettingsUpdate", {
    invalidate: ["BrandSettings"],
    successMessage: "Sending settings saved",
  })
  const verify = useSdkMutation("BrandSettingsVerifySes", {
    invalidate: ["BrandSettings"],
    successMessage: (d) => `SES identity: ${SES_LABEL[d.verifySesIdentity as SchemaSesIdentityStatus].label}`,
  })

  const onSubmit = form.handleSubmit((v) =>
    update.mutate({
      id: brand.id,
      input: toBrandInput(brand, {
        smtp: {
          host: nullable(v.host),
          port: v.port ? Number(v.port) : null,
          security: v.security,
          username: nullable(v.username),
          ...(v.password ? { password: v.password } : {}),
        },
        allocatedQuota: v.allocatedQuota ? Number(v.allocatedQuota) : null,
      }),
    })
  )

  const ses = SES_LABEL[brand.sesIdentityStatus as SchemaSesIdentityStatus]
  const quota = brand.quota

  return (
    <div className="flex flex-col gap-6">
      <form onSubmit={onSubmit}>
        <Card>
          <CardHeader>
            <CardTitle>SMTP</CardTitle>
            <CardDescription>
              Send this brand&apos;s email through your own SMTP server. Leave the host empty to use Amazon SES.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <FieldGroup className="grid gap-4 md:grid-cols-2">
              <Controller
                name="host"
                control={form.control}
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="smtp-host">Host</FieldLabel>
                    <Input id="smtp-host" placeholder="smtp.example.com" {...field} />
                  </Field>
                )}
              />
              <Controller
                name="port"
                control={form.control}
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid}>
                    <FieldLabel htmlFor="smtp-port">Port</FieldLabel>
                    <Input id="smtp-port" inputMode="numeric" placeholder="587" aria-invalid={fieldState.invalid} {...field} />
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
              <Controller
                name="security"
                control={form.control}
                render={({ field }) => (
                  <Field>
                    <FieldTitle id="smtp-security">Security</FieldTitle>
                    <ToggleGroup
                      aria-labelledby="smtp-security"
                      variant="outline"
                      value={[field.value]}
                      onValueChange={(v) => v[0] && field.onChange(v[0])}
                    >
                      <ToggleGroupItem value="NONE">None</ToggleGroupItem>
                      <ToggleGroupItem value="SSL">SSL</ToggleGroupItem>
                      <ToggleGroupItem value="TLS">STARTTLS</ToggleGroupItem>
                    </ToggleGroup>
                  </Field>
                )}
              />
              <Controller
                name="username"
                control={form.control}
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="smtp-username">Username</FieldLabel>
                    <Input id="smtp-username" autoComplete="off" {...field} />
                  </Field>
                )}
              />
              <Controller
                name="password"
                control={form.control}
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="smtp-password">Password</FieldLabel>
                    <Input
                      id="smtp-password"
                      type="password"
                      autoComplete="new-password"
                      placeholder={brand.smtp.passwordSet ? "•••••••• (unchanged)" : ""}
                      {...field}
                    />
                    <FieldDescription>
                      {brand.smtp.passwordSet ? "Leave blank to keep the stored password." : "Stored encrypted."}
                    </FieldDescription>
                  </Field>
                )}
              />
              <Controller
                name="allocatedQuota"
                control={form.control}
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid}>
                    <FieldLabel htmlFor="brand-quota">Monthly sending quota</FieldLabel>
                    <Input
                      id="brand-quota"
                      inputMode="numeric"
                      placeholder="Unlimited"
                      aria-invalid={fieldState.invalid}
                      {...field}
                    />
                    <FieldDescription>Leave blank for unlimited.</FieldDescription>
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
            </FieldGroup>
          </CardContent>
          <CardFooter className="justify-end gap-2 border-t">
            <Button type="submit" disabled={update.isPending || !form.formState.isDirty}>
              {update.isPending && <Spinner data-icon="inline-start" />}
              Save sending settings
            </Button>
          </CardFooter>
        </Card>
      </form>

      <div className="grid gap-6 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Amazon SES identity</CardTitle>
            <CardDescription>{brand.fromEmail ?? "Set a from email first"}</CardDescription>
            <CardAction>
              <Badge variant={ses.variant}>{ses.label}</Badge>
            </CardAction>
          </CardHeader>
          <CardContent className="text-sm text-muted-foreground">
            SES only sends from verified addresses or domains. Verifying sends a confirmation email to the
            from address.
          </CardContent>
          <CardFooter>
            <Button
              variant="outline"
              onClick={() => verify.mutate({ brandId: brand.id })}
              disabled={verify.isPending || !brand.fromEmail}
            >
              {verify.isPending ? (
                <Spinner data-icon="inline-start" />
              ) : brand.sesIdentityStatus === "SUCCESS" ? (
                <RefreshCwIcon data-icon="inline-start" />
              ) : (
                <ShieldCheckIcon data-icon="inline-start" />
              )}
              {brand.sesIdentityStatus === "SUCCESS" ? "Re-check status" : "Verify identity"}
            </Button>
          </CardFooter>
        </Card>
        <Card>
          <CardHeader>
            <CardTitle>Quota usage</CardTitle>
            <CardDescription>
              {quota.allocated != null
                ? `${formatNumber(quota.used)} of ${formatNumber(quota.allocated)} emails`
                : `${formatNumber(quota.used)} emails sent · unlimited`}
            </CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-2">
            <Progress value={quota.allocated ? ratio(quota.used, quota.allocated) * 100 : 0} />
            <p className="text-sm text-muted-foreground">
              {quota.nextResetAt ? `Resets ${formatDate(quota.nextResetAt)}` : "No reset scheduled"}
            </p>
          </CardContent>
        </Card>
      </div>
    </div>
  )
}
