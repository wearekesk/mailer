"use client"

import * as React from "react"

import type { MeQuery, SchemaScope } from "@/gql/sdk"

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

/**
 * What the current user may see and do, from `Me.scopes`. UI gating only:
 * the server enforces every scope.
 */
export function useAccess() {
  const me = useMe()
  return React.useMemo(() => {
    const scopes = new Set<SchemaScope>(me.scopes)
    const can = (scope: SchemaScope) => scopes.has(scope)
    return {
      can,
      scopes: me.scopes,
      isOwner: me.kind === "OWNER",
      campaigns: can("CAMPAIGNS_READ"),
      templates: can("TEMPLATES_READ"),
      lists: can("LISTS_READ"),
      forms: can("FORMS_READ"),
      automation: can("RULES_READ") || can("AUTORESPONDERS_READ"),
      deliverability: can("DELIVERABILITY_READ"),
      settings: can("BRANDS_WRITE"),
      team: can("TEAM_READ"),
      // Actions
      createBrands: can("BRANDS_WRITE") && me.brandScope == null,
      writeCampaigns: can("CAMPAIGNS_WRITE"),
      sendCampaigns: can("CAMPAIGNS_SEND"),
      writeLists: can("LISTS_WRITE"),
      writeForms: can("FORMS_WRITE"),
      writeSubscribers: can("SUBSCRIBERS_WRITE"),
      writeTemplates: can("TEMPLATES_WRITE"),
      writeRules: can("RULES_WRITE"),
      writeDeliverability: can("DELIVERABILITY_WRITE"),
    }
  }, [me.kind, me.scopes, me.brandScope])
}
