import type { Metadata } from "next"

import { BrandSettingsView } from "@/components/brand-settings/brand-settings-view"

export const metadata: Metadata = { title: "Brand settings" }

export default async function BrandSettingsPage({
  params,
  searchParams,
}: {
  params: Promise<{ brand: string }>
  searchParams: Promise<Record<string, string | string[] | undefined>>
}) {
  const [{ brand }, { tab }] = await Promise.all([params, searchParams])
  return <BrandSettingsView brandId={decodeURIComponent(brand)} initialTab={typeof tab === "string" ? tab : undefined} />
}
