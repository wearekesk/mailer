import type { Metadata } from "next"
import Link from "next/link"

import { Button } from "@/components/ui/button"
import { PublicCard } from "@/components/public/public-card"

export const metadata: Metadata = { title: "Unsubscribed" }

export default async function UnsubscribeSuccessPage({
  searchParams,
}: {
  searchParams: Promise<{ l?: string; s?: string }>
}) {
  const { l, s } = await searchParams
  return (
    <PublicCard
      title="You've been unsubscribed"
      description="You won't receive any more emails from this list. Sorry to see you go."
      footer={
        l && s ? (
          <Button
            variant="outline"
            className="w-full"
            render={<Link href={`/subscription/${encodeURIComponent(l)}/${encodeURIComponent(s)}`} />}
            nativeButton={false}
          >
            Changed your mind? Manage preferences
          </Button>
        ) : undefined
      }
    />
  )
}
