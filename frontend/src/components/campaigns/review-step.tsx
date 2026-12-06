"use client"

import { useAccess } from "@/components/shell/me-context"
import * as React from "react"
import { useRouter } from "next/navigation"
import {
  CalendarClockIcon,
  CalendarIcon,
  CircleAlertIcon,
  TriangleAlertIcon,
  CircleCheckIcon,
  CircleXIcon,
  LinkIcon,
  MailIcon,
  RefreshCwIcon,
  SendIcon,
} from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Calendar } from "@/components/ui/calendar"
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Combobox,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
} from "@/components/ui/combobox"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Item, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle } from "@/components/ui/item"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Separator } from "@/components/ui/separator"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { formatCount, formatDate, formatDateTime } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { allTimeZones, browserTimeZone, utcToZoned, zonedToUtcIso } from "./timezone"
import { audienceFromCampaign, type EditableCampaign } from "./types"

function SummaryRow({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="grid grid-cols-[8rem_1fr] gap-3 text-sm">
      <span className="text-muted-foreground">{label}</span>
      <span className="min-w-0 truncate">{children}</span>
    </div>
  )
}

function TestSendDialog({ campaign, brandId }: { campaign: EditableCampaign; brandId: string }) {
  const [open, setOpen] = React.useState(false)
  const [value, setValue] = React.useState("")
  const recipients = value
    .split(/[,\s]+/)
    .map((v) => v.trim())
    .filter(Boolean)
  const invalid = recipients.some((r) => !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(r)) || recipients.length > 5
  const send = useSdkMutation("SendTestEmail", {
    successMessage: "Test email sent",
    onSuccess: () => setOpen(false),
  })
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant="outline" />}>
        <MailIcon data-icon="inline-start" />
        Send a test
      </DialogTrigger>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Send a test email</DialogTitle>
          <DialogDescription>Personalization tags are filled with sample data.</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field data-invalid={(invalid && value.length > 0) || undefined}>
            <FieldLabel htmlFor="test-recipients">Recipients</FieldLabel>
            <Input
              id="test-recipients"
              placeholder="you@example.com, teammate@example.com"
              value={value}
              aria-invalid={(invalid && value.length > 0) || undefined}
              onChange={(e) => setValue(e.target.value)}
            />
            <FieldDescription>Up to 5 addresses, separated by commas.</FieldDescription>
            {invalid && value.length > 0 && <FieldError>Check the email addresses (max 5).</FieldError>}
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button variant="outline" onClick={() => setOpen(false)}>
            Cancel
          </Button>
          <Button
            disabled={!recipients.length || invalid || send.isPending || !campaign.html}
            onClick={() =>
              send.mutate({
                input: {
                  brandId,
                  recipients,
                  subject: campaign.subject,
                  html: campaign.html ?? "",
                  plainText: campaign.plainText,
                  campaignId: campaign.id,
                  fromName: campaign.fromName,
                  fromEmail: campaign.fromEmail,
                  replyTo: campaign.replyTo,
                  listId: campaign.audience.lists.nodes[0]?.id,
                },
              })
            }
          >
            {send.isPending ? <Spinner data-icon="inline-start" /> : <SendIcon data-icon="inline-start" />}
            Send test
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function LinkCheckCard({ campaign }: { campaign: EditableCampaign }) {
  const check = useSdkQuery("CampaignLinkCheck", { id: campaign.id }, { enabled: !!campaign.html, staleTime: 60_000 })
  const dismiss = useSdkMutation("CampaignDismissLinkChecks", {
    invalidate: ["CampaignEdit"],
    successMessage: "Link warnings dismissed",
  })
  const links = check.data?.checkCampaignLinks ?? []
  const broken = links.filter((l) => l.state !== "OK")
  return (
    <Card>
      <CardHeader>
        <CardTitle>Links</CardTitle>
        <CardDescription>Every link in the email is checked before sending.</CardDescription>
        <CardAction>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Re-check links"
            onClick={() => check.refetch()}
            disabled={check.isFetching}
          >
            {check.isFetching ? <Spinner /> : <RefreshCwIcon />}
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {check.isPending && campaign.html ? (
          <Skeleton className="h-16" />
        ) : !links.length ? (
          <p className="text-sm text-muted-foreground">No links found in this email.</p>
        ) : broken.length === 0 ? (
          <Alert>
            <CircleCheckIcon />
            <AlertTitle>All {links.length} links work</AlertTitle>
          </Alert>
        ) : campaign.ignoreLinkChecks ? (
          <Alert>
            <CircleAlertIcon />
            <AlertTitle>{broken.length} link warnings dismissed</AlertTitle>
          </Alert>
        ) : (
          <>
            <Alert variant="destructive">
              <CircleXIcon />
              <AlertTitle>
                {broken.length} of {links.length} links look broken
              </AlertTitle>
              <AlertDescription>Fix them in the editor, or dismiss if they are intentional.</AlertDescription>
            </Alert>
            <ItemGroup className="gap-2">
              {broken.map((l) => (
                <Item key={l.url} variant="outline" size="sm">
                  <ItemMedia variant="icon">
                    <LinkIcon />
                  </ItemMedia>
                  <ItemContent>
                    <ItemTitle className="break-all">{l.url}</ItemTitle>
                    <ItemDescription>
                      {l.state === "BROKEN" ? `HTTP ${l.httpStatus ?? "error"}` : "Unreachable"}
                    </ItemDescription>
                  </ItemContent>
                </Item>
              ))}
            </ItemGroup>
            <div>
              <Button variant="outline" size="sm" onClick={() => dismiss.mutate({ id: campaign.id })}>
                Dismiss warnings
              </Button>
            </div>
          </>
        )}
      </CardContent>
    </Card>
  )
}

