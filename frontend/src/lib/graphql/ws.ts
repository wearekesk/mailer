"use client"

import { createClient, type Client } from "graphql-ws"

import {
  CampaignProgressDocument,
  type CampaignProgressSubscription,
  type CampaignProgressSubscriptionVariables,
} from "@/gql/sdk"

let client: Client | null = null

function getClient() {
  if (!client) {
    const { protocol, host } = window.location
    // Same-origin /graphql/ws: in Kubernetes the Gateway routes it to the
    // backend. The Next proxy can't upgrade WebSockets, so `next dev` may point
    // at the backend with NEXT_PUBLIC_GRAPHQL_WS_URL (dev-only; ignored in
    // production builds). Without a route, progress falls back to polling.
    const devOverride =
      process.env.NODE_ENV !== "production" ? process.env.NEXT_PUBLIC_GRAPHQL_WS_URL : undefined
    client = createClient({
      url: devOverride ?? `${protocol === "https:" ? "wss" : "ws"}://${host}/graphql/ws`,
      lazy: true,
      retryAttempts: 3,
      // Cookie auth travels with the upgrade request; the payload marks CSRF intent.
      connectionParams: { "x-mailer-csrf": "1" },
    })
  }
  return client
}

/**
 * Live campaign send progress over `/graphql/ws` (typed from the generated
 * document). `onError` fires when the socket is unavailable so the caller can
 * fall back to polling.
 */
export function subscribeCampaignProgress(
  variables: CampaignProgressSubscriptionVariables,
  handlers: {
    next: (data: CampaignProgressSubscription["campaignProgress"]) => void
    error?: (error: unknown) => void
    complete?: () => void
  }
): () => void {
  return getClient().subscribe<CampaignProgressSubscription>(
    { query: CampaignProgressDocument, variables },
    {
      next: (result) => {
        if (result.data) handlers.next(result.data.campaignProgress)
        // e.g. RATE_LIMITED (too many concurrent subscriptions): let the caller fall back to polling.
        else if (result.errors?.length) handlers.error?.(result.errors)
      },
      error: (error) => handlers.error?.(error),
      complete: () => handlers.complete?.(),
    }
  )
}
