import type { Metadata } from "next"

import { loadPublic } from "@/components/public/load"
import { PreferencesForm } from "@/components/public/preferences-form"
import { PublicCard } from "@/components/public/public-card"
import { PublicLinkError } from "@/components/public/public-error"
import { serverSdk } from "@/lib/graphql/server-sdk"

export const metadata: Metadata = { title: "Email preferences" }

export default async function PreferencesPage({
  params,
}: {
  params: Promise<{ list: string; sub: string }>
}) {
  const p = await params
  const listToken = decodeURIComponent(p.list)
  const subscriberToken = decodeURIComponent(p.sub)
  const data = await loadPublic(async () =>
    (await serverSdk()).PublicPreferences({ listToken, subscriberToken })
  )
  const prefs = data?.preferences
  if (!prefs) return <PublicLinkError />

  return (
    <PublicCard brand={prefs.brand} title="Email preferences">
      <PreferencesForm listToken={listToken} subscriberToken={subscriberToken} initial={prefs} />
    </PublicCard>
  )
}
