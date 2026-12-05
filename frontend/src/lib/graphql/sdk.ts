"use client"

import { GraphQLClient } from "graphql-request"

import { getSdk, type Sdk } from "@/gql/sdk"
import { GraphQLRequestError, toRequestError } from "./errors"
import { multipartSerializer } from "./multipart"

let redirecting = false

function redirectToLogin() {
  if (redirecting || typeof window === "undefined") return
  const { pathname, search } = window.location
  if (pathname.startsWith("/login")) return
  redirecting = true
  const next = encodeURIComponent(`${pathname}${search}`)
  window.location.assign(new URL(`/login?next=${next}`, window.location.origin).toString())
}

function createBrowserSdk(): Sdk {
  const origin = typeof window === "undefined" ? "http://localhost" : window.location.origin
  const client = new GraphQLClient(`${origin}/graphql`, {
    credentials: "include",
    // CSRF: the backend requires this header on cookie-authenticated requests.
    headers: { "x-mailer-csrf": "1" },
    jsonSerializer: multipartSerializer,
  })
  return getSdk(client, async (action, operationName) => {
    try {
      return await action({ "x-operation-name": operationName })
    } catch (error) {
      const normalized = toRequestError(error)
      if (normalized instanceof GraphQLRequestError && normalized.code === "UNAUTHENTICATED") {
        // Auth pages handle their own UNAUTHENTICATED responses.
        if (!["Login", "VerifyTwoFactor", "Me"].includes(operationName)) redirectToLogin()
      }
      throw normalized
    }
  })
}

let browserSdk: Sdk | null = null

/** Typed SDK for Client Components (same-origin `/graphql`, cookies + CSRF header). */
export function sdk(): Sdk {
  if (!browserSdk) browserSdk = createBrowserSdk()
  return browserSdk
}
