"use client"

import * as React from "react"
import { Controller, useForm, useWatch } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Combobox,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
} from "@/components/ui/combobox"
import { Field, FieldContent, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import type { AccountMeFieldsFragment } from "@/gql/sdk"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { useSdkMutation } from "@/lib/graphql/hooks"

const TIMEZONES: string[] =
  typeof Intl.supportedValuesOf === "function" ? Intl.supportedValuesOf("timeZone") : ["UTC"]

const schema = z.object({
  name: z.string(),
  company: z.string(),
  email: z.email("Enter a valid email address"),
  timezone: z.string(),
  sendRate: z.string().regex(/^\d*$/, "Whole number of emails per second"),
  strictDelete: z.boolean(),
  currentPassword: z.string(),
})
type Values = z.infer<typeof schema>

export function ProfileCard({ me }: { me: AccountMeFieldsFragment }) {
  const form = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: {
      name: me.name ?? "",
      company: me.company ?? "",
      email: me.email,
      timezone: me.timezone ?? "",
      sendRate: me.sendRate != null ? String(me.sendRate) : "",
      strictDelete: me.strictDelete,
      currentPassword: "",
    },
  })
  const email = useWatch({ control: form.control, name: "email" })
  // Changing the sign-in email requires the current password (backend VALIDATION on `currentPassword`).
  const emailChanged = email.trim().toLowerCase() !== me.email.toLowerCase()
  const update = useSdkMutation("AccountUpdateProfile", {
    invalidate: ["AccountMe", "Me"],
    successMessage: "Profile saved",
    onError: (error) => {
      if (!(error instanceof GraphQLRequestError)) return
      for (const [field, message] of Object.entries(error.fieldErrors)) {
        if (field in form.getValues()) form.setError(field as keyof Values, { type: "server", message })
      }
    },
  })

  async function onSubmit(values: Values) {
    if (emailChanged && !values.currentPassword) {
      form.setError("currentPassword", { type: "manual", message: "Enter your current password to change your email." })
      return
    }
    await update.mutateAsync({
      input: {
        name: values.name || null,
        company: values.company || null,
        email: values.email,
        timezone: values.timezone || null,
        sendRate: values.sendRate ? Number(values.sendRate) : null,
        strictDelete: values.strictDelete,
        ...(emailChanged ? { currentPassword: values.currentPassword } : {}),
      },
    })
    form.reset({ ...values, currentPassword: "" })
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>Profile</CardTitle>
        <CardDescription>Your name, sign-in email and defaults.</CardDescription>
      </CardHeader>
      <form onSubmit={form.handleSubmit(onSubmit)} noValidate>
        <CardContent>
          <FieldGroup>
            <div className="grid gap-6 md:grid-cols-2">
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
              <Controller
                control={form.control}
                name="company"
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="company">Company</FieldLabel>
                    <Input id="company" autoComplete="organization" {...field} />
                  </Field>
                )}
              />
            </div>
            <Controller
              control={form.control}
              name="email"
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <FieldLabel htmlFor="email">Email</FieldLabel>
                  <Input id="email" type="email" aria-invalid={fieldState.invalid || undefined} {...field} />
                  <FieldDescription>Used to sign in and for password resets.</FieldDescription>
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            {emailChanged && (
              <Controller
                control={form.control}
                name="currentPassword"
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid || undefined}>
                    <FieldLabel htmlFor="current-password">Current password</FieldLabel>
                    <Input
                      id="current-password"
                      type="password"
                      autoComplete="current-password"
                      aria-invalid={fieldState.invalid || undefined}
                      {...field}
                    />
                    <FieldDescription>Required to change the email you sign in with.</FieldDescription>
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
            )}
            <div className="grid gap-6 md:grid-cols-2">
              <Controller
                control={form.control}
                name="timezone"
                render={({ field }) => (
                  <Field>
                    <FieldLabel htmlFor="timezone">Timezone</FieldLabel>
                    <Combobox
                      items={TIMEZONES}
                      value={field.value || null}
                      onValueChange={(value) => field.onChange(value ?? "")}
                    >
                      <ComboboxInput id="timezone" placeholder="Search timezones" />
                      <ComboboxContent>
                        <ComboboxEmpty>No timezone found.</ComboboxEmpty>
                        <ComboboxList>
                          {(item: string) => (
                            <ComboboxItem key={item} value={item}>
                              {item}
                            </ComboboxItem>
                          )}
                        </ComboboxList>
                      </ComboboxContent>
                    </Combobox>
                  </Field>
                )}
              />
              <Controller
                control={form.control}
                name="sendRate"
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid || undefined}>
                    <FieldLabel htmlFor="sendRate">Send rate</FieldLabel>
                    <Input
                      id="sendRate"
                      inputMode="numeric"
                      placeholder="Unlimited"
                      aria-invalid={fieldState.invalid || undefined}
                      {...field}
                    />
                    <FieldDescription>Emails per second. Leave empty for no limit.</FieldDescription>
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
            </div>
            <Controller
              control={form.control}
              name="strictDelete"
              render={({ field }) => (
                <Field orientation="horizontal">
                  <FieldContent>
                    <FieldLabel htmlFor="strictDelete">Strict delete</FieldLabel>
                    <FieldDescription>
                      Deleting a subscriber removes them from every list in the brand.
                    </FieldDescription>
                  </FieldContent>
                  <Switch id="strictDelete" checked={field.value} onCheckedChange={field.onChange} />
                </Field>
              )}
            />
          </FieldGroup>
        </CardContent>
        <CardFooter className="justify-end border-t">
          <Button type="submit" disabled={update.isPending || !form.formState.isDirty}>
            {update.isPending && <Spinner data-icon="inline-start" />}
            Save profile
          </Button>
        </CardFooter>
      </form>
    </Card>
  )
}
