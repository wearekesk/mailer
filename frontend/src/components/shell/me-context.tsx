"use client"

import * as React from "react"

import type { MeQuery } from "@/gql/sdk"

export type CurrentUser = NonNullable<MeQuery["me"]>

const MeContext = React.createContext<CurrentUser | null>(null)

export function MeProvider({ me, children }: { me: CurrentUser; children: React.ReactNode }) {
  return <MeContext.Provider value={me}>{children}</MeContext.Provider>
}

export function useMe(): CurrentUser {
  const me = React.useContext(MeContext)
  if (!me) throw new Error("useMe must be used inside the authenticated app shell")
  return me
}

/** Which product areas the current user may see. */
export function useAccess() {
  const me = useMe()
  const { campaignsOnly, templatesOnly, listsOnly } = me.restrictions
  const restricted = campaignsOnly || templatesOnly || listsOnly
  return {
    isOwner: me.kind === "OWNER",
    campaigns: !restricted || campaignsOnly,
    templates: !restricted || templatesOnly || campaignsOnly,
    lists: !restricted || listsOnly,
    automation: !restricted,
    deliverability: !restricted,
    settings: me.kind === "OWNER",
  }
}
