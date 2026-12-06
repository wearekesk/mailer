import "server-only"

import { GraphQLClient } from "graphql-request"
import { cookies, headers } from "next/headers"

import { getSdk, type Sdk } from "@/gql/sdk"
import { toRequestError } from "./errors"

/**
 * Origin sent on server-to-server calls so the backend's CSRF check passes.
 * Production must set APP_URL (the public origin); in development we fall
 * back to the request host. Client-supplied forwarding headers are never
 * trusted for this.
 */
function appOrigin(host: string | null): string {
  const configured = process.env.APP_URL?.replace(/\/$/, "")
  if (configured) return configured
  if (process.env.NODE_ENV === "production") {
    throw new Error("APP_URL must be set in production (the public origin, e.g. https://mail.example.com).")
  }
  return `http://${host ?? "localhost:3000"}`
}

/**
 * Typed SDK for Server Components. Talks to the backend directly and
 * forwards only the caller's cookies and user agent. Client IP headers are
 * not forwarded: the backend trusts forwarding headers from its own proxy
 * only.
 */
export async function serverSdk(): Promise<Sdk> {
  const [cookieStore, headerStore] = await Promise.all([cookies(), headers()])
  const base = (process.env.BACKEND_URL ?? "http://localhost:8080").replace(/\/$/, "")

  const forward: Record<string, string> = {
    cookie: cookieStore.toString(),
    origin: appOrigin(headerStore.get("host")),
    "x-mailer-csrf": "1",
  }
  const ua = headerStore.get("user-agent")
  if (ua) forward["user-agent"] = ua

  const client = new GraphQLClient(`${base}/graphql`, { headers: forward, cache: "no-store" })
  return getSdk(client, async (action) => {
    try {
      return await action()
    } catch (error) {
      throw toRequestError(error)
    }
  })
}
