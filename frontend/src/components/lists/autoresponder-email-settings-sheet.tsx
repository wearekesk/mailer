"use client"

import * as React from "react"
import { PaperclipIcon, Trash2Icon, UploadIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSeparator,
  FieldSet,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from "@/components/ui/item"
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import type { AutorespondersEmailQuery, SchemaDelayUnit } from "@/gql/sdk"
import { formatBytes } from "@/lib/format"
import { useSdkMutation } from "@/lib/graphql/hooks"
import { DELAY_UNITS, delayLabel } from "./autoresponder-utils"

export type AresEmail = NonNullable<AutorespondersEmailQuery["autoresponderEmail"]>

interface Draft {
  fromName: string
  fromEmail: string
  replyTo: string
  delayAmount: string
  delayUnit: SchemaDelayUnit
  timezone: string
  trackOpens: boolean
  trackClicks: boolean
  segmentIds: string[]
  excludedSegmentIds: string[]
}

function toDraft(e: AresEmail): Draft {
  return {
    fromName: e.fromName ?? "",
    fromEmail: e.fromEmail ?? "",
    replyTo: e.replyTo ?? "",
    delayAmount: String(e.delayAmount),
    delayUnit: e.delayUnit,
    timezone: e.timezone ?? "",
    trackOpens: e.trackOpens,
    trackClicks: e.trackClicks,
    segmentIds: e.segments.nodes.map((s) => s.id),
    excludedSegmentIds: e.excludedSegments.nodes.map((s) => s.id),
  }
}

function toggle(ids: string[], id: string, on: boolean) {
  return on ? [...new Set([...ids, id])] : ids.filter((x) => x !== id)
}

function SettingsBody({ email, onDone }: { email: AresEmail; onDone: () => void }) {
  const [draft, setDraft] = React.useState<Draft>(() => toDraft(email))
  const fileRef = React.useRef<HTMLInputElement>(null)
  const brand = email.autoresponder.list.brand
  const segments = email.autoresponder.list.segments.nodes
  const set = <K extends keyof Draft>(key: K, value: Draft[K]) => setDraft((d) => ({ ...d, [key]: value }))

  const update = useSdkMutation("AutorespondersUpdateEmail", {
    invalidate: ["AutorespondersEmail", "AutorespondersForList"],
    successMessage: "Email settings saved",
    onSuccess: onDone,
  })
  const upload = useSdkMutation("AutorespondersUploadAttachment", {
    invalidate: ["AutorespondersEmail"],
    successMessage: "Attachment uploaded",
    onSettled: () => {
      if (fileRef.current) fileRef.current.value = ""
    },
  })
  const removeAttachment = useSdkMutation("AutorespondersDeleteAttachment", {
    invalidate: ["AutorespondersEmail"],
    successMessage: "Attachment removed",
  })

  const delay = Math.max(0, Number.parseInt(draft.delayAmount, 10) || 0)
  const unitItems = DELAY_UNITS.map((u) => ({ label: u.label, value: u.value }))

  function save() {
    update.mutate({
      id: email.id,
      input: {
        subject: email.subject,
        fromName: draft.fromName.trim() || null,
        fromEmail: draft.fromEmail.trim() || null,
        replyTo: draft.replyTo.trim() || null,
        delayAmount: delay,
        delayUnit: draft.delayUnit,
        timezone: draft.timezone.trim() || null,
        trackOpens: draft.trackOpens,
        trackClicks: draft.trackClicks,
        segmentIds: draft.segmentIds,
        excludedSegmentIds: draft.excludedSegmentIds,
      },
    })
  }

  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto px-4">
        <FieldGroup>
          <FieldSet>
            <FieldLegend>Sender</FieldLegend>
            <FieldGroup>
              <Field>
                <FieldLabel htmlFor="ares-from-name">From name</FieldLabel>
                <Input
                  id="ares-from-name"
                  placeholder={brand.fromName ?? ""}
                  value={draft.fromName}
                  onChange={(e) => set("fromName", e.target.value)}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor="ares-from-email">From email</FieldLabel>
                <Input
                  id="ares-from-email"
                  type="email"
                  placeholder={brand.fromEmail ?? ""}
                  value={draft.fromEmail}
                  onChange={(e) => set("fromEmail", e.target.value)}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor="ares-reply-to">Reply-to</FieldLabel>
                <Input
                  id="ares-reply-to"
                  type="email"
                  placeholder={brand.replyTo ?? ""}
                  value={draft.replyTo}
                  onChange={(e) => set("replyTo", e.target.value)}
                />
                <FieldDescription>Leave empty to use the brand defaults.</FieldDescription>
              </Field>
            </FieldGroup>
          </FieldSet>
          <FieldSeparator />
          <FieldSet>
            <FieldLegend>Timing</FieldLegend>
            <FieldGroup>
              <Field>
                <FieldLabel htmlFor="ares-delay">Delay</FieldLabel>
                <div className="flex gap-2">
                  <Input
                    id="ares-delay"
                    type="number"
                    min={0}
                    className="w-24"
                    value={draft.delayAmount}
                    onChange={(e) => set("delayAmount", e.target.value)}
                  />
                  <Select items={unitItems} value={draft.delayUnit} onValueChange={(v) => v && set("delayUnit", v as SchemaDelayUnit)}>
                    <SelectTrigger className="flex-1" aria-label="Delay unit">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectGroup>
                        {unitItems.map((i) => (
                          <SelectItem key={i.value} value={i.value}>
                            {i.label}
                          </SelectItem>
                        ))}
                      </SelectGroup>
                    </SelectContent>
                  </Select>
                </div>
                <FieldDescription>{delayLabel(delay, draft.delayUnit, email.autoresponder.type)}</FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor="ares-tz">Timezone</FieldLabel>
                <Input
                  id="ares-tz"
                  placeholder="e.g. Europe/Berlin"
                  value={draft.timezone}
                  onChange={(e) => set("timezone", e.target.value)}
                />
              </Field>
            </FieldGroup>
          </FieldSet>
          <FieldSeparator />
          <FieldSet>
            <FieldLegend>Tracking</FieldLegend>
            <FieldGroup>
              <Field orientation="horizontal">
                <FieldContent>
                  <FieldLabel htmlFor="ares-opens">Track opens</FieldLabel>
                  {email.format === "PLAIN" && (
                    <FieldDescription>Text-only emails can&apos;t track opens (there is no pixel).</FieldDescription>
                  )}
                </FieldContent>
                <Switch
                  id="ares-opens"
                  checked={email.format === "PLAIN" ? false : draft.trackOpens}
                  disabled={email.format === "PLAIN"}
                  onCheckedChange={(v) => set("trackOpens", v)}
                />
              </Field>
              <Field orientation="horizontal">
                <FieldContent>
                  <FieldLabel htmlFor="ares-clicks">Track clicks</FieldLabel>
                </FieldContent>
                <Switch id="ares-clicks" checked={draft.trackClicks} onCheckedChange={(v) => set("trackClicks", v)} />
              </Field>
            </FieldGroup>
          </FieldSet>
          {segments.length > 0 && (
            <>
              <FieldSeparator />
              <FieldSet>
                <FieldLegend variant="label">Only send to segments</FieldLegend>
                <FieldDescription>Leave all unchecked to send to the whole list.</FieldDescription>
                <FieldGroup className="gap-3">
                  {segments.map((s) => (
                    <Field key={s.id} orientation="horizontal">
                      <Checkbox
                        id={`ares-seg-${s.id}`}
                        checked={draft.segmentIds.includes(s.id)}
                        onCheckedChange={(v) => set("segmentIds", toggle(draft.segmentIds, s.id, !!v))}
                      />
                      <FieldLabel htmlFor={`ares-seg-${s.id}`} className="font-normal">
                        {s.name}
                      </FieldLabel>
                    </Field>
                  ))}
                </FieldGroup>
              </FieldSet>
              <FieldSet>
                <FieldLegend variant="label">Exclude segments</FieldLegend>
                <FieldGroup className="gap-3">
                  {segments.map((s) => (
                    <Field key={s.id} orientation="horizontal">
                      <Checkbox
                        id={`ares-exseg-${s.id}`}
                        checked={draft.excludedSegmentIds.includes(s.id)}
                        onCheckedChange={(v) => set("excludedSegmentIds", toggle(draft.excludedSegmentIds, s.id, !!v))}
                      />
                      <FieldLabel htmlFor={`ares-exseg-${s.id}`} className="font-normal">
                        {s.name}
                      </FieldLabel>
                    </Field>
                  ))}
                </FieldGroup>
              </FieldSet>
            </>
          )}
          <FieldSeparator />
          <FieldSet>
            <FieldLegend>Attachments</FieldLegend>
            {email.attachments.length > 0 && (
              <ItemGroup className="gap-2">
                {email.attachments.map((a) => (
                  <Item key={a.filename} variant="outline" size="sm">
                    <ItemMedia variant="icon">
                      <PaperclipIcon />
                    </ItemMedia>
                    <ItemContent>
                      <ItemTitle className="truncate">
                        <a href={a.url} target="_blank" rel="noreferrer" className="hover:underline">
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
                        disabled={removeAttachment.isPending}
                        onClick={() => removeAttachment.mutate({ id: email.id, filename: a.filename })}
                      >
                        <Trash2Icon />
                      </Button>
                    </ItemActions>
                  </Item>
                ))}
              </ItemGroup>
            )}
            <Field>
              <FieldLabel htmlFor="ares-attachment" className="sr-only">
                Upload attachment
              </FieldLabel>
              <Input
                ref={fileRef}
                id="ares-attachment"
                type="file"
                disabled={upload.isPending}
                onChange={(e) => {
                  const file = e.target.files?.[0]
                  if (file) upload.mutate({ id: email.id, file })
                }}
              />
              <FieldDescription>
                {upload.isPending ? (
                  <span className="inline-flex items-center gap-1.5">
                    <Spinner /> Uploading…
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1.5">
                    <UploadIcon className="size-3.5" /> Up to 5 MB per file.
                  </span>
                )}
              </FieldDescription>
            </Field>
          </FieldSet>
        </FieldGroup>
      </div>
      <SheetFooter>
        <Button onClick={save} disabled={update.isPending}>
          {update.isPending && <Spinner data-icon="inline-start" />}
          Save settings
        </Button>
      </SheetFooter>
    </>
  )
}

export function AutoresponderEmailSettingsSheet({
  email,
  open,
  onOpenChange,
}: {
  email: AresEmail
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="w-full gap-0 sm:max-w-md">
        <SheetHeader>
          <SheetTitle>Email settings</SheetTitle>
          <SheetDescription>Sender, timing, targeting and attachments.</SheetDescription>
        </SheetHeader>
        {open && <SettingsBody key={email.id} email={email} onDone={() => onOpenChange(false)} />}
      </SheetContent>
    </Sheet>
  )
}
