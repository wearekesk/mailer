"use client"

import * as React from "react"
import Link from "next/link"
import { useRouter } from "next/navigation"
import {
  CopyIcon,
  DownloadIcon,
  EllipsisIcon,
  ExternalLinkIcon,
  EyeIcon,
  LayoutTemplateIcon,
  PencilIcon,
} from "lucide-react"

import { KpiCard } from "@/components/kpi-card"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { CampaignStatusBadge } from "@/components/status-badge"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { ButtonGroup } from "@/components/ui/button-group"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import type { SchemaTimelineBucket } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatDateTime, formatNumber, formatPercent, ratio, formatCount } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { ProgressCard } from "./progress-card"
import { MachineNote, ReportLinks, ReportRecipients } from "./report-recipients"
import { ActivityChart, DevicesCard, LocationsCard, TimelineChart } from "./report-charts"
import { ScoreCard } from "./report-score"

function SaveAsTemplateDialog({
  open,
  onOpenChange,
  campaignId,
  defaultName,
  brandId,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  campaignId: string
  defaultName: string
  brandId: string
}) {
  const router = useRouter()
  const [name, setName] = React.useState(defaultName)
  const save = useSdkMutation("CampaignSaveAsTemplate", {
    invalidate: ["TemplatesGallery"],
    successMessage: "Saved as template",
    onSuccess: (res) => {
      onOpenChange(false)
      router.push(brandHref(brandId, `templates/${encodeURIComponent(res.saveCampaignAsTemplate.id)}/edit`))
    },
  })
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Save as template</DialogTitle>
          <DialogDescription>Reuse this design for future campaigns.</DialogDescription>
        </DialogHeader>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="template-name">Template name</FieldLabel>
            <Input id="template-name" value={name} onChange={(e) => setName(e.target.value)} />
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button
            disabled={!name.trim() || save.isPending}
            onClick={() => save.mutate({ id: campaignId, name: name.trim() })}
          >
            {save.isPending && <Spinner data-icon="inline-start" />}
            Save template
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

export function CampaignReport({ brandId, campaignId }: { brandId: string; campaignId: string }) {
  const router = useRouter()
  const [bucket, setBucket] = React.useState<SchemaTimelineBucket>("HOUR")
  const [templateOpen, setTemplateOpen] = React.useState(false)
  const [peopleTab, setPeopleTab] = React.useState("opened")
  const [linkFilter, setLinkFilter] = React.useState<string | null>(null)
  const peopleRef = React.useRef<HTMLDivElement>(null)
  // Link filter options for the Clicked tab (first page of links, most clicked first).
  const linksQuery = useSdkQuery("ReportLinks", { id: campaignId, first: 50 })
  const linkOptions = (linksQuery.data?.campaign?.report.links.nodes ?? []).map((l) => ({ id: l.id, url: l.url }))
  const { data, isPending } = useSdkQuery(
    "CampaignReport",
    { id: campaignId, bucket },
    { placeholderData: (p) => p }
  )
  const duplicate = useSdkMutation("CampaignDuplicate", {
    invalidate: ["CampaignList"],
    successMessage: "Campaign duplicated",
    onSuccess: (res) =>
      router.push(brandHref(brandId, `campaigns/${encodeURIComponent(res.duplicateCampaign.id)}/edit`)),
  })

  const campaign = data?.campaign
  const editable = campaign && (campaign.status === "DRAFT" || campaign.status === "SCHEDULED")

  if (isPending || !campaign) {
    return (
      <PageBody>
        <Skeleton className="h-10 w-72" />
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
          {Array.from({ length: 4 }).map((_, i) => (
            <Skeleton key={i} className="h-28 rounded-xl" />
          ))}
        </div>
        <Skeleton className="h-80 rounded-xl" />
      </PageBody>
    )
  }

  const r = campaign.report
  const sentAt = r.sentAt ?? campaign.sentAt
  const base = r.deliveryTracked ? r.delivered : r.sent || r.recipients

  return (
    <PageBody>
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Campaigns", href: brandHref(brandId, "campaigns") },
          { label: campaign.title },
        ]}
      />
      <PageHeader
        title={r.subject || campaign.subject}
        description={
          sentAt
            ? `${campaign.title} · Sent ${formatDateTime(sentAt)} to ${formatCount(r.sent || r.recipients, "subscriber", "subscribers")}`
            : campaign.status === "SCHEDULED"
              ? `${campaign.title} · Scheduled for ${formatDateTime(campaign.scheduledAt)}`
              : campaign.title
        }
        actions={
          <>
            {editable && (
              <Button
                render={<Link href={brandHref(brandId, `campaigns/${encodeURIComponent(campaign.id)}/edit`)} />}
                nativeButton={false}
              >
                <PencilIcon data-icon="inline-start" />
                Edit
              </Button>
            )}
            <Button variant="outline" render={<a href={campaign.previewUrl} target="_blank" rel="noreferrer" />} nativeButton={false}>
              <EyeIcon data-icon="inline-start" />
              Preview
            </Button>
            {campaign.webVersionUrl && (
              <Button
                variant="outline"
                render={<a href={campaign.webVersionUrl} target="_blank" rel="noreferrer" />}
                nativeButton={false}
              >
                <ExternalLinkIcon data-icon="inline-start" />
                Web version
              </Button>
            )}
            <ButtonGroup>
              <Button
                variant="outline"
                render={<a href={files.campaignReportCsv(campaign.id)} download />}
                nativeButton={false}
              >
                <DownloadIcon data-icon="inline-start" />
                Export
              </Button>
              <DropdownMenu>
                <DropdownMenuTrigger render={<Button variant="outline" size="icon" aria-label="More actions" />}>
                  <EllipsisIcon />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="min-w-52">
                  <DropdownMenuGroup>
                    <DropdownMenuItem onClick={() => duplicate.mutate({ id: campaign.id })}>
                      <CopyIcon />
                      Duplicate
                    </DropdownMenuItem>
                    <DropdownMenuItem onClick={() => setTemplateOpen(true)}>
                      <LayoutTemplateIcon />
                      Save as template
                    </DropdownMenuItem>
                  </DropdownMenuGroup>
                </DropdownMenuContent>
              </DropdownMenu>
            </ButtonGroup>
          </>
        }
      >
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 pt-1 text-sm text-muted-foreground">
          <CampaignStatusBadge status={campaign.status} />
          <span>
            From <span className="text-foreground">{r.fromName ?? campaign.fromName}</span> &lt;
            {r.fromEmail ?? campaign.fromEmail}&gt;
          </span>
          {(r.lists.length > 0 || r.segments.length > 0) && (
            <span className="flex flex-wrap items-center gap-1">
              To
              {r.lists.map((l) => (
                <Badge
                  key={l.id}
                  variant="outline"
                  render={<Link href={brandHref(brandId, `lists/${encodeURIComponent(l.id)}`)} />}
                >
                  {l.name}
                </Badge>
              ))}
              {r.segments.map((s) => (
                <Badge key={s.id} variant="secondary">
                  {s.name}
                </Badge>
              ))}
            </span>
          )}
        </div>
      </PageHeader>

      {campaign.status === "SENDING" && (
        <ProgressCard
          campaignId={campaign.id}
          initial={{ status: campaign.status, recipients: campaign.recipients, toSend: campaign.toSend, errors: 0 }}
        />
      )}

      <div className="grid gap-4 @5xl/main:grid-cols-[22rem_1fr]">
        <ScoreCard score={r.score} breakdown={r.scoreBreakdown} />
        <div className="grid grid-cols-1 gap-4 *:data-[slot=card]:shadow-xs @xl/main:grid-cols-2 @3xl/main:grid-cols-4">
          <KpiCard
            label="Opened"
            value={r.opensTracked ? formatPercent(r.openRate) : "Not tracked"}
            footer={r.opensTracked ? `${formatCount(r.uniqueOpens, "person", "people")}` : "Text-only email"}
            hint={r.opensTracked ? formatCount(r.totalOpens, "total open") : "Plain text has no tracking pixel"}
          />
          <KpiCard
            label="Clicked"
            value={formatPercent(r.clickRate)}
            footer={`${formatCount(r.uniqueClicks, "person", "people")}`}
            hint={formatCount(r.totalClicks, "total click")}
          />
          <KpiCard
            label="Click-to-open"
            value={r.opensTracked ? formatPercent(r.clickToOpenRate) : "Not tracked"}
            footer="Clickers among openers"
            hint={r.opensTracked ? `${formatNumber(r.uniqueClicks)} of ${formatNumber(r.uniqueOpens)}` : undefined}
          />
          <KpiCard
            label="Delivered"
            value={formatPercent(r.deliveryRate)}
            footer={`${formatNumber(r.delivered)} of ${formatNumber(r.sent)}`}
            hint={r.deliveryTracked ? "From provider events" : "Estimated (sent − bounced)"}
          />
          <KpiCard
            label="Unsubscribed"
            value={formatPercent(r.unsubscribeRate)}
            footer={`${formatCount(r.unsubscribed, "person", "people")}`}
          />
          <KpiCard
            label="Bounced"
            value={formatPercent(r.bounceRate)}
            footer={`${formatCount(r.bounced, "address", "addresses")}`}
            hint={`${formatNumber(r.bouncedHard)} hard · ${formatNumber(r.bouncedSoft)} soft${r.rejected ? ` · ${formatNumber(r.rejected)} rejected` : ""}`}
          />
          <KpiCard
            label="Marked as spam"
            value={formatPercent(r.complaintRate)}
            footer={`${formatCount(r.complained, "complaint", "complaints")}`}
          />
          {r.opensTracked && (
            <KpiCard label="Unopened" value={formatNumber(r.unopened)} footer={formatPercent(ratio(r.unopened, base))} />
          )}
        </div>
      </div>
      <MachineNote opens={r.machineOpens} clicks={r.machineClicks} />

      <div className="grid gap-6 @5xl/main:grid-cols-2">
        <ActivityChart
          rows={[
            { label: "Recipients", value: r.sent || r.recipients },
            ...(r.opensTracked
              ? [
                  { label: "Opened", value: r.uniqueOpens, share: r.openRate },
                  { label: "Unopened", value: r.unopened, share: ratio(r.unopened, base) },
                ]
              : []),
            { label: "Clicked", value: r.uniqueClicks, share: r.clickRate },
            { label: "Unsubscribed", value: r.unsubscribed, share: r.unsubscribeRate },
            { label: "Bounced", value: r.bounced, share: r.bounceRate },
            { label: "Marked as spam", value: r.complained, share: r.complaintRate },
          ]}
        />
        <LocationsCard countries={r.topCountries} regions={r.topRegions} cities={r.topCities} />
      </div>

      <TimelineChart points={r.timeline} bucket={bucket} onBucketChange={setBucket} />

      <div className="grid gap-6 @5xl/main:grid-cols-2">
        <ReportLinks
          campaignId={campaign.id}
          onShowClickers={(link) => {
            setLinkFilter(link.id)
            setPeopleTab("clicked")
            peopleRef.current?.scrollIntoView({ behavior: "smooth", block: "start" })
          }}
        />
        <DevicesCard devices={r.devices} clients={r.clients} />
      </div>

      <div ref={peopleRef} className="scroll-mt-20">
        <ReportRecipients
          campaignId={campaign.id}
          counts={{
            opened: r.uniqueOpens,
            clicked: r.uniqueClicks,
            unsubscribed: r.unsubscribed,
            bounced: r.bounced,
            complained: r.complained,
            delivered: r.delivered,
          }}
          links={linkOptions}
          linkId={linkFilter}
          onLinkChange={setLinkFilter}
          tab={peopleTab}
          onTabChange={setPeopleTab}
          deliveryTracked={r.deliveryTracked}
        />
      </div>

      <Card className="overflow-hidden">
        <CardHeader>
          <CardTitle>Email</CardTitle>
          <CardDescription>As sent to your subscribers</CardDescription>
        </CardHeader>
        <CardContent className="p-0">
          <iframe
            title="Campaign preview"
            src={files.campaignPreview(campaign.id)}
            sandbox=""
            className="h-[640px] w-full border-t bg-background"
          />
        </CardContent>
      </Card>

      {r.geoAttribution && <p className="text-xs text-muted-foreground">{r.geoAttribution}</p>}

      <SaveAsTemplateDialog
        open={templateOpen}
        onOpenChange={setTemplateOpen}
        campaignId={campaign.id}
        defaultName={campaign.title}
        brandId={brandId}
      />
    </PageBody>
  )
}
