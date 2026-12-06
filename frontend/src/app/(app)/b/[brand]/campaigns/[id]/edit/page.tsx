import { Suspense } from "react"
import type { Metadata } from "next"

import { CampaignEditor } from "@/components/campaigns/campaign-editor"
import EditLoading from "./loading"

export const metadata: Metadata = { title: "Edit campaign" }

export default async function EditCampaignPage({
  params,
}: {
  params: Promise<{ brand: string; id: string }>
}) {
  const { brand, id } = await params
  return (
    <Suspense fallback={<EditLoading />}>
      <CampaignEditor brandId={decodeURIComponent(brand)} campaignId={decodeURIComponent(id)} />
    </Suspense>
  )
}
