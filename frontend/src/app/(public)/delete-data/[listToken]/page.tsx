import type { Metadata } from "next"

import { DeleteDataForm } from "@/components/public/delete-data-form"
import { loadPublic } from "@/components/public/load"
import { PublicCard } from "@/components/public/public-card"
import { PublicLinkError } from "@/components/public/public-error"
import { serverSdk } from "@/lib/graphql/server-sdk"

export const metadata: Metadata = { title: "Delete my data" }

export default async function DeleteDataPage({
  params,
  searchParams,
}: {
  params: Promise<{ listToken: string }>
  searchParams: Promise<{ status?: string }>
}) {
  const { listToken: raw } = await params
  const { status } = await searchParams
  const listToken = decodeURIComponent(raw)
  const data = await loadPublic(async () => (await serverSdk()).PublicListForm({ listToken }))
  const info = data?.publicListForm
  if (!info) return <PublicLinkError />
  return (
    <PublicCard
      brand={info.brand}
      title="Delete my data"
      description={`Permanently remove your email address and data from ${info.listName}.`}
    >
      <DeleteDataForm listToken={listToken} initialSent={status === "sent"} />
    </PublicCard>
  )
}
