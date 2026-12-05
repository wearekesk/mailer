import type { Metadata } from "next"

import { TemplateEditor } from "@/components/templates/template-editor"

export const metadata: Metadata = { title: "Edit template" }

export default async function Page({ params }: { params: Promise<{ brand: string; id: string }> }) {
  const { brand, id } = await params
  return <TemplateEditor brandId={decodeURIComponent(brand)} templateId={decodeURIComponent(id)} />
}
