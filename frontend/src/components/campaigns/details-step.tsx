"use client"

import * as React from "react"
import { Controller, useForm } from "react-hook-form"
import { zodResolver } from "@hookform/resolvers/zod"
import { ArrowRightIcon, PaperclipIcon, Trash2Icon, UploadIcon } from "lucide-react"
import { z } from "zod"

import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldSeparator,
  FieldSet,
  FieldLegend,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemMedia,
  ItemTitle,
} from "@/components/ui/item"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { MergeTagInput, PERSONALIZE_HINT, useMergeTagOptions } from "@/components/email-editor/merge-tag-picker"
import { formatBytes } from "@/lib/format"
import { useSdkMutation } from "@/lib/graphql/hooks"
import type { EditableCampaign } from "./types"

const schema = z.object({
  title: z.string().trim().min(1, "Campaign name is required."),
  subject: z.string().trim().min(1, "Subject line is required."),
  fromName: z.string().trim().min(1, "Sender name is required."),
  fromEmail: z.email("Enter a valid email address."),
  replyTo: z.email("Enter a valid email address."),
  label: z.string(),
  queryString: z.string(),
  trackOpens: z.boolean(),
  trackClicks: z.boolean(),
})

type FormValues = z.infer<typeof schema>

function Attachments({ campaign }: { campaign: EditableCampaign }) {
  const inputRef = React.useRef<HTMLInputElement>(null)
  const upload = useSdkMutation("CampaignUploadAttachment", {
    invalidate: ["CampaignEdit"],
    successMessage: "Attachment uploaded",
  })
  const remove = useSdkMutation("CampaignDeleteAttachment", {
    invalidate: ["CampaignEdit"],
    successMessage: "Attachment removed",
  })
  return (
    <Card>
      <CardHeader>
        <CardTitle>Attachments</CardTitle>
        <CardDescription>Files sent with every email. Keep them small — 5 MB max each.</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {campaign.attachments.length > 0 && (
          <ItemGroup className="gap-2">
            {campaign.attachments.map((a) => (
              <Item key={a.filename} variant="outline" size="sm">
                <ItemMedia variant="icon">
                  <PaperclipIcon />
                </ItemMedia>
                <ItemContent>
                  <ItemTitle>
                    <a href={a.url} className="truncate hover:underline" target="_blank" rel="noreferrer">
                      {a.filename}
                    </a>
                  </ItemTitle>
                  <ItemDescription>{formatBytes(a.size)}</ItemDescription>
                </ItemContent>
                <ItemActions>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={`Remove ${a.filename}`}
                    disabled={remove.isPending}
                    onClick={() => remove.mutate({ id: campaign.id, filename: a.filename })}
                  >
                    <Trash2Icon />
                  </Button>
                </ItemActions>
              </Item>
            ))}
          </ItemGroup>
        )}
        <input
          ref={inputRef}
          type="file"
          className="sr-only"
          aria-label="Attachment file"
          onChange={(e) => {
            const file = e.target.files?.[0]
            if (file) upload.mutate({ id: campaign.id, file })
            e.target.value = ""
          }}
        />
        <div>
          <Button variant="outline" onClick={() => inputRef.current?.click()} disabled={upload.isPending}>
            {upload.isPending ? <Spinner data-icon="inline-start" /> : <UploadIcon data-icon="inline-start" />}
            Add attachment
          </Button>
        </div>
      </CardContent>
    </Card>
  )
}

