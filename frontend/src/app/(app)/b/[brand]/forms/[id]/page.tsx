import { Suspense } from "react"

import { FormDetailView } from "@/components/forms/form-detail-view"
import Loading from "./loading"

export const metadata = { title: "Form" }

export default async function FormPage({ params }: { params: Promise<{ brand: string; id: string }> }) {
  const { brand, id } = await params
  return (
    <Suspense fallback={<Loading />}>
      <FormDetailView brandId={decodeURIComponent(brand)} formId={decodeURIComponent(id)} />
    </Suspense>
  )
}
