"use client"

import * as React from "react"
import { usePathname, useRouter, useSearchParams } from "next/navigation"
import { ArrowLeftIcon, ArrowRightIcon, CheckIcon } from "lucide-react"

import { useGuardedRouter } from "@/components/shell/navigation-guard"

import { SetBreadcrumbs } from "@/components/shell/breadcrumbs"
import { CampaignStatusBadge } from "@/components/status-badge"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { useSdkQuery } from "@/lib/graphql/hooks"
import { brandHref } from "@/lib/routes"
import { AudienceStep } from "./audience-step"
import { ContentStep } from "./content-step"
import { DetailsStep } from "./details-step"
import { ReviewStep } from "./review-step"
import { audienceFromCampaign, type EditableCampaign } from "./types"
import { hasEmailBody } from "@/components/email-editor/email-format"

const STEPS = [
  { value: "details", label: "Details" },
  { value: "content", label: "Content" },
  { value: "audience", label: "Audience" },
  { value: "review", label: "Review & send" },
] as const

type Step = (typeof STEPS)[number]["value"]

function stepDone(step: Step, c: EditableCampaign) {
  switch (step) {
    case "details":
      return !!c.subject && !!c.fromEmail
    case "content":
      return hasEmailBody(c.format, c.html, c.plainText)
    case "audience": {
      const a = audienceFromCampaign(c)
      return a.listIds.length + a.segmentIds.length > 0
    }
    case "review":
      return c.status === "SCHEDULED"
  }
}

export function CampaignEditor({ brandId, campaignId }: { brandId: string; campaignId: string }) {
  const router = useRouter()
  // Step changes unmount the editor: save (or confirm) first.
  const guarded = useGuardedRouter()
  const pathname = usePathname()
  const searchParams = useSearchParams()
  const raw = searchParams.get("step")
  const step: Step = STEPS.some((s) => s.value === raw) ? (raw as Step) : "details"
  const { data, isPending } = useSdkQuery("CampaignEdit", { id: campaignId })
  const campaign = data?.campaign

  const reportHref = brandHref(brandId, `campaigns/${encodeURIComponent(campaignId)}`)
  const locked = campaign && (campaign.status === "SENDING" || campaign.status === "SENT" || campaign.status === "STOPPED")
  React.useEffect(() => {
    if (locked) router.replace(reportHref)
  }, [locked, reportHref, router])

  const goTo = React.useCallback(
    (next: string) => {
      const params = new URLSearchParams(searchParams.toString())
      params.set("step", next)
      guarded.replace(`${pathname}?${params.toString()}`, { scroll: true })
    },
    [guarded, pathname, searchParams]
  )
  const index = STEPS.findIndex((s) => s.value === step)
  const nextStep = STEPS[index + 1]?.value
  const prevStep = STEPS[index - 1]?.value

  if (isPending || !campaign || locked) {
    return (
      <div className="flex flex-col">
        <div className="flex h-14 items-center gap-4 border-b px-4">
          <Skeleton className="h-6 w-48" />
          <Skeleton className="h-6 w-80" />
        </div>
        <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 p-8">
          <Skeleton className="h-10 w-1/2" />
          <Skeleton className="h-96" />
        </div>
      </div>
    )
  }

  return (
    <div className="flex flex-col">
      <SetBreadcrumbs brandId={brandId}
        items={[
          { label: "Campaigns", href: brandHref(brandId, "campaigns") },
          { label: campaign.title },
        ]}
      />
      <div className="flex h-14 shrink-0 items-center gap-3 overflow-x-auto border-b px-4">
        <div className="hidden min-w-0 items-center gap-2 lg:flex">
          <span className="max-w-56 truncate font-medium">{campaign.title}</span>
          <CampaignStatusBadge status={campaign.status} />
        </div>
        <Tabs value={step} onValueChange={(v) => goTo(String(v))} className="mx-auto">
          <TabsList variant="line">
            {STEPS.map((s, i) => (
              <TabsTrigger key={s.value} value={s.value}>
                <Badge variant={s.value === step ? "default" : "outline"} className="tabular-nums">
                  {stepDone(s.value, campaign) && s.value !== step ? <CheckIcon /> : i + 1}
                </Badge>
                <span className={s.value === step ? undefined : "hidden sm:inline"}>{s.label}</span>
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
      </div>
      {step === "details" && <DetailsStep campaign={campaign} onNext={() => goTo("content")} />}
      {step === "content" && (
        <ContentStep
          campaign={campaign}
          brandId={brandId}
          toolbar={
            <>
              {prevStep && (
                <Button variant="ghost" size="sm" onClick={() => goTo(prevStep)}>
                  <ArrowLeftIcon data-icon="inline-start" />
                  Back
                </Button>
              )}
              {nextStep && (
                <Button size="sm" onClick={() => goTo(nextStep)}>
                  Next: audience
                  <ArrowRightIcon data-icon="inline-end" />
                </Button>
              )}
            </>
          }
        />
      )}
      {step === "audience" && <AudienceStep campaign={campaign} brandId={brandId} onNext={() => goTo("review")} />}
      {step === "review" && <ReviewStep campaign={campaign} brandId={brandId} goTo={goTo} />}
    </div>
  )
}
