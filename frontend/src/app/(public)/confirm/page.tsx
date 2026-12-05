import type { Metadata } from "next"

import { ConfirmSubscription } from "@/components/public/confirm-subscription"
import { PublicLinkError } from "@/components/public/public-error"

export const metadata: Metadata = { title: "Confirm subscription" }

export default async function ConfirmPage({
  searchParams,
}: {
  searchParams: Promise<{ l?: string; s?: string; e?: string }>
}) {
  const sp = await searchParams
  const listToken = sp.l
  // `s` is the subscriber token; `e` is accepted for links sent by older versions.
  const subscriberToken = sp.s ?? sp.e
  if (!listToken || !subscriberToken) return <PublicLinkError />
  return <ConfirmSubscription listToken={listToken} subscriberToken={subscriberToken} />
}
