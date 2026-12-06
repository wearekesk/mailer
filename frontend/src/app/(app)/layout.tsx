import type * as React from "react"
import { cookies, headers } from "next/headers"
import { redirect } from "next/navigation"

import { AppShell } from "@/components/shell/app-shell"
import { GraphQLRequestError } from "@/lib/graphql/errors"
import { serverSdk } from "@/lib/graphql/server-sdk"

/** `/login?next=<current path>` so an expired session returns to the deep link. */
async function loginHref() {
  const path = (await headers()).get("x-mailer-path")
  return path && path !== "/" ? `/login?next=${encodeURIComponent(path)}` : "/login"
}

export default async function AppLayout({ children }: { children: React.ReactNode }) {
  let me
  try {
    me = (await (await serverSdk()).Me()).me
  } catch (error) {
    if (error instanceof GraphQLRequestError && error.code === "UNAUTHENTICATED") {
      redirect(await loginHref())
    }
    throw error
  }
  if (!me) redirect(await loginHref())

  const cookieStore = await cookies()
  const defaultOpen = cookieStore.get("sidebar_state")?.value !== "false"

  return (
    <AppShell me={me} defaultOpen={defaultOpen}>
      {children}
    </AppShell>
  )
}
