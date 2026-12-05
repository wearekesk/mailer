import type { Metadata } from "next"

import { NewTemplatePage } from "@/components/templates/new-template-page"

export const metadata: Metadata = { title: "New template" }

export default async function Page({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return <NewTemplatePage brandId={decodeURIComponent(brand)} />
}
