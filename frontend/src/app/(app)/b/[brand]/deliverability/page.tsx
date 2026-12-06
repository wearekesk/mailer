import type { Metadata } from "next"

import { DeliverabilityView } from "@/components/deliverability/deliverability-view"

export const metadata: Metadata = { title: "Deliverability" }

export default async function DeliverabilityPage({
  params,
  searchParams,
}: {
  params: Promise<{ brand: string }>
  searchParams: Promise<Record<string, string | string[] | undefined>>
}) {
  const [{ brand }, { tab }] = await Promise.all([params, searchParams])
  return <DeliverabilityView brandId={decodeURIComponent(brand)} initialTab={typeof tab === "string" ? tab : undefined} />
}
