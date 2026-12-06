import type { Metadata } from "next"
import Link from "next/link"

import { Button } from "@/components/ui/button"
import { loadPublic } from "@/components/public/load"
import { PublicCard } from "@/components/public/public-card"
import { PublicLinkError } from "@/components/public/public-error"
import { UnsubscribeConfirm } from "@/components/public/unsubscribe-confirm"
import { serverSdk } from "@/lib/graphql/server-sdk"

export const metadata: Metadata = { title: "Unsubscribe" }

export default async function UnsubscribePage({
  params,
}: {
  params: Promise<{ list: string; sub: string }>
}) {
  const p = await params
  const listToken = decodeURIComponent(p.list)
  const subscriberToken = decodeURIComponent(p.sub)
  const data = await loadPublic(async () =>
    (await serverSdk()).PublicUnsubscribePreview({ listToken, subscriberToken })
  )
  const preview = data?.unsubscribePreview
  if (!preview) return <PublicLinkError />

  const preferencesHref = `/subscription/${encodeURIComponent(listToken)}/${encodeURIComponent(subscriberToken)}`

  if (preview.alreadyUnsubscribed) {
    return (
      <PublicCard
        brand={preview.brand}
        title="You're already unsubscribed"
        description={`${preview.emailMasked} no longer receives emails from ${preview.listName}.`}
        footer={
          <Button variant="outline" className="w-full" render={<Link href={preferencesHref} />} nativeButton={false}>
            Manage preferences
          </Button>
        }
      />
    )
  }

  return (
    <PublicCard
      brand={preview.brand}
      title="Unsubscribe?"
      description={
        preview.appliesToAllLists
          ? `${preview.emailMasked} will stop receiving all emails from ${preview.brand.name}.`
          : `${preview.emailMasked} will stop receiving emails from ${preview.listName}.`
      }
      footer={<UnsubscribeConfirm listToken={listToken} subscriberToken={subscriberToken} />}
    />
  )
}
