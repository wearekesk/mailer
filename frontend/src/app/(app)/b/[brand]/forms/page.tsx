import { Suspense } from "react"

import { FormsView } from "@/components/forms/forms-view"
import Loading from "./loading"

export const metadata = { title: "Forms" }

export default async function FormsPage({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return (
    <Suspense fallback={<Loading />}>
      <FormsView brandId={decodeURIComponent(brand)} />
    </Suspense>
  )
}
