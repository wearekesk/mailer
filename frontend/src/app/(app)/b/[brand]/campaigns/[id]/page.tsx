import type { Metadata } from "next"

import { CampaignReport } from "@/components/campaigns/campaign-report"

export const metadata: Metadata = { title: "Campaign report" }

export default async function CampaignReportPage({
  params,
}: {
  params: Promise<{ brand: string; id: string }>
}) {
  const { brand, id } = await params
  return <CampaignReport brandId={decodeURIComponent(brand)} campaignId={decodeURIComponent(id)} />
}
