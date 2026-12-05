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

import { KpiCard, KpiGrid } from "@/components/kpi-card"
import { PageBody, PageHeader } from "@/components/page-header"
import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { CampaignStatusBadge } from "@/components/status-badge"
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
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty"
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Progress } from "@/components/ui/progress"
import { Skeleton } from "@/components/ui/skeleton"
import { Spinner } from "@/components/ui/spinner"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import type { SchemaTimelineBucket } from "@/gql/sdk"
import { files } from "@/lib/files"
import { formatDateTime, formatNumber, formatPercent, ratio } from "@/lib/format"
import { useSdkMutation, useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { ProgressCard } from "./progress-card"
import { RecipientsCard } from "./recipients-table"
import { CountriesChart, FunnelChart, TimelineChart } from "./report-charts"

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
  const delivered = r.recipients
  const maxClicks = Math.max(1, ...r.topLinks.map((l) => l.clicks))

  return (
    <PageBody>
      <SetBreadcrumbs
        items={[
          { label: campaign.brand.name, href: brandHref(brandId) },
          { label: "Campaigns", href: brandHref(brandId, "campaigns") },
          { label: campaign.title },
        ]}
      />
      <PageHeader
        title={campaign.title}
        description={
          campaign.sentAt
            ? `“${campaign.subject}” · sent ${formatDateTime(campaign.sentAt)}`
            : campaign.status === "SCHEDULED"
              ? `“${campaign.subject}” · scheduled for ${formatDateTime(campaign.scheduledAt)}`
              : `“${campaign.subject}”`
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
                    <DropdownMenuItem render={<a href={campaign.previewUrl} target="_blank" rel="noreferrer" />}>
                      <EyeIcon />
                      Open preview
                    </DropdownMenuItem>
                    {campaign.webVersionUrl && (
                      <DropdownMenuItem
                        render={<a href={campaign.webVersionUrl} target="_blank" rel="noreferrer" />}
                      >
                        <ExternalLinkIcon />
                        Web version
                      </DropdownMenuItem>
                    )}
                  </DropdownMenuGroup>
                </DropdownMenuContent>
              </DropdownMenu>
            </ButtonGroup>
          </>
        }
      >
        <div className="pt-1">
          <CampaignStatusBadge status={campaign.status} />
        </div>
      </PageHeader>

      {campaign.status === "SENDING" && (
        <ProgressCard
          campaignId={campaign.id}
          initial={{ status: campaign.status, recipients: campaign.recipients, toSend: campaign.toSend, errors: 0 }}
        />
      )}

      <KpiGrid>
        <KpiCard
          label="Recipients"
          value={formatNumber(delivered)}
          hint={r.toSend > delivered ? `${formatNumber(r.toSend)} targeted` : "All delivered"}
        />
        <KpiCard
          label="Opens"
          value={formatPercent(ratio(r.uniqueOpens, delivered))}
          footer={`${formatNumber(r.uniqueOpens)} unique`}
          hint={`${formatNumber(r.totalOpens)} total opens`}
        />
        <KpiCard
          label="Clicks"
          value={formatPercent(ratio(r.uniqueClickers, delivered))}
          footer={`${formatNumber(r.uniqueClickers)} unique`}
          hint={`${formatNumber(r.totalClicks)} total clicks`}
        />
        <KpiCard
          label="Unsubscribes"
          value={formatNumber(r.unsubscribed)}
          footer={formatPercent(ratio(r.unsubscribed, delivered))}
          hint={`${formatNumber(r.bounced)} bounced · ${formatNumber(r.complained)} complaints`}
        />
      </KpiGrid>

      <TimelineChart points={r.timeline} bucket={bucket} onBucketChange={setBucket} />

      <div className="grid gap-6 @5xl/main:grid-cols-2">
        <FunnelChart delivered={delivered} opened={r.uniqueOpens} clicked={r.uniqueClickers} />
        <CountriesChart countries={r.topCountries} />
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Top links</CardTitle>
          <CardDescription>Which links got clicked the most.</CardDescription>
        </CardHeader>
        <CardContent>
          {r.topLinks.length === 0 ? (
            <Empty className="border-0">
              <EmptyHeader>
                <EmptyTitle>No clicks yet</EmptyTitle>
                <EmptyDescription>Clicked links show up here.</EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Link</TableHead>
                  <TableHead className="w-1/3">Share</TableHead>
                  <TableHead className="text-right">Unique</TableHead>
                  <TableHead className="text-right">Total</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {r.topLinks.map((link) => (
                  <TableRow key={link.url}>
                    <TableCell className="max-w-80">
                      <a href={link.url} target="_blank" rel="noreferrer" className="block truncate hover:underline">
                        {link.url}
                      </a>
                    </TableCell>
                    <TableCell>
                      <Progress value={Math.round((link.clicks / maxClicks) * 100)} aria-label="Share of clicks" />
                    </TableCell>
                    <TableCell className="text-right tabular-nums">{formatNumber(link.uniqueClicks)}</TableCell>
                    <TableCell className="text-right tabular-nums">{formatNumber(link.clicks)}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      <div className="grid gap-6 @5xl/main:grid-cols-[1fr_28rem]">
        <RecipientsCard
          campaignId={campaign.id}
          counts={{ unsubscribed: r.unsubscribed, bounced: r.bounced, complained: r.complained }}
        />
        <Card className="overflow-hidden">
          <CardHeader>
            <CardTitle>Email</CardTitle>
            <CardDescription>
              From {campaign.fromName} &lt;{campaign.fromEmail}&gt;
            </CardDescription>
          </CardHeader>
          <CardContent className="p-0">
            <iframe
              title="Campaign preview"
              src={files.campaignPreview(campaign.id)}
              sandbox=""
              className="h-[560px] w-full border-t bg-background"
            />
          </CardContent>
        </Card>
      </div>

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