function ScheduleCard({
  campaign,
  brandId,
  ready,
}: {
  campaign: EditableCampaign
  brandId: string
  ready: boolean
}) {
  const access = useAccess()
  const router = useRouter()
  const initialTz = campaign.timezone || browserTimeZone()
  const initial = campaign.scheduledAt ? utcToZoned(campaign.scheduledAt, initialTz) : undefined
  const [date, setDate] = React.useState<Date | undefined>(initial?.date)
  const [time, setTime] = React.useState(initial?.time ?? "09:00")
  const [timeZone, setTimeZone] = React.useState<string | null>(initialTz)
  const [dateOpen, setDateOpen] = React.useState(false)
  // Captured once per mount; "past" checks don't need to tick.
  const [now] = React.useState(() => Date.now())
  const zones = React.useMemo(() => allTimeZones(), [])
  const audience = audienceFromCampaign(campaign)

  const schedule = useSdkMutation("CampaignSchedule", {
    invalidate: ["CampaignEdit", "CampaignList"],
    successMessage: "Campaign scheduled",
  })
  const unschedule = useSdkMutation("CampaignUnschedule", {
    invalidate: ["CampaignEdit", "CampaignList"],
    successMessage: "Schedule cancelled",
  })
  const sendNow = useSdkMutation("CampaignSendNow", {
    invalidate: ["CampaignEdit", "CampaignList"],
    successMessage: "Sending started",
    onSuccess: () => router.push(brandHref(brandId, `campaigns/${encodeURIComponent(campaign.id)}`)),
  })
  const size = useSdkQuery("CampaignAudienceSize", { brandId, audience }, { enabled: ready })

  const sendAt = date && timeZone ? zonedToUtcIso(date, time, timeZone) : null
  const inPast = sendAt ? new Date(sendAt).getTime() < now : false
  const today = new Date(now)
  today.setHours(0, 0, 0, 0)

  return (
    <Card>
      <CardHeader>
        <CardTitle>Send</CardTitle>
        <CardDescription>
          {campaign.status === "SCHEDULED"
            ? `Scheduled for ${formatDateTime(campaign.scheduledAt, campaign.timezone ?? undefined)} (${campaign.timezone ?? "UTC"}).`
            : "Send right away or pick a time."}
        </CardDescription>
        {ready && (
          <CardAction>
            <Badge variant="secondary" className="tabular-nums">
              {formatCount(size.data?.audienceSize ?? 0, "recipient", "recipients")}
            </Badge>
          </CardAction>
        )}
      </CardHeader>
      <CardContent>
        <FieldGroup>
          <div className="grid gap-4 md:grid-cols-2">
            <Field>
              <FieldLabel htmlFor="schedule-date">Date</FieldLabel>
              <Popover open={dateOpen} onOpenChange={setDateOpen}>
                <PopoverTrigger
                  render={<Button id="schedule-date" variant="outline" className="justify-start font-normal" />}
                >
                  <CalendarIcon data-icon="inline-start" />
                  {date ? formatDate(date.toISOString()) : "Pick a date"}
                </PopoverTrigger>
                <PopoverContent className="w-auto p-0" align="start">
                  <Calendar
                    mode="single"
                    selected={date}
                    onSelect={(d) => {
                      setDate(d)
                      setDateOpen(false)
                    }}
                    disabled={{ before: today }}
                  />
                </PopoverContent>
              </Popover>
            </Field>
            <Field>
              <FieldLabel htmlFor="schedule-time">Time</FieldLabel>
              <Input id="schedule-time" type="time" value={time} onChange={(e) => setTime(e.target.value)} />
            </Field>
          </div>
          <Field>
            <FieldLabel htmlFor="schedule-tz">Time zone</FieldLabel>
            <Combobox items={zones} value={timeZone} onValueChange={(v: string | null) => setTimeZone(v)}>
              <ComboboxInput id="schedule-tz" placeholder="Search time zones…" className="w-full" />
              <ComboboxContent>
                <ComboboxEmpty>No time zone found.</ComboboxEmpty>
                <ComboboxList>
                  {(zone: string) => (
                    <ComboboxItem key={zone} value={zone}>
                      {zone.replaceAll("_", " ")}
                    </ComboboxItem>
                  )}
                </ComboboxList>
              </ComboboxContent>
            </Combobox>
            {inPast && <FieldDescription>That time is in the past.</FieldDescription>}
          </Field>
        </FieldGroup>
      </CardContent>
      <CardFooter className="flex-wrap justify-end gap-2">
        {campaign.status === "SCHEDULED" && (
          <Button variant="ghost" onClick={() => unschedule.mutate({ id: campaign.id })} disabled={unschedule.isPending}>
            Cancel schedule
          </Button>
        )}
        <Button
          variant="outline"
          disabled={!access.sendCampaigns || !ready || !sendAt || inPast || schedule.isPending}
          onClick={() =>
            sendAt &&
            timeZone &&
            schedule.mutate({ id: campaign.id, input: { audience, sendAt, timezone: timeZone } })
          }
        >
          {schedule.isPending ? <Spinner data-icon="inline-start" /> : <CalendarClockIcon data-icon="inline-start" />}
          {campaign.status === "SCHEDULED" ? "Reschedule" : "Schedule"}
        </Button>
        <ConfirmDialog
          trigger={
            <Button disabled={!ready || !access.sendCampaigns}>
              <SendIcon data-icon="inline-start" />
              Send now
            </Button>
          }
          title="Send this campaign now?"
          description={`It goes out immediately to ${formatCount(size.data?.audienceSize ?? 0, "recipient", "recipients")}. This can't be undone.`}
          confirmLabel="Send now"
          destructive={false}
          onConfirm={() => sendNow.mutateAsync({ id: campaign.id, audience })}
        />
      </CardFooter>
    </Card>
  )
}

