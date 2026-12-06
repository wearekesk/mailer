import type { Metadata } from "next"

import { CampaignNew } from "@/components/campaigns/campaign-new"

export const metadata: Metadata = { title: "New campaign" }

export default async function NewCampaignPage({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return <CampaignNew brandId={decodeURIComponent(brand)} />
}
