"use client"

import { zodResolver } from "@hookform/resolvers/zod"
import { RadioTowerIcon, RefreshCwIcon, ShieldCheckIcon } from "lucide-react"
import { Controller, useForm, useWatch } from "react-hook-form"
import { z } from "zod"

import { CopyButton } from "@/components/copy-button"
import { useAccess } from "@/components/shell/me-context"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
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
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type {
  BrandSettingsFieldsFragment,
  SchemaSendMethod,
  SchemaSesIdentityStatus,
  SchemaSesSetupState,
  SchemaSmtpSecurity,
} from "@/gql/sdk"
import { formatDate, formatNumber, ratio, formatCount } from "@/lib/format"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { nullable, toBrandInput } from "./brand-input"

const schema = z.object({
  sendMethod: z.enum(["SMTP", "SES_API"]),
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

const SEND_METHODS: { label: string; value: SchemaSendMethod }[] = [
  { label: "SMTP server", value: "SMTP" },
  { label: "Amazon SES API", value: "SES_API" },
]

const SES_SETUP: Record<
  SchemaSesSetupState,
  { label: string; variant: "secondary" | "outline" | "destructive"; guidance: string }
> = {
  MISSING_CREDENTIALS: {
    label: "No AWS credentials",
    variant: "outline",
    guidance: "Add your AWS access key and secret in Account → Amazon SES, then set up events here.",
  },
  NOT_CONFIGURED: {
    label: "Not set up",
    variant: "outline",
    guidance:
      "Set up events to create an SES configuration set and an SNS topic that report bounces, complaints and deliveries back to Mailer.",
  },
  PENDING_CONFIRMATION: {
    label: "Waiting for SNS",
    variant: "outline",
    guidance:
      "SNS hasn't confirmed the webhook subscription yet. Make sure the webhook URL below is reachable from the internet, then run setup again.",
  },
  INCOMPLETE: {
    label: "Incomplete",
    variant: "destructive",
    guidance: "Some event types or resources are missing. Run setup again to repair the configuration.",
  },
  ACTIVE: {
    label: "Active",
    variant: "secondary",
    guidance: "Bounces, complaints and deliveries flow back automatically and update reports and suppression.",
  },
  ERROR: {
    label: "Error",
    variant: "destructive",
    guidance: "Setup failed. Check the error below and the IAM permissions of your AWS key, then try again.",
  },
}

function SesEventsCard({ brand }: { brand: BrandSettingsFieldsFragment }) {
  const status = brand.sesSetupStatus
  const info = SES_SETUP[status.state as SchemaSesSetupState]
  const setup = useSdkMutation("BrandSetupSesEvents", {
    invalidate: ["BrandSettings"],
    successMessage: (d) => `SES events: ${SES_SETUP[d.setupSesEvents.state as SchemaSesSetupState].label}`,
  })
  return (
    <Card>
      <CardHeader>
        <CardTitle>SES events</CardTitle>
        <CardDescription>Bounce, complaint and delivery notifications via Amazon SNS.</CardDescription>
        <CardAction>
          <Badge variant={info.variant}>{info.label}</Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-4 text-sm">
        <p className="text-muted-foreground">{info.guidance}</p>
        {status.error && (
          <Alert variant="destructive">
            <AlertTitle>AWS reported an error</AlertTitle>
            <AlertDescription>{status.error}</AlertDescription>
          </Alert>
        )}
        <dl className="grid gap-2 sm:grid-cols-[auto_1fr] sm:gap-x-4">
          <dt className="text-muted-foreground">Webhook URL</dt>
          <dd className="flex min-w-0 items-center gap-1">
            <code className="truncate">{status.webhookUrl}</code>
            <CopyButton value={status.webhookUrl} iconOnly variant="ghost" label="Copy webhook URL" />
          </dd>
          {status.configurationSet && (
            <>
              <dt className="text-muted-foreground">Configuration set</dt>
              <dd className="truncate">
                <code>{status.configurationSet}</code>
              </dd>
            </>
          )}
          {status.topicArn && (
            <>
              <dt className="text-muted-foreground">SNS topic</dt>
              <dd className="truncate">
                <code>{status.topicArn}</code>
              </dd>
            </>
          )}
          <dt className="text-muted-foreground">Events</dt>
          <dd className="flex flex-wrap gap-1">
            {status.eventTypes.length ? (
              status.eventTypes.map((t) => (
                <Badge key={t} variant="outline">
                  {t.toLowerCase().replace(/_/g, " ")}
                </Badge>
              ))
            ) : (
              <span className="text-muted-foreground">None</span>
            )}
          </dd>
          <dt className="text-muted-foreground">Subscription</dt>
          <dd>{status.subscriptionConfirmed ? "Confirmed" : "Not confirmed"}</dd>
        </dl>
      </CardContent>
      <CardFooter>
        <Button
          variant="outline"
          onClick={() => setup.mutate({ brandId: brand.id })}
          disabled={setup.isPending || status.state === "MISSING_CREDENTIALS"}
        >
          {setup.isPending ? <Spinner data-icon="inline-start" /> : <RadioTowerIcon data-icon="inline-start" />}
          {status.state === "ACTIVE" ? "Re-run setup" : "Set up SES events"}
        </Button>
      </CardFooter>
    </Card>
  )
}

export function SendingTab({ brand }: { brand: BrandSettingsFieldsFragment }) {
  // Quota and send method can only be changed by the account owner.
  const isOwner = useAccess().isOwner
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    values: {
      sendMethod: brand.sendMethod as SchemaSendMethod,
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
    onError: (error) => {
      const message = error instanceof GraphQLRequestError ? error.fieldErrors.sendMethod : undefined
      if (message) form.setError("sendMethod", { type: "server", message })
    },
  })
  const sendMethod = useWatch({ control: form.control, name: "sendMethod" })
  const verify = useSdkMutation("BrandSettingsVerifySes", {
    invalidate: ["BrandSettings"],
    successMessage: (d) => `SES identity: ${SES_LABEL[d.verifySesIdentity as SchemaSesIdentityStatus].label}`,
  })

  const onSubmit = form.handleSubmit((v) => {
    const dirty = form.formState.dirtyFields
    update.mutate({
      id: brand.id,
      input: toBrandInput(brand, {
        // Owner-only fields: send only when changed (omitted = keep the stored value).
        ...(isOwner && dirty.sendMethod ? { sendMethod: v.sendMethod } : {}),
        ...(isOwner && dirty.allocatedQuota
          ? { allocatedQuota: v.allocatedQuota ? Number(v.allocatedQuota) : null }
          : {}),
        smtp: {
          host: nullable(v.host),
          port: v.port ? Number(v.port) : null,
          security: v.security,
          username: nullable(v.username),
          ...(v.password ? { password: v.password } : {}),
        },
      }),
    })
  })

  const ses = SES_LABEL[brand.sesIdentityStatus as SchemaSesIdentityStatus]
  const quota = brand.quota

  return (
    <div className="flex flex-col gap-6">
      <form onSubmit={onSubmit}>
        <Card>
          <CardHeader>
            <CardTitle>Delivery</CardTitle>
            <CardDescription>How this brand&apos;s email leaves Mailer.</CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-6">
            <Controller
              name="sendMethod"
              control={form.control}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <FieldLabel htmlFor="send-method">Send with</FieldLabel>
                  <Select
                    items={SEND_METHODS}
                    value={field.value}
                    disabled={!isOwner}
                    onValueChange={(v) => v && field.onChange(v)}
                  >
                    <SelectTrigger id="send-method" className="w-full md:w-72" aria-invalid={fieldState.invalid || undefined}>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectGroup>
                        {SEND_METHODS.map((m) => (
                          <SelectItem key={m.value} value={m.value}>
                            {m.label}
                          </SelectItem>
                        ))}
                      </SelectGroup>
                    </SelectContent>
                  </Select>
                  <FieldDescription>
                    {!isOwner && "Only the account owner can change this. "}
                    {field.value === "SES_API"
                      ? "Sends through the Amazon SES API with the AWS credentials from Account → Amazon SES."
                      : "Sends through your own SMTP server below."}
                  </FieldDescription>
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            {sendMethod === "SMTP" && (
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
            </FieldGroup>
            )}
            <FieldGroup className="grid gap-4 md:grid-cols-2">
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
                      readOnly={!isOwner}
                      aria-invalid={fieldState.invalid}
                      {...field}
                    />
                    <FieldDescription>
                      {isOwner ? "Leave blank for unlimited." : "Set by the account owner."}
                    </FieldDescription>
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

      <SesEventsCard brand={brand} />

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
                ? `${formatNumber(quota.used)} of ${formatCount(quota.allocated, "email", "emails")}`
                : `${formatCount(quota.used, "email", "emails")} sent · unlimited`}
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
