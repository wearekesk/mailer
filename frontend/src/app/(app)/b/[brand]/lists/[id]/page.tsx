import { Suspense } from "react"

import { ListDetailView } from "@/components/lists/list-detail-view"
import Loading from "./loading"

export const metadata = { title: "List" }

export default async function ListPage({ params }: { params: Promise<{ brand: string; id: string }> }) {
  const { brand, id } = await params
  return (
    <Suspense fallback={<Loading />}>
      <ListDetailView brandId={decodeURIComponent(brand)} listId={decodeURIComponent(id)} />
    </Suspense>
  )
}
