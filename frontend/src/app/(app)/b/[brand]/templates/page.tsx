import type { Metadata } from "next"

import { TemplatesGallery } from "@/components/templates/templates-gallery"

export const metadata: Metadata = { title: "Templates" }

export default async function TemplatesPage({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return <TemplatesGallery brandId={decodeURIComponent(brand)} />
}
