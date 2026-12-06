"use client"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import * as React from "react"
import {
  MergeTagTextarea,
  useMergeTagOptions,
  type MergeTagOption,
} from "@/components/email-editor/merge-tag-picker"
import { useRouter } from "next/navigation"
import { Controller, useForm, useWatch, type Control } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { z } from "zod"
import { Trash2Icon, TriangleAlertIcon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldSet,
  FieldLegend,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import type { ListSettingsQuery } from "@/gql/sdk"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"

const optionalUrl = z.union([z.literal(""), z.url("Enter a full URL, including https://")])
const emailSettings = z.object({ enabled: z.boolean(), subject: z.string(), body: z.string() })

const schema = z.object({
  name: z.string().trim().min(1, "Name is required."),
  doubleOptIn: z.boolean(),
  subscribedUrl: optionalUrl,
  confirmUrl: optionalUrl,
  alreadySubscribedUrl: optionalUrl,
  unsubscribedUrl: optionalUrl,
  noConsentUrl: optionalUrl,
  reconsentSuccessUrl: optionalUrl,
  confirmationEmail: emailSettings,
  thankYouEmail: emailSettings,
  goodbyeEmail: emailSettings,
  unsubscribeFromAllLists: z.boolean(),
  unsubscribeConfirm: z.boolean(),
  gdprEnabled: z.boolean(),
  marketingPermission: z.string(),
  whatToExpect: z.string(),
})
type Values = z.infer<typeof schema>
type ListSettings = NonNullable<ListSettingsQuery["list"]>

const str = (v: string | null | undefined) => v ?? ""
function toValues(l: ListSettings): Values {
  const email = (e: ListSettings["thankYouEmail"]) => ({ enabled: e.enabled, subject: str(e.subject), body: str(e.body) })
  return {
    name: l.name,
    doubleOptIn: l.doubleOptIn,
    subscribedUrl: str(l.subscribedUrl),
    confirmUrl: str(l.confirmUrl),
    alreadySubscribedUrl: str(l.alreadySubscribedUrl),
    unsubscribedUrl: str(l.unsubscribedUrl),
    noConsentUrl: str(l.noConsentUrl),
    reconsentSuccessUrl: str(l.reconsentSuccessUrl),
    confirmationEmail: email(l.confirmationEmail),
    thankYouEmail: email(l.thankYouEmail),
    goodbyeEmail: email(l.goodbyeEmail),
    unsubscribeFromAllLists: l.unsubscribeFromAllLists,
    unsubscribeConfirm: l.unsubscribeConfirm,
    gdprEnabled: l.gdprEnabled,
    marketingPermission: str(l.marketingPermission),
    whatToExpect: str(l.whatToExpect),
  }
}
const nullable = (v: string) => (v.trim() ? v.trim() : null)

type BoolKey = "doubleOptIn" | "unsubscribeFromAllLists" | "unsubscribeConfirm" | "gdprEnabled"
type UrlKey =
  | "subscribedUrl"
  | "confirmUrl"
  | "alreadySubscribedUrl"
  | "unsubscribedUrl"
  | "noConsentUrl"
  | "reconsentSuccessUrl"
type EmailKey = "confirmationEmail" | "thankYouEmail" | "goodbyeEmail"

function SwitchField({
  control,
  name,
  label,
  description,
}: {
  control: Control<Values>
  name: BoolKey
  label: string
  description: string
}) {
  return (
    <Controller
      control={control}
      name={name}
      render={({ field }) => (
        <Field orientation="horizontal">
          <FieldContent>
            <FieldLabel htmlFor={`ls-${name}`}>{label}</FieldLabel>
            <FieldDescription>{description}</FieldDescription>
          </FieldContent>
          <Switch id={`ls-${name}`} checked={field.value} onCheckedChange={field.onChange} />
        </Field>
      )}
    />
  )
}

function UrlField({ control, name, label, description }: { control: Control<Values>; name: UrlKey; label: string; description: string }) {
  return (
    <Controller
      control={control}
      name={name}
      render={({ field, fieldState }) => (
        <Field data-invalid={fieldState.invalid || undefined}>
          <FieldLabel htmlFor={`ls-${name}`}>{label}</FieldLabel>
          <Input id={`ls-${name}`} type="url" placeholder="https://" aria-invalid={fieldState.invalid} {...field} />
          {fieldState.error ? <FieldError errors={[fieldState.error]} /> : <FieldDescription>{description}</FieldDescription>}
        </Field>
      )}
    />
  )
}

function EmailSettingsFields({
  control,
  name,
  legend,
  description,
  enabledLabel,
  watchEnabled,
  tags,
}: {
  tags: MergeTagOption[]
  control: Control<Values>
  name: EmailKey
  legend: string
  description: string
  enabledLabel?: string
  watchEnabled: boolean
}) {
  return (
    <FieldSet>
      <FieldLegend>{legend}</FieldLegend>
      <FieldDescription>{description}</FieldDescription>
      <FieldGroup>
        {enabledLabel && (
          <Controller
            control={control}
            name={`${name}.enabled`}
            render={({ field }) => (
              <Field orientation="horizontal">
                <Switch id={`ls-${name}-enabled`} checked={field.value} onCheckedChange={field.onChange} />
                <FieldLabel htmlFor={`ls-${name}-enabled`} className="font-normal">
                  {enabledLabel}
                </FieldLabel>
              </Field>
            )}
          />
        )}
        {(watchEnabled || !enabledLabel) && (
          <>
            <Controller
              control={control}
              name={`${name}.subject`}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <FieldLabel htmlFor={`ls-${name}-subject`}>Subject</FieldLabel>
                  <Input id={`ls-${name}-subject`} aria-invalid={fieldState.invalid || undefined} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <Controller
              control={control}
              name={`${name}.body`}
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <FieldLabel htmlFor={`ls-${name}-body`}>Message (HTML)</FieldLabel>
                  <MergeTagTextarea
                    id={`ls-${name}-body`}
                    rows={6}
                    className="font-mono text-xs"
                    name={field.name}
                    value={field.value ?? ""}
                    onValueChange={field.onChange}
                    onBlur={field.onBlur}
                    tags={tags}
                    aria-invalid={fieldState.invalid || undefined}
                  />
                  <FieldDescription>Insert personalization (Liquid) tags with Personalize.</FieldDescription>
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
          </>
        )}
      </FieldGroup>
    </FieldSet>
  )
}

function SettingsForm({ brandId, list }: { brandId: string; list: ListSettings }) {
  const tags = useMergeTagOptions(brandId, list.id)
  const router = useRouter()
  const [confirmDelete, setConfirmDelete] = React.useState(false)
  const form = useForm<Values>({ resolver: zodResolver(schema), defaultValues: toValues(list) })
  const { control } = form
  const doubleOptIn = useWatch({ control, name: "doubleOptIn" })
  const thankYou = useWatch({ control, name: "thankYouEmail.enabled" })
  const goodbye = useWatch({ control, name: "goodbyeEmail.enabled" })
  const gdpr = useWatch({ control, name: "gdprEnabled" })

  const update = useSdkMutation("ListsUpdate", {
    invalidate: ["ListSettings", "ListDetail", "ListsIndex", "ShellBrands"],
    successMessage: "List settings saved",
    onSuccess: () => form.reset(form.getValues()),
    // VALIDATION errors name fields like `confirmationEmail.body`; show them inline.
    onError: (error) => {
      if (!(error instanceof GraphQLRequestError)) return
      for (const [field, message] of Object.entries(error.fieldErrors)) {
        form.setError(field as Parameters<typeof form.setError>[0], { type: "server", message })
      }
    },
  })
  const remove = useSdkMutation("ListsDelete", {
    invalidate: ["ListsIndex", "ShellBrands"],
    successMessage: "List deleted",
    onSuccess: () => router.push(brandHref(brandId, "lists")),
  })

  function submit(v: Values) {
    const email = (e: Values["thankYouEmail"]) => ({ enabled: e.enabled, subject: nullable(e.subject), body: nullable(e.body) })
    update.mutate({
      id: list.id,
      input: {
        name: v.name.trim(),
        doubleOptIn: v.doubleOptIn,
        subscribedUrl: nullable(v.subscribedUrl),
        confirmUrl: nullable(v.confirmUrl),
        alreadySubscribedUrl: nullable(v.alreadySubscribedUrl),
        unsubscribedUrl: nullable(v.unsubscribedUrl),
        noConsentUrl: nullable(v.noConsentUrl),
        reconsentSuccessUrl: nullable(v.reconsentSuccessUrl),
        confirmationEmail: email(v.confirmationEmail),
        thankYouEmail: email(v.thankYouEmail),
        goodbyeEmail: email(v.goodbyeEmail),
        unsubscribeFromAllLists: v.unsubscribeFromAllLists,
        unsubscribeConfirm: v.unsubscribeConfirm,
        gdprEnabled: v.gdprEnabled,
        marketingPermission: nullable(v.marketingPermission),
        whatToExpect: nullable(v.whatToExpect),
      },
    })
  }

  return (
    <form onSubmit={form.handleSubmit(submit)} className="flex flex-col gap-6">
      <Card>
        <CardHeader>
          <CardTitle>General</CardTitle>
          <CardDescription>How people join this list.</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <Controller
              control={control}
              name="name"
              render={({ field, fieldState }) => (
                <Field data-invalid={fieldState.invalid || undefined}>
                  <FieldLabel htmlFor="ls-name">List name</FieldLabel>
                  <Input id="ls-name" aria-invalid={fieldState.invalid} {...field} />
                  <FieldError errors={[fieldState.error]} />
                </Field>
              )}
            />
            <SwitchField
              control={control}
              name="doubleOptIn"
              label="Double opt-in"
              description="Send a confirmation email and only subscribe after the link is clicked."
            />
            {doubleOptIn && list.confirmationEmail.missingConfirmationLink && (
              <Alert variant="destructive">
                <TriangleAlertIcon />
                <AlertTitle>Confirmation link missing</AlertTitle>
                <AlertDescription>
                  The custom confirmation email has no <code className="font-mono">{"{{ links.confirm }}"}</code> tag, so
                  new subscribers can&apos;t confirm. Insert “Confirmation link” from Personalize.
                </AlertDescription>
              </Alert>
            )}
            {doubleOptIn && (
              <EmailSettingsFields
                tags={tags}
                control={control}
                name="confirmationEmail"
                legend="Confirmation email"
                description="Sent to new signups. It must contain the Confirmation link tag ({{ links.confirm }}) from Personalize → Links."
                watchEnabled
              />
            )}
          </FieldGroup>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Redirects</CardTitle>
          <CardDescription>Optional pages to send people to. Leave empty to use Mailer&apos;s built-in pages.</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup className="grid gap-6 md:grid-cols-2">
            <UrlField control={control} name="subscribedUrl" label="After subscribing" description="Single opt-in success." />
            <UrlField control={control} name="confirmUrl" label="After confirming" description="Double opt-in success." />
            <UrlField control={control} name="alreadySubscribedUrl" label="Already subscribed" description="When the email is already on the list." />
            <UrlField control={control} name="unsubscribedUrl" label="After unsubscribing" description="Shown once someone leaves." />
            <UrlField control={control} name="noConsentUrl" label="No GDPR consent" description="When consent wasn't given." />
            <UrlField control={control} name="reconsentSuccessUrl" label="After re-consent" description="GDPR re-permission success." />
          </FieldGroup>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Automatic emails</CardTitle>
          <CardDescription>Welcome and goodbye messages.</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <EmailSettingsFields
              tags={tags}
              control={control}
              name="thankYouEmail"
              legend="Thank-you email"
              description="Sent right after someone subscribes."
              enabledLabel="Send a thank-you email"
              watchEnabled={thankYou}
            />
            <EmailSettingsFields
              tags={tags}
              control={control}
              name="goodbyeEmail"
              legend="Goodbye email"
              description="Sent after someone unsubscribes."
              enabledLabel="Send a goodbye email"
              watchEnabled={goodbye}
            />
          </FieldGroup>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Unsubscribing & privacy</CardTitle>
          <CardDescription>Control how people leave and what consent is collected.</CardDescription>
        </CardHeader>
        <CardContent>
          <FieldGroup>
            <SwitchField
              control={control}
              name="unsubscribeConfirm"
              label="Ask before unsubscribing"
              description="Show a confirmation button instead of unsubscribing on the first click."
            />
            <SwitchField
              control={control}
              name="unsubscribeFromAllLists"
              label="Unsubscribe from all lists"
              description="Leaving this list also removes the address from every list in the brand."
            />
            <SwitchField
              control={control}
              name="gdprEnabled"
              label="GDPR fields on the signup form"
              description="Show a marketing permission checkbox and an explanation of what to expect."
            />
            {gdpr && (
              <>
                <Controller
                  control={control}
                  name="marketingPermission"
                  render={({ field }) => (
                    <Field>
                      <FieldLabel htmlFor="ls-permission">Marketing permission text</FieldLabel>
                      <Textarea id="ls-permission" rows={3} {...field} />
                    </Field>
                  )}
                />
                <Controller
                  control={control}
                  name="whatToExpect"
                  render={({ field }) => (
                    <Field>
                      <FieldLabel htmlFor="ls-expect">What to expect</FieldLabel>
                      <Textarea id="ls-expect" rows={3} {...field} />
                    </Field>
                  )}
                />
              </>
            )}
          </FieldGroup>
        </CardContent>
        <CardFooter className="justify-end gap-2">
          <Button type="button" variant="outline" disabled={!form.formState.isDirty} onClick={() => form.reset()}>
            Discard
          </Button>
          <Button type="submit" disabled={update.isPending || !form.formState.isDirty}>
            {update.isPending && <Spinner data-icon="inline-start" />}
            Save settings
          </Button>
        </CardFooter>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Delete list</CardTitle>
          <CardDescription>
            Permanently delete this list with all subscribers, segments and autoresponders. This can&apos;t be undone.
          </CardDescription>
        </CardHeader>
        <CardFooter>
          <Button type="button" variant="destructive" onClick={() => setConfirmDelete(true)}>
            <Trash2Icon data-icon="inline-start" />
            Delete list
          </Button>
        </CardFooter>
      </Card>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={`Delete “${list.name}”?`}
        description="All subscribers, segments and autoresponders of this list are deleted permanently."
        confirmLabel="Delete list"
        onConfirm={() => remove.mutateAsync({ id: list.id })}
      />
    </form>
  )
}

export function ListSettingsTab({ brandId, listId }: { brandId: string; listId: string }) {
  const { data, isPending } = useSdkQuery("ListSettings", { id: listId })
  if (isPending || !data?.list) {
    return (
      <div className="flex flex-col gap-6">
        <Skeleton className="h-64 rounded-xl" />
        <Skeleton className="h-64 rounded-xl" />
      </div>
    )
  }
  return <SettingsForm key={data.list.id} brandId={brandId} list={data.list} />
}