export function ReviewStep({
  campaign,
  brandId,
  goTo,
}: {
  campaign: EditableCampaign
  brandId: string
  goTo: (step: string) => void
}) {
  const options = useSdkQuery("CampaignAudienceOptions", { brandId })
  const audience = audienceFromCampaign(campaign)
  const names = (ids: string[], kind: "lists" | "segments") => {
    const nodes = options.data?.brand?.[kind].nodes ?? []
    return ids.map((id) => nodes.find((n) => n.id === id)?.name ?? "…").join(", ")
  }
  const problems: { label: string; step: string }[] = []
  if (!campaign.subject.trim()) problems.push({ label: "Add a subject line", step: "details" })
  if (!campaign.html) problems.push({ label: "Design the email content", step: "content" })
  if (audience.listIds.length + audience.segmentIds.length === 0)
    problems.push({ label: "Choose at least one list or segment", step: "audience" })
  const ready = problems.length === 0
  // Liquid tag, or the legacy [unsubscribe] / <unsubscribe> forms.
  const content = `${campaign.html ?? ""}\n${campaign.templateJson ? JSON.stringify(campaign.templateJson) : ""}`
  const hasUnsubscribe = /\{\{-?\s*links\.unsubscribe\b|\[unsubscribe\]|<unsubscribe>/i.test(content)

  return (
    <div className="mx-auto grid w-full max-w-6xl gap-6 p-4 md:p-6 lg:grid-cols-[1fr_22rem] lg:p-8">
      <div className="flex min-w-0 flex-col gap-6">
        {!ready && (
          <Alert variant="destructive">
            <CircleAlertIcon />
            <AlertTitle>Almost there</AlertTitle>
            <AlertDescription>
              <ul className="flex list-disc flex-col gap-1 pl-4">
                {problems.map((p) => (
                  <li key={p.label}>
                    <Button variant="link" className="h-auto p-0" onClick={() => goTo(p.step)}>
                      {p.label}
                    </Button>
                  </li>
                ))}
              </ul>
            </AlertDescription>
          </Alert>
        )}
        {campaign.html && !hasUnsubscribe && (
          <Alert>
            <TriangleAlertIcon />
            <AlertTitle>No unsubscribe link</AlertTitle>
            <AlertDescription>
              <p>
                This email has no unsubscribe link. Add one with Personalize → Links in the{" "}
                <Button variant="link" className="h-auto p-0" onClick={() => goTo("content")}>
                  content editor
                </Button>
                . Recipients can still unsubscribe through their mail app.
              </p>
            </AlertDescription>
          </Alert>
        )}
        <Card>
          <CardHeader>
            <CardTitle>Summary</CardTitle>
            <CardDescription>Double-check everything before it goes out.</CardDescription>
            <CardAction>
              <TestSendDialog campaign={campaign} brandId={brandId} />
            </CardAction>
          </CardHeader>
          <CardContent className="flex flex-col gap-3">
            <SummaryRow label="Subject">{campaign.subject || "—"}</SummaryRow>
            <SummaryRow label="From">
              {campaign.fromName} &lt;{campaign.fromEmail}&gt;
            </SummaryRow>
            <SummaryRow label="Reply-to">{campaign.replyTo}</SummaryRow>
            <Separator />
            <SummaryRow label="Lists">{names(audience.listIds, "lists") || "—"}</SummaryRow>
            {audience.segmentIds.length > 0 && (
              <SummaryRow label="Segments">{names(audience.segmentIds, "segments")}</SummaryRow>
            )}
            {audience.excludedListIds.length + audience.excludedSegmentIds.length > 0 && (
              <SummaryRow label="Excluding">
                {[names(audience.excludedListIds, "lists"), names(audience.excludedSegmentIds, "segments")]
                  .filter(Boolean)
                  .join(", ")}
              </SummaryRow>
            )}
            <Separator />
            <SummaryRow label="Tracking">
              {[campaign.trackOpens && "Opens", campaign.trackClicks && "Clicks"].filter(Boolean).join(" & ") || "Off"}
            </SummaryRow>
            <SummaryRow label="Attachments">
              {campaign.attachments.length ? campaign.attachments.map((a) => a.filename).join(", ") : "None"}
            </SummaryRow>
          </CardContent>
        </Card>
        <Card className="overflow-hidden">
          <CardHeader>
            <CardTitle>Preview</CardTitle>
          </CardHeader>
          <CardContent className="p-0">
            {campaign.html ? (
              <iframe
                title="Email preview"
                src={campaign.previewUrl}
                sandbox=""
                className="h-[640px] w-full border-t bg-background"
              />
            ) : (
              <p className="px-6 pb-6 text-sm text-muted-foreground">No content yet.</p>
            )}
          </CardContent>
        </Card>
      </div>
      <div className="flex flex-col gap-6">
        <ScheduleCard campaign={campaign} brandId={brandId} ready={ready} />
        <LinkCheckCard campaign={campaign} />
      </div>
    </div>
  )
}
