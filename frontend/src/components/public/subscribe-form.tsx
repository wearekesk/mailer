"use client"

import { safeRedirectUrl } from "./safe-redirect"
import { CaptchaWidget, type CaptchaHandle } from "./captcha-widget"
import * as React from "react"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { CircleCheckIcon, MailCheckIcon, TriangleAlertIcon } from "lucide-react"
import { z } from "zod"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import type { PublicListFormQuery, SchemaSubscribeOutcome } from "@/gql/sdk"
import { sdk } from "@/lib/graphql/sdk"
import { FormError } from "@/components/auth/form-error"

type FormInfo = NonNullable<PublicListFormQuery["publicListForm"]>

const OUTCOME: Record<
  SchemaSubscribeOutcome,
  { title: string; description: string; ok: boolean; icon: typeof CircleCheckIcon }
> = {
  SUBSCRIBED: { title: "You're subscribed!", description: "Thanks for joining.", ok: true, icon: CircleCheckIcon },
  CONFIRMATION_SENT: {
    title: "Check your inbox",
    description: "We sent you an email. Click the link inside to confirm your subscription.",
    ok: true,
    icon: MailCheckIcon,
  },
  ALREADY_SUBSCRIBED: {
    title: "You're already subscribed",
    description: "This address is already on the list.",
    ok: true,
    icon: CircleCheckIcon,
  },
  SUPPRESSED: {
    title: "We can't subscribe this address",
    description: "This address has been blocked from receiving emails.",
    ok: false,
    icon: TriangleAlertIcon,
  },
  BOUNCED: {
    title: "We can't deliver to this address",
    description: "Emails to this address have bounced before. Try another address.",
    ok: false,
    icon: TriangleAlertIcon,
  },
  INVALID_LIST: {
    title: "This form is no longer available",
    description: "The list may have been removed.",
    ok: false,
    icon: TriangleAlertIcon,
  },
  UNSUBSCRIBED: {
    title: "You're not subscribed",
    description: "This address unsubscribed from the list earlier.",
    ok: false,
    icon: TriangleAlertIcon,
  },
}

type Result = { title: string; description: string; ok: boolean; icon: typeof CircleCheckIcon }

/** Results the embeddable HTML form reports via `?status=` (no GraphQL outcome). */
const FORM_STATUS: Record<string, Result> = {
  invalid: {
    title: "Please check your details",
    description: "Enter a valid email address and fill in the required fields.",
    ok: false,
    icon: TriangleAlertIcon,
  },
  rate_limited: {
    title: "Too many attempts",
    description: "Please wait a few minutes and try again.",
    ok: false,
    icon: TriangleAlertIcon,
  },
  error: {
    title: "Something went wrong",
    description: "We couldn't process your signup. Please try again later.",
    ok: false,
    icon: TriangleAlertIcon,
  },
}

/** Map a `?status=` value (lowercase outcome or form status) to a result. */
function resultForStatus(status?: string): Result | null {
  if (!status) return null
  const upper = status.toUpperCase() as SchemaSubscribeOutcome
  return (OUTCOME as Record<string, Result>)[upper] ?? FORM_STATUS[status] ?? null
}

