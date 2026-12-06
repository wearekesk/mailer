import type { Metadata } from "next"

import { ConfirmDataDeletion } from "@/components/public/confirm-data-deletion"
import { PublicCard } from "@/components/public/public-card"
import { PublicLinkError } from "@/components/public/public-error"

export const metadata: Metadata = { title: "Confirm data deletion" }

export default async function ConfirmDataDeletionPage({
  searchParams,
}: {
  searchParams: Promise<{ token?: string }>
}) {
  const { token } = await searchParams
  if (!token) return <PublicLinkError />
  return (
    <PublicCard
      title="Delete your data?"
      description="This permanently removes your email address and subscription data from every list of this sender. It can't be undone."
    >
      <ConfirmDataDeletion token={token} />
    </PublicCard>
  )
}
