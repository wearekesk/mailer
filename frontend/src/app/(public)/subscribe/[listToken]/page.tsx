import type { Metadata } from "next"

import { loadPublic } from "@/components/public/load"
import { PublicCard } from "@/components/public/public-card"
import { PublicLinkError } from "@/components/public/public-error"
import { SubscribeForm } from "@/components/public/subscribe-form"
import { serverSdk } from "@/lib/graphql/server-sdk"

export const metadata: Metadata = { title: "Subscribe" }

export default async function SubscribePage({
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
  if (!info) return <PublicLinkError title="This signup form isn't available" />

  return (
    <PublicCard brand={info.brand} title={`Subscribe to ${info.listName}`} description="Get our latest emails in your inbox.">
      <SubscribeForm listToken={listToken} info={info} initialStatus={status} />
    </PublicCard>
  )
}
