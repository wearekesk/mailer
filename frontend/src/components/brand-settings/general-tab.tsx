"use client"

import { zodResolver } from "@hookform/resolvers/zod"
import { Controller, useForm, type Control } from "react-hook-form"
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
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import type { BrandSettingsFieldsFragment } from "@/gql/sdk"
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
  recaptchaSiteKey: z.string(),
  recaptchaSecretKey: z.string(),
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
      recaptchaSiteKey: brand.recaptchaSiteKey ?? "",
      recaptchaSecretKey: "",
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
        recaptchaSiteKey: nullable(v.recaptchaSiteKey),
        ...(v.recaptchaSecretKey ? { recaptchaSecretKey: v.recaptchaSecretKey } : {}),
        customDomain: nullable(v.customDomain),
        customDomainProtocol: v.customDomainProtocol,
        customDomainEnabled: v.customDomainEnabled,
      }),
    })
  )

  const c = form.control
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
              <FieldDescription>Google reCAPTCHA v2 keys for hosted subscribe forms.</FieldDescription>
              <FieldGroup className="grid gap-4 md:grid-cols-2">
                <TextField control={c} name="recaptchaSiteKey" label="Site key" />
                <TextField
                  control={c}
                  name="recaptchaSecretKey"
                  label="Secret key"
                  type="password"
                  placeholder={brand.recaptchaSecretSet ? "•••••••• (unchanged)" : ""}
                  description={brand.recaptchaSecretSet ? "Leave blank to keep the stored secret." : undefined}
                />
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
