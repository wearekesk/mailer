"use client"

import { zodResolver } from "@hookform/resolvers/zod"
import { Controller, useForm, useWatch, type Control } from "react-hook-form"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSeparator,
  FieldSet,
  FieldTitle,
} from "@/components/ui/field"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { BrandSettingsFieldsFragment, SchemaCaptchaProvider } from "@/gql/sdk"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { nullable, toBrandInput } from "./brand-input"

const optionalEmail = z.union([z.email("Enter a valid email"), z.literal("")])

const schema = z.object({
  name: z.string().trim().min(1, "Required"),
  fromName: z.string(),
  fromEmail: optionalEmail,
  replyTo: optionalEmail,
  queryString: z.string(),
  testEmailPrefix: z.string(),
  allowedAttachments: z.string(),
  trackOpens: z.boolean(),
  trackClicks: z.boolean(),
  defaultDoubleOptIn: z.boolean(),
  hideListsFromPreferences: z.boolean(),
  gdprOnly: z.boolean(),
  gdprOnlyAutoresponders: z.boolean(),
  gdprOptions: z.boolean(),
  captchaProvider: z.enum(["NONE", "RECAPTCHA", "TURNSTILE"]),
  captchaSiteKey: z.string(),
  captchaSecretKey: z.string(),
  customDomain: z.string(),
  customDomainProtocol: z.enum(["https", "http"]),
  customDomainEnabled: z.boolean(),
})

type Values = z.infer<typeof schema>
type TextKey = {
  [K in keyof Values]: Values[K] extends string ? K : never
}[keyof Values]
type BoolKey = {
  [K in keyof Values]: Values[K] extends boolean ? K : never
}[keyof Values]

function TextField({
  control,
  name,
  label,
  description,
  type = "text",
  placeholder,
}: {
  control: Control<Values>
  name: TextKey
  label: string
  description?: string
  type?: string
  placeholder?: string
}) {
  return (
    <Controller
      name={name}
      control={control}
      render={({ field, fieldState }) => (
        <Field data-invalid={fieldState.invalid}>
          <FieldLabel htmlFor={`brand-${name}`}>{label}</FieldLabel>
          <Input
            id={`brand-${name}`}
            type={type}
            placeholder={placeholder}
            aria-invalid={fieldState.invalid}
            {...field}
          />
          {description && <FieldDescription>{description}</FieldDescription>}
          <FieldError errors={[fieldState.error]} />
        </Field>
      )}
    />
  )
}

const CAPTCHA_ITEMS: { label: string; value: SchemaCaptchaProvider }[] = [
  { label: "None", value: "NONE" },
  { label: "Google reCAPTCHA v2", value: "RECAPTCHA" },
  { label: "Cloudflare Turnstile", value: "TURNSTILE" },
]

