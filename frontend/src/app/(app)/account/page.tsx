import type { Metadata } from "next"

import { AccountView } from "@/components/account/account-view"

export const metadata: Metadata = { title: "Account" }

export default async function AccountPage({ searchParams }: { searchParams: Promise<{ tab?: string }> }) {
  const { tab } = await searchParams
  return <AccountView initialTab={tab} />
}