export function DetailsStep({ campaign, onNext }: { campaign: EditableCampaign; onNext: () => void }) {
  const tags = useMergeTagOptions(campaign.brand.id, campaign.audience.lists.nodes[0]?.id)
  const form = useForm<FormValues>({
    resolver: zodResolver(schema),
    defaultValues: {
      title: campaign.title,
      subject: campaign.subject,
      fromName: campaign.fromName,
      fromEmail: campaign.fromEmail,
      replyTo: campaign.replyTo,
      label: campaign.label ?? "",
      queryString: campaign.queryString ?? "",
      trackOpens: campaign.trackOpens,
      trackClicks: campaign.trackClicks,
    },
  })
  const update = useSdkMutation("CampaignUpdate", {
    invalidate: ["CampaignEdit", "CampaignList"],
    successMessage: "Details saved",
  })

  async function save(values: FormValues, next: boolean) {
    await update.mutateAsync({
      id: campaign.id,
      input: {
        ...values,
        label: values.label.trim() || null,
        queryString: values.queryString.trim() || null,
      },
    })
    form.reset(values)
    if (next) onNext()
  }

  const text = (
    name: "title" | "subject" | "fromName" | "fromEmail" | "replyTo" | "label" | "queryString",
    label: string,
    opts?: { type?: string; description?: string; placeholder?: string }
  ) => (
    <Controller
      name={name}
      control={form.control}
      render={({ field, fieldState }) => (
        <Field data-invalid={fieldState.invalid || undefined}>
          <FieldLabel htmlFor={`details-${name}`}>{label}</FieldLabel>
          <Input
            id={`details-${name}`}
            type={opts?.type ?? "text"}
            placeholder={opts?.placeholder}
            aria-invalid={fieldState.invalid || undefined}
            {...field}
          />
          {opts?.description && <FieldDescription>{opts.description}</FieldDescription>}
          <FieldError errors={[fieldState.error]} />
        </Field>
      )}
    />
  )

  const toggle = (
    name: "trackOpens" | "trackClicks",
    label: string,
    description: string,
    unavailable?: string
  ) => (
    <Controller
      name={name}
      control={form.control}
      render={({ field }) => (
        <Field orientation="horizontal" data-disabled={unavailable ? true : undefined}>
          <FieldContent>
            <FieldLabel htmlFor={`details-${name}`}>{label}</FieldLabel>
            <FieldDescription>{unavailable ?? description}</FieldDescription>
          </FieldContent>
          <Switch
            id={`details-${name}`}
            checked={unavailable ? false : field.value}
            disabled={!!unavailable}
            onCheckedChange={field.onChange}
          />
        </Field>
      )}
    />
  )

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-6 p-4 md:p-6 lg:p-8">
      <form onSubmit={form.handleSubmit((v) => save(v, true))}>
        <Card>
          <CardHeader>
            <CardTitle>Details</CardTitle>
            <CardDescription>Sender, subject and tracking for this campaign.</CardDescription>
          </CardHeader>
          <CardContent>
            <FieldGroup>
              {text("title", "Campaign name", { description: "Internal only." })}
              <Controller
                name="subject"
                control={form.control}
                render={({ field, fieldState }) => (
                  <Field data-invalid={fieldState.invalid || undefined}>
                    <FieldLabel htmlFor="details-subject">Subject line</FieldLabel>
                    <MergeTagInput
                      id="details-subject"
                      ref={field.ref}
                      name={field.name}
                      value={field.value}
                      onValueChange={field.onChange}
                      onBlur={field.onBlur}
                      tags={tags}
                      placeholder="Our biggest update of the year"
                      aria-invalid={fieldState.invalid || undefined}
                    />
                    <FieldDescription>{PERSONALIZE_HINT}</FieldDescription>
                    <FieldError errors={[fieldState.error]} />
                  </Field>
                )}
              />
              <div className="grid gap-4 md:grid-cols-2">
                {text("fromName", "From name")}
                {text("fromEmail", "From email", { type: "email" })}
              </div>
              {text("replyTo", "Reply-to", { type: "email" })}
              <div className="grid gap-4 md:grid-cols-2">
                {text("label", "Label", { placeholder: "e.g. Newsletter", description: "Optional, for grouping." })}
                {text("queryString", "Link query string", {
                  placeholder: "utm_source=mailer&utm_medium=email",
                  description: "Appended to every link.",
                })}
              </div>
              <FieldSeparator />
              <FieldSet>
                <FieldLegend variant="label">Tracking</FieldLegend>
                <FieldGroup>
                  {toggle(
                    "trackOpens",
                    "Track opens",
                    "Adds an invisible pixel to measure opens.",
                    campaign.format === "PLAIN" ? "Text-only emails can't track opens (there is no pixel)." : undefined
                  )}
                  {toggle("trackClicks", "Track clicks", "Rewrites links to count clicks per URL.")}
                </FieldGroup>
              </FieldSet>
            </FieldGroup>
          </CardContent>
          <CardFooter className="justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              disabled={update.isPending}
              onClick={form.handleSubmit((v) => save(v, false))}
            >
              Save
            </Button>
            <Button type="submit" disabled={update.isPending}>
              {update.isPending && <Spinner data-icon="inline-start" />}
              Save and continue
              <ArrowRightIcon data-icon="inline-end" />
            </Button>
          </CardFooter>
        </Card>
      </form>
      <Attachments campaign={campaign} />
    </div>
  )
}