function CaptchaProviderField({ control }: { control: Control<Values> }) {
  return (
    <Controller
      name="captchaProvider"
      control={control}
      render={({ field }) => (
        <Field>
          <FieldLabel htmlFor="brand-captchaProvider">Provider</FieldLabel>
          <Select
            items={CAPTCHA_ITEMS}
            value={field.value}
            onValueChange={(value) => value && field.onChange(value)}
          >
            <SelectTrigger id="brand-captchaProvider" className="w-full md:w-72">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                {CAPTCHA_ITEMS.map((item) => (
                  <SelectItem key={item.value} value={item.value}>
                    {item.label}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </Field>
      )}
    />
  )
}

function CaptchaHelp({
  provider,
  active,
}: {
  provider: SchemaCaptchaProvider
  active: SchemaCaptchaProvider
}) {
  const turnstile = provider === "TURNSTILE"
  return (
    <Alert>
      <AlertDescription>
        {turnstile ? (
          <>
            Create a widget in the{" "}
            <a href="https://dash.cloudflare.com/?to=/:account/turnstile" target="_blank" rel="noreferrer">
              Cloudflare dashboard → Turnstile
            </a>{" "}
            and add your subscribe form&apos;s domain. Copy its site key and secret key here.
          </>
        ) : (
          <>
            Register a <strong>reCAPTCHA v2 (“I&apos;m not a robot”)</strong> site in the{" "}
            <a href="https://www.google.com/recaptcha/admin/create" target="_blank" rel="noreferrer">
              Google reCAPTCHA admin console
            </a>{" "}
            and add your subscribe form&apos;s domain. Copy its site key and secret key here.
          </>
        )}{" "}
        {active === provider
          ? "Active on your subscribe forms."
          : "It turns on once both keys are saved."}
      </AlertDescription>
    </Alert>
  )
}

function SwitchField({
  control,
  name,
  label,
  description,
}: {
  control: Control<Values>
  name: BoolKey
  label: string
  description?: string
}) {
  return (
    <Controller
      name={name}
      control={control}
      render={({ field }) => (
        <Field orientation="horizontal">
          <FieldContent>
            <FieldLabel htmlFor={`brand-${name}`}>{label}</FieldLabel>
            {description && <FieldDescription>{description}</FieldDescription>}
          </FieldContent>
          <Switch id={`brand-${name}`} checked={field.value} onCheckedChange={field.onChange} />
        </Field>
      )}
    />
  )
}

export function GeneralTab({ brand }: { brand: BrandSettingsFieldsFragment }) {
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    values: {
      name: brand.name,
      fromName: brand.fromName ?? "",
      fromEmail: brand.fromEmail ?? "",
      replyTo: brand.replyTo ?? "",
      queryString: brand.queryString ?? "",
      testEmailPrefix: brand.testEmailPrefix ?? "",
      allowedAttachments: brand.allowedAttachments ?? "",
      trackOpens: brand.trackOpens,
      trackClicks: brand.trackClicks,
      defaultDoubleOptIn: brand.defaultDoubleOptIn,
      hideListsFromPreferences: brand.hideListsFromPreferences,
      gdprOnly: brand.gdprOnly,
      gdprOnlyAutoresponders: brand.gdprOnlyAutoresponders,
      gdprOptions: brand.gdprOptions,
      captchaProvider: brand.captchaProviderSetting,
      captchaSiteKey: brand.captchaSiteKey ?? "",
      captchaSecretKey: "",
      customDomain: brand.customDomain ?? "",
      customDomainProtocol: brand.customDomainProtocol === "http" ? "http" : "https",
      customDomainEnabled: brand.customDomainEnabled,
    },
  })
  const update = useSdkMutation("BrandSettingsUpdate", {
    invalidate: ["BrandSettings", "ShellBrands", "BrandsOverview", "DashboardOverview"],
    successMessage: "Brand settings saved",
  })

  const onSubmit = form.handleSubmit((v) =>
    update.mutate({
      id: brand.id,
      input: toBrandInput(brand, {
        name: v.name.trim(),
        fromName: nullable(v.fromName),
        fromEmail: nullable(v.fromEmail),
        replyTo: nullable(v.replyTo),
        queryString: nullable(v.queryString),
        testEmailPrefix: nullable(v.testEmailPrefix),
        allowedAttachments: nullable(v.allowedAttachments),
        trackOpens: v.trackOpens,
        trackClicks: v.trackClicks,
        defaultDoubleOptIn: v.defaultDoubleOptIn,
        hideListsFromPreferences: v.hideListsFromPreferences,
        gdprOnly: v.gdprOnly,
        gdprOnlyAutoresponders: v.gdprOnlyAutoresponders,
        gdprOptions: v.gdprOptions,
        captchaProvider: v.captchaProvider,
        captchaSiteKey: nullable(v.captchaSiteKey),
        ...(v.captchaSecretKey ? { captchaSecretKey: v.captchaSecretKey } : {}),
        customDomain: nullable(v.customDomain),
        customDomainProtocol: v.customDomainProtocol,
        customDomainEnabled: v.customDomainEnabled,
      }),
    })
  )

  const c = form.control
  const captchaProvider = useWatch({ control: c, name: "captchaProvider" })
  return (
    <form onSubmit={onSubmit}>
      <Card>
        <CardHeader>
          <CardTitle>General</CardTitle>
          <CardDescription>Sender identity, tracking defaults and subscriber consent.</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <FieldSet>
              <FieldLegend>Identity</FieldLegend>
              <FieldGroup className="grid gap-4 md:grid-cols-2">
                <TextField control={c} name="name" label="Brand name" />
                <TextField control={c} name="fromName" label="From name" />
                <TextField control={c} name="fromEmail" label="From email" type="email" />
                <TextField control={c} name="replyTo" label="Reply-to" type="email" />
              </FieldGroup>
            </FieldSet>
            <FieldSeparator />
            <FieldSet>
              <FieldLegend>Sending defaults</FieldLegend>
              <FieldGroup>
                <SwitchField control={c} name="trackOpens" label="Track opens" description="Embed an invisible pixel." />
                <SwitchField control={c} name="trackClicks" label="Track clicks" description="Rewrite links through the tracker." />
                <SwitchField
                  control={c}
                  name="defaultDoubleOptIn"
                  label="Double opt-in for new lists"
                  description="New subscribers confirm by email before they are added."
                />
                <SwitchField
                  control={c}
                  name="hideListsFromPreferences"
                  label="Hide lists on the preferences page"
                  description="Subscribers only see the list they came from."
                />
                <div className="grid gap-4 md:grid-cols-2">
                  <TextField
                    control={c}
                    name="queryString"
                    label="Link query string"
                    placeholder="utm_source=newsletter&utm_medium=email"
                    description="Appended to every tracked link."
                  />
                  <TextField
                    control={c}
                    name="testEmailPrefix"
                    label="Test email subject prefix"
                    placeholder="[TEST]"
                  />
                  <TextField
                    control={c}
                    name="allowedAttachments"
                    label="Allowed attachment types"
                    placeholder="pdf,jpg,png"
                    description="Comma separated file extensions."
                  />
                </div>
              </FieldGroup>
            </FieldSet>
            <FieldSeparator />
            <FieldSet>
              <FieldLegend>Consent (GDPR)</FieldLegend>
              <FieldGroup>
                <SwitchField control={c} name="gdprOnly" label="Campaigns only to GDPR-consented subscribers" />
                <SwitchField
                  control={c}
                  name="gdprOnlyAutoresponders"
                  label="Autoresponders only to GDPR-consented subscribers"
                />
                <SwitchField
                  control={c}
                  name="gdprOptions"
                  label="Show GDPR options on subscribe forms"
                />
              </FieldGroup>
            </FieldSet>
            <FieldSeparator />
            <FieldSet>
              <FieldLegend>Spam protection</FieldLegend>
              <FieldDescription>Add a captcha to the hosted and embedded subscribe forms.</FieldDescription>
              <FieldGroup>
                <CaptchaProviderField control={c} />
                {captchaProvider !== "NONE" && (
                  <>
                    <CaptchaHelp provider={captchaProvider} active={brand.captchaProvider} />
                    <div className="grid gap-4 md:grid-cols-2">
                      <TextField control={c} name="captchaSiteKey" label="Site key" />
                      <TextField
                        control={c}
                        name="captchaSecretKey"
                        label="Secret key"
                        type="password"
                        placeholder={brand.captchaSecretSet ? "•••••••• (stored)" : ""}
                        description={brand.captchaSecretSet ? "Stored. Leave blank to keep it." : undefined}
                      />
                    </div>
                  </>
                )}
              </FieldGroup>
            </FieldSet>
            <FieldSeparator />
            <FieldSet>
              <FieldLegend>Custom tracking domain</FieldLegend>
              <FieldGroup>
                <SwitchField
                  control={c}
                  name="customDomainEnabled"
                  label="Use a custom domain"
                  description="Tracking, web-version and unsubscribe links use this domain."
                />
                <div className="grid gap-4 md:grid-cols-[1fr_auto]">
                  <TextField control={c} name="customDomain" label="Domain" placeholder="links.example.com" />
                  <Controller
                    name="customDomainProtocol"
                    control={c}
                    render={({ field }) => (
                      <Field>
                        <FieldTitle id="brand-protocol">Protocol</FieldTitle>
                        <ToggleGroup
                          aria-labelledby="brand-protocol"
                          variant="outline"
                          value={[field.value]}
                          onValueChange={(v) => v[0] && field.onChange(v[0])}
                        >
                          <ToggleGroupItem value="https">HTTPS</ToggleGroupItem>
                          <ToggleGroupItem value="http">HTTP</ToggleGroupItem>
                        </ToggleGroup>
                      </Field>
                    )}
                  />
                </div>
              </FieldGroup>
            </FieldSet>
          </FieldGroup>
        </CardContent>
        <CardFooter className="justify-end gap-2 border-t">
          <Button type="button" variant="outline" onClick={() => form.reset()} disabled={!form.formState.isDirty}>
            Reset
          </Button>
          <Button type="submit" disabled={update.isPending || !form.formState.isDirty}>
            {update.isPending && <Spinner data-icon="inline-start" />}
            Save changes
          </Button>
        </CardFooter>
      </Card>
    </form>
  )
}
