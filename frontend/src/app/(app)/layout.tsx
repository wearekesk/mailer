import type * as React from "react"
import { cookies } from "next/headers"
import { redirect } from "next/navigation"

import { AppShell } from "@/components/shell/app-shell"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { serverSdk } from "@/lib/graphql/server-sdk"

export default async function AppLayout({ children }: { children: React.ReactNode }) {
  let me
  try {
    me = (await (await serverSdk()).Me()).me
  } catch (error) {
    if (error instanceof GraphQLRequestError && error.code === "UNAUTHENTICATED") {
      redirect("/login")
    }
    throw error
  }
  if (!me) redirect("/login")

  const cookieStore = await cookies()
  const defaultOpen = cookieStore.get("sidebar_state")?.value !== "false"

  return (
    <AppShell me={me} defaultOpen={defaultOpen}>
      {children}
    </AppShell>
  )
}