export function SubscribeForm({
  listToken,
  info,
  initialStatus,
}: {
  listToken: string
  info: FormInfo
  /** `?status=` from the embeddable form's redirect. */
  initialStatus?: string
}) {
  const [error, setError] = React.useState<unknown>(null)
  const [outcome, setOutcome] = React.useState<SchemaSubscribeOutcome | null>(null)
  const [statusResult, setStatusResult] = React.useState<Result | null>(() => resultForStatus(initialStatus))
  const captchaRef = React.useRef<CaptchaHandle>(null)
  const [captchaToken, setCaptchaToken] = React.useState<string | null>(null)
  const [captchaError, setCaptchaError] = React.useState<string | null>(null)
  const needsCaptcha = info.captchaProvider !== "NONE" && !!info.captchaSiteKey

  const schema = React.useMemo(
    () =>
      z.object({
        email: z.email("Enter a valid email address"),
        name: z.string(),
        website: z.string(),
        gdprConsent: info.gdprEnabled
          ? z.boolean().refine((v) => v, "Please confirm you agree to receive emails")
          : z.boolean(),
        customFields: z.record(z.string(), z.string()),
      }),
    [info.gdprEnabled]
  )
  type Values = z.infer<typeof schema>

  const form = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: {
      email: "",
      name: "",
      website: "",
      gdprConsent: false,
      customFields: Object.fromEntries(info.customFields.map((f) => [f.name, ""])),
    },
  })

  async function onSubmit(values: Values) {
    setError(null)
    if (needsCaptcha && !captchaToken) {
      setCaptchaError("Please complete the captcha.")
      return
    }
    try {
      const { subscribe } = await sdk().PublicSubscribe({
        input: {
          listToken,
          email: values.email,
          name: values.name || null,
          website: values.website,
          captchaToken: captchaToken ?? undefined,
          gdprConsent: values.gdprConsent,
          referrer: typeof document !== "undefined" ? document.referrer || null : null,
          customFields: info.customFields.map((f) => ({
            name: f.name,
            value: values.customFields[f.name] || null,
          })),
        },
      })
      const redirect = safeRedirectUrl(subscribe.redirectUrl)
      if (redirect) {
        window.location.assign(redirect)
        return
      }
      setOutcome(subscribe.outcome)
    } catch (err) {
      setError(err)
      // Tokens are single-use: get a fresh one for the retry.
      captchaRef.current?.reset()
    }
  }

  const shown = outcome ? OUTCOME[outcome] : statusResult
  if (shown) {
    return (
      <FieldGroup>
        <Alert variant={shown.ok ? "default" : "destructive"}>
          <shown.icon />
          <AlertTitle>{shown.title}</AlertTitle>
          <AlertDescription>{shown.description}</AlertDescription>
        </Alert>
        {!shown.ok && !outcome && (
          <Button variant="outline" onClick={() => setStatusResult(null)}>
            Try again
          </Button>
        )}
      </FieldGroup>
    )
  }

  return (
    <form onSubmit={(event) => void form.handleSubmit(onSubmit)(event)} noValidate>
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
                placeholder="you@example.com"
                aria-invalid={fieldState.invalid || undefined}
                {...field}
              />
              <FieldError errors={[fieldState.error]} />
            </Field>
          )}
        />
        <Controller
          control={form.control}
          name="name"
          render={({ field }) => (
            <Field>
              <FieldLabel htmlFor="name">Name</FieldLabel>
              <Input id="name" autoComplete="name" {...field} />
            </Field>
          )}
        />
        {info.customFields.map((cf) => (
          <Controller
            key={cf.name}
            control={form.control}
            name={`customFields.${cf.name}`}
            render={({ field }) => (
              <Field>
                <FieldLabel htmlFor={`cf-${cf.name}`}>{cf.name}</FieldLabel>
                <Input
                  id={`cf-${cf.name}`}
                  type={cf.type === "DATE" ? "date" : "text"}
                  {...field}
                  value={field.value ?? ""}
                />
              </Field>
            )}
          />
        ))}
        {/* Honeypot: hidden from people, filled by bots. */}
        <Controller
          control={form.control}
          name="website"
          render={({ field }) => (
            <Field className="sr-only" aria-hidden>
              <FieldLabel htmlFor="website">Website</FieldLabel>
              <Input id="website" tabIndex={-1} autoComplete="off" {...field} />
            </Field>
          )}
        />
        {info.gdprEnabled && (
          <Controller
            control={form.control}
            name="gdprConsent"
            render={({ field, fieldState }) => (
              <Field orientation="horizontal" data-invalid={fieldState.invalid || undefined}>
                <Checkbox
                  id="gdpr"
                  checked={field.value}
                  onCheckedChange={(checked) => field.onChange(!!checked)}
                  aria-invalid={fieldState.invalid || undefined}
                />
                <FieldContent>
                  <FieldLabel htmlFor="gdpr" className="font-normal">
                    {info.marketingPermission || "I agree to receive emails from this sender."}
                  </FieldLabel>
                  {info.whatToExpect && <FieldDescription>{info.whatToExpect}</FieldDescription>}
                  <FieldError errors={[fieldState.error]} />
                </FieldContent>
              </Field>
            )}
          />
        )}
        {needsCaptcha && (
          <Field data-invalid={!!captchaError || undefined}>
            <CaptchaWidget
              ref={captchaRef}
              provider={info.captchaProvider}
              siteKey={info.captchaSiteKey ?? ""}
              onToken={(token) => {
                setCaptchaToken(token)
                if (token) setCaptchaError(null)
              }}
              onError={setCaptchaError}
            />
            {captchaError && <FieldError>{captchaError}</FieldError>}
          </Field>
        )}
        <Field>
          <Button type="submit" disabled={form.formState.isSubmitting}>
            {form.formState.isSubmitting && <Spinner data-icon="inline-start" />}
            Subscribe
          </Button>
          {info.doubleOptIn && (
            <FieldDescription className="text-center">
              You&apos;ll receive an email to confirm your subscription.
            </FieldDescription>
          )}
        </Field>
      </FieldGroup>
    </form>
  )
}
