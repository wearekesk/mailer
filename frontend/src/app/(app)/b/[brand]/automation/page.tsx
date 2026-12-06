import type { Metadata } from "next"

import { AutomationView } from "@/components/automation/automation-view"

export const metadata: Metadata = { title: "Automation" }

export default async function AutomationPage({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return <AutomationView brandId={decodeURIComponent(brand)} />
}
