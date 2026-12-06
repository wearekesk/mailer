import { Suspense } from "react"

import { ListsView } from "@/components/lists/lists-view"
import Loading from "./loading"

export const metadata = { title: "Lists" }

export default async function ListsPage({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return (
    <Suspense fallback={<Loading />}>
      <ListsView brandId={decodeURIComponent(brand)} />
    </Suspense>
  )
}
