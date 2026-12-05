import type { Metadata } from "next"

import { CampaignList } from "@/components/campaigns/campaign-list"

export const metadata: Metadata = { title: "Campaigns" }

export default async function CampaignsPage({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return <CampaignList brandId={decodeURIComponent(brand)} />
}
