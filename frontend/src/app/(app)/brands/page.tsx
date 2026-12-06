import type { Metadata } from "next"

import { BrandsOverview } from "@/components/brands/brands-overview"

export const metadata: Metadata = { title: "Brands" }

export default async function BrandsPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>
}) {
  const { new: isNew } = await searchParams
  return <BrandsOverview openNew={isNew === "1"} />
}
